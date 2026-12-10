use crate::error::Result;
use crate::http::{Spec, seg};
use crate::response::Response;
use crate::types::{CreateTopicRequest, DeletedObject, List, Topic, UpdateTopicRequest};

resource! {
    /// Topics. From [`Client::topics`](crate::Client::topics).
    Topics
}

impl Topics {
    /// Every topic, oldest first. `GET /topics`
    pub async fn list(&self) -> Result<Response<List<Topic>>> {
        self.call(Spec::get("/topics")).await
    }

    /// `POST /topics`
    pub async fn create(&self, params: &CreateTopicRequest) -> Result<Response<Topic>> {
        self.call(Spec::post("/topics").json(params)?).await
    }

    /// `GET /topics/{id}`
    pub async fn get(&self, id: &str) -> Result<Response<Topic>> {
        self.call(Spec::get(format!("/topics/{}", seg(id)?))).await
    }

    /// `PATCH /topics/{id}`
    pub async fn update(&self, id: &str, params: &UpdateTopicRequest) -> Result<Response<Topic>> {
        self.call(Spec::patch(format!("/topics/{}", seg(id)?)).json(params)?).await
    }

    /// `DELETE /topics/{id}`
    pub async fn delete(&self, id: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/topics/{}", seg(id)?))).await
    }
}
