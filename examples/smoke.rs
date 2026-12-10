//! The live smoke test: send one email with an `is_test_` key and read it back, with this SDK.
//!
//! ```sh
//! export ISENT_API_KEY=is_test_... ISENT_SMOKE_FROM="Smoke <smoke@your-verified-domain>"
//! cargo run --example smoke
//! ```
//!
//! Sends one email, replays the send with the same Idempotency-Key, then reads the email back. Exits non-zero on any
//! failure; skips (exit 0) when `ISENT_API_KEY` is not set. Only `is_test_` keys are accepted. `ISENT_BASE_URL`
//! points it at another API; with `ISENT_SMOKE_MOCK=1` (a mock such as Prism, which answers with example data) it
//! checks only that every call succeeds.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use isent::{Client, Error, ErrorName, RequestOptions, SendEmailRequest, Tag};

fn fail(message: &str) -> ! {
    eprintln!("smoke: FAIL {message}");
    std::process::exit(1)
}

fn is_atext(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+/=?^_`{|}~-".contains(&b)
}

fn is_valid_domain(domain: &str) -> bool {
    !domain.is_empty()
        && domain.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn normalize_domain(domain: &str) -> Option<String> {
    let db = domain.as_bytes();
    if db.len() >= 3 && db[0] == b'[' && db[db.len() - 1] == b']' {
        let mut out = Vec::with_capacity(db.len() - 2);
        let mut i = 1;
        while i < db.len() - 1 {
            match db[i] {
                b'[' | b']' => return None,
                b'\\' => {
                    if i + 1 >= db.len() - 1 {
                        return None;
                    }
                    i += 1;
                    let esc = db[i];
                    if esc != b'\t' && !(0x20..=0x7e).contains(&esc) {
                        return None;
                    }
                    if matches!(esc, b' ' | b'\t' | b'[' | b']' | b'\\') {
                        out.push(b'\\');
                    }
                    out.push(esc);
                }
                b' ' | b'\t' => {}
                ch => {
                    if !(0x21..=0x7e).contains(&ch) {
                        return None;
                    }
                    out.push(ch);
                }
            }
            i += 1;
        }
        if out.is_empty() {
            return None;
        }
        let inner = String::from_utf8(out).ok()?;
        return Some(format!("[{inner}]"));
    }
    let labels: Vec<&str> = domain.split('.').map(|l| l.trim_matches(|c| c == ' ' || c == '\t')).collect();
    let compact = labels.join(".");
    (!labels.iter().any(|l| l.is_empty()) && is_valid_domain(&compact)).then_some(compact)
}

fn strip_mailbox_comments(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut depth = 0usize;
    let mut in_quotes = false;
    let mut in_literal = false;
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if depth > 0 {
            match ch {
                b'\\' => {
                    if i + 1 >= bytes.len() {
                        return None;
                    }
                    i += 1;
                }
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        out.push(b' ');
                    }
                }
                _ => {}
            }
        } else if in_quotes {
            out.push(ch);
            if ch == b'\\' {
                if i + 1 >= bytes.len() {
                    return None;
                }
                i += 1;
                out.push(bytes[i]);
            } else if ch == b'"' {
                in_quotes = false;
            }
        } else if in_literal {
            if ch == b'[' {
                return None;
            }
            out.push(ch);
            if ch == b'\\' {
                if i + 1 >= bytes.len() {
                    return None;
                }
                i += 1;
                out.push(bytes[i]);
            } else if ch == b']' {
                in_literal = false;
            }
        } else {
            match ch {
                b'(' => depth = 1,
                b')' | b']' => return None,
                b'"' => {
                    in_quotes = true;
                    out.push(ch);
                }
                b'[' => {
                    in_literal = true;
                    out.push(ch);
                }
                _ => out.push(ch),
            }
        }
        i += 1;
    }
    if depth != 0 || in_quotes || in_literal {
        return None;
    }
    let s = String::from_utf8(out).ok()?;
    Some(s.trim_matches(|c| c == ' ' || c == '\t').to_string())
}

fn unfold_mailbox_fws(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut escaped = false;
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if ch == b'\r' {
            if escaped
                || i + 2 >= bytes.len()
                || bytes[i + 1] != b'\n'
                || (bytes[i + 2] != b' ' && bytes[i + 2] != b'\t')
            {
                return None;
            }
            i += 2;
            continue;
        }
        if ch == b'\n' || (ch < 0x20 && ch != b'\t') || ch >= 0x7f {
            return None;
        }
        out.push(ch);
        escaped = !escaped && ch == b'\\';
        i += 1;
    }
    String::from_utf8(out).ok()
}

fn strip_obs_route(angle_inner: &str) -> Option<&str> {
    let bytes = angle_inner.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t' || bytes[i] == b',') {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'@' {
        return Some(angle_inner);
    }
    let mut in_quotes = false;
    let mut in_lit = false;
    let mut colon_idx = None;
    let mut j = i;
    while j < bytes.len() {
        let ch = bytes[j];
        if in_quotes {
            if ch == b'\\' {
                j += 1;
            } else if ch == b'"' {
                in_quotes = false;
            }
        } else if in_lit {
            if ch == b'\\' {
                j += 1;
            } else if ch == b']' {
                in_lit = false;
            }
        } else if ch == b'"' {
            in_quotes = true;
        } else if ch == b'[' {
            in_lit = true;
        } else if ch == b':' {
            colon_idx = Some(j);
            break;
        }
        j += 1;
    }
    let colon = colon_idx?;
    let route_body = &angle_inner[..colon];
    let rb = route_body.as_bytes();
    let mut hops = Vec::new();
    let mut start = 0;
    in_lit = false;
    let mut k = 0;
    while k < rb.len() {
        let ch = rb[k];
        if in_lit {
            if ch == b'\\' {
                k += 1;
            } else if ch == b']' {
                in_lit = false;
            }
        } else if ch == b'[' {
            in_lit = true;
        } else if ch == b',' {
            hops.push(&route_body[start..k]);
            start = k + 1;
        }
        k += 1;
    }
    if in_lit {
        return None;
    }
    hops.push(&route_body[start..]);
    let mut saw_hop = false;
    for raw_hop in hops {
        let hop = raw_hop.trim_matches(|c| c == ' ' || c == '\t');
        if hop.is_empty() {
            continue;
        }
        let dom = hop.strip_prefix('@')?.trim_matches(|c| c == ' ' || c == '\t');
        normalize_domain(dom)?;
        saw_hop = true;
    }
    saw_hop.then_some(&angle_inner[colon + 1..])
}

pub fn extract_mailbox(raw: &str) -> Option<String> {
    let unfolded = unfold_mailbox_fws(raw)?;
    let cleaned = strip_mailbox_comments(&unfolded)?;
    let trimmed = cleaned.as_str();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut in_quotes = false;
    let mut in_literal = false;
    let mut opens = Vec::new();
    let mut closes = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if in_quotes {
            if ch == b'\\' {
                i += 2;
                continue;
            } else if ch == b'"' {
                in_quotes = false;
            }
            i += 1;
            continue;
        }
        if in_literal {
            if ch == b'\\' {
                i += 2;
                continue;
            } else if ch == b']' {
                in_literal = false;
            }
            i += 1;
            continue;
        }
        match ch {
            b'"' => in_quotes = true,
            b'[' => in_literal = true,
            b';' => return None,
            b',' if opens.len() <= closes.len() => return None,
            b'<' => opens.push(i),
            b'>' => closes.push(i),
            _ => {}
        }
        i += 1;
    }
    let addr_spec = if opens.len() == 1 && closes.len() == 1 && closes[0] == bytes.len() - 1 && opens[0] + 1 < closes[0]
    {
        let display = trimmed[..opens[0]].trim_matches(|c| c == ' ' || c == '\t').as_bytes();
        if !display.is_empty() {
            let (mut j, mut q, mut saw_word) = (0, false, false);
            while j < display.len() {
                let ch = display[j];
                if q {
                    if ch == b'\\' {
                        j += 1;
                    } else if ch == b'"' {
                        q = false;
                    }
                } else if ch == b'"' {
                    q = true;
                    saw_word = true;
                } else if is_atext(ch) {
                    saw_word = true;
                } else if ch == b'.' {
                    if !saw_word {
                        return None;
                    }
                } else if ch != b' ' && ch != b'\t' {
                    return None;
                }
                j += 1;
            }
            if !saw_word {
                return None;
            }
        }
        strip_obs_route(&trimmed[opens[0] + 1..closes[0]])?
    } else if opens.is_empty() && closes.is_empty() {
        trimmed
    } else {
        return None;
    };
    let ab = addr_spec.as_bytes();
    let mut ats = Vec::new();
    let (mut j, mut q, mut lit) = (0, false, false);
    while j < ab.len() {
        let ch = ab[j];
        if q {
            if ch == b'\\' {
                j += 1;
            } else if ch == b'"' {
                q = false;
            }
        } else if lit {
            if ch == b'\\' {
                j += 1;
            } else if ch == b']' {
                lit = false;
            }
        } else if ch == b'"' {
            q = true;
        } else if ch == b'[' {
            lit = true;
        } else if ch == b',' || ch == b';' {
            return None;
        } else if ch == b'@' {
            ats.push(j);
        }
        j += 1;
    }
    if ats.len() != 1 {
        return None;
    }
    let local = addr_spec[..ats[0]].trim_matches(|c| c == ' ' || c == '\t');
    let domain = addr_spec[ats[0] + 1..].trim_matches(|c| c == ' ' || c == '\t');
    if local.is_empty() || domain.is_empty() {
        return None;
    }
    let domain_val = normalize_domain(domain)?;
    let local_val = normalize_local_part(local)?;
    Some(format!("{}@{}", local_val.to_ascii_lowercase(), domain_val.to_ascii_lowercase()))
}

fn normalize_local_part(local: &str) -> Option<String> {
    let lb = local.as_bytes();
    let mut raw_words = Vec::new();
    let mut in_quotes = false;
    let mut seg_start = 0usize;
    let mut i = 0usize;
    while i < lb.len() {
        let ch = lb[i];
        if in_quotes {
            if ch == b'\\' {
                if i + 1 >= lb.len() {
                    return None;
                }
                i += 1;
            } else if ch == b'"' {
                in_quotes = false;
            }
        } else if ch == b'"' {
            in_quotes = true;
        } else if ch == b'.' {
            raw_words.push(&local[seg_start..i]);
            seg_start = i + 1;
        }
        i += 1;
    }
    if in_quotes {
        return None;
    }
    raw_words.push(&local[seg_start..]);
    let mut words = Vec::with_capacity(raw_words.len());
    for raw_word in raw_words {
        let word = raw_word.trim_matches(|c| c == ' ' || c == '\t');
        if word.is_empty() {
            return None;
        }
        if word.len() >= 2 && word.starts_with('"') && word.ends_with('"') {
            let wb = word.as_bytes();
            let mut out = Vec::with_capacity(wb.len() - 2);
            let mut k = 1usize;
            while k < wb.len() - 1 {
                if wb[k] == b'"' {
                    return None;
                }
                if wb[k] == b'\\' {
                    if k + 1 >= wb.len() - 1 {
                        return None;
                    }
                    k += 1;
                }
                out.push(wb[k]);
                k += 1;
            }
            words.push(String::from_utf8(out).ok()?);
        } else if word.bytes().all(is_atext) {
            words.push(word.to_string());
        } else {
            return None;
        }
    }
    Some(words.join("."))
}

pub fn has_expected_recipient(recipients: &[String], to: &str) -> bool {
    let Some(expected_mailbox) = extract_mailbox(to) else {
        return false;
    };
    if recipients.is_empty() {
        return false;
    }
    let mut matched = false;
    for address in recipients {
        let Some(parsed) = extract_mailbox(address) else {
            return false;
        };
        if parsed == expected_mailbox {
            matched = true;
        }
    }
    matched
}

fn main() {
    std::panic::set_hook(Box::new(|_| {
        eprintln!("smoke: FAIL smoke API call failed.");
        std::process::exit(1);
    }));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|_| fail("could not start tokio runtime."));
    runtime.block_on(run());
}

async fn run() {
    let key = std::env::var("ISENT_API_KEY").unwrap_or_default();
    if key.is_empty() {
        println!("smoke: ISENT_API_KEY is not set; skipping the live smoke test.");
        return;
    }
    if !key.starts_with("is_test_") {
        fail("ISENT_API_KEY must be an is_test_ key; the smoke test never uses live keys.");
    }
    let from = std::env::var("ISENT_SMOKE_FROM").unwrap_or_default();
    if from.is_empty() {
        fail("ISENT_SMOKE_FROM is not set: a sender on a verified domain, e.g. Smoke <smoke@mail.example.com>.");
    }
    let to = std::env::var("ISENT_SMOKE_TO").ok().filter(|to| !to.is_empty()).unwrap_or_else(|| from.clone());
    let mock = std::env::var("ISENT_SMOKE_MOCK").is_ok_and(|v| v == "1");

    let client = Client::new(key).unwrap_or_else(|_| fail("Client::new failed."));
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let subject = format!("isent SDK smoke {stamp}");
    let email = SendEmailRequest::new(from, to.clone(), subject.clone())
        .text(format!("Sent by the isent Rust SDK smoke test at {stamp}."))
        .tags([Tag::new("source", "sdk-smoke")]);
    let emails = client.emails().with_options(RequestOptions::new().idempotency_key(format!("smoke-rust-{stamp}")));

    let sent = emails.send(&email).await.unwrap_or_else(|_| fail("emails.send failed."));
    if sent.id.is_empty() {
        fail("emails.send returned no id.");
    }
    println!("smoke: sent email");

    let replay = emails.send(&email).await.unwrap_or_else(|_| fail("the replay failed."));
    if !mock {
        if replay.id != sent.id {
            fail("the replay returned a different email id.");
        }
        if !replay.idempotent_replayed() {
            fail("the replay did not answer idempotent-replayed: true.");
        }
    }
    println!("smoke: replay returned the same email");

    let mut attempt = 0;
    let detail = loop {
        match client.emails().get(&sent.id).await {
            Err(Error::Api { name: ErrorName::NotFound, .. }) if attempt < 9 => {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            result => break result.unwrap_or_else(|_| fail("emails.get failed.")),
        }
    };
    if !mock {
        if detail.id != sent.id {
            fail("emails.get returned a different email id.");
        }
        if detail.subject != subject {
            fail("emails.get returned a different subject.");
        }
        if !has_expected_recipient(&detail.to, &to) {
            fail("emails.get did not include the expected recipient.");
        }
    }
    println!("smoke: read back email");
    println!("smoke: ok");
}
