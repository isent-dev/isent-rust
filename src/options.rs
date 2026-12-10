//! Per-call options.

use std::time::Duration;

/// Options for one call, set on a resource with `with_options`:
///
/// ```no_run
/// # async fn run(client: isent::Client, email: isent::SendEmailRequest) -> isent::Result<()> {
/// use std::time::Duration;
/// use isent::RequestOptions;
///
/// let sent = client
///     .emails()
///     .with_options(RequestOptions::new().idempotency_key("order-42-welcome").timeout(Duration::from_secs(10)))
///     .send(&email)
///     .await?;
/// # Ok(()) }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestOptions {
    pub(crate) idempotency_key: Option<String>,
    pub(crate) timeout: Option<Duration>,
    pub(crate) max_retries: Option<u32>,
    pub(crate) headers: Vec<(String, String)>,
}

impl RequestOptions {
    /// No overrides.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `Idempotency-Key` of `emails().send`, `emails().batch` and `events().send` (ignored elsewhere: no other
    /// operation sends one, from this option, a header or the client). The SDK
    /// sets a UUID v7 for you; pass your own so that a retry from your side (a later process, a queue) returns the
    /// first response instead of sending again. A blank key counts as none.
    #[must_use]
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }

    /// Time allowed per attempt, overriding the client's (default 30 s).
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Retries after the first attempt, overriding the client's (default 2). Only GETs and idempotent sends are
    /// retried.
    #[must_use]
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// An extra request header for this call.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}
