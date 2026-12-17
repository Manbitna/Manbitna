//! Transport-agnostic live wake port, HMAC tag derivation, and signed cursor helpers
//! (031 contracts/live.md, FR-009–010).

use std::sync::Arc;

use domain::conversations::ChangeCursor;
use uuid::Uuid;

use crate::code::hmac_sha256;
use crate::http::BoxFuture;

pub const LIVE_SUBPROTOCOL: &str = "manbitna.live.v1";
pub const FRAME_READY: &str = r#"{"v":1,"type":"ready"}"#;
pub const FRAME_REFRESH: &str = r#"{"v":1,"type":"refresh"}"#;
/// Short renewable socket lease (15 minutes) checked before every wake.
pub const SOCKET_LEASE_MS: u64 = 15 * 60 * 1000;
/// Maximum membership tags per single immediate wake call.
pub const MAX_WAKE_TAGS: usize = 50;

pub trait LiveNotifier: Send + Sync {
    fn is_enabled(&self) -> bool;

    fn wake_memberships<'a>(
        &'a self,
        school_id: Uuid,
        membership_tags: &'a [String],
    ) -> BoxFuture<'a, ()>;

    fn invalidate_sessions<'a>(
        &'a self,
        school_id: Uuid,
        session_tags: &'a [String],
    ) -> BoxFuture<'a, ()>;
}

#[derive(Clone, Default)]
pub struct NoopLiveNotifier;

impl LiveNotifier for NoopLiveNotifier {
    fn is_enabled(&self) -> bool {
        false
    }

    fn wake_memberships<'a>(
        &'a self,
        _school_id: Uuid,
        _membership_tags: &'a [String],
    ) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }

    fn invalidate_sessions<'a>(
        &'a self,
        _school_id: Uuid,
        _session_tags: &'a [String],
    ) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }
}

#[derive(Clone)]
pub struct LiveHandle(pub Arc<dyn LiveNotifier>);

impl Default for LiveHandle {
    fn default() -> Self {
        Self(Arc::new(NoopLiveNotifier))
    }
}

impl LiveHandle {
    pub fn is_enabled(&self) -> bool {
        self.0.is_enabled()
    }

    pub async fn wake_members(
        &self,
        secret: &str,
        school_id: Uuid,
        membership_ids: &[Uuid],
    ) {
        if !self.0.is_enabled() || membership_ids.is_empty() {
            return;
        }
        let tags: Vec<String> = membership_ids
            .iter()
            .take(MAX_WAKE_TAGS)
            .map(|id| membership_tag(secret, school_id, *id))
            .collect();
        self.0.wake_memberships(school_id, &tags).await;
    }

    pub async fn invalidate_membership_sessions(
        &self,
        secret: &str,
        school_id: Uuid,
        membership_ids: &[Uuid],
    ) {
        if !self.0.is_enabled() || membership_ids.is_empty() {
            return;
        }
        let tags: Vec<String> = membership_ids
            .iter()
            .map(|id| membership_tag(secret, school_id, *id))
            .collect();
        self.0.invalidate_sessions(school_id, &tags).await;
    }
}

fn hex16(bytes: &[u8]) -> String {
    bytes.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

pub fn school_object_name(secret: &str, env: &str, school_id: Uuid) -> String {
    let msg = format!("school-live:v1:{env}:{school_id}");
    format!("sl-{}", hex16(&hmac_sha256(secret.as_bytes(), msg.as_bytes())))
}

pub fn membership_tag(secret: &str, school_id: Uuid, membership_id: Uuid) -> String {
    let msg = format!("m-tag:v1:{school_id}:{membership_id}");
    format!("m:{}", hex16(&hmac_sha256(secret.as_bytes(), msg.as_bytes())))
}

pub fn session_tag(secret: &str, school_id: Uuid, session_id: Uuid) -> String {
    let msg = format!("s-tag:v1:{school_id}:{session_id}");
    format!("s:{}", hex16(&hmac_sha256(secret.as_bytes(), msg.as_bytes())))
}

pub fn sign_cursor(secret: &str, cursor: &ChangeCursor) -> String {
    let mut msg = b"conv-cursor:v1:".to_vec();
    msg.extend_from_slice(&cursor.payload_bytes());
    let mac = hmac_sha256(secret.as_bytes(), &msg);
    let mac16: [u8; 16] = mac[..16].try_into().unwrap();
    cursor.encode(mac16)
}

pub fn verify_cursor(secret: &str, token: &str) -> Option<ChangeCursor> {
    let (cursor, provided) = ChangeCursor::decode(token)?;
    let mut msg = b"conv-cursor:v1:".to_vec();
    msg.extend_from_slice(&cursor.payload_bytes());
    let expected = hmac_sha256(secret.as_bytes(), &msg);
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= provided[i] ^ expected[i];
    }
    (diff == 0).then_some(cursor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Role;

    #[test]
    fn cursor_signature_rejects_tampering_and_wrong_secret() {
        let cursor = ChangeCursor {
            school_id: Uuid::from_u128(10),
            membership_id: Uuid::from_u128(20),
            conversation_id: Uuid::from_u128(30),
            role: Role::Director,
            access_generation: 2,
            change_pos: 42,
        };
        let tok = sign_cursor("pepper-a", &cursor);
        assert_eq!(verify_cursor("pepper-a", &tok), Some(cursor));
        assert_eq!(verify_cursor("pepper-b", &tok), None);
        let mut tampered = tok.clone();
        tampered.push('A');
        assert_eq!(verify_cursor("pepper-a", &tampered), None);
    }

    #[test]
    fn opaque_tags_are_school_scoped_and_never_contain_raw_uuids() {
        let s1 = Uuid::from_u128(1);
        let s2 = Uuid::from_u128(2);
        let m = Uuid::from_u128(3);
        let t1 = membership_tag("k", s1, m);
        let t2 = membership_tag("k", s2, m);
        assert_ne!(t1, t2);
        assert!(t1.starts_with("m:"));
        assert!(!t1.contains(&m.to_string()));
    }
}
