//! Auto-pagination: `?limit&after=<last id>` while `has_more`.

mod common;

use common::{Reply, Stub};
use futures_util::TryStreamExt;
use isent::{ListContactsParams, ListEmailsParams, ListWebhookDeliveriesParams};
use serde_json::{Value, json};

fn email(id: &str) -> Value {
    json!({
        "object": "email", "id": id, "from": "a@acme.com", "to": ["b@example.com"], "cc": [], "bcc": [],
        "reply_to": [], "subject": format!("Subject {id}"), "tags": [], "attachments": [], "status": "sent",
        "last_event": "delivered", "broadcast_id": null, "template_id": null,
        "created_at": "2025-12-03T00:00:00.000Z", "scheduled_at": null, "sent_at": null, "error": null
    })
}

fn page(ids: &[&str], has_more: bool) -> Reply {
    Reply::json(
        200,
        json!({"object": "list", "has_more": has_more, "data": ids.iter().map(|id| email(id)).collect::<Vec<_>>()}),
    )
}

#[tokio::test]
async fn walks_every_page_with_the_last_id_as_cursor() {
    let stub = Stub::start();
    stub.reply(page(&["em_3", "em_2"], true)).reply(page(&["em_1"], false));
    let ids: Vec<String> = stub
        .client()
        .emails()
        .iterate(ListEmailsParams::default().limit(2))
        .map_ok(|e| e.id)
        .try_collect()
        .await
        .unwrap();
    assert_eq!(ids, ["em_3", "em_2", "em_1"]);
    let targets: Vec<String> = stub.requests().iter().map(|r| r.target.clone()).collect();
    assert_eq!(targets, ["/emails?limit=2", "/emails?limit=2&after=em_2"]);
}

#[tokio::test]
async fn starts_after_the_given_cursor_and_keeps_the_other_params() {
    let stub = Stub::start();
    stub.reply(Reply::json(200, json!({"object": "list", "has_more": true, "data": []})));
    let mut contacts =
        stub.client().contacts().iterate(ListContactsParams::default().search("amira").limit(5).after("con_9"));
    assert!(contacts.next().await.is_none(), "an empty page ends it even with has_more");
    assert_eq!(stub.last().target, "/contacts?search=amira&limit=5&after=con_9");
}

#[tokio::test]
async fn an_error_ends_the_stream() {
    let stub = Stub::start();
    stub.reply(page(&["em_2"], true)).reply(Reply::error(404, "not_found"));
    let mut emails = stub.client().emails().iterate(ListEmailsParams::default());
    assert_eq!(emails.next().await.unwrap().unwrap().id, "em_2");
    let error = emails.next().await.unwrap().unwrap_err();
    assert_eq!(error.name(), "not_found");
    assert!(emails.next().await.is_none());
    assert_eq!(stub.requests().len(), 2);
}

#[tokio::test]
async fn pages_are_fetched_lazily() {
    let stub = Stub::start();
    stub.reply(page(&["em_2", "em_1"], true));
    let mut emails = stub.client().emails().iterate(ListEmailsParams::default());
    assert_eq!(stub.requests().len(), 0);
    emails.next().await.unwrap().unwrap();
    emails.next().await.unwrap().unwrap();
    assert_eq!(stub.requests().len(), 1);
}

#[tokio::test]
async fn webhook_deliveries_paginate_under_their_endpoint() {
    let stub = common::spec_stub();
    let mut deliveries = stub.client().webhooks().deliveries().iterate("wh_1", ListWebhookDeliveriesParams::default());
    deliveries.next().await.unwrap().unwrap();
    deliveries.next().await.unwrap().unwrap();
    let targets: Vec<String> = stub.requests().iter().map(|r| r.target.clone()).collect();
    assert_eq!(targets, ["/webhooks/wh_1/deliveries", "/webhooks/wh_1/deliveries?after=x1"]);
}

#[cfg(feature = "blocking")]
#[test]
fn the_blocking_iterator_walks_every_page() {
    let stub = Stub::start();
    stub.reply(page(&["em_3", "em_2"], true)).reply(page(&["em_1"], false));
    let client = isent::blocking::Client::from_async(stub.client()).unwrap();
    let ids: Vec<String> = client
        .emails()
        .iterate(ListEmailsParams::default())
        .map(|e| e.map(|e| e.id))
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(ids, ["em_3", "em_2", "em_1"]);
    assert_eq!(stub.requests()[1].target, "/emails?after=em_2");
}
