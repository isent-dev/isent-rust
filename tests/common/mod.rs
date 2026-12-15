//! Test helpers: a scripted HTTP stub, and sample JSON generated from the OpenAPI document.
#![allow(dead_code)]

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Map, Value, json};

/// A request the stub received.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub method: String,
    /// Path and query, as sent.
    pub target: String,
    /// Lowercased names, in order.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Recorded {
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap()
    }

    pub fn query(&self) -> Option<&str> {
        self.target.split_once('?').map(|(_, q)| q)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub fn header_count(&self, name: &str) -> usize {
        self.headers.iter().filter(|(k, _)| k == name).count()
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("a JSON body")
    }
}

/// A scripted answer.
#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub delay: Duration,
    /// Sends no content-length: the body ends when the connection closes.
    pub unsized_body: bool,
}

impl Reply {
    pub fn json(status: u16, body: Value) -> Self {
        Self {
            status,
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
            delay: Duration::ZERO,
            unsized_body: false,
        }
    }

    pub fn raw(status: u16, body: &str) -> Self {
        Self { status, headers: vec![], body: body.as_bytes().to_vec(), delay: Duration::ZERO, unsized_body: false }
    }

    pub fn binary(status: u16, body: &[u8]) -> Self {
        Self { body: body.to_vec(), ..Self::raw(status, "") }.header("content-type", "application/octet-stream")
    }

    pub fn error(status: u16, name: &str) -> Self {
        Self::json(status, json!({ "statusCode": status, "name": name, "message": format!("{name} happened") }))
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn unsized_body(mut self) -> Self {
        self.unsized_body = true;
        self
    }
}

type Handler = dyn Fn(&Recorded) -> Reply + Send + Sync;

/// An HTTP/1.1 server on 127.0.0.1 that records requests and answers from a queue, then from a handler.
pub struct Stub {
    pub url: String,
    requests: Arc<Mutex<Vec<Recorded>>>,
    queue: Arc<Mutex<VecDeque<Reply>>>,
}

impl Stub {
    pub fn start() -> Self {
        Self::with_handler(|_| Reply::json(200, json!({})))
    }

    pub fn with_handler(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let handler: Arc<Handler> = Arc::new(handler);
        let (r, q) = (requests.clone(), queue.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let (r, q, h) = (r.clone(), q.clone(), handler.clone());
                thread::spawn(move || serve(stream, r, q, h));
            }
        });
        Self { url, requests, queue }
    }

    /// Answers the next requests in order.
    pub fn reply(&self, reply: Reply) -> &Self {
        self.queue.lock().unwrap().push_back(reply);
        self
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.requests.lock().unwrap().clone()
    }

    pub fn last(&self) -> Recorded {
        self.requests().pop().expect("a request")
    }

    pub fn client(&self) -> isent::Client {
        self.builder().build().unwrap()
    }

    pub fn builder(&self) -> isent::ClientBuilder {
        isent::Client::builder().api_key("is_test_unit").base_url(&self.url)
    }
}

fn serve(
    stream: TcpStream,
    requests: Arc<Mutex<Vec<Recorded>>>,
    queue: Arc<Mutex<VecDeque<Reply>>>,
    handler: Arc<Handler>,
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
        }
    }
    let length = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let recorded = Recorded { method, target, headers, body };
    requests.lock().unwrap().push(recorded.clone());
    let reply = queue.lock().unwrap().pop_front().unwrap_or_else(|| handler(&recorded));
    thread::sleep(reply.delay);
    let reason = match reply.status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        _ => "Status",
    };
    let mut out = format!("HTTP/1.1 {} {reason}\r\nconnection: close\r\n", reply.status);
    if !reply.unsized_body {
        out.push_str(&format!("content-length: {}\r\n", reply.body.len()));
    }
    for (k, v) in &reply.headers {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str("\r\n");
    let mut stream = stream;
    let _ = stream.write_all(out.as_bytes());
    let _ = stream.write_all(&reply.body);
    let _ = stream.flush();
}

/// The OpenAPI document.
pub fn spec() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/openapi/isent.openapi.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("openapi/isent.openapi.json")).unwrap()
}

pub fn resolve<'a>(spec: &'a Value, schema: &'a Value) -> &'a Value {
    match schema.get("$ref").and_then(Value::as_str) {
        Some(r) => {
            let name = r.rsplit('/').next().unwrap();
            resolve(spec, &spec["components"]["schemas"][name])
        }
        None => schema,
    }
}

/// A JSON value for a schema with every property set (non-null branches, integers for integer-or-string).
pub fn sample(spec: &Value, schema: &Value) -> Value {
    sample_variant(spec, schema, 0)
}

/// Like [`sample`], with every enum set to its `variant`-th value (wrapping).
pub fn sample_variant(spec: &Value, schema: &Value, variant: usize) -> Value {
    let sample = |spec: &Value, schema: &Value| sample_variant(spec, schema, variant);
    let schema = resolve(spec, schema);
    if let Some(c) = schema.get("const") {
        return c.clone();
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        return values[variant % values.len()].clone();
    }
    for key in ["anyOf", "oneOf"] {
        // An anyOf of `required` lists only constrains an object's properties.
        if schema.get("properties").is_some() {
            break;
        }
        if let Some(options) = schema.get(key).and_then(Value::as_array) {
            let pick = options
                .iter()
                .find(|o| resolve(spec, o).get("type") == Some(&json!("integer")))
                .or_else(|| options.iter().find(|o| resolve(spec, o).get("type") != Some(&json!("null"))))
                .unwrap();
            return sample(spec, pick);
        }
    }
    let ty = match schema.get("type") {
        Some(Value::Array(types)) => types.iter().find(|t| *t != "null").cloned().unwrap_or(Value::Null),
        Some(t) => t.clone(),
        None if schema.get("properties").is_some() => json!("object"),
        None => Value::Null,
    };
    match ty.as_str() {
        Some("string") => match schema.get("format").and_then(Value::as_str) {
            Some("date-time") => json!("2025-12-03T00:00:00.000Z"),
            _ => json!("x1"),
        },
        Some("integer") => json!(7),
        Some("number") => json!(1.5),
        Some("boolean") => json!(true),
        Some("array") => json!([sample(spec, &schema["items"])]),
        Some("object") => {
            let mut out = Map::new();
            if let Some(props) = schema.get("properties").and_then(Value::as_object) {
                for (name, prop) in props {
                    // The spec types webhook event names as plain strings; the SDK knows them.
                    let value = match name.as_str() {
                        "events" if prop["items"]["type"] == "string" => json!(["email.sent"]),
                        "event_type" if prop["type"] == "string" => json!("email.sent"),
                        _ => sample(spec, prop),
                    };
                    out.insert(name.clone(), value);
                }
            } else if let Some(extra) = schema.get("additionalProperties") {
                let value = if extra.is_object() { sample(spec, extra) } else { json!("v") };
                out.insert("Custom_Key".into(), value);
            }
            Value::Object(out)
        }
        _ => Value::Null,
    }
}

/// Every key of `expected` (recursively, through objects and the first item of arrays) is in `actual`.
pub fn missing_keys(expected: &Value, actual: &Value, at: &str) -> Vec<String> {
    let mut out = Vec::new();
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => {
            for (k, v) in e {
                match a.get(k) {
                    None => out.push(format!("{at}.{k}")),
                    Some(av) => out.extend(missing_keys(v, av, &format!("{at}.{k}"))),
                }
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            if let (Some(e), Some(a)) = (e.first(), a.first()) {
                out.extend(missing_keys(e, a, &format!("{at}[0]")));
            }
        }
        _ => {}
    }
    out
}

/// The spec's operation for a method and path: `(operationId, operation)`.
pub fn find_operation<'a>(spec: &'a Value, method: &str, path: &str) -> Option<(&'a str, &'a Value)> {
    for (template, item) in spec["paths"].as_object().unwrap() {
        if !path_matches(template, path) {
            continue;
        }
        if let Some(op) = item.get(method.to_ascii_lowercase()) {
            return Some((op["operationId"].as_str().unwrap(), op));
        }
    }
    None
}

pub fn path_matches(template: &str, path: &str) -> bool {
    let (t, p): (Vec<_>, Vec<_>) = (template.split('/').collect(), path.split('/').collect());
    t.len() == p.len() && t.iter().zip(&p).all(|(t, p)| (t.starts_with('{') && !p.is_empty()) || t == p)
}

/// A sample 2xx answer for the operation, as the spec describes it.
pub fn sample_response(spec: &Value, op: &Value) -> Reply {
    let responses = op["responses"].as_object().unwrap();
    let (status, response) = responses.iter().find(|(s, _)| s.starts_with('2')).unwrap();
    let status = status.parse().unwrap();
    if response["content"].get("application/octet-stream").is_some() {
        return Reply::binary(status, &[0, 255]);
    }
    let schema = &response["content"]["application/json"]["schema"];
    Reply::json(status, sample(spec, schema))
}

/// A stub that answers every operation of the spec with a sample of its response.
pub fn spec_stub() -> Stub {
    let spec = Arc::new(spec());
    Stub::with_handler(move |req| match find_operation(&spec, &req.method, req.path()) {
        Some((_, op)) => sample_response(&spec, op),
        None => Reply::error(404, "not_found"),
    })
}
