//! Staff alerts (037 T052; Foundation 038–040, 2026-12-20): pushes to staff that have no family
//! notice. The producer (038, 039, 040) has already applied its recipient rule; this checks only
//! that each recipient is an active staff membership of the school and that the event is a staff row
//! of the 037 inventory. The category and wording come from the event. Nothing reaches الرسائل.

use domain::notifications::Event;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::Refusal;

pub struct StaffAlertTarget<'a> {
    /// Route key the apps and the web resolve, owned by the feature: `presence_request` (038),
    /// `extra_session` (039), `behaviour_note` (040), `session` (038/003/059, a dated session/register),
    /// `session_cancellation` (038, teacher-cancelled session review for office),
    /// `pupil_absence` (059, the pupil), `student` (059 fallback for teachers when no session exists).
    pub route: &'a str,
    pub id: Uuid,
}

/// The staff rows of the 037 inventory; every other event goes through a notice.
pub const fn is_staff_event(event: Event) -> bool {
    matches!(
        event,
        Event::UrgentRequestEscalated
            | Event::PresenceAnswered
            | Event::NoteToDirection
            | Event::NoteAnsweredToAuthor
            | Event::ExtraSessionByTeacher
            | Event::ExtraSessionForTeacher
            | Event::SessionCancelledByTeacher
            | Event::SessionChangedByOffice
            | Event::PupilAbsenceReported
            | Event::PupilAbsenceChanged
            | Event::PupilAbsenceCancelled
    )
}

fn valid_route(route: &str) -> bool {
    let mut bytes = route.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && route.len() <= 63
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Inside the caller's transaction. The acting membership is dropped and duplicates collapse; a
/// recipient that is not an active staff membership of this school refuses the whole call. Returns
/// the ids of the alerts inserted, for `app::inbox::delivery::announce_staff` after commit.
pub async fn enqueue_staff_alert(
    req: &Request<'_>,
    recipients: &[Uuid],
    event: Event,
    target: StaffAlertTarget<'_>,
) -> Result<Vec<Uuid>, Refusal> {
    enqueue_in(&req.tx, Some(req.actor.membership_id), recipients, event, target).await
}

/// The same for an alert the system raises in a job (038 escalation from the queue or the tick):
/// no actor, so no recipient is dropped.
pub async fn enqueue_system_staff_alert(
    tx: &tokio_postgres::Transaction<'_>,
    recipients: &[Uuid],
    event: Event,
    target: StaffAlertTarget<'_>,
) -> Result<Vec<Uuid>, Refusal> {
    enqueue_in(tx, None, recipients, event, target).await
}

async fn enqueue_in(
    tx: &tokio_postgres::Transaction<'_>,
    actor: Option<Uuid>,
    recipients: &[Uuid],
    event: Event,
    target: StaffAlertTarget<'_>,
) -> Result<Vec<Uuid>, Refusal> {
    if !is_staff_event(event) || !valid_route(target.route) {
        return Err(Refusal::Invalid);
    }
    let mut ids: Vec<Uuid> = recipients
        .iter()
        .copied()
        .filter(|id| Some(*id) != actor)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = tx
        .query_typed(
            "WITH ctx AS (
                SELECT s.id AS school_id, (now() AT TIME ZONE s.timezone)::date AS school_day
                FROM schools s WHERE s.id = app.current_school_id()
            ), staff AS MATERIALIZED (
                SELECT m.id, app.uuid_v7() AS alert_id FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                WHERE m.id = ANY ($1) AND m.status = 'active'
                  AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
            ), complete AS (
                SELECT (SELECT count(*) FROM staff) = cardinality($1) AS ok
            ), written AS (
                -- No RETURNING: the rows are for other people, whom the recipient-only read policy hides.
                INSERT INTO staff_alerts (id, school_id, membership_id, event, category, route, target_id, actor_id)
                SELECT staff.alert_id, app.current_school_id(), staff.id, $2, $3, $4, $5, $6
                FROM staff, complete WHERE complete.ok
            ) SELECT ARRAY(SELECT alert_id FROM staff, complete WHERE complete.ok ORDER BY alert_id),
                     (SELECT count(*) FROM staff)",
            &[
                (&ids, Type::UUID_ARRAY),
                (&event.code(), Type::TEXT),
                (&event.category().code(), Type::TEXT),
                (&target.route, Type::TEXT),
                (&target.id, Type::UUID),
                (&actor, Type::UUID),
            ],
        )
        .await?;
    let row = &rows[0];
    if row.get::<_, i64>(1) != ids.len() as i64 {
        return Err(Refusal::Forbidden);
    }
    Ok(row.get(0))
}

/// The route and target of a staff alert addressed to the current membership (the push link).
/// Recipient ownership only: mobile target screens re-check access on load, allowing closed/called
/// requests to stay viewable while web redirects keep `linked_staff_web_alert`.
pub async fn linked_staff_alert(
    req: &Request<'_>,
    alert: Uuid,
) -> Result<Option<(String, Uuid)>, Refusal> {
    Ok(req
        .tx
        .query_typed(
            "SELECT route, target_id FROM staff_alerts
             WHERE school_id = app.current_school_id() AND id = $1 AND membership_id = app.current_membership_id()",
            &[(&alert, Type::UUID)],
        )
        .await?
        .first()
        .map(|r| (r.get(0), r.get(1))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_staff_rows_of_the_inventory_are_accepted() {
        let staff: Vec<Event> = Event::ALL.into_iter().filter(|e| is_staff_event(*e)).collect();
        assert_eq!(
            staff,
            vec![
                Event::UrgentRequestEscalated,
                Event::PresenceAnswered,
                Event::NoteToDirection,
                Event::NoteAnsweredToAuthor,
                Event::ExtraSessionByTeacher,
                Event::ExtraSessionForTeacher,
                // 038 FR-058
                Event::SessionCancelledByTeacher,
                Event::SessionChangedByOffice,
                // 059 FR-011
                Event::PupilAbsenceReported,
                Event::PupilAbsenceChanged,
                Event::PupilAbsenceCancelled,
            ]
        );
        assert!(valid_route("presence_request") && !valid_route("") && !valid_route("Bad route"));
    }
}

/// Browser locators re-check live source access in addition to recipient ownership.
pub async fn linked_staff_web_alert(req: &Request<'_>, alert: Uuid) -> Result<Option<(String, Uuid)>, Refusal> {
    let rows = req.tx.query_typed(
        "SELECT route, target_id FROM staff_alerts WHERE school_id = app.current_school_id()
          AND id = $1 AND membership_id = app.current_membership_id() AND app.staff_web_alert_allowed(id)",
        &[(&alert, Type::UUID)],
    ).await?;
    Ok(rows.first().map(|row| (row.get(0), row.get(1))))
}
