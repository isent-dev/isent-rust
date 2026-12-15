//! Attachments: bytes, files, readers, streams and URLs, sent as base64.

mod common;

use std::time::Duration;

use common::{Reply, Stub};
use isent::{Attachment, EmailAttachment, Error, RequestOptions, SendEmailRequest};
use serde_json::json;

fn ok_id() -> Reply {
    Reply::json(200, json!({"id": "em_1"}))
}

#[tokio::test]
async fn bytes_files_readers_and_streams_are_sent_as_base64() {
    let dir = std::env::temp_dir().join(format!("isent-attachments-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("report.csv");
    std::fs::write(&path, "a,b\n1,2\n").unwrap();

    let chunks = futures_util::stream::iter(vec![Ok::<_, std::io::Error>(b"hel".to_vec()), Ok(b"lo".to_vec())]);
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Files").text("See attached").attachments([
        Attachment::from_bytes("hello.txt", b"hello").with_content_type("text/plain"),
        Attachment::from_path(&path).unwrap(),
        Attachment::from_reader("reader.txt", &b"hello"[..]).unwrap(),
        Attachment::from_stream("stream.txt", chunks).await.unwrap(),
        Attachment::new("pre.txt", "aGVsbG8="),
    ]);
    let stub = Stub::start();
    stub.reply(ok_id());
    stub.client().emails().send(&email).await.unwrap();
    assert_eq!(
        stub.last().json()["attachments"],
        json!([
            {"filename": "hello.txt", "content": "aGVsbG8=", "content_type": "text/plain"},
            {"filename": "report.csv", "content": "YSxiCjEsMgo="},
            {"filename": "reader.txt", "content": "aGVsbG8="},
            {"filename": "stream.txt", "content": "aGVsbG8="},
            {"filename": "pre.txt", "content": "aGVsbG8="},
        ])
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn inline_content_ids_survive_serialization_and_url_resolution() {
    let files = Stub::with_handler(|_| Reply::raw(200, "abc").header("content-type", "image/png"));
    let plain = Attachment::from_bytes("logo.png", b"abc").with_content_type("image/png");
    let inline = plain.clone().with_content_id("logo");
    assert_eq!(plain.content_id(), None);
    assert_ne!(plain, inline);
    let restored: Attachment = serde_json::from_value(serde_json::to_value(&inline).unwrap()).unwrap();
    assert_eq!(restored.content_id(), Some("logo"));
    assert_eq!(restored, inline);

    let banner = Attachment::from_url(format!("{}/banner.png", files.url)).with_content_id("banner@example.com");
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Images")
        .html(r#"<img src="cid:logo"><img src="cid:banner@example.com">"#)
        .attachments([inline, banner, Attachment::new("note.txt", "YWJj")]);
    let api = Stub::start();
    api.reply(ok_id());
    api.client().emails().send(&email).await.unwrap();
    assert_eq!(
        api.last().json()["attachments"],
        json!([
            {"filename":"logo.png","content":"YWJj","content_type":"image/png","content_id":"logo"},
            {"filename":"banner.png","content":"YWJj","content_type":"image/png","content_id":"banner@example.com"},
            {"filename":"note.txt","content":"YWJj"}
        ])
    );
}

#[test]
fn sent_attachment_metadata_preserves_content_type_and_optional_content_id() {
    let legacy = json!({"filename":"note.txt","contentType":"text/plain","size":3});
    let plain: EmailAttachment = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(plain.content_id, None);
    assert_eq!(serde_json::to_value(plain).unwrap(), legacy);

    let data = json!({"filename":"logo.png","contentType":"image/png","content_id":"logo","size":3});
    let inline: EmailAttachment = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(inline.content_type, "image/png");
    assert_eq!(inline.content_id.as_deref(), Some("logo"));
    assert_eq!(serde_json::to_value(inline).unwrap(), data);
}

#[tokio::test]
async fn read_failures_are_invalid_attachment() {
    let error = Attachment::from_path("/no/such/file.pdf").unwrap_err();
    assert_eq!(error.name(), "invalid_attachment");
    assert!(error.to_string().contains("/no/such/file.pdf"));

    let broken = futures_util::stream::iter(vec![Ok(b"a".to_vec()), Err(std::io::Error::other("disk gone"))]);
    let error = Attachment::from_stream("x.bin", broken).await.unwrap_err();
    assert!(matches!(error, Error::InvalidAttachment { .. }));
    assert!(error.to_string().contains("disk gone"));
}

#[tokio::test]
async fn a_url_is_downloaded_when_the_email_is_sent_without_the_api_key() {
    let files =
        Stub::with_handler(|_| Reply::raw(200, "%PDF").header("content-type", "application/pdf; charset=binary"));
    let api = Stub::start();
    api.reply(ok_id());
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Invoice")
        .text("Attached")
        .attachments([Attachment::from_url(format!("{}/files/Invoice%2012.pdf", files.url))]);
    api.client().emails().send(&email).await.unwrap();
    assert_eq!(
        api.last().json()["attachments"],
        json!([{"filename": "Invoice 12.pdf", "content": "JVBERg==", "content_type": "application/pdf"}])
    );
    let download = files.last();
    assert_eq!(download.method, "GET");
    assert_eq!(download.header("authorization"), None);
    // The caller's request is left as it was.
    assert!(email.attachments.as_ref().unwrap()[0].url().is_some());
}

#[tokio::test]
async fn a_failed_download_is_invalid_attachment_and_nothing_is_sent() {
    let files = Stub::with_handler(|_| Reply::error(404, "not_found"));
    let api = Stub::start();
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/gone.pdf", files.url))]);
    let error = api.client().emails().send(&email).await.unwrap_err();
    assert_eq!(error.name(), "invalid_attachment");
    assert!(error.to_string().contains("HTTP 404"), "{error}");
    assert!(api.requests().is_empty());

    for url in ["not a url", "ftp://example.com/a.txt"] {
        let email = email.clone().attachments([Attachment::from_url(url).with_filename("a.txt")]);
        let error = api.client().emails().send(&email).await.unwrap_err();
        assert_eq!(error.name(), "invalid_attachment", "{url}");
    }

    let email = email.clone().attachments([Attachment::from_url(format!("{}/", files.url))]);
    let error = api.client().emails().send(&email).await.unwrap_err();
    assert!(error.to_string().contains("filename"), "{error}");
}

const LIMIT: usize = 3 * 1024 * 1024;

#[tokio::test]
async fn a_download_over_the_api_limit_stops_and_nothing_is_sent() {
    for unsized_body in [false, true] {
        let files = Stub::with_handler(move |_| {
            let reply = Reply::raw(200, &"x".repeat(LIMIT + 1));
            if unsized_body { reply.unsized_body() } else { reply }
        });
        let api = Stub::start();
        let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
            .text("Hi")
            .attachments([Attachment::from_url(format!("{}/big.bin", files.url))]);
        let error = api.client().emails().send(&email).await.unwrap_err();
        assert_eq!(error.name(), "invalid_attachment");
        assert!(error.to_string().contains("over 3 MB"), "{error}");
        assert!(api.requests().is_empty());
    }
}

#[tokio::test]
async fn a_download_at_the_api_limit_is_sent() {
    let files = Stub::with_handler(|_| Reply::raw(200, &"x".repeat(LIMIT)).unsized_body());
    let api = Stub::start();
    api.reply(ok_id());
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/exact.bin", files.url))]);
    api.client().emails().send(&email).await.unwrap();
    let content = api.last().json()["attachments"][0]["content"].as_str().unwrap().len();
    assert_eq!(content, LIMIT.div_ceil(3) * 4);
}

#[tokio::test]
async fn redirects_are_followed_up_to_ten() {
    let files = Stub::with_handler(|request| match request.path() {
        "/start.pdf" => Reply::raw(302, "").header("location", "/next.pdf"),
        "/next.pdf" => Reply::raw(200, "%PDF"),
        _ => Reply::raw(301, "").header("location", "/loop"),
    });
    let api = Stub::start();
    api.reply(ok_id());
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/start.pdf", files.url))]);
    api.client().emails().send(&email).await.unwrap();
    assert_eq!(api.last().json()["attachments"][0]["content"], "JVBERg==");

    let before = files.requests().len();
    let email = email.clone().attachments([Attachment::from_url(format!("{}/loop", files.url))]);
    let error = api.client().emails().send(&email).await.unwrap_err();
    assert_eq!(error.name(), "invalid_attachment");
    assert!(error.to_string().contains("too many redirects"), "{error}");
    assert_eq!(files.requests().len() - before, 11);
}

// reqwest stops at a redirect to a scheme it cannot fetch, before the download's redirect policy sees it. The policy's
// own refusal (https to http) is covered in src/attachment.rs.
#[tokio::test]
async fn a_redirect_to_a_non_http_scheme_is_not_followed() {
    let files = Stub::with_handler(|_| Reply::raw(302, "").header("location", "file:///etc/passwd"));
    let api = Stub::start();
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/a.pdf", files.url))]);
    let error = api.client().emails().send(&email).await.unwrap_err();
    assert_eq!(error.name(), "invalid_attachment");
    assert!(error.to_string().contains("redirects from http to file"), "{error}");
    assert!(api.requests().is_empty());
    assert_eq!(files.requests().len(), 1);
}

#[tokio::test]
async fn a_download_honours_the_calls_timeout() {
    let files = Stub::with_handler(|_| Reply::raw(200, "slow").delay(Duration::from_millis(800)));
    let api = Stub::start();
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/slow.txt", files.url))]);
    let error = api
        .client()
        .emails()
        .with_options(RequestOptions::new().timeout(Duration::from_millis(100)))
        .send(&email)
        .await
        .unwrap_err();
    assert_eq!(error.name(), "timeout");
    assert!(error.to_string().contains(&files.url));
    assert!(!error.to_string().contains("slow.txt"));
    assert!(api.requests().is_empty());
}

#[tokio::test]
async fn download_errors_redact_signed_query_userinfo_and_fragment() {
    let files = Stub::with_handler(|_| Reply::raw(403, "forbidden"));
    let api = Stub::start();
    let signed = format!(
        "{}/dl/tok_path_secret/report.pdf?X-Amz-Signature=secret_sig#frag",
        files.url.replacen("http://", "http://user:pass@", 1)
    );
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(signed)]);
    let error = api.client().emails().send(&email).await.unwrap_err();
    assert_eq!(error.name(), "invalid_attachment");
    assert!(std::error::Error::source(&error).is_none());
    let text = error.to_string();
    assert!(text.contains(&files.url), "{text}");
    assert!(!text.contains("tok_path_secret"), "{text}");
    assert!(!text.contains("/report.pdf"), "{text}");
    assert!(!text.contains("secret_sig"), "{text}");
    assert!(!text.contains("user:pass"), "{text}");
    assert!(!text.contains("#frag"), "{text}");
    let transport_email =
        SendEmailRequest::new("a@acme.com", "b@example.com", "Hi").text("Hi").attachments([Attachment::from_url(
            "http://user:pass@127.0.0.1:1/dl/tok_path_secret/report.pdf?X-Amz-Signature=secret_sig#frag",
        )]);
    let transport_err = api.client().emails().send(&transport_email).await.unwrap_err();
    assert_eq!(transport_err.name(), "invalid_attachment");
    assert!(std::error::Error::source(&transport_err).is_none());
    let transport_text = transport_err.to_string();
    assert!(!transport_text.contains("tok_path_secret"), "{transport_text}");
    assert!(!transport_text.contains("secret_sig"), "{transport_text}");
    assert!(!transport_text.contains("user:pass"), "{transport_text}");
    for bad in ["ftp://user:pass@files.example/a.pdf?sig=secret_sig", "http://user:pass@[::1?sig=secret_sig"] {
        let bad_email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
            .text("Hi")
            .attachments([Attachment::from_url(bad).with_filename("a.pdf")]);
        let bad_err = api.client().emails().send(&bad_email).await.unwrap_err().to_string();
        assert!(bad_err.contains("<invalid-url>"), "{bad_err}");
        assert!(!bad_err.contains("files.example"), "{bad_err}");
        assert!(!bad_err.contains("user:pass"), "{bad_err}");
        assert!(!bad_err.contains("secret_sig"), "{bad_err}");
    }

    let signed_att = Attachment::from_url(
        "https://user:pass@files.example.com/dl/tok_path_secret/tok_final_segment?X-Amz-Signature=secret_sig#frag",
    );
    assert_eq!(signed_att.filename(), "tok_final_segment");
    let signed_dbg = format!("{signed_att:?}");
    assert!(signed_dbg.contains("https://files.example.com"), "{signed_dbg}");
    assert!(signed_dbg.contains("[from-url]"), "{signed_dbg}");
    assert!(!signed_dbg.contains("tok_path_secret"), "{signed_dbg}");
    assert!(!signed_dbg.contains("tok_final_segment"), "{signed_dbg}");
    assert!(!signed_dbg.contains("secret_sig"), "{signed_dbg}");
    assert!(!signed_dbg.contains("user:pass"), "{signed_dbg}");
    assert!(!signed_dbg.contains("#frag"), "{signed_dbg}");

    let named_att = signed_att.with_filename("report.pdf");
    let named_dbg = format!("{named_att:?}");
    assert!(named_dbg.contains("report.pdf"), "{named_dbg}");
    assert!(!named_dbg.contains("tok_final_segment"), "{named_dbg}");
    assert!(!named_dbg.contains("secret_sig"), "{named_dbg}");

    let bad_dbg = format!("{:?}", Attachment::from_url("ftp://user:pass@files.example.com/a.pdf?sig=secret_sig"));
    assert!(bad_dbg.contains("<invalid-url>"), "{bad_dbg}");
    assert!(!bad_dbg.contains("user:pass"), "{bad_dbg}");
    assert!(!bad_dbg.contains("secret_sig"), "{bad_dbg}");

    let bytes_dbg = format!("{:?}", Attachment::from_bytes("secret.txt", "top_secret_bytes"));
    assert!(bytes_dbg.contains("<24 base64 chars>"), "{bytes_dbg}");
    assert!(!bytes_dbg.contains("top_secret_bytes"), "{bytes_dbg}");
    assert!(!bytes_dbg.contains("dG9wX3NlY3JldF9ieXRlcw=="), "{bytes_dbg}");
}

#[tokio::test]
async fn custom_api_http_client_is_never_reused_for_downloads_and_auto_redirect_download_client_is_refused() {
    let files = Stub::with_handler(|request| {
        assert!(request.header("x-api-only").is_none());
        if request.path() == "/redir.pdf" {
            Reply::raw(302, "").header("location", "/doc.pdf")
        } else {
            Reply::raw(200, "%PDF")
        }
    });
    let api = Stub::start();
    api.reply(ok_id());
    let mut default_headers = reqwest::header::HeaderMap::new();
    default_headers.insert("x-api-only", reqwest::header::HeaderValue::from_static("secret"));
    let api_http = reqwest::Client::builder()
        .default_headers(default_headers)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    // Even without .download_client(...), the API http_client is never used to fetch attachment URLs.
    let client = isent::Client::builder()
        .api_key("is_test_key")
        .base_url(&api.url)
        .http_client(api_http.clone())
        .build()
        .unwrap();
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/redir.pdf", files.url))]);
    client.emails().send(&email).await.unwrap();
    assert_eq!(api.last().header("x-api-only"), Some("secret"));

    // Even if a caller passes a reqwest::ClientBuilder configured with automatic redirects to .download_client(...),
    // ClientBuilder::build overrides Policy::none() at construction time so every redirect hop is checked by the SDK
    // before contact (an allowed hop limit or disallowed scheme is enforced before contacting the target).
    let target_never_contacted = Stub::with_handler(|_| {
        panic!("automatic redirect hop must never be contacted before SDK check");
    });
    let hop_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let hop_count_clone = hop_count.clone();
    let forbidden_target = target_never_contacted.url.clone();
    let redirector = Stub::with_handler(move |request| {
        assert!(request.header("x-api-only").is_none());
        if request.path() == "/bad-scheme.pdf" {
            Reply::raw(302, "").header("location", "file:///etc/passwd")
        } else {
            let n = hop_count_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if n < 10 {
                Reply::raw(302, "").header("location", "/loop.pdf")
            } else {
                Reply::raw(302, "").header("location", &format!("{forbidden_target}/never.pdf"))
            }
        }
    });
    let custom_dl_builder = reqwest::Client::builder().redirect(reqwest::redirect::Policy::limited(5));
    let enforced_client = isent::Client::builder()
        .api_key("is_test_key")
        .base_url(&api.url)
        .http_client(api_http)
        .download_client(custom_dl_builder)
        .build()
        .unwrap();
    let disallowed_email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/bad-scheme.pdf", redirector.url))]);
    let refused = enforced_client.emails().send(&disallowed_email).await.unwrap_err();
    assert_eq!(refused.name(), "invalid_attachment");
    assert!(refused.to_string().contains("redirects from http to file"), "{refused}");

    let loop_email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .attachments([Attachment::from_url(format!("{}/loop.pdf", redirector.url))]);
    let too_many = enforced_client.emails().send(&loop_email).await.unwrap_err();
    assert_eq!(too_many.name(), "invalid_attachment");
    assert!(too_many.to_string().contains("too many redirects"), "{too_many}");
    assert!(target_never_contacted.requests().is_empty());
}
