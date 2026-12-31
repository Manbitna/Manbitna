//! A group's exercises and the pupils' hand-ins (feature 029, FR-026, FR-027). Append-only. Homework
//! changes completion only, never a grade.

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::actions;
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

const ENTITY: &str = "progress_exercise";

/// The current version of one exercise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exercise {
    pub root_id: Uuid,
    pub title: String,
    pub subject: String,
    pub due_on: NaiveDate,
}

/// The exercises of a group that are not withdrawn, latest due first.
pub async fn exercises(tx: &impl GenericClient, group: Uuid) -> Result<Vec<Exercise>> {
    let rows = tx
        .query_typed(
            "SELECT root_id, title, subject, due_on FROM ( \
                 SELECT DISTINCT ON (root_id) * FROM progress_exercises WHERE group_id = $1 \
                  ORDER BY root_id, position DESC) e \
              WHERE NOT withdrawn ORDER BY due_on DESC, position DESC",
            &[(&group, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| Ok(Exercise { root_id: r.try_get(0)?, title: r.try_get(1)?, subject: r.try_get(2)?, due_on: r.try_get(3)? }))
        .collect()
}

/// One exercise as one pupil has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Homework {
    pub student: Uuid,
    pub title: String,
    pub subject: String,
    pub due_on: NaiveDate,
    pub received: bool,
}

/// What these pupils were set with a due date in `[from, to)`: the exercises of the groups each was in on
/// that date, latest first.
pub async fn homework_of(tx: &impl GenericClient, students: &[Uuid], from: NaiveDate, to: NaiveDate) -> Result<Vec<Homework>> {
    let rows = tx
        .query_typed(
            "SELECT en.student_id, e.title, e.subject, e.due_on, coalesce(h.received, false) \
               FROM (SELECT DISTINCT ON (root_id) * FROM progress_exercises \
                      WHERE group_id IN (SELECT group_id FROM group_enrolments WHERE student_id = ANY($1)) \
                      ORDER BY root_id, position DESC) e \
               JOIN group_enrolments en ON en.school_id = e.school_id AND en.group_id = e.group_id \
                    AND en.starts_on <= e.due_on AND (en.ends_on IS NULL OR e.due_on < en.ends_on) \
               LEFT JOIN LATERAL (SELECT received FROM progress_handins \
                      WHERE exercise_root_id = e.root_id AND student_id = en.student_id \
                      ORDER BY position DESC LIMIT 1) h ON true \
              WHERE en.student_id = ANY($1) AND NOT e.withdrawn AND e.due_on >= $2 AND e.due_on < $3 \
              ORDER BY e.due_on DESC, e.position DESC",
            &[(&students, Type::UUID_ARRAY), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| Ok(Homework { student: r.try_get(0)?, title: r.try_get(1)?, subject: r.try_get(2)?, due_on: r.try_get(3)?, received: r.try_get(4)? }))
        .collect()
}

/// The pupils whose current hand-in of this exercise is received.
pub async fn received(tx: &impl GenericClient, exercise: Uuid) -> Result<Vec<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT student_id FROM (SELECT DISTINCT ON (student_id) student_id, received FROM progress_handins \
                  WHERE exercise_root_id = $1 ORDER BY student_id, position DESC) h WHERE received",
            &[(&exercise, Type::UUID)],
        )
        .await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// A new exercise of a group; `title` and `subject` are already validated. Its id is its root.
pub async fn create(req: &Request<'_>, id: Uuid, group: Uuid, title: &str, subject: &str, due_on: NaiveDate) -> Result<()> {
    req.tx
        .execute_typed(
            "INSERT INTO progress_exercises (school_id, id, root_id, group_id, title, subject, due_on, actor_membership_id) \
             VALUES ($1, $2, $2, $3, $4, $5, $6, $7)",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&group, Type::UUID),
                (&title, Type::TEXT),
                (&subject, Type::TEXT),
                (&due_on, Type::DATE),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

/// Takes an exercise of this group out of every report, with a reason. `false` when the group has none.
pub async fn withdraw(req: &Request<'_>, id: Uuid, group: Uuid, exercise: Uuid, reason: &str) -> Result<bool> {
    lock(req, exercise).await?;
    let done = req
        .tx
        .execute_typed(
            "INSERT INTO progress_exercises (school_id, id, root_id, group_id, title, subject, due_on, withdrawn, reason, actor_membership_id) \
             SELECT school_id, $1, root_id, group_id, title, subject, due_on, true, $4, $5 FROM ( \
                 SELECT * FROM progress_exercises WHERE root_id = $2 AND group_id = $3 ORDER BY position DESC LIMIT 1) e \
              WHERE NOT withdrawn",
            &[(&id, Type::UUID), (&exercise, Type::UUID), (&group, Type::UUID), (&reason, Type::TEXT), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    if done == 0 {
        return Ok(false);
    }
    audit(&req.tx, req, req.request_id, &AuditEvent::new(actions::EXERCISE_WITHDRAWN, ENTITY, exercise).reason(reason)).await?;
    Ok(true)
}

/// Records that the pupil handed the exercise in, or takes that back with a reason. Nothing is written
/// when it would change nothing, when the exercise is not a current one of this group, or when the pupil
/// was not in the group on the due date.
pub async fn hand_in(req: &Request<'_>, id: Uuid, group: Uuid, exercise: Uuid, student: Uuid, undo: Option<&str>) -> Result<bool> {
    lock(req, exercise).await?;
    let received = undo.is_none();
    let done = req
        .tx
        .execute_typed(
            "INSERT INTO progress_handins (school_id, id, exercise_root_id, student_id, received, reason, actor_membership_id) \
             SELECT e.school_id, $1, e.root_id, $4, $5, $6, $7 FROM ( \
                 SELECT * FROM progress_exercises WHERE root_id = $2 AND group_id = $3 ORDER BY position DESC LIMIT 1) e \
              WHERE NOT e.withdrawn \
                AND EXISTS (SELECT 1 FROM group_enrolments en WHERE en.group_id = e.group_id AND en.student_id = $4 \
                        AND en.starts_on <= e.due_on AND (en.ends_on IS NULL OR e.due_on < en.ends_on)) \
                AND $5 IS DISTINCT FROM coalesce((SELECT received FROM progress_handins \
                        WHERE exercise_root_id = e.root_id AND student_id = $4 ORDER BY position DESC LIMIT 1), false)",
            &[
                (&id, Type::UUID),
                (&exercise, Type::UUID),
                (&group, Type::UUID),
                (&student, Type::UUID),
                (&received, Type::BOOL),
                (&undo, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    if done == 0 {
        return Ok(false);
    }
    if let Some(reason) = undo {
        audit(&req.tx, req, req.request_id, &AuditEvent::new(actions::HANDIN_REVERSED, ENTITY, exercise).reason(reason)).await?;
    }
    Ok(true)
}

/// Serialises the writes on one exercise, so a hand-in cannot slip past a withdrawal.
async fn lock(req: &Request<'_>, exercise: Uuid) -> Result<()> {
    req.tx.query_typed("SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6292))", &[(&exercise, Type::UUID)]).await?;
    Ok(())
}

/// A new exercise entered from a paper sheet (061 US5).
#[derive(Clone, Debug)]
pub struct SheetExercise {
    pub id: Uuid,
    pub title: String,
    pub subject: String,
    pub due_on: NaiveDate,
}

/// Creates new exercises of a group from a paper sheet in one statement.
pub async fn create_from_sheet(req: &Request<'_>, sheet_id: Uuid, from_photo: bool, group: Uuid, items: &[SheetExercise]) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = items.iter().map(|i| i.id).collect();
    let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
    let subjects: Vec<&str> = items.iter().map(|i| i.subject.as_str()).collect();
    let dues: Vec<NaiveDate> = items.iter().map(|i| i.due_on).collect();
    req.tx
        .execute_typed(
            "INSERT INTO progress_exercises (school_id, id, root_id, group_id, title, subject, due_on, sheet_id, from_photo, actor_membership_id) \
             SELECT $1, t.id, t.id, $2, t.title, t.subject, t.due_on, $3, $4, $5 \
               FROM unnest($6::uuid[], $7::text[], $8::text[], $9::date[]) AS t(id, title, subject, due_on) \
             ON CONFLICT (school_id, id) DO NOTHING",
            &[
                (&req.actor.school_id, Type::UUID),
                (&group, Type::UUID),
                (&sheet_id, Type::UUID),
                (&from_photo, Type::BOOL),
                (&req.actor.membership_id, Type::UUID),
                (&ids, Type::UUID_ARRAY),
                (&titles, Type::TEXT_ARRAY),
                (&subjects, Type::TEXT_ARRAY),
                (&dues, Type::DATE_ARRAY),
            ],
        )
        .await?;
    Ok(())
}

/// Records multiple hand-ins from a paper sheet in one statement. Each item is `(id, exercise_root_id, student_id)`.
/// Skips withdrawn exercises, pupils not enrolled on the due date, and already-received hand-ins.
pub async fn hand_in_many(req: &Request<'_>, sheet_id: Uuid, from_photo: bool, group: Uuid, items: &[(Uuid, Uuid, Uuid)]) -> Result<u64> {
    if items.is_empty() {
        return Ok(0);
    }
    let ids: Vec<Uuid> = items.iter().map(|(id, _, _)| *id).collect();
    let exercises: Vec<Uuid> = items.iter().map(|(_, ex, _)| *ex).collect();
    let students: Vec<Uuid> = items.iter().map(|(_, _, st)| *st).collect();
    let done = req
        .tx
        .execute_typed(
            "INSERT INTO progress_handins (school_id, id, exercise_root_id, student_id, received, sheet_id, from_photo, actor_membership_id) \
             SELECT $1, t.id, e.root_id, t.student_id, true, $3, $4, $5 \
               FROM unnest($6::uuid[], $7::uuid[], $8::uuid[]) AS t(id, exercise_root_id, student_id) \
               JOIN LATERAL ( \
                   SELECT * FROM progress_exercises \
                    WHERE root_id = t.exercise_root_id AND group_id = $2 \
                    ORDER BY position DESC LIMIT 1 \
               ) e ON NOT e.withdrawn \
              WHERE EXISTS (SELECT 1 FROM group_enrolments en WHERE en.school_id = e.school_id AND en.group_id = e.group_id AND en.student_id = t.student_id \
                        AND en.starts_on <= e.due_on AND (en.ends_on IS NULL OR e.due_on < en.ends_on)) \
                AND NOT coalesce((SELECT received FROM progress_handins \
                        WHERE exercise_root_id = e.root_id AND student_id = t.student_id ORDER BY position DESC LIMIT 1), false) \
             ON CONFLICT (school_id, id) DO NOTHING",
            &[
                (&req.actor.school_id, Type::UUID),
                (&group, Type::UUID),
                (&sheet_id, Type::UUID),
                (&from_photo, Type::BOOL),
                (&req.actor.membership_id, Type::UUID),
                (&ids, Type::UUID_ARRAY),
                (&exercises, Type::UUID_ARRAY),
                (&students, Type::UUID_ARRAY),
            ],
        )
        .await?;
    Ok(done)
}

/// All `(exercise_root_id, student_id)` pairs whose current hand-in is received across `exercises`.
pub async fn received_of(tx: &impl GenericClient, exercises: &[Uuid]) -> Result<Vec<(Uuid, Uuid)>> {
    if exercises.is_empty() {
        return Ok(Vec::new());
    }
    let rows = tx
        .query_typed(
            "SELECT exercise_root_id, student_id FROM ( \
                 SELECT DISTINCT ON (exercise_root_id, student_id) exercise_root_id, student_id, received \
                   FROM progress_handins WHERE exercise_root_id = ANY($1) \
                  ORDER BY exercise_root_id, student_id, position DESC \
             ) h WHERE received",
            &[(&exercises, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect()
}
