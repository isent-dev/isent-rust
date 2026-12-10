//! Webhook verification against the shared vectors in tests/contract/webhook-vectors.json, and the typed events.

mod common;

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use isent::webhooks::{self, Reason, Verifier, WebhookEvent};
use isent::{HeaderMap, WebhookEventType};
use serde_json::{Value, json};

fn vectors() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/contract/webhook-vectors.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

#[test]
fn every_shared_vector() {
    let vectors = vectors();
    let verifier = Verifier::new(vectors["secret"].as_str().unwrap())
        .unwrap()
        .with_tolerance(Duration::from_secs(vectors["tolerance"].as_u64().unwrap()));
    let cases = vectors["cases"].as_array().unwrap();
    assert!(cases.len() >= 12);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let payload = case["payload"].as_str().unwrap().as_bytes();
        let headers: HashMap<String, String> = case["headers"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect();
        let now = at(case["now"].as_u64().unwrap());
        let result = verifier.verify_at(payload, &headers, now);
        match case["expect"].as_str().unwrap() {
            "valid" => {
                let event = result.unwrap_or_else(|e| panic!("{name}: {e}"));
                let raw: Value = serde_json::from_slice(payload).unwrap();
                assert_eq!(event.event_type(), raw["type"], "{name}");
                assert_eq!(serde_json::to_value(&event).unwrap(), raw, "{name}: the event keeps every field");
            }
            reason => {
                let error = result.err().unwrap_or_else(|| panic!("{name}: verified"));
                assert_eq!(error.reason().as_str(), reason, "{name}");
            }
        }
    }
}

#[test]
fn sign_and_verify_round_trip_through_every_header_type() {
    let secret = vectors()["secret"].as_str().unwrap().to_owned();
    let body = br#"{"type":"email.sent","created_at":"2025-12-03T00:00:00.000Z","data":{"email_id":"em_1","from":"a@acme.com","to":["b@example.com"],"subject":"Hi","tags":[{"name":"k","value":"v"}],"broadcast_id":null,"created_at":"2025-12-03T00:00:00.000Z"}}"#;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let signature = webhooks::sign(&secret, "msg_1", now, body).unwrap();
    assert!(signature.starts_with("v1,"));

    let pairs = [
        ("Webhook-Id", "msg_1".to_owned()),
        ("WEBHOOK-TIMESTAMP", now.to_string()),
        ("webhook-signature", signature.clone()),
    ];
    let event = webhooks::verify(&secret, body, &pairs).unwrap();
    let WebhookEvent::EmailSent(event) = event else { panic!("{event:?}") };
    assert_eq!(event.data.email_id, "em_1");
    assert_eq!(event.data.tags[0].name, "k");

    let mut map = HeaderMap::new();
    map.insert("webhook-id", "msg_1".parse().unwrap());
    map.insert("webhook-timestamp", now.to_string().parse().unwrap());
    map.append("webhook-signature", "v1,AAAA".parse().unwrap());
    map.append("webhook-signature", signature.parse().unwrap());
    assert!(webhooks::verify(&secret, body, &map).is_ok(), "several header values are joined");

    let mut dup_id_map = HeaderMap::new();
    dup_id_map.append("webhook-id", "msg_1".parse().unwrap());
    dup_id_map.append("webhook-id", "msg_2".parse().unwrap());
    dup_id_map.insert("webhook-timestamp", now.to_string().parse().unwrap());
    dup_id_map.insert("webhook-signature", signature.parse().unwrap());
    assert_eq!(webhooks::verify(&secret, body, &dup_id_map).unwrap_err().reason(), &Reason::InvalidSignature);

    // Repeated singleton headers where one HeaderValue contains non-UTF-8 bytes still fail closed on raw cardinality,
    // and single non-UTF-8 singleton headers fail closed with InvalidSignature / InvalidTimestamp rather than MissingHeaders.
    let mut non_utf8_dup_id = HeaderMap::new();
    non_utf8_dup_id.append("webhook-id", "msg_1".parse().unwrap());
    non_utf8_dup_id.append("webhook-id", reqwest::header::HeaderValue::from_bytes(b"msg_\xff").unwrap());
    non_utf8_dup_id.insert("webhook-timestamp", now.to_string().parse().unwrap());
    non_utf8_dup_id.insert("webhook-signature", signature.parse().unwrap());
    assert_eq!(webhooks::verify(&secret, body, &non_utf8_dup_id).unwrap_err().reason(), &Reason::InvalidSignature);

    let mut non_utf8_single_id = HeaderMap::new();
    non_utf8_single_id.insert("webhook-id", reqwest::header::HeaderValue::from_bytes(b"msg_\xff").unwrap());
    non_utf8_single_id.insert("webhook-timestamp", now.to_string().parse().unwrap());
    non_utf8_single_id.insert("webhook-signature", signature.parse().unwrap());
    assert_eq!(webhooks::verify(&secret, body, &non_utf8_single_id).unwrap_err().reason(), &Reason::InvalidSignature);

    let mut non_utf8_dup_ts = HeaderMap::new();
    non_utf8_dup_ts.insert("webhook-id", "msg_1".parse().unwrap());
    non_utf8_dup_ts.append("webhook-timestamp", now.to_string().parse().unwrap());
    non_utf8_dup_ts.append("webhook-timestamp", reqwest::header::HeaderValue::from_bytes(b"1710000000\xff").unwrap());
    non_utf8_dup_ts.insert("webhook-signature", signature.parse().unwrap());
    assert_eq!(webhooks::verify(&secret, body, &non_utf8_dup_ts).unwrap_err().reason(), &Reason::InvalidTimestamp);

    let mut non_utf8_single_ts = HeaderMap::new();
    non_utf8_single_ts.insert("webhook-id", "msg_1".parse().unwrap());
    non_utf8_single_ts
        .insert("webhook-timestamp", reqwest::header::HeaderValue::from_bytes(b"1710000000\xff").unwrap());
    non_utf8_single_ts.insert("webhook-signature", signature.parse().unwrap());
    assert_eq!(webhooks::verify(&secret, body, &non_utf8_single_ts).unwrap_err().reason(), &Reason::InvalidTimestamp);

    let coalesced_id =
        [("webhook-id", "msg_1, msg_2"), ("webhook-timestamp", &now.to_string()), ("webhook-signature", &signature)];
    assert_eq!(webhooks::verify(&secret, body, &coalesced_id).unwrap_err().reason(), &Reason::InvalidSignature);

    let coalesced_sig_val = format!("v1,AAAA, {signature}");
    let coalesced_sig =
        [("webhook-id", "msg_1"), ("webhook-timestamp", &now.to_string()), ("webhook-signature", &coalesced_sig_val)];
    assert!(webhooks::verify(&secret, body, &coalesced_sig).is_ok());

    let vec: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    assert!(webhooks::verify(&secret, body, &vec).is_ok());
    let btree: std::collections::BTreeMap<&str, &str> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    assert!(webhooks::verify(&secret, body, &btree).is_ok());
}

#[test]
fn bad_secrets_timestamps_and_payloads() {
    assert_eq!(Verifier::new("whsec_").unwrap_err().reason(), &Reason::InvalidSecret);
    assert_eq!(Verifier::new("whsec_***").unwrap_err().reason(), &Reason::InvalidSecret);
    assert!(webhooks::sign("nope!", "a", 1, b"").is_err());

    let secret = "whsec_c2VjcmV0";
    let verifier = Verifier::new(secret).unwrap();
    let headers = |ts: &str, sig: &str| {
        vec![
            ("webhook-id", "m".to_owned()),
            ("webhook-timestamp", ts.to_owned()),
            ("webhook-signature", sig.to_owned()),
        ]
    };
    let check = |body: &[u8], ts: &str, sig: &str| {
        verifier.verify_at(body, &headers(ts, sig), at(1000)).unwrap_err().reason().clone()
    };
    assert_eq!(check(b"{}", "-5", "v1,x"), Reason::InvalidTimestamp);
    assert_eq!(check(b"{}", "1e3", "v1,x"), Reason::InvalidTimestamp);
    assert_eq!(check(b"{}", "99999999999999999999999", "v1,x"), Reason::InvalidTimestamp);
    assert_eq!(check(b"{}", "1000", ""), Reason::MissingHeaders);
    assert_eq!(check(b"{}", "1000", "v1,not base64!"), Reason::InvalidSignature);
    let sig = verifier.sign("m", 1000, b"not json");
    assert_eq!(check(b"not json", "1000", &sig), Reason::InvalidPayload);
    let sig = verifier.sign("m", 1000, b"{\"no\":\"type\"}");
    assert_eq!(check(b"{\"no\":\"type\"}", "1000", &sig), Reason::InvalidPayload);
    let body = br#"{"type":"email.sent","created_at":"x","data":{}}"#;
    let sig = verifier.sign("m", 1000, body);
    assert_eq!(check(body, "1000", &sig), Reason::InvalidPayload, "a known type with the wrong shape");

    let short = Verifier::new(secret).unwrap().with_tolerance(Duration::from_secs(10));
    let body = br#"{"type":"something.new","created_at":"x","data":{"a":1}}"#;
    let sig = short.sign("m", 989, body);
    assert_eq!(short.verify_at(body, &headers("989", &sig), at(1000)).unwrap_err().reason(), &Reason::TimestampTooOld);
    let sig = short.sign("m", 990, body);
    let event = short.verify_at(body, &headers("990", &sig), at(1000)).unwrap();
    let WebhookEvent::Unknown(unknown) = &event else { panic!("{event:?}") };
    assert_eq!((unknown.r#type.as_str(), &unknown.data), ("something.new", &json!({"a": 1})));
    assert_eq!(event.event_type(), "something.new");
    assert!(!format!("{verifier:?}").contains("c2VjcmV0"));

    // An undecodable (non-ASCII) webhook-signature HeaderValue fails closed even with another valid signature.
    let valid_sig = short.sign("m", 990, body);
    for bad_first in [false, true] {
        let mut map = reqwest::header::HeaderMap::new();
        map.insert("webhook-id", reqwest::header::HeaderValue::from_static("m"));
        map.insert("webhook-timestamp", reqwest::header::HeaderValue::from_static("990"));
        let bad = reqwest::header::HeaderValue::from_bytes(b"v1,\xff\xfe").unwrap();
        let good = reqwest::header::HeaderValue::from_str(&valid_sig).unwrap();
        if bad_first {
            map.append("webhook-signature", bad);
            map.append("webhook-signature", good);
        } else {
            map.append("webhook-signature", good);
            map.append("webhook-signature", bad);
        }
        assert_eq!(
            short.verify_at(body, &map, at(1000)).unwrap_err().reason(),
            &Reason::InvalidSignature,
            "non-ASCII webhook-signature header must fail closed (bad_first={bad_first})",
        );
    }
}

#[test]
fn every_event_type_of_the_spec_parses_into_its_variant() {
    let spec = common::spec();
    let mut seen = 0;
    for (name, item) in spec["webhooks"].as_object().unwrap() {
        let schema = &item["post"]["requestBody"]["content"]["application/json"]["schema"];
        let sample = common::sample(&spec, schema);
        assert_eq!(sample["type"], name.as_str());
        let event: WebhookEvent = serde_json::from_value(sample.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!matches!(event, WebhookEvent::Unknown(_)), "{name}");
        assert_eq!(event.event_type(), name);
        assert_eq!(event.created_at(), sample["created_at"]);
        assert!(!matches!(WebhookEventType::from(name.as_str()), WebhookEventType::Unknown(_)));
        let back = serde_json::to_value(&event).unwrap();
        assert!(common::missing_keys(&sample, &back, name).is_empty(), "{name}: {back}");
        seen += 1;
    }
    assert_eq!(seen, 17);
}
