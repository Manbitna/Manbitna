//! Contact attempts & absent pupils follow-up (feature 004 US6 T137; data-model.md
//! `Family contact attempt`; research R13; FR-024).
//!
//! - [`absent_pupils`]: pupils with effective mark `absent`, `late` or `excused` on `date` from
//!   `student_attendance_effective`, with their latest contact attempt summary.
//! - [`contact_options`]: guardians from 002 `db::relationships::guardians_of` in contact-priority
//!   order (name, relationship, priority, unverified flag — NEVER the phone number) plus past attempts.
//! - [`start_attempt`]: idempotent by client-generated `client_id`; verifies a current
//!   `guardian_links` row (`GuardianLinkEnded` otherwise); reads the guardian's current number ONLY
//!   through 002's `db::numbers::reveal_number` (`app.reveal_contact_number`) to build the `tel:`
//!   URI and stores ONLY `contact_number_id` (never the digits); audited as `contact.attempted`
//!   without the number. A repeat that carries an outcome for an attempt still open records the
//!   outcome on that attempt, so a dial and its explicitly chosen outcome are one attempt
//!   (015 FR-028); no outcome is ever inferred.
//! - [`record_outcome`]: sets `outcome` + optional `note` once (`OutcomeAlreadyRecorded` if already set).

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::numbers::reveal_number;
use crate::registers::SessionRefRow;
use crate::relationships::guardians_of;
use crate::{Error, Result};

/// The audit actions of the contact attempts: the attempt, not the number.
pub mod actions {
    pub const ATTEMPTED: &str = "contact.attempted";

    pub const ALL: [&str; 1] = [ATTEMPTED];
}

#[derive(Debug)]
pub enum Refusal {
    NotFound,
    Forbidden,
    GuardianLinkEnded,
    NoContactNumber,
    OutcomeAlreadyRecorded,
    ValidationFailed,
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::from(e))
    }
}

fn display_name(ar: Option<String>, latin: Option<String>) -> String {
    ar.filter(|s| !s.trim().is_empty())
        .or_else(|| latin.filter(|s| !s.trim().is_empty()))
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct AbsentPupilItem {
    pub student_id: Uuid,
    pub student_name: String,
    pub group_id: Uuid,
    pub group_label: String,
    pub session: SessionRefRow,
    pub mark: String,
    pub mark_id: Uuid,
    pub attempts: i64,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub last_outcome: Option<String>,
    /// The family was reached about this entry (004 FR-031).
    pub concluded: bool,
    /// The family announced this absence (059). The reason is not in this list, which is also printed and read by
    /// the assistant.
    pub announced: bool,
    /// The entry is still in «للاتصال».
    pub to_call: bool,
}

/// A call made about the mark `e` (of `student_attendance_effective`), whatever its outcome.
const ATTEMPT_ON_MARK: &str = "f.school_id = e.school_id AND f.student_id = e.student_id \
    AND (f.attendance_mark_id = e.mark_id OR f.attendance_mark_id IS NULL AND (f.started_at AT TIME ZONE (SELECT timezone FROM schools WHERE id = e.school_id))::date = e.register_date)";

/// Whether the family was reached about the mark `e`: a call was answered or left a message.
fn reached_sql() -> String {
    format!(
        "EXISTS (SELECT 1 FROM family_contact_attempts f \
          WHERE {ATTEMPT_ON_MARK} AND f.outcome IN ('reached', 'left_message'))"
    )
}

/// Whether the family of the mark `e` (of `student_attendance_effective`) is still to be called (004 FR-031): it was
/// not reached about this entry, and did not announce the absence (059 FR-009; nobody announces a late arrival).
/// The only rule behind the list's «للاتصال» view and the menu's count (051).
pub(crate) fn to_call_sql() -> String {
    format!(
        "(NOT {reached} AND NOT (e.effective_mark IN ('absent', 'excused') AND {announced}))",
        reached = reached_sql(),
        announced = crate::pupil_absences::ANNOUNCED_ENTRY,
    )
}

/// Pupils whose effective mark on `date` is absent, late or excused (submitted registers of
/// non-cancelled sessions only, through `student_attendance_effective`).
pub async fn absent_pupils(
    tx: &impl GenericClient,
    date: NaiveDate,
    group_id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> Result<(Vec<AbsentPupilItem>, bool)> {
    let limit = limit.clamp(1, 200);
    let offset = offset.max(0);
    let fetch = limit + 1;
    let sql = format!(
            "SELECT e.student_id, sp.name_ar, sp.name_latin, \
                    e.group_id, g.label, e.session_id, e.register_date, s.start_time, s.end_time, \
                    s.room_id, rm.name, s.status::text, e.effective_mark::text, e.mark_id, \
                    (SELECT count(*) FROM family_contact_attempts f \
                      WHERE {attempt}), \
                    la.started_at, la.outcome::text, {reached}, {announced}, {to_call} \
               FROM student_attendance_effective e \
               JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id \
               JOIN persons sp ON sp.school_id = st.school_id AND sp.id = st.person_id \
               JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
               JOIN sessions s ON s.school_id = e.school_id AND s.id = e.session_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
               LEFT JOIN LATERAL ( \
                    SELECT f.started_at, f.outcome FROM family_contact_attempts f \
                     WHERE {attempt} \
                     ORDER BY f.started_at DESC LIMIT 1) la ON true \
              WHERE e.school_id = (SELECT app.current_school_id()) \
                AND e.register_date = $1 \
                AND e.effective_mark IN ('absent', 'late', 'excused') \
                AND ($2::uuid IS NULL OR e.group_id = $2) \
              ORDER BY g.label, sp.name_ar, sp.name_latin, e.student_id \
              LIMIT $3 OFFSET $4",
        attempt = ATTEMPT_ON_MARK,
        reached = reached_sql(),
        announced = crate::pupil_absences::ANNOUNCED_ENTRY,
        to_call = to_call_sql(),
    );
    let rows = tx
        .query_typed(
            &sql,
            &[(&date, Type::DATE), (&group_id, Type::UUID), (&fetch, Type::INT8), (&offset, Type::INT8)],
        )
        .await?;
    let has_more = rows.len() as i64 > limit;
    let items = rows
        .iter()
        .take(limit as usize)
        .map(|r| {
            Ok(AbsentPupilItem {
                student_id: r.try_get(0)?,
                student_name: display_name(r.try_get(1)?, r.try_get(2)?),
                group_id: r.try_get(3)?,
                group_label: r.try_get(4)?,
                session: SessionRefRow {
                    id: r.try_get(5)?,
                    group_id: r.try_get(3)?,
                    group_label: r.try_get(4)?,
                    session_date: r.try_get(6)?,
                    start_time: r.try_get(7)?,
                    end_time: r.try_get(8)?,
                    room_id: r.try_get(9)?,
                    room_name: r.try_get(10)?,
                    status: r.try_get(11)?,
                },
                mark: r.try_get(12)?,
                mark_id: r.try_get(13)?,
                attempts: r.try_get(14)?,
                last_attempt_at: r.try_get(15)?,
                last_outcome: r.try_get(16)?,
                concluded: r.try_get(17)?,
                announced: r.try_get(18)?,
                to_call: r.try_get(19)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((items, has_more))
}

#[derive(Clone, Debug)]
pub struct GuardianCallOption {
    pub guardian_id: Uuid,
    pub guardian_name: String,
    pub relationship: String,
    pub priority: i16,
    pub number_verified: bool,
}

#[derive(Clone, Debug)]
pub struct ContactAttemptRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub guardian_id: Uuid,
    /// The guardian called, as stored (never the number).
    pub guardian_name: String,
    pub attendance_mark_id: Option<Uuid>,
    pub purpose: String,
    pub started_by: String,
    /// The membership that started the attempt, so a page can tell whose open attempt is whose.
    pub started_by_membership: Uuid,
    pub started_at: DateTime<Utc>,
    pub outcome: Option<String>,
    pub outcome_at: Option<DateTime<Utc>>,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ContactOptions {
    pub guardians: Vec<GuardianCallOption>,
    pub attempts: Vec<ContactAttemptRow>,
}

const SELECT_ATTEMPT: &str = "\
    SELECT f.id, f.student_id, f.guardian_id, f.attendance_mark_id, f.purpose::text, \
           sp.name_ar, sp.name_latin, f.started_at, f.outcome::text, f.outcome_at, f.note, \
           gp.name_ar, gp.name_latin, f.started_by \
      FROM family_contact_attempts f \
      JOIN memberships sm ON sm.school_id = f.school_id AND sm.id = f.started_by \
      JOIN persons sp ON sp.school_id = sm.school_id AND sp.id = sm.person_id \
      JOIN guardians gd ON gd.school_id = f.school_id AND gd.id = f.guardian_id \
      JOIN persons gp ON gp.school_id = gd.school_id AND gp.id = gd.person_id \
     WHERE f.school_id = (SELECT app.current_school_id())";

fn attempt_of(r: &tokio_postgres::Row) -> Result<ContactAttemptRow> {
    Ok(ContactAttemptRow {
        id: r.try_get(0)?,
        student_id: r.try_get(1)?,
        guardian_id: r.try_get(2)?,
        guardian_name: display_name(r.try_get(11)?, r.try_get(12)?),
        attendance_mark_id: r.try_get(3)?,
        purpose: r.try_get(4)?,
        started_by: display_name(r.try_get(5)?, r.try_get(6)?),
        started_by_membership: r.try_get(13)?,
        started_at: r.try_get(7)?,
        outcome: r.try_get(8)?,
        outcome_at: r.try_get(9)?,
        note: r.try_get(10)?,
    })
}

/// Lists contact attempts for a student (used on the pupil attendance page too; separate from 005 acknowledgements).
pub async fn list_attempts_for_student(tx: &impl GenericClient, student_id: Uuid) -> Result<Vec<ContactAttemptRow>> {
    let rows = tx
        .query_typed(
            &format!("{SELECT_ATTEMPT} AND f.student_id = $1 ORDER BY f.started_at DESC, f.id DESC LIMIT 50"),
            &[(&student_id, Type::UUID)],
        )
        .await?;
    rows.iter().map(attempt_of).collect()
}

/// The student's sex, for the words of the call sheet ("the student herself", agreeing with it);
/// `None` when no student of this school has the id.
pub async fn student_sex(tx: &impl GenericClient, student_id: Uuid) -> Result<Option<domain::students::Sex>> {
    let rows = tx
        .query_typed(
            "SELECT sex::text FROM students WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&student_id, Type::UUID)],
        )
        .await?;
    rows.first()
        .map(|r| {
            let sex: String = r.try_get(0)?;
            domain::students::Sex::parse(&sex).ok_or_else(|| Error::Data(format!("unknown sex `{sex}`")))
        })
        .transpose()
}

/// Guardians in priority order (no phone numbers returned!) + past attempts.
pub async fn contact_options(
    tx: &impl GenericClient,
    student_id: Uuid,
    on: NaiveDate,
) -> std::result::Result<ContactOptions, Refusal> {
    let exists = tx
        .query_typed(
            "SELECT 1 FROM students WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&student_id, Type::UUID)],
        )
        .await?;
    if exists.is_empty() {
        return Err(Refusal::NotFound);
    }
    let linked = guardians_of(tx, student_id, on).await?;
    let guardians = linked
        .into_iter()
        .map(|g| GuardianCallOption {
            guardian_id: g.guardian_id,
            guardian_name: display_name(g.name_ar, g.name_latin),
            relationship: g.relationship,
            priority: g.priority,
            number_verified: g.contact.as_ref().and_then(|c| c.number.as_ref()).is_some_and(|n| n.verified_at.is_some()),
        })
        .collect();
    let attempts = list_attempts_for_student(tx, student_id).await?;
    Ok(ContactOptions { guardians, attempts })
}

#[derive(Clone, Debug)]
pub struct StartAttemptInput<'a> {
    pub client_id: Uuid,
    pub student_id: Uuid,
    pub guardian_id: Uuid,
    pub attendance_mark_id: Option<Uuid>,
    pub purpose: &'a str,
    /// 038 FR-024: the presence request a `presence_request` call is about.
    pub presence_request_id: Option<Uuid>,
    pub outcome: Option<&'a str>,
    pub note: Option<&'a str>,
    pub on: NaiveDate,
    pub now: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct StartedAttempt {
    pub attempt: ContactAttemptRow,
    /// `tel:<e164>` URI when `outcome` was not sent; `None` for retro-logged calls. Never stored.
    pub tel: Option<String>,
    pub already_existed: bool,
}

fn valid_purpose(p: &str) -> bool {
    matches!(p, "absence_follow_up" | "other" | "presence_request")
}

fn valid_outcome(o: &str) -> bool {
    matches!(o, "reached" | "no_answer" | "wrong_number" | "left_message")
}

/// Starts a contact attempt (idempotent by `client_id`). Requires `contact_visibility` (enforced by
/// policy AND by `app.reveal_contact_number`).
pub async fn start_attempt(
    req: &Request<'_>,
    inp: &StartAttemptInput<'_>,
) -> std::result::Result<StartedAttempt, Refusal> {
    if !valid_purpose(inp.purpose) || (inp.purpose == "presence_request") != inp.presence_request_id.is_some() {
        return Err(Refusal::ValidationFailed);
    }
    // 038 FR-024: the request must be this pupil's and visible to a request handler.
    if let Some(request) = inp.presence_request_id {
        let found = req
            .tx
            .query_typed(
                "SELECT FROM presence_requests WHERE school_id = (SELECT app.current_school_id()) AND id = $1 \
                   AND student_id = $2",
                &[(&request, Type::UUID), (&inp.student_id, Type::UUID)],
            )
            .await?;
        if found.is_empty() || !domain::presence::is_request_handler(req.actor.role) {
            return Err(Refusal::ValidationFailed);
        }
    }
    if let Some(o) = inp.outcome
        && !valid_outcome(o)
    {
        return Err(Refusal::ValidationFailed);
    }
    let clean_note = inp.note.map(str::trim).filter(|s| !s.is_empty());
    if clean_note.is_some_and(|s| s.chars().count() > 280) {
        return Err(Refusal::ValidationFailed);
    }
    if clean_note.is_some() && inp.outcome.is_none() {
        return Err(Refusal::ValidationFailed);
    }

    // 1. Check current guardian link on `inp.on` AND get guardian's person_id.
    let link_rows = req
        .tx
        .query_typed(
            "SELECT g.person_id \
               FROM guardian_links l \
               JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
              WHERE l.school_id = (SELECT app.current_school_id()) \
                AND l.student_id = $1 AND l.guardian_id = $2 \
                AND l.starts_on <= $3 AND (l.ends_on IS NULL OR $3 < l.ends_on) \
              LIMIT 1",
            &[(&inp.student_id, Type::UUID), (&inp.guardian_id, Type::UUID), (&inp.on, Type::DATE)],
        )
        .await?;
    let Some(lr) = link_rows.first() else {
        // Distinguish nonexistent student/other school (404) from ended/missing link (409).
        let st_ok = req
            .tx
            .query_typed(
                "SELECT 1 FROM students WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
                &[(&inp.student_id, Type::UUID)],
            )
            .await?;
        return Err(if st_ok.is_empty() { Refusal::NotFound } else { Refusal::GuardianLinkEnded });
    };
    let guardian_person_id: Uuid = lr.try_get(0)?;

    // 2. Reveal guardian's current number through 002's `app.reveal_contact_number` (enforces `contact_visibility`).
    let revealed = reveal_number(&req.tx, guardian_person_id, inp.on)
        .await?
        .ok_or(Refusal::NoContactNumber)?;
    let tel = if inp.outcome.is_none() {
        Some(format!("tel:{}", revealed.number_e164))
    } else {
        None
    };

    // 3. Idempotent on `client_id`. A dial that is logged twice (a beacon that fires again, a double
    //    tap) is one attempt, and the outcome chosen afterwards belongs to the attempt that opened the
    //    dialler: it is recorded on that attempt, never on a second one (015 FR-028). Nothing infers
    //    an outcome: it is only ever what the caller names.
    let existing = req
        .tx
        .query_typed(&format!("{SELECT_ATTEMPT} AND f.id = $1"), &[(&inp.client_id, Type::UUID)])
        .await?;
    if let Some(er) = existing.first() {
        return replay(req, inp, attempt_of(er)?, tel).await;
    }

    let (outcome_by, outcome_at) = if inp.outcome.is_some() {
        (Some(req.actor.membership_id), Some(inp.now))
    } else {
        (None, None)
    };
    let inserted = req
        .tx
        .execute_typed(
            "INSERT INTO family_contact_attempts \
                (id, school_id, student_id, guardian_id, contact_number_id, purpose, attendance_mark_id, \
                 started_by, started_at, outcome, outcome_by, outcome_at, note, presence_request_id) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5::text::contact_purpose, $6, \
                     $7, $8, $9::text::contact_outcome, $10, $11, $12, $13) \
             ON CONFLICT (id) DO NOTHING",
            &[
                (&inp.client_id, Type::UUID),
                (&inp.student_id, Type::UUID),
                (&inp.guardian_id, Type::UUID),
                (&revealed.contact_number_id, Type::UUID),
                (&inp.purpose, Type::TEXT),
                (&inp.attendance_mark_id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
                (&inp.now, Type::TIMESTAMPTZ),
                (&inp.outcome, Type::TEXT),
                (&outcome_by, Type::UUID),
                (&outcome_at, Type::TIMESTAMPTZ),
                (&clean_note, Type::TEXT),
                (&inp.presence_request_id, Type::UUID),
            ],
        )
        .await?;
    if inserted == 1
        && let Some(request) = inp.presence_request_id
    {
        // 038 FR-032: the call is in the request's history (its outcome is on the attempt).
        req.tx
            .execute_typed(
                "INSERT INTO presence_request_events (id, school_id, request_id, kind, actor_id, data) \
                 VALUES (app.uuid_v7(), (SELECT app.current_school_id()), $1, 'called', $2, \
                         jsonb_build_object('attempt', $3::uuid, 'guardian', $4::uuid))",
                &[(&request, Type::UUID), (&req.actor.membership_id, Type::UUID), (&inp.client_id, Type::UUID), (&inp.guardian_id, Type::UUID)],
            )
            .await?;
    }
    if inserted == 0 {
        // A concurrent request logged the same call first: it is that attempt. An id that no
        // attempt of this school answers to is somebody else's, and is refused.
        let rows = req
            .tx
            .query_typed(&format!("{SELECT_ATTEMPT} AND f.id = $1"), &[(&inp.client_id, Type::UUID)])
            .await?;
        let Some(er) = rows.first() else {
            return Err(Refusal::ValidationFailed);
        };
        return replay(req, inp, attempt_of(er)?, tel).await;
    }

    // Audit WITHOUT any phone digits (only ids & purpose).
    let ev = AuditEvent::new(actions::ATTEMPTED, "family_contact_attempt", inp.client_id)
        .change("student_id", Value::Null, json!(inp.student_id.to_string()))
        .change("guardian_id", Value::Null, json!(inp.guardian_id.to_string()))
        .change("purpose", Value::Null, json!(inp.purpose));
    audit(&req.tx, req, req.request_id, &ev).await?;

    let created_rows = req
        .tx
        .query_typed(&format!("{SELECT_ATTEMPT} AND f.id = $1"), &[(&inp.client_id, Type::UUID)])
        .await?;
    Ok(StartedAttempt {
        attempt: attempt_of(&created_rows[0])?,
        tel,
        already_existed: false,
    })
}

/// The answer for an id that already names an attempt: the same call again. The id names one call,
/// never another student's, another guardian's or another attendance entry's (004 FR-031). An outcome sent with it is recorded on the attempt
/// while that is still open; the same outcome again is a replay; a different one cannot overwrite it.
async fn replay(
    req: &Request<'_>,
    inp: &StartAttemptInput<'_>,
    attempt: ContactAttemptRow,
    tel: Option<String>,
) -> std::result::Result<StartedAttempt, Refusal> {
    let other_entry = inp.attendance_mark_id.is_some() && inp.attendance_mark_id != attempt.attendance_mark_id;
    if attempt.student_id != inp.student_id || attempt.guardian_id != inp.guardian_id || other_entry {
        return Err(Refusal::ValidationFailed);
    }
    match (attempt.outcome.as_deref(), inp.outcome) {
        (None, Some(outcome)) => {
            let updated = record_outcome(req, attempt.id, outcome, inp.note, inp.now).await?;
            Ok(StartedAttempt { attempt: updated, tel: None, already_existed: true })
        }
        (Some(have), Some(outcome)) if have != outcome => Err(Refusal::OutcomeAlreadyRecorded),
        _ => Ok(StartedAttempt { attempt, tel, already_existed: true }),
    }
}

/// Records the outcome of a contact attempt once (`OutcomeAlreadyRecorded` if already set).
pub async fn record_outcome(
    req: &Request<'_>,
    attempt_id: Uuid,
    outcome: &str,
    note: Option<&str>,
    now: DateTime<Utc>,
) -> std::result::Result<ContactAttemptRow, Refusal> {
    if !valid_outcome(outcome) {
        return Err(Refusal::ValidationFailed);
    }
    let clean_note = note.map(str::trim).filter(|s| !s.is_empty());
    if clean_note.is_some_and(|s| s.chars().count() > 280) {
        return Err(Refusal::ValidationFailed);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT outcome::text FROM family_contact_attempts \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&attempt_id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::NotFound);
    };
    if r.try_get::<_, Option<String>>(0)?.is_some() {
        return Err(Refusal::OutcomeAlreadyRecorded);
    }
    req.tx
        .execute_typed(
            "UPDATE family_contact_attempts SET outcome = $2::text::contact_outcome, outcome_by = $3, outcome_at = $4, note = $5 \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[
                (&attempt_id, Type::UUID),
                (&outcome, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&now, Type::TIMESTAMPTZ),
                (&clean_note, Type::TEXT),
            ],
        )
        .await?;
    let updated_rows = req
        .tx
        .query_typed(&format!("{SELECT_ATTEMPT} AND f.id = $1"), &[(&attempt_id, Type::UUID)])
        .await?;
    Ok(attempt_of(&updated_rows[0])?)
}
