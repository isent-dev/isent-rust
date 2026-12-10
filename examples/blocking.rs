//! The blocking client: no async runtime needed.
//!
//! ```sh
//! ISENT_API_KEY=is_test_... cargo run --example blocking --features blocking
//! ```

use isent::{ListEmailsParams, SendEmailRequest};

fn main() -> isent::Result<()> {
    let client = isent::blocking::Client::from_env()?;
    let email = SendEmailRequest::new("Acme <hello@mail.acme.com>", "amira@example.com", "Hi").text("Hello!");
    let sent = client.emails().send(&email)?;
    println!("sent {}", sent.id);

    for email in client.emails().iterate(ListEmailsParams::default().limit(100)).take(10) {
        let email = email?;
        println!("{} {}", email.id, email.subject);
    }
    Ok(())
}
