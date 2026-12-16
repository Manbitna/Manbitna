//! Weekly availability windows (feature 003 T042, T046; data-model.md `Staff availability`; FR-004).
//!
//! A staff member's windows are the weekly set of times they can teach. Replacing the set marks the
//! old windows removed (`removed_at`) and inserts the new ones in **one statement**; rows are never
//! deleted. No windows means "not declared": nothing is warned about. Windows of one weekday cannot
//! overlap (the database's exclusion constraint; `domain::staff::check_windows` words it first).

use chrono::{NaiveTime, Timelike};
use domain::staff::{Window, check_windows};
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions, classify, directory};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// The current windows of a staff member, by weekday and start.
pub async fn list(tx: &impl GenericClient, staff_id: Uuid) -> Result<Vec<Window>> {
    let rows = tx
        .query_typed(
            "SELECT weekday, start_time, end_time FROM staff_availability \
              WHERE staff_id = $1 AND removed_at IS NULL ORDER BY weekday, start_time",
            &[(&staff_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Window {
                weekday: r.try_get(0)?,
                start: r.try_get(1)?,
                end: r.try_get(2)?,
            })
        })
        .collect()
}

/// `7 08:00-12:00`, for the audit trail.
fn text(w: &Window) -> String {
    format!(
        "{} {}-{}",
        w.weekday,
        w.start.format("%H:%M"),
        w.end.format("%H:%M")
    )
}

fn sorted(windows: &[Window]) -> Vec<Window> {
    let mut v: Vec<Window> = windows
        .iter()
        // The form's times have no seconds; compare like the database stores them.
        .map(|w| Window {
            weekday: w.weekday,
            start: w.start.with_second(0).unwrap_or(w.start),
            end: w.end.with_second(0).unwrap_or(w.end),
        })
        .collect();
    v.sort_by_key(|w| (w.weekday, w.start, w.end));
    v
}

/// Replaces the weekly set (`staff.availability_replaced`). The old windows are marked removed in
/// the same statement that inserts the new ones. A set equal to the current one writes nothing. An
/// empty set means "not declared".
pub async fn replace(
    req: &Request<'_>,
    staff_id: Uuid,
    windows: &[Window],
) -> Outcome<Vec<Window>> {
    check_windows(windows).map_err(Refusal::Window)?;
    directory::get(&req.tx, staff_id)
        .await?
        .ok_or(Refusal::NotFound)?;
    let new = sorted(windows);
    let old = list(&req.tx, staff_id).await?;
    if old == new {
        return Ok(new);
    }
    let weekdays: Vec<i16> = new.iter().map(|w| w.weekday).collect();
    let starts: Vec<NaiveTime> = new.iter().map(|w| w.start).collect();
    let ends: Vec<NaiveTime> = new.iter().map(|w| w.end).collect();
    // One statement: the CTE marks the old windows removed, and the insert reads its count so that
    // the removal is done before a new window is checked against the exclusion constraint.
    req.tx
        .execute_typed(
            "WITH removed AS ( \
                 UPDATE staff_availability SET removed_at = now() \
                  WHERE school_id = $1 AND staff_id = $2 AND removed_at IS NULL RETURNING 1) \
             INSERT INTO staff_availability (id, school_id, staff_id, weekday, start_time, end_time, created_by) \
             SELECT app.uuid_v7(), $1, $2, w.weekday, w.start_time, w.end_time, $3 \
               FROM unnest($4::smallint[], $5::time[], $6::time[]) AS w(weekday, start_time, end_time) \
              WHERE (SELECT count(*) FROM removed) >= 0",
            &[
                (&req.actor.school_id, Type::UUID),
                (&staff_id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
                (&weekdays, Type::INT2_ARRAY),
                (&starts, Type::TIME_ARRAY),
                (&ends, Type::TIME_ARRAY),
            ],
        )
        .await
        .map_err(classify)?;
    let old_text: Vec<String> = old.iter().map(text).collect();
    let new_text: Vec<String> = new.iter().map(text).collect();
    let event = AuditEvent::new(actions::STAFF_AVAILABILITY_REPLACED, "staff", staff_id).change(
        "windows",
        json!(old_text),
        json!(new_text),
    );
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(new)
}
