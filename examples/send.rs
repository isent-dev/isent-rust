//! Send an email, then read it back.
//!
//! ```sh
//! ISENT_API_KEY=is_test_... cargo run --example send -- you@example.com
//! ```

use isent::{Attachment, Client, Error, SendEmailRequest, Tag};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let to = std::env::args().nth(1).unwrap_or_else(|| "amira@example.com".into());
    let client = Client::from_env()?;

    let email = SendEmailRequest::new("Acme <hello@mail.acme.com>", to, "Welcome to Acme")
        .html("<p>Thanks for signing up.</p>")
        .text("Thanks for signing up.")
        .tags([Tag::new("category", "welcome")])
        .attachments([Attachment::from_bytes("welcome.txt", "Welcome!").with_content_type("text/plain")]);

    match client.emails().send(&email).await {
        Ok(sent) => {
            println!("sent {} (replayed: {})", sent.id, sent.idempotent_replayed());
            let detail = client.emails().get(&sent.id).await?;
            println!("status: {}", detail.status);
        }
        Err(Error::Api { name, message, status_code, .. }) => {
            eprintln!("the API said {name} ({status_code}): {message}")
        }
        Err(other) => return Err(other),
    }
    Ok(())
}
