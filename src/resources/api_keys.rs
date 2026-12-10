use crate::error::Result;
use crate::http::{Spec, seg};
use crate::response::Response;
use crate::types::{ApiKey, ApiKeyCreated, CreateApiKeyRequest, DeletedObject, List};

resource! {
    /// API keys. From [`Client::api_keys`](crate::Client::api_keys).
    ApiKeys
}

impl ApiKeys {
    /// The keys that work now, newest first: revoked and expired keys are left out. Tokens are never returned again;
    /// `token_prefix` identifies a key. `GET /api-keys`
    pub async fn list(&self) -> Result<Response<List<ApiKey>>> {
        self.call(Spec::get("/api-keys")).await
    }

    /// Create a key. Its `token` is in this answer only: store it now. A key created with an API key is tied to it:
    /// revoking that key revokes this one too, and it expires when that key does (`expires_at`). To rotate a key,
    /// create the replacement in the dashboard or with a key you keep. A team can hold 50 active keys; past that, this
    /// answers 422 until a key is revoked. `POST /api-keys`
    pub async fn create(&self, params: &CreateApiKeyRequest) -> Result<Response<ApiKeyCreated>> {
        self.call(Spec::post("/api-keys").json(params)?).await
    }

    /// Revoke a key: requests with it fail from now on. Keys created with this key (their `parent_key_id`) are revoked
    /// too, and the keys they created: to rotate a key, create the replacement in the dashboard or with a key you keep.
    /// `DELETE /api-keys/{id}`
    pub async fn delete(&self, id: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/api-keys/{}", seg(id)?))).await
    }
}
