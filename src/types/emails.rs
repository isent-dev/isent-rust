use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::attachment::Attachment;
use crate::types::{Metadata, identified, push_query};

/// Anything that names recipients: one address (`"amira@example.com"`) or a list (`["a@x.com", "b@x.com"]`,
/// a `Vec` or a slice). Recipients are always sent as a JSON array.
pub trait IntoRecipients {
    /// The addresses, as a list.
    fn into_recipients(self) -> Vec<String>;
}

impl IntoRecipients for &str {
    fn into_recipients(self) -> Vec<String> {
        vec![self.to_owned()]
    }
}

impl IntoRecipients for String {
    fn into_recipients(self) -> Vec<String> {
        vec![self]
    }
}

impl IntoRecipients for &String {
    fn into_recipients(self) -> Vec<String> {
        vec![self.clone()]
    }
}

impl<S: Into<String>> IntoRecipients for Vec<S> {
    fn into_recipients(self) -> Vec<String> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<S: Into<String>, const N: usize> IntoRecipients for [S; N] {
    fn into_recipients(self) -> Vec<String> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<S: Into<String> + Clone> IntoRecipients for &[S] {
    fn into_recipients(self) -> Vec<String> {
        self.iter().cloned().map(Into::into).collect()
    }
}

/// A name and value attached to an email, returned in webhooks.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Tag {
    /// The tag's name.
    pub name: String,
    /// The tag's value.
    pub value: String,
}

impl Tag {
    /// A tag.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self { name: name.into(), value: value.into() }
    }
}

/// A published template to send, with values for its variables.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EmailTemplate {
    /// The template's id or alias.
    pub id: String,
    /// Values for its variables (strings, numbers, booleans or null), keys as written in the template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<Metadata>,
}

impl EmailTemplate {
    /// The template with this id or alias.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), variables: None }
    }

    /// Sets one variable.
    #[must_use]
    pub fn variable(mut self, key: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        self.variables.get_or_insert_with(Metadata::new).insert(key.into(), value.into());
        self
    }
}

/// `emails().send()`. Needs `from`, `subject` and `html` or `text`, or a `template`. A batch takes
/// [`BatchEmailRequest`], which has no attachments or scheduling.
///
/// ```
/// use isent::{Attachment, SendEmailRequest, Tag};
///
/// let email = SendEmailRequest::new("Acme <hello@mail.acme.com>", ["amira@example.com"], "Welcome")
///     .html("<p>Hi Amira</p>")
///     .reply_to("support@acme.com")
///     .tags([Tag::new("category", "welcome")])
///     .attachments([Attachment::from_bytes("hello.txt", b"hello")]);
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SendEmailRequest {
    /// The sender, `"Name <address@your.domain>"`, on a verified domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Up to 50 recipients. Reads a single address too.
    #[serde(deserialize_with = "crate::de::one_or_many")]
    pub to: Vec<String>,
    /// Up to 50 recipients.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::opt_one_or_many")]
    pub cc: Option<Vec<String>>,
    /// Up to 50 recipients.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::opt_one_or_many")]
    pub bcc: Option<Vec<String>>,
    /// Up to 50 addresses.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::opt_one_or_many")]
    pub reply_to: Option<Vec<String>>,
    /// Up to 998 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The HTML body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    /// The plain-text body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Up to 50 tags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
    /// Extra email headers, keys as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<BTreeMap<String, String>>,
    /// Files to attach; see [`Attachment`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Attachment>>,
    /// Send later: ISO 8601, or natural language such as `"in 1 hour"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<String>,
    /// Send a published template instead of `subject`, `html` and `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<EmailTemplate>,
}

/// The constructors and recipient setters both email requests share.
macro_rules! email_builders {
    ($ty:ident) => {
        impl $ty {
            /// An email with a sender, recipients and subject; add `html` or `text`.
            pub fn new(from: impl Into<String>, to: impl IntoRecipients, subject: impl Into<String>) -> Self {
                Self {
                    from: Some(from.into()),
                    to: to.into_recipients(),
                    subject: Some(subject.into()),
                    ..Self::default()
                }
            }

            /// An email that sends a published template.
            pub fn from_template(to: impl IntoRecipients, template: EmailTemplate) -> Self {
                Self { to: to.into_recipients(), template: Some(template), ..Self::default() }
            }

            /// Sets the recipients.
            #[must_use]
            pub fn to(mut self, to: impl IntoRecipients) -> Self {
                self.to = to.into_recipients();
                self
            }

            /// Sets the cc recipients.
            #[must_use]
            pub fn cc(mut self, cc: impl IntoRecipients) -> Self {
                self.cc = Some(cc.into_recipients());
                self
            }

            /// Sets the bcc recipients.
            #[must_use]
            pub fn bcc(mut self, bcc: impl IntoRecipients) -> Self {
                self.bcc = Some(bcc.into_recipients());
                self
            }

            /// Sets the reply-to addresses.
            #[must_use]
            pub fn reply_to(mut self, reply_to: impl IntoRecipients) -> Self {
                self.reply_to = Some(reply_to.into_recipients());
                self
            }

            /// Sets one email header.
            #[must_use]
            pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
                self.headers.get_or_insert_with(BTreeMap::new).insert(name.into(), value.into());
                self
            }
        }
    };
}

email_builders!(SendEmailRequest);

setters!(SendEmailRequest {
    from: String,
    subject: String,
    html: String,
    text: String,
    tags: Vec<Tag>,
    headers: BTreeMap<String, String>,
    attachments: Vec<Attachment>,
    scheduled_at: String,
    template: EmailTemplate,
});

/// One email of `emails().batch()`: a [`SendEmailRequest`] without `attachments` and `scheduled_at`, which the API
/// refuses in a batch. Send those emails one by one with `emails().send()`.
///
/// ```
/// use isent::BatchEmailRequest;
///
/// let emails = [
///     BatchEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Welcome").html("<p>Hi Amira</p>"),
///     BatchEmailRequest::new("Acme <hello@mail.acme.com>", "lee@example.com", "Welcome").html("<p>Hi Lee</p>"),
/// ];
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BatchEmailRequest {
    /// The sender, `"Name <address@your.domain>"`, on a verified domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Up to 50 recipients. Reads a single address too.
    #[serde(deserialize_with = "crate::de::one_or_many")]
    pub to: Vec<String>,
    /// Up to 50 recipients.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::opt_one_or_many")]
    pub cc: Option<Vec<String>>,
    /// Up to 50 recipients.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::opt_one_or_many")]
    pub bcc: Option<Vec<String>>,
    /// Up to 50 addresses.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::opt_one_or_many")]
    pub reply_to: Option<Vec<String>>,
    /// Up to 998 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The HTML body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    /// The plain-text body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Up to 50 tags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
    /// Extra email headers, keys as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<BTreeMap<String, String>>,
    /// Send a published template instead of `subject`, `html` and `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<EmailTemplate>,
}

email_builders!(BatchEmailRequest);

setters!(BatchEmailRequest {
    from: String,
    subject: String,
    html: String,
    text: String,
    tags: Vec<Tag>,
    headers: BTreeMap<String, String>,
    template: EmailTemplate,
});

/// What `emails().send()` returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SendEmailResponse {
    /// The email's id.
    pub id: String,
}

/// What `emails().batch()` returns: one id per email, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SendBatchResponse {
    /// The emails' ids.
    pub data: Vec<SendEmailResponse>,
}

/// `emails().update()`: reschedule a scheduled email.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateEmailRequest {
    /// ISO 8601, or natural language such as `"in 1 hour"`.
    pub scheduled_at: String,
}

impl UpdateEmailRequest {
    /// Reschedule to this time.
    pub fn new(scheduled_at: impl Into<String>) -> Self {
        Self { scheduled_at: scheduled_at.into() }
    }
}

/// Query of `emails().list()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListEmailsParams {
    /// Items per page, 1 to 100. The API's default is 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Items after this id: the last id of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

setters!(ListEmailsParams { after: String });

impl ListEmailsParams {
    /// Items per page, 1 to 100.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }
}

impl ListEmailsParams {
    pub(crate) fn query(&self) -> Vec<(&'static str, String)> {
        let mut query = Vec::new();
        push_query(&mut query, "limit", self.limit);
        push_query(&mut query, "after", self.after.as_ref());
        query
    }
}

string_enum! {
    /// Where an email is.
    EmailStatus {
        Queued = "queued",
        Scheduled = "scheduled",
        Sent = "sent",
        Delivered = "delivered",
        DeliveryDelayed = "delivery_delayed",
        Opened = "opened",
        Clicked = "clicked",
        Bounced = "bounced",
        Complained = "complained",
        Suppressed = "suppressed",
        Failed = "failed",
        Canceled = "canceled",
    }
}

string_enum! {
    /// The type of an [`EmailEvent`].
    EmailEventType {
        Scheduled = "scheduled",
        Sent = "sent",
        Delivered = "delivered",
        DeliveryDelayed = "delivery_delayed",
        Opened = "opened",
        Clicked = "clicked",
        Bounced = "bounced",
        Complained = "complained",
        Suppressed = "suppressed",
        Failed = "failed",
        Received = "received",
        Canceled = "canceled",
    }
}

/// A file attached to a sent email (without its content).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EmailAttachment {
    /// The file name.
    pub filename: String,
    /// The MIME type.
    #[serde(rename = "contentType")]
    pub content_type: String,
    /// Inline Content-ID, when supplied on send.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_id: Option<String>,
    /// Size in bytes.
    #[serde(deserialize_with = "crate::de::int")]
    pub size: i64,
}

/// A sent email, without its body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Email {
    /// `"email"`
    pub object: String,
    /// The email's id.
    pub id: String,
    /// The sender.
    pub from: String,
    /// Recipients.
    pub to: Vec<String>,
    /// Cc recipients.
    pub cc: Vec<String>,
    /// Bcc recipients.
    pub bcc: Vec<String>,
    /// Reply-to addresses.
    pub reply_to: Vec<String>,
    /// The subject.
    pub subject: String,
    /// Tags.
    pub tags: Vec<Tag>,
    /// Attached files.
    pub attachments: Vec<EmailAttachment>,
    /// Where the email is.
    pub status: EmailStatus,
    /// The last event.
    pub last_event: EmailStatus,
    /// The broadcast that sent it.
    pub broadcast_id: Option<String>,
    /// The template it was sent from.
    pub template_id: Option<String>,
    /// ISO 8601.
    pub created_at: String,
    /// ISO 8601.
    pub scheduled_at: Option<String>,
    /// ISO 8601.
    pub sent_at: Option<String>,
    /// Why sending failed.
    pub error: Option<String>,
}

/// A delivery event of an email.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EmailEvent {
    /// What happened.
    pub r#type: EmailEventType,
    /// ISO 8601.
    pub occurred_at: String,
    /// Details, keys as sent by the API.
    pub data: Metadata,
}

/// A sent email with its body and delivery events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EmailDetail {
    /// `"email"`
    pub object: String,
    /// The email's id.
    pub id: String,
    /// The sender.
    pub from: String,
    /// Recipients.
    pub to: Vec<String>,
    /// Cc recipients.
    pub cc: Vec<String>,
    /// Bcc recipients.
    pub bcc: Vec<String>,
    /// Reply-to addresses.
    pub reply_to: Vec<String>,
    /// The subject.
    pub subject: String,
    /// Tags.
    pub tags: Vec<Tag>,
    /// Attached files.
    pub attachments: Vec<EmailAttachment>,
    /// Where the email is.
    pub status: EmailStatus,
    /// The last event.
    pub last_event: EmailStatus,
    /// The broadcast that sent it.
    pub broadcast_id: Option<String>,
    /// The template it was sent from.
    pub template_id: Option<String>,
    /// ISO 8601.
    pub created_at: String,
    /// ISO 8601.
    pub scheduled_at: Option<String>,
    /// ISO 8601.
    pub sent_at: Option<String>,
    /// Why sending failed.
    pub error: Option<String>,
    /// The HTML body.
    pub html: Option<String>,
    /// The plain-text body.
    pub text: Option<String>,
    /// Delivery events, oldest first.
    pub events: Vec<EmailEvent>,
}

identified!(Email, EmailDetail);

string_enum! {
    /// Events supported by the email sandbox.
    SandboxEventType {
        EmailDelivered = "email.delivered",
        EmailBounced = "email.bounced",
        EmailComplained = "email.complained",
        EmailReceived = "email.received",
    }
}

/// `emails().simulate()`. Provide `html` or `text` to render the preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulateEmailRequest {
    /// The event to simulate.
    pub event: SandboxEventType,
    /// The sender.
    pub from: String,
    /// One to 50 recipients.
    #[serde(deserialize_with = "crate::de::one_or_many")]
    pub to: Vec<String>,
    /// The subject.
    pub subject: String,
    /// The HTML body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    /// The plain-text body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Values for inline variables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<BTreeMap<String, String>>,
}

impl SimulateEmailRequest {
    /// An email to simulate. Set the body with `.text()` or `.html()`.
    pub fn new(
        from: impl Into<String>,
        to: impl IntoRecipients,
        subject: impl Into<String>,
        event: SandboxEventType,
    ) -> Self {
        Self {
            event,
            from: from.into(),
            to: to.into_recipients(),
            subject: subject.into(),
            html: None,
            text: None,
            variables: None,
        }
    }

    /// Sets one variable.
    #[must_use]
    pub fn variable(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.variables.get_or_insert_with(BTreeMap::new).insert(key.into(), value.into());
        self
    }
}

setters!(SimulateEmailRequest { html: String, text: String, variables: BTreeMap<String, String> });

/// A rendered preview and unsigned webhook fixture, without delivery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SandboxEmail {
    /// Temporary email id.
    pub id: String,
    /// The rendered subject and bodies.
    pub preview: SandboxPreview,
    /// The simulated event.
    pub event: SandboxEvent,
}

/// Rendered sandbox content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SandboxPreview {
    /// The subject.
    pub subject: String,
    /// The HTML body.
    pub html: Option<String>,
    /// The plain-text body.
    pub text: Option<String>,
}

/// A simulated, unsigned webhook event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SandboxEvent {
    /// The simulated event type.
    pub r#type: SandboxEventType,
    /// ISO 8601.
    pub created_at: String,
    /// The event payload.
    pub data: Metadata,
}
