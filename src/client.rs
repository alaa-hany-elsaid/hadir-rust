use crate::{signer::sign_request, Accounting, Commerce, Error, Messaging};
use serde::Serialize;
use serde_json::{Map, Value};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BASE_URL: &str = "https://app.hadir.chat";

/// One HTTP exchange, so the client can be tested without a network.
pub struct RawRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

pub struct RawResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

pub type TransportFuture<'a> = Pin<Box<dyn Future<Output = Result<RawResponse, String>> + Send + 'a>>;

pub trait Transport: Send + Sync {
    fn send(&self, req: RawRequest) -> TransportFuture<'_>;
}

struct ReqwestTransport(reqwest::Client);

impl Transport for ReqwestTransport {
    fn send(&self, req: RawRequest) -> TransportFuture<'_> {
        Box::pin(async move {
            let method = reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|e| e.to_string())?;
            let mut b = self.0.request(method, &req.url);
            for (k, v) in &req.headers {
                b = b.header(k, v);
            }
            if let Some(body) = req.body {
                b = b.body(body);
            }
            let res = b.send().await.map_err(|e| e.to_string())?;
            let status = res.status().as_u16();
            let headers = res.headers().iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect();
            let body = res.text().await.map_err(|e| e.to_string())?;
            Ok(RawResponse { status, headers, body })
        })
    }
}

/// The Hadir API v1 client. Every call is signed; every write carries an Idempotency-Key and is
/// retried on network errors, 409, 429 and 5xx, signed again each time with the SAME key.
#[derive(Clone)]
pub struct Client {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    key: String,
    secret: String,
    base_url: String,
    max_retries: u32,
    transport: Box<dyn Transport>,
    sleep: bool,
    clock: Option<Box<dyn Fn() -> u64 + Send + Sync>>,
}

pub struct ClientBuilder {
    key: String,
    secret: String,
    base_url: String,
    max_retries: u32,
    transport: Option<Box<dyn Transport>>,
    sleep: bool,
    clock: Option<Box<dyn Fn() -> u64 + Send + Sync>>,
}

impl ClientBuilder {
    pub fn base_url(mut self, url: impl Into<String>) -> Self { self.base_url = url.into().trim_end_matches('/').to_string(); self }
    pub fn max_retries(mut self, n: u32) -> Self { self.max_retries = n; self }
    pub fn transport(mut self, t: impl Transport + 'static) -> Self { self.transport = Some(Box::new(t)); self }
    /// Skip the waits between retries (tests).
    pub fn no_sleep(mut self) -> Self { self.sleep = false; self }
    pub fn clock(mut self, f: impl Fn() -> u64 + Send + Sync + 'static) -> Self { self.clock = Some(Box::new(f)); self }
    pub fn build(self) -> Client {
        let transport = self.transport.unwrap_or_else(|| {
            Box::new(ReqwestTransport(reqwest::Client::builder().timeout(Duration::from_secs(30)).build().expect("reqwest client")))
        });
        Client { inner: Arc::new(Inner { key: self.key, secret: self.secret, base_url: self.base_url, max_retries: self.max_retries, transport, sleep: self.sleep, clock: self.clock }) }
    }
}

impl Client {
    /// A key with its signing secret: every call is signed.
    pub fn new(key: impl Into<String>, secret: impl Into<String>) -> Self { Self::builder(key, secret).build() }

    /// An automation key («مفتاح الأتمتة»): bearer only, nothing is signed.
    pub fn automation(key: impl Into<String>) -> Self { Self::builder(key, "").build() }

    /// An automation key with options (base URL, retries, transport).
    pub fn automation_builder(key: impl Into<String>) -> ClientBuilder { Self::builder(key, "") }

    pub fn builder(key: impl Into<String>, secret: impl Into<String>) -> ClientBuilder {
        ClientBuilder { key: key.into(), secret: secret.into(), base_url: BASE_URL.into(), max_retries: 3, transport: None, sleep: true, clock: None }
    }

    pub fn commerce(&self) -> Commerce { Commerce { client: self.clone() } }
    pub fn messaging(&self) -> Messaging { Messaging { client: self.clone() } }
    /// Invoices, balances and payments from the connected accounting systems; writes work for Odoo and ERPNext only.
    pub fn accounting(&self) -> Accounting { Accounting { client: self.clone() } }

    /// One signed call. `path` is relative to /api/v1/hadir, e.g. "/commerce/orders/A-1001".
    pub async fn request<B: Serialize + ?Sized>(&self, method: &str, path: &str, body: Option<&B>, query: &[(&str, String)], idempotency_key: Option<&str>) -> Result<Map<String, Value>, Error> {
        let i = &self.inner;
        let method = method.to_uppercase();
        let qs: Vec<String> = query.iter().map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v))).collect();
        let full = format!("/api/v1/hadir{}{}", path, if qs.is_empty() { String::new() } else { format!("?{}", qs.join("&")) });
        let raw = match body {
            Some(b) => serde_json::to_string(b).map_err(|e| Error::new("invalid_request", 0, e.to_string()))?,
            None => String::new(),
        };
        let write = matches!(method.as_str(), "POST" | "PUT" | "PATCH");
        let key: Option<String> = idempotency_key.map(String::from).or_else(|| write.then(|| format!("sdk-rust-{}", hex::encode(rand::random::<[u8; 12]>()))));
        let attempts = i.max_retries + 1;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let ts = i.clock.as_ref().map(|f| f()).unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)).to_string();
            let mut headers = vec![
                ("Authorization".to_string(), format!("Bearer {}", i.key)),
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Accept".to_string(), "application/json".to_string()),
                ("User-Agent".to_string(), format!("hadir-rust/{}", VERSION)),
            ];
            // An automation key is bearer only; every other key signs each attempt.
            if !i.secret.is_empty() {
                headers.push(("X-Hadir-Timestamp".to_string(), ts.clone()));
                headers.push(("X-Hadir-Signature".to_string(), sign_request(&i.secret, &ts, &method, &full, &raw)));
            }
            if let Some(k) = &key {
                headers.push(("Idempotency-Key".to_string(), k.clone()));
            }
            let req = RawRequest { method: method.clone(), url: format!("{}{}", i.base_url, full), headers, body: (!raw.is_empty()).then(|| raw.clone()) };
            let res = match i.transport.send(req).await {
                Ok(r) => r,
                Err(e) => {
                    if attempt >= attempts {
                        return Err(Error::new("network", 0, format!("Could not reach the Hadir API: {}", e)));
                    }
                    self.wait(attempt, None).await;
                    continue;
                }
            };
            if res.status < 400 {
                if res.body.trim().is_empty() {
                    return Ok(Map::new());
                }
                return serde_json::from_str(&res.body).map_err(|e| Error::new("invalid_json", res.status, e.to_string()));
            }
            let retry_after = res.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("retry-after")).and_then(|(_, v)| v.parse::<u64>().ok());
            if attempt < attempts && (res.status == 409 || res.status == 429 || res.status >= 500) {
                self.wait(attempt, retry_after).await;
                continue;
            }
            let err = serde_json::from_str::<Value>(&res.body).ok().and_then(|v| v.get("error").cloned()).unwrap_or(Value::Null);
            let s = |k: &str| err.get(k).and_then(Value::as_str).map(String::from);
            return Err(Error {
                code: s("code").unwrap_or_else(|| format!("http_{}", res.status)),
                status: res.status,
                message: s("message").or_else(|| s("message_en")).unwrap_or_else(|| format!("HTTP {}", res.status)),
                message_ar: s("message_ar"),
                message_en: s("message_en"),
                details: err.get("details").and_then(Value::as_object).cloned(),
                retry_after,
            });
        }
    }

    async fn wait(&self, attempt: u32, retry_after: Option<u64>) {
        if !self.inner.sleep {
            return;
        }
        let secs = retry_after.map(|r| r.min(60)).unwrap_or_else(|| 2u64.pow(attempt - 1).min(30));
        tokio::time::sleep(Duration::from_secs(secs)).await;
    }
}
