//! The Nour fixtures of feature 004 (T040; quickstart "Fixture additions"): `per_session` mode, office
//! release of attendance, a same-day correction window (0), a 15-minute grace, Europe/Paris.
//!
//! 004 adds no pupils, groups or staff. It uses 003's first Nour group, which meets four sessions a day from
//! Monday to Friday (so daily and per-session counts can be compared with Sidr), يوسف as a regular teacher,
//! the special timetable that crosses the next daylight-saving change, and Nour's own director and
//! administrator (002's, without `contact_visibility`).
//!
//! What this adds: the school's attendance mode and settings, and a cover coordinator (يوسف's teacher
//! membership, designated by the director), so that cover can be exercised in both schools.
//!
//! The mode is changed as the product does, through `schools.attendance_mode`, which records a period from
//! the next school-local day. The fixtures then move that period to the beginning of time, because the
//! fixtures' sessions begin today and the first scenarios take Nour's registers per session from the start.

use chrono::NaiveDate;
use tokio_postgres::Transaction;

use super::ids;
use super::sidr::audit;
use crate::{Result, ids as base};

pub async fn load(tx: &Transaction<'_>) -> Result<()> {
    let director = base::MEMBERSHIP_NOUR_DIRECTOR;
    let today: NaiveDate = tx
        .query_one("SELECT (now() AT TIME ZONE 'Europe/Paris')::date", &[])
        .await?
        .get(0);

    // Per-session mode. The trigger on `schools` adds a period from tomorrow; the fixtures make it the only one.
    tx.execute(
        "UPDATE public.schools SET attendance_mode = 'per_session' WHERE id = $1",
        &[&base::NOUR],
    )
    .await?;
    tx.execute(
        "DELETE FROM public.attendance_mode_periods WHERE school_id = $1 AND starts_on = DATE '0001-01-01'",
        &[&base::NOUR],
    )
    .await?;
    tx.execute(
        "UPDATE public.attendance_mode_periods SET starts_on = DATE '0001-01-01' WHERE school_id = $1",
        &[&base::NOUR],
    )
    .await?;

    // Office review before release, the window ends the same teaching day, a 15-minute grace after a session.
    tx.execute(
        "UPDATE public.attendance_settings SET release_policy = 'office_review', correction_window_teaching_days = 0, \
                session_grace_minutes = 15, updated_by = $2 WHERE school_id = $1",
        &[&base::NOUR, &director],
    )
    .await?;
    audit(
        tx,
        base::NOUR,
        director,
        "attendance_settings.updated",
        "attendance_settings",
        base::NOUR,
    )
    .await?;

    // Its cover coordinator: يوسف's teacher membership.
    tx.execute(
        "INSERT INTO public.cover_coordinators (id, school_id, membership_id, starts_on, designated_by) VALUES ($1, $2, $3, $4, $5)",
        &[&ids::COORDINATOR_NOUR, &base::NOUR, &base::MEMBERSHIP_NOUR_YUSUF, &(today - chrono::Duration::days(30)), &director],
    )
    .await?;
    audit(
        tx,
        base::NOUR,
        director,
        "cover_coordinator.designated",
        "cover_coordinator",
        ids::COORDINATOR_NOUR,
    )
    .await?;
    Ok(())
}
