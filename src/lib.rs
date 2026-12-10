//! The official Rust SDK for the [isent](https://isent.dev) email API.
//!
//! ```no_run
//! # async fn run() -> isent::Result<()> {
//! use isent::{Client, SendEmailRequest};
//!
//! let client = Client::new("is_live_...")?; // or Client::from_env()?, which reads ISENT_API_KEY
//!
//! let email = SendEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Welcome")
//!     .html("<p>Hi Amira</p>");
//! let sent = client.emails().send(&email).await?;
//! println!("sent {}", sent.id);
//! # Ok(()) }
//! ```
//!
//! - Every operation of the API, grouped by resource: [`Client::emails`], [`Client::domains`],
//!   [`Client::contacts`], ... Each returns a [`Response`] that dereferences to the data and carries the response
//!   headers.
//! - Failures are an [`Error`]; API errors are [`Error::Api`], with the API's [`ErrorName`].
//! - Sends are idempotent (an `Idempotency-Key` is generated for you); GETs and idempotent sends are retried on
//!   429, 5xx and network errors, honouring `retry-after`.
//! - Lists auto-paginate with `iterate` ([`Paginator`], a `futures::Stream`).
//! - [`Attachment`] reads files, bytes, readers, streams and URLs.
//! - [`webhooks`] verifies the webhooks isent sends you and returns a typed [`webhooks::WebhookEvent`].
//! - The `blocking` feature adds [`blocking::Client`], with the same API without `async`.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[macro_use]
mod macros;

mod attachment;
mod client;
mod de;
mod error;
mod http;
mod options;
mod pagination;
mod response;
mod uuid;

#[cfg(feature = "blocking")]
#[cfg_attr(docsrs, doc(cfg(feature = "blocking")))]
pub mod blocking;
pub mod resources;
pub mod types;
pub mod webhooks;

pub use attachment::Attachment;
pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL, DEFAULT_MAX_RETRIES, DEFAULT_TIMEOUT, VERSION};
pub use error::{Error, ErrorName, Result};
pub use options::RequestOptions;
pub use pagination::Paginator;
pub use response::{RateLimit, Response};
pub use types::*;

/// The `http` header map used for request and response headers.
pub use reqwest::header::HeaderMap;
