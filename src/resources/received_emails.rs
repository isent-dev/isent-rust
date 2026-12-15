use crate::RequestOptions;
use crate::error::Result;
use crate::http::{Spec, seg};
use crate::pagination::{Paginator, paginate};
use crate::response::Response;
use crate::types::{List, ListReceivedEmailsParams, ReceivedEmail, ReceivedEmailDetail};

resource! {
    /// Received emails. From [`Client::received_emails`](crate::Client::received_emails).
    ReceivedEmails
}

impl ReceivedEmails {
    /// Files attached to received emails.
    pub fn attachments(&self) -> ReceivedEmailAttachments {
        ReceivedEmailAttachments { emails: self.clone() }
    }

    /// One page of received emails, without bodies. `GET /received-emails`
    pub async fn list(&self, params: &ListReceivedEmailsParams) -> Result<Response<List<ReceivedEmail>>> {
        self.call(Spec::get("/received-emails").query(params.query_pairs())).await
    }

    /// Every matching received email from `params.after` on, fetching pages as you go.
    pub fn iterate(&self, params: ListReceivedEmailsParams) -> Paginator<ReceivedEmail> {
        let this = self.clone();
        paginate(params.after.clone(), move |after| {
            let (this, params) = (this.clone(), ListReceivedEmailsParams { after, ..params.clone() });
            async move { this.list(&params).await }
        })
    }

    /// A received email with its parsed body, headers and attachment metadata. `GET /received-emails/{id}`
    pub async fn get(&self, id: &str) -> Result<Response<ReceivedEmailDetail>> {
        self.call(Spec::get(format!("/received-emails/{}", seg(id)?))).await
    }
}

/// Attached files. From [`ReceivedEmails::attachments`].
#[derive(Debug, Clone)]
pub struct ReceivedEmailAttachments {
    emails: ReceivedEmails,
}

impl ReceivedEmailAttachments {
    /// The same resource with these options for every call made through it.
    #[must_use]
    pub fn with_options(self, options: RequestOptions) -> Self {
        Self { emails: self.emails.with_options(options) }
    }

    /// Raw file bytes, buffered in memory. `GET /received-emails/{id}/attachments/{attachment_id}`
    pub async fn download(&self, id: &str, attachment_id: &str) -> Result<Response<Vec<u8>>> {
        let spec = Spec::get(format!("/received-emails/{}/attachments/{}", seg(id)?, seg(attachment_id)?));
        self.emails.client.download(spec, &self.emails.options).await
    }
}
