#[allow(dead_code)]
#[path = "../examples/smoke.rs"]
mod smoke;

#[test]
fn smoke_mailbox_conformance_vectors() {
    let raw = std::fs::read_to_string("tests/contract/smoke-mailbox-vectors.json")
        .expect("read smoke-mailbox-vectors.json");
    let vectors: Vec<serde_json::Value> = serde_json::from_str(&raw).expect("parse smoke-mailbox-vectors.json");
    assert!(!vectors.is_empty());
    for entry in vectors {
        let input = entry["input"].as_str().expect("input string");
        let expected = entry["expected"].as_str().expect("expected string");
        let got = smoke::extract_mailbox(input).unwrap_or_default();
        assert_eq!(got, expected, "input: {input:?}");
    }

    let list_raw = std::fs::read_to_string("tests/contract/smoke-recipient-list-vectors.json")
        .expect("read smoke-recipient-list-vectors.json");
    let list_vectors: Vec<serde_json::Value> =
        serde_json::from_str(&list_raw).expect("parse smoke-recipient-list-vectors.json");
    assert!(!list_vectors.is_empty());
    for entry in list_vectors {
        let recipients: Vec<String> = entry["recipients"]
            .as_array()
            .expect("recipients array")
            .iter()
            .map(|v| v.as_str().expect("recipient string").to_string())
            .collect();
        let to = entry["to"].as_str().expect("to string");
        let expected = entry["expected"].as_bool().expect("expected bool");
        assert_eq!(smoke::has_expected_recipient(&recipients, to), expected, "entry: {entry}");
    }
}
