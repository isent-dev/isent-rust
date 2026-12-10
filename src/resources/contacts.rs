use crate::error::Result;
use crate::http::{Spec, seg};
use crate::pagination::{Paginator, paginate};
use crate::response::Response;
use crate::types::{
    Contact, ContactTopic, CreateContactRequest, DeletedObject, List, ListContactsParams, TopicSubscription,
    UpdateContactRequest,
};

resource! {
    /// Contacts. From [`Client::contacts`](crate::Client::contacts).
    Contacts
}

resource! {
    /// A contact's topic subscriptions. From [`Contacts::topics`].
    ContactTopics
}

impl Contacts {
    /// The contacts' topic subscriptions.
    pub fn topics(&self) -> ContactTopics {
        ContactTopics { client: self.client.clone(), options: self.options.clone() }
    }

    /// One page of contacts, newest first. `GET /contacts`
    pub async fn list(&self, params: &ListContactsParams) -> Result<Response<List<Contact>>> {
        self.call(Spec::get("/contacts").query(params.query())).await
    }

    /// Every matching contact, fetching pages as you go.
    pub fn iterate(&self, params: ListContactsParams) -> Paginator<Contact> {
        let this = self.clone();
        paginate(params.after.clone(), move |after| {
            let (this, params) = (this.clone(), ListContactsParams { after, ..params.clone() });
            async move { this.list(&params).await }
        })
    }

    /// `POST /contacts`
    pub async fn create(&self, params: &CreateContactRequest) -> Result<Response<Contact>> {
        self.call(Spec::post("/contacts").json(params)?).await
    }

    /// By id or email address. `GET /contacts/{id}`
    pub async fn get(&self, id_or_email: &str) -> Result<Response<Contact>> {
        self.call(Spec::get(format!("/contacts/{}", seg(id_or_email)?))).await
    }

    /// Properties are merged. `PATCH /contacts/{id}`
    pub async fn update(&self, id_or_email: &str, params: &UpdateContactRequest) -> Result<Response<Contact>> {
        self.call(Spec::patch(format!("/contacts/{}", seg(id_or_email)?)).json(params)?).await
    }

    /// `DELETE /contacts/{id}`
    pub async fn delete(&self, id_or_email: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/contacts/{}", seg(id_or_email)?))).await
    }
}

impl ContactTopics {
    /// The contact's subscription to every topic. `GET /contacts/{id}/topics`
    pub async fn list(&self, id_or_email: &str) -> Result<Response<List<ContactTopic>>> {
        self.call(Spec::get(format!("/contacts/{}/topics", seg(id_or_email)?))).await
    }

    /// Subscribe or unsubscribe; answers the subscriptions after the change. `PATCH /contacts/{id}/topics`
    pub async fn update(
        &self,
        id_or_email: &str,
        topics: &[TopicSubscription],
    ) -> Result<Response<List<ContactTopic>>> {
        self.call(Spec::patch(format!("/contacts/{}/topics", seg(id_or_email)?)).json(topics)?).await
    }
}
