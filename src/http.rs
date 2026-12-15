//! The HTTP core: builds each request, sends it, retries when safe and shapes the result.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::Method;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, USER_AGENT};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::client::{Client, header_map};
use crate::error::{Error, ErrorName, Result};
use crate::options::RequestOptions;
use crate::response::Response;

/// Backoff: full jitter over 0.5 s, 1 s, 2 s ... capped at 8 s.
const BACKOFF_BASE: Duration = Duration::from_millis(500);
const BACKOFF_CAP: Duration = Duration::from_secs(8);
/// A `retry-after` longer than this is not waited for: the error is returned.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);

const IDEMPOTENCY_KEY: HeaderName = HeaderName::from_static("idempotency-key");

/// One operation, as a resource describes it.
#[derive(Debug, Clone)]
pub(crate) struct Spec {
    method: Method,
    path: String,
    query: Vec<(&'static str, String)>,
    body: Option<Vec<u8>>,
    idempotent: bool,
}

impl Spec {
    fn new(method: Method, path: String) -> Self {
        Self { method, path, query: Vec::new(), body: None, idempotent: false }
    }

    pub(crate) fn get(path: impl Into<String>) -> Self {
        Self::new(Method::GET, path.into())
    }

    pub(crate) fn post(path: impl Into<String>) -> Self {
        Self::new(Method::POST, path.into())
    }

    pub(crate) fn patch(path: impl Into<String>) -> Self {
        Self::new(Method::PATCH, path.into())
    }

    pub(crate) fn delete(path: impl Into<String>) -> Self {
        Self::new(Method::DELETE, path.into())
    }

    pub(crate) fn query(mut self, query: Vec<(&'static str, String)>) -> Self {
        self.query = query;
        self
    }

    pub(crate) fn json<B: Serialize + ?Sized>(mut self, body: &B) -> Result<Self> {
        let bytes = serde_json::to_vec(body)
            .map_err(|e| Error::config(format!("The request body cannot be encoded as JSON: {e}")))?;
        self.body = Some(bytes);
        Ok(self)
    }

    /// The operation takes an `Idempotency-Key`: one is generated unless the caller passes one.
    pub(crate) fn idempotent(mut self) -> Self {
        self.idempotent = true;
        self
    }
}

/// A path segment, percent-encoded; `@` and `+` stay readable (contacts and suppressions by email address). An empty
/// id, `.` and `..` fail with [`Error::Config`] before any request: a URL resolver would turn the last two into
/// another endpoint.
pub(crate) fn seg(segment: &str) -> Result<String> {
    if segment.is_empty() {
        return Err(Error::config("An id cannot be empty."));
    }
    if segment == "." || segment == ".." {
        return Err(Error::config(format!("{segment:?} is not a valid id.")));
    }
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'@' | b'+' => out.push(byte as char),
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[usize::from(byte >> 4)] as char);
                out.push(HEX[usize::from(byte & 0xf)] as char);
            }
        }
    }
    Ok(out)
}

/// `retry-after` as a duration, from seconds or an HTTP date.
pub(crate) fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if let Ok(seconds) = value.parse::<f64>() {
        if seconds.is_finite() {
            return Some(Duration::from_secs_f64(seconds.clamp(0.0, 1e9)));
        }
        return None;
    }
    let date = parse_http_date(value)?;
    Some(date.duration_since(now).unwrap_or(Duration::ZERO))
}

/// An IMF-fixdate (`Sun, 06 Nov 1994 08:49:37 GMT`), the RFC 850 form (`Sunday, 06-Nov-94 08:49:37 GMT`) or the
/// asctime form (`Sun Nov  6 08:49:37 1994`).
fn parse_http_date(value: &str) -> Option<SystemTime> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let month_of = |name: &str| MONTHS.iter().position(|m| name.eq_ignore_ascii_case(m)).map(|i| i as u32 + 1);
    let parts: Vec<&str> = value.split_whitespace().collect();
    let (day, month, year, time) = match parts.as_slice() {
        [_, day, month, year, time, "GMT"] => (day.parse().ok()?, month_of(month)?, year.parse::<i64>().ok()?, *time),
        [_, date, time, "GMT"] => {
            let mut fields = date.split('-');
            let day = fields.next()?.parse().ok()?;
            let month = month_of(fields.next()?)?;
            let year: i64 = fields.next()?.parse().ok()?;
            (
                day,
                month,
                if year < 70 {
                    2000 + year
                } else if year < 100 {
                    1900 + year
                } else {
                    year
                },
                *time,
            )
        }
        [_, month, day, time, year] => (day.parse().ok()?, month_of(month)?, year.parse::<i64>().ok()?, *time),
        _ => return None,
    };
    let mut clock = time.split(':').map(|n| n.parse::<u64>().ok());
    let (h, m, s) = (clock.next()??, clock.next()??, clock.next()??);
    if !(1..=31).contains(&day) || h > 23 || m > 59 || s > 60 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds = days.checked_mul(86_400)?.checked_add((h * 3600 + m * 60 + s) as i64)?;
    u64::try_from(seconds).ok().map(|secs| UNIX_EPOCH + Duration::from_secs(secs))
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The wait before retry number `attempt + 1`: random in `[0, min(8 s, 0.5 s * 2^attempt))`.
pub(crate) fn backoff_delay(attempt: u32, random: f64) -> Duration {
    let ceiling = BACKOFF_BASE.saturating_mul(2u32.saturating_pow(attempt.min(16))).min(BACKOFF_CAP);
    ceiling.mul_f64(random.clamp(0.0, 1.0))
}

fn request_id_of(headers: &HeaderMap) -> Option<String> {
    ["x-request-id", "x-vercel-id"]
        .iter()
        .find_map(|name| headers.get(*name).and_then(|v| v.to_str().ok()).map(str::to_owned))
}

#[derive(serde::Deserialize)]
struct ApiErrorBody {
    name: String,
    message: String,
}

fn api_error(status: u16, body: &[u8], headers: HeaderMap) -> Error {
    let request_id = request_id_of(&headers);
    match serde_json::from_slice::<ApiErrorBody>(body) {
        // The status code is the HTTP status: the body's copy of it is not trusted (mocks and proxies get it wrong).
        Ok(err) => Error::Api {
            name: ErrorName::from(err.name),
            message: err.message,
            status_code: status,
            request_id,
            headers: Box::new(headers),
        },
        Err(_) => {
            let reason = reqwest::StatusCode::from_u16(status).ok().and_then(|s| s.canonical_reason());
            Error::Unknown {
                message: match reason {
                    Some(reason) => format!("The API answered {status} {reason} without an error body."),
                    None => format!("The API answered {status} without an error body."),
                },
                status_code: Some(status),
                request_id,
                headers: Some(Box::new(headers)),
            }
        }
    }
}

enum Outcome<T> {
    Done(Result<Response<T>>),
    /// An error answer that may be worth retrying.
    Transient(Error, Option<Duration>),
    /// No answer (network error or timeout).
    Failed(Error),
}

fn non_blank(value: Option<&str>) -> Option<&str> {
    value.filter(|v| !v.trim().is_empty())
}

fn decode_json<T: DeserializeOwned>(body: &[u8]) -> Result<T, String> {
    let text: &[u8] = if body.iter().all(u8::is_ascii_whitespace) { b"null" } else { body };
    let value = serde_json::from_slice(text).map_err(|_| "The API answered with a body that is not JSON.")?;
    serde_json::from_value(value).map_err(|e| format!("The API answered with JSON this SDK cannot read: {e}"))
}

impl Client {
    pub(crate) async fn execute<T: DeserializeOwned>(
        &self,
        spec: Spec,
        options: &RequestOptions,
    ) -> Result<Response<T>> {
        self.execute_with(spec, options, "application/json", decode_json).await
    }

    pub(crate) async fn download(&self, spec: Spec, options: &RequestOptions) -> Result<Response<Vec<u8>>> {
        self.execute_with(spec, options, "application/octet-stream", |body| Ok(body.to_vec())).await
    }

    async fn execute_with<T>(
        &self,
        spec: Spec,
        options: &RequestOptions,
        accept: &'static str,
        decode: fn(&[u8]) -> Result<T, String>,
    ) -> Result<Response<T>> {
        let inner = &self.inner;
        let extra = header_map(&options.headers)?;
        // Only a per-call key (option or header) overrides the generated one: a client-wide `Idempotency-Key`
        // header is never used for it, since a fixed key would turn every later send into a replay. A blank key
        // counts as none: one is generated, so a retried send always carries a key.
        let idempotency_key = match spec.idempotent {
            false => None,
            true => Some(
                match non_blank(options.idempotency_key.as_deref())
                    .or_else(|| non_blank(extra.get(&IDEMPOTENCY_KEY).and_then(|v| v.to_str().ok())))
                {
                    Some(key) => key.to_owned(),
                    None => crate::uuid::v7()?,
                },
            ),
        };

        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static(accept));
        headers.insert(USER_AGENT, HeaderValue::from_static(concat!("isent-rust/", env!("CARGO_PKG_VERSION"))));
        for (name, value) in inner.headers.iter().chain(extra.iter()) {
            if name == IDEMPOTENCY_KEY {
                // Set once, below, on emails.send, emails.batch and events.send; no other operation sends one,
                // from the client or the call.
                continue;
            }
            headers.insert(name, value.clone());
        }
        let bearer = HeaderValue::from_str(&format!("Bearer {}", inner.api_key))
            .map_err(|_| Error::config("The API key cannot be sent in a header."))?;
        headers.insert(AUTHORIZATION, bearer);
        if spec.body.is_some() {
            headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        }
        if let Some(key) = &idempotency_key {
            let value =
                HeaderValue::from_str(key).map_err(|_| Error::config("The Idempotency-Key is not a valid header."))?;
            headers.insert(IDEMPOTENCY_KEY, value);
        }

        let mut url = reqwest::Url::parse(&format!("{}{}", inner.base_url, spec.path))
            .map_err(|e| Error::config(format!("The request URL is not valid: {e}")))?;
        if !spec.query.is_empty() {
            url.query_pairs_mut().extend_pairs(spec.query.iter().map(|(k, v)| (*k, v.as_str())));
        }

        let retryable = spec.method == Method::GET || idempotency_key.is_some();
        let max_retries = options.max_retries.unwrap_or(inner.max_retries);
        let timeout = options.timeout.unwrap_or(inner.timeout);

        let mut attempt = 0u32;
        loop {
            let mut request =
                inner.http.request(spec.method.clone(), url.clone()).headers(headers.clone()).timeout(timeout);
            if let Some(body) = &spec.body {
                request = request.body(body.clone());
            }
            let can_retry = retryable && attempt < max_retries;
            let wait = match self.attempt(request, &url, timeout, decode).await {
                Outcome::Done(result) => return result,
                Outcome::Failed(error) => {
                    if !can_retry {
                        return Err(error);
                    }
                    backoff_delay(attempt, crate::uuid::random_unit())
                }
                Outcome::Transient(error, retry_after) => {
                    if !can_retry || retry_after.is_some_and(|wait| wait > MAX_RETRY_AFTER) {
                        return Err(error);
                    }
                    retry_after.unwrap_or_else(|| backoff_delay(attempt, crate::uuid::random_unit()))
                }
            };
            tokio::time::sleep(wait).await;
            attempt += 1;
        }
    }

    async fn attempt<T>(
        &self,
        request: reqwest::RequestBuilder,
        expected_url: &reqwest::Url,
        timeout: Duration,
        decode: fn(&[u8]) -> Result<T, String>,
    ) -> Outcome<T> {
        let failure = |e: reqwest::Error| {
            if e.is_timeout() {
                Error::Timeout { message: format!("No answer within {} ms.", timeout.as_millis()) }
            } else {
                Error::Network { message: describe(&e), source: Some(Box::new(e)) }
            }
        };
        let response = match request.send().await {
            Ok(response) => response,
            Err(e) => return Outcome::Failed(failure(e)),
        };
        if response.url() != expected_url {
            return Outcome::Done(Err(Error::Unknown {
                message: "The API redirected the request and the custom reqwest::Client followed. API requests never follow redirects: use ClientBuilder::http_client_builder or configure reqwest::redirect::Policy::none().".into(),
                status_code: Some(response.status().as_u16()),
                request_id: request_id_of(response.headers()),
                headers: Some(Box::new(response.headers().clone())),
            }));
        }
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = match response.bytes().await {
            Ok(body) => body,
            Err(e) => return Outcome::Failed(failure(e)),
        };
        if !(200..300).contains(&status) {
            let retry_after = headers
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| parse_retry_after(v, SystemTime::now()));
            let error = api_error(status, &body, headers);
            let transient = status == 429 || (status >= 500 && status != 501);
            return if transient { Outcome::Transient(error, retry_after) } else { Outcome::Done(Err(error)) };
        }
        match decode(&body) {
            Ok(data) => Outcome::Done(Ok(Response::new(data, status, headers))),
            Err(message) => Outcome::Done(Err(Error::Unknown {
                message,
                status_code: Some(status),
                request_id: request_id_of(&headers),
                headers: Some(Box::new(headers)),
            })),
        }
    }
}

/// The error and its causes, on one line.
pub(crate) fn describe(error: &(dyn std::error::Error + 'static)) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        if !message.contains(&text) {
            message.push_str(": ");
            message.push_str(&text);
        }
        source = cause.source();
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_segments() {
        assert_eq!(seg("amira+news@example.com").unwrap(), "amira+news@example.com");
        assert_eq!(seg("a b/c?d#e%").unwrap(), "a%20b%2Fc%3Fd%23e%25");
        assert_eq!(seg("é").unwrap(), "%C3%A9");
        assert_eq!(seg("...").unwrap(), "...");
        for id in ["", ".", ".."] {
            assert_eq!(seg(id).unwrap_err().name(), "invalid_config");
        }
    }

    #[test]
    fn retry_after_seconds_and_dates() {
        let now = UNIX_EPOCH + Duration::from_secs(784_111_777); // Sun, 06 Nov 1994 08:49:37 GMT
        assert_eq!(parse_retry_after("2", now), Some(Duration::from_secs(2)));
        assert_eq!(parse_retry_after(" 1.5 ", now), Some(Duration::from_millis(1500)));
        assert_eq!(parse_retry_after("-3", now), Some(Duration::ZERO));
        assert_eq!(parse_retry_after("", now), None);
        assert_eq!(parse_retry_after("soon", now), None);
        assert_eq!(parse_retry_after("Sun, 06 Nov 1994 08:49:47 GMT", now), Some(Duration::from_secs(10)));
        assert_eq!(parse_retry_after("Sunday, 06-Nov-94 08:50:37 GMT", now), Some(Duration::from_secs(60)));
        assert_eq!(parse_retry_after("Sun Nov  6 08:49:40 1994", now), Some(Duration::from_secs(3)));
        assert_eq!(parse_retry_after("Sun, 06 Nov 1994 08:49:00 GMT", now), Some(Duration::ZERO));
        assert_eq!(parse_retry_after("Sun, 32 Nov 1994 08:49:00 GMT", now), None);
    }

    #[test]
    fn http_dates() {
        assert_eq!(parse_http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(UNIX_EPOCH));
        assert_eq!(
            parse_http_date("Wed, 03 Dec 2025 00:00:00 GMT"),
            Some(UNIX_EPOCH + Duration::from_secs(1_764_720_000))
        );
        assert_eq!(
            parse_http_date("Tue, 29 Feb 2028 12:00:00 GMT"),
            Some(UNIX_EPOCH + Duration::from_secs(1_835_438_400))
        );
    }

    #[test]
    fn backoff_is_full_jitter_doubling_to_a_cap() {
        assert_eq!(backoff_delay(0, 0.0), Duration::ZERO);
        assert_eq!(backoff_delay(0, 0.5), Duration::from_millis(250));
        assert_eq!(backoff_delay(1, 0.5), Duration::from_millis(500));
        assert_eq!(backoff_delay(2, 0.5), Duration::from_millis(1000));
        assert_eq!(backoff_delay(4, 0.999_999), Duration::from_millis(8000).mul_f64(0.999_999));
        assert_eq!(backoff_delay(10, 0.5), Duration::from_secs(4));
        assert_eq!(backoff_delay(40, 0.5), Duration::from_secs(4));
        for attempt in 0..8 {
            let max = BACKOFF_BASE.saturating_mul(1 << attempt).min(BACKOFF_CAP);
            assert!(backoff_delay(attempt, crate::uuid::random_unit()) < max);
        }
    }
}
