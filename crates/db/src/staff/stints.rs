//! Staff stints: add, change, end (feature 003 T041, T046; data-model.md `Staff member`; research
//! R6; FR-004, FR-006).
//!
//! A stint is one period of work for the school. A person who returns gets a **new row**: two stints
//! of one person never overlap (`staff_no_overlap`), so earlier assignments and sessions keep
//! pointing at the earlier stint. Every effective date is today or later (research R6), and every
//! write records an audit event in the request's transaction; an end carries its reason.
//!
//! Ending goes through `app.end_staff`, which ends the person's open teaching assignments from the
//! same date in the same transaction. Sessions on or after the end date keep their teacher; they are
//! counted here (`future_sessions_needing_teacher`) and reported as `teacher_ended` by the schedule
//! reads of the timetable story.

use chrono::NaiveDate;
use domain::calendar::check_effective_date;
use domain::staff::{StaffKind, check_stint};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::directory::{self, StaffRow};
use super::{Outcome, Refusal, actions, classify};
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// A stint to add, already checked for what was typed.
#[derive(Clone, Debug)]
pub struct NewStint {
    /// The ID of the new row, supplied by the caller.
    pub id: Uuid,
    pub person_id: Uuid,
    pub kind: StaffKind,
    pub teaching: bool,
    pub title: Option<String>,
    pub starts_on: NaiveDate,
    /// Exclusive. Required for occasional and external staff.
    pub ends_on: Option<NaiveDate>,
    /// The reason stored with a planned end date (the database requires one whenever `ends_on` is
    /// set); the caller words it in the person's language. Ignored without an end date.
    pub planned_reason: String,
}

fn date_json(d: Option<NaiveDate>) -> Value {
    d.map_or(Value::Null, |d| json!(d.to_string()))
}

pub async fn lock_submission(req: &Request<'_>, id: Uuid) -> crate::Result<bool> {
    let key = format!("{}/{id}", req.actor.school_id);
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 6182))",
            &[(&key, Type::TEXT)],
        )
        .await?;
    let rows = req
        .tx
        .query_typed(
            "SELECT 1 FROM staff WHERE id = $1 AND school_id = $2 AND created_by = $3",
            &[
                (&id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// Adds a stint (`staff.created`). The start is today or later; occasional and external stints
/// need an end date; the person must be one of this school's and must not already be on staff in
/// the same period.
pub async fn create(req: &Request<'_>, today: NaiveDate, new: &NewStint) -> Outcome<StaffRow> {
    check_effective_date(new.starts_on, today).map_err(|_| Refusal::EffectiveDateInPast)?;
    check_stint(new.kind, new.starts_on, new.ends_on).map_err(Refusal::Stint)?;
    let kind = new.kind.as_str();
    let reason = new.ends_on.map(|_| new.planned_reason.as_str());
    req.tx
        .execute_typed(
            "INSERT INTO staff (id, school_id, person_id, kind, title, starts_on, ends_on, ended_reason, created_by, teaching) \
             VALUES ($1, $2, $3, $4::text::staff_kind, $5, $6, $7, $8, $9, $10)",
            &[
                (&new.id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&new.person_id, Type::UUID),
                (&kind, Type::TEXT),
                (&new.title, Type::TEXT),
                (&new.starts_on, Type::DATE),
                (&new.ends_on, Type::DATE),
                (&reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&new.teaching, Type::BOOL),
            ],
        )
        .await
        .map_err(classify)?;
    let event = AuditEvent::new(actions::STAFF_CREATED, "staff", new.id)
        .change("person_id", Value::Null, json!(new.person_id.to_string()))
        .change("kind", Value::Null, json!(kind))
        .change("teaching", Value::Null, json!(new.teaching))
        .change("title", Value::Null, json!(new.title))
        .change("starts_on", Value::Null, json!(new.starts_on.to_string()))
        .change("ends_on", Value::Null, date_json(new.ends_on));
    audit(&req.tx, req, req.request_id, &event).await?;
    directory::get(&req.tx, new.id)
        .await?
        .ok_or(Refusal::NotFound)
}

/// What to change on a stint. `None` leaves a field alone.
#[derive(Clone, Debug, Default)]
pub struct Change {
    /// `Some(None)` clears the title.
    pub title: Option<Option<String>>,
    pub kind: Option<StaffKind>,
    /// Only while the start is still in the future (and the new one is today or later).
    pub starts_on: Option<NaiveDate>,
    /// `Some(None)` makes the stint open (regular staff only).
    pub ends_on: Option<Option<NaiveDate>>,
}

/// Changes a stint (`staff.updated`): its title, its kind, a start that has not taken effect and
/// its planned end. A new end that is earlier than the current one (or sets one on an open stint) is
/// an end: it goes through `app.end_staff` and ends the open assignments from the same date, with
/// `planned_reason`. A later end only extends the stint. The rules of the resulting stint are those
/// of [`create`].
pub async fn update(
    req: &Request<'_>,
    id: Uuid,
    today: NaiveDate,
    change: &Change,
    planned_reason: &str,
) -> Outcome<StaffRow> {
    let old = directory::get(&req.tx, id)
        .await?
        .ok_or(Refusal::NotFound)?;
    let old_kind = StaffKind::parse(&old.kind)
        .ok_or_else(|| crate::Error::Data(format!("unknown staff kind `{}`", old.kind)))?;
    let kind = change.kind.unwrap_or(old_kind);
    let title = change.title.clone().unwrap_or_else(|| old.title.clone());
    let starts_on = change.starts_on.unwrap_or(old.starts_on);
    let ends_on = change.ends_on.unwrap_or(old.ends_on);

    if starts_on != old.starts_on {
        check_effective_date(starts_on, today).map_err(|_| Refusal::EffectiveDateInPast)?;
        if old.starts_on <= today {
            return Err(Refusal::StartLocked);
        }
    }
    if ends_on != old.ends_on
        && let Some(e) = ends_on
    {
        check_effective_date(e, today).map_err(|_| Refusal::EffectiveDateInPast)?;
    }
    check_stint(kind, starts_on, ends_on).map_err(Refusal::Stint)?;

    if kind == old_kind
        && title == old.title
        && starts_on == old.starts_on
        && ends_on == old.ends_on
    {
        return Ok(old); // nothing changes: nothing is written, nothing is audited
    }

    // The order matters to the database's checks, which run per statement: a stint that becomes
    // occasional or external gets its end first, a stint that becomes regular drops its kind first.
    let mut assignments_ended = 0i64;
    if ends_on.is_some() {
        assignments_ended = change_end(&req.tx, id, old.ends_on, ends_on, planned_reason).await?;
    }
    let kind_text = kind.as_str();
    if kind != old_kind || title != old.title || starts_on != old.starts_on {
        req.tx
            .execute_typed(
                "UPDATE staff SET kind = $2::text::staff_kind, title = $3, starts_on = $4 WHERE id = $1",
                &[(&id, Type::UUID), (&kind_text, Type::TEXT), (&title, Type::TEXT), (&starts_on, Type::DATE)],
            )
            .await
            .map_err(classify)?;
    }
    if ends_on.is_none() {
        change_end(&req.tx, id, old.ends_on, ends_on, planned_reason).await?;
    }

    let new = directory::get(&req.tx, id)
        .await?
        .ok_or(Refusal::NotFound)?;
    let mut event = AuditEvent::new(actions::STAFF_UPDATED, "staff", id);
    if new.kind != old.kind {
        event = event.change("kind", json!(old.kind), json!(new.kind));
    }
    if new.title != old.title {
        event = event.change("title", json!(old.title), json!(new.title));
    }
    if new.starts_on != old.starts_on {
        event = event.change(
            "starts_on",
            json!(old.starts_on.to_string()),
            json!(new.starts_on.to_string()),
        );
    }
    if new.ends_on != old.ends_on {
        event = event.change("ends_on", date_json(old.ends_on), date_json(new.ends_on));
        if assignments_ended > 0 {
            event = event.change("assignments_ended", json!(0), json!(assignments_ended));
        }
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(new)
}

/// Moves a stint's planned end from `current` to `new`. A new or shorter end is an end (it goes
/// through `app.end_staff` and ends the open assignments); a later one extends the stint, keeping
/// its reason; `None` opens it again. Returns the number of assignments ended.
async fn change_end(
    tx: &impl GenericClient,
    id: Uuid,
    current: Option<NaiveDate>,
    new: Option<NaiveDate>,
    planned_reason: &str,
) -> Outcome<i64> {
    match (current, new) {
        (None, Some(e)) => end_stint(tx, id, e, planned_reason).await,
        (Some(c), Some(e)) if e < c => end_stint(tx, id, e, planned_reason).await,
        (Some(c), Some(e)) if e > c => {
            tx.execute_typed(
                "UPDATE staff SET ends_on = $2 WHERE id = $1",
                &[(&id, Type::UUID), (&e, Type::DATE)],
            )
            .await
            .map_err(classify)?;
            Ok(0)
        }
        (Some(_), None) => {
            tx.execute_typed(
                "UPDATE staff SET ends_on = NULL, ended_reason = NULL WHERE id = $1",
                &[(&id, Type::UUID)],
            )
            .await
            .map_err(classify)?;
            Ok(0)
        }
        _ => Ok(0),
    }
}

/// The outcome of ending a stint.
#[derive(Clone, Debug)]
pub struct Ended {
    pub staff: StaffRow,
    /// Open teaching assignments that ended with the stint.
    pub assignments_ended: i64,
    /// Sessions on or after the end date that still name this teacher and now need one.
    pub future_sessions_needing_teacher: i64,
}

/// Runs `app.end_staff` and returns the number of assignments it ended.
async fn end_stint(
    tx: &impl GenericClient,
    id: Uuid,
    ends_on: NaiveDate,
    reason: &str,
) -> Outcome<i64> {
    let rows = tx
        .query_typed(
            "SELECT app.end_staff($1, $2, $3)",
            &[
                (&id, Type::UUID),
                (&ends_on, Type::DATE),
                (&reason, Type::TEXT),
            ],
        )
        .await
        .map_err(
            |e| match e.as_db_error().map(|d| (d.code().code(), d.constraint())) {
                Some(("23514", Some("staff_range"))) => Refusal::EndBeforeStart,
                Some(("P0002", _)) => Refusal::NotFound,
                _ => classify(e),
            },
        )?;
    Ok(i64::from(rows[0].try_get::<_, i32>(0)?))
}

/// Ends a stint from `ends_on` (exclusive: the stint does not cover that day) with a reason
/// (`staff.ended`), today or later (`effective_date_in_past` otherwise), not before the stint
/// starts and not later than a planned end. The person's open assignments end the same day, in the
/// same transaction, through `app.end_staff`. The reason's length is the caller's rule.
pub async fn end(
    req: &Request<'_>,
    id: Uuid,
    today: NaiveDate,
    ends_on: NaiveDate,
    reason: &str,
) -> Outcome<Ended> {
    check_effective_date(ends_on, today).map_err(|_| Refusal::EffectiveDateInPast)?;
    let old = directory::get(&req.tx, id)
        .await?
        .ok_or(Refusal::NotFound)?;
    if ends_on < old.starts_on {
        return Err(Refusal::EndBeforeStart);
    }
    if old.ends_on.is_some_and(|current| ends_on > current) {
        return Err(Refusal::EndLaterThanCurrent);
    }
    let assignments_ended = end_stint(&req.tx, id, ends_on, reason).await?;
    let future = req
        .tx
        .query_typed(
            "SELECT count(*) FROM sessions WHERE teacher_id = $1 AND session_date >= $2 AND status IN ('scheduled', 'changed')",
            &[(&id, Type::UUID), (&ends_on, Type::DATE)],
        )
        .await?;
    let future_sessions_needing_teacher: i64 = future[0].try_get(0)?;
    let event = AuditEvent::new(actions::STAFF_ENDED, "staff", id)
        .reason(reason)
        .change(
            "ends_on",
            date_json(old.ends_on),
            json!(ends_on.to_string()),
        )
        .change("assignments_ended", json!(0), json!(assignments_ended));
    audit(&req.tx, req, req.request_id, &event).await?;
    let staff = directory::get(&req.tx, id)
        .await?
        .ok_or(Refusal::NotFound)?;
    Ok(Ended {
        staff,
        assignments_ended,
        future_sessions_needing_teacher,
    })
}
