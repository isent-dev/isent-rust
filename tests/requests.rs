//! The HTTP core: headers, errors, retries, timeouts and idempotency keys.

mod common;

use std::time::{Duration, Instant, SystemTime};

use common::{Reply, Stub};
use isent::{BatchEmailRequest, Client, Error, ErrorName, RequestOptions, SendEmailRequest, SendEventRequest};
use serde_json::json;

fn email() -> SendEmailRequest {
    SendEmailRequest::new("a@acme.com", "b@example.com", "Hi").text("Hi")
}

fn batch_email() -> BatchEmailRequest {
    BatchEmailRequest::new("a@acme.com", "b@example.com", "Hi").text("Hi")
}

fn ok_id() -> Reply {
    Reply::json(200, json!({"id": "em_1"}))
}

fn is_uuid_v7(key: &str) -> bool {
    key.len() == 36 && &key[14..15] == "7" && key.chars().filter(|c| *c == '-').count() == 4
}

// ---------- errors ----------

#[tokio::test]
async fn empty_and_dot_ids_are_refused_before_any_request() {
    let stub = Stub::start();
    let client = stub.client();
    for id in ["", ".", ".."] {
        let error = client.domains().get(id).await.unwrap_err();
        assert_eq!(error.name(), "invalid_config", "{id:?}");
        assert!(matches!(error, Error::Config { .. }));
        let error = client.webhooks().deliveries().replay("wh_1", id).await.unwrap_err();
        assert_eq!(error.name(), "invalid_config", "{id:?}");
        let error = client.contacts().topics().list(id).await.unwrap_err();
        assert_eq!(error.name(), "invalid_config", "{id:?}");
    }
    assert!(stub.requests().is_empty());
    client.domains().get("...").await.unwrap_err();
    assert_eq!(stub.last().path(), "/domains/...");
}

#[tokio::test]
async fn an_api_error_carries_name_message_status_request_id_and_headers() {
    let stub = Stub::start();
    stub.reply(
        Reply::json(404, json!({"statusCode": 0, "name": "not_found", "message": "No such domain."}))
            .header("x-request-id", "req_1")
            .header("x-vercel-id", "vercel_1")
            .header("ratelimit-remaining", "9"),
    );
    let error = stub.client().domains().get("dom_x").await.unwrap_err();
    let Error::Api { name, message, status_code, request_id, headers } = &error else { panic!("{error:?}") };
    assert_eq!(*name, ErrorName::NotFound);
    assert_eq!(message, "No such domain.");
    assert_eq!(*status_code, 404, "the HTTP status, not the body's");
    assert_eq!(request_id.as_deref(), Some("req_1"));
    assert_eq!(headers.get("ratelimit-remaining").unwrap(), "9");
    assert_eq!(error.name(), "not_found");
    assert_eq!(error.status_code(), Some(404));
    assert_eq!(error.request_id(), Some("req_1"));
    assert_eq!(error.to_string(), "not_found: No such domain. (HTTP 404)");
}

#[tokio::test]
async fn the_request_id_falls_back_to_x_vercel_id_and_unknown_names_are_kept() {
    let stub = Stub::start();
    stub.reply(Reply::error(403, "brand_new_error").header("x-vercel-id", "vercel_1"));
    let error = stub.client().domains().list().await.unwrap_err();
    assert_eq!(error.request_id(), Some("vercel_1"));
    assert_eq!(error.name(), "brand_new_error");
    assert!(matches!(&error, Error::Api { name: ErrorName::Unknown(n), .. } if n == "brand_new_error"));
}

#[tokio::test]
async fn every_api_error_name_maps_to_its_status() {
    let cases = [
        (400, "validation_error"),
        (401, "invalid_api_key"),
        (401, "missing_api_key"),
        (401, "restricted_api_key"),
        (403, "forbidden"),
        (403, "plan_limit_reached"),
        (403, "invalid_from_address"),
        (404, "not_found"),
        (409, "conflict"),
        (409, "invalid_idempotent_request"),
        (409, "concurrent_idempotent_requests"),
        (422, "validation_error"),
        (422, "invalid_scheduled_at"),
        (429, "rate_limit_exceeded"),
        (429, "daily_quota_exceeded"),
        (500, "internal_server_error"),
        (501, "not_implemented"),
    ];
    for (status, name) in cases {
        let stub = Stub::start();
        stub.reply(Reply::error(status, name));
        let client = stub.builder().max_retries(0).build().unwrap();
        let error = client.domains().list().await.unwrap_err();
        assert_eq!((error.name(), error.status_code()), (name, Some(status)));
        assert!(!matches!(&error, Error::Api { name: ErrorName::Unknown(_), .. }), "{name} is known");
    }
}

#[tokio::test]
async fn an_error_without_an_error_body_is_unknown_error() {
    let stub = Stub::start();
    stub.reply(Reply::raw(502, "<html>Bad gateway</html>").header("x-request-id", "req_2"));
    let client = stub.builder().max_retries(0).build().unwrap();
    let error = client.domains().list().await.unwrap_err();
    assert_eq!(error.name(), "unknown_error");
    assert_eq!(error.status_code(), Some(502));
    assert_eq!(error.request_id(), Some("req_2"));
    assert!(error.headers().is_some());
}

#[tokio::test]
async fn a_success_that_is_not_json_is_unknown_error() {
    let stub = Stub::start();
    stub.reply(Reply::raw(200, "not json"));
    let error = stub.client().domains().list().await.unwrap_err();
    assert_eq!((error.name(), error.status_code()), ("unknown_error", Some(200)));
    stub.reply(Reply::json(200, json!({"unexpected": true})));
    let error = stub.client().domains().list().await.unwrap_err();
    assert_eq!(error.name(), "unknown_error");
    assert_eq!(stub.requests().len(), 2, "not retried");
}

// ---------- the client ----------

#[test]
fn a_missing_key_is_missing_api_key() {
    for key in ["", "   "] {
        let error = Client::new(key).unwrap_err();
        assert!(matches!(error, Error::MissingApiKey));
        assert_eq!(error.name(), "missing_api_key");
        assert!(error.to_string().contains("ISENT_API_KEY"));
    }
}

#[test]
fn bad_settings_are_invalid_config() {
    let error = Client::builder().api_key("k").base_url("ftp://example.com").build().unwrap_err();
    assert_eq!(error.name(), "invalid_config");
    let error = Client::builder().api_key("k").header("bad header", "x").build().unwrap_err();
    assert_eq!(error.name(), "invalid_config");
    let error = Client::builder().api_key("k\n").build().unwrap_err();
    assert_eq!(error.name(), "invalid_config");
}

#[test]
fn the_default_base_url_and_debug_without_the_key() {
    let client = Client::builder().api_key("is_live_secret").base_url("https://api.isent.dev/v1///").build().unwrap();
    assert_eq!(client.base_url(), "https://api.isent.dev/v1");
    assert!(!format!("{client:?}").contains("is_live_secret"));
    assert!(!format!("{:?}", Client::builder().api_key("is_live_secret")).contains("is_live_secret"));
}

/// Runs in a child process: environment variables are process-wide.
#[test]
#[ignore = "run by environment_variables_configure_the_client in a child process"]
fn child_reads_the_environment() {
    let client = Client::from_env().unwrap();
    assert_eq!(client.base_url(), std::env::var("EXPECT_BASE_URL").unwrap());
    let error = Client::builder().build();
    assert!(error.is_ok());
}

#[test]
fn environment_variables_configure_the_client() {
    let exe = std::env::current_exe().unwrap();
    let run = |envs: &[(&str, &str)]| {
        let mut command = std::process::Command::new(&exe);
        command.args(["--exact", "child_reads_the_environment", "--ignored", "--test-threads=1"]);
        command.env_remove("ISENT_API_KEY").env_remove("ISENT_BASE_URL");
        for (k, v) in envs {
            command.env(k, v);
        }
        command.output().unwrap()
    };
    let output = run(&[
        ("ISENT_API_KEY", "is_test_env"),
        ("ISENT_BASE_URL", "http://localhost:9/v1/"),
        ("EXPECT_BASE_URL", "http://localhost:9/v1"),
    ]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    let output = run(&[("ISENT_API_KEY", "is_test_env"), ("EXPECT_BASE_URL", "https://api.isent.dev/v1")]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    let output = run(&[("EXPECT_BASE_URL", "https://api.isent.dev/v1")]);
    assert!(!output.status.success(), "no key: from_env fails");
    assert!(String::from_utf8_lossy(&output.stdout).contains("MissingApiKey"));
}

#[tokio::test]
async fn client_and_call_headers_are_sent_and_the_key_wins() {
    let stub = common::spec_stub();
    let client = stub.builder().header("X-Team", "acme").header("Authorization", "Bearer nope").build().unwrap();
    client
        .domains()
        .with_options(RequestOptions::new().header("X-Trace", "t1").header("x-team", "override"))
        .list()
        .await
        .unwrap();
    let request = stub.last();
    assert_eq!(request.header("x-team"), Some("override"));
    assert_eq!(request.header("x-trace"), Some("t1"));
    assert_eq!(request.header("authorization"), Some("Bearer is_test_unit"));
    assert_eq!(request.header_count("authorization"), 1);
}

#[tokio::test]
async fn response_headers_are_reachable() {
    let stub = Stub::start();
    stub.reply(
        ok_id()
            .header("idempotent-replayed", "true")
            .header("ratelimit-limit", "10")
            .header("ratelimit-remaining", "9")
            .header("ratelimit-reset", "1")
            .header("x-request-id", "req_9"),
    );
    let sent = stub.client().emails().send(&email()).await.unwrap();
    assert_eq!(sent.id, "em_1");
    assert_eq!(sent.status(), 200);
    assert!(sent.idempotent_replayed());
    let rate = sent.rate_limit().unwrap();
    assert_eq!((rate.limit, rate.remaining, rate.reset), (Some(10), Some(9), Some(1)));
    assert_eq!(sent.request_id(), Some("req_9"));
    assert_eq!(sent.header("ratelimit-limit"), Some("10"));
    let (data, status, headers) = sent.into_parts();
    assert_eq!((data.id.as_str(), status), ("em_1", 200));
    assert!(headers.contains_key("ratelimit-reset"));

    stub.reply(ok_id());
    let sent = stub.client().emails().send(&email()).await.unwrap();
    assert!(!sent.idempotent_replayed());
    assert!(sent.rate_limit().is_none());
}

#[tokio::test]
async fn partial_event_acceptance_preserves_started_runs() {
    let stub = Stub::start();
    let run = json!({"object": "automation_run", "id": "run_1", "automation_id": "au_1", "status": "running"});
    stub.reply(Reply::json(
        202,
        json!({"object": "event", "event": "order.paid", "contact_id": "con_1", "runs": [run], "limit_reached": true}),
    ));
    let event = stub.client().events().send(&SendEventRequest::new("order.paid").contact_id("con_1")).await.unwrap();
    assert_eq!(event.limit_reached, Some(true));
    assert_eq!(event.runs[0].id, "run_1");
    assert_eq!(stub.requests().len(), 1);
}

// ---------- idempotency ----------

#[tokio::test]
async fn sends_get_a_generated_uuid_v7_key_once() {
    let stub = Stub::start();
    let client = stub.client();
    stub.reply(ok_id());
    client.emails().send(&email()).await.unwrap();
    stub.reply(Reply::json(200, json!({"data": [{"id": "em_1"}]})));
    client.emails().batch(&[batch_email()]).await.unwrap();
    stub.reply(Reply::json(202, json!({"object": "event", "event": "e", "contact_id": "c", "runs": []})));
    client.events().send(&SendEventRequest::new("signed_up").email("a@b.c")).await.unwrap();
    let keys: Vec<String> = stub.requests().iter().map(|r| r.header("idempotency-key").unwrap().to_owned()).collect();
    assert!(keys.iter().all(|k| is_uuid_v7(k)), "{keys:?}");
    assert!(stub.requests().iter().all(|r| r.header_count("idempotency-key") == 1));
    assert_ne!(keys[0], keys[1]);
}

#[tokio::test]
async fn a_callers_key_is_sent_as_given_from_the_option_or_a_call_header() {
    let stub = Stub::start();
    let client = stub.client();
    stub.reply(ok_id()).reply(ok_id());
    client.emails().with_options(RequestOptions::new().idempotency_key("order-42")).send(&email()).await.unwrap();
    client
        .emails()
        .with_options(RequestOptions::new().header("Idempotency-Key", "order-43"))
        .send(&email())
        .await
        .unwrap();
    let requests = stub.requests();
    assert_eq!(requests[0].header("idempotency-key"), Some("order-42"));
    assert_eq!(requests[1].header("idempotency-key"), Some("order-43"));
    assert!(requests.iter().all(|r| r.header_count("idempotency-key") == 1));
}

#[tokio::test]
async fn a_blank_key_counts_as_none() {
    let stub = Stub::start();
    let client = stub.client();
    stub.reply(ok_id()).reply(ok_id());
    client.emails().with_options(RequestOptions::new().idempotency_key("  ")).send(&email()).await.unwrap();
    client.emails().with_options(RequestOptions::new().header("idempotency-key", "")).send(&email()).await.unwrap();
    for request in stub.requests() {
        assert!(is_uuid_v7(request.header("idempotency-key").unwrap()));
        assert_eq!(request.header_count("idempotency-key"), 1);
    }
}

/// The three operations that take an `Idempotency-Key`.
#[derive(Clone, Copy, Debug)]
enum IdempotentOp {
    EmailsSend,
    EmailsBatch,
    EventsSend,
}

async fn send_idempotent(stub: &Stub, client: &Client, op: IdempotentOp, options: RequestOptions) {
    match op {
        IdempotentOp::EmailsSend => {
            stub.reply(ok_id());
            client.emails().with_options(options).send(&email()).await.unwrap();
        }
        IdempotentOp::EmailsBatch => {
            stub.reply(Reply::json(200, json!({"data": [{"id": "em_1"}]})));
            client.emails().with_options(options).batch(&[batch_email()]).await.unwrap();
        }
        IdempotentOp::EventsSend => {
            stub.reply(Reply::json(202, json!({"object": "event", "event": "e", "contact_id": "c", "runs": []})));
            client
                .events()
                .with_options(options)
                .send(&SendEventRequest::new("signed_up").email("a@b.c"))
                .await
                .unwrap();
        }
    }
}

#[tokio::test]
async fn a_client_wide_idempotency_header_is_never_the_key_of_a_send() {
    for op in [IdempotentOp::EmailsSend, IdempotentOp::EmailsBatch, IdempotentOp::EventsSend] {
        let stub = Stub::start();
        let client = stub.builder().header("Idempotency-Key", "fixed").build().unwrap();
        send_idempotent(&stub, &client, op, RequestOptions::new()).await;
        send_idempotent(&stub, &client, op, RequestOptions::new()).await;
        let keys: Vec<String> =
            stub.requests().iter().map(|r| r.header("idempotency-key").unwrap().to_owned()).collect();
        assert!(keys.iter().all(|k| is_uuid_v7(k)), "{op:?}: {keys:?}");
        assert_ne!(keys[0], keys[1], "{op:?}: each send needs its own key");

        // A per-call header or option replaces the generated key; a blank one counts as none.
        send_idempotent(&stub, &client, op, RequestOptions::new().header("Idempotency-Key", "per-call-header")).await;
        assert_eq!(stub.last().header("idempotency-key"), Some("per-call-header"), "{op:?}");
        send_idempotent(&stub, &client, op, RequestOptions::new().idempotency_key("per-call-option")).await;
        assert_eq!(stub.last().header("idempotency-key"), Some("per-call-option"), "{op:?}");
        send_idempotent(&stub, &client, op, RequestOptions::new().idempotency_key(" ").header("idempotency-key", ""))
            .await;
        assert!(is_uuid_v7(stub.last().header("idempotency-key").unwrap()), "{op:?}");
        assert!(stub.requests().iter().all(|r| r.header_count("idempotency-key") == 1), "{op:?}: sent once");
    }
}

/// Only emails.send, emails.batch and events.send take an `Idempotency-Key`: a client-wide or per-call one is never
/// sent on another operation.
#[tokio::test]
async fn other_operations_never_send_an_idempotency_header() {
    let stub = Stub::start();
    let client = stub.builder().header("Idempotency-Key", "fixed").build().unwrap();
    let _ = client.contacts().create(&isent::CreateContactRequest::new("a@b.c")).await;
    let _ = client.domains().create(&isent::CreateDomainRequest::new("a.com")).await;
    let _ = client.domains().list().await;
    let per_call = RequestOptions::new().header("Idempotency-Key", "per-call");
    let _ = stub.client().contacts().with_options(per_call).create(&isent::CreateContactRequest::new("a@b.c")).await;
    assert_eq!(stub.requests().len(), 4);
    for request in stub.requests() {
        assert_eq!(request.header_count("idempotency-key"), 0, "{}", request.path());
    }
}

#[tokio::test]
async fn other_operations_never_get_a_key() {
    let stub = Stub::start();
    let client = stub.client();
    let options = RequestOptions::new().idempotency_key("ignored");
    let _ = client.contacts().with_options(options.clone()).create(&isent::CreateContactRequest::new("a@b.c")).await;
    let _ = client.broadcasts().with_options(options).send("bc_1", &isent::SendBroadcastRequest::now()).await;
    assert!(stub.requests().iter().all(|r| r.header("idempotency-key").is_none()));
}

// ---------- retries ----------

#[tokio::test]
async fn a_429_is_retried_after_retry_after_with_the_same_key() {
    let stub = Stub::start();
    stub.reply(Reply::error(429, "rate_limit_exceeded").header("retry-after", "1")).reply(ok_id());
    let started = Instant::now();
    let sent = stub.client().emails().send(&email()).await.unwrap();
    assert_eq!(sent.id, "em_1");
    assert!(started.elapsed() >= Duration::from_millis(950), "waited {:?}", started.elapsed());
    let requests = stub.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].header("idempotency-key"), requests[1].header("idempotency-key"));
    assert_eq!(requests[0].body, requests[1].body);
}

#[tokio::test]
async fn retry_after_as_an_http_date() {
    let stub = Stub::start();
    let soon = SystemTime::now() + Duration::from_secs(2);
    let secs = soon.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    let date = http_date(secs);
    stub.reply(Reply::error(503, "internal_server_error").header("retry-after", &date))
        .reply(Reply::json(200, json!({"object": "list", "has_more": false, "data": []})));
    let started = Instant::now();
    stub.client().domains().list().await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(500), "waited {:?}", started.elapsed());
    assert_eq!(stub.requests().len(), 2);
}

fn http_date(secs: u64) -> String {
    // Civil date from days (Howard Hinnant), for the test only.
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    format!(
        "{}, {day:02} {} {year} {:02}:{:02}:{:02} GMT",
        DAYS[(days % 7) as usize],
        MONTHS[(month - 1) as usize],
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[tokio::test]
async fn a_retry_after_over_60_seconds_is_not_waited_for() {
    let stub = Stub::start();
    stub.reply(Reply::error(429, "rate_limit_exceeded").header("retry-after", "61"));
    let started = Instant::now();
    let error = stub.client().domains().list().await.unwrap_err();
    assert_eq!(error.status_code(), Some(429));
    assert_eq!(error.headers().unwrap().get("retry-after").unwrap(), "61");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(stub.requests().len(), 1);
}

#[tokio::test]
async fn gets_retry_5xx_up_to_max_retries_but_not_501() {
    let stub = Stub::start();
    for _ in 0..3 {
        stub.reply(Reply::error(500, "internal_server_error").header("retry-after", "0"));
    }
    let error = stub.client().domains().list().await.unwrap_err();
    assert_eq!(error.status_code(), Some(500));
    assert_eq!(stub.requests().len(), 3, "the first attempt and 2 retries");

    let stub = Stub::start();
    stub.reply(Reply::error(501, "not_implemented"));
    stub.client().domains().list().await.unwrap_err();
    assert_eq!(stub.requests().len(), 1);

    let stub = Stub::start();
    stub.reply(Reply::error(400, "validation_error"));
    stub.client().domains().list().await.unwrap_err();
    assert_eq!(stub.requests().len(), 1);
}

#[tokio::test]
async fn posts_without_a_key_are_not_retried() {
    let stub = Stub::start();
    stub.reply(Reply::error(503, "internal_server_error").header("retry-after", "0"));
    stub.client().domains().create(&isent::CreateDomainRequest::new("a.com")).await.unwrap_err();
    assert_eq!(stub.requests().len(), 1);
}

#[tokio::test]
async fn max_retries_per_client_and_per_call() {
    let stub = Stub::start();
    for _ in 0..10 {
        stub.reply(Reply::error(429, "rate_limit_exceeded").header("retry-after", "0"));
    }
    let client = stub.builder().max_retries(4).build().unwrap();
    client.domains().list().await.unwrap_err();
    assert_eq!(stub.requests().len(), 5);
    client.domains().with_options(RequestOptions::new().max_retries(0)).list().await.unwrap_err();
    assert_eq!(stub.requests().len(), 6);
}

#[tokio::test]
async fn backoff_waits_without_retry_after() {
    let stub = Stub::start();
    stub.reply(Reply::error(500, "internal_server_error"));
    stub.reply(Reply::json(200, json!({"object": "list", "has_more": false, "data": []})));
    let started = Instant::now();
    stub.client().domains().list().await.unwrap();
    assert!(started.elapsed() < Duration::from_millis(1500), "jitter under 0.5 s");
    assert_eq!(stub.requests().len(), 2);
}

#[tokio::test]
async fn a_network_error_is_retried_then_reported() {
    // A port with nothing listening.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let client =
        Client::builder().api_key("k").base_url(format!("http://127.0.0.1:{port}")).max_retries(1).build().unwrap();
    let started = Instant::now();
    let error = client.domains().list().await.unwrap_err();
    assert_eq!(error.name(), "network_error");
    assert!(matches!(error, Error::Network { .. }));
    assert!(error.status_code().is_none());
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn a_slow_answer_times_out_per_attempt_and_is_retried() {
    let stub = Stub::start();
    stub.reply(ok_id().delay(Duration::from_millis(800)));
    stub.reply(ok_id());
    let client = stub.builder().timeout(Duration::from_millis(200)).build().unwrap();
    let sent = client.emails().send(&email()).await.unwrap();
    assert_eq!(sent.id, "em_1");
    let requests = stub.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].header("idempotency-key"), requests[1].header("idempotency-key"));

    let stub = Stub::start();
    stub.reply(ok_id().delay(Duration::from_millis(800)));
    let error = stub
        .client()
        .emails()
        .with_options(RequestOptions::new().timeout(Duration::from_millis(100)).max_retries(0))
        .send(&email())
        .await
        .unwrap_err();
    assert_eq!(error.name(), "timeout");
    assert!(error.to_string().contains("100 ms"), "{error}");
}

#[tokio::test]
async fn dropping_the_future_cancels_the_call() {
    let stub = Stub::start();
    stub.reply(ok_id().delay(Duration::from_secs(3)));
    let client = stub.client();
    let result = tokio::time::timeout(Duration::from_millis(100), client.emails().send(&email())).await;
    assert!(result.is_err(), "cancelled");
}

#[tokio::test]
async fn path_segments_are_encoded() {
    let stub = Stub::start();
    let _ = stub.client().contacts().get("a b/c@x.com").await;
    assert_eq!(stub.last().path(), "/contacts/a%20b%2Fc@x.com");
}

#[tokio::test]
async fn recipients_are_always_sent_as_arrays() {
    let stub = Stub::start();
    stub.reply(ok_id());
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi")
        .text("Hi")
        .cc(String::from("c@example.com"))
        .bcc(["d@example.com", "e@example.com"])
        .reply_to(&["r@acme.com".to_owned()][..]);
    stub.client().emails().send(&email).await.unwrap();
    let body = stub.last().json();
    assert_eq!(body["to"], json!(["b@example.com"]));
    assert_eq!(body["cc"], json!(["c@example.com"]));
    assert_eq!(body["bcc"], json!(["d@example.com", "e@example.com"]));
    assert_eq!(body["reply_to"], json!(["r@acme.com"]));

    // A single address still reads, as a list of one.
    let read: SendEmailRequest = serde_json::from_value(json!({"to": "b@example.com", "cc": "c@example.com"})).unwrap();
    assert_eq!((read.to, read.cc), (vec!["b@example.com".to_owned()], Some(vec!["c@example.com".to_owned()])));
}

/// A batch email has no attachments or scheduling, which the API refuses in a batch: they are not fields of
/// `BatchEmailRequest`, and they are never sent.
#[tokio::test]
async fn a_batch_sends_no_attachments_or_schedule() {
    let stub = Stub::start();
    stub.reply(Reply::json(200, json!({"data": [{"id": "em_1"}]})));
    let item: BatchEmailRequest = serde_json::from_value(json!({
        "from": "a@acme.com", "to": "b@example.com", "subject": "Hi", "text": "Hi",
        "attachments": [{"filename": "a.txt", "content": "YQ=="}], "scheduled_at": "in 1 hour"
    }))
    .unwrap();
    stub.client().emails().batch(&[item]).await.unwrap();
    let body = stub.last().json();
    assert_eq!(body, json!([{"from": "a@acme.com", "to": ["b@example.com"], "subject": "Hi", "text": "Hi"}]));
}

#[tokio::test]
async fn custom_http_client_builder_disables_redirects_and_followed_redirects_fail_closed() {
    let target = Stub::start();
    target.reply(Reply::json(200, json!({"object": "list", "has_more": false, "data": []})));
    let origin = Stub::start();
    origin.reply(Reply::json(307, json!({})).header("location", &format!("{}/v1/domains", target.url)));

    // `http_client_builder` enforces `Policy::none()` even if the caller passed a builder with redirects enabled.
    let enforced = origin
        .builder()
        .http_client_builder(reqwest::Client::builder().redirect(reqwest::redirect::Policy::limited(5)))
        .max_retries(0)
        .build()
        .unwrap();
    let err = enforced.domains().list().await.unwrap_err();
    assert_eq!(err.status_code(), Some(307));

    // A prebuilt `http_client` that followed a redirect is detected via `response.url() != expected_url` and rejected.
    origin.reply(Reply::json(307, json!({})).header("location", &format!("{}/v1/domains", target.url)));
    let following_prebuilt =
        reqwest::Client::builder().redirect(reqwest::redirect::Policy::limited(5)).build().unwrap();
    let custom = origin.builder().http_client(following_prebuilt).max_retries(0).build().unwrap();
    let followed_err = custom.domains().list().await.unwrap_err();
    assert_eq!(followed_err.name(), "unknown_error");
    assert!(followed_err.to_string().contains("Policy::none()"), "{followed_err}");
}
