//! Official Rust SDK for the Hadir Chat API v1 (commerce, messaging and accounting).
//!
//! ```no_run
//! # async fn run() -> Result<(), hadirchat::Error> {
//! let hadir = hadirchat::Client::new(std::env::var("HADIR_KEY").unwrap(), std::env::var("HADIR_SECRET").unwrap());
//! let answer = hadir.commerce().put_order("A-1001", &serde_json::json!({ "status": "processing" }), Some("order-A-1001-v1")).await?;
//! # Ok(()) }
//! ```
mod client;
mod accounting;
mod commerce;
mod error;
mod messaging;
pub mod models;
pub mod signer;
pub mod webhook;

pub use client::{Client, ClientBuilder, RawRequest, RawResponse, Transport, TransportFuture, BASE_URL, VERSION};
pub use accounting::Accounting;
pub use commerce::Commerce;
pub use error::Error;
pub use messaging::Messaging;
pub use signer::{sign_request, sign_webhook};
pub use webhook::{construct_event, verify_webhook};
