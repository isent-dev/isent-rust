# isent for Rust

The official Rust SDK for the [isent](https://isent.dev) email API: every API operation with typed models, safe
retries, automatic idempotency keys, lazy pagination, attachment helpers and webhook verification. Async on
[reqwest](https://docs.rs/reqwest) with rustls, plus a blocking client. Rust 1.85 or later.

## Install

```toml
[dependencies]
isent = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Features:

| Feature    | Default | |
| ---------- | ------- | --- |
| `rustls`   | yes     | HTTPS with rustls. Turn default features off to bring your own TLS through `ClientBuilder::http_client`. |
| `blocking` | no      | `isent::blocking::Client`, the same API without `async`. |

## Quickstart

```rust
use isent::{Client, SendEmailRequest};

#[tokio::main]
async fn main() -> isent::Result<()> {
    let client = Client::from_env()?; // reads ISENT_API_KEY; or Client::new("is_live_...")?

    let email = SendEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Welcome to Acme")
        .html("<p>Welcome!</p>");
    let sent = client.emails().send(&email).await?;

    let email = client.emails().get(&sent.id).await?;
    println!("{}", email.status); // delivered
    Ok(())
}
```

Requests are plain structs. Build them with `new(<required fields>)` and a setter per optional field, as above, or
as a struct literal. Recipients (`to`, `cc`, `bcc`, `reply_to`) are lists; the builder methods also take a single
address (`"amira@example.com"`), an array or a slice.

```rust
use isent::SendEmailRequest;

let email = SendEmailRequest {
    from: Some("Acme <hello@mail.acme.com>".into()),
    to: vec!["amira@example.com".into(), "omar@example.com".into()],
    subject: Some("Welcome".into()),
    text: Some("Welcome!".into()),
    ..Default::default()
};
```

Client resources include `emails()`, `received_emails()` (and `received_emails().attachments()`),
`domains()`, `api_keys()`, `contacts()` (and
`contacts().topics()`), `segments()` (and `segments().contacts()`), `topics()`, `broadcasts()`, `templates()`,
`events()`, `webhooks()` (and `webhooks().deliveries()`) and `suppressions()`. Methods are named after the API's
operations: `create`, `get`, `list`, `update`, `delete`, `send`, `verify`, `publish`, `rotate_secret`, ...

### Updates: omitted, empty and null

Update requests only send the fields you set. `None` leaves a field as it is; `Some("")`, `Some(vec![])`, `0` and
`false` are sent as given. Fields the API also accepts as `null` are `Option<Option<T>>`: `Some(None)` (or the
`clear_*` setter) sends `null`.

```rust
use isent::UpdateTemplateRequest;

let update = UpdateTemplateRequest::default()
    .html("")          // make the template text-only
    .variables(vec![]) // drop every variable
    .clear_alias();    // "alias": null
client.templates().update("tpl_123", &update).await?;
```

## Configuration

```rust
use std::time::Duration;

let client = isent::Client::builder()
    .api_key("is_live_...")
    .base_url("https://api.isent.dev/v1")
    .timeout(Duration::from_secs(10))
    .max_retries(3)
    .header("X-Team", "growth")
    .build()?;
```

| Setting               | Default                    |                                                                                                   |
| --------------------- | -------------------------- | ------------------------------------------------------------------------------------------------- |
| `api_key`             | `ISENT_API_KEY`            | An `is_live_` or `is_test_` key.                                                                  |
| `base_url`            | `https://api.isent.dev/v1` | Or `ISENT_BASE_URL`.                                                                              |
| `timeout`             | 30 s                       | Per attempt.                                                                                      |
| `max_retries`         | 2                          | Retries after the first attempt, for safe requests.                                               |
| `header`              | none                       | Headers sent with every request.                                                                  |
| `http_client_builder` | a rustls `reqwest::Client` | Your own `reqwest::ClientBuilder` for API calls (enforces `reqwest::redirect::Policy::none()`).   |
| `http_client`         | none                       | Prebuilt `reqwest::Client` for API calls (must use `reqwest::redirect::Policy::none()`).          |
| `download_client`     | isolated download client   | Separate `reqwest::ClientBuilder` for `Attachment::from_url` (no credentials/cookies; redirects checked per hop). |

`Client` is cheap to clone and safe to share between tasks. Per-call settings go through `with_options` on a
resource:

```rust
use isent::RequestOptions;

let options = RequestOptions::new()
    .idempotency_key("welcome-user-123")
    .timeout(Duration::from_secs(5))
    .max_retries(0)
    .header("X-Trace", "abc");
client.emails().with_options(options).send(&email).await?;
```

## Responses

Every call returns a `Response<T>`, which dereferences to the data (`sent.id`) and keeps the response:

```rust
let sent = client.emails().send(&email).await?;
println!("{}", sent.id);      // the data, through Deref
sent.status();                // 200
sent.request_id();            // x-request-id
sent.idempotent_replayed();   // true when the API replayed an earlier send
sent.rate_limit();            // Some(RateLimit { limit, remaining, reset })
sent.header("ratelimit-remaining");
let email = sent.into_data(); // or into_parts() for (data, status, headers)
```

## Errors

Every failure is an `isent::Error`:

```rust
use isent::{Error, ErrorName};

match client.domains().get("dom_123").await {
    Ok(domain) => println!("{}", domain.name),
    Err(Error::Api { name: ErrorName::NotFound, .. }) => println!("no such domain"),
    Err(Error::Api { name, message, status_code, request_id, headers }) => {
        eprintln!("{name} ({status_code}): {message}, request {request_id:?}");
    }
    Err(other) => eprintln!("{}: {other}", other.name()),
}
```

| Variant             | `name()`             | When                                                                  |
| ------------------- | -------------------- | --------------------------------------------------------------------- |
| `Api`               | the API's name       | The API answered with an error. Unknown names stay as `ErrorName::Unknown(String)`. |
| `MissingApiKey`     | `missing_api_key`    | No key given and `ISENT_API_KEY` is unset or blank.                   |
| `Network`           | `network_error`      | The request could not be sent or the response could not be read.     |
| `Timeout`           | `timeout`            | An attempt (or an attachment download) took longer than the timeout.  |
| `InvalidAttachment` | `invalid_attachment` | An attachment could not be read or downloaded.                        |
| `Unknown`           | `unknown_error`      | The API answered with something that is not an isent response.        |
| `Config`            | `invalid_config`     | A client setting or a path id is invalid (base URL, header, an empty, `.` or `..` id). |

`status_code` is the HTTP status. `request_id` is `x-request-id`, else `x-vercel-id`. `error.status_code()`,
`error.request_id()` and `error.headers()` work on every variant. To cancel a call, drop its future (for example with
`tokio::time::timeout` or `select!`).

## Retries

GET requests, and POST requests that carry an `Idempotency-Key`, are retried up to `max_retries` times (2 by default)
on 429, on 5xx other than 501, and on network errors and timeouts. A `retry-after` header (seconds or an HTTP date)
is honoured; when it asks for more than 60 s the error is returned instead of waiting. Otherwise the SDK waits a
random time up to 0.5 s, doubling each attempt up to 8 s (full jitter). Other requests are never retried.

## Idempotency

`emails().send`, `emails().batch` and `events().send` always carry an `Idempotency-Key`: a fresh UUID v7 per call,
reused by its retries, so a retried send is never delivered twice. Pass your own per call to make a send idempotent
across processes:

```rust
client.emails().with_options(RequestOptions::new().idempotency_key("order-42-receipt")).send(&email).await?;
```

A per-call `Idempotency-Key` header works too (the option wins when both are set). A blank key counts as none. The key
is sent once. An `Idempotency-Key` set as a client-wide header with `ClientBuilder::header` is ignored on these three
operations, since one fixed key would turn every later send into a replay of the first. Other operations never send an
`Idempotency-Key`, from the client or the call.

## Pagination

`list` returns one page. `iterate` walks every page lazily, as a `futures::Stream`:

```rust
use futures_util::TryStreamExt;
use isent::ListContactsParams;

let mut contacts = client.contacts().iterate(ListContactsParams::default().limit(100));
while let Some(contact) = contacts.try_next().await? {
    println!("{}", contact.email);
}
```

`Paginator` also has an inherent `next().await`, so it works without `futures`. `iterate` exists on
`emails()`, `received_emails()`, `contacts()`, `broadcasts()`, `suppressions()` and `webhooks().deliveries()`. It follows
`after=<last id>` while `has_more` and stops at the first error.

## Received emails

Use `recipient` for the exact envelope recipient, `domain_id` for a receiving domain, or `query` to search
the sender, subject and plain-text body. Fetch the message by id for parsed content, headers and attachment metadata.

```rust
use isent::ListReceivedEmailsParams;

let inbox = client.received_emails();
let page = inbox.list(&ListReceivedEmailsParams::default().recipient("support@example.com")).await?;
if let Some(item) = page.data.first() {
    let message = inbox.get(&item.id).await?;
    for file in message.attachments.iter().filter(|file| file.available) {
        if let Some(id) = &file.id {
            let bytes = inbox.attachments().download(&message.id, id).await?.into_data();
            println!("{} bytes", bytes.len());
        }
    }
}
```

Downloads return the original bytes in memory as a `Vec<u8>`. Treat filenames and content as untrusted.
A file can expire between fetching the metadata and downloading it.

## Sandbox

Use a test-mode key without domain restrictions to render a preview and an unsigned webhook sample.
Simulation does not send or store the email.

```rust
use isent::{SandboxEventType, SimulateEmailRequest};

let email = SimulateEmailRequest::new(
    "sender@example.com", "recipient@example.com", "Welcome", SandboxEventType::EmailDelivered,
).text("Hello!");
let sample = client.emails().simulate(&email).await?;
println!("{} {}", sample.preview.subject, sample.event.r#type);
```

## Attachments

```rust
use isent::Attachment;

let email = SendEmailRequest::new("Acme <billing@mail.acme.com>", "amira@example.com", "Your invoice")
    .text("Attached.")
    .attachments([
        Attachment::from_path("invoices/2025-12.pdf")?,
        Attachment::from_bytes("data.csv", csv_bytes).with_content_type("text/csv"),
        Attachment::from_reader("log.txt", std::fs::File::open("log.txt")?)?,
        Attachment::from_stream("export.json", byte_stream).await?,
        Attachment::from_url("https://files.acme.com/terms.pdf"),
    ]);
```

For an inline image, set a unique Content-ID per email. Use 1–78 characters, optionally ending in `@domain`.
Pass the bare ID without angle brackets or `cid:`. Use the prefix in the HTML reference.

```rust
let logo = Attachment::from_path("logo.png")?.with_content_type("image/png").with_content_id("logo");
let email = SendEmailRequest::new("hello@mail.acme.com", "amira@example.com", "Welcome")
    .html(r#"<img src="cid:logo" alt="Acme">"#)
    .attachments([logo]);
client.emails().send(&email).await?;
```

Content is sent base64-encoded. A URL attachment is downloaded when the email is sent, with the call's timeout and
without your API key, using a dedicated credential-free downloader (never your API `http_client`); its filename comes
from the URL unless you set one with `with_filename`. The download follows up to 10 redirects one hop at a time to http
or https (never from https to http) and stops past 3 MB, the API's limit for the attachments of one email. To supply
custom TLS roots or a proxy for downloads, pass a `reqwest::ClientBuilder` (without default credentials or cookies) to
`ClientBuilder::download_client`: `build()` enforces `reqwest::redirect::Policy::none()` so every redirect hop is
checked before contact. Read and download failures are `Error::InvalidAttachment`.

A batch takes no attachments and no scheduling: `emails().batch()` takes `BatchEmailRequest`, which has neither. Send
those emails one by one with `emails().send()`.

## Webhooks

isent signs webhooks with [Standard Webhooks](https://www.standardwebhooks.com). Verify the raw body (before any JSON
parsing) with the endpoint's `whsec_` secret and get a typed event:

```rust
use isent::webhooks::{Verifier, WebhookEvent};

let verifier = Verifier::new(&std::env::var("ISENT_WEBHOOK_SECRET")?)?; // build it once
match verifier.verify(&body, &headers)? {
    WebhookEvent::EmailDelivered(event) => println!("delivered {}", event.data.email_id),
    WebhookEvent::EmailBounced(event) => println!("bounced: {:?}", event.data.event.bounce_type),
    other => println!("{}", other.event_type()),
}
```

`headers` can be an `http::HeaderMap`, a `HashMap`/`BTreeMap` of strings or a slice of pairs. Timestamps more than
5 minutes away from now are rejected (`Verifier::with_tolerance` changes it). A failure is a
`webhooks::VerificationError` whose `reason()` says why (`missing_headers`, `invalid_signature`,
`timestamp_too_old`, ...). Every event of the API is a variant of `WebhookEvent`; an event type this version does not
know arrives as `WebhookEvent::Unknown` with its raw data. `webhooks::sign` (or `Verifier::sign`) signs a payload, for
tests.

### axum

[`examples/axum_webhooks.rs`](examples/axum_webhooks.rs) is an axum extractor that verifies the request and hands the
handler a typed event:

```rust
async fn webhook(IsentWebhook(event): IsentWebhook) -> StatusCode {
    if let WebhookEvent::ContactCreated(event) = event {
        println!("new contact {}", event.data.email);
    }
    StatusCode::NO_CONTENT
}
```

Copy the extractor into your app; the SDK does not depend on axum. Other frameworks work the same way: read the raw
body and the headers, then call `Verifier::verify`.

## Blocking client

With the `blocking` feature, `isent::blocking::Client` has the same methods without `async`, and `iterate` returns an
`Iterator`. It runs its own Tokio runtime, so do not call it from inside an async context.

```rust
let client = isent::blocking::Client::from_env()?;
let sent = client.emails().send(&email)?;
for contact in client.contacts().iterate(Default::default()) {
    println!("{}", contact?.email);
}
```

## Development

The SDK is tested against the shared contract of the isent SDKs:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo test --no-default-features --features blocking

# the shared scenarios, against a mock of the spec
./tests/contract/prism/node_modules/.bin/prism mock -h 127.0.0.1 -p 4010 openapi/isent.openapi.json &
ISENT_CONTRACT_URL=http://127.0.0.1:4010 cargo test --all-features --test contract -- --ignored
```

`tests/spec_coverage.rs` reads `openapi/isent.openapi.json` and fails when an operation, a schema, a property or an
enum value is not modelled, so a change to the API breaks the build until the SDK follows.

## License

MIT
