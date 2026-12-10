use crate::error::Result;
use crate::http::{Spec, seg};
use crate::response::Response;
use crate::types::{
    AddSegmentContactsRequest, CreateSegmentRequest, DeletedObject, List, Segment, SegmentContactRemoved,
    SegmentContactsAdded, UpdateSegmentRequest,
};

resource! {
    /// Segments. From [`Client::segments`](crate::Client::segments).
    Segments
}

resource! {
    /// The contacts of a segment. From [`Segments::contacts`].
    SegmentContacts
}

impl Segments {
    /// The segments' contacts.
    pub fn contacts(&self) -> SegmentContacts {
        SegmentContacts { client: self.client.clone(), options: self.options.clone() }
    }

    /// Every segment, oldest first. `GET /segments`
    pub async fn list(&self) -> Result<Response<List<Segment>>> {
        self.call(Spec::get("/segments")).await
    }

    /// `POST /segments`
    pub async fn create(&self, params: &CreateSegmentRequest) -> Result<Response<Segment>> {
        self.call(Spec::post("/segments").json(params)?).await
    }

    /// `GET /segments/{id}`
    pub async fn get(&self, id: &str) -> Result<Response<Segment>> {
        self.call(Spec::get(format!("/segments/{}", seg(id)?))).await
    }

    /// `PATCH /segments/{id}`
    pub async fn update(&self, id: &str, params: &UpdateSegmentRequest) -> Result<Response<Segment>> {
        self.call(Spec::patch(format!("/segments/{}", seg(id)?)).json(params)?).await
    }

    /// The contacts stay; only the segment goes. `DELETE /segments/{id}`
    pub async fn delete(&self, id: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/segments/{}", seg(id)?))).await
    }
}

impl SegmentContacts {
    /// Add contacts by id or address; unknown ones are skipped. `POST /segments/{id}/contacts`
    pub async fn add(
        &self,
        segment_id: &str,
        params: &AddSegmentContactsRequest,
    ) -> Result<Response<SegmentContactsAdded>> {
        self.call(Spec::post(format!("/segments/{}/contacts", seg(segment_id)?)).json(params)?).await
    }

    /// `DELETE /segments/{id}/contacts/{contactId}`
    pub async fn remove(&self, segment_id: &str, contact_id: &str) -> Result<Response<SegmentContactRemoved>> {
        self.call(Spec::delete(format!("/segments/{}/contacts/{}", seg(segment_id)?, seg(contact_id)?))).await
    }
}
