//! Password record format and comparison helpers.
//!
//! The expensive part (PBKDF2) is done by the platform's Web Crypto in the
//! Worker, so this module only handles the stored string format and
//! constant-time comparison. A stored hash looks like:
//!
//! ```text
//! pbkdf2-sha256$100000$<salt hex>$<derived key hex>
//! ```
//!
//! The iteration count is stored per record so it can be raised later and old
//! hashes still verify. Cloudflare Workers caps PBKDF2 at 100,000 iterations.

pub const ALGORITHM: &str = "pbkdf2-sha256";
pub const ITERATIONS: u32 = 100_000;
pub const SALT_LEN: usize = 16;
pub const KEY_LEN: usize = 32;
pub const SESSION_TOKEN_LEN: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordRecord {
    pub iterations: u32,
    pub salt: Vec<u8>,
    pub key: Vec<u8>,
}

impl PasswordRecord {
    pub fn encode(&self) -> String {
        format!("{ALGORITHM}${}${}${}", self.iterations, hex_encode(&self.salt), hex_encode(&self.key))
    }

    /// Returns `None` for anything malformed, including the seed placeholder.
    pub fn parse(stored: &str) -> Option<Self> {
        let mut parts = stored.split('$');
        if parts.next()? != ALGORITHM {
            return None;
        }
        let iterations: u32 = parts.next()?.parse().ok()?;
        let salt = hex_decode(parts.next()?)?;
        let key = hex_decode(parts.next()?)?;
        if parts.next().is_some() || iterations == 0 || salt.is_empty() || key.is_empty() {
            return None;
        }
        Some(Self { iterations, salt, key })
    }
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    s.as_bytes()
        .chunks(2)
        .map(|pair| {
            let hi = (pair[0] as char).to_digit(16)?;
            let lo = (pair[1] as char).to_digit(16)?;
            Some((hi * 16 + lo) as u8)
        })
        .collect()
}

/// Compares without exiting early on the first differing byte.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_round_trip() {
        let rec = PasswordRecord { iterations: 100_000, salt: vec![1, 2, 3, 255], key: vec![9; 32] };
        assert_eq!(PasswordRecord::parse(&rec.encode()), Some(rec));
    }

    #[test]
    fn rejects_malformed_records() {
        for bad in [
            "",
            "PLACEHOLDER-NOT-A-REAL-HASH",
            "bcrypt$10$aa$bb",
            "pbkdf2-sha256$0$aa$bb",
            "pbkdf2-sha256$abc$aa$bb",
            "pbkdf2-sha256$100000$zz$bb",
            "pbkdf2-sha256$100000$aa",
            "pbkdf2-sha256$100000$aa$bb$extra",
            "pbkdf2-sha256$100000$a$bb",
        ] {
            assert_eq!(PasswordRecord::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn hex_round_trip() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(hex_decode(&hex_encode(&bytes)), Some(bytes));
        assert_eq!(hex_decode("ABcd"), Some(vec![0xab, 0xcd]));
        assert_eq!(hex_decode("é"), None);
    }

    #[test]
    fn constant_time_eq_behaves_like_eq() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert!(constant_time_eq(b"", b""));
    }
}
