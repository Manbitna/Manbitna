//! The school's absence deduction and the teacher's note of a term (feature 029, FR-011, FR-028).
//! Append-only, like the rest of the module.

use chrono::NaiveDate;
use domain::progress::{DEFAULT_DEDUCTION, MAX_DEDUCTION};
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Entry, Homework, absences_of, actions, homework_of, lessons_of, number};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::groups::{self, GroupRow, RosterEntry};

/// Points lost per unexcused day.
pub async fn deduction(tx: &impl GenericClient) -> Result<u32> {
    let rows = tx.query_typed("SELECT deduction::int FROM progress_settings ORDER BY position DESC LIMIT 1", &[]).await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?.map_or(DEFAULT_DEDUCTION, number))
}

/// Changes the deduction and audits it (FR-025). Nothing recorded moves.
pub async fn set_deduction(req: &Request<'_>, id: Uuid, new: u32) -> Result<()> {
    // Two changes at once would both audit the same old value.
    req.tx
        .query_typed("SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6291))", &[(&req.actor.school_id, Type::UUID)])
        .await?;
    let old = deduction(&req.tx).await?;
    if old == new {
        return Ok(());
    }
    let points = i16::try_from(new.min(MAX_DEDUCTION)).unwrap_or(i16::MAX);
    req.tx
        .execute_typed(
            "INSERT INTO progress_settings (school_id, id, deduction, actor_membership_id) VALUES ($1, $2, $3, $4)",
            &[(&req.actor.school_id, Type::UUID), (&id, Type::UUID), (&points, Type::INT2), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let event = AuditEvent::new(actions::SETTINGS_CHANGED, "progress_settings", req.actor.school_id)
        .change("absence_deduction", json!(old), json!(new));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// What a teacher tells the family for one term. Either text may be empty, never both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub feedback: String,
    pub home_activity: String,
}

/// The shown note of the latest of these terms that has one.
pub async fn note(tx: &impl GenericClient, student: Uuid, terms: &[Uuid]) -> Result<Option<Note>> {
    let rows = tx
        .query_typed(
            "SELECT n.feedback, n.home_activity FROM progress_notes n \
               JOIN terms t ON t.school_id = n.school_id AND t.id = n.term_id \
              WHERE n.student_id = $1 AND n.term_id = ANY($2) ORDER BY t.starts_on DESC, n.position DESC LIMIT 1",
            &[(&student, Type::UUID), (&terms, Type::UUID_ARRAY)],
        )
        .await?;
    rows.first().map(|r| Ok(Note { feedback: r.try_get(0)?, home_activity: r.try_get(1)? })).transpose()
}

/// Writes a note; it replaces the shown one and the earlier one stays. `note` is already validated.
pub async fn write_note(req: &Request<'_>, id: Uuid, student: Uuid, term: Uuid, note: &Note) -> Result<()> {
    req.tx
        .execute_typed(
            "INSERT INTO progress_notes (school_id, id, student_id, term_id, feedback, home_activity, actor_membership_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&student, Type::UUID),
                (&term, Type::UUID),
                (&note.feedback, Type::TEXT),
                (&note.home_activity, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

/// Writes multiple term notes from a paper sheet in one statement (061 US5). Each item is `(id, student_id, note)`.
pub async fn write_notes(req: &Request<'_>, sheet_id: Uuid, from_photo: bool, term_id: Uuid, items: &[(Uuid, Uuid, Note)]) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = items.iter().map(|(id, _, _)| *id).collect();
    let students: Vec<Uuid> = items.iter().map(|(_, s, _)| *s).collect();
    let feedbacks: Vec<&str> = items.iter().map(|(_, _, n)| n.feedback.as_str()).collect();
    let homes: Vec<&str> = items.iter().map(|(_, _, n)| n.home_activity.as_str()).collect();
    req.tx
        .execute_typed(
            "INSERT INTO progress_notes (school_id, id, student_id, term_id, feedback, home_activity, sheet_id, from_photo, actor_membership_id) \
             SELECT $1, t.id, t.student_id, $2, t.feedback, t.home_activity, $3, $4, $5 \
               FROM unnest($6::uuid[], $7::uuid[], $8::text[], $9::text[]) AS t(id, student_id, feedback, home_activity) \
             ON CONFLICT (school_id, id) DO NOTHING",
            &[
                (&req.actor.school_id, Type::UUID),
                (&term_id, Type::UUID),
                (&sheet_id, Type::UUID),
                (&from_photo, Type::BOOL),
                (&req.actor.membership_id, Type::UUID),
                (&ids, Type::UUID_ARRAY),
                (&students, Type::UUID_ARRAY),
                (&feedbacks, Type::TEXT_ARRAY),
                (&homes, Type::TEXT_ARRAY),
            ],
        )
        .await?;
    Ok(())
}

/// What a report or the roster computes its results from: the pupils' lessons, their missed days and
/// homework of `[from, to)` and the school's deduction, sent together in one round trip.
pub async fn results_of(tx: &impl GenericClient, students: &[Uuid], from: NaiveDate, to: NaiveDate) -> Result<Records> {
    let (lessons, days, homework, deduction) = tokio::try_join!(
        lessons_of(tx, students),
        absences_of(tx, students, from, to),
        homework_of(tx, students, from, to),
        deduction(tx)
    )?;
    Ok(Records { lessons, days, homework, deduction })
}

pub struct Records {
    /// Every current lesson, newest first, with its pupil.
    pub lessons: Vec<(Uuid, Entry)>,
    /// `(pupil, day, excused)`.
    pub days: Vec<(Uuid, NaiveDate, bool)>,
    pub homework: Vec<Homework>,
    /// Points per unexcused day.
    pub deduction: u32,
}

/// A group and its pupils on `on`, sent together; `None` for no such group of this school.
pub async fn group_roster(tx: &impl GenericClient, group: Uuid, on: NaiveDate) -> Result<Option<(GroupRow, Vec<RosterEntry>)>> {
    let (row, pupils) = tokio::try_join!(groups::get(tx, group, on), groups::roster(tx, group, on))?;
    Ok(row.map(|row| (row, pupils)))
}
