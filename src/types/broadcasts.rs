use serde::{Deserialize, Serialize};

use crate::types::{identified, push_query};

string_enum! {
    /// Where a broadcast is.
    BroadcastStatus {
        Draft = "draft",
        Scheduled = "scheduled",
        Held = "held",
        Sending = "sending",
        Sent = "sent",
        Canceled = "canceled",
    }
}

/// A broadcast: one email to a segment of contacts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Broadcast {
    /// `"broadcast"`
    pub object: String,
    /// The broadcast's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The audience segment; `None` sends to every contact.
    pub segment_id: Option<String>,
    /// Only contacts subscribed to this topic.
    pub topic_id: Option<String>,
    /// The template it sends.
    pub template_id: Option<String>,
    /// The sender.
    pub from: Option<String>,
    /// The reply-to address.
    pub reply_to: Option<String>,
    /// The subject.
    pub subject: String,
    /// Inbox preview text.
    pub preview_text: Option<String>,
    /// The HTML body.
    pub html: Option<String>,
    /// The plain-text body.
    pub text: Option<String>,
    /// Where it is.
    pub status: BroadcastStatus,
    /// Recipients, once sending starts.
    #[serde(deserialize_with = "crate::de::opt_int")]
    pub recipient_count: Option<i64>,
    /// ISO 8601.
    pub scheduled_at: Option<String>,
    /// ISO 8601.
    pub sent_at: Option<String>,
    /// ISO 8601.
    pub created_at: String,
}

identified!(Broadcast);

/// `broadcasts().create()`: a draft. Nullable fields are `Option<Option<_>>`: `Some(None)` sends `null`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateBroadcastRequest {
    /// 1 to 120 characters.
    pub name: String,
    /// The audience segment; `null` sends to every contact.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub segment_id: Option<Option<String>>,
    /// Only contacts subscribed to this topic.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub topic_id: Option<Option<String>>,
    /// Send a template.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub template_id: Option<Option<String>>,
    /// The sender; `null` clears it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub from: Option<Option<String>>,
    /// The reply-to address.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub reply_to: Option<Option<String>>,
    /// Up to 998 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// Inbox preview text, up to 200 characters.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub preview_text: Option<Option<String>>,
    /// The HTML body.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub html: Option<Option<String>>,
    /// The plain-text body.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub text: Option<Option<String>>,
}

impl CreateBroadcastRequest {
    /// A draft with this name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
}

setters!(CreateBroadcastRequest {
    subject: String,
} nullable {
    segment_id / clear_segment_id: String,
    topic_id / clear_topic_id: String,
    template_id / clear_template_id: String,
    from / clear_from: String,
    reply_to / clear_reply_to: String,
    preview_text / clear_preview_text: String,
    html / clear_html: String,
    text / clear_text: String,
});

/// `broadcasts().update()`, drafts only. Nullable fields are `Option<Option<_>>`: `Some(None)` sends `null`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateBroadcastRequest {
    /// 1 to 120 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The audience segment; `null` sends to every contact.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub segment_id: Option<Option<String>>,
    /// Only contacts subscribed to this topic.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub topic_id: Option<Option<String>>,
    /// Send a template.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub template_id: Option<Option<String>>,
    /// The sender; `null` clears it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub from: Option<Option<String>>,
    /// The reply-to address.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub reply_to: Option<Option<String>>,
    /// Up to 998 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// Inbox preview text, up to 200 characters.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub preview_text: Option<Option<String>>,
    /// The HTML body.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub html: Option<Option<String>>,
    /// The plain-text body.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub text: Option<Option<String>>,
}

impl UpdateBroadcastRequest {
    /// No changes yet; add them with the setters.
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(UpdateBroadcastRequest {
    name: String,
    subject: String,
} nullable {
    segment_id / clear_segment_id: String,
    topic_id / clear_topic_id: String,
    template_id / clear_template_id: String,
    from / clear_from: String,
    reply_to / clear_reply_to: String,
    preview_text / clear_preview_text: String,
    html / clear_html: String,
    text / clear_text: String,
});

/// `broadcasts().send()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SendBroadcastRequest {
    /// ISO 8601, or `"in 1 hour"`. Leave out to send now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<String>,
}

impl SendBroadcastRequest {
    /// Send now.
    pub fn now() -> Self {
        Self::default()
    }

    /// Send at this time: ISO 8601, or `"in 1 hour"`.
    pub fn at(scheduled_at: impl Into<String>) -> Self {
        Self { scheduled_at: Some(scheduled_at.into()) }
    }
}

/// Query of `broadcasts().list()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListBroadcastsParams {
    /// Items per page, 1 to 100. The API's default is 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Items after this id: the last id of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

setters!(ListBroadcastsParams { after: String });

impl ListBroadcastsParams {
    /// Items per page, 1 to 100.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }
}

impl ListBroadcastsParams {
    pub(crate) fn query(&self) -> Vec<(&'static str, String)> {
        let mut query = Vec::new();
        push_query(&mut query, "limit", self.limit);
        push_query(&mut query, "after", self.after.as_ref());
        query
    }
}
