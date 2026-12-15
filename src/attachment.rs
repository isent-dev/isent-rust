//! Attachments: from bytes, a file, a reader, a stream or a URL, sent as base64.

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use futures_core::Stream;
use futures_util::StreamExt as _;
use serde::{Deserialize, Serialize};

use crate::client::Client;
use crate::error::{Error, Result};

/// The most a URL attachment may hold, in bytes: the API's limit for the attachments of one email (3 MB). A download
/// stops reading past it.
pub(crate) const MAX_DOWNLOAD_BYTES: u64 = 3 * 1024 * 1024;

/// Redirects an attachment download follows.
const MAX_REDIRECTS: usize = 10;

/// A redirect may go to http or https, never from https to http.
fn redirect_allowed(from: &reqwest::Url, to: &reqwest::Url) -> bool {
    matches!(to.scheme(), "http" | "https") && !(from.scheme() == "https" && to.scheme() != "https")
}

/// Why a redirect to `next` is refused, if it is. `previous` holds the URLs requested so far, the one that answered
/// with this redirect last.
fn redirect_refusal(previous: &[reqwest::Url], next: &reqwest::Url) -> Option<String> {
    match previous.last() {
        Some(from) if !redirect_allowed(from, next) => {
            Some(format!("it redirects from {} to {}", from.scheme(), next.scheme()))
        }
        _ if previous.len() > MAX_REDIRECTS => Some("too many redirects".to_owned()),
        _ => None,
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Content {
    Base64(String),
    /// Downloaded when the email is sent.
    Url(String),
}

/// A file to attach to an email. The content goes on the wire as base64.
///
/// ```no_run
/// # async fn run() -> isent::Result<()> {
/// use isent::Attachment;
///
/// let invoice = Attachment::from_path("invoices/2025-12.pdf")?; // read now
/// let note = Attachment::from_bytes("note.txt", "Thanks!").with_content_type("text/plain");
/// let logo = Attachment::from_url("https://acme.com/logo.png"); // downloaded when the email is sent
/// # Ok(()) }
/// ```
///
/// Reading, downloading or encoding fails with [`Error::InvalidAttachment`]; a download that takes longer than the
/// call's timeout fails with [`Error::Timeout`]. Dropping the send future cancels a download.
#[derive(Clone, Eq)]
pub struct Attachment {
    filename: String,
    content: Content,
    content_type: Option<String>,
    content_id: Option<String>,
    url_derived_filename: bool,
}

impl PartialEq for Attachment {
    fn eq(&self, other: &Self) -> bool {
        self.filename == other.filename
            && self.content == other.content
            && self.content_type == other.content_type
            && self.content_id == other.content_id
    }
}

impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = f.debug_struct("Attachment");
        let shown_filename =
            if self.url_derived_filename && !self.filename.is_empty() { "[from-url]" } else { self.filename.as_str() };
        out.field("filename", &shown_filename);
        match &self.content {
            Content::Base64(content) => {
                out.field("content", &format_args!("<{} base64 chars>", content.len()));
            }
            Content::Url(url) => {
                out.field("url", &shown_raw_url(url));
            }
        }
        out.field("content_type", &self.content_type);
        out.field("content_id", &self.content_id);
        out.finish()
    }
}

#[derive(Serialize, Deserialize)]
struct Wire<'a> {
    filename: std::borrow::Cow<'a, str>,
    content: std::borrow::Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content_type: Option<std::borrow::Cow<'a, str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content_id: Option<std::borrow::Cow<'a, str>>,
}

/// Format a URL as origin-only (omitting userinfo, path, query string and fragment) so URL credentials never enter errors.
fn shown_url(url: &reqwest::Url) -> String {
    match (url.host_str(), url.port()) {
        (Some(host), Some(port)) => format!("{}://{host}:{port}", url.scheme()),
        (Some(host), None) => format!("{}://{host}", url.scheme()),
        (None, _) => "<invalid-url>".to_owned(),
    }
}

fn shown_raw_url(raw: &str) -> String {
    match reqwest::Url::parse(raw) {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.has_host() => shown_url(&u),
        _ => "<invalid-url>".to_owned(),
    }
}

impl Serialize for Attachment {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match &self.content {
            Content::Base64(content) => Wire {
                filename: self.filename.as_str().into(),
                content: content.as_str().into(),
                content_type: self.content_type.as_deref().map(Into::into),
                content_id: self.content_id.as_deref().map(Into::into),
            }
            .serialize(serializer),
            Content::Url(url) => Err(serde::ser::Error::custom(format!(
                "the attachment {} is downloaded when the email is sent through the client",
                shown_raw_url(url)
            ))),
        }
    }
}

impl<'de> Deserialize<'de> for Attachment {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        Ok(Self {
            filename: wire.filename.into_owned(),
            content: Content::Base64(wire.content.into_owned()),
            content_type: wire.content_type.map(|c| c.into_owned()),
            content_id: wire.content_id.map(|c| c.into_owned()),
            url_derived_filename: false,
        })
    }
}

fn last_segment(path: &str) -> &str {
    path.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or("")
}

impl Attachment {
    /// An attachment whose content is already base64.
    pub fn new(filename: impl Into<String>, base64_content: impl Into<String>) -> Self {
        Self {
            filename: filename.into(),
            content: Content::Base64(base64_content.into()),
            content_type: None,
            content_id: None,
            url_derived_filename: false,
        }
    }

    /// An attachment from bytes in memory.
    pub fn from_bytes(filename: impl Into<String>, bytes: impl AsRef<[u8]>) -> Self {
        Self::new(filename, BASE64.encode(bytes))
    }

    /// An attachment read from a file now; the filename is the file's name.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|e| Error::InvalidAttachment {
            message: format!("Could not read the attachment {}: {e}", path.display()),
            source: Some(Box::new(e)),
        })?;
        let filename = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if filename.is_empty() {
            return Err(Error::invalid_attachment(format!("The path {} has no file name.", path.display())));
        }
        Ok(Self::from_bytes(filename, bytes))
    }

    /// An attachment read to the end from a reader now.
    pub fn from_reader(filename: impl Into<String>, mut reader: impl Read) -> Result<Self> {
        let filename = filename.into();
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).map_err(|e| Error::InvalidAttachment {
            message: format!("Could not read the attachment {filename}: {e}"),
            source: Some(Box::new(e)),
        })?;
        Ok(Self::from_bytes(filename, bytes))
    }

    /// An attachment read to the end from a stream of byte chunks (a file, a download, ...) now.
    pub async fn from_stream<S, B, E>(filename: impl Into<String>, stream: S) -> Result<Self>
    where
        S: Stream<Item = std::result::Result<B, E>>,
        B: AsRef<[u8]>,
        E: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        let filename = filename.into();
        let mut stream = std::pin::pin!(stream);
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(chunk) => bytes.extend_from_slice(chunk.as_ref()),
                Err(e) => {
                    let source = e.into();
                    return Err(Error::InvalidAttachment {
                        message: format!("Could not read the attachment {filename}: {source}"),
                        source: Some(source),
                    });
                }
            }
        }
        Ok(Self::from_bytes(filename, bytes))
    }

    /// An attachment downloaded when the email is sent, within the call's timeout. The filename defaults to the
    /// URL's last path segment and the content type to the response's. Downloads use a dedicated credential-free HTTP
    /// client (never [`ClientBuilder::http_client`](crate::ClientBuilder::http_client)) and follow up to 10 redirects
    /// one hop at a time, to `http` or `https` and never from `https` to `http`; a download over 3 MB, the API's
    /// limit, fails with [`Error::InvalidAttachment`]. To supply custom roots or a proxy for downloads, pass a
    /// [`reqwest::ClientBuilder`] (without default credentials or cookies) to
    /// [`ClientBuilder::download_client`](crate::ClientBuilder::download_client):
    /// [`ClientBuilder::build`](crate::ClientBuilder::build) enforces `reqwest::redirect::Policy::none()` so every
    /// redirect hop is checked before contact.
    pub fn from_url(url: impl Into<String>) -> Self {
        let url = url.into();
        let filename = reqwest::Url::parse(&url)
            .ok()
            .map(|u| {
                let segment = last_segment(u.path()).to_owned();
                percent_decode(&segment).unwrap_or(segment)
            })
            .unwrap_or_default();
        let url_derived_filename = !filename.is_empty();
        Self { filename, content: Content::Url(url), content_type: None, content_id: None, url_derived_filename }
    }

    /// Sets the filename.
    #[must_use]
    pub fn with_filename(mut self, filename: impl Into<String>) -> Self {
        self.filename = filename.into();
        self.url_derived_filename = false;
        self
    }

    /// Sets the MIME type, such as `application/pdf`.
    #[must_use]
    pub fn with_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    /// Sets a unique inline Content-ID for this email, such as `logo` or `logo@example.com`.
    /// Use 1 to 78 characters without angle brackets or the `cid:` prefix. Reference it in HTML as `cid:logo`.
    #[must_use]
    pub fn with_content_id(mut self, content_id: impl Into<String>) -> Self {
        self.content_id = Some(content_id.into());
        self
    }

    /// The filename.
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// The MIME type, when set.
    pub fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    /// The bare inline Content-ID, when set.
    pub fn content_id(&self) -> Option<&str> {
        self.content_id.as_deref()
    }

    /// The base64 content; `None` for a URL attachment not downloaded yet.
    pub fn content(&self) -> Option<&str> {
        match &self.content {
            Content::Base64(content) => Some(content),
            Content::Url(_) => None,
        }
    }

    /// The URL of an attachment downloaded when the email is sent.
    pub fn url(&self) -> Option<&str> {
        match &self.content {
            Content::Url(url) => Some(url),
            Content::Base64(_) => None,
        }
    }

    pub(crate) fn is_pending(&self) -> bool {
        matches!(self.content, Content::Url(_))
    }

    /// Checks the attachment has a filename and downloads a URL attachment (no-op for the others).
    pub(crate) async fn resolve(&mut self, client: &Client, timeout: Duration) -> Result<()> {
        if self.filename.is_empty() {
            return Err(Error::invalid_attachment("An attachment needs a filename."));
        }
        if let Content::Url(url) = &self.content {
            let parsed = reqwest::Url::parse(url)
                .ok()
                .filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
                .ok_or_else(|| {
                    Error::invalid_attachment(format!(
                        "The attachment URL {} is not an absolute URL.",
                        shown_raw_url(url)
                    ))
                })?;
            let shown = shown_url(&parsed);
            let failed = |e: reqwest::Error| {
                if e.is_timeout() {
                    Error::Timeout {
                        message: format!("Downloading the attachment {shown} took over {} ms.", timeout.as_millis()),
                    }
                } else {
                    Error::InvalidAttachment {
                        message: format!("Could not fetch the attachment {shown}."),
                        source: None,
                    }
                }
            };
            // No API key on this request: the URL is someone else's. Redirects are followed one hop at a time here.
            let mut chain = vec![parsed];
            let mut response = loop {
                let current = chain.last().expect("non-empty redirect chain").clone();
                let resp = client.downloader().get(current.clone()).timeout(timeout).send().await.map_err(failed)?;
                if resp.url() != &current {
                    return Err(Error::invalid_attachment(format!(
                        "Could not fetch the attachment {shown}: the download_client followed a redirect itself; build it with reqwest::redirect::Policy::none()."
                    )));
                }
                if resp.status().is_redirection() {
                    if let Some(location) = resp.headers().get(reqwest::header::LOCATION) {
                        let raw_loc = location.to_str().map_err(|_| {
                            Error::invalid_attachment(format!(
                                "Could not fetch the attachment {shown}: it redirects to an invalid URL."
                            ))
                        })?;
                        let next = current.join(raw_loc.trim()).map_err(|_| {
                            Error::invalid_attachment(format!(
                                "Could not fetch the attachment {shown}: it redirects to an invalid URL."
                            ))
                        })?;
                        if let Some(refusal) = redirect_refusal(&chain, &next) {
                            return Err(Error::invalid_attachment(format!(
                                "Could not fetch the attachment {shown}: {refusal}."
                            )));
                        }
                        chain.push(next);
                        continue;
                    }
                }
                break resp;
            };
            if !response.status().is_success() {
                return Err(Error::invalid_attachment(format!(
                    "Could not fetch the attachment {shown}: HTTP {}.",
                    response.status().as_u16()
                )));
            }
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(';').next())
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned);
            let too_large = || {
                Error::invalid_attachment(format!(
                    "The attachment {shown} is over 3 MB, the most the API accepts for the attachments of one email."
                ))
            };
            if response.content_length().is_some_and(|length| length > MAX_DOWNLOAD_BYTES) {
                return Err(too_large());
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(failed)? {
                if (bytes.len() + chunk.len()) as u64 > MAX_DOWNLOAD_BYTES {
                    return Err(too_large());
                }
                bytes.extend_from_slice(&chunk);
            }
            self.content = Content::Base64(BASE64.encode(&bytes));
            if self.content_type.is_none() {
                self.content_type = content_type;
            }
        }
        Ok(())
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = input.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Downloads every URL attachment of these emails.
pub(crate) async fn resolve_all<'a>(
    client: &Client,
    timeout: Duration,
    attachments: impl Iterator<Item = &'a mut Attachment>,
) -> Result<()> {
    for attachment in attachments {
        attachment.resolve(client, timeout).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_form() {
        let a = Attachment::from_bytes("hello.txt", b"hello").with_content_type("text/plain");
        assert_eq!(
            serde_json::to_value(&a).unwrap(),
            serde_json::json!({"filename": "hello.txt", "content": "aGVsbG8=", "content_type": "text/plain"})
        );
        let back: Attachment = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a);
        assert!(serde_json::to_value(Attachment::from_url("https://x.test/a.pdf")).is_err());
    }

    #[test]
    fn redirects_never_leave_https() {
        let url = |u: &str| reqwest::Url::parse(u).unwrap();
        assert!(redirect_allowed(&url("http://a.test/x"), &url("https://b.test/x")));
        assert!(redirect_allowed(&url("https://a.test/x"), &url("https://b.test/x")));
        assert!(redirect_allowed(&url("http://a.test/x"), &url("http://b.test/x")));
        assert!(!redirect_allowed(&url("https://a.test/x"), &url("http://b.test/x")));
        assert!(!redirect_allowed(&url("http://a.test/x"), &url("file:///etc/passwd")));
        assert!(!redirect_allowed(&url("https://a.test/x"), &url("ftp://b.test/x")));
    }

    #[test]
    fn the_policy_judges_the_hop_from_the_last_url() {
        let url = |u: &str| reqwest::Url::parse(u).unwrap();
        // http, then https: going back to http is a downgrade, whatever the first URL was.
        let chain = [url("http://a.test/start"), url("https://b.test/hop")];
        let refusal = redirect_refusal(&chain, &url("http://c.test/x")).unwrap();
        assert_eq!(refusal, "it redirects from https to http");
        assert_eq!(redirect_refusal(&chain, &url("https://c.test/x")), None);
        let chain = [url("https://a.test/start"), url("http://b.test/hop")];
        assert_eq!(redirect_refusal(&chain, &url("http://c.test/x")), None);

        let hops: Vec<_> = (0..=MAX_REDIRECTS).map(|i| url(&format!("https://a.test/{i}"))).collect();
        assert_eq!(redirect_refusal(&hops[..MAX_REDIRECTS], &url("https://a.test/next")), None);
        assert_eq!(redirect_refusal(&hops, &url("https://a.test/next")).as_deref(), Some("too many redirects"));
    }

    #[test]
    fn url_filenames() {
        assert_eq!(Attachment::from_url("https://acme.com/files/Q4%20report.pdf?sig=1").filename(), "Q4 report.pdf");
        assert_eq!(Attachment::from_url("https://acme.com/").filename(), "");
        assert_eq!(Attachment::from_url("not a url").filename(), "");
    }
}
