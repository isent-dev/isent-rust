use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{identified, push_query};

/// Query of `received_emails().list()`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ListReceivedEmailsParams {
    /// Exact envelope recipient, case-insensitive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient: Option<String>,
    /// Only mail on this domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain_id: Option<String>,
    /// Literal text in the sender, subject or plain-text body, case-insensitive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// Items per page, 1 to 100. The default is 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Items after this id, the last id of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

setters!(ListReceivedEmailsParams { recipient: String, domain_id: String, query: String, after: String });

impl ListReceivedEmailsParams {
    /// Items per page, 1 to 100.
    #[must_use]
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    pub(crate) fn query_pairs(&self) -> Vec<(&'static str, String)> {
        let mut query = Vec::new();
        push_query(&mut query, "recipient", self.recipient.as_ref());
        push_query(&mut query, "domain_id", self.domain_id.as_ref());
        push_query(&mut query, "query", self.query.as_ref());
        push_query(&mut query, "limit", self.limit);
        push_query(&mut query, "after", self.after.as_ref());
        query
    }
}

/// A received email, without its body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReceivedEmail {
    /// `"email"`
    pub object: String,
    /// The email's id.
    pub id: String,
    /// `"inbound"`
    pub direction: String,
    /// The receiving domain.
    pub domain_id: Option<String>,
    /// The sender.
    pub from: String,
    /// The recipients in the To header.
    pub to: Vec<String>,
    /// The subject.
    pub subject: String,
    /// The actual delivery address, if recorded.
    pub envelope_recipient: Option<String>,
    /// ISO 8601.
    pub received_at: String,
}

string_enum! {
    /// How a file appears in a received email.
    ReceivedEmailDisposition {
        Attachment = "attachment",
        Inline = "inline",
    }
}

/// Metadata for a received file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReceivedEmailAttachment {
    /// File id for `received_emails().attachments().download()`, if recorded.
    pub id: Option<String>,
    /// Original file name, supplied by the sender.
    pub filename: String,
    /// The MIME type.
    pub content_type: String,
    /// Size in bytes.
    pub size: i64,
    /// Content-ID of an inline file.
    pub content_id: Option<String>,
    /// The file's disposition.
    pub disposition: Option<ReceivedEmailDisposition>,
    /// Storage metadata exists. The file may still have expired or been removed.
    pub available: bool,
}

/// A received email with parsed content and file metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ReceivedEmailDetail {
    /// `"email"`
    pub object: String,
    /// The email's id.
    pub id: String,
    /// `"inbound"`
    pub direction: String,
    /// The receiving domain.
    pub domain_id: Option<String>,
    /// The sender.
    pub from: String,
    /// The recipients in the To header.
    pub to: Vec<String>,
    /// The subject.
    pub subject: String,
    /// The actual delivery address, if recorded.
    pub envelope_recipient: Option<String>,
    /// ISO 8601.
    pub received_at: String,
    /// Cc recipients.
    pub cc: Vec<String>,
    /// Reply-to addresses.
    pub reply_to: Vec<String>,
    /// The plain-text body.
    pub text: Option<String>,
    /// The HTML body.
    pub html: Option<String>,
    /// Stored message headers.
    pub headers: BTreeMap<String, String>,
    /// Message-ID header.
    pub message_id: Option<String>,
    /// In-Reply-To header.
    pub in_reply_to: Option<String>,
    /// For example, why the body could not be retained.
    pub error: Option<String>,
    /// Attached files.
    pub attachments: Vec<ReceivedEmailAttachment>,
}

identified!(ReceivedEmail, ReceivedEmailDetail);
