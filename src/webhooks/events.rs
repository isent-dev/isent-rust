//! The typed events isent posts to webhook endpoints.

use serde::ser::SerializeStruct as _;
use serde::{Deserialize, Serialize};

use crate::types::{Contact, Domain, Tag};

/// An event: when it happened and its data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Event<D> {
    /// ISO 8601.
    pub created_at: String,
    /// The event's data.
    pub data: D,
}

macro_rules! email_event_data {
    ($(#[$meta:meta])* $name:ident { $( $(#[$fmeta:meta])* $field:ident : $ty:ty ),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[non_exhaustive]
        pub struct $name {
            /// The email's id.
            pub email_id: String,
            /// The sender.
            pub from: String,
            /// Recipients.
            pub to: Vec<String>,
            /// The subject.
            pub subject: String,
            /// The email's tags.
            pub tags: Vec<Tag>,
            /// The broadcast that sent it.
            pub broadcast_id: Option<String>,
            /// When the email was created, ISO 8601.
            pub created_at: String,
            $( $(#[$fmeta])* pub $field: $ty, )*
        }
    };
}

/// Details of a delivery, bounce, complaint, open or click, as the mail system reported them. Which fields are set
/// depends on the event.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DeliveryDetails {
    /// The receiving server's answer (`email.delivered`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smtp_response: Option<String>,
    /// The recipients concerned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipients: Option<Vec<String>>,
    /// Why delivery is delayed (`email.delivery_delayed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_type: Option<String>,
    /// When delivery attempts stop, ISO 8601 (`email.delivery_delayed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    /// `Permanent`, `Transient` or `Undetermined` (`email.bounced`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounce_type: Option<String>,
    /// The bounce's sub-type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounce_sub_type: Option<String>,
    /// The diagnostic code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<String>,
    /// The complaint's feedback type (`email.complained`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback_type: Option<String>,
    /// The link clicked (`email.clicked`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The opener's or clicker's user agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    /// The opener's or clicker's IP address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_address: Option<String>,
    /// Why sending failed (`email.failed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

email_event_data! {
    /// Data of `email.sent`.
    EmailSentData {}
}

email_event_data! {
    /// Data of `email.delivered`, `email.delivery_delayed`, `email.bounced`, `email.complained`, `email.opened` and
    /// `email.clicked`.
    EmailDeliveryData {
        /// What the mail system reported.
        event: DeliveryDetails,
    }
}

email_event_data! {
    /// Data of `email.suppressed`.
    EmailSuppressedData {
        /// The suppressed recipients.
        recipients: Vec<String>,
    }
}

email_event_data! {
    /// Data of `email.scheduled`.
    EmailScheduledData {
        /// When it will be sent, ISO 8601.
        scheduled_at: String,
    }
}

email_event_data! {
    /// Data of `email.failed`.
    EmailFailedData {
        /// Why sending failed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// What the mail system reported.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        event: Option<DeliveryDetails>,
    }
}

/// A file attached to a received email.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReceivedAttachment {
    /// The file name.
    pub filename: String,
    /// The MIME type.
    pub content_type: String,
    /// Size in bytes.
    #[serde(deserialize_with = "crate::de::int")]
    pub size: i64,
}

/// Data of `email.received`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EmailReceivedData {
    /// The email's id.
    pub email_id: String,
    /// The inbox it arrived in.
    pub inbox_id: Option<String>,
    /// The thread it belongs to.
    pub thread_id: Option<String>,
    /// The sender.
    pub from: String,
    /// Recipients.
    pub to: Vec<String>,
    /// Cc recipients.
    pub cc: Vec<String>,
    /// The subject.
    pub subject: String,
    /// The `Message-ID` header.
    pub message_id: Option<String>,
    /// Attached files.
    pub attachments: Vec<ReceivedAttachment>,
    /// ISO 8601.
    pub created_at: String,
}

/// An event of a type this version of the SDK does not know yet, kept as sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct UnknownEvent {
    /// The event type.
    pub r#type: String,
    /// ISO 8601.
    #[serde(default)]
    pub created_at: String,
    /// The data, as sent.
    #[serde(default)]
    pub data: serde_json::Value,
}

macro_rules! webhook_events {
    ($( $(#[$meta:meta])* $variant:ident($data:ty) = $name:literal, )+) => {
        /// A webhook event, by its `type`. Match on it:
        ///
        /// ```
        /// # fn handle(event: isent::webhooks::WebhookEvent) {
        /// use isent::webhooks::WebhookEvent;
        ///
        /// match event {
        ///     WebhookEvent::EmailDelivered(e) => println!("delivered {}", e.data.email_id),
        ///     WebhookEvent::EmailBounced(e) => println!("bounced: {:?}", e.data.event.bounce_type),
        ///     other => println!("{}", other.event_type()),
        /// }
        /// # }
        /// ```
        #[derive(Debug, Clone, PartialEq)]
        #[non_exhaustive]
        pub enum WebhookEvent {
            $( $(#[$meta])* #[doc = concat!("`", $name, "`")] $variant(Event<$data>), )+
            /// A type this version of the SDK does not know yet.
            Unknown(UnknownEvent),
        }

        #[derive(Deserialize)]
        #[serde(tag = "type")]
        enum Known {
            $( #[serde(rename = $name)] $variant(Event<$data>), )+
        }

        impl WebhookEvent {
            /// The event type, such as `email.delivered`.
            pub fn event_type(&self) -> &str {
                match self {
                    $( Self::$variant(_) => $name, )+
                    Self::Unknown(event) => &event.r#type,
                }
            }

            /// When it happened, ISO 8601.
            pub fn created_at(&self) -> &str {
                match self {
                    $( Self::$variant(event) => &event.created_at, )+
                    Self::Unknown(event) => &event.created_at,
                }
            }
        }

        impl Serialize for WebhookEvent {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let mut out = serializer.serialize_struct("WebhookEvent", 3)?;
                out.serialize_field("type", self.event_type())?;
                out.serialize_field("created_at", self.created_at())?;
                match self {
                    $( Self::$variant(event) => out.serialize_field("data", &event.data)?, )+
                    Self::Unknown(event) => out.serialize_field("data", &event.data)?,
                }
                out.end()
            }
        }

        impl<'de> Deserialize<'de> for WebhookEvent {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                use serde::de::Error as _;
                let value = serde_json::Value::deserialize(deserializer)?;
                let known = matches!(value.get("type").and_then(|t| t.as_str()), Some($($name)|+));
                if known {
                    let event = Known::deserialize(value).map_err(D::Error::custom)?;
                    Ok(match event { $( Known::$variant(event) => Self::$variant(event), )+ })
                } else {
                    UnknownEvent::deserialize(value).map(Self::Unknown).map_err(D::Error::custom)
                }
            }
        }
    };
}

webhook_events! {
    EmailSent(EmailSentData) = "email.sent",
    EmailDelivered(EmailDeliveryData) = "email.delivered",
    EmailDeliveryDelayed(EmailDeliveryData) = "email.delivery_delayed",
    EmailBounced(EmailDeliveryData) = "email.bounced",
    EmailComplained(EmailDeliveryData) = "email.complained",
    EmailOpened(EmailDeliveryData) = "email.opened",
    EmailClicked(EmailDeliveryData) = "email.clicked",
    EmailSuppressed(EmailSuppressedData) = "email.suppressed",
    EmailReceived(EmailReceivedData) = "email.received",
    EmailScheduled(EmailScheduledData) = "email.scheduled",
    EmailFailed(EmailFailedData) = "email.failed",
    DomainCreated(Domain) = "domain.created",
    DomainUpdated(Domain) = "domain.updated",
    DomainDeleted(Domain) = "domain.deleted",
    ContactCreated(Contact) = "contact.created",
    ContactUpdated(Contact) = "contact.updated",
    ContactDeleted(Contact) = "contact.deleted",
}
