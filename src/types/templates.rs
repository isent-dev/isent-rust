use serde::{Deserialize, Serialize};

use crate::types::identified;

string_enum! {
    /// Whether a template has a published version.
    TemplateStatus {
        Draft = "draft",
        Published = "published",
    }
}

string_enum! {
    /// The type of a template variable.
    TemplateVariableType {
        String = "string",
        Number = "number",
        Url = "url",
        Date = "date",
    }
}

string_enum! {
    /// How a template's content is made.
    TemplateEditor {
        /// Built in the dashboard's visual editor, which renders html and text.
        Visual = "visual",
        /// Html written by hand. Setting `html` through the API makes a template html.
        Html = "html",
    }
}

/// A variable of a template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateVariable {
    /// The name used in the template, such as `first_name`.
    pub key: String,
    /// Its type.
    pub r#type: TemplateVariableType,
    /// The value when a send gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// `true`: a send fails unless it passes this variable (the fallback is not used). `false`: optional, empty when
    /// neither a value nor a fallback is given. `None` (left out): the fallback, else the send fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

impl TemplateVariable {
    /// A variable of this type.
    pub fn new(key: impl Into<String>, r#type: TemplateVariableType) -> Self {
        Self { key: key.into(), r#type, fallback: None, required: None }
    }

    /// A string variable.
    pub fn string(key: impl Into<String>) -> Self {
        Self::new(key, TemplateVariableType::String)
    }

    /// A number variable.
    pub fn number(key: impl Into<String>) -> Self {
        Self::new(key, TemplateVariableType::Number)
    }

    /// A URL variable.
    pub fn url(key: impl Into<String>) -> Self {
        Self::new(key, TemplateVariableType::Url)
    }

    /// A date variable.
    pub fn date(key: impl Into<String>) -> Self {
        Self::new(key, TemplateVariableType::Date)
    }

    /// Sets the fallback.
    #[must_use]
    pub fn fallback(mut self, fallback: impl Into<String>) -> Self {
        self.fallback = Some(fallback.into());
        self
    }

    /// Sets `required`: `true` makes sends fail without the variable, `false` makes it optional.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = Some(required);
        self
    }
}

/// A template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Template {
    /// `"template"`
    pub object: String,
    /// The template's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// A readable id to send it by.
    pub alias: Option<String>,
    /// The subject.
    pub subject: String,
    /// The preheader inbox lists show after the subject; sends add it to the top of the html, hidden.
    pub preview_text: Option<String>,
    /// How the content is made: the visual editor or html by hand.
    pub editor: TemplateEditor,
    /// The sender.
    pub from: Option<String>,
    /// The reply-to address.
    pub reply_to: Option<String>,
    /// The HTML body.
    pub html: String,
    /// The plain-text body.
    pub text: Option<String>,
    /// Its variables.
    pub variables: Vec<TemplateVariable>,
    /// Draft or published.
    pub status: TemplateStatus,
    /// The version sends use.
    #[serde(deserialize_with = "crate::de::opt_int")]
    pub published_version: Option<i64>,
    /// ISO 8601.
    pub created_at: String,
    /// ISO 8601.
    pub updated_at: String,
}

identified!(Template);

/// `templates().create()`: a draft; publish it to use it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateTemplateRequest {
    /// 1 to 120 characters.
    pub name: String,
    /// A readable id: lowercase letters, digits and dashes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    /// Up to 998 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The preheader inbox lists show after the subject, up to 500 characters; sends add it to the top of the html,
    /// hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_text: Option<String>,
    /// The sender.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The reply-to address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    /// The HTML body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    /// The plain-text body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Its variables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<Vec<TemplateVariable>>,
}

impl CreateTemplateRequest {
    /// A template with this name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
}

setters!(CreateTemplateRequest {
    alias: String,
    subject: String,
    preview_text: String,
    from: String,
    reply_to: String,
    html: String,
    text: String,
    variables: Vec<TemplateVariable>,
});

/// `templates().update()`: changes the draft. Nullable fields are `Option<Option<_>>`: `Some(None)` sends `null`
/// (`clear_preview_text()` removes the preview text). Setting `html` makes the template an html template.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateTemplateRequest {
    /// 1 to 120 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A readable id.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub alias: Option<Option<String>>,
    /// Up to 998 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The preheader, up to 500 characters.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub preview_text: Option<Option<String>>,
    /// The sender.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub from: Option<Option<String>>,
    /// The reply-to address.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub reply_to: Option<Option<String>>,
    /// The HTML body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    /// The plain-text body.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub text: Option<Option<String>>,
    /// Its variables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<Vec<TemplateVariable>>,
}

impl UpdateTemplateRequest {
    /// No changes yet; add them with the setters.
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(UpdateTemplateRequest {
    name: String,
    subject: String,
    html: String,
    variables: Vec<TemplateVariable>,
} nullable {
    alias / clear_alias: String,
    preview_text / clear_preview_text: String,
    from / clear_from: String,
    reply_to / clear_reply_to: String,
    text / clear_text: String,
});
