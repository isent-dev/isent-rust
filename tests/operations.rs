//! Every operation of the spec, against a stub that answers with samples of the spec's responses: the method, path,
//! query and body sent, and that the answer parses. Fails when the spec has an operation this SDK does not call.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;

use common::{find_operation, spec, spec_stub};
use isent::*;
use serde_json::{Value, json};

type Call = Box<dyn Fn(Client) -> Pin<Box<dyn Future<Output = Result<()>> + Send>>>;

struct Case {
    call: Call,
    method: &'static str,
    path: &'static str,
    query: Option<&'static str>,
    body: Option<Value>,
}

macro_rules! case {
    ($cases:ident, $id:literal, $method:literal $path:literal, |$c:ident| $call:expr $(, query = $q:literal)? $(, body = $b:expr)?) => {
        let previous = $cases.insert($id, Case {
            call: Box::new(|$c: Client| Box::pin(async move { $call.await.map(|_| ()) })),
            method: $method,
            path: $path,
            query: None $(.or(Some($q)))?,
            body: None $(.or(Some($b)))?,
        });
        assert!(previous.is_none(), "{} twice", $id);
    };
}

fn email() -> SendEmailRequest {
    SendEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Hi").html("<p>Hi</p>")
}

fn batch_email() -> BatchEmailRequest {
    BatchEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Hi").html("<p>Hi</p>")
}

fn cases() -> BTreeMap<&'static str, Case> {
    let mut cases = BTreeMap::new();
    let email_json = json!({"from": "Acme <hello@mail.acme.com>", "to": ["amira@example.com"], "subject": "Hi", "html": "<p>Hi</p>"});

    case!(cases, "emails.send", "POST" "/emails", |c| async move { c.emails().send(&email()).await }, body = email_json.clone());
    case!(cases, "emails.batch", "POST" "/emails/batch", |c| async move { c.emails().batch(&[batch_email(), batch_email()]).await }, body = json!([email_json.clone(), email_json.clone()]));
    case!(cases, "emails.list", "GET" "/emails", |c| async move { c.emails().list(&ListEmailsParams::default().limit(5).after("em_0")).await }, query = "limit=5&after=em_0");
    case!(cases, "emails.get", "GET" "/emails/em_1", |c| async move { c.emails().get("em_1").await });
    case!(cases, "emails.update", "PATCH" "/emails/em_1", |c| async move { c.emails().update("em_1", &UpdateEmailRequest::new("in 1 hour")).await }, body = json!({"scheduled_at": "in 1 hour"}));
    case!(cases, "emails.cancel", "POST" "/emails/em_1/cancel", |c| async move { c.emails().cancel("em_1").await });

    case!(cases, "emails.simulate", "POST" "/sandbox/emails", |c| async move { c.emails().simulate(&SimulateEmailRequest::new("sender@example.com", "me@example.com", "Hi", SandboxEventType::EmailReceived).text("Message")).await }, body = json!({"from": "sender@example.com", "to": ["me@example.com"], "subject": "Hi", "event": "email.received", "text": "Message"}));

    case!(cases, "receivedEmails.list", "GET" "/received-emails", |c| async move { c.received_emails().list(&ListReceivedEmailsParams::default().recipient("a+b@example.com").domain_id("dom_1").query("a & b").limit(4).after("em_0")).await }, query = "recipient=a%2Bb%40example.com&domain_id=dom_1&query=a+%26+b&limit=4&after=em_0");
    case!(cases, "receivedEmails.get", "GET" "/received-emails/em_1", |c| async move { c.received_emails().get("em_1").await });
    case!(cases, "receivedEmails.attachments.download", "GET" "/received-emails/em_1/attachments/att_1", |c| async move { c.received_emails().attachments().download("em_1", "att_1").await });

    case!(cases, "domains.list", "GET" "/domains", |c| async move { c.domains().list().await });
    case!(cases, "domains.create", "POST" "/domains", |c| async move { c.domains().create(&CreateDomainRequest::new("mail.acme.com").open_tracking(true).tls(Tls::Opportunistic)).await }, body = json!({"name": "mail.acme.com", "open_tracking": true, "tls": "opportunistic"}));
    case!(cases, "domains.get", "GET" "/domains/dom_1", |c| async move { c.domains().get("dom_1").await });
    case!(cases, "domains.update", "PATCH" "/domains/dom_1", |c| async move { c.domains().update("dom_1", &UpdateDomainRequest::new().tls(Tls::Enforced).clear_tracking_subdomain().clear_dedicated_ip_id()).await }, body = json!({"tls": "enforced", "tracking_subdomain": null, "dedicated_ip_id": null}));
    case!(cases, "domains.delete", "DELETE" "/domains/dom_1", |c| async move { c.domains().delete("dom_1").await });
    case!(cases, "domains.verify", "POST" "/domains/dom_1/verify", |c| async move { c.domains().verify("dom_1").await });

    case!(cases, "apiKeys.list", "GET" "/api-keys", |c| async move { c.api_keys().list().await });
    case!(cases, "apiKeys.create", "POST" "/api-keys", |c| async move { c.api_keys().create(&CreateApiKeyRequest::new("CI").permission(ApiKeyPermission::SendingAccess)).await }, body = json!({"name": "CI", "permission": "sending_access"}));
    case!(cases, "apiKeys.delete", "DELETE" "/api-keys/key_1", |c| async move { c.api_keys().delete("key_1").await });

    case!(cases, "contacts.list", "GET" "/contacts", |c| async move { c.contacts().list(&ListContactsParams::default().search("amira y").segment_id("seg_1").limit(2)).await }, query = "search=amira+y&segment_id=seg_1&limit=2");
    case!(cases, "contacts.create", "POST" "/contacts", |c| async move { c.contacts().create(&CreateContactRequest::new("amira@example.com").property("planTier", "pro").topics([TopicSubscription::subscribe("top_1")])).await }, body = json!({"email": "amira@example.com", "properties": {"planTier": "pro"}, "topics": [{"id": "top_1", "subscribed": true}]}));
    case!(cases, "contacts.get", "GET" "/contacts/amira+news@example.com", |c| async move { c.contacts().get("amira+news@example.com").await });
    case!(cases, "contacts.update", "PATCH" "/contacts/con_1", |c| async move { c.contacts().update("con_1", &UpdateContactRequest::new().clear_last_name().unsubscribed(true)).await }, body = json!({"last_name": null, "unsubscribed": true}));
    case!(cases, "contacts.delete", "DELETE" "/contacts/con_1", |c| async move { c.contacts().delete("con_1").await });
    case!(cases, "contacts.topics.list", "GET" "/contacts/con_1/topics", |c| async move { c.contacts().topics().list("con_1").await });
    case!(cases, "contacts.topics.update", "PATCH" "/contacts/con_1/topics", |c| async move { c.contacts().topics().update("con_1", &[TopicSubscription::unsubscribe("top_1")]).await }, body = json!([{"id": "top_1", "subscribed": false}]));

    case!(cases, "segments.list", "GET" "/segments", |c| async move { c.segments().list().await });
    case!(cases, "segments.create", "POST" "/segments", |c| async move { c.segments().create(&CreateSegmentRequest::new("VIP")).await }, body = json!({"name": "VIP"}));
    case!(cases, "segments.get", "GET" "/segments/seg_1", |c| async move { c.segments().get("seg_1").await });
    case!(cases, "segments.update", "PATCH" "/segments/seg_1", |c| async move { c.segments().update("seg_1", &UpdateSegmentRequest::new().clear_filter()).await }, body = json!({"filter": null}));
    case!(cases, "segments.delete", "DELETE" "/segments/seg_1", |c| async move { c.segments().delete("seg_1").await });
    case!(cases, "segments.contacts.add", "POST" "/segments/seg_1/contacts", |c| async move { c.segments().contacts().add("seg_1", &AddSegmentContactsRequest::new().emails(vec!["zoe@example.com".to_owned()])).await }, body = json!({"emails": ["zoe@example.com"]}));
    case!(cases, "segments.contacts.remove", "DELETE" "/segments/seg_1/contacts/con_1", |c| async move { c.segments().contacts().remove("seg_1", "con_1").await });

    case!(cases, "topics.list", "GET" "/topics", |c| async move { c.topics().list().await });
    case!(cases, "topics.create", "POST" "/topics", |c| async move { c.topics().create(&CreateTopicRequest::new("News").default_subscription(DefaultSubscription::OptOut)).await }, body = json!({"name": "News", "default_subscription": "opt_out"}));
    case!(cases, "topics.get", "GET" "/topics/top_1", |c| async move { c.topics().get("top_1").await });
    case!(cases, "topics.update", "PATCH" "/topics/top_1", |c| async move { c.topics().update("top_1", &UpdateTopicRequest::new().clear_description()).await }, body = json!({"description": null}));
    case!(cases, "topics.delete", "DELETE" "/topics/top_1", |c| async move { c.topics().delete("top_1").await });

    case!(cases, "broadcasts.list", "GET" "/broadcasts", |c| async move { c.broadcasts().list(&ListBroadcastsParams::default().limit(3)).await }, query = "limit=3");
    case!(cases, "broadcasts.create", "POST" "/broadcasts", |c| async move { c.broadcasts().create(&CreateBroadcastRequest::new("Launch").segment_id("seg_1").subject("We launched")).await }, body = json!({"name": "Launch", "segment_id": "seg_1", "subject": "We launched"}));
    case!(cases, "broadcasts.get", "GET" "/broadcasts/bc_1", |c| async move { c.broadcasts().get("bc_1").await });
    case!(cases, "broadcasts.update", "PATCH" "/broadcasts/bc_1", |c| async move { c.broadcasts().update("bc_1", &UpdateBroadcastRequest::new().preview_text("Big").clear_topic_id().clear_from()).await }, body = json!({"preview_text": "Big", "topic_id": null, "from": null}));
    case!(cases, "broadcasts.delete", "DELETE" "/broadcasts/bc_1", |c| async move { c.broadcasts().delete("bc_1").await });
    case!(cases, "broadcasts.send", "POST" "/broadcasts/bc_1/send", |c| async move { c.broadcasts().send("bc_1", &SendBroadcastRequest::at("in 1 hour")).await }, body = json!({"scheduled_at": "in 1 hour"}));
    case!(cases, "broadcasts.cancel", "POST" "/broadcasts/bc_1/cancel", |c| async move { c.broadcasts().cancel("bc_1").await });

    case!(cases, "templates.list", "GET" "/templates", |c| async move { c.templates().list().await });
    case!(cases, "templates.create", "POST" "/templates", |c| async move { c.templates().create(&CreateTemplateRequest::new("Welcome").alias("welcome").preview_text("Your account is ready").variables(vec![TemplateVariable::string("first_name").fallback("there"), TemplateVariable::url("link").required(true), TemplateVariable::date("joined").required(false)])).await }, body = json!({"name": "Welcome", "alias": "welcome", "preview_text": "Your account is ready", "variables": [{"key": "first_name", "type": "string", "fallback": "there"}, {"key": "link", "type": "url", "required": true}, {"key": "joined", "type": "date", "required": false}]}));
    case!(cases, "templates.get", "GET" "/templates/welcome", |c| async move { c.templates().get("welcome").await });
    case!(cases, "templates.update", "PATCH" "/templates/welcome", |c| async move { c.templates().update("welcome", &UpdateTemplateRequest::new().html("").clear_reply_to().clear_preview_text()).await }, body = json!({"html": "", "reply_to": null, "preview_text": null}));
    case!(cases, "templates.delete", "DELETE" "/templates/welcome", |c| async move { c.templates().delete("welcome").await });
    case!(cases, "templates.publish", "POST" "/templates/welcome/publish", |c| async move { c.templates().publish("welcome").await });

    case!(cases, "events.send", "POST" "/events", |c| async move { c.events().send(&SendEventRequest::new("order.paid").email("amira@example.com")).await }, body = json!({"event": "order.paid", "email": "amira@example.com"}));

    case!(cases, "webhooks.list", "GET" "/webhooks", |c| async move { c.webhooks().list().await });
    case!(cases, "webhooks.create", "POST" "/webhooks", |c| async move { c.webhooks().create(&CreateWebhookRequest::new("https://acme.com/hooks", [WebhookEventType::EmailBounced])).await }, body = json!({"url": "https://acme.com/hooks", "events": ["email.bounced"]}));
    case!(cases, "webhooks.get", "GET" "/webhooks/wh_1", |c| async move { c.webhooks().get("wh_1").await });
    case!(cases, "webhooks.update", "PATCH" "/webhooks/wh_1", |c| async move { c.webhooks().update("wh_1", &UpdateWebhookRequest::new().status(WebhookStatus::Disabled).clear_description()).await }, body = json!({"status": "disabled", "description": null}));
    case!(cases, "webhooks.delete", "DELETE" "/webhooks/wh_1", |c| async move { c.webhooks().delete("wh_1").await });
    case!(cases, "webhooks.rotateSecret", "POST" "/webhooks/wh_1/rotate-secret", |c| async move { c.webhooks().rotate_secret("wh_1").await });
    case!(cases, "webhooks.test", "POST" "/webhooks/wh_1/test", |c| async move { c.webhooks().test("wh_1", &TestWebhookRequest::new().event(WebhookEventType::EmailSent)).await }, body = json!({"event": "email.sent"}));
    case!(cases, "webhooks.deliveries.list", "GET" "/webhooks/wh_1/deliveries", |c| async move { c.webhooks().deliveries().list("wh_1", &ListWebhookDeliveriesParams::default().limit(1)).await }, query = "limit=1");
    case!(cases, "webhooks.deliveries.replay", "POST" "/webhooks/wh_1/deliveries/del_1/replay", |c| async move { c.webhooks().deliveries().replay("wh_1", "del_1").await });

    case!(cases, "suppressions.list", "GET" "/suppressions", |c| async move { c.suppressions().list(&ListSuppressionsParams::default().reason(SuppressionReason::Bounce)).await }, query = "reason=bounce");
    case!(cases, "suppressions.create", "POST" "/suppressions", |c| async move { c.suppressions().create(&CreateSuppressionRequest::new("zoe@example.com").detail("By phone")).await }, body = json!({"email": "zoe@example.com", "detail": "By phone"}));
    case!(cases, "suppressions.delete", "DELETE" "/suppressions/zoe@example.com", |c| async move { c.suppressions().delete("zoe@example.com").await });
    cases
}

#[tokio::test]
async fn every_operation_in_the_spec_is_called_as_the_spec_says() {
    let spec = spec();
    let cases = cases();
    let mut in_spec = BTreeSet::new();
    for item in spec["paths"].as_object().unwrap().values() {
        for op in item.as_object().unwrap().values() {
            in_spec.insert(op["operationId"].as_str().unwrap().to_owned());
        }
    }
    let covered: BTreeSet<String> = cases.keys().map(|k| k.to_string()).collect();
    assert_eq!(in_spec.len(), 64);
    assert_eq!(covered, in_spec, "operations in the spec and in this SDK differ");

    for (id, case) in &cases {
        let stub = spec_stub();
        let result = (case.call)(stub.client()).await;
        assert!(result.is_ok(), "{id}: {:?}", result.err());
        let request = stub.last();
        assert_eq!(request.method, case.method, "{id}");
        assert_eq!(request.path(), case.path, "{id}");
        assert_eq!(request.query(), case.query, "{id}");
        let (found, _) = find_operation(&spec, &request.method, request.path()).expect("a spec operation");
        assert_eq!(found, *id, "{id} went to another operation");
        match &case.body {
            Some(body) => {
                assert_eq!(&request.json(), body, "{id}");
                assert_eq!(request.header("content-type"), Some("application/json"), "{id}");
            }
            None => {
                assert!(request.body.is_empty(), "{id} sent a body");
                assert_eq!(request.header("content-type"), None, "{id}");
            }
        }
        assert_eq!(request.header("authorization"), Some("Bearer is_test_unit"), "{id}");
        let accept =
            if *id == "receivedEmails.attachments.download" { "application/octet-stream" } else { "application/json" };
        assert_eq!(request.header("accept"), Some(accept), "{id}");
        assert_eq!(request.header("user-agent"), Some(concat!("isent-rust/", env!("CARGO_PKG_VERSION"))), "{id}");
        let idempotent = matches!(*id, "emails.send" | "emails.batch" | "events.send");
        assert_eq!(request.header("idempotency-key").is_some(), idempotent, "{id}: idempotency-key");
    }
}

#[cfg(feature = "blocking")]
#[test]
fn the_blocking_client_calls_every_resource() {
    let stub = spec_stub();
    let client = isent::blocking::Client::from_async(stub.client()).unwrap();
    let email = SendEmailRequest::new("a@acme.com", "b@example.com", "Hi").text("Hi");
    assert_eq!(client.emails().send(&email).unwrap().id, "x1");
    client.emails().batch(&[BatchEmailRequest::new("a@acme.com", "b@example.com", "Hi").text("Hi")]).unwrap();
    client.emails().get("em_1").unwrap();
    client.domains().list().unwrap();
    client.domains().verify("dom_1").unwrap();
    client.api_keys().create(&CreateApiKeyRequest::new("CI")).unwrap();
    client.contacts().topics().list("con_1").unwrap();
    client.segments().contacts().remove("seg_1", "con_1").unwrap();
    client.topics().delete("top_1").unwrap();
    client.broadcasts().send("bc_1", &SendBroadcastRequest::now()).unwrap();
    client.templates().publish("welcome").unwrap();
    client.events().send(&SendEventRequest::new("signed_up").contact_id("con_1")).unwrap();
    client.webhooks().deliveries().replay("wh_1", "del_1").unwrap();
    client.webhooks().rotate_secret("wh_1").unwrap();
    client.webhooks().test("wh_1", &TestWebhookRequest::new()).unwrap();
    client.suppressions().delete("zoe@example.com").unwrap();
    let simulation = SimulateEmailRequest::new("a@acme.com", "b@example.com", "Hi", SandboxEventType::EmailBounced);
    client.emails().simulate(&simulation.text("Hi")).unwrap();
    client.received_emails().list(&ListReceivedEmailsParams::default()).unwrap();
    client.received_emails().get("em_1").unwrap();
    let bytes = client.received_emails().attachments().download("em_1", "att_1").unwrap();
    assert_eq!(bytes.as_slice(), &[0, 255]);
    let paths: Vec<String> = stub.requests().iter().map(|r| format!("{} {}", r.method, r.path())).collect();
    assert_eq!(paths.len(), 20);
    assert_eq!(paths[0], "POST /emails");
    assert_eq!(paths[15], "DELETE /suppressions/zoe@example.com");
    let sent = &stub.requests()[0];
    assert!(sent.header("idempotency-key").is_some());
}
