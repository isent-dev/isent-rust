use crate::error::Result;
use crate::http::{Spec, seg};
use crate::pagination::{Paginator, paginate};
use crate::response::Response;
use crate::types::{CreateSuppressionRequest, DeletedSuppression, List, ListSuppressionsParams, Suppression};

resource! {
    /// The suppression list. From [`Client::suppressions`](crate::Client::suppressions).
    Suppressions
}

impl Suppressions {
    /// One page of suppressed addresses, newest first. `GET /suppressions`
    pub async fn list(&self, params: &ListSuppressionsParams) -> Result<Response<List<Suppression>>> {
        self.call(Spec::get("/suppressions").query(params.query())).await
    }

    /// Every matching suppression, fetching pages as you go.
    pub fn iterate(&self, params: ListSuppressionsParams) -> Paginator<Suppression> {
        let this = self.clone();
        paginate(params.after.clone(), move |after| {
            let (this, params) = (this.clone(), ListSuppressionsParams { after, ..params.clone() });
            async move { this.list(&params).await }
        })
    }

    /// Suppress an address: 201 when new, 200 with the existing entry when already listed. `POST /suppressions`
    pub async fn create(&self, params: &CreateSuppressionRequest) -> Result<Response<Suppression>> {
        self.call(Spec::post("/suppressions").json(params)?).await
    }

    /// By address or id; isent can send to it again. Complaint suppressions cannot be removed: the API answers 409
    /// `conflict`. `DELETE /suppressions/{email}`
    pub async fn delete(&self, email_or_id: &str) -> Result<Response<DeletedSuppression>> {
        self.call(Spec::delete(format!("/suppressions/{}", seg(email_or_id)?))).await
    }
}
