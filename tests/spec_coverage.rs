//! Fails when the OpenAPI document has a schema, a property, an enum value or a query parameter this SDK does not
//! model, so that spec drift breaks CI. Every sample goes through the SDK's type and back, and must keep every key.

mod common;

use std::collections::BTreeMap;

use common::{missing_keys, resolve, sample, sample_variant, spec};
use isent::webhooks::WebhookEvent;
use isent::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Through the type and back: the JSON out, and the value's `Debug`.
type RoundTrip = fn(&Value) -> Result<(Value, String), String>;

fn round_trip<T: DeserializeOwned + Serialize + std::fmt::Debug>(value: &Value) -> Result<(Value, String), String> {
    let typed: T = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    Ok((serde_json::to_value(&typed).map_err(|e| e.to_string())?, format!("{typed:?}")))
}

macro_rules! registry {
    ($($name:literal => $ty:ty),* $(,)?) => {{
        let mut map: BTreeMap<&'static str, RoundTrip> = BTreeMap::new();
        $( map.insert($name, round_trip::<$ty> as RoundTrip); )*
        map
    }};
}

fn schemas() -> BTreeMap<&'static str, RoundTrip> {
    registry! {
        "ApiKey" => ApiKey,
        "ApiKeyCreated" => ApiKeyCreated,
        "ApiKeyList" => List<ApiKey>,
        "AutomationRun" => AutomationRun,
        "Broadcast" => Broadcast,
        "BroadcastList" => List<Broadcast>,
        "Contact" => Contact,
        "ContactList" => List<Contact>,
        "ContactTopic" => ContactTopic,
        "ContactTopicList" => List<ContactTopic>,
        "DeletedObject" => DeletedObject,
        "DeletedSuppression" => DeletedSuppression,
        "DnsRecord" => DnsRecord,
        "Domain" => Domain,
        "DomainList" => List<Domain>,
        "Email" => Email,
        "EmailAttachment" => EmailAttachment,
        "EmailDetail" => EmailDetail,
        "EmailEvent" => EmailEvent,
        "EmailList" => List<Email>,
        "EmailTag" => Tag,
        "EventAccepted" => EventAccepted,
        "ReceivedEmail" => ReceivedEmail,
        "ReceivedEmailAttachment" => ReceivedEmailAttachment,
        "ReceivedEmailDetail" => ReceivedEmailDetail,
        "ReceivedEmailList" => List<ReceivedEmail>,
        "SandboxEmail" => SandboxEmail,
        "Segment" => Segment,
        "SegmentContactRemoved" => SegmentContactRemoved,
        "SegmentContactsAdded" => SegmentContactsAdded,
        "SegmentList" => List<Segment>,
        "SendBatchResponse" => SendBatchResponse,
        "SendEmailRequest" => SendEmailRequest,
        "SendEmailResponse" => SendEmailResponse,
        "Suppression" => Suppression,
        "SuppressionList" => List<Suppression>,
        "Template" => Template,
        "TemplateList" => List<Template>,
        "TemplateVariable" => TemplateVariable,
        "Topic" => Topic,
        "TopicList" => List<Topic>,
        "Webhook" => Webhook,
        "WebhookDelivery" => WebhookDelivery,
        "WebhookDeliveryList" => List<WebhookDelivery>,
        "WebhookList" => List<Webhook>,
        "WebhookWithSecret" => WebhookWithSecret,
        // Every event schema is one variant of the WebhookEvent union.
        "EmailSentEvent" => WebhookEvent,
        "EmailDeliveredEvent" => WebhookEvent,
        "EmailDeliveryDelayedEvent" => WebhookEvent,
        "EmailBouncedEvent" => WebhookEvent,
        "EmailComplainedEvent" => WebhookEvent,
        "EmailOpenedEvent" => WebhookEvent,
        "EmailClickedEvent" => WebhookEvent,
        "EmailSuppressedEvent" => WebhookEvent,
        "EmailReceivedEvent" => WebhookEvent,
        "EmailScheduledEvent" => WebhookEvent,
        "EmailFailedEvent" => WebhookEvent,
        "DomainCreatedEvent" => WebhookEvent,
        "DomainUpdatedEvent" => WebhookEvent,
        "DomainDeletedEvent" => WebhookEvent,
        "ContactCreatedEvent" => WebhookEvent,
        "ContactUpdatedEvent" => WebhookEvent,
        "ContactDeletedEvent" => WebhookEvent,
    }
}

/// Request bodies, by operationId.
fn bodies() -> BTreeMap<&'static str, RoundTrip> {
    registry! {
        "emails.send" => SendEmailRequest,
        "emails.simulate" => SimulateEmailRequest,
        "emails.batch" => Vec<BatchEmailRequest>,
        "emails.update" => UpdateEmailRequest,
        "domains.create" => CreateDomainRequest,
        "domains.update" => UpdateDomainRequest,
        "apiKeys.create" => CreateApiKeyRequest,
        "contacts.create" => CreateContactRequest,
        "contacts.update" => UpdateContactRequest,
        "contacts.topics.update" => Vec<TopicSubscription>,
        "segments.create" => CreateSegmentRequest,
        "segments.update" => UpdateSegmentRequest,
        "segments.contacts.add" => AddSegmentContactsRequest,
        "topics.create" => CreateTopicRequest,
        "topics.update" => UpdateTopicRequest,
        "broadcasts.create" => CreateBroadcastRequest,
        "broadcasts.update" => UpdateBroadcastRequest,
        "broadcasts.send" => SendBroadcastRequest,
        "templates.create" => CreateTemplateRequest,
        "templates.update" => UpdateTemplateRequest,
        "events.send" => SendEventRequest,
        "webhooks.create" => CreateWebhookRequest,
        "webhooks.update" => UpdateWebhookRequest,
        "webhooks.test" => TestWebhookRequest,
        "suppressions.create" => CreateSuppressionRequest,
    }
}

/// Query parameters, by operationId.
fn queries() -> BTreeMap<&'static str, RoundTrip> {
    registry! {
        "emails.list" => ListEmailsParams,
        "receivedEmails.list" => ListReceivedEmailsParams,
        "contacts.list" => ListContactsParams,
        "broadcasts.list" => ListBroadcastsParams,
        "suppressions.list" => ListSuppressionsParams,
        "webhooks.deliveries.list" => ListWebhookDeliveriesParams,
    }
}

fn operations(spec: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for item in spec["paths"].as_object().unwrap().values() {
        for op in item.as_object().unwrap().values() {
            out.push((op["operationId"].as_str().unwrap().to_owned(), op.clone()));
        }
    }
    out
}

fn max_enum_len(spec: &Value, schema: &Value, depth: usize) -> usize {
    if depth > 8 {
        return 1;
    }
    let schema = resolve(spec, schema);
    let mut max = schema.get("enum").and_then(Value::as_array).map_or(1, Vec::len);
    if let Some(obj) = schema.as_object() {
        for (k, v) in obj {
            if k == "enum" {
                continue;
            }
            match v {
                Value::Object(_) => max = max.max(max_enum_len(spec, v, depth + 1)),
                Value::Array(items) => {
                    for item in items {
                        max = max.max(max_enum_len(spec, item, depth + 1));
                    }
                }
                _ => {}
            }
        }
    }
    max
}

/// Every enum value, and every property, survives the trip through `check`.
fn check_schema(name: &str, spec: &Value, schema: &Value, check: RoundTrip) -> Vec<String> {
    let mut problems = Vec::new();
    for variant in 0..max_enum_len(spec, schema, 0) {
        let value = sample_variant(spec, schema, variant);
        match check(&value) {
            Err(e) => problems.push(format!("{name}: does not parse {value}: {e}")),
            Ok((out, debug)) => {
                for key in missing_keys(&value, &out, name) {
                    problems.push(format!("{key}: not modelled"));
                }
                if debug.contains("Unknown(") {
                    problems.push(format!("{name}: an enum value is not known in {value}"));
                }
            }
        }
    }
    problems
}

/// What the spec's components have that the SDK does not model.
fn schema_problems(spec: &Value) -> Vec<String> {
    let registry = schemas();
    let mut problems = Vec::new();
    for (name, schema) in spec["components"]["schemas"].as_object().unwrap() {
        match name.as_str() {
            "AttachmentDownload" => {
                // The wire body is a byte sequence, outside the JSON round-trip checks.
                if schema["type"] != "string" || schema["format"] != "binary" {
                    problems.push("AttachmentDownload must describe raw bytes".into());
                }
            }
            "ApiError" => {
                for value in schema["properties"]["name"]["enum"].as_array().unwrap() {
                    if matches!(ErrorName::from(value.as_str().unwrap()), ErrorName::Unknown(_)) {
                        problems.push(format!("ErrorName does not know {value}"));
                    }
                }
            }
            "WebhookEvent" => {
                let mapping = schema["discriminator"]["mapping"].as_object().unwrap();
                assert_eq!(mapping.len(), 17);
                for event in mapping.keys() {
                    if matches!(WebhookEventType::from(event.as_str()), WebhookEventType::Unknown(_)) {
                        problems.push(format!("WebhookEventType does not know {event}"));
                    }
                }
            }
            _ => match registry.get(name.as_str()) {
                None => problems.push(format!("{name}: no type for this schema")),
                Some(check) => problems.extend(check_schema(name, spec, schema, *check)),
            },
        }
    }
    problems
}

/// What the spec's request bodies and query parameters have that the SDK does not model.
fn request_problems(spec: &Value) -> Vec<String> {
    let (bodies, queries) = (self::bodies(), self::queries());
    let mut problems = Vec::new();
    let mut with_body = 0;
    for (id, op) in operations(spec) {
        if let Some(schema) = op.pointer("/requestBody/content/application~1json/schema") {
            with_body += 1;
            match bodies.get(id.as_str()) {
                None => problems.push(format!("{id}: no type for the request body")),
                Some(check) => problems.extend(check_schema(&id, spec, &not_modelled(&id, spec, schema), *check)),
            }
        }
        let params: Vec<&Value> =
            op["parameters"].as_array().map(|p| p.iter().filter(|p| p["in"] == "query").collect()).unwrap_or_default();
        if params.is_empty() {
            continue;
        }
        let properties: serde_json::Map<String, Value> =
            params.iter().map(|p| (p["name"].as_str().unwrap().to_owned(), p["schema"].clone())).collect();
        match queries.get(id.as_str()) {
            None => problems.push(format!("{id}: no type for the query")),
            Some(check) => problems.extend(check_schema(&id, spec, &json!({ "properties": properties }), *check)),
        }
    }
    if with_body != bodies.len() {
        problems.push(format!("the spec has {with_body} request bodies, this test {}", bodies.len()));
    }
    problems
}

/// The spec's properties the SDK leaves out on purpose: a batch takes no attachments and no scheduling (the API
/// refuses them), so `BatchEmailRequest` has neither.
const NOT_MODELLED: [(&str, &str); 2] = [("emails.batch", "attachments"), ("emails.batch", "scheduled_at")];

/// The schema of a request body without the properties in [`NOT_MODELLED`].
fn not_modelled(id: &str, spec: &Value, schema: &Value) -> Value {
    let mut schema = resolve(spec, schema).clone();
    if let Some(items) = schema.get_mut("items") {
        *items = resolve(spec, items).clone();
    }
    for (op, prop) in NOT_MODELLED {
        if op == id {
            let object = schema.get_mut("items").unwrap_or_else(|| panic!("{id} is not a list"));
            let removed = object["properties"].as_object_mut().unwrap().remove(prop);
            assert!(removed.is_some(), "{id}.{prop} is no longer in the spec: drop it from NOT_MODELLED");
        }
    }
    schema
}

#[test]
fn every_schema_and_property_is_modelled() {
    let spec = spec();
    let problems = schema_problems(&spec);
    let webhook_types: Vec<&String> = spec["webhooks"].as_object().unwrap().keys().collect();
    assert_eq!(webhook_types.len(), WebhookEventType::ALL.len());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_request_body_and_query_is_modelled() {
    let problems = request_problems(&spec());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The checks catch drift: a property, an enum value or a query parameter the SDK does not model.
#[test]
fn coverage_catches_drift() {
    type Change = fn(&mut Value);
    type Check = fn(&Value) -> Vec<String>;
    let cases: [(&str, Change, Check, &str); 5] = [
        (
            "schema property",
            |spec| spec["components"]["schemas"]["Template"]["properties"]["thumbnail"] = json!({"type": "string"}),
            schema_problems,
            "Template.thumbnail: not modelled",
        ),
        (
            "enum value",
            |spec| {
                spec["components"]["schemas"]["Template"]["properties"]["editor"]["enum"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("markdown"))
            },
            schema_problems,
            "Template: an enum value is not known",
        ),
        (
            "request property",
            |spec| {
                spec["paths"]["/templates"]["post"]["requestBody"]["content"]["application/json"]["schema"]["properties"]
                    ["thumbnail"] = json!({"type": "string"})
            },
            request_problems,
            "templates.create.thumbnail: not modelled",
        ),
        (
            "request enum value",
            |spec| {
                spec["paths"]["/templates"]["post"]["requestBody"]["content"]["application/json"]["schema"]["properties"]
                    ["variables"]["items"]["properties"]["type"]["enum"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("color"))
            },
            request_problems,
            "templates.create: an enum value is not known",
        ),
        (
            "query parameter",
            |spec| {
                spec["paths"]["/emails"]["get"]["parameters"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"name": "status", "in": "query", "schema": {"type": "string"}}))
            },
            request_problems,
            "emails.list.status: not modelled",
        ),
    ];
    for (name, change, check, want) in cases {
        let mut spec = spec();
        assert!(check(&spec).is_empty(), "{name}: the unchanged spec already fails");
        change(&mut spec);
        let problems = check(&spec);
        assert!(problems.iter().any(|p| p.contains(want)), "{name}: want {want:?} in {problems:?}");
    }
}

/// The emptiest value of each type a property takes, and `null` when the property is nullable.
fn empties(spec: &Value, schema: &Value) -> Vec<Value> {
    let schema = resolve(spec, schema);
    let mut types: Vec<String> = match schema.get("type") {
        Some(Value::String(t)) => vec![t.clone()],
        Some(Value::Array(ts)) => ts.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect(),
        _ => vec![],
    };
    for key in ["anyOf", "oneOf"] {
        for option in schema.get(key).and_then(Value::as_array).into_iter().flatten() {
            if let Some(Value::String(t)) = resolve(spec, option).get("type") {
                types.push(t.clone());
            }
        }
    }
    if schema.get("enum").is_some() {
        types.retain(|t| t == "null");
        types.insert(0, "enum".into());
    }
    types
        .iter()
        .map(|t| match t.as_str() {
            "enum" => schema["enum"][0].clone(),
            "string" => json!(""),
            "integer" | "number" => json!(0),
            "boolean" => json!(false),
            "array" => json!([]),
            "object" if schema.get("required").is_some() => sample(spec, schema),
            "object" => json!({}),
            _ => Value::Null,
        })
        .collect()
}

/// What the SDK sends for a body: email recipients (`to`, `cc`, `bcc`, `reply_to`) always as arrays, a single
/// address as a list of one.
fn as_sent(id: &str, mut body: Value) -> Value {
    if !id.starts_with("emails.") {
        return body;
    }
    for key in ["to", "cc", "bcc", "reply_to"] {
        if let Some(value) = body.get_mut(key).filter(|v| v.is_string()) {
            *value = json!([value.take()]);
        }
    }
    body
}

/// Omitted and explicitly empty differ: `{}` stays `{}`, and `""`, `false`, `0`, `[]`, `{}` and `null` (where the
/// spec takes them) are sent as given, so a caller can clear a field.
#[test]
fn omitted_and_empty_fields_are_sent_apart() {
    let spec = spec();
    let bodies = bodies();
    let mut problems = Vec::new();
    let mut checked = 0;
    for (id, op) in operations(&spec) {
        let Some(schema) = op.pointer("/requestBody/content/application~1json/schema") else { continue };
        let schema = resolve(&spec, schema);
        let Some(props) = schema.get("properties").and_then(Value::as_object) else { continue };
        let check = bodies[id.as_str()];
        let required: Vec<&str> =
            schema["required"].as_array().map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let base: serde_json::Map<String, Value> =
            required.iter().map(|name| (name.to_string(), sample(&spec, &props[*name]))).collect();
        match check(&Value::Object(base.clone())) {
            Ok((out, _)) if out == as_sent(&id, Value::Object(base.clone())) => {}
            other => problems.push(format!("{id}: required fields only came back as {other:?}")),
        }
        for (name, prop) in props {
            for empty in empties(&spec, prop) {
                let mut input = base.clone();
                input.insert(name.clone(), empty.clone());
                let input = Value::Object(input);
                checked += 1;
                match check(&input) {
                    Ok((out, _)) if out == as_sent(&id, input.clone()) => {}
                    other => problems.push(format!("{id}.{name} = {empty}: came back as {other:?}")),
                }
            }
        }
    }
    assert!(checked > 100, "only {checked} cases");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn update_requests_built_in_code_keep_omitted_and_empty_apart() {
    let json = |v: &dyn erased::Ser| v.to_json();
    assert_eq!(json(&UpdateTemplateRequest::new()), json!({}));
    assert_eq!(json(&UpdateTemplateRequest::new().html("").variables(vec![])), json!({"html": "", "variables": []}));
    assert_eq!(json(&UpdateTemplateRequest::new().clear_text()), json!({"text": null}));
    assert_eq!(json(&UpdateTemplateRequest::new().text("")), json!({"text": ""}));
    assert_eq!(json(&UpdateContactRequest::new().properties(Metadata::new())), json!({"properties": {}}));
    assert_eq!(json(&UpdateContactRequest::new().unsubscribed(false)), json!({"unsubscribed": false}));
    assert_eq!(json(&UpdateDomainRequest::new().open_tracking(false)), json!({"open_tracking": false}));
    assert_eq!(json(&UpdateWebhookRequest::new().events(vec![])), json!({"events": []}));
    assert_eq!(json(&UpdateSegmentRequest::new().filter(Metadata::new())), json!({"filter": {}}));
    assert_eq!(
        json(&UpdateBroadcastRequest::new().clear_segment_id().subject("")),
        json!({"segment_id": null, "subject": ""})
    );
    assert_eq!(json(&UpdateTopicRequest::new().description("")), json!({"description": ""}));
    assert_eq!(json(&UpdateDomainRequest::new().clear_tracking_subdomain()), json!({"tracking_subdomain": null}));
    assert_eq!(json(&UpdateWebhookRequest::new().clear_description()), json!({"description": null}));
    assert_eq!(json(&UpdateWebhookRequest::new().description("")), json!({"description": ""}));
    assert_eq!(json(&UpdateBroadcastRequest::new().clear_from()), json!({"from": null}));
    assert_eq!(json(&UpdateBroadcastRequest::new().from("")), json!({"from": ""}));
}

mod erased {
    pub trait Ser {
        fn to_json(&self) -> serde_json::Value;
    }

    impl<T: serde::Serialize> Ser for T {
        fn to_json(&self) -> serde_json::Value {
            serde_json::to_value(self).unwrap()
        }
    }
}
