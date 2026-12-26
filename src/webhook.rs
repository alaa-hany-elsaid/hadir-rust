//! Verify callbacks and events from Hadir. Use the raw body exactly as received;
//! drop repeats by the `X-Hadir-Delivery` header.
use crate::{signer::sign_webhook, Error};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

/// How far a webhook timestamp may be from now, in seconds.
pub const TOLERANCE_SECONDS: i64 = 300;

pub fn verify_webhook(raw_body: &str, timestamp: Option<&str>, signature: Option<&str>, secret: &str) -> bool {
    let (Some(ts), Some(sig)) = (timestamp, signature) else { return false };
    let Ok(t) = ts.parse::<i64>() else { return false };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    if (now - t).abs() > TOLERANCE_SECONDS {
        return false;
    }
    let expected = sign_webhook(secret, ts, raw_body);
    expected.len() == sig.len() && bool::from(expected.as_bytes().ct_eq(sig.as_bytes()))
}

pub fn construct_event(raw_body: &str, timestamp: Option<&str>, signature: Option<&str>, secret: &str) -> Result<Value, Error> {
    if !verify_webhook(raw_body, timestamp, signature, secret) {
        return Err(Error::new("signature_invalid", 401, "The webhook signature does not match."));
    }
    serde_json::from_str(raw_body).map_err(|_| Error::new("invalid_json", 400, "The webhook body is not valid JSON."))
}
