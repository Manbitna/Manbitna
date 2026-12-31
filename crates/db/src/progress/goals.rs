//! A pupil's goals (feature 029, FR-029) and the recorded days recognition counts (FR-030).

use chrono::NaiveDate;
use domain::progress::{Goals, MAX_NEW_TARGET, MAX_REVISION_TARGET, PeriodKind};
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{actions, number};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// The current goals of the pupil for this kind of period; none set is zero.
pub async fn goals(tx: &impl GenericClient, student: Uuid, kind: PeriodKind) -> Result<Goals> {
    let rows = tx
        .query_typed(
            "SELECT new_target::int, revision_target::int FROM progress_goals \
              WHERE student_id = $1 AND period_kind = $2 ORDER BY position DESC LIMIT 1",
            &[(&student, Type::UUID), (&kind.as_str(), Type::TEXT)],
        )
        .await?;
    let Some(r) = rows.first() else { return Ok(Goals::default()) };
    Ok(Goals { new: number(r.try_get(0)?), revision: number(r.try_get(1)?) })
}

/// Sets the goals and audits the change. Setting the same again writes nothing.
pub async fn set_goals(req: &Request<'_>, id: Uuid, student: Uuid, kind: PeriodKind, new: Goals) -> Result<()> {
    set_goals_from(req, id, student, kind, new, None).await
}

/// Sets goals for one pupil, optionally linked to a paper sheet (061 US5).
async fn set_goals_from(req: &Request<'_>, id: Uuid, student: Uuid, kind: PeriodKind, new: Goals, source: Option<(Uuid, bool)>) -> Result<()> {
    req.tx
        .query_typed("SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6293))", &[(&student, Type::UUID)])
        .await?;
    let old = goals(&req.tx, student, kind).await?;
    if old == new {
        return Ok(());
    }
    let small = |n: u32, max: u32| i16::try_from(n.min(max)).unwrap_or(i16::MAX);
    let (sheet_id, from_photo) = match source {
        Some((sid, fp)) => (Some(sid), fp),
        None => (None, false),
    };
    let done = req
        .tx
        .execute_typed(
            "INSERT INTO progress_goals (school_id, id, student_id, period_kind, new_target, revision_target, sheet_id, from_photo, actor_membership_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT (school_id, id) DO NOTHING",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&student, Type::UUID),
                (&kind.as_str(), Type::TEXT),
                (&small(new.new, MAX_NEW_TARGET), Type::INT2),
                (&small(new.revision, MAX_REVISION_TARGET), Type::INT2),
                (&sheet_id, Type::UUID),
                (&from_photo, Type::BOOL),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    if done == 0 {
        return Ok(());
    }
    let event = AuditEvent::new(actions::GOALS_CHANGED, "progress_goals", student)
        .change("new_target", json!(old.new), json!(new.new))
        .change("revision_target", json!(old.revision), json!(new.revision));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// Sets goals for multiple pupils from a paper sheet (061 US5). Each item is `(id, student_id, goals)`.
pub async fn set_goals_from_sheet(req: &Request<'_>, sheet_id: Uuid, from_photo: bool, kind: PeriodKind, items: &[(Uuid, Uuid, Goals)]) -> Result<()> {
    for (id, student, new) in items {
        set_goals_from(req, *id, *student, kind, *new, Some((sheet_id, from_photo))).await?;
    }
    Ok(())
}

/// The days of `[from, to)` on which every submitted register of the pupil is visible to families.
pub async fn recorded_days(tx: &impl GenericClient, student: Uuid, from: NaiveDate, to: NaiveDate) -> Result<u32> {
    let rows = tx
        .query_typed(
            "SELECT count(*)::int FROM (SELECT 1 FROM student_attendance_effective \
              WHERE student_id = $1 AND register_date >= $2 AND register_date < $3 \
              GROUP BY register_date HAVING bool_and(released_at IS NOT NULL)) d",
            &[(&student, Type::UUID), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?.map_or(0, number))
}
