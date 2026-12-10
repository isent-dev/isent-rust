use crate::error::Result;
use crate::http::{Spec, seg};
use crate::response::Response;
use crate::types::{CreateTemplateRequest, DeletedObject, List, Template, UpdateTemplateRequest};

resource! {
    /// Templates. From [`Client::templates`](crate::Client::templates).
    Templates
}

impl Templates {
    /// Every template, last updated first. `GET /templates`
    pub async fn list(&self) -> Result<Response<List<Template>>> {
        self.call(Spec::get("/templates")).await
    }

    /// Create a draft; publish it to use it. `POST /templates`
    pub async fn create(&self, params: &CreateTemplateRequest) -> Result<Response<Template>> {
        self.call(Spec::post("/templates").json(params)?).await
    }

    /// By id or alias. `GET /templates/{id}`
    pub async fn get(&self, id_or_alias: &str) -> Result<Response<Template>> {
        self.call(Spec::get(format!("/templates/{}", seg(id_or_alias)?))).await
    }

    /// Changes the draft; the published version stays until you publish. Setting `html` makes the template an html
    /// template (`editor: html`). `PATCH /templates/{id}`
    pub async fn update(&self, id_or_alias: &str, params: &UpdateTemplateRequest) -> Result<Response<Template>> {
        self.call(Spec::patch(format!("/templates/{}", seg(id_or_alias)?)).json(params)?).await
    }

    /// `DELETE /templates/{id}`
    pub async fn delete(&self, id_or_alias: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/templates/{}", seg(id_or_alias)?))).await
    }

    /// Snapshot the draft as the version sends use. `POST /templates/{id}/publish`
    pub async fn publish(&self, id_or_alias: &str) -> Result<Response<Template>> {
        self.call(Spec::post(format!("/templates/{}/publish", seg(id_or_alias)?))).await
    }
}
