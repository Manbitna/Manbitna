//! The Sidr fixtures of feature 004 (T039; quickstart "Fixture additions"): `daily` mode, release on
//! submission, a correction window of 1 teaching day and a 10:00 cutoff, and the cast the scenarios need.
//!
//! 004 adds no pupils, groups or staff. What exists already, from 002 and 003, is used as it is:
//!
//! - the groups «الأولى أ» (25 pupils; أمينة teaches it at 08:00 on Sundays) and «الثالثة أ» (أمينة at 10:00), and
//!   «الثانية ب» (the second teacher, 08:00), in which Amina's own child سلمى sits;
//! - 003's morning teacher خالد (available Sunday to Tuesday mornings, so free at 08:00 on the test Sunday), the
//!   second teacher هالة (a session at 08:00: "busy"), the afternoon teacher سعيد (available only in the
//!   afternoon), the external substitute رشيدة (no account) and يوسف (the occasional substitute, 001's
//!   administrator);
//! - 002's desk administrator (holds `contact_visibility`) and يوسف (does not), and the guardians flagged to
//!   receive attendance (فاطمة), not flagged (كريم) and whose link has ended (خديجة, أمين's grandmother).
//!
//! What this adds: accounts and memberships for the people the scenarios sign in as and that 002 and 003 named
//! without one (خالد and سعيد as teachers, عمر as a student, خديجة as a guardian), the timetable manager
//! (a new teacher-role membership, **designated cover coordinator** from 30 days ago), and the settings.

use chrono::NaiveDate;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::ids;
use crate::scheduling::staff::ids as staff;
use crate::students::ids as people;
use crate::{Result, ids as base};

/// The day the fixtures' memberships start, before every fixture period.
const SINCE: &str = "2025-09-01";

pub async fn load(tx: &Transaction<'_>) -> Result<()> {
    let director = base::MEMBERSHIP_SIDR_DIRECTOR;
    let today: NaiveDate = tx
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await?
        .get(0);

    // The timetable manager: a new person with a teacher membership. She is not on the staff directory (she
    // does not teach), which is why she has no stint: a coordinator needs a membership, not a classroom.
    account(tx, ids::ACCOUNT_SIDR_MANAGER, super::SIDR_MANAGER_EMAIL).await?;
    db::persons::insert_person(
        tx,
        base::SIDR,
        &db::persons::NewPerson {
            id: ids::PERSON_SIDR_MANAGER,
            name_ar: Some("جميلة الطاهري"),
            name_latin: Some("Jamila Tahri"),
            email: Some(super::SIDR_MANAGER_EMAIL),
        },
    )
    .await?;
    membership(
        tx,
        ids::MEMBERSHIP_SIDR_MANAGER,
        ids::PERSON_SIDR_MANAGER,
        ids::ACCOUNT_SIDR_MANAGER,
        "teacher",
        director,
    )
    .await?;

    // The morning and the afternoon teacher sign in (003 gave each a stint and availability, no account).
    account(tx, ids::ACCOUNT_SIDR_KHALED, super::SIDR_KHALED_EMAIL).await?;
    membership(
        tx,
        ids::MEMBERSHIP_SIDR_KHALED,
        staff::PERSON_SIDR_KHALED,
        ids::ACCOUNT_SIDR_KHALED,
        "teacher",
        director,
    )
    .await?;
    account(tx, ids::ACCOUNT_SIDR_SAID, super::SIDR_SAID_EMAIL).await?;
    membership(
        tx,
        ids::MEMBERSHIP_SIDR_SAID,
        staff::PERSON_SIDR_SAID,
        ids::ACCOUNT_SIDR_SAID,
        "teacher",
        director,
    )
    .await?;

    // A student who signs in (the adult learner), and the guardian whose link ended (أمين's grandmother).
    account(tx, ids::ACCOUNT_SIDR_OMAR, super::SIDR_OMAR_EMAIL).await?;
    membership(
        tx,
        ids::MEMBERSHIP_SIDR_OMAR_STUDENT,
        people::PERSON_OMAR,
        ids::ACCOUNT_SIDR_OMAR,
        "student",
        director,
    )
    .await?;
    account(tx, ids::ACCOUNT_SIDR_KHADIJA, super::SIDR_KHADIJA_EMAIL).await?;
    membership(
        tx,
        ids::MEMBERSHIP_SIDR_KHADIJA_GUARDIAN,
        people::PERSON_FORMER,
        ids::ACCOUNT_SIDR_KHADIJA,
        "guardian",
        director,
    )
    .await?;

    // The settings of the quickstart: release on submission, window 1, cutoff 10:00, grace 15. These are the
    // defaults the trigger wrote, stated so the fixtures say what they mean; the mode is 001's `daily`.
    tx.execute(
        "UPDATE public.attendance_settings SET release_policy = 'on_submission', correction_window_teaching_days = 1, \
                daily_cutoff_time = TIME '10:00', session_grace_minutes = 15, updated_by = $2 WHERE school_id = $1",
        &[&base::SIDR, &director],
    )
    .await?;

    // The cover coordinator: designated by the director from 30 days ago, no end.
    tx.execute(
        "INSERT INTO public.cover_coordinators (id, school_id, membership_id, starts_on, designated_by) VALUES ($1, $2, $3, $4, $5)",
        &[&ids::COORDINATOR_SIDR, &base::SIDR, &ids::MEMBERSHIP_SIDR_MANAGER, &(today - chrono::Duration::days(30)), &director],
    )
    .await?;
    audit(
        tx,
        base::SIDR,
        director,
        "cover_coordinator.designated",
        "cover_coordinator",
        ids::COORDINATOR_SIDR,
    )
    .await?;
    audit(
        tx,
        base::SIDR,
        director,
        "attendance_settings.updated",
        "attendance_settings",
        base::SIDR,
    )
    .await?;
    Ok(())
}

async fn account(tx: &Transaction<'_>, id: Uuid, email: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO public.accounts (id, email) VALUES ($1, $2::text::citext)",
        &[&id, &email],
    )
    .await?;
    Ok(())
}

/// An active membership of the school from before every fixture period, created by the director.
pub(super) async fn membership(
    tx: &Transaction<'_>,
    id: Uuid,
    person: Uuid,
    account: Uuid,
    role: &str,
    created_by: Uuid,
) -> Result<()> {
    let school: Uuid = tx
        .query_one(
            "SELECT school_id FROM public.persons WHERE id = $1",
            &[&person],
        )
        .await?
        .get(0);
    tx.execute(
        "INSERT INTO public.memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
         VALUES ($1, $2, $3, $4, $5::text::public.role, 'active', $6::text::date, $7)",
        &[&id, &school, &person, &account, &role, &SINCE, &created_by],
    )
    .await?;
    Ok(())
}

/// An audit event of the fixtures, as the product writes it (an owner-side insert, like the 001 fixtures).
pub(super) async fn audit(
    tx: &Transaction<'_>,
    school: Uuid,
    membership: Uuid,
    action: &str,
    entity_type: &str,
    entity: Uuid,
) -> Result<()> {
    tx.execute(
        "INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action, entity_type, entity_id, request_id) \
         VALUES ($1, 'user', NULL, $2, $3, $4, $5, app.uuid_v7())",
        &[&school, &membership, &action, &entity_type, &entity],
    )
    .await?;
    Ok(())
}
