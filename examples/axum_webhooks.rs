//! Receive isent webhooks in an axum app, with an extractor that verifies them.
//!
//! ```sh
//! ISENT_WEBHOOK_SECRET=whsec_... cargo run --example axum_webhooks
//! ```
//!
//! The extractor reads the raw body (it must not be parsed before verifying), checks the signature with the
//! endpoint's secret and hands the handler a typed event; a request that does not verify gets a 400.

use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{FromRef, FromRequest, Request};
use axum::http::StatusCode;
use axum::routing::post;
use isent::webhooks::{Verifier, WebhookEvent};

/// A verified isent webhook.
struct IsentWebhook(WebhookEvent);

impl<S> FromRequest<S> for IsentWebhook
where
    Arc<Verifier>: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = (StatusCode, String);

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let verifier = Arc::<Verifier>::from_ref(state);
        let headers = request.headers().clone();
        let body = Bytes::from_request(request, state).await.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
        verifier
            .verify(&body, &headers)
            .map(IsentWebhook)
            .map_err(|e| (StatusCode::BAD_REQUEST, format!("{}: {e}", e.reason())))
    }
}

#[derive(Clone)]
struct AppState {
    webhooks: Arc<Verifier>,
}

impl FromRef<AppState> for Arc<Verifier> {
    fn from_ref(state: &AppState) -> Self {
        state.webhooks.clone()
    }
}

async fn webhook(IsentWebhook(event): IsentWebhook) -> StatusCode {
    match event {
        WebhookEvent::EmailDelivered(e) => println!("delivered {} to {:?}", e.data.email_id, e.data.to),
        WebhookEvent::EmailBounced(e) => {
            println!("bounced {}: {:?}", e.data.email_id, e.data.event.bounce_type)
        }
        WebhookEvent::ContactCreated(e) => println!("new contact {}", e.data.email),
        other => println!("{} at {}", other.event_type(), other.created_at()),
    }
    StatusCode::NO_CONTENT
}

fn app(verifier: Verifier) -> Router {
    Router::new().route("/webhooks/isent", post(webhook)).with_state(AppState { webhooks: Arc::new(verifier) })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secret = std::env::var("ISENT_WEBHOOK_SECRET")?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("listening on http://{}/webhooks/isent", listener.local_addr()?);
    axum::serve(listener, app(Verifier::new(&secret)?)).await?;
    Ok(())
}
