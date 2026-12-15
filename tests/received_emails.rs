mod common;

use common::{Reply, Stub};
use isent::{ListReceivedEmailsParams, RequestOptions, SandboxEventType, SimulateEmailRequest};
use serde_json::json;

#[tokio::test]
async fn received_email_pages_preserve_filters_and_only_change_the_cursor() {
    let stub = Stub::start();
    stub.reply(Reply::json(
        200,
        json!({"object":"list","has_more":true,"data":[{
            "object":"email","id":"em_1","direction":"inbound","domain_id":null,
            "from":"sender@example.com","to":["me@example.com"],"subject":"Hi",
            "envelope_recipient":null,"received_at":"2026-01-01T00:00:00Z"
        }]}),
    ));
    stub.reply(Reply::json(200, json!({"object":"list","has_more":false,"data":[]})));
    let params = ListReceivedEmailsParams::default()
        .recipient("me+1@example.com")
        .domain_id("dom_1")
        .query("a & b")
        .limit(1)
        .after("em_0");
    let mut rows = stub.client().received_emails().iterate(params);
    assert_eq!(rows.next().await.unwrap().unwrap().id, "em_1");
    assert!(rows.next().await.is_none());
    let requests = stub.requests();
    assert_eq!(requests.len(), 2);
    let filters = "recipient=me%2B1%40example.com&domain_id=dom_1&query=a+%26+b&limit=1";
    assert_eq!(requests[0].target, format!("/received-emails?{filters}&after=em_0"));
    assert_eq!(requests[1].target, format!("/received-emails?{filters}&after=em_1"));
}

#[tokio::test]
async fn received_email_keeps_headers_and_unavailable_attachment_metadata() {
    let stub = Stub::start();
    stub.reply(Reply::json(
        200,
        json!({
            "object":"email","id":"em_1","direction":"inbound","domain_id":null,
            "from":"sender@example.com","to":[],"subject":"Hi","envelope_recipient":"me@example.com",
            "received_at":"2026-01-01T00:00:00Z","cc":[],"reply_to":[],"text":"Reply","html":null,
            "headers":{"X-Example":"value"},"message_id":null,"in_reply_to":"<parent@example.com>","error":null,
            "attachments":[{"id":null,"filename":"image.png","content_type":"image/png","size":8,
                "content_id":null,"disposition":null,"available":false}]
        }),
    ));
    let detail = stub.client().received_emails().get("em/1").await.unwrap();
    assert_eq!(stub.last().path(), "/received-emails/em%2F1");
    assert_eq!(detail.headers["X-Example"], "value");
    assert_eq!(detail.text.as_deref(), Some("Reply"));
    assert_eq!(detail.html, None);
    assert_eq!(detail.attachments[0].id, None);
    assert!(!detail.attachments[0].available);
}

#[tokio::test]
async fn downloads_preserve_binary_and_empty_bodies_headers_and_request_options() {
    let stub = Stub::start();
    let bytes = [0, 255, 128, b'\n', 0];
    stub.reply(Reply::binary(200, &bytes).header("content-disposition", "attachment; filename=test.bin"));
    stub.reply(Reply::binary(200, &[]));
    let options = RequestOptions::new().header("x-trace", "unit");
    let attachments = stub.client().received_emails().with_options(options).attachments();
    let file = attachments.download("em/a", "att ?#%").await.unwrap();
    assert_eq!(file.as_slice(), &bytes);
    assert_eq!(file.header("content-disposition"), Some("attachment; filename=test.bin"));
    let request = stub.last();
    assert_eq!(request.target, "/received-emails/em%2Fa/attachments/att%20%3F%23%25");
    assert_eq!(request.header("accept"), Some("application/octet-stream"));
    assert_eq!(request.header("x-trace"), Some("unit"));
    assert!(attachments.download("em_1", "att_2").await.unwrap().is_empty());
    assert!(attachments.download("..", "att_1").await.is_err());
    assert!(attachments.download("em_1", ".").await.is_err());
    assert_eq!(stub.requests().len(), 2);
}

#[tokio::test]
async fn download_retries_transient_responses_and_preserves_json_errors() {
    let stub = Stub::start();
    stub.reply(Reply::error(429, "rate_limit_exceeded").header("retry-after", "0"));
    stub.reply(Reply::error(404, "not_found").header("x-request-id", "req_1"));
    let error = stub.client().received_emails().attachments().download("em_1", "att_1").await.unwrap_err();
    assert_eq!(stub.requests().len(), 2);
    assert_eq!(error.name(), "not_found");
    assert_eq!(error.status_code(), Some(404));
    assert_eq!(error.request_id(), Some("req_1"));
}

#[tokio::test]
async fn sandbox_renders_variables_and_returns_the_simulated_event_without_sending() {
    let stub = Stub::start();
    stub.reply(Reply::json(
        200,
        json!({
            "id":"em_test_1","preview":{"subject":"Welcome","html":null,"text":"Hi Ana"},
            "event":{"type":"email.delivered","created_at":"2026-01-01T00:00:00Z","data":{"email_id":"em_test_1"}}
        }),
    ));
    let request =
        SimulateEmailRequest::new("a@example.com", "b@example.com", "Welcome", SandboxEventType::EmailDelivered)
            .text("Hi {{firstName}}")
            .variable("firstName", "Ana");
    let sample = stub.client().emails().simulate(&request).await.unwrap();
    let sent = stub.last();
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.path(), "/sandbox/emails");
    assert_eq!(sent.header("idempotency-key"), None);
    assert_eq!(
        sent.json(),
        json!({"from":"a@example.com","to":["b@example.com"],"subject":"Welcome","text":"Hi {{firstName}}",
            "event":"email.delivered","variables":{"firstName":"Ana"}})
    );
    assert_eq!(sample.preview.text.as_deref(), Some("Hi Ana"));
    assert_eq!(sample.preview.html, None);
    assert_eq!(sample.event.r#type, SandboxEventType::EmailDelivered);
    assert_eq!(sample.event.data["email_id"], "em_test_1");
}
