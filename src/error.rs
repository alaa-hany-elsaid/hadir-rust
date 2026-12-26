use serde_json::{Map, Value};
use std::fmt;

/// A refusal from the Hadir API (or a network failure after the retries).
/// Branch on `code` (e.g. `"validation_failed"`, `"outside_window"`), never on the message.
#[derive(Debug, Clone)]
pub struct Error {
    pub code: String,
    pub status: u16,
    pub message: String,
    pub message_ar: Option<String>,
    pub message_en: Option<String>,
    pub details: Option<Map<String, Value>>,
    pub retry_after: Option<u64>,
}

impl Error {
    pub(crate) fn new(code: &str, status: u16, message: impl Into<String>) -> Self {
        Error { code: code.into(), status, message: message.into(), message_ar: None, message_en: None, details: None, retry_after: None }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "hadir: {} {}: {}", self.status, self.code, self.message)
    }
}

impl std::error::Error for Error {}
