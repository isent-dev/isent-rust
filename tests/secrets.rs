//! Secrets (the API key, a new key's `token`, a webhook's `signing_secret`) never appear in `Debug` output, but the
//! fields and JSON keep the real values.

mod common;

use common::{Reply, Stub};
use isent::{ApiKeyCreated, CreateApiKeyRequest, WebhookWithSecret};
use serde_json::json;

fn key_json() -> serde_json::Value {
    json!({
        "object": "api_key", "id": "key_1", "name": "CI", "token_prefix": "is_live_ab", "permission": "full_access",
        "domain_id": null, "last_used_at": null, "created_at": "2026-12-03T10:00:00Z", "expires_at": "2027-01-03T10:00:00Z",
        "parent_key_id": "key_0", "token": "is_live_SUPERSECRET"
    })
}

fn webhook_json() -> serde_json::Value {
    json!({
        "object": "webhook", "id": "wh_1", "url": "https://example.com/hook", "description": null,
        "events": ["email.sent"], "status": "enabled", "failing_since": null, "created_at": "2026-12-03T10:00:00Z",
        "signing_secret": "whsec_TOPSECRET"
    })
}

#[test]
fn secrets_are_redacted_in_every_debug_form_but_kept_in_the_fields_and_json() {
    let key: ApiKeyCreated = serde_json::from_value(key_json()).unwrap();
    assert_eq!(key.token, "is_live_SUPERSECRET");
    assert_eq!(
        (key.expires_at.as_deref(), key.parent_key_id.as_deref()),
        (Some("2027-01-03T10:00:00Z"), Some("key_0"))
    );
    assert!(format!("{key:?}").contains("key_0") && format!("{key:?}").contains("2027-01-03"));
    for text in [format!("{key:?}"), format!("{key:#?}"), format!("{:?}", vec![&key]), format!("{:?}", Some(&key))] {
        assert!(!text.contains("SUPERSECRET"), "{text}");
        assert!(text.contains("<redacted>") && text.contains("key_1"), "{text}");
    }
    assert!(serde_json::to_string(&key).unwrap().contains("is_live_SUPERSECRET"));

    let webhook: WebhookWithSecret = serde_json::from_value(webhook_json()).unwrap();
    assert_eq!(webhook.signing_secret, "whsec_TOPSECRET");
    for text in [format!("{webhook:?}"), format!("{webhook:#?}"), format!("{:?}", vec![&webhook])] {
        assert!(!text.contains("TOPSECRET"), "{text}");
        assert!(text.contains("<redacted>") && text.contains("wh_1"), "{text}");
    }
    assert!(serde_json::to_string(&webhook).unwrap().contains("whsec_TOPSECRET"));
}

#[tokio::test]
async fn a_response_wrapping_a_secret_is_redacted_too() {
    let stub = Stub::start();
    stub.reply(Reply::json(201, key_json()));
    let created = stub.client().api_keys().create(&CreateApiKeyRequest::new("CI")).await.unwrap();
    assert_eq!(created.token, "is_live_SUPERSECRET");
    assert!(!format!("{created:?}").contains("SUPERSECRET"));
    assert!(!format!("{created:#?}").contains("SUPERSECRET"));

    stub.reply(Reply::json(200, webhook_json()));
    let rotated = stub.client().webhooks().rotate_secret("wh_1").await.unwrap();
    assert_eq!(rotated.signing_secret, "whsec_TOPSECRET");
    assert!(!format!("{rotated:?}").contains("TOPSECRET"));
}

#[test]
fn the_client_and_its_builder_never_print_the_api_key() {
    let builder = isent::Client::builder().api_key("is_test_SUPERSECRET").header("x-trace", "1");
    let text = format!("{builder:?} {builder:#?}");
    assert!(!text.contains("SUPERSECRET"), "{text}");
    let client = builder.build().unwrap();
    let text = format!("{client:?} {client:#?} {:?}", client.api_keys());
    assert!(!text.contains("SUPERSECRET"), "{text}");
    #[cfg(feature = "blocking")]
    {
        let blocking = isent::blocking::Client::from_async(client).unwrap();
        let text = format!("{blocking:?} {blocking:#?}");
        assert!(!text.contains("SUPERSECRET"), "{text}");
    }
}
