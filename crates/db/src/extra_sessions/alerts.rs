//! The staff pushes of an extra session (FR-034; 037 FR-022), through the foundation's staff alert carrier
//! (`crate::staff_alerts`), in the change's own transaction:
//!
//! - a teacher adds, edits or cancels: the current director and administrators (`ExtraSessionByTeacher`);
//! - the direction adds, changes or cancels a session someone teaches: that teacher, while she is still
//!   assigned to the group on the session's date (`ExtraSessionForTeacher`).
//!
//! The actor is never pushed (the carrier drops them). The target is route `extra_session`, the session id:
//! the direction's apps open the session's sheet, a teacher's the dated session page. The handler announces
//! the alerts after its commit ([`written_here`]); the carrier's sweep delivers what that misses.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use domain::notifications::Event;

use super::is_office;
use crate::context::Request;
use crate::staff_alerts::{StaffAlertTarget, enqueue_staff_alert};

/// The route key of 039's staff alerts.
pub const ROUTE: &str = "extra_session";

/// Enqueues the staff alerts of a change to `session_id` by the request's actor. `teachers` are the staff
/// ids the session is or was taught by (an office change of teacher tells both).
pub async fn alert(req: &Request<'_>, session_id: Uuid, occurrence: Uuid, teachers: &[Option<Uuid>]) -> crate::Result<Vec<Uuid>> {
    let (event, rows) = if is_office(req) {
        let staff: Vec<Uuid> = teachers.iter().flatten().copied().collect();
        let rows = req
            .tx
            .query_typed(
                "SELECT DISTINCT m.id FROM sessions s \
                   JOIN schools sc ON sc.id = s.school_id \
                   JOIN staff st ON st.school_id = s.school_id AND st.id = ANY ($2) \
                   JOIN teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id AND a.group_id = s.group_id \
                    AND a.starts_on <= s.session_date AND (a.ends_on IS NULL OR s.session_date < a.ends_on) \
                   JOIN memberships m ON m.school_id = st.school_id AND m.person_id = st.person_id AND m.role = 'teacher' \
                    AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date \
                  WHERE s.id = $1",
                &[(&session_id, Type::UUID), (&staff, Type::UUID_ARRAY)],
            )
            .await?;
        (Event::ExtraSessionForTeacher, rows)
    } else {
        let rows = req
            .tx
            .query_typed(
                "SELECT m.id FROM memberships m JOIN schools sc ON sc.id = m.school_id \
                  WHERE m.status = 'active' AND m.role IN ('director', 'administrator') \
                    AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date",
                &[],
            )
            .await?;
        (Event::ExtraSessionByTeacher, rows)
    };
    let recipients: Vec<Uuid> = rows.iter().map(|r| r.get(0)).collect();
    if recipients.is_empty() {
        return Ok(Vec::new());
    }
    if event == Event::ExtraSessionByTeacher {
        let audience: Vec<_> = recipients.iter().copied().filter(|id| *id != req.actor.membership_id).collect();
        crate::notification_center::project(
            &req.tx, &audience, crate::notification_center::Kind::ExtraSession, occurrence, &[session_id],
        ).await?;
    }
    let ids = enqueue_staff_alert(req, &recipients, event, StaffAlertTarget { route: ROUTE, id: session_id })
        .await
        .map_err(|e| crate::Error::Data(format!("039 staff alert refused: {e:?}")))?;
    // The rows are hidden from the actor (recipient-only read policy): note their ids for this transaction.
    let text: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    req.tx
        .execute_typed(
            "SELECT set_config('manbitna.extra_session_alerts', concat_ws(',', nullif(current_setting('manbitna.extra_session_alerts', true), ''), $1), true)",
            &[(&text.join(","), Type::TEXT)],
        )
        .await?;
    Ok(ids)
}

/// The 039 staff alerts this transaction wrote, for the handler to announce after its commit.
pub async fn written_here(tx: &impl GenericClient) -> crate::Result<Vec<Uuid>> {
    let rows = tx.query_typed("SELECT coalesce(current_setting('manbitna.extra_session_alerts', true), '')", &[]).await?;
    let text: String = rows[0].try_get(0)?;
    Ok(text.split(',').filter_map(|t| Uuid::parse_str(t.trim()).ok()).collect())
}
