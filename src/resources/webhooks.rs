use crate::error::Result;
use crate::http::{Spec, seg};
use crate::pagination::{Paginator, paginate};
use crate::response::Response;
use crate::types::{
    CreateWebhookRequest, DeletedObject, List, ListWebhookDeliveriesParams, TestWebhookRequest, UpdateWebhookRequest,
    Webhook, WebhookDelivery, WebhookWithSecret,
};

resource! {
    /// Webhook endpoints. From [`Client::webhooks`](crate::Client::webhooks). To verify the requests isent sends
    /// you, see [`crate::webhooks`].
    Webhooks
}

resource! {
    /// The deliveries of a webhook endpoint. From [`Webhooks::deliveries`].
    WebhookDeliveries
}

impl Webhooks {
    /// The endpoints' deliveries.
    pub fn deliveries(&self) -> WebhookDeliveries {
        WebhookDeliveries { client: self.client.clone(), options: self.options.clone() }
    }

    /// Every endpoint, oldest first. `GET /webhooks`
    pub async fn list(&self) -> Result<Response<List<Webhook>>> {
        self.call(Spec::get("/webhooks")).await
    }

    /// Create an endpoint; the answer carries the signing secret, shown only here. `POST /webhooks`
    pub async fn create(&self, params: &CreateWebhookRequest) -> Result<Response<WebhookWithSecret>> {
        self.call(Spec::post("/webhooks").json(params)?).await
    }

    /// Without the secret. `GET /webhooks/{id}`
    pub async fn get(&self, id: &str) -> Result<Response<Webhook>> {
        self.call(Spec::get(format!("/webhooks/{}", seg(id)?))).await
    }

    /// `PATCH /webhooks/{id}`
    pub async fn update(&self, id: &str, params: &UpdateWebhookRequest) -> Result<Response<Webhook>> {
        self.call(Spec::patch(format!("/webhooks/{}", seg(id)?)).json(params)?).await
    }

    /// `DELETE /webhooks/{id}`
    pub async fn delete(&self, id: &str) -> Result<Response<DeletedObject>> {
        self.call(Spec::delete(format!("/webhooks/{}", seg(id)?))).await
    }

    /// A new signing secret; the old one stops working at once. `POST /webhooks/{id}/rotate-secret`
    pub async fn rotate_secret(&self, id: &str) -> Result<Response<WebhookWithSecret>> {
        self.call(Spec::post(format!("/webhooks/{}/rotate-secret", seg(id)?))).await
    }

    /// Send one signed sample event right away without retries or affecting endpoint failure status.
    /// `POST /webhooks/{id}/test`
    pub async fn test(&self, id: &str, params: &TestWebhookRequest) -> Result<Response<WebhookDelivery>> {
        self.call(Spec::post(format!("/webhooks/{}/test", seg(id)?)).json(params)?).await
    }
}

impl WebhookDeliveries {
    /// One page of an endpoint's deliveries, newest first. `GET /webhooks/{id}/deliveries`
    pub async fn list(
        &self,
        webhook_id: &str,
        params: &ListWebhookDeliveriesParams,
    ) -> Result<Response<List<WebhookDelivery>>> {
        self.call(Spec::get(format!("/webhooks/{}/deliveries", seg(webhook_id)?)).query(params.query())).await
    }

    /// Every delivery of an endpoint, fetching pages as you go.
    pub fn iterate(&self, webhook_id: &str, params: ListWebhookDeliveriesParams) -> Paginator<WebhookDelivery> {
        let (this, webhook_id) = (self.clone(), webhook_id.to_owned());
        paginate(params.after.clone(), move |after| {
            let (this, id) = (this.clone(), webhook_id.clone());
            let params = ListWebhookDeliveriesParams { after, ..params.clone() };
            async move { this.list(&id, &params).await }
        })
    }

    /// Send the same event again (same `webhook-id`) as a new delivery, tried once right away.
    /// `POST /webhooks/{id}/deliveries/{deliveryId}/replay`
    pub async fn replay(&self, webhook_id: &str, delivery_id: &str) -> Result<Response<WebhookDelivery>> {
        self.call(Spec::post(format!("/webhooks/{}/deliveries/{}/replay", seg(webhook_id)?, seg(delivery_id)?))).await
    }
}
