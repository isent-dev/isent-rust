//! The client and its settings.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::error::{Error, Result};
use crate::resources::{
    ApiKeys, Broadcasts, Contacts, Domains, Emails, Events, ReceivedEmails, Segments, Suppressions, Templates, Topics,
    Webhooks,
};

/// `https://api.isent.dev/v1`
pub const DEFAULT_BASE_URL: &str = "https://api.isent.dev/v1";
/// 30 seconds per attempt.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Two retries after the first attempt.
pub const DEFAULT_MAX_RETRIES: u32 = 2;
/// The crate version, sent in the `User-Agent` (`isent-rust/<version>`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) struct Inner {
    pub(crate) http: reqwest::Client,
    pub(crate) api_key: String,
    pub(crate) base_url: String,
    pub(crate) timeout: Duration,
    pub(crate) max_retries: u32,
    pub(crate) headers: HeaderMap,
    /// For attachment downloads, which may redirect (see [`crate::attachment::redirect_policy`]): built on first
    /// use, unless the caller gave a client.
    pub(crate) downloads: OnceLock<reqwest::Client>,
}

/// The isent API client. Cheap to clone (the connection pool is shared); make one and reuse it.
///
/// ```no_run
/// # async fn run() -> isent::Result<()> {
/// use isent::{Client, SendEmailRequest};
///
/// let client = Client::new("is_live_...")?; // or Client::from_env()?, which reads ISENT_API_KEY
/// let email = SendEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Welcome")
///     .html("<p>Hi Amira</p>");
/// let sent = client.emails().send(&email).await?;
/// println!("{}", sent.id);
/// # Ok(()) }
/// ```
#[derive(Clone)]
pub struct Client {
    pub(crate) inner: Arc<Inner>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.inner.base_url)
            .field("timeout", &self.inner.timeout)
            .field("max_retries", &self.inner.max_retries)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// A client with an `is_live_` or `is_test_` key and the default settings. The base URL is
    /// `ISENT_BASE_URL` when set, else `https://api.isent.dev/v1`.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::builder().api_key(api_key).build()
    }

    /// A client with the key in the `ISENT_API_KEY` environment variable.
    pub fn from_env() -> Result<Self> {
        Self::builder().build()
    }

    /// A [`ClientBuilder`] for the other settings.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// The base URL requests go to.
    pub fn base_url(&self) -> &str {
        &self.inner.base_url
    }

    pub(crate) fn downloader(&self) -> &reqwest::Client {
        self.inner.downloads.get_or_init(|| {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("default reqwest attachment downloader")
        })
    }

    /// Send emails, one or a batch, and read them back. `/emails`
    pub fn emails(&self) -> Emails {
        Emails::new(self.clone())
    }

    /// Received emails and their attachments. `/received-emails`
    pub fn received_emails(&self) -> ReceivedEmails {
        ReceivedEmails::new(self.clone())
    }

    /// Sending domains and their DNS records. `/domains`
    pub fn domains(&self) -> Domains {
        Domains::new(self.clone())
    }

    /// API keys. `/api-keys`
    pub fn api_keys(&self) -> ApiKeys {
        ApiKeys::new(self.clone())
    }

    /// Contacts and their topic subscriptions. `/contacts`
    pub fn contacts(&self) -> Contacts {
        Contacts::new(self.clone())
    }

    /// Segments and their contacts. `/segments`
    pub fn segments(&self) -> Segments {
        Segments::new(self.clone())
    }

    /// Topics contacts subscribe to. `/topics`
    pub fn topics(&self) -> Topics {
        Topics::new(self.clone())
    }

    /// Broadcasts. `/broadcasts`
    pub fn broadcasts(&self) -> Broadcasts {
        Broadcasts::new(self.clone())
    }

    /// Templates. `/templates`
    pub fn templates(&self) -> Templates {
        Templates::new(self.clone())
    }

    /// Events that start automations. `/events`
    pub fn events(&self) -> Events {
        Events::new(self.clone())
    }

    /// Webhook endpoints and their deliveries. `/webhooks`
    pub fn webhooks(&self) -> Webhooks {
        Webhooks::new(self.clone())
    }

    /// The suppression list. `/suppressions`
    pub fn suppressions(&self) -> Suppressions {
        Suppressions::new(self.clone())
    }
}

/// Settings for a [`Client`].
///
/// ```no_run
/// # fn run() -> isent::Result<()> {
/// use std::time::Duration;
///
/// let client = isent::Client::builder()
///     .api_key("is_test_...")
///     .timeout(Duration::from_secs(10))
///     .max_retries(3)
///     .build()?;
/// # Ok(()) }
/// ```
#[derive(Default)]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    max_retries: Option<u32>,
    headers: Vec<(String, String)>,
    http_client: Option<reqwest::Client>,
    http_client_builder: Option<reqwest::ClientBuilder>,
    download_client: Option<reqwest::ClientBuilder>,
}

impl std::fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

impl ClientBuilder {
    /// An `is_live_` or `is_test_` key. Default: the `ISENT_API_KEY` environment variable.
    #[must_use]
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Default: the `ISENT_BASE_URL` environment variable, else `https://api.isent.dev/v1`.
    #[must_use]
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Time allowed per attempt. Default 30 s.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Retries after the first attempt, for GETs and idempotent sends only. Default 2.
    #[must_use]
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// A header sent with every request.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Configures the `reqwest::Client` for API calls (proxies, custom root certificates, local bind address) while
    /// letting [`ClientBuilder::build`] enforce `reqwest::redirect::Policy::none()` automatically so API calls never
    /// follow redirects. Prefer this over [`ClientBuilder::http_client`]. This client is never used for third-party
    /// attachment URL downloads; see [`ClientBuilder::download_client`].
    #[must_use]
    pub fn http_client_builder(mut self, builder: reqwest::ClientBuilder) -> Self {
        self.http_client_builder = Some(builder);
        self.http_client = None;
        self
    }

    /// Your own prebuilt `reqwest::Client` for API calls only (for a shared connection pool). You **must** build it
    /// with `reqwest::redirect::Policy::none()` (prefer [`ClientBuilder::http_client_builder`], which enforces that
    /// automatically): if a prebuilt client follows a redirect, the SDK rejects the response as an error. This client
    /// is never used for third-party attachment URL downloads; see [`ClientBuilder::download_client`].
    #[must_use]
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http_client = Some(client);
        self.http_client_builder = None;
        self
    }

    /// Configures the separate `reqwest::Client` used only when downloading [`crate::Attachment::from_url`] URLs
    /// (for custom root certificates, proxies, or local bind addresses). Pass a [`reqwest::ClientBuilder`] without
    /// default credentials or cookies: [`ClientBuilder::build`] enforces `reqwest::redirect::Policy::none()` before
    /// building it, so every attachment redirect hop is checked by the SDK before contact.
    #[must_use]
    pub fn download_client(mut self, builder: reqwest::ClientBuilder) -> Self {
        self.download_client = Some(builder);
        self
    }

    /// The client. Fails with [`Error::MissingApiKey`] when there is no key, and with [`Error::Config`] for a base
    /// URL or header that is not valid.
    pub fn build(self) -> Result<Client> {
        let api_key = match self.api_key {
            Some(key) => key,
            None => env_var("ISENT_API_KEY").unwrap_or_default(),
        };
        if api_key.trim().is_empty() {
            return Err(Error::MissingApiKey);
        }
        if HeaderValue::from_str(&format!("Bearer {api_key}")).is_err() {
            return Err(Error::config("The API key contains characters that cannot be sent in a header."));
        }
        let base_url = self
            .base_url
            .filter(|url| !url.trim().is_empty())
            .or_else(|| env_var("ISENT_BASE_URL"))
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        let base_url = base_url.trim().trim_end_matches('/').to_owned();
        match reqwest::Url::parse(&base_url) {
            Ok(url) if matches!(url.scheme(), "http" | "https") => {}
            _ => return Err(Error::config(format!("The base URL {base_url:?} is not an http(s) URL."))),
        }
        let headers = header_map(&self.headers)?;
        let downloads = OnceLock::new();
        if let Some(download_builder) = self.download_client {
            let built = download_builder
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|e| Error::config(format!("Could not build the download HTTP client: {e}")))?;
            let _ = downloads.set(built);
        }
        let http = match (self.http_client, self.http_client_builder) {
            (Some(client), _) => client,
            (None, Some(builder)) => builder
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|e| Error::config(format!("Could not build the HTTP client: {e}")))?,
            (None, None) => reqwest::Client::builder()
                // Redirects are not followed: the API does not redirect, and a redirect would drop the key.
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|e| Error::config(format!("Could not build the HTTP client: {e}")))?,
        };
        Ok(Client {
            inner: Arc::new(Inner {
                http,
                api_key,
                base_url,
                timeout: self.timeout.unwrap_or(DEFAULT_TIMEOUT),
                max_retries: self.max_retries.unwrap_or(DEFAULT_MAX_RETRIES),
                headers,
                downloads,
            }),
        })
    }
}

/// Headers as a map, names lowercased; later values replace earlier ones.
pub(crate) fn header_map(headers: &[(String, String)]) -> Result<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.to_ascii_lowercase().as_bytes())
            .map_err(|_| Error::config(format!("{name:?} is not a valid header name.")))?;
        let value = HeaderValue::from_str(value)
            .map_err(|_| Error::config(format!("The value of {name} is not a valid header.")))?;
        map.insert(name, value);
    }
    Ok(map)
}
