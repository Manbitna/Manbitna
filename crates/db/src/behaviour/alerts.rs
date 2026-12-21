//! Staff pushes of a note (FR-035): the direction when a note is addressed to it, and the note's
//! author when the direction acknowledges or writes in the staff thread; the author's answer goes to
//! the directors. Never the actor. The carrier is the foundation's staff alerts (migration 0092,
//! `crate::staff_alerts`); the periodic sweep delivers enqueued alerts, so callers need not announce.

use tokio_postgres::types::Type;
use uuid::Uuid;

use domain::notifications::Event;

use super::{NoteRow, Refusal};
use crate::context::Request;

/// The route key the apps and the web resolve to the note (the same as the attention cards').
pub const ROUTE: &str = "behaviour_note";

/// Current directors of the school, the actor left out (FR-019, FR-035).
pub async fn directors(req: &Request<'_>) -> Result<Vec<Uuid>, Refusal> {
    Ok(req
        .tx
        .query_typed(
            "SELECT m.id FROM memberships m
             WHERE m.school_id = app.current_school_id() AND m.role = 'director' AND m.status = 'active'
               AND m.starts_on <= $1 AND (m.ends_on IS NULL OR $1 < m.ends_on) AND m.id <> app.current_membership_id()
             ORDER BY m.id",
            &[(&req.actor.school.today, Type::DATE)],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect())
}

/// The note's author while she still teaches or covers the pupil (or is a director), never the actor.
pub async fn author(req: &Request<'_>, row: &NoteRow) -> Result<Vec<Uuid>, Refusal> {
    if row.author_membership_id == req.actor.membership_id {
        return Ok(Vec::new());
    }
    let reaching: bool = req
        .tx
        .query_typed(
            "SELECT EXISTS (SELECT FROM memberships m WHERE m.school_id = app.current_school_id() AND m.id = $1
                 AND m.status = 'active' AND (m.role = 'director'
                     OR $2 IN (SELECT app.student_ids_in_reach($1, $3))))",
            &[(&row.author_membership_id, Type::UUID), (&row.pupil.id, Type::UUID), (&req.actor.school.today, Type::DATE)],
        )
        .await?[0]
        .get(0);
    Ok(if reaching { vec![row.author_membership_id] } else { Vec::new() })
}

/// Enqueues one staff alert per recipient for the note through the foundation's carrier (037 T052).
/// Returns the alert ids; the periodic sweep delivers them if the caller does not announce them.
pub async fn enqueue(req: &Request<'_>, recipients: &[Uuid], event: Event, note: Uuid) -> Result<Vec<Uuid>, Refusal> {
    Ok(crate::staff_alerts::enqueue_staff_alert(req, recipients, event, crate::staff_alerts::StaffAlertTarget { route: ROUTE, id: note })
        .await?)
}

/// FR-035, 037 FR-019: a guardian acknowledged or replied on a behaviour-note item (its 005 notice, or
/// the private thread under it). Alerts the note's author while she still teaches or covers the pupil,
/// never the actor. Anything else (another item type, an ordinary notice, a staff caller) alerts
/// nobody. Returns the alert ids, for `announce_staff` after the commit.
pub async fn family_answered(req: &Request<'_>, notice: Option<Uuid>, thread: Option<Uuid>) -> Result<Vec<Uuid>, Refusal> {
    if req.actor.role != domain::Role::Guardian {
        return Ok(Vec::new());
    }
    // The guardian reads the note's id through the family copy's check (`app.behaviour_note_for_item`),
    // and the author from the item's reply participant.
    let rows = req
        .tx
        .query_typed(
            "WITH item AS (
                 SELECT ci.notice_id, ci.reply_to, ci.student_id FROM inbox_child_items ci
                 WHERE ci.school_id = app.current_school_id() AND ci.item_type = 'behaviour_note'
                   AND ci.notice_id = coalesce($1, (SELECT t.notice_id FROM inbox_threads t
                                                    WHERE t.school_id = app.current_school_id() AND t.id = $2))
             )
             SELECT (app.behaviour_note_for_item(item.notice_id)->>'note_id')::uuid, item.reply_to,
                    EXISTS (SELECT FROM memberships m WHERE m.school_id = app.current_school_id() AND m.id = item.reply_to
                              AND m.status = 'active' AND (m.role = 'director'
                                  OR item.student_id IN (SELECT app.student_ids_in_reach(item.reply_to, $3))))
             FROM item",
            &[(&notice, Type::UUID), (&thread, Type::UUID), (&req.actor.school.today, Type::DATE)],
        )
        .await?;
    let Some(row) = rows.first() else { return Ok(Vec::new()) };
    let (note, author, reaching): (Option<Uuid>, Option<Uuid>, bool) = (row.get(0), row.get(1), row.get(2));
    match (note, author, reaching) {
        (Some(note), Some(author), true) => enqueue(req, &[author], Event::NoteAnsweredToAuthor, note).await,
        _ => Ok(Vec::new()),
    }
}
