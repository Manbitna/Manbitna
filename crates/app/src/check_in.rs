//! Self check-in keys and MACs (feature 020; research R1). The bytes that are hashed and the text of a
//! code are `domain::attendance::check_in`'s; only the secret is handled here.

use domain::attendance::check_in::{Code, CodeKind, MAC_BYTES, mac_input, phone_key_input, print_key_input};
use uuid::Uuid;

use crate::code::hmac_sha256;

/// The key one teacher's phone holds for one session. It is sent with the register and never stored.
pub fn phone_key(secret: &str, school: Uuid, session: Uuid, teacher: Uuid) -> [u8; 32] {
    hmac_sha256(secret.as_bytes(), &phone_key_input(school, session, teacher))
}

/// The key of a session's printed code. It never leaves the server.
pub fn print_key(secret: &str, school: Uuid, session: Uuid) -> [u8; 32] {
    hmac_sha256(secret.as_bytes(), &print_key_input(school, session))
}

pub fn mac(key: &[u8; 32], kind: CodeKind, session: Uuid, step: Option<i64>) -> [u8; MAC_BYTES] {
    let full = hmac_sha256(key, &mac_input(kind, session, step));
    std::array::from_fn(|i| full[i])
}

/// Whether the code was made for this school with this secret. Always false without a secret.
pub fn is_authentic(secret: &str, school: Uuid, code: &Code) -> bool {
    if secret.is_empty() {
        return false;
    }
    let key = match (code.kind, code.teacher) {
        (CodeKind::Phone, Some(teacher)) => phone_key(secret, school, code.session, teacher),
        (CodeKind::Print, None) => print_key(secret, school, code.session),
        _ => return false,
    };
    let expected = mac(&key, code.kind, code.session, code.step);
    // Compared without an early exit.
    expected.iter().zip(code.mac).fold(0, |acc, (a, b)| acc | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use domain::attendance::check_in::parse_code;

    use super::*;

    #[test]
    fn the_shared_vectors_are_authentic_for_their_school_only() {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../../domain/tests/fixtures/check_in_vectors.json")).unwrap();
        let id = |k: &str| v[k].as_str().unwrap().parse::<Uuid>().unwrap();
        let (secret, school, session, teacher) = (v["secret_utf8"].as_str().unwrap(), id("school"), id("session"), id("teacher"));
        let key = base64::engine::general_purpose::STANDARD.encode(phone_key(secret, school, session, teacher));
        assert_eq!(key, v["phone_key_b64"].as_str().unwrap());
        assert_ne!(phone_key(secret, school, session, teacher), phone_key(secret, school, session, school));
        assert_ne!(print_key(secret, school, session)[..], phone_key(secret, school, session, teacher)[..]);

        let texts = [&v["phone"][0]["code"], &v["phone"][1]["code"], &v["print"]["code"]];
        for text in texts {
            let code = parse_code(text.as_str().unwrap()).unwrap();
            assert!(is_authentic(secret, school, &code));
            assert!(!is_authentic(secret, teacher, &code), "another school");
            assert!(!is_authentic("", school, &code), "no secret");
            let mut forged = code;
            forged.mac[0] ^= 1;
            assert!(!is_authentic(secret, school, &forged));
        }
    }
}
