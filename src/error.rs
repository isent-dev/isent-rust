//! Errors.

use reqwest::header::HeaderMap;

string_enum! {
    /// The `name` of an error the API answers with (the spec's `ApiError` enum). Branch on this, not on the message.
    ErrorName {
        ValidationError = "validation_error",
        MissingApiKey = "missing_api_key",
        InvalidApiKey = "invalid_api_key",
        RestrictedApiKey = "restricted_api_key",
        Forbidden = "forbidden",
        NotFound = "not_found",
        Conflict = "conflict",
        RateLimitExceeded = "rate_limit_exceeded",
        DailyQuotaExceeded = "daily_quota_exceeded",
        MonthlyQuotaExceeded = "monthly_quota_exceeded",
        PlanLimitReached = "plan_limit_reached",
        SendingRestricted = "sending_restricted",
        DailyLimitReached = "daily_limit_reached",
        EmailNotVerified = "email_not_verified",
        SendingPaused = "sending_paused",
        InvalidFromAddress = "invalid_from_address",
        InvalidAttachment = "invalid_attachment",
        InvalidScheduledAt = "invalid_scheduled_at",
        InvalidIdempotencyKey = "invalid_idempotency_key",
        InvalidIdempotentRequest = "invalid_idempotent_request",
        ConcurrentIdempotentRequests = "concurrent_idempotent_requests",
        InvalidSignature = "invalid_signature",
        NotImplemented = "not_implemented",
        InternalServerError = "internal_server_error",
    }
}

/// Every failure of a call, from the API ([`Error::Api`]) or from the client.
///
/// [`Error::name`] gives the same names as the other isent SDKs: the API's error name, or `missing_api_key`,
/// `network_error`, `timeout`, `invalid_attachment`, `unknown_error` (and `invalid_config` for a client that cannot be
/// built). Cancellation needs no error: drop the future (or use `tokio::time::timeout`).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The API answered with an error.
    #[error("{name}: {message} (HTTP {status_code})")]
    Api {
        /// The API's error name.
        name: ErrorName,
        /// A human-readable message.
        message: String,
        /// The HTTP status of the response.
        status_code: u16,
        /// The platform request id (`x-request-id`, else `x-vercel-id`), for support.
        request_id: Option<String>,
        /// The response headers (`retry-after`, `ratelimit-*`, ...), boxed to keep `Error` small.
        headers: Box<HeaderMap>,
    },

    /// No API key: pass one to [`Client::new`](crate::Client::new) or set `ISENT_API_KEY`.
    #[error(
        "missing_api_key: Missing API key. Pass it to isent::Client::new or set the ISENT_API_KEY environment variable."
    )]
    MissingApiKey,

    /// The request did not reach the API, or the connection broke.
    #[error("network_error: The request failed: {message}")]
    Network {
        /// What went wrong.
        message: String,
        /// The underlying error.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// No complete answer within the timeout.
    #[error("timeout: {message}")]
    Timeout {
        /// What timed out.
        message: String,
    },

    /// An attachment could not be read, downloaded or encoded.
    #[error("invalid_attachment: {message}")]
    InvalidAttachment {
        /// What went wrong.
        message: String,
        /// The underlying error.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },

    /// An answer the SDK could not read: an error without an error body, or a body that is not the expected JSON.
    #[error("unknown_error: {message}")]
    Unknown {
        /// What went wrong.
        message: String,
        /// The HTTP status, when a response arrived.
        status_code: Option<u16>,
        /// The platform request id, when a response arrived.
        request_id: Option<String>,
        /// The response headers, when a response arrived.
        headers: Option<Box<HeaderMap>>,
    },

    /// A setting or argument the client cannot use: a base URL that does not parse, a header that is not valid, or a
    /// path id that is empty, `.` or `..`. Nothing was sent.
    #[error("invalid_config: {message}")]
    Config {
        /// What is wrong.
        message: String,
    },
}

/// `Result<T, isent::Error>`.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// The error's name: the API's (`not_found`, `rate_limit_exceeded`, ...) or the client's (`network_error`,
    /// `timeout`, `missing_api_key`, `invalid_attachment`, `unknown_error`, `invalid_config`).
    pub fn name(&self) -> &str {
        match self {
            Error::Api { name, .. } => name.as_str(),
            Error::MissingApiKey => "missing_api_key",
            Error::Network { .. } => "network_error",
            Error::Timeout { .. } => "timeout",
            Error::InvalidAttachment { .. } => "invalid_attachment",
            Error::Unknown { .. } => "unknown_error",
            Error::Config { .. } => "invalid_config",
        }
    }

    /// The HTTP status, when a response arrived.
    pub fn status_code(&self) -> Option<u16> {
        match self {
            Error::Api { status_code, .. } => Some(*status_code),
            Error::Unknown { status_code, .. } => *status_code,
            _ => None,
        }
    }

    /// The platform request id, when a response arrived.
    pub fn request_id(&self) -> Option<&str> {
        match self {
            Error::Api { request_id, .. } | Error::Unknown { request_id, .. } => request_id.as_deref(),
            _ => None,
        }
    }

    /// The response headers, when a response arrived.
    pub fn headers(&self) -> Option<&HeaderMap> {
        match self {
            Error::Api { headers, .. } => Some(headers),
            Error::Unknown { headers, .. } => headers.as_deref(),
            _ => None,
        }
    }

    /// The message, without the name.
    pub fn message(&self) -> String {
        match self {
            Error::Api { message, .. }
            | Error::Network { message, .. }
            | Error::Timeout { message }
            | Error::InvalidAttachment { message, .. }
            | Error::Unknown { message, .. }
            | Error::Config { message } => message.clone(),
            Error::MissingApiKey => {
                "Missing API key. Pass it to isent::Client::new or set the ISENT_API_KEY environment variable.".into()
            }
        }
    }

    pub(crate) fn invalid_attachment(message: impl Into<String>) -> Self {
        Error::InvalidAttachment { message: message.into(), source: None }
    }

    pub(crate) fn config(message: impl Into<String>) -> Self {
        Error::Config { message: message.into() }
    }
}
