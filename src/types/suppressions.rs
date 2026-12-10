use serde::{Deserialize, Serialize};

use crate::types::{identified, push_query};

string_enum! {
    /// Why an address is suppressed.
    SuppressionReason {
        Bounce = "bounce",
        Complaint = "complaint",
        Unsubscribe = "unsubscribe",
        Manual = "manual",
    }
}

/// A suppressed address: isent does not send to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Suppression {
    /// `"suppression"`
    pub object: String,
    /// The entry's id.
    pub id: String,
    /// The address.
    pub email: String,
    /// Why it is suppressed.
    pub reason: SuppressionReason,
    /// The email that caused it.
    pub source_email_id: Option<String>,
    /// Details.
    pub detail: Option<String>,
    /// ISO 8601.
    pub created_at: String,
}

identified!(Suppression);

/// What `suppressions().remove()` returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DeletedSuppression {
    /// `"suppression"`
    pub object: String,
    /// The entry's id.
    pub id: String,
    /// The address.
    pub email: String,
    /// Always `true`.
    pub deleted: bool,
}

/// `suppressions().create()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CreateSuppressionRequest {
    /// The address.
    pub email: String,
    /// Why, up to 300 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CreateSuppressionRequest {
    /// Suppress this address.
    pub fn new(email: impl Into<String>) -> Self {
        Self { email: email.into(), detail: None }
    }
}

setters!(CreateSuppressionRequest { detail: String });

/// Query of `suppressions().list()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListSuppressionsParams {
    /// Only this reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<SuppressionReason>,
    /// Matches the address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// Items per page, 1 to 100. The API's default is 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Items after this id: the last id of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

setters!(ListSuppressionsParams { reason: SuppressionReason, search: String, after: String });

impl ListSuppressionsParams {
    /// Items per page, 1 to 100.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }
}

impl ListSuppressionsParams {
    pub(crate) fn query(&self) -> Vec<(&'static str, String)> {
        let mut query = Vec::new();
        push_query(&mut query, "reason", self.reason.as_ref());
        push_query(&mut query, "search", self.search.as_ref());
        push_query(&mut query, "limit", self.limit);
        push_query(&mut query, "after", self.after.as_ref());
        query
    }
}
