use serde::{Deserialize, Serialize};

use crate::types::identified;

string_enum! {
    /// What a key may do.
    ApiKeyPermission {
        FullAccess = "full_access",
        SendingAccess = "sending_access",
    }
}

string_enum! {
    /// Live keys send; test keys don't deliver.
    ApiKeyMode {
        Live = "live",
        Test = "test",
    }
}

/// An API key (without its token).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiKey {
    /// `"api_key"`
    pub object: String,
    /// The key's id.
    pub id: String,
    /// The key's name.
    pub name: String,
    /// The start of the token, to recognise it.
    pub token_prefix: String,
    /// What the key may do.
    pub permission: ApiKeyPermission,
    /// The one domain a sending key is limited to.
    pub domain_id: Option<String>,
    /// ISO 8601.
    pub last_used_at: Option<String>,
    /// ISO 8601.
    pub created_at: String,
    /// When the key stops working (ISO 8601); `None` when it never does. Keys from `isent login --web` expire, and a
    /// key created with an expiring key expires with it.
    pub expires_at: Option<String>,
    /// The API key this key was created with; `None` when a person created it (in the dashboard or with
    /// `isent login --web`). Revoking that key revokes this one too.
    pub parent_key_id: Option<String>,
}

/// A new API key, with its token: store it now, it is never returned again.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ApiKeyCreated {
    /// `"api_key"`
    pub object: String,
    /// The key's id.
    pub id: String,
    /// The key's name.
    pub name: String,
    /// The start of the token, to recognise it.
    pub token_prefix: String,
    /// What the key may do.
    pub permission: ApiKeyPermission,
    /// The one domain a sending key is limited to.
    pub domain_id: Option<String>,
    /// ISO 8601.
    pub last_used_at: Option<String>,
    /// ISO 8601.
    pub created_at: String,
    /// When the key stops working (ISO 8601); `None` when it never does. Keys from `isent login --web` expire, and a
    /// key created with an expiring key expires with it.
    pub expires_at: Option<String>,
    /// The API key this key was created with; `None` when a person created it (in the dashboard or with
    /// `isent login --web`). Revoking that key revokes this one too.
    pub parent_key_id: Option<String>,
    /// The secret token.
    pub token: String,
}
/// The secret is redacted; read it from the field.
impl std::fmt::Debug for ApiKeyCreated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiKeyCreated")
            .field("object", &self.object)
            .field("id", &self.id)
            .field("name", &self.name)
            .field("token_prefix", &self.token_prefix)
            .field("permission", &self.permission)
            .field("domain_id", &self.domain_id)
            .field("last_used_at", &self.last_used_at)
            .field("created_at", &self.created_at)
            .field("expires_at", &self.expires_at)
            .field("parent_key_id", &self.parent_key_id)
            .field("token", &"<redacted>")
            .finish()
    }
}

identified!(ApiKey, ApiKeyCreated);

/// `api_keys().create()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateApiKeyRequest {
    /// 1 to 100 characters.
    pub name: String,
    /// Default `full_access`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<ApiKeyPermission>,
    /// Limit a `sending_access` key to one domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain_id: Option<String>,
    /// `live` or `test`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<ApiKeyMode>,
}

impl CreateApiKeyRequest {
    /// A key with this name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
}

setters!(CreateApiKeyRequest { permission: ApiKeyPermission, domain_id: String, mode: ApiKeyMode });
