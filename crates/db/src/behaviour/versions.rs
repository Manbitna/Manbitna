//! Corrections and withdrawals (FR-027 to FR-030). A correction is a new version with a reason and,
//! for a note with the family, a 005 significant correction asking for a fresh acknowledgement. A
//! withdrawal is a final event that closes the 005 item; it sends no push.

use tokio_postgres::types::Type;
use uuid::Uuid;

use domain::behaviour::{Kind, REASON_MAX, check_content, required_text};

use super::{AUDIT_REASON, Refusal, audit, author_may_change, note};
use crate::context::Request;

pub struct Correction<'a> {
    pub expected_version: i16,
    pub kind: Kind,
    pub motives: &'a [String],
    pub body: Option<&'a str>,
    pub reason: &'a str,
    /// Idempotency key of the 005 correction.
    pub key: Uuid,
    /// The neutral first line of the family copy (unchanged; the note itself is not in it).
    pub item_body: &'a str,
}

/// The author corrects her note while the window is open (FR-027). Returns the 005 alert intent of
/// the correction, if the note is with the family.
pub async fn correct(req: &Request<'_>, id: Uuid, c: &Correction<'_>) -> Result<Option<Uuid>, Refusal> {
    let row = note(req, id).await?;
    if row.author_membership_id != req.actor.membership_id {
        return Err(Refusal::Forbidden);
    }
    if row.withdrawn {
        return Err(Refusal::Withdrawn);
    }
    if !author_may_change(req, &row).await? {
        return Err(Refusal::WindowClosed);
    }
    if row.version != c.expected_version {
        return Err(Refusal::Stale);
    }
    let reason = required_text(Some(c.reason), REASON_MAX).ok_or(Refusal::Invalid("reason"))?;
    let (motives, body) = check_content(c.kind, c.motives, c.body).map_err(super::send::content_error)?;
    let next = c.expected_version + 1;
    let written = req
        .tx
        .execute_typed(
            "INSERT INTO behaviour_note_versions (school_id, note_id, version, kind, motives, body, reason, actor_membership_id)
             VALUES (app.current_school_id(), $1, $2, $3::text::behaviour_kind, $4, $5, $6, app.current_membership_id())
             ON CONFLICT DO NOTHING",
            &[
                (&id, Type::UUID),
                (&next, Type::INT2),
                (&c.kind.code(), Type::TEXT),
                (&motives, Type::TEXT_ARRAY),
                (&body, Type::TEXT),
                (&reason, Type::TEXT),
            ],
        )
        .await?;
    if written == 0 {
        return Err(Refusal::Stale);
    }
    audit(req, "behaviour_note.corrected", id, row.pupil.id).await?;
    let Some(notice) = row.notice_id else { return Ok(None) };
    let sequence = latest_sequence(req, notice).await?;
    crate::inbox::change_notice(
        req,
        notice,
        sequence,
        c.key,
        AUDIT_REASON,
        crate::inbox::Change::Correct { title: None, body: c.item_body, significant: true, fresh_acknowledgement: true },
    )
    .await?;
    Ok(crate::inbox::dispatch::intent_for_revision(req, notice, sequence + 1).await?)
}

async fn latest_sequence(req: &Request<'_>, notice: Uuid) -> Result<i32, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT max(sequence) FROM inbox_notice_revisions WHERE school_id = app.current_school_id() AND notice_id = $1",
            &[(&notice, Type::UUID)],
        )
        .await?;
    rows.first().and_then(|r| r.get::<_, Option<i32>>(0)).ok_or(Refusal::Missing)
}

/// FR-029: the author within her window, or a director at any time. Final; closes the family's
/// item (the Home card leaves); no push.
pub async fn withdraw(req: &Request<'_>, id: Uuid, reason: &str) -> Result<(), Refusal> {
    let row = note(req, id).await?;
    if row.withdrawn {
        return Err(Refusal::Withdrawn);
    }
    let director = req.actor.role == domain::Role::Director;
    if !director {
        if row.author_membership_id != req.actor.membership_id {
            return Err(Refusal::Forbidden);
        }
        if !author_may_change(req, &row).await? {
            return Err(Refusal::WindowClosed);
        }
    }
    let reason = required_text(Some(reason), REASON_MAX).ok_or(Refusal::Invalid("reason"))?;
    super::direction::event(req, &row, "withdrawn", (Some(&reason), None, None, None, None)).await?;
    if let Some(notice) = row.notice_id {
        match crate::inbox::close_child_item(req, notice).await {
            Ok(()) | Err(crate::inbox::Refusal::Missing) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
