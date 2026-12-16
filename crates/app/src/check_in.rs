//! Signed student attendance cards (020 FR-002).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use uuid::Uuid;

const PREFIX: &str = "mbc1:";

pub fn card_qr(code: &str) -> Result<qrcodegen::QrCode, qrcodegen::DataTooLong> {
    qrcodegen::QrCode::encode_text(code, qrcodegen::QrCodeEcc::Medium)
}

pub fn card_code(secret: &str, school: Uuid, student: Uuid) -> String {
    let mut payload = [0; 32];
    payload[..16].copy_from_slice(student.as_bytes());
    payload[16..].copy_from_slice(&card_mac(secret, school, student)[..16]);
    format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(payload))
}

pub fn card_student(secret: &str, school: Uuid, code: &str) -> Option<Uuid> {
    if secret.is_empty() || code.len() != PREFIX.len() + 43 {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(code.strip_prefix(PREFIX)?).ok()?;
    let student = Uuid::from_slice(bytes.get(..16)?).ok()?;
    let expected = card_mac(secret, school, student);
    let valid = expected[..16]
        .iter()
        .zip(bytes.get(16..32)?)
        .fold(0, |diff, (a, b)| diff | (a ^ b))
        == 0;
    valid.then_some(student)
}

fn card_mac(secret: &str, school: Uuid, student: Uuid) -> [u8; 32] {
    let mut message = *b"manbitna:attendance-card:v1:................................";
    let offset = message.len() - 32;
    message[offset..offset + 16].copy_from_slice(school.as_bytes());
    message[offset + 16..].copy_from_slice(student.as_bytes());
    crate::code::hmac_sha256(secret.as_bytes(), &message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_round_trip_only_in_the_issuing_school() {
        let school = Uuid::from_u128(1);
        let student = Uuid::from_u128(2);
        let code = card_code("fictional", school, student);
        assert_eq!(card_student("fictional", school, &code), Some(student));
        assert_eq!(card_student("fictional", student, &code), None);
        assert_eq!(card_student("", school, &code), None);
        assert_eq!(card_student("other secret", school, &code), None);
        assert_eq!(card_student("fictional", school, "mb1:legacy"), None);
    }
}
