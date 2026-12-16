//! One-time sign-in codes on the application side (feature 001 T041, T043; research R4): making a
//! code, hashing it with the pepper, reading what a person typed, and the email address rules.
//!
//! The database never sees a code or the pepper: it stores
//! `HMAC-SHA256(pepper, email ‖ code)` and compares the value the application computes at
//! verification. The email is the lower-cased, trimmed address, so the same person typing it
//! differently gets the same hash.

use arabic::digits::fold_digits;
use domain::auth::CODE_LENGTH;
use sha2::{Digest, Sha256};

use crate::http::random_bytes;

/// A new six-digit code, uniformly random (no modulo bias).
pub fn generate_code() -> String {
    // The largest multiple of 10^6 below 2^32, so every value of the code is equally likely.
    const LIMIT: u32 = 4_294_000_000;
    loop {
        let n = u32::from_le_bytes(random_bytes::<4>());
        if n < LIMIT {
            return format!("{:0width$}", n % 1_000_000, width = CODE_LENGTH);
        }
    }
}

/// What a person typed in the code field: six digits, Arabic-Indic or Western, with spaces
/// ignored. `None` when it is not a code (the page says so without asking the database).
pub fn normalise_code(input: &str) -> Option<String> {
    let folded: String = fold_digits(input)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    (folded.len() == CODE_LENGTH && folded.chars().all(|c| c.is_ascii_digit())).then_some(folded)
}

/// The address as the database compares it: trimmed and lower-cased, and only if it looks like an
/// address (one `@`, something on each side, a dot in the domain, no spaces, at most 254 bytes).
/// Real validation is the delivery of the code.
pub fn normalise_email(input: &str) -> Option<String> {
    let email = input.trim().to_lowercase();
    let (local, domain) = email.split_once('@')?;
    let plausible = !local.is_empty()
        && email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.');
    plausible.then_some(email)
}

/// HMAC-SHA256 (RFC 2104) over the SHA-256 of `sha2`. Written out because the `hmac` crate of this
/// workspace's lock file is built for a newer `digest` than `sha2` 0.10.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    inner.update(message);
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// The value stored for a code: `HMAC-SHA256(pepper, email ‖ code)`. `email` must be normalised
/// ([`normalise_email`]) and `code` six ASCII digits ([`normalise_code`]).
pub fn code_hmac(pepper: &str, email: &str, code: &str) -> [u8; 32] {
    let mut message = Vec::with_capacity(email.len() + code.len());
    message.extend_from_slice(email.as_bytes());
    message.extend_from_slice(code.as_bytes());
    hmac_sha256(pepper.as_bytes(), &message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn hmac_matches_the_rfc_4231_vectors() {
        // Test case 1.
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        // Test case 2.
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // Test case 6: a key longer than the block size.
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn a_code_hash_depends_on_pepper_email_and_code() {
        let base = code_hmac("pepper", "a@example.test", "123456");
        assert_eq!(base, code_hmac("pepper", "a@example.test", "123456"));
        assert_ne!(base, code_hmac("other", "a@example.test", "123456"));
        assert_ne!(base, code_hmac("pepper", "b@example.test", "123456"));
        assert_ne!(base, code_hmac("pepper", "a@example.test", "123457"));
    }

    #[test]
    fn codes_have_six_digits() {
        for _ in 0..200 {
            let code = generate_code();
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|c| c.is_ascii_digit()), "{code}");
        }
        let distinct: std::collections::HashSet<String> =
            (0..50).map(|_| generate_code()).collect();
        assert!(distinct.len() > 40);
    }

    #[test]
    fn typed_codes_accept_arabic_indic_digits_and_spaces() {
        assert_eq!(normalise_code("123456").as_deref(), Some("123456"));
        assert_eq!(normalise_code("١٢٣٤٥٦").as_deref(), Some("123456"));
        assert_eq!(normalise_code("۱۲۳ ۴۵۶").as_deref(), Some("123456"));
        assert_eq!(normalise_code(" 123 456 ").as_deref(), Some("123456"));
        for bad in ["", "12345", "1234567", "12345a", "١٢٣٤٥", "12-34-56"] {
            assert_eq!(normalise_code(bad), None, "{bad}");
        }
    }

    #[test]
    fn addresses_are_trimmed_lower_cased_and_checked() {
        assert_eq!(
            normalise_email("  Amina@Example.TEST ").as_deref(),
            Some("amina@example.test")
        );
        for bad in [
            "",
            "amina",
            "@example.test",
            "amina@",
            "a@b",
            "a b@example.test",
            "a@@example.test",
            "a@example.",
        ] {
            assert_eq!(normalise_email(bad), None, "{bad}");
        }
        assert_eq!(
            normalise_email(&format!("a@{}.test", "x".repeat(260))),
            None
        );
    }
}
