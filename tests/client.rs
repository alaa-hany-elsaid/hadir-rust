use hadirchat::{Client, RawRequest, RawResponse, Transport, TransportFuture};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
enum Step {
    Ok(u16, &'static str, Vec<(&'static str, &'static str)>),
    NetErr,
}

#[derive(Clone, Default)]
struct Fake {
    steps: Arc<Mutex<Vec<Step>>>,
    seen: Arc<Mutex<Vec<RawRequest>>>,
}

impl Fake {
    fn new(steps: Vec<Step>) -> Self {
        Fake { steps: Arc::new(Mutex::new(steps)), seen: Arc::default() }
    }
    fn header(&self, i: usize, name: &str) -> Option<String> {
        self.seen.lock().unwrap()[i].headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
    }
}

impl Transport for Fake {
    fn send(&self, req: RawRequest) -> TransportFuture<'_> {
        let step = self.steps.lock().unwrap().remove(0);
        self.seen.lock().unwrap().push(req);
        Box::pin(async move {
            match step {
                Step::NetErr => Err("connection reset".to_string()),
                Step::Ok(status, body, headers) => Ok(RawResponse {
                    status,
                    headers: headers.into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                    body: body.to_string(),
                }),
            }
        })
    }
}

fn hm(secret: &str, msg: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    m.update(msg.as_bytes());
    format!("sha256={}", hex::encode(m.finalize().into_bytes()))
}

#[tokio::test]
async fn signs_the_exact_bytes_it_sends() {
    let f = Fake::new(vec![Step::Ok(201, r#"{"order":{"id":"A-1001","status":"confirmed"}}"#, vec![])]);
    let c = Client::builder("hdr_test_key", "test-secret").transport(f.clone()).no_sleep().build();
    let answer = c.commerce().put_order("A-1001", &serde_json::json!({"status": "confirmed", "customer": {"name": "سارة", "phone": "+966555000111"}}), None).await.unwrap();
    let seen = f.seen.lock().unwrap();
    let r = &seen[0];
    let body = r.body.clone().unwrap();
    let ts = r.headers.iter().find(|(k, _)| k == "X-Hadir-Timestamp").unwrap().1.clone();
    assert_eq!(r.method, "PUT");
    assert!(r.url.ends_with("/api/v1/hadir/commerce/orders/A-1001"));
    let sig = r.headers.iter().find(|(k, _)| k == "X-Hadir-Signature").unwrap().1.clone();
    assert_eq!(sig, hm("test-secret", &format!("{}.PUT./api/v1/hadir/commerce/orders/A-1001.{}", ts, body)));
    assert!(body.contains("سارة"));
    assert!(r.headers.iter().any(|(k, v)| k == "Idempotency-Key" && v.starts_with("sdk-rust-")));
    let order: hadirchat::models::Order = serde_json::from_value(answer["order"].clone()).unwrap();
    assert_eq!(order.status.as_deref(), Some("confirmed"));
}

#[tokio::test]
async fn query_is_signed_and_reads_have_no_key() {
    let f = Fake::new(vec![Step::Ok(200, r#"{"events":[]}"#, vec![])]);
    let c = Client::builder("k", "test-secret").transport(f.clone()).no_sleep().build();
    c.commerce().commerce_events(&[("limit", "10".to_string())]).await.unwrap();
    let ts = f.header(0, "X-Hadir-Timestamp").unwrap();
    assert!(f.seen.lock().unwrap()[0].url.ends_with("/api/v1/hadir/commerce/events?limit=10"));
    assert_eq!(f.header(0, "X-Hadir-Signature").unwrap(), hm("test-secret", &format!("{}.GET./api/v1/hadir/commerce/events?limit=10.", ts)));
    assert!(f.header(0, "Idempotency-Key").is_none());
}

#[tokio::test]
async fn retries_keep_the_key_and_sign_again() {
    let clock = Arc::new(AtomicU64::new(1_700_000_000));
    let f = Fake::new(vec![Step::NetErr, Step::Ok(503, "{}", vec![]), Step::Ok(429, "{}", vec![("Retry-After", "1")]), Step::Ok(200, "{}", vec![])]);
    let c = Client::builder("k", "s").transport(f.clone()).no_sleep().clock({ let c = clock.clone(); move || c.fetch_add(1, Ordering::SeqCst) }).build();
    c.commerce().put_order("A-1", &serde_json::json!({"status": "shipped"}), Some("order-A-1-v2")).await.unwrap();
    let n = f.seen.lock().unwrap().len();
    assert_eq!(n, 4);
    let keys: std::collections::HashSet<_> = (0..n).map(|i| f.header(i, "Idempotency-Key").unwrap()).collect();
    let sigs: std::collections::HashSet<_> = (0..n).map(|i| f.header(i, "X-Hadir-Signature").unwrap()).collect();
    assert_eq!(keys.into_iter().collect::<Vec<_>>(), vec!["order-A-1-v2".to_string()]);
    assert_eq!(sigs.len(), 4);
}

#[tokio::test]
async fn refusals_are_typed_without_retrying_4xx() {
    let f = Fake::new(vec![Step::Ok(422, r#"{"error":{"code":"outside_window","message":"x","message_en":"The reply window has closed.","details":{"conversation_id":1842}}}"#, vec![])]);
    let c = Client::builder("k", "s").transport(f.clone()).no_sleep().build();
    let e = c.messaging().send_message(&serde_json::json!({"conversation_id": 1842, "text": "مرحبا"}), None).await.unwrap_err();
    assert_eq!(e.code, "outside_window");
    assert_eq!(e.status, 422);
    assert_eq!(e.details.unwrap()["conversation_id"], 1842);
    assert_eq!(f.seen.lock().unwrap().len(), 1);
}

#[test]
fn webhook_verification() {
    let body = r#"{"event":"order.cod_confirmed","data":{"note":"تم"}}"#;
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs().to_string();
    let sig = hadirchat::sign_webhook("cb", &ts, body);
    assert!(hadirchat::verify_webhook(body, Some(&ts), Some(&sig), "cb"));
    assert!(!hadirchat::verify_webhook(&format!("{} ", body), Some(&ts), Some(&sig), "cb"));
    let old = (ts.parse::<u64>().unwrap() - 600).to_string();
    assert!(!hadirchat::verify_webhook(body, Some(&old), Some(&hadirchat::sign_webhook("cb", &old, body)), "cb"));
    assert_eq!(hadirchat::construct_event(body, Some(&ts), Some(&sig), "cb").unwrap()["event"], "order.cod_confirmed");
    assert!(hadirchat::construct_event(body, Some(&ts), Some("sha256=00"), "cb").is_err());
}

#[tokio::test]
async fn accounting_payment_is_signed_under_accounting_with_the_callers_key() {
    let f = Fake::new(vec![Step::Ok(201, r#"{"payment":{"id":"PBNK1/2026/00004","duplicate":false}}"#, vec![])]);
    let c = Client::builder("hdr_test_key", "test-secret").transport(f.clone()).no_sleep().build();
    let answer = c
        .accounting()
        .record_accounting_payment("7", "INV/2026/00013", &serde_json::json!({"amount_minor": 35000, "currency": "SAR", "reference": "FT1"}), Some("bank-FT1"))
        .await
        .unwrap();
    let path = "/api/v1/hadir/accounting/connections/7/invoices/INV%2F2026%2F00013/payments";
    // Read the headers before taking the lock that `seen` holds (f.header locks it too).
    let key = f.header(0, "Idempotency-Key");
    let ts = f.header(0, "X-Hadir-Timestamp").unwrap();
    let sig = f.header(0, "X-Hadir-Signature").unwrap();
    let seen = f.seen.lock().unwrap();
    let r = &seen[0];
    assert!(r.url.ends_with(path), "{}", r.url);
    assert_eq!(key.as_deref(), Some("bank-FT1"));
    assert_eq!(sig, hm("test-secret", &format!("{}.POST.{}.{}", ts, path, r.body.clone().unwrap())));
    assert_eq!(answer["payment"]["duplicate"], serde_json::json!(false));
}

#[tokio::test]
async fn accounting_customer_search_sends_one_filter() {
    let f = Fake::new(vec![Step::Ok(200, r#"{"customers":[]}"#, vec![])]);
    let c = Client::builder("k", "s").transport(f.clone()).no_sleep().build();
    c.accounting().find_accounting_customers("7", &[("phone", "+966500000009".to_string())]).await.unwrap();
    let url = f.seen.lock().unwrap()[0].url.clone();
    assert!(url.ends_with("?phone=%2B966500000009"), "{}", url);
}

// 0.2.0: an automation key («مفتاح الأتمتة») is bearer only — no secret, no signature headers.
#[tokio::test]
async fn an_automation_key_sends_the_bearer_alone() {
    let f = Fake::new(vec![Step::Ok(201, r#"{"message":{"id":1}}"#, vec![])]);
    let c = Client::automation_builder("hdr_test_auto").transport(f.clone()).no_sleep().build();
    c.messaging().send_message(&serde_json::json!({"conversation_id": 7, "text": "hi"}), None).await.unwrap();
    assert_eq!(f.header(0, "Authorization").as_deref(), Some("Bearer hdr_test_auto"));
    assert!(f.header(0, "X-Hadir-Signature").is_none());
    assert!(f.header(0, "X-Hadir-Timestamp").is_none());
    assert!(f.header(0, "Idempotency-Key").is_some());
}
