//! The API's resources, one type per group of operations, from [`Client`](crate::Client).

macro_rules! resource {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name {
            pub(crate) client: $crate::Client,
            pub(crate) options: $crate::RequestOptions,
        }

        impl $name {
            #[allow(dead_code)]
            pub(crate) fn new(client: $crate::Client) -> Self {
                Self { client, options: $crate::RequestOptions::default() }
            }

            /// The same resource with these options for every call made through it.
            #[must_use]
            pub fn with_options(mut self, options: $crate::RequestOptions) -> Self {
                self.options = options;
                self
            }

            pub(crate) async fn call<T: ::serde::de::DeserializeOwned>(
                &self,
                spec: $crate::http::Spec,
            ) -> $crate::Result<$crate::Response<T>> {
                self.client.execute(spec, &self.options).await
            }
        }
    };
}

mod api_keys;
mod broadcasts;
mod contacts;
mod domains;
mod emails;
mod events;
mod received_emails;
mod segments;
mod suppressions;
mod templates;
mod topics;
mod webhooks;

pub use api_keys::ApiKeys;
pub use broadcasts::Broadcasts;
pub use contacts::{ContactTopics, Contacts};
pub use domains::Domains;
pub use emails::Emails;
pub use events::Events;
pub use received_emails::{ReceivedEmailAttachments, ReceivedEmails};
pub use segments::{SegmentContacts, Segments};
pub use suppressions::Suppressions;
pub use templates::Templates;
pub use topics::Topics;
pub use webhooks::{WebhookDeliveries, Webhooks};
