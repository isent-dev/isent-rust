//! A blocking client with the same API, for code without an async runtime. Needs the `blocking` feature.
//!
//! ```no_run
//! # fn run() -> isent::Result<()> {
//! use isent::SendEmailRequest;
//!
//! let client = isent::blocking::Client::new("is_live_...")?;
//! let email = SendEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Welcome").html("<p>Hi</p>");
//! let sent = client.emails().send(&email)?;
//! println!("{}", sent.id);
//! # Ok(()) }
//! ```
//!
//! Each client runs its requests on a small Tokio runtime of its own, so do not use it from inside an async
//! runtime (it panics there, like any blocking client): use [`crate::Client`] instead.

use std::sync::Arc;

use tokio::runtime::Runtime;

use crate::error::{Error, Result};
use crate::options::RequestOptions;
use crate::pagination::Paginator;
use crate::response::Response;
#[allow(clippy::wildcard_imports)]
use crate::types::*;

/// The blocking isent client. Cheap to clone; make one and reuse it.
#[derive(Debug, Clone)]
pub struct Client {
    inner: crate::Client,
    rt: Arc<Runtime>,
}

impl Client {
    /// A client with an `is_live_` or `is_test_` key and the default settings.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::from_async(crate::Client::new(api_key)?)
    }

    /// A client with the key in the `ISENT_API_KEY` environment variable.
    pub fn from_env() -> Result<Self> {
        Self::from_async(crate::Client::from_env()?)
    }

    /// A blocking client with the settings of an async one, built with [`crate::Client::builder`].
    pub fn from_async(client: crate::Client) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| Error::config(format!("Could not start the client's runtime: {e}")))?;
        Ok(Self { inner: client, rt: Arc::new(rt) })
    }

    /// The base URL requests go to.
    pub fn base_url(&self) -> &str {
        self.inner.base_url()
    }
}

/// Every item of a paginated list, fetching pages as it goes. An error ends it.
#[derive(Debug)]
pub struct Iter<T> {
    inner: Paginator<T>,
    rt: Arc<Runtime>,
}

impl<T> Iterator for Iter<T> {
    type Item = Result<T>;

    fn next(&mut self) -> Option<Result<T>> {
        self.rt.block_on(self.inner.next())
    }
}

macro_rules! blocking_resources {
    ($(
        $(#[$meta:meta])*
        $name:ident => $accessor:ident {
            $( sub $sub:ident -> $subty:ident; )*
            $( iterate($($iarg:ident : $ity:ty),*) -> $item:ty; )?
            $( $(#[$m:meta])* fn $method:ident($($arg:ident : $ty:ty),*) -> $ret:ty; )*
        }
    )+) => {
        impl Client {
            $(
                #[doc = concat!("See [`crate::Client::", stringify!($accessor), "`].")]
                pub fn $accessor(&self) -> $name {
                    $name { inner: self.inner.$accessor(), rt: self.rt.clone() }
                }
            )+
        }

        $(
            $(#[$meta])*
            #[derive(Debug, Clone)]
            pub struct $name {
                inner: crate::resources::$name,
                rt: Arc<Runtime>,
            }

            impl $name {
                /// The same resource with these options for every call made through it.
                #[must_use]
                pub fn with_options(self, options: RequestOptions) -> Self {
                    Self { inner: self.inner.with_options(options), rt: self.rt }
                }

                $(
                    #[doc = concat!("See [`crate::resources::", stringify!($subty), "`].")]
                    pub fn $sub(&self) -> $subty {
                        $subty { inner: self.inner.$sub(), rt: self.rt.clone() }
                    }
                )*

                $(
                    $(#[$m])*
                    #[doc = ""]
                    #[doc = concat!("See [`crate::resources::", stringify!($name), "::", stringify!($method), "`].")]
                    pub fn $method(&self, $($arg: $ty),*) -> Result<Response<$ret>> {
                        self.rt.block_on(self.inner.$method($($arg),*))
                    }
                )*

                $(
                    /// Every item, fetching pages as you go. An error ends the iteration.
                    pub fn iterate(&self, $($iarg: $ity),*) -> Iter<$item> {
                        Iter { inner: self.inner.iterate($($iarg),*), rt: self.rt.clone() }
                    }
                )?
            }
        )+
    };
}

blocking_resources! {
    /// Send emails and read them back.
    Emails => emails {
        iterate(params: ListEmailsParams) -> Email;
        /// Send one email; idempotent. `POST /emails`
        fn send(email: &SendEmailRequest) -> SendEmailResponse;
        /// Preview an email without sending. `POST /sandbox/emails`
        fn simulate(params: &SimulateEmailRequest) -> SandboxEmail;
        /// Send 1 to 100 emails, without attachments or scheduling; idempotent. `POST /emails/batch`
        fn batch(emails: &[BatchEmailRequest]) -> SendBatchResponse;
        /// One page of sent emails. `GET /emails`
        fn list(params: &ListEmailsParams) -> List<Email>;
        /// `GET /emails/{id}`
        fn get(id: &str) -> EmailDetail;
        /// `PATCH /emails/{id}`
        fn update(id: &str, params: &UpdateEmailRequest) -> Email;
        /// `POST /emails/{id}/cancel`
        fn cancel(id: &str) -> Email;
    }

    /// Received emails.
    ReceivedEmails => received_emails {
        sub attachments -> ReceivedEmailAttachments;
        iterate(params: ListReceivedEmailsParams) -> ReceivedEmail;
        /// One page of received emails. `GET /received-emails`
        fn list(params: &ListReceivedEmailsParams) -> List<ReceivedEmail>;
        /// `GET /received-emails/{id}`
        fn get(id: &str) -> ReceivedEmailDetail;
    }

    /// Sending domains.
    Domains => domains {
        /// `GET /domains`
        fn list() -> List<Domain>;
        /// `POST /domains`
        fn create(params: &CreateDomainRequest) -> Domain;
        /// `GET /domains/{id}`
        fn get(id: &str) -> Domain;
        /// `PATCH /domains/{id}`
        fn update(id: &str, params: &UpdateDomainRequest) -> Domain;
        /// `DELETE /domains/{id}`
        fn delete(id: &str) -> DeletedObject;
        /// `POST /domains/{id}/verify`
        fn verify(id: &str) -> Domain;
    }

    /// API keys.
    ApiKeys => api_keys {
        /// `GET /api-keys`
        fn list() -> List<ApiKey>;
        /// `POST /api-keys`
        fn create(params: &CreateApiKeyRequest) -> ApiKeyCreated;
        /// `DELETE /api-keys/{id}`
        fn delete(id: &str) -> DeletedObject;
    }

    /// Contacts.
    Contacts => contacts {
        sub topics -> ContactTopics;
        iterate(params: ListContactsParams) -> Contact;
        /// `GET /contacts`
        fn list(params: &ListContactsParams) -> List<Contact>;
        /// `POST /contacts`
        fn create(params: &CreateContactRequest) -> Contact;
        /// `GET /contacts/{id}`
        fn get(id_or_email: &str) -> Contact;
        /// `PATCH /contacts/{id}`
        fn update(id_or_email: &str, params: &UpdateContactRequest) -> Contact;
        /// `DELETE /contacts/{id}`
        fn delete(id_or_email: &str) -> DeletedObject;
    }

    /// Segments.
    Segments => segments {
        sub contacts -> SegmentContacts;
        /// `GET /segments`
        fn list() -> List<Segment>;
        /// `POST /segments`
        fn create(params: &CreateSegmentRequest) -> Segment;
        /// `GET /segments/{id}`
        fn get(id: &str) -> Segment;
        /// `PATCH /segments/{id}`
        fn update(id: &str, params: &UpdateSegmentRequest) -> Segment;
        /// `DELETE /segments/{id}`
        fn delete(id: &str) -> DeletedObject;
    }

    /// Topics.
    Topics => topics {
        /// `GET /topics`
        fn list() -> List<Topic>;
        /// `POST /topics`
        fn create(params: &CreateTopicRequest) -> Topic;
        /// `GET /topics/{id}`
        fn get(id: &str) -> Topic;
        /// `PATCH /topics/{id}`
        fn update(id: &str, params: &UpdateTopicRequest) -> Topic;
        /// `DELETE /topics/{id}`
        fn delete(id: &str) -> DeletedObject;
    }

    /// Broadcasts.
    Broadcasts => broadcasts {
        iterate(params: ListBroadcastsParams) -> Broadcast;
        /// `GET /broadcasts`
        fn list(params: &ListBroadcastsParams) -> List<Broadcast>;
        /// `POST /broadcasts`
        fn create(params: &CreateBroadcastRequest) -> Broadcast;
        /// `GET /broadcasts/{id}`
        fn get(id: &str) -> Broadcast;
        /// `PATCH /broadcasts/{id}`
        fn update(id: &str, params: &UpdateBroadcastRequest) -> Broadcast;
        /// `DELETE /broadcasts/{id}`
        fn delete(id: &str) -> DeletedObject;
        /// `POST /broadcasts/{id}/send`
        fn send(id: &str, params: &SendBroadcastRequest) -> Broadcast;
        /// `POST /broadcasts/{id}/cancel`
        fn cancel(id: &str) -> Broadcast;
    }

    /// Templates.
    Templates => templates {
        /// `GET /templates`
        fn list() -> List<Template>;
        /// `POST /templates`
        fn create(params: &CreateTemplateRequest) -> Template;
        /// `GET /templates/{id}`
        fn get(id_or_alias: &str) -> Template;
        /// `PATCH /templates/{id}`
        fn update(id_or_alias: &str, params: &UpdateTemplateRequest) -> Template;
        /// `DELETE /templates/{id}`
        fn delete(id_or_alias: &str) -> DeletedObject;
        /// `POST /templates/{id}/publish`
        fn publish(id_or_alias: &str) -> Template;
    }

    /// Events that start automations.
    Events => events {
        /// Idempotent. `POST /events`
        fn send(event: &SendEventRequest) -> EventAccepted;
    }

    /// Webhook endpoints.
    Webhooks => webhooks {
        sub deliveries -> WebhookDeliveries;
        /// `GET /webhooks`
        fn list() -> List<Webhook>;
        /// `POST /webhooks`
        fn create(params: &CreateWebhookRequest) -> WebhookWithSecret;
        /// `GET /webhooks/{id}`
        fn get(id: &str) -> Webhook;
        /// `PATCH /webhooks/{id}`
        fn update(id: &str, params: &UpdateWebhookRequest) -> Webhook;
        /// `DELETE /webhooks/{id}`
        fn delete(id: &str) -> DeletedObject;
        /// `POST /webhooks/{id}/rotate-secret`
        fn rotate_secret(id: &str) -> WebhookWithSecret;
        /// `POST /webhooks/{id}/test`
        fn test(id: &str, params: &TestWebhookRequest) -> WebhookDelivery;
    }

    /// The suppression list.
    Suppressions => suppressions {
        iterate(params: ListSuppressionsParams) -> Suppression;
        /// `GET /suppressions`
        fn list(params: &ListSuppressionsParams) -> List<Suppression>;
        /// `POST /suppressions`
        fn create(params: &CreateSuppressionRequest) -> Suppression;
        /// `DELETE /suppressions/{email}`
        fn delete(email_or_id: &str) -> DeletedSuppression;
    }
}

macro_rules! blocking_sub_resources {
    ($(
        $(#[$meta:meta])*
        $name:ident {
            $( iterate($($iarg:ident : $ity:ty),*) -> $item:ty; )?
            $( $(#[$m:meta])* fn $method:ident($($arg:ident : $ty:ty),*) -> $ret:ty; )*
        }
    )+) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name {
            inner: crate::resources::$name,
            rt: Arc<Runtime>,
        }

        impl $name {
            /// The same resource with these options for every call made through it.
            #[must_use]
            pub fn with_options(self, options: RequestOptions) -> Self {
                Self { inner: self.inner.with_options(options), rt: self.rt }
            }

            $(
                $(#[$m])*
                pub fn $method(&self, $($arg: $ty),*) -> Result<Response<$ret>> {
                    self.rt.block_on(self.inner.$method($($arg),*))
                }
            )*

            $(
                /// Every item, fetching pages as you go. An error ends the iteration.
                pub fn iterate(&self, $($iarg: $ity),*) -> Iter<$item> {
                    Iter { inner: self.inner.iterate($($iarg),*), rt: self.rt.clone() }
                }
            )?
        }
    )+};
}

blocking_sub_resources! {
    /// The attachments of a received email.
    ReceivedEmailAttachments {
        /// Raw file bytes. `GET /received-emails/{id}/attachments/{attachment_id}`
        fn download(id: &str, attachment_id: &str) -> Vec<u8>;
    }

    /// A contact's topic subscriptions.
    ContactTopics {
        /// `GET /contacts/{id}/topics`
        fn list(id_or_email: &str) -> List<ContactTopic>;
        /// `PATCH /contacts/{id}/topics`
        fn update(id_or_email: &str, topics: &[TopicSubscription]) -> List<ContactTopic>;
    }

    /// The contacts of a segment.
    SegmentContacts {
        /// `POST /segments/{id}/contacts`
        fn add(segment_id: &str, params: &AddSegmentContactsRequest) -> SegmentContactsAdded;
        /// `DELETE /segments/{id}/contacts/{contactId}`
        fn remove(segment_id: &str, contact_id: &str) -> SegmentContactRemoved;
    }

    /// The deliveries of a webhook endpoint.
    WebhookDeliveries {
        iterate(webhook_id: &str, params: ListWebhookDeliveriesParams) -> WebhookDelivery;
        /// `GET /webhooks/{id}/deliveries`
        fn list(webhook_id: &str, params: &ListWebhookDeliveriesParams) -> List<WebhookDelivery>;
        /// `POST /webhooks/{id}/deliveries/{deliveryId}/replay`
        fn replay(webhook_id: &str, delivery_id: &str) -> WebhookDelivery;
    }
}
