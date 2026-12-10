use crate::error::Result;
use crate::http::Spec;
use crate::response::Response;
use crate::types::{EventAccepted, SendEventRequest};

resource! {
    /// Events that start automations. From [`Client::events`](crate::Client::events).
    Events
}

impl Events {
    /// Start every active automation this event triggers (202). Idempotent: an `Idempotency-Key` is sent for you.
    /// `POST /events`
    pub async fn send(&self, event: &SendEventRequest) -> Result<Response<EventAccepted>> {
        self.call(Spec::post("/events").json(event)?.idempotent()).await
    }
}
