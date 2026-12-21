//! "Seen" («اطّلعت») per member of the direction (FR-021; research R6). Insert-only: a teacher's edit or
//! cancel moves the session's `review_reset_at`, and older marks stop counting. The role (director or
//! administrator) is checked by the caller, as every role rule.

use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use domain::extra_sessions::Channel;

use super::{Outcome, Refusal, actions, events};
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// Marks one session seen for the actor. A session that is already seen, or that the office added,
/// writes nothing.
pub async fn mark(req: &Request<'_>, channel: Channel, session_id: Uuid) -> Outcome<()> {
    if !super::is_office(req) {
        return Err(Refusal::NotReachable);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT x.added_by_role = 'teacher' AND NOT EXISTS (SELECT 1 FROM extra_session_seen sn WHERE sn.session_id = x.session_id \
                        AND sn.membership_id = $2 AND sn.seen_at >= x.review_reset_at) \
               FROM extra_sessions x WHERE x.session_id = $1",
            &[(&session_id, Type::UUID), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let unseen: bool = rows.first().ok_or(Refusal::NotFound)?.try_get(0)?;
    if unseen {
        record(req, channel, &[session_id]).await?;
    }
    Ok(())
}

/// Marks every session the actor has not seen. Returns how many.
pub async fn mark_all(req: &Request<'_>, channel: Channel) -> Outcome<usize> {
    if !super::is_office(req) {
        return Err(Refusal::NotReachable);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT x.session_id FROM extra_sessions x WHERE x.added_by_role = 'teacher' \
                AND NOT EXISTS (SELECT 1 FROM extra_session_seen sn WHERE sn.session_id = x.session_id \
                                  AND sn.membership_id = $1 AND sn.seen_at >= x.review_reset_at)",
            &[(&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.get(0)).collect();
    record(req, channel, &ids).await?;
    Ok(ids.len())
}

async fn record(req: &Request<'_>, channel: Channel, ids: &[Uuid]) -> Outcome<()> {
    if ids.is_empty() {
        return Ok(());
    }
    req.tx
        .execute_typed(
            "INSERT INTO extra_session_seen (school_id, session_id, membership_id) \
             SELECT (SELECT app.current_school_id()), id, $2 FROM unnest($1::uuid[]) AS id",
            &[(&ids, Type::UUID_ARRAY), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    for id in ids {
        events::insert(
            &req.tx,
            &events::NewEvent { session_id: *id, kind: "seen", actor: Some(req.actor.membership_id), channel, reason: None, before: None, after: None, change_id: None },
        )
        .await?;
        let event = AuditEvent::new(actions::SEEN, "session", *id).change("seen_by", json!(null), json!(req.actor.membership_id.to_string()));
        audit(&req.tx, req, req.request_id, &event).await?;
    }
    Ok(())
}
