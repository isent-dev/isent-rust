use serde::{Deserialize, Serialize};

use crate::types::{Metadata, identified, push_query};

string_enum! {
    /// The type of a webhook event.
    WebhookEventType {
        EmailSent = "email.sent",
        EmailDelivered = "email.delivered",
        EmailDeliveryDelayed = "email.delivery_delayed",
        EmailBounced = "email.bounced",
        EmailComplained = "email.complained",
        EmailOpened = "email.opened",
        EmailClicked = "email.clicked",
        EmailSuppressed = "email.suppressed",
        EmailReceived = "email.received",
        EmailScheduled = "email.scheduled",
        EmailFailed = "email.failed",
        DomainCreated = "domain.created",
        DomainUpdated = "domain.updated",
        DomainDeleted = "domain.deleted",
        ContactCreated = "contact.created",
        ContactUpdated = "contact.updated",
        ContactDeleted = "contact.deleted",
    }
}

impl WebhookEventType {
    /// Every event type.
    pub const ALL: [WebhookEventType; 17] = [
        Self::EmailSent,
        Self::EmailDelivered,
        Self::EmailDeliveryDelayed,
        Self::EmailBounced,
        Self::EmailComplained,
        Self::EmailOpened,
        Self::EmailClicked,
        Self::EmailSuppressed,
        Self::EmailReceived,
        Self::EmailScheduled,
        Self::EmailFailed,
        Self::DomainCreated,
        Self::DomainUpdated,
        Self::DomainDeleted,
        Self::ContactCreated,
        Self::ContactUpdated,
        Self::ContactDeleted,
    ];
}

impl From<WebhookEventType> for String {
    fn from(value: WebhookEventType) -> Self {
        value.as_str().to_owned()
    }
}

string_enum! {
    /// Whether an endpoint receives events.
    WebhookStatus {
        Enabled = "enabled",
        Disabled = "disabled",
    }
}

string_enum! {
    /// Where a delivery is.
    WebhookDeliveryStatus {
        Pending = "pending",
        Retrying = "retrying",
        Succeeded = "succeeded",
        Failed = "failed",
    }
}

/// A webhook endpoint (without its signing secret).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Webhook {
    /// `"webhook"`
    pub object: String,
    /// The endpoint's id.
    pub id: String,
    /// Where events are posted.
    pub url: String,
    /// A note.
    pub description: Option<String>,
    /// The event types it receives.
    pub events: Vec<WebhookEventType>,
    /// Enabled or disabled.
    pub status: WebhookStatus,
    /// ISO 8601: when deliveries started failing.
    pub failing_since: Option<String>,
    /// ISO 8601.
    pub created_at: String,
}

/// A webhook endpoint with its signing secret (`whsec_...`), returned only on create and rotate.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookWithSecret {
    /// `"webhook"`
    pub object: String,
    /// The endpoint's id.
    pub id: String,
    /// Where events are posted.
    pub url: String,
    /// A note.
    pub description: Option<String>,
    /// The event types it receives.
    pub events: Vec<WebhookEventType>,
    /// Enabled or disabled.
    pub status: WebhookStatus,
    /// ISO 8601: when deliveries started failing.
    pub failing_since: Option<String>,
    /// ISO 8601.
    pub created_at: String,
    /// The secret to verify deliveries with; see [`crate::webhooks`].
    pub signing_secret: String,
}
/// The secret is redacted; read it from the field.
impl std::fmt::Debug for WebhookWithSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebhookWithSecret")
            .field("object", &self.object)
            .field("id", &self.id)
            .field("url", &self.url)
            .field("description", &self.description)
            .field("events", &self.events)
            .field("status", &self.status)
            .field("failing_since", &self.failing_since)
            .field("created_at", &self.created_at)
            .field("signing_secret", &"<redacted>")
            .finish()
    }
}

/// One delivery of an event to an endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookDelivery {
    /// `"webhook_delivery"`
    pub object: String,
    /// The delivery's id.
    pub id: String,
    /// The endpoint's id.
    pub webhook_id: String,
    /// The event's id (the `webhook-id` header).
    pub event_id: String,
    /// The event type.
    pub event_type: WebhookEventType,
    /// Where it is.
    pub status: WebhookDeliveryStatus,
    /// Attempts so far.
    #[serde(deserialize_with = "crate::de::int")]
    pub attempt: i64,
    /// The endpoint's last HTTP status.
    #[serde(deserialize_with = "crate::de::opt_int")]
    pub response_status: Option<i64>,
    /// The start of the endpoint's last answer.
    pub response_body: Option<String>,
    /// How long the last attempt took.
    #[serde(deserialize_with = "crate::de::opt_int")]
    pub duration_ms: Option<i64>,
    /// ISO 8601.
    pub next_attempt_at: Option<String>,
    /// ISO 8601.
    pub last_attempt_at: Option<String>,
    /// ISO 8601.
    pub created_at: String,
    /// The event as sent, keys as sent.
    pub payload: Metadata,
}

identified!(Webhook, WebhookWithSecret, WebhookDelivery);

/// `webhooks().create()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateWebhookRequest {
    /// Where to post events (HTTPS).
    pub url: String,
    /// The event types to receive.
    pub events: Vec<WebhookEventType>,
    /// A note, up to 200 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl CreateWebhookRequest {
    /// An endpoint for these event types.
    pub fn new(url: impl Into<String>, events: impl IntoIterator<Item = WebhookEventType>) -> Self {
        Self { url: url.into(), events: events.into_iter().collect(), description: None }
    }
}

setters!(CreateWebhookRequest { description: String });

/// `webhooks().update()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateWebhookRequest {
    /// Where to post events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The event types to receive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<WebhookEventType>>,
    /// A note, up to 200 characters. `Some(None)` sends `null`, which clears it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub description: Option<Option<String>>,
    /// Enable or disable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<WebhookStatus>,
}

impl UpdateWebhookRequest {
    /// No changes yet; add them with the setters.
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(UpdateWebhookRequest {
    url: String,
    events: Vec<WebhookEventType>,
    status: WebhookStatus,
} nullable {
    description / clear_description: String,
});

/// `webhooks().test()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TestWebhookRequest {
    /// Event type to synthesize, such as [`WebhookEventType::EmailSent`]. Leave out to use the endpoint's first subscribed event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
}

impl TestWebhookRequest {
    /// Default test request (uses the endpoint's first subscribed event).
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(TestWebhookRequest { event: String });

/// Query of `webhooks().deliveries().list()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListWebhookDeliveriesParams {
    /// Items per page, 1 to 100. The API's default is 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Items after this id: the last id of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

setters!(ListWebhookDeliveriesParams { after: String });

impl ListWebhookDeliveriesParams {
    /// Items per page, 1 to 100.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }
}

impl ListWebhookDeliveriesParams {
    pub(crate) fn query(&self) -> Vec<(&'static str, String)> {
        let mut query = Vec::new();
        push_query(&mut query, "limit", self.limit);
        push_query(&mut query, "after", self.after.as_ref());
        query
    }
}
