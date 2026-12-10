use serde::{Deserialize, Serialize};

use crate::types::{Metadata, identified};

/// A segment of contacts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Segment {
    /// `"segment"`
    pub object: String,
    /// The segment's id.
    pub id: String,
    /// The segment's name.
    pub name: String,
    /// The filter that picks its contacts, as written; `None` for a hand-picked segment.
    pub filter: Option<Metadata>,
    /// Contacts in the segment.
    #[serde(deserialize_with = "crate::de::int")]
    pub contacts_count: i64,
    /// ISO 8601.
    pub created_at: String,
}

identified!(Segment);

/// What `segments().contacts().add()` returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SegmentContactsAdded {
    /// `"segment"`
    pub object: String,
    /// The segment's id.
    pub id: String,
    /// Contacts added.
    #[serde(deserialize_with = "crate::de::int")]
    pub added: i64,
    /// Contacts in the segment now.
    #[serde(deserialize_with = "crate::de::int")]
    pub contacts_count: i64,
}

/// What `segments().contacts().remove()` returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SegmentContactRemoved {
    /// `"segment"`
    pub object: String,
    /// The segment's id.
    pub id: String,
    /// Contacts in the segment now.
    #[serde(deserialize_with = "crate::de::int")]
    pub contacts_count: i64,
}

/// `segments().create()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateSegmentRequest {
    /// 1 to 100 characters.
    pub name: String,
    /// A filter that picks the contacts, sent as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<Metadata>,
}

impl CreateSegmentRequest {
    /// A segment with this name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), filter: None }
    }
}

setters!(CreateSegmentRequest { filter: Metadata });

/// `segments().update()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateSegmentRequest {
    /// 1 to 100 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The filter, sent as written. `Some(None)` sends `null`, making it a hand-picked segment.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub filter: Option<Option<Metadata>>,
}

impl UpdateSegmentRequest {
    /// No changes yet; add them with the setters.
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(UpdateSegmentRequest { name: String } nullable { filter / clear_filter: Metadata });

/// `segments().contacts().add()`: contacts by id or address (up to 1000 each); unknown ones are skipped.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AddSegmentContactsRequest {
    /// Contact ids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_ids: Option<Vec<String>>,
    /// Contact addresses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emails: Option<Vec<String>>,
}

impl AddSegmentContactsRequest {
    /// Nothing to add yet; add contacts with the setters.
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(AddSegmentContactsRequest { contact_ids: Vec<String>, emails: Vec<String> });
