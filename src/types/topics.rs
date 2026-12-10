use serde::{Deserialize, Serialize};

use crate::types::identified;

string_enum! {
    /// Whether contacts start subscribed.
    DefaultSubscription {
        OptIn = "opt_in",
        OptOut = "opt_out",
    }
}

string_enum! {
    /// Whether contacts see the topic on the preference page.
    TopicVisibility {
        Public = "public",
        Private = "private",
    }
}

/// A topic contacts subscribe to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Topic {
    /// `"topic"`
    pub object: String,
    /// The topic's id.
    pub id: String,
    /// The topic's name.
    pub name: String,
    /// What it is about.
    pub description: Option<String>,
    /// Whether contacts start subscribed.
    pub default_subscription: DefaultSubscription,
    /// Whether contacts see it on the preference page.
    pub visibility: TopicVisibility,
    /// ISO 8601.
    pub created_at: String,
}

identified!(Topic);

/// `topics().create()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateTopicRequest {
    /// 1 to 100 characters.
    pub name: String,
    /// Up to 300 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether contacts start subscribed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_subscription: Option<DefaultSubscription>,
    /// Whether contacts see it on the preference page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<TopicVisibility>,
}

impl CreateTopicRequest {
    /// A topic with this name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
}

setters!(CreateTopicRequest {
    description: String,
    default_subscription: DefaultSubscription,
    visibility: TopicVisibility,
});

/// `topics().update()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateTopicRequest {
    /// 1 to 100 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Up to 300 characters. `Some(None)` sends `null`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub description: Option<Option<String>>,
    /// Whether contacts start subscribed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_subscription: Option<DefaultSubscription>,
    /// Whether contacts see it on the preference page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<TopicVisibility>,
}

impl UpdateTopicRequest {
    /// No changes yet; add them with the setters.
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(UpdateTopicRequest {
    name: String,
    default_subscription: DefaultSubscription,
    visibility: TopicVisibility,
} nullable {
    description / clear_description: String,
});
