//! The square code on a sheet or form (059 research R3, R19): a link to the school's own address.
//! The payload is 35 bytes: type, id, layout or form, page, and a MAC over the school and all of them.
//! It holds no name, mark, date or group, and gives no access by itself (FR-013).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Sheet { id: Uuid, layout: u8, page: u8 },
    /// A behaviour slip (1) or a request (2) printed for a teacher.
    Form { staff: Uuid, form: u8 },
}

const SHEET: u8 = 1;
const FORM: u8 = 2;

fn mac(secret: &str, school: Uuid, head: &[u8]) -> [u8; 16] {
    let mut message = b"manbitna:paper:v1:".to_vec();
    message.extend_from_slice(school.as_bytes());
    message.extend_from_slice(head);
    let full = crate::code::hmac_sha256(secret.as_bytes(), &message);
    std::array::from_fn(|i| full[i])
}

pub fn payload(secret: &str, school: Uuid, target: Target) -> String {
    let (kind, id, a, b) = match target {
        Target::Sheet { id, layout, page } => (SHEET, id, layout, page),
        Target::Form { staff, form } => (FORM, staff, 0, form),
    };
    let mut bytes = vec![kind];
    bytes.extend_from_slice(id.as_bytes());
    bytes.extend([a, b]);
    let tag = mac(secret, school, &bytes);
    bytes.extend(tag);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn link(origin: &str, secret: &str, school: Uuid, target: Target) -> String {
    format!("{}/p/{}", origin.trim_end_matches('/'), payload(secret, school, target))
}

/// The payload of a scanned link, or of a payload given alone.
pub fn payload_of(scanned: &str) -> Option<&str> {
    let scanned = scanned.trim();
    let tail = match scanned.rsplit_once("/p/") {
        Some((_, tail)) => tail,
        None => scanned,
    };
    let tail = tail.split(['?', '#']).next().unwrap_or(tail);
    (tail.len() == 47).then_some(tail)
}

/// `None` for anything altered, or signed for another school.
pub fn read(secret: &str, school: Uuid, payload: &str) -> Option<Target> {
    if secret.is_empty() || payload.len() != 47 {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let (head, tag) = bytes.split_at_checked(19)?;
    let expected = mac(secret, school, head);
    if tag.len() != 16 || expected.iter().zip(tag).fold(0, |diff, (a, b)| diff | (a ^ b)) != 0 {
        return None;
    }
    let id = Uuid::from_slice(&head[1..17]).ok()?;
    match head[0] {
        SHEET => Some(Target::Sheet { id, layout: head[17], page: head[18] }),
        FORM => Some(Target::Form { staff: id, form: head[18] }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_reads_only_in_its_school_and_unaltered() {
        let (school, id) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let target = Target::Sheet { id, layout: 1, page: 2 };
        let link = link("https://nour.manbitna.com/", "fictional", school, target);
        let payload = payload_of(&link).expect("a link holds its payload");
        assert_eq!(payload.len(), 47);
        assert_eq!(read("fictional", school, payload), Some(target));
        assert_eq!(read("fictional", id, payload), None);
        assert_eq!(read("other", school, payload), None);
        let mut altered = payload.to_string();
        altered.replace_range(3..4, if &payload[3..4] == "A" { "B" } else { "A" });
        assert_eq!(read("fictional", school, &altered), None);
        assert_eq!(payload_of("mbc1:abc"), None);
    }
}
