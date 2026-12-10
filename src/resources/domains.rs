use crate::error::Result;
use crate::http::{Spec, seg};
use crate::response::Response;
use crate::types::{CreateDomainRequest, DeletedObject, Domain, List, UpdateDomainRequest};

resource! {
    /// Sending domains. From [`Client::domains`](crate::Client::domains).
    Domains
}

impl Domains {
    /// Every domain, oldest first (without DNS records). `GET /domains`
    pub async fn list(&self) -> Result<Response<List<Domain>>> {
        self.call(Spec::get("/domains")).await
    }

    /// Add a domain; the answer lists the DNS records to publish. `POST /domains`
    pub async fn create(&self, params: &CreateDomainRequest) -> Result<Response<Domain>> {
        self.call(Spec::post("/domains").json(params)?).await
    }

    /// A domain with its DNS records and their status. `GET /domains/{id}`
    pub async fn get(&self, id: &str) -> Result<Response<Domain>> {
        self.call(Spec::get(format!("/domains/{}", seg(id)?))).await
    }

    /// `PATCH /domains/{id}`
    pub async fn update(&self, id: &str, params: &UpdateDomainRequest) -> Result<Response<Domain>> {
        self.call(Spec::patch(format!("/domains/{}", seg(id)?)).json(params)?).await
    }

    /// Its queued and scheduled emails are canceled (status `canceled`, with the reason in `error`).
    /// `DELETE /domains/{id}`
    pub async fn delete(&self, id: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/domains/{}", seg(id)?))).await
    }

    /// Check every DNS record now. `POST /domains/{id}/verify`
    pub async fn verify(&self, id: &str) -> Result<Response<Domain>> {
        self.call(Spec::post(format!("/domains/{}/verify", seg(id)?))).await
    }
}
