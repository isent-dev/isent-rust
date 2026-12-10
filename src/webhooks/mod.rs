//! Verify the webhooks isent sends you ([Standard Webhooks](https://www.standardwebhooks.com/)) and read their
//! typed event.
//!
//! isent signs each request with the endpoint's secret (`whsec_...`): HMAC-SHA256 over `{webhook-id}.{webhook-timestamp}.{body}`,
//! sent as `webhook-signature: v1,<base64>` (several, space-separated, while a secret rotates). Verify the raw body,
//! exactly as received, before you parse it:
//!
//! ```
//! use isent::webhooks::{self, WebhookEvent};
//! # let secret = "whsec_aXNlbnQgdGVzdCB2ZWN0b3JzLCBub3QgYSByZWFsIHNlY3JldA==";
//! # let body = br#"{"type":"email.sent","created_at":"2025-12-03T00:00:00.000Z","data":{"email_id":"em_1","from":"a@acme.com","to":["b@example.com"],"subject":"Hi","tags":[],"broadcast_id":null,"created_at":"2025-12-03T00:00:00.000Z"}}"#;
//! # let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
//! # let signature = webhooks::sign(secret, "msg_1", now, body).unwrap();
//! # let headers = [("webhook-id", "msg_1".to_string()), ("webhook-timestamp", now.to_string()), ("webhook-signature", signature)];
//!
//! // `headers`: an `http::HeaderMap` (axum, hyper, actix-web through `http`), a map or a list of pairs.
//! match webhooks::verify(secret, body, &headers) {
//!     Ok(WebhookEvent::EmailSent(event)) => println!("sent {}", event.data.email_id),
//!     Ok(other) => println!("{}", other.event_type()),
//!     Err(error) => eprintln!("rejected: {} ({})", error, error.reason()), // answer 400
//! }
//! ```

mod events;

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq as _;

pub use events::{
    DeliveryDetails, EmailDeliveryData, EmailFailedData, EmailReceivedData, EmailScheduledData, EmailSentData,
    EmailSuppressedData, Event, ReceivedAttachment, UnknownEvent, WebhookEvent,
};

/// The default tolerance: a timestamp may be up to 5 minutes old or ahead.
pub const DEFAULT_TOLERANCE: Duration = Duration::from_secs(300);

string_enum! {
    /// Why a webhook did not verify.
    Reason {
        /// `webhook-id`, `webhook-timestamp` or `webhook-signature` is missing.
        MissingHeaders = "missing_headers",
        /// `webhook-timestamp` is not Unix seconds.
        InvalidTimestamp = "invalid_timestamp",
        /// The timestamp is older than the tolerance.
        TimestampTooOld = "timestamp_too_old",
        /// The timestamp is further ahead than the tolerance.
        TimestampTooNew = "timestamp_too_new",
        /// The secret is not a `whsec_` secret.
        InvalidSecret = "invalid_secret",
        /// No `v1` signature matches.
        InvalidSignature = "invalid_signature",
        /// The body is not a JSON event.
        InvalidPayload = "invalid_payload",
    }
}

/// A webhook that did not verify: answer it with a 400.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct VerificationError {
    reason: Reason,
    message: String,
}

impl VerificationError {
    fn new(reason: Reason, message: impl Into<String>) -> Self {
        Self { reason, message: message.into() }
    }

    /// Why it did not verify.
    pub fn reason(&self) -> &Reason {
        &self.reason
    }

    /// A human-readable message.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Why a raw singleton header could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum RawHeaderError {
    /// More than one header line matched `name`.
    Multiple,
    /// A header value contained bytes that are not valid visible ASCII text.
    InvalidEncoding,
}

/// Request headers to read the `webhook-*` headers from, in any letter case.
pub trait WebhookHeaders {
    /// The header's value; several values are joined with a space.
    fn header(&self, name: &str) -> Option<String>;

    /// Reads a header that must appear at most once and decode cleanly as text.
    #[doc(hidden)]
    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        Ok(self.header(name))
    }

    /// Reads all header values for `name`, rejecting any value that does not decode cleanly as ASCII text.
    #[doc(hidden)]
    fn multi_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        Ok(self.header(name))
    }
}

impl WebhookHeaders for reqwest::header::HeaderMap {
    fn header(&self, name: &str) -> Option<String> {
        let values: Vec<&str> = self.get_all(name).iter().map(|v| v.to_str().unwrap_or("\u{FFFD}")).collect();
        (!values.is_empty()).then(|| values.join(" "))
    }

    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        let mut iter = self.get_all(name).iter();
        let Some(first) = iter.next() else {
            return Ok(None);
        };
        if iter.next().is_some() {
            return Err(RawHeaderError::Multiple);
        }
        first.to_str().map(|s| Some(s.to_owned())).map_err(|_| RawHeaderError::InvalidEncoding)
    }

    fn multi_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        let mut values = Vec::new();
        for value in self.get_all(name) {
            let text = value.to_str().map_err(|_| RawHeaderError::InvalidEncoding)?;
            values.push(text);
        }
        Ok((!values.is_empty()).then(|| values.join(" ")))
    }
}

fn find<'a, K: AsRef<str> + 'a, V: AsRef<str> + 'a>(
    pairs: impl Iterator<Item = (&'a K, &'a V)>,
    name: &str,
) -> Option<String> {
    let values: Vec<&str> =
        pairs.filter(|(k, _)| k.as_ref().eq_ignore_ascii_case(name)).map(|(_, v)| v.as_ref()).collect();
    (!values.is_empty()).then(|| values.join(" "))
}

fn find_single<'a, K: AsRef<str> + 'a, V: AsRef<str> + 'a>(
    pairs: impl Iterator<Item = (&'a K, &'a V)>,
    name: &str,
) -> Result<Option<String>, RawHeaderError> {
    let mut matching = pairs.filter(|(k, _)| k.as_ref().eq_ignore_ascii_case(name)).map(|(_, v)| v.as_ref());
    let Some(first) = matching.next() else {
        return Ok(None);
    };
    if matching.next().is_some() {
        return Err(RawHeaderError::Multiple);
    }
    Ok(Some(first.to_owned()))
}

impl<K: AsRef<str>, V: AsRef<str>, S> WebhookHeaders for HashMap<K, V, S> {
    fn header(&self, name: &str) -> Option<String> {
        find(self.iter(), name)
    }

    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        find_single(self.iter(), name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>> WebhookHeaders for BTreeMap<K, V> {
    fn header(&self, name: &str) -> Option<String> {
        find(self.iter(), name)
    }

    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        find_single(self.iter(), name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>> WebhookHeaders for [(K, V)] {
    fn header(&self, name: &str) -> Option<String> {
        find(self.iter().map(|(k, v)| (k, v)), name)
    }

    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        find_single(self.iter().map(|(k, v)| (k, v)), name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>, const N: usize> WebhookHeaders for [(K, V); N] {
    fn header(&self, name: &str) -> Option<String> {
        self.as_slice().header(name)
    }

    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        self.as_slice().single_header(name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>> WebhookHeaders for Vec<(K, V)> {
    fn header(&self, name: &str) -> Option<String> {
        self.as_slice().header(name)
    }

    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        self.as_slice().single_header(name)
    }
}

impl<T: WebhookHeaders + ?Sized> WebhookHeaders for &T {
    fn header(&self, name: &str) -> Option<String> {
        (**self).header(name)
    }

    fn single_header(&self, name: &str) -> Result<Option<String>, RawHeaderError> {
        (**self).single_header(name)
    }
}

fn has_next_scheme(rest: &str) -> bool {
    let trimmed = rest.trim_start_matches([' ', '\t']);
    let alnum_len = trimmed.bytes().take_while(u8::is_ascii_alphanumeric).count();
    alnum_len > 0 && trimmed.as_bytes().get(alnum_len) == Some(&b',')
}

fn split_signature_entries(signature: &str) -> Vec<&str> {
    let bytes = signature.as_bytes();
    let mut entries = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        let mut saw_scheme_comma = false;
        while i < bytes.len() {
            if bytes[i].is_ascii_whitespace() {
                break;
            }
            if bytes[i] == b',' {
                if !saw_scheme_comma {
                    saw_scheme_comma = true;
                    i += 1;
                    continue;
                }
                if has_next_scheme(&signature[i + 1..]) {
                    break;
                }
            }
            i += 1;
        }
        if i > start {
            entries.push(&signature[start..i]);
        }
        if i < bytes.len() && bytes[i] == b',' {
            i += 1;
        }
    }
    entries
}

/// Verifies webhooks with one endpoint's secret. Make it once and reuse it.
#[derive(Clone)]
pub struct Verifier {
    key: Vec<u8>,
    tolerance: Duration,
}

impl std::fmt::Debug for Verifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Verifier").field("key", &"<redacted>").field("tolerance", &self.tolerance).finish()
    }
}

impl Verifier {
    /// A verifier for this signing secret (`whsec_...`, as `webhooks().create()` returned it).
    pub fn new(secret: &str) -> Result<Self, VerificationError> {
        let raw = secret.strip_prefix("whsec_").unwrap_or(secret);
        match BASE64.decode(raw.trim()) {
            Ok(key) if !key.is_empty() => Ok(Self { key, tolerance: DEFAULT_TOLERANCE }),
            _ => Err(VerificationError::new(
                Reason::InvalidSecret,
                "The signing secret is not a whsec_ secret (base64 after the prefix).",
            )),
        }
    }

    /// How far the timestamp may be from now, either way. Default 5 minutes.
    #[must_use]
    pub fn with_tolerance(mut self, tolerance: Duration) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Verify a request and return its event. `payload` is the raw body, exactly as received.
    pub fn verify(
        &self,
        payload: &[u8],
        headers: &(impl WebhookHeaders + ?Sized),
    ) -> Result<WebhookEvent, VerificationError> {
        self.verify_at(payload, headers, SystemTime::now())
    }

    /// [`Verifier::verify`] with a given clock, for tests.
    pub fn verify_at(
        &self,
        payload: &[u8],
        headers: &(impl WebhookHeaders + ?Sized),
        now: SystemTime,
    ) -> Result<WebhookEvent, VerificationError> {
        let raw_id = headers.single_header("webhook-id");
        let raw_ts = headers.single_header("webhook-timestamp");
        let raw_sig = headers.multi_header("webhook-signature");
        let is_missing = |res: &Result<Option<String>, RawHeaderError>| {
            matches!(res, Ok(None)) || matches!(res, Ok(Some(s)) if s.trim().is_empty())
        };
        if is_missing(&raw_id) || is_missing(&raw_ts) || is_missing(&raw_sig) {
            return Err(VerificationError::new(
                Reason::MissingHeaders,
                "webhook-id, webhook-timestamp and webhook-signature are required.",
            ));
        }
        let id = match raw_id {
            Ok(Some(id)) => id,
            Ok(None) => unreachable!(),
            Err(RawHeaderError::Multiple) => {
                return Err(VerificationError::new(
                    Reason::InvalidSignature,
                    "webhook-id must not appear more than once.",
                ));
            }
            Err(RawHeaderError::InvalidEncoding) => {
                return Err(VerificationError::new(Reason::InvalidSignature, "webhook-id is not valid ASCII text."));
            }
        };
        let timestamp = match raw_ts {
            Ok(Some(ts)) => ts,
            Ok(None) => unreachable!(),
            Err(RawHeaderError::Multiple) => {
                return Err(VerificationError::new(
                    Reason::InvalidTimestamp,
                    "webhook-timestamp must not appear more than once.",
                ));
            }
            Err(RawHeaderError::InvalidEncoding) => {
                return Err(VerificationError::new(Reason::InvalidTimestamp, "webhook-timestamp is not Unix seconds."));
            }
        };
        let signature = match raw_sig {
            Ok(Some(sig)) => sig,
            Ok(None) => unreachable!(),
            Err(RawHeaderError::InvalidEncoding | RawHeaderError::Multiple) => {
                return Err(VerificationError::new(
                    Reason::InvalidSignature,
                    "webhook-signature is not valid ASCII text.",
                ));
            }
        };
        if !signature.is_ascii() {
            return Err(VerificationError::new(Reason::InvalidSignature, "webhook-signature is not valid ASCII text."));
        }
        if !id.is_ascii() || id.chars().any(|c| c == ',' || c.is_whitespace()) {
            return Err(VerificationError::new(Reason::InvalidSignature, "webhook-id must not appear more than once."));
        }
        let sent =
            timestamp.bytes().all(|b| b.is_ascii_digit()).then(|| timestamp.parse::<i64>().ok()).flatten().ok_or_else(
                || VerificationError::new(Reason::InvalidTimestamp, "webhook-timestamp is not Unix seconds."),
            )?;
        let now = match now.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs() as i64),
        };
        let age = now.saturating_sub(sent);
        let tolerance = i64::try_from(self.tolerance.as_secs()).unwrap_or(i64::MAX);
        if age > tolerance {
            return Err(VerificationError::new(
                Reason::TimestampTooOld,
                format!("The webhook is {age} s old; the tolerance is {tolerance} s."),
            ));
        }
        if age < -tolerance {
            return Err(VerificationError::new(
                Reason::TimestampTooNew,
                format!("The webhook is {} s in the future; the tolerance is {tolerance} s.", -age),
            ));
        }

        let expected = self.mac(&id, &timestamp, payload);
        let mut matched = false;
        for entry in split_signature_entries(&signature) {
            let Some(("v1", value)) = entry.split_once(',') else { continue };
            let Ok(candidate) = BASE64.decode(value) else { continue };
            // Every candidate is compared, in constant time.
            matched |= bool::from(candidate.as_slice().ct_eq(expected.as_slice()));
        }
        if !matched {
            return Err(VerificationError::new(
                Reason::InvalidSignature,
                "No v1 signature in webhook-signature matches the payload.",
            ));
        }

        let value: serde_json::Value = serde_json::from_slice(payload)
            .map_err(|_| VerificationError::new(Reason::InvalidPayload, "The payload is not JSON."))?;
        if !value.get("type").is_some_and(serde_json::Value::is_string) {
            return Err(VerificationError::new(
                Reason::InvalidPayload,
                "The payload is not an event ({ type, created_at, data }).",
            ));
        }
        serde_json::from_value(value).map_err(|e| {
            VerificationError::new(Reason::InvalidPayload, format!("The event does not have the expected shape: {e}"))
        })
    }

    /// The `webhook-signature` value (`v1,<base64>`) for a payload: for your tests, or to sign your own events.
    pub fn sign(&self, id: &str, timestamp: u64, payload: &[u8]) -> String {
        format!("v1,{}", BASE64.encode(self.mac(id, &timestamp.to_string(), payload)))
    }

    fn mac(&self, id: &str, timestamp: &str, payload: &[u8]) -> Vec<u8> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).expect("HMAC takes a key of any length");
        mac.update(id.as_bytes());
        mac.update(b".");
        mac.update(timestamp.as_bytes());
        mac.update(b".");
        mac.update(payload);
        mac.finalize().into_bytes().to_vec()
    }
}

/// Verify a webhook request with the endpoint's secret and return its event, with the default 5-minute tolerance.
/// `payload` is the raw body, exactly as received.
pub fn verify(
    secret: &str,
    payload: &[u8],
    headers: &(impl WebhookHeaders + ?Sized),
) -> Result<WebhookEvent, VerificationError> {
    Verifier::new(secret)?.verify(payload, headers)
}

/// The `webhook-signature` value (`v1,<base64>`) for a payload signed with `secret`, for tests.
pub fn sign(secret: &str, id: &str, timestamp: u64, payload: &[u8]) -> Result<String, VerificationError> {
    Ok(Verifier::new(secret)?.sign(id, timestamp, payload))
}
