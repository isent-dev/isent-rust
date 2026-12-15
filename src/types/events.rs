use serde::{Deserialize, Serialize};

use crate::types::Metadata;

string_enum! {
    /// Where an automation run is.
    AutomationRunStatus {
        Running = "running",
        Waiting = "waiting",
        Completed = "completed",
        Failed = "failed",
        Canceled = "canceled",
        Exited = "exited",
    }
}

/// An automation run an event started.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AutomationRun {
    /// `"automation_run"`
    pub object: String,
    /// The run's id.
    pub id: String,
    /// The automation's id.
    pub automation_id: String,
    /// Where it is.
    pub status: AutomationRunStatus,
}

/// What `events().send()` returns (202).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EventAccepted {
    /// `"event"`
    pub object: String,
    /// The event name.
    pub event: String,
    /// The contact it is about.
    pub contact_id: String,
    /// The automation runs it started.
    pub runs: Vec<AutomationRun>,
    /// True when the monthly allowance blocked additional matching runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_reached: Option<bool>,
}

/// `events().send()`: name the contact by `contact_id` or `email`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SendEventRequest {
    /// The event name, such as `user.signed_up`.
    pub event: String,
    /// The contact the event is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_id: Option<String>,
    /// Or the contact's address; an unknown address becomes a new contact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Data for the automation's blocks (up to 16 KB), keys sent as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<Metadata>,
}

impl SendEventRequest {
    /// An event with this name.
    pub fn new(event: impl Into<String>) -> Self {
        Self { event: event.into(), ..Self::default() }
    }
}

setters!(SendEventRequest { contact_id: String, email: String, payload: Metadata });
