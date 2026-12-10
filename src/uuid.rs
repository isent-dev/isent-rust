//! UUID v7 (RFC 9562) for idempotency keys, and the randomness the retry backoff uses.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};

/// Randomness for the retry jitter only: without OS randomness it falls back to the clock and a hash with
/// per-process random keys, which is fine for spreading retries but never used for a key.
fn jitter_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    if getrandom::fill(&mut bytes).is_err() {
        use std::hash::{BuildHasher, Hasher};
        let state = std::collections::hash_map::RandomState::new();
        for (i, chunk) in bytes.chunks_mut(8).enumerate() {
            let mut hasher = state.build_hasher();
            hasher.write_usize(i);
            hasher.write_u128(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos());
            let word = hasher.finish().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
    }
    bytes
}

/// A uniformly distributed number in `[0, 1)`.
pub(crate) fn random_unit() -> f64 {
    let n = u64::from_le_bytes(jitter_bytes::<8>()) >> 11;
    n as f64 / (1u64 << 53) as f64
}

/// A UUID v7: 48 bits of Unix milliseconds, then random bits from the OS's cryptographic source. Without one it
/// fails (nothing is sent): a guessable idempotency key could make another send replay this one.
pub(crate) fn v7() -> Result<String> {
    v7_with(getrandom::fill)
}

fn v7_with(fill: impl FnOnce(&mut [u8]) -> Result<(), getrandom::Error>) -> Result<String> {
    let mut random = [0u8; 10];
    fill(&mut random).map_err(|e| Error::Network {
        message: format!("No secure random source for the Idempotency-Key ({e}); the request was not sent."),
        source: None,
    })?;
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    Ok(v7_at(millis, random))
}

pub(crate) fn v7_at(millis: u64, random: [u8; 10]) -> String {
    let mut bytes = [0u8; 16];
    bytes[..6].copy_from_slice(&millis.to_be_bytes()[2..]);
    bytes[6..].copy_from_slice(&random);
    bytes[6] = 0x70 | (bytes[6] & 0x0f);
    bytes[8] = 0x80 | (bytes[8] & 0x3f);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let hex: String =
        bytes.iter().flat_map(|b| [HEX[usize::from(b >> 4)] as char, HEX[usize::from(b & 0xf)] as char]).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v7_layout() {
        let id = v7_at(0x0189_7a3b_c4d5, [0xff; 10]);
        assert_eq!(id, "01897a3b-c4d5-7fff-bfff-ffffffffffff");
        let id = v7().unwrap();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "7");
        assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"));
        assert_ne!(v7().unwrap(), v7().unwrap());
    }

    /// Without OS randomness there is no key, and no fallback to a guessable one.
    #[test]
    fn v7_fails_without_secure_randomness() {
        let error = v7_with(|_| Err(getrandom::Error::UNSUPPORTED)).unwrap_err();
        assert_eq!(error.name(), "network_error");
        assert!(error.to_string().contains("not sent"), "{error}");
    }

    #[test]
    fn unit_range() {
        for _ in 0..1000 {
            let x = random_unit();
            assert!((0.0..1.0).contains(&x));
        }
    }
}
