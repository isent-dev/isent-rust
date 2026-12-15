//! The shared contract scenarios (tests/contract/scenarios.json), run against a Prism mock of the spec:
//!
//! ```sh
//! ./tests/contract/prism/node_modules/.bin/prism mock -h 127.0.0.1 -p 4010 openapi/isent.openapi.json &
//! ISENT_CONTRACT_URL=http://127.0.0.1:4010 cargo test --test contract -- --ignored
//! ```
//!
//! Requests go through a recording proxy, so the checks are on what went over the wire.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use common::Recorded;
use isent::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

#[derive(Clone)]
struct Exchange {
    request: Recorded,
    status: u16,
    body: Value,
}

/// A proxy in front of Prism that records every exchange.
struct Recorder {
    url: String,
    log: Arc<Mutex<Vec<Exchange>>>,
}

impl Recorder {
    fn start(upstream: &str) -> Self {
        let upstream = upstream.trim_start_matches("http://").trim_end_matches('/').to_owned();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::new()));
        let shared = log.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, upstream) = (shared.clone(), upstream.clone());
                thread::spawn(move || forward(stream, &upstream, &log));
            }
        });
        Self { url, log }
    }

    fn exchanges(&self) -> Vec<Exchange> {
        self.log.lock().unwrap().clone()
    }
}

fn forward(client: TcpStream, upstream: &str, log: &Mutex<Vec<Exchange>>) {
    let mut reader = BufReader::new(client.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap().to_owned(), parts.next().unwrap().to_owned());
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (k, v) = line.split_once(':').unwrap();
        headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
    }
    let length = headers.iter().find(|(k, _)| k == "content-length").map_or(0, |(_, v)| v.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();

    let mut out = format!("{method} {target} HTTP/1.1\r\n");
    for (k, v) in &headers {
        if k != "connection" && k != "host" {
            out.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    out.push_str(&format!("host: {upstream}\r\nconnection: close\r\n\r\n"));
    let mut up = TcpStream::connect(upstream).unwrap();
    up.write_all(out.as_bytes()).unwrap();
    up.write_all(&body).unwrap();
    let mut response = Vec::new();
    up.read_to_end(&mut response).unwrap();

    let text = String::from_utf8_lossy(&response);
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body_start = text.find("\r\n\r\n").map_or(text.len(), |i| i + 4);
    let chunked = text[..body_start].to_ascii_lowercase().contains("transfer-encoding: chunked");
    let raw = &text[body_start..];
    let json_text = if chunked { dechunk(raw) } else { raw.to_owned() };
    let parsed = serde_json::from_str(&json_text).unwrap_or(Value::Null);
    log.lock().unwrap().push(Exchange { request: Recorded { method, target, headers, body }, status, body: parsed });
    let mut client = client;
    client.write_all(&response).unwrap();
}

fn dechunk(mut raw: &str) -> String {
    let mut out = String::new();
    while let Some((size, rest)) = raw.split_once("\r\n") {
        let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        out.push_str(&rest[..size]);
        raw = &rest[size + 2..];
    }
    out
}

/// What a call returned: the data (as wire JSON) and headers, or the error.
type Outcome = std::result::Result<(Value, HeaderMap), Error>;

fn wire<T: Serialize>(result: Result<Response<T>>) -> Outcome {
    result.map(|r| {
        let headers = r.headers().clone();
        (serde_json::to_value(r.data()).unwrap(), headers)
    })
}

fn input<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{value} does not fit the SDK's type: {e}"))
}

async fn call(client: &Client, o: &RequestOptions, op: &str, path: &Value, query: &Value, body: &Value) -> Outcome {
    let id = |name: &str| path[name].as_str().unwrap().to_owned();
    let query = if query.is_null() { json!({}) } else { query.clone() };
    match op {
        "emails.send" => wire(client.emails().with_options(o.clone()).send(&input(body)).await),
        "emails.batch" => {
            wire(client.emails().with_options(o.clone()).batch(&input::<Vec<BatchEmailRequest>>(body)).await)
        }
        "emails.simulate" => wire(client.emails().with_options(o.clone()).simulate(&input(body)).await),
        "receivedEmails.list" => wire(client.received_emails().with_options(o.clone()).list(&input(&query)).await),
        "receivedEmails.get" => wire(client.received_emails().with_options(o.clone()).get(&id("id")).await),
        "receivedEmails.attachments.download" => wire(
            client
                .received_emails()
                .with_options(o.clone())
                .attachments()
                .download(&id("id"), &id("attachment_id"))
                .await,
        ),
        "emails.list" => wire(client.emails().with_options(o.clone()).list(&input(&query)).await),
        "emails.get" => wire(client.emails().with_options(o.clone()).get(&id("id")).await),
        "emails.update" => wire(client.emails().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "emails.cancel" => wire(client.emails().with_options(o.clone()).cancel(&id("id")).await),
        "domains.list" => wire(client.domains().with_options(o.clone()).list().await),
        "domains.create" => wire(client.domains().with_options(o.clone()).create(&input(body)).await),
        "domains.get" => wire(client.domains().with_options(o.clone()).get(&id("id")).await),
        "domains.update" => wire(client.domains().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "domains.delete" => wire(client.domains().with_options(o.clone()).delete(&id("id")).await),
        "domains.verify" => wire(client.domains().with_options(o.clone()).verify(&id("id")).await),
        "apiKeys.list" => wire(client.api_keys().with_options(o.clone()).list().await),
        "apiKeys.create" => wire(client.api_keys().with_options(o.clone()).create(&input(body)).await),
        "apiKeys.delete" => wire(client.api_keys().with_options(o.clone()).delete(&id("id")).await),
        "contacts.list" => wire(client.contacts().with_options(o.clone()).list(&input(&query)).await),
        "contacts.create" => wire(client.contacts().with_options(o.clone()).create(&input(body)).await),
        "contacts.get" => wire(client.contacts().with_options(o.clone()).get(&id("id")).await),
        "contacts.update" => wire(client.contacts().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "contacts.delete" => wire(client.contacts().with_options(o.clone()).delete(&id("id")).await),
        "contacts.topics.list" => wire(client.contacts().with_options(o.clone()).topics().list(&id("id")).await),
        "contacts.topics.update" => wire(
            client
                .contacts()
                .with_options(o.clone())
                .topics()
                .update(&id("id"), &input::<Vec<TopicSubscription>>(body))
                .await,
        ),
        "segments.list" => wire(client.segments().with_options(o.clone()).list().await),
        "segments.create" => wire(client.segments().with_options(o.clone()).create(&input(body)).await),
        "segments.get" => wire(client.segments().with_options(o.clone()).get(&id("id")).await),
        "segments.update" => wire(client.segments().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "segments.delete" => wire(client.segments().with_options(o.clone()).delete(&id("id")).await),
        "segments.contacts.add" => {
            wire(client.segments().with_options(o.clone()).contacts().add(&id("id"), &input(body)).await)
        }
        "segments.contacts.remove" => {
            wire(client.segments().with_options(o.clone()).contacts().remove(&id("id"), &id("contactId")).await)
        }
        "topics.list" => wire(client.topics().with_options(o.clone()).list().await),
        "topics.create" => wire(client.topics().with_options(o.clone()).create(&input(body)).await),
        "topics.get" => wire(client.topics().with_options(o.clone()).get(&id("id")).await),
        "topics.update" => wire(client.topics().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "topics.delete" => wire(client.topics().with_options(o.clone()).delete(&id("id")).await),
        "broadcasts.list" => wire(client.broadcasts().with_options(o.clone()).list(&input(&query)).await),
        "broadcasts.create" => wire(client.broadcasts().with_options(o.clone()).create(&input(body)).await),
        "broadcasts.get" => wire(client.broadcasts().with_options(o.clone()).get(&id("id")).await),
        "broadcasts.update" => wire(client.broadcasts().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "broadcasts.delete" => wire(client.broadcasts().with_options(o.clone()).delete(&id("id")).await),
        "broadcasts.send" => {
            let body = if body.is_null() { json!({}) } else { body.clone() };
            wire(client.broadcasts().with_options(o.clone()).send(&id("id"), &input(&body)).await)
        }
        "broadcasts.cancel" => wire(client.broadcasts().with_options(o.clone()).cancel(&id("id")).await),
        "templates.list" => wire(client.templates().with_options(o.clone()).list().await),
        "templates.create" => wire(client.templates().with_options(o.clone()).create(&input(body)).await),
        "templates.get" => wire(client.templates().with_options(o.clone()).get(&id("id")).await),
        "templates.update" => wire(client.templates().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "templates.delete" => wire(client.templates().with_options(o.clone()).delete(&id("id")).await),
        "templates.publish" => wire(client.templates().with_options(o.clone()).publish(&id("id")).await),
        "events.send" => wire(client.events().with_options(o.clone()).send(&input(body)).await),
        "webhooks.list" => wire(client.webhooks().with_options(o.clone()).list().await),
        "webhooks.create" => wire(client.webhooks().with_options(o.clone()).create(&input(body)).await),
        "webhooks.get" => wire(client.webhooks().with_options(o.clone()).get(&id("id")).await),
        "webhooks.update" => wire(client.webhooks().with_options(o.clone()).update(&id("id"), &input(body)).await),
        "webhooks.delete" => wire(client.webhooks().with_options(o.clone()).delete(&id("id")).await),
        "webhooks.rotateSecret" => wire(client.webhooks().with_options(o.clone()).rotate_secret(&id("id")).await),
        "webhooks.test" => {
            let body = if body.is_null() { json!({}) } else { body.clone() };
            wire(client.webhooks().with_options(o.clone()).test(&id("id"), &input(&body)).await)
        }
        "webhooks.deliveries.list" => {
            wire(client.webhooks().with_options(o.clone()).deliveries().list(&id("id"), &input(&query)).await)
        }
        "webhooks.deliveries.replay" => {
            wire(client.webhooks().with_options(o.clone()).deliveries().replay(&id("id"), &id("deliveryId")).await)
        }
        "suppressions.list" => wire(client.suppressions().with_options(o.clone()).list(&input(&query)).await),
        "suppressions.create" => wire(client.suppressions().with_options(o.clone()).create(&input(body)).await),
        "suppressions.delete" => wire(client.suppressions().with_options(o.clone()).delete(&id("email")).await),
        other => panic!("no call for {other}"),
    }
}

/// Auto-paginates and stops once `pages` requests went out.
async fn paginate(client: &Client, recorder: &Recorder, op: &str, path: &Value, query: &Value, pages: usize) {
    macro_rules! walk {
        ($stream:expr) => {{
            let mut stream = $stream;
            while recorder.exchanges().len() < pages {
                match stream.next().await {
                    Some(Ok(_)) => {}
                    Some(Err(e)) => panic!("{op}: {e}"),
                    None => break,
                }
            }
        }};
    }
    match op {
        "emails.list" => walk!(client.emails().iterate(input(query))),
        "receivedEmails.list" => walk!(client.received_emails().iterate(input(query))),
        "contacts.list" => walk!(client.contacts().iterate(input(query))),
        "broadcasts.list" => walk!(client.broadcasts().iterate(input(query))),
        "suppressions.list" => walk!(client.suppressions().iterate(input(query))),
        "webhooks.deliveries.list" => {
            walk!(client.webhooks().deliveries().iterate(path["id"].as_str().unwrap(), input(query)))
        }
        other => panic!("{other} does not paginate"),
    }
}

fn query_pairs(target: &str) -> Vec<(String, String)> {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    reqwest::Url::parse(&format!("http://x/?{query}")).unwrap().query_pairs().into_owned().collect()
}

fn check_header(name: &str, expected: &Value, actual: Option<&str>, context: &str, problems: &mut Vec<String>) {
    match expected.as_str().unwrap() {
        "$present" if actual.is_none() => problems.push(format!("{context}: {name} missing")),
        "$absent" if actual.is_some() => problems.push(format!("{context}: {name} sent")),
        "$present" | "$absent" => {}
        value if actual != Some(value) => problems.push(format!("{context}: {name} is {actual:?}, not {value}")),
        _ => {}
    }
}

async fn run(scenario: &Value, upstream: &str, api_errors: &[String]) -> Vec<String> {
    let name = scenario["name"].as_str().unwrap();
    let op = scenario["operation"].as_str().unwrap();
    let options = &scenario["options"];
    let expect = &scenario["expect"];
    let recorder = Recorder::start(upstream);
    let max_retries = options["max_retries"].as_u64().unwrap_or(0) as u32;
    let client =
        Client::builder().api_key("is_test_contract").base_url(&recorder.url).max_retries(max_retries).build().unwrap();
    let mut request_options = RequestOptions::new();
    if let Some(key) = options["idempotency_key"].as_str() {
        request_options = request_options.idempotency_key(key);
    }
    for (k, v) in options["headers"].as_object().into_iter().flatten() {
        request_options = request_options.header(k, v.as_str().unwrap());
    }

    let mut problems = Vec::new();
    if expect["rejected"].as_bool() == Some(true) {
        // The SDK refuses the call with its own argument error (`Error::Config`) and sends nothing.
        let outcome =
            call(&client, &request_options, op, &scenario["path"], &scenario["query"], &scenario["body"]).await;
        if !matches!(outcome, Err(Error::Config { .. })) {
            problems.push(format!("not refused with Error::Config: {outcome:?}"));
        }
        let sent = recorder.exchanges().len();
        if sent != 0 {
            problems.push(format!("{sent} requests sent, not 0"));
        }
        return problems;
    }
    let outcome = if let Some(pages) = scenario["paginate"]["pages"].as_u64() {
        paginate(&client, &recorder, op, &scenario["path"], &scenario["query"], pages as usize).await;
        None
    } else {
        Some(call(&client, &request_options, op, &scenario["path"], &scenario["query"], &scenario["body"]).await)
    };
    let exchanges = recorder.exchanges();
    let last = exchanges.last().unwrap_or_else(|| panic!("{name}: no request went out"));

    if let Some(status) = expect["status"].as_u64() {
        if u64::from(last.status) != status {
            problems.push(format!("status {} (body {}), not {status}", last.status, last.body));
        }
    }
    let attempts = expect["attempts"].as_u64().unwrap_or(1) as usize;
    if exchanges.len() != attempts {
        problems.push(format!("{} attempts, not {attempts}", exchanges.len()));
    }
    let keys: Vec<Option<&str>> = exchanges.iter().map(|e| e.request.header("idempotency-key")).collect();
    if keys.windows(2).any(|w| w[0] != w[1]) {
        problems.push(format!("retries changed the Idempotency-Key: {keys:?}"));
    }
    for exchange in &exchanges {
        for (header, value) in expect["request_headers"].as_object().into_iter().flatten() {
            check_header(header, value, exchange.request.header(header), "request", &mut problems);
        }
        if exchange.request.header_count("idempotency-key") > 1 {
            problems.push("idempotency-key sent twice".into());
        }
    }
    if let Some(body) = expect.get("request_body") {
        let sent: Value = serde_json::from_slice(&last.request.body).unwrap_or(Value::Null);
        if &sent != body {
            problems.push(format!("sent body {sent}, not {body}"));
        }
    }

    if scenario.get("paginate").is_some() {
        for pair in exchanges.windows(2) {
            let previous_last = pair[0].body["data"].as_array().and_then(|d| d.last()).map(|i| i["id"].clone());
            let after: Vec<(String, String)> = query_pairs(&pair[1].request.target);
            let cursor = after.iter().find(|(k, _)| k == "after").map(|(_, v)| json!(v));
            if cursor != previous_last {
                problems.push(format!("after = {cursor:?}, not the last id {previous_last:?}"));
            }
            let mut first: Vec<_> =
                query_pairs(&pair[0].request.target).into_iter().filter(|(k, _)| k != "after").collect();
            let mut next: Vec<_> = after.into_iter().filter(|(k, _)| k != "after").collect();
            first.sort();
            next.sort();
            if first != next {
                problems.push(format!("the next page dropped parameters: {first:?} then {next:?}"));
            }
        }
    }

    if let Some(outcome) = outcome {
        let headers = match &outcome {
            Ok((_, headers)) => Some(headers.clone()),
            Err(error) => error.headers().cloned(),
        };
        match (&outcome, expect.get("error")) {
            (Ok(_), Some(_)) => problems.push("succeeded, expected an error".into()),
            (Err(error), None) => problems.push(format!("failed: {error}")),
            (Err(error), Some(expected)) => {
                let name = error.name().to_owned();
                match expected["name"].as_str().unwrap() {
                    "$api_error" if !api_errors.contains(&name) || !matches!(error, Error::Api { .. }) => {
                        problems.push(format!("error name {name} is not an ApiError name"))
                    }
                    "$api_error" => {}
                    other if other != name => problems.push(format!("error name {name}, not {other}")),
                    _ => {}
                }
                if let Some(code) = expected["status_code"].as_u64() {
                    if error.status_code().map(u64::from) != Some(code) {
                        problems.push(format!("status_code {:?}, not {code}", error.status_code()));
                    }
                }
            }
            (Ok((data, _)), None) => {
                for key in expect["data_keys"].as_array().into_iter().flatten() {
                    if data.get(key.as_str().unwrap()).is_none() {
                        problems.push(format!("data has no {key}: {data}"));
                    }
                }
            }
        }
        for (header, value) in expect["response_headers"].as_object().into_iter().flatten() {
            let actual = headers.as_ref().and_then(|h| h.get(header)).and_then(|v| v.to_str().ok());
            check_header(header, value, actual, "response", &mut problems);
        }
    }
    problems.into_iter().map(|p| format!("{name}: {p}")).collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a Prism mock of the spec: set ISENT_CONTRACT_URL (see the module docs)"]
async fn every_shared_scenario_passes_against_prism() {
    let upstream = std::env::var("ISENT_CONTRACT_URL").expect("set ISENT_CONTRACT_URL to the Prism mock's URL");
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/contract/scenarios.json");
    let scenarios: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let spec = common::spec();
    let api_errors: Vec<String> = spec["components"]["schemas"]["ApiError"]["properties"]["name"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let scenarios = scenarios["scenarios"].as_array().unwrap();
    let mut problems = Vec::new();
    for scenario in scenarios {
        problems.extend(run(scenario, &upstream, &api_errors).await);
    }
    println!("{} of {} scenarios passed", scenarios.len() - count_failed(&problems, scenarios), scenarios.len());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn count_failed(problems: &[String], scenarios: &[Value]) -> usize {
    scenarios
        .iter()
        .filter(|s| {
            let name = format!("{}:", s["name"].as_str().unwrap());
            problems.iter().any(|p| p.starts_with(&name))
        })
        .count()
}
