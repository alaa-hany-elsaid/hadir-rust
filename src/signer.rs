//! Hadir API v1 signatures.
use hmac::{Hmac, Mac};
use sha2::Sha256;

fn hmac_hex(secret: &str, msg: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes any key length");
    mac.update(msg.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// `sha256=hex(HMAC-SHA256(secret, "{timestamp}.{METHOD}.{path?query}.{raw body}"))`
pub fn sign_request(secret: &str, timestamp: &str, method: &str, path_with_query: &str, body: &str) -> String {
    format!("sha256={}", hmac_hex(secret, &format!("{}.{}.{}.{}", timestamp, method.to_uppercase(), path_with_query, body)))
}

/// `sha256=hex(HMAC-SHA256(secret, "{timestamp}.{raw body}"))`
pub fn sign_webhook(secret: &str, timestamp: &str, body: &str) -> String {
    format!("sha256={}", hmac_hex(secret, &format!("{}.{}", timestamp, body)))
}
