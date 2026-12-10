//! Successful responses.

use std::ops::Deref;

use reqwest::header::HeaderMap;

/// A successful answer: the parsed data, with the status and the response headers.
///
/// It dereferences to the data, so `sent.id` works directly; [`Response::into_data`] takes the data out.
#[derive(Debug, Clone)]
pub struct Response<T> {
    data: T,
    status: u16,
    headers: HeaderMap,
}

/// The `ratelimit-*` response headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct RateLimit {
    /// `ratelimit-limit`: requests allowed per second for this API key.
    pub limit: Option<u64>,
    /// `ratelimit-remaining`: requests left in the current window.
    pub remaining: Option<u64>,
    /// `ratelimit-reset`: seconds until the window resets.
    pub reset: Option<u64>,
}

impl<T> Response<T> {
    pub(crate) fn new(data: T, status: u16, headers: HeaderMap) -> Self {
        Self { data, status, headers }
    }

    /// The parsed data.
    pub fn data(&self) -> &T {
        &self.data
    }

    /// Takes the data out.
    pub fn into_data(self) -> T {
        self.data
    }

    /// The data, the status and the headers.
    pub fn into_parts(self) -> (T, u16, HeaderMap) {
        (self.data, self.status, self.headers)
    }

    /// The HTTP status (200, 201 or 202).
    pub fn status(&self) -> u16 {
        self.status
    }

    /// Every response header.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// One response header, when it is present and valid text.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    /// The platform request id (`x-request-id`, else `x-vercel-id`), for support.
    pub fn request_id(&self) -> Option<&str> {
        self.header("x-request-id").or_else(|| self.header("x-vercel-id"))
    }

    /// `true` when the API answered with the stored response of an earlier request with the same `Idempotency-Key`
    /// (`idempotent-replayed: true`).
    pub fn idempotent_replayed(&self) -> bool {
        self.header("idempotent-replayed").is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }

    /// The rate limit headers, when the response has any.
    pub fn rate_limit(&self) -> Option<RateLimit> {
        let read = |name: &str| self.header(name).and_then(|v| v.trim().parse::<u64>().ok());
        let rate = RateLimit {
            limit: read("ratelimit-limit"),
            remaining: read("ratelimit-remaining"),
            reset: read("ratelimit-reset"),
        };
        (rate.limit.is_some() || rate.remaining.is_some() || rate.reset.is_some()).then_some(rate)
    }

    /// The same response with other data.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Response<U> {
        Response { data: f(self.data), status: self.status, headers: self.headers }
    }
}

impl<T> Deref for Response<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.data
    }
}
