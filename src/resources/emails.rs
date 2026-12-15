use crate::attachment::resolve_all;
use crate::error::Result;
use crate::http::{Spec, seg};
use crate::pagination::{Paginator, paginate};
use crate::response::Response;
use crate::types::{
    BatchEmailRequest, Email, EmailDetail, List, ListEmailsParams, SandboxEmail, SendBatchResponse, SendEmailRequest,
    SendEmailResponse, SimulateEmailRequest, UpdateEmailRequest,
};

resource! {
    /// Send emails and read them back. From [`Client::emails`](crate::Client::emails).
    Emails
}

impl Emails {
    /// Send one email now, or at `scheduled_at`. `POST /emails`
    ///
    /// Idempotent: an `Idempotency-Key` (UUID v7) is sent for you and reused by retries; set your own with
    /// [`RequestOptions::idempotency_key`](crate::RequestOptions::idempotency_key). URL attachments are downloaded
    /// first, within the call's timeout.
    pub async fn send(&self, email: &SendEmailRequest) -> Result<Response<SendEmailResponse>> {
        let spec = if email.attachments.iter().flatten().any(|a| a.is_pending()) {
            let mut email = email.clone();
            resolve_all(&self.client, self.timeout(), email.attachments.iter_mut().flatten()).await?;
            Spec::post("/emails").json(&email)?
        } else {
            Spec::post("/emails").json(email)?
        };
        self.call(spec.idempotent()).await
    }

    /// Preview an email and simulate one webhook event without sending. Requires an unrestricted test-mode key.
    /// `POST /sandbox/emails`
    pub async fn simulate(&self, params: &SimulateEmailRequest) -> Result<Response<SandboxEmail>> {
        self.call(Spec::post("/sandbox/emails").json(params)?).await
    }

    /// Send 1 to 100 emails in one request, validated together. A batch takes no attachments and no scheduling
    /// ([`BatchEmailRequest`] has neither): send those emails with [`Emails::send`]. Idempotent, like
    /// [`Emails::send`]. `POST /emails/batch`
    pub async fn batch(&self, emails: &[BatchEmailRequest]) -> Result<Response<SendBatchResponse>> {
        self.call(Spec::post("/emails/batch").json(emails)?.idempotent()).await
    }

    /// One page of sent emails, newest first, without bodies. `GET /emails`
    pub async fn list(&self, params: &ListEmailsParams) -> Result<Response<List<Email>>> {
        self.call(Spec::get("/emails").query(params.query())).await
    }

    /// Every sent email from `params.after` on, fetching pages as you go.
    pub fn iterate(&self, params: ListEmailsParams) -> Paginator<Email> {
        let this = self.clone();
        paginate(params.after.clone(), move |after| {
            let (this, params) = (this.clone(), ListEmailsParams { after, ..params.clone() });
            async move { this.list(&params).await }
        })
    }

    /// An email with its body and delivery events. `GET /emails/{id}`
    pub async fn get(&self, id: &str) -> Result<Response<EmailDetail>> {
        self.call(Spec::get(format!("/emails/{}", seg(id)?))).await
    }

    /// Reschedule a scheduled email. `PATCH /emails/{id}`
    pub async fn update(&self, id: &str, params: &UpdateEmailRequest) -> Result<Response<Email>> {
        self.call(Spec::patch(format!("/emails/{}", seg(id)?)).json(params)?).await
    }

    /// Cancel a scheduled email. `POST /emails/{id}/cancel`
    pub async fn cancel(&self, id: &str) -> Result<Response<Email>> {
        self.call(Spec::post(format!("/emails/{}/cancel", seg(id)?))).await
    }

    fn timeout(&self) -> std::time::Duration {
        self.options.timeout.unwrap_or(self.client.inner.timeout)
    }
}
