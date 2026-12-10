use serde::{Deserialize, Serialize};

use crate::types::{Metadata, identified, push_query};

/// A contact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Contact {
    /// `"contact"`
    pub object: String,
    /// The contact's id.
    pub id: String,
    /// The address.
    pub email: String,
    /// First name.
    pub first_name: Option<String>,
    /// Last name.
    pub last_name: Option<String>,
    /// Unsubscribed from every broadcast.
    pub unsubscribed: bool,
    /// Your own properties, keys as you wrote them.
    pub properties: Metadata,
    /// ISO 8601.
    pub created_at: String,
    /// ISO 8601.
    pub updated_at: String,
}

identified!(Contact);

/// A contact's subscription to one topic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContactTopic {
    /// The topic's id.
    pub id: String,
    /// The topic's name.
    pub name: String,
    /// Subscribed or not.
    pub subscribed: bool,
}

/// Subscribe to or unsubscribe from a topic.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TopicSubscription {
    /// The topic's id.
    pub id: String,
    /// Subscribe (`true`) or unsubscribe (`false`).
    pub subscribed: bool,
}

impl TopicSubscription {
    /// Subscribe to the topic.
    pub fn subscribe(id: impl Into<String>) -> Self {
        Self { id: id.into(), subscribed: true }
    }

    /// Unsubscribe from the topic.
    pub fn unsubscribe(id: impl Into<String>) -> Self {
        Self { id: id.into(), subscribed: false }
    }
}

/// `contacts().create()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateContactRequest {
    /// The address.
    pub email: String,
    /// First name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    /// Last name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    /// Unsubscribed from every broadcast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsubscribed: Option<bool>,
    /// Your own properties (strings, numbers, booleans or null), keys sent as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub properties: Option<Metadata>,
    /// Topic subscriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topics: Option<Vec<TopicSubscription>>,
    /// Segments to add the contact to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_ids: Option<Vec<String>>,
}

impl CreateContactRequest {
    /// A contact with this address.
    pub fn new(email: impl Into<String>) -> Self {
        Self { email: email.into(), ..Self::default() }
    }

    /// Sets one property.
    #[must_use]
    pub fn property(mut self, key: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        self.properties.get_or_insert_with(Metadata::new).insert(key.into(), value.into());
        self
    }
}

setters!(CreateContactRequest {
    first_name: String,
    last_name: String,
    unsubscribed: bool,
    properties: Metadata,
    topics: Vec<TopicSubscription>,
    segment_ids: Vec<String>,
});

/// `contacts().update()`. Properties are merged into the contact's.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateContactRequest {
    /// First name. `Some(None)` sends `null`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub first_name: Option<Option<String>>,
    /// Last name. `Some(None)` sends `null`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub last_name: Option<Option<String>>,
    /// `true` unsubscribes from every broadcast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsubscribed: Option<bool>,
    /// Properties to merge, keys sent as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub properties: Option<Metadata>,
    /// Topic subscriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topics: Option<Vec<TopicSubscription>>,
}

impl UpdateContactRequest {
    /// No changes yet; add them with the setters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets one property.
    #[must_use]
    pub fn property(mut self, key: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        self.properties.get_or_insert_with(Metadata::new).insert(key.into(), value.into());
        self
    }
}

setters!(UpdateContactRequest {
    unsubscribed: bool,
    properties: Metadata,
    topics: Vec<TopicSubscription>,
} nullable {
    first_name / clear_first_name: String,
    last_name / clear_last_name: String,
});

/// Query of `contacts().list()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListContactsParams {
    /// Matches the address or name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// Only contacts in this segment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment_id: Option<String>,
    /// Items per page, 1 to 100. The API's default is 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Items after this id: the last id of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

setters!(ListContactsParams { search: String, segment_id: String, after: String });

impl ListContactsParams {
    /// Items per page, 1 to 100.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }
}

impl ListContactsParams {
    pub(crate) fn query(&self) -> Vec<(&'static str, String)> {
        let mut query = Vec::new();
        push_query(&mut query, "search", self.search.as_ref());
        push_query(&mut query, "segment_id", self.segment_id.as_ref());
        push_query(&mut query, "limit", self.limit);
        push_query(&mut query, "after", self.after.as_ref());
        query
    }
}
