use crate::error::Result;
use crate::http::{Spec, seg};
use crate::pagination::{Paginator, paginate};
use crate::response::Response;
use crate::types::{
    Broadcast, CreateBroadcastRequest, DeletedObject, List, ListBroadcastsParams, SendBroadcastRequest,
    UpdateBroadcastRequest,
};

resource! {
    /// Broadcasts. From [`Client::broadcasts`](crate::Client::broadcasts).
    Broadcasts
}

impl Broadcasts {
    /// One page of broadcasts, newest first. `GET /broadcasts`
    pub async fn list(&self, params: &ListBroadcastsParams) -> Result<Response<List<Broadcast>>> {
        self.call(Spec::get("/broadcasts").query(params.query())).await
    }

    /// Every broadcast, fetching pages as you go.
    pub fn iterate(&self, params: ListBroadcastsParams) -> Paginator<Broadcast> {
        let this = self.clone();
        paginate(params.after.clone(), move |after| {
            let (this, params) = (this.clone(), ListBroadcastsParams { after, ..params.clone() });
            async move { this.list(&params).await }
        })
    }

    /// Create a draft. `POST /broadcasts`
    pub async fn create(&self, params: &CreateBroadcastRequest) -> Result<Response<Broadcast>> {
        self.call(Spec::post("/broadcasts").json(params)?).await
    }

    /// `GET /broadcasts/{id}`
    pub async fn get(&self, id: &str) -> Result<Response<Broadcast>> {
        self.call(Spec::get(format!("/broadcasts/{}", seg(id)?))).await
    }

    /// Drafts only. `PATCH /broadcasts/{id}`
    pub async fn update(&self, id: &str, params: &UpdateBroadcastRequest) -> Result<Response<Broadcast>> {
        self.call(Spec::patch(format!("/broadcasts/{}", seg(id)?)).json(params)?).await
    }

    /// Draft or canceled broadcasts only. `DELETE /broadcasts/{id}`
    pub async fn delete(&self, id: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/broadcasts/{}", seg(id)?))).await
    }

    /// Send a draft now, or at `scheduled_at`. `POST /broadcasts/{id}/send`
    pub async fn send(&self, id: &str, params: &SendBroadcastRequest) -> Result<Response<Broadcast>> {
        self.call(Spec::post(format!("/broadcasts/{}/send", seg(id)?)).json(params)?).await
    }

    /// Cancel a scheduled, held or sending broadcast. `POST /broadcasts/{id}/cancel`
    pub async fn cancel(&self, id: &str) -> Result<Response<Broadcast>> {
        self.call(Spec::post(format!("/broadcasts/{}/cancel", seg(id)?))).await
    }
}
