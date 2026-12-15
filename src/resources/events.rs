use crate::error::Result;
use crate::http::Spec;
use crate::response::Response;
use crate::types::{EventAccepted, SendEventRequest};

resource! {
    /// Events that start automations. From [`Client::events`](crate::Client::events).
    Events
}

impl Events {
    /// Start matching automations. A partial 202 sets `limit_reached`. If the allowance blocks every
    /// matching run the API returns 429 `monthly_quota_exceeded`. An `Idempotency-Key` is sent for you.
    /// `POST /events`
    pub async fn send(&self, event: &SendEventRequest) -> Result<Response<EventAccepted>> {
        self.call(Spec::post("/events").json(event)?.idempotent()).await
    }
}
