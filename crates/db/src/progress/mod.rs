//! Recitations, repetition assignments and practice (feature 029; data-model.md). Nothing is updated or
//! deleted: a correction is a new row and the newest one wins. Every write runs in the request's
//! transaction; corrections audit in it (FR-025). The caller has already asked the policy.
//!
//! The id of a new row comes from the client (FR-035). A write looks it up under the lesson's lock, before any
//! other check, and answers whether it added something: `false` is a repeated send of the same content.

mod goals;
mod homework;
mod report;

pub use goals::*;
pub use homework::*;
pub use report::*;

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use domain::attendance::Mark;
use domain::progress::{Interval, Kind, Lesson, MAX_GROUP, MAX_REPETITIONS, Preference, Unit, ends, missed_day};
use serde_json::{Value, json};
use tokio_postgres::error::SqlState;
use tokio_postgres::types::Type;
use tokio_postgres::{GenericClient, Row};
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::{Error, Result};

const ENTITY: &str = "progress_lesson";

pub mod actions {
    pub const CORRECTED: &str = "progress_lesson.corrected";
    /// Needs a reason (`audit::REASON_REQUIRED`).
    pub const VOIDED: &str = "progress_lesson.voided";
    /// Needs a reason.
    pub const PRACTICE_REVERSED: &str = "progress_practice.reversed";
    pub const UNIT_CHANGED: &str = "progress_unit.changed";
    pub const SETTINGS_CHANGED: &str = "progress_settings.changed";
    /// Needs a reason.
    pub const EXERCISE_WITHDRAWN: &str = "progress_exercise.withdrawn";
    /// Needs a reason.
    pub const HANDIN_REVERSED: &str = "progress_handin.reversed";
    pub const GOALS_CHANGED: &str = "progress_goals.changed";
}

/// The current version of one lesson.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub root_id: Uuid,
    pub lesson: Lesson,
    /// The sum of its practice.
    pub done: u32,
    pub corrected: bool,
}

#[derive(Debug)]
pub enum Refusal {
    /// No such lesson of this pupil, or a voided one.
    NotFound,
    /// The pupil missed that day (spec, edge cases).
    Absent,
    /// More than the assignment asks, or fewer than none.
    OutOfTarget,
    /// The id already names something else.
    Reused,
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        // The same id sent at once for two lessons: their locks differ, the key does not.
        if e.code() == Some(&SqlState::UNIQUE_VIOLATION) { Refusal::Reused } else { Refusal::Db(Error::Postgres(e)) }
    }
}

// $1 = the pupils, $2 = one root or null. The newest version of each lesson is picked before anything is
// filtered on it: a correction can move a lesson to another date.
const CURRENT: &str = "SELECT c.root_id, c.from_pos, c.to_pos, c.taught_on, c.kind, c.mark::int, c.errors::int, \
        c.prompts::int, c.target::int, c.id <> c.root_id, coalesce(p.done, 0), c.student_id \
   FROM (SELECT DISTINCT ON (root_id) * FROM progress_lessons \
          WHERE student_id = ANY($1) AND ($2::uuid IS NULL OR root_id = $2) \
          ORDER BY root_id, position DESC) c \
   LEFT JOIN LATERAL (SELECT sum(count)::int AS done FROM progress_practice WHERE lesson_root_id = c.root_id) p ON true \
  WHERE NOT c.voided \
  ORDER BY c.taught_on DESC, c.position DESC";

fn number(n: i32) -> u32 {
    u32::try_from(n).unwrap_or(0)
}

/// The lesson in columns 1 to 8 of a row.
fn lesson_in(r: &Row) -> Result<Lesson> {
    Ok(Lesson {
        passage: Interval { from: number(r.try_get(1)?), to: number(r.try_get(2)?) },
        taught_on: r.try_get(3)?,
        kind: Kind::parse(r.try_get(4)?).unwrap_or(Kind::New),
        mark: r.try_get::<_, Option<i32>>(5)?.map(number),
        errors: number(r.try_get(6)?),
        prompts: number(r.try_get(7)?),
        target: number(r.try_get(8)?),
    })
}

async fn current(tx: &impl GenericClient, students: &[Uuid], root: Option<Uuid>) -> Result<Vec<(Uuid, Entry)>> {
    let rows = tx.query_typed(CURRENT, &[(&students, Type::UUID_ARRAY), (&root, Type::UUID)]).await?;
    rows.iter()
        .map(|r| {
            let entry = Entry { root_id: r.try_get(0)?, lesson: lesson_in(r)?, corrected: r.try_get(9)?, done: number(r.try_get(10)?) };
            Ok((r.try_get(11)?, entry))
        })
        .collect()
}

/// Every current lesson of the pupil, newest first. One query: the list and the results both come from
/// it.
pub async fn lessons(tx: &impl GenericClient, student: Uuid) -> Result<Vec<Entry>> {
    Ok(current(tx, &[student], None).await?.into_iter().map(|(_, e)| e).collect())
}

/// The same for several pupils at once (the roster, one query), each with its pupil.
pub async fn lessons_of(tx: &impl GenericClient, students: &[Uuid]) -> Result<Vec<(Uuid, Entry)>> {
    current(tx, students, None).await
}

/// The days of `[from, to)` each pupil missed, oldest first, with whether each is excused (FR-011,
/// `domain::progress::missed_day`). The rule is asked of every submitted mark of a day, and the day counts
/// only once families can see all of them (004 FR-022). Cancelled sessions and unsubmitted registers are
/// not in the view.
pub async fn absences_of(tx: &impl GenericClient, students: &[Uuid], from: NaiveDate, to: NaiveDate) -> Result<Vec<(Uuid, NaiveDate, bool)>> {
    let rows = tx
        .query_typed(
            // Only days with an absence at all can count; the rule itself is applied below.
            "SELECT student_id, register_date, array_agg(effective_mark::text) FROM student_attendance_effective \
              WHERE student_id = ANY($1) AND register_date >= $2 AND register_date < $3 \
              GROUP BY student_id, register_date \
             HAVING bool_or(effective_mark IN ('absent', 'excused')) AND bool_and(released_at IS NOT NULL) \
              ORDER BY register_date",
            &[(&students, Type::UUID_ARRAY), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    let mut days = Vec::new();
    for r in &rows {
        let marks: Vec<String> = r.try_get(2)?;
        let marks: Vec<Mark> = marks.iter().filter_map(|m| Mark::ALL.into_iter().find(|k| k.as_str() == m)).collect();
        if let Some(excused) = missed_day(&marks) {
            days.push((r.try_get(0)?, r.try_get(1)?, excused));
        }
    }
    Ok(days)
}

/// One pupil's missed days.
pub async fn absences(tx: &impl GenericClient, student: Uuid, from: NaiveDate, to: NaiveDate) -> Result<Vec<(NaiveDate, bool)>> {
    Ok(absences_of(tx, &[student], from, to).await?.into_iter().map(|(_, day, excused)| (day, excused)).collect())
}

/// The same days counted, as `(excused, unexcused)`.
pub async fn absence_days(tx: &impl GenericClient, student: Uuid, from: NaiveDate, to: NaiveDate) -> Result<(u32, u32)> {
    let days = absences(tx, student, from, to).await?;
    let excused = days.iter().filter(|(_, e)| *e).count();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Ok((count(excused), count(days.len() - excused)))
}

/// The pupils who missed `on`, by the rule `insert` refuses with. Unlike `absences_of`, a mark counts before
/// families see it.
pub async fn absent_on(tx: &impl GenericClient, students: &[Uuid], on: NaiveDate) -> Result<HashSet<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT student_id FROM student_attendance_effective WHERE student_id = ANY($1) AND register_date = $2 \
              GROUP BY student_id HAVING bool_and(effective_mark IN ('absent', 'excused'))",
            &[(&students, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// Serialises the writes on one lesson, so two corrections or two additions cannot both pass the checks.
async fn lock(req: &Request<'_>, root: Uuid) -> Result<()> {
    req.tx
        .query_typed("SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6290))", &[(&root, Type::UUID)])
        .await?;
    Ok(())
}

/// Whether the row `id` is already there with this content; `Reused` when it holds anything else. `lesson` is
/// `None` for a void, which copies the lesson it ends.
async fn repeated(
    req: &Request<'_>,
    id: Uuid,
    student: Uuid,
    root: Uuid,
    lesson: Option<&Lesson>,
    reason: Option<&str>,
) -> std::result::Result<bool, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT root_id, from_pos, to_pos, taught_on, kind, mark::int, errors::int, prompts::int, target::int, \
                    student_id, voided, reason FROM progress_lessons WHERE id = $1",
            &[(&id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else { return Ok(false) };
    let same = (r.try_get::<_, Uuid>(0)?, r.try_get::<_, Uuid>(9)?, r.try_get::<_, bool>(10)?, r.try_get::<_, Option<&str>>(11)?)
        == (root, student, lesson.is_none(), reason);
    if same && (lesson.is_none() || lesson == Some(&lesson_in(r)?)) { Ok(true) } else { Err(Refusal::Reused) }
}

async fn existing(req: &Request<'_>, student: Uuid, root: Uuid) -> std::result::Result<Entry, Refusal> {
    current(&req.tx, &[student], Some(root)).await?.pop().map(|(_, e)| e).ok_or(Refusal::NotFound)
}

/// Inserts one version of a lesson, unless the pupil missed `taught_on`: every mark recorded that day is
/// absent or excused.
async fn insert(
    req: &Request<'_>,
    id: Uuid,
    root: Uuid,
    student: Uuid,
    lesson: &Lesson,
    reason: Option<&str>,
    voided: bool,
) -> std::result::Result<(), Refusal> {
    let small = |n: u32| i16::try_from(n).unwrap_or(i16::MAX);
    let position = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    let done = req
        .tx
        .execute_typed(
            "INSERT INTO progress_lessons (school_id, id, root_id, student_id, from_pos, to_pos, taught_on, kind, mark, \
                    errors, prompts, target, voided, reason, actor_membership_id) \
             SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15 \
              WHERE $13 OR NOT EXISTS (SELECT 1 FROM student_attendance_effective a \
                     WHERE a.student_id = $4 AND a.register_date = $7 \
                    HAVING bool_and(a.effective_mark IN ('absent', 'excused')))",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&root, Type::UUID),
                (&student, Type::UUID),
                (&position(lesson.passage.from), Type::INT4),
                (&position(lesson.passage.to), Type::INT4),
                (&lesson.taught_on, Type::DATE),
                (&lesson.kind.as_str(), Type::TEXT),
                (&lesson.mark.map(small), Type::INT2),
                (&small(lesson.errors), Type::INT2),
                (&small(lesson.prompts), Type::INT2),
                (&small(lesson.target), Type::INT2),
                (&voided, Type::BOOL),
                (&reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    if done == 0 { Err(Refusal::Absent) } else { Ok(()) }
}

/// A new recitation or assignment. `lesson` is already validated. Its id is its root.
pub async fn record(req: &Request<'_>, id: Uuid, student: Uuid, lesson: &Lesson) -> std::result::Result<bool, Refusal> {
    lock(req, id).await?;
    if repeated(req, id, student, id, Some(lesson), None).await? {
        return Ok(false);
    }
    insert(req, id, id, student, lesson, None, false).await?;
    Ok(true)
}

fn changes(mut event: AuditEvent, old: &Lesson, new: &Lesson) -> AuditEvent {
    // Surah:verse, which a person can read in the trail.
    let passage = |i: Interval| {
        let (a, b) = ends(i);
        json!(format!("{}:{} – {}:{}", a.surah, a.verse, b.surah, b.verse))
    };
    let fields: [(&str, Value, Value); 7] = [
        ("lesson_passage", passage(old.passage), passage(new.passage)),
        ("lesson_date", json!(old.taught_on.to_string()), json!(new.taught_on.to_string())),
        ("lesson_kind", json!(old.kind.as_str()), json!(new.kind.as_str())),
        ("memorization_mark", json!(old.mark), json!(new.mark)),
        ("lesson_errors", json!(old.errors), json!(new.errors)),
        ("lesson_prompts", json!(old.prompts), json!(new.prompts)),
        ("repetitions", json!(old.target), json!(new.target)),
    ];
    for (field, before, after) in fields {
        if before != after {
            event = event.change(field, before, after);
        }
    }
    event
}

/// Replaces what the lesson says, with a reason. The earlier row stays.
pub async fn correct(req: &Request<'_>, id: Uuid, student: Uuid, root: Uuid, lesson: &Lesson, reason: &str) -> std::result::Result<bool, Refusal> {
    lock(req, root).await?;
    if repeated(req, id, student, root, Some(lesson), Some(reason)).await? {
        return Ok(false);
    }
    let old = existing(req, student, root).await?;
    insert(req, id, root, student, lesson, Some(reason), false).await?;
    let event = changes(AuditEvent::new(actions::CORRECTED, ENTITY, root), &old.lesson, lesson).reason(reason);
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(true)
}

/// Takes a lesson out of every result, with a reason. The earlier rows stay.
pub async fn void(req: &Request<'_>, id: Uuid, student: Uuid, root: Uuid, reason: &str) -> std::result::Result<bool, Refusal> {
    lock(req, root).await?;
    if repeated(req, id, student, root, None, Some(reason)).await? {
        return Ok(false);
    }
    let old = existing(req, student, root).await?;
    insert(req, id, root, student, &old.lesson, Some(reason), true).await?;
    audit(&req.tx, req, req.request_id, &AuditEvent::new(actions::VOIDED, ENTITY, root).reason(reason)).await?;
    Ok(true)
}

/// Credits `count` more repetitions to an assignment, never beyond its target (FR-016); a negative
/// count takes some back and needs a reason.
pub async fn practise(
    req: &Request<'_>,
    id: Uuid,
    student: Uuid,
    root: Uuid,
    count: i32,
    practised_on: NaiveDate,
    reason: Option<&str>,
) -> std::result::Result<bool, Refusal> {
    lock(req, root).await?;
    let rows = req
        .tx
        .query_typed(
            "SELECT l.student_id = $2 AND p.lesson_root_id = $3 AND p.count = $4 AND p.practised_on = $5 AND p.reason IS NOT DISTINCT FROM $6 \
               FROM progress_practice p JOIN progress_lessons l ON l.school_id = p.school_id AND l.id = p.lesson_root_id WHERE p.id = $1",
            &[(&id, Type::UUID), (&student, Type::UUID), (&root, Type::UUID), (&count, Type::INT4), (&practised_on, Type::DATE), (&reason, Type::TEXT)],
        )
        .await?;
    match rows.first().map(|r| r.try_get(0)).transpose()? {
        Some(true) => return Ok(false),
        Some(false) => return Err(Refusal::Reused),
        None => {}
    }
    let entry = existing(req, student, root).await?;
    let limit = i64::from(entry.lesson.target.min(MAX_REPETITIONS));
    let after = i64::from(entry.done) + i64::from(count);
    if count == 0 || after < 0 || (count > 0 && after > limit) || (count < 0 && reason.is_none()) {
        return Err(Refusal::OutOfTarget);
    }
    let amount = i16::try_from(count).map_err(|_| Refusal::OutOfTarget)?;
    req.tx
        .execute_typed(
            "INSERT INTO progress_practice (school_id, id, lesson_root_id, count, practised_on, reason, actor_membership_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&root, Type::UUID),
                (&amount, Type::INT2),
                (&practised_on, Type::DATE),
                (&reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    if let Some(reason) = reason.filter(|_| count < 0) {
        let event = AuditEvent::new(actions::PRACTICE_REVERSED, ENTITY, root)
            .change("repetitions", json!(entry.done), json!(after))
            .reason(reason);
        audit(&req.tx, req, req.request_id, &event).await?;
    }
    Ok(true)
}

/// What a pupil's learning was set to: the unit, and where they start if someone said (061 FR-033).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub preference: Preference,
    pub start: Option<u32>,
}

/// The pupil's learning unit; `None` when nobody ever chose one (061 FR-031).
pub async fn preference(tx: &impl GenericClient, student: Uuid) -> Result<Option<Chosen>> {
    let rows = tx
        .query_typed(
            "SELECT unit::int, verse_group_size::int, start_pos FROM progress_preferences WHERE student_id = $1 ORDER BY position DESC LIMIT 1",
            &[(&student, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else { return Ok(None) };
    let unit = Unit::from_number(number(row.try_get(0)?)).unwrap_or_default();
    let start: Option<i32> = row.try_get(2)?;
    Ok(Some(Chosen { preference: Preference { unit, size: number(row.try_get(1)?) }, start: start.map(number) }))
}

/// Which of these pupils have no unit yet.
pub async fn without_unit(tx: &impl GenericClient, students: &[Uuid]) -> Result<Vec<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT s FROM unnest($1) s WHERE NOT EXISTS (SELECT FROM progress_preferences p WHERE p.student_id = s)",
            &[(&students, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows.iter().map(|r| r.try_get(0)).collect::<std::result::Result<_, _>>()?)
}

/// Sets one unit for the pupils who have none, leaving the others as they are (061 FR-032).
pub async fn set_missing_preference(req: &Request<'_>, students: &[Uuid], new: Preference, id: impl Fn() -> Uuid) -> Result<usize> {
    let missing = without_unit(&req.tx, students).await?;
    for student in &missing {
        set_preference(req, id(), *student, new, None).await?;
    }
    Ok(missing.len())
}

/// The unit and start of several pupils; one with no setting is left out.
pub async fn chosen_of(tx: &impl GenericClient, students: &[Uuid]) -> Result<HashMap<Uuid, Chosen>> {
    let rows = tx
        .query_typed(
            "SELECT DISTINCT ON (student_id) student_id, unit::int, verse_group_size::int, start_pos FROM progress_preferences \
              WHERE student_id = ANY($1) ORDER BY student_id, position DESC",
            &[(&students, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let unit = Unit::from_number(number(r.try_get(1)?)).unwrap_or_default();
            let start: Option<i32> = r.try_get(3)?;
            Ok((r.try_get(0)?, Chosen { preference: Preference { unit, size: number(r.try_get(2)?) }, start: start.map(number) }))
        })
        .collect()
}

/// One recitation typed from a sheet. Its id is its root, and is derived from what was posted, so the
/// same form sent twice records once.
pub struct SheetLesson {
    pub id: Uuid,
    pub student: Uuid,
    pub lesson: Lesson,
    /// The word it was graded with (061 FR-024); `None` for a typed mark or none.
    pub word: Option<&'static str>,
}

/// Every recitation of a sheet in one statement (061 research R9). The caller has checked the day's
/// attendance and validated each lesson.
pub async fn record_many(req: &Request<'_>, sheet: Uuid, from_photo: bool, rows: &[SheetLesson]) -> Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let small = |n: u32| i16::try_from(n).unwrap_or(i16::MAX);
    let position = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let students: Vec<Uuid> = rows.iter().map(|r| r.student).collect();
    let from: Vec<i32> = rows.iter().map(|r| position(r.lesson.passage.from)).collect();
    let to: Vec<i32> = rows.iter().map(|r| position(r.lesson.passage.to)).collect();
    let dates: Vec<NaiveDate> = rows.iter().map(|r| r.lesson.taught_on).collect();
    let kinds: Vec<&str> = rows.iter().map(|r| r.lesson.kind.as_str()).collect();
    let marks: Vec<Option<i16>> = rows.iter().map(|r| r.lesson.mark.map(small)).collect();
    let targets: Vec<i16> = rows.iter().map(|r| small(r.lesson.target)).collect();
    let words: Vec<Option<&str>> = rows.iter().map(|r| r.word).collect();
    req.tx
        .execute_typed(
            "INSERT INTO progress_lessons (school_id, id, root_id, student_id, from_pos, to_pos, taught_on, kind, mark, \
                    errors, prompts, target, voided, actor_membership_id, sheet_id, from_photo, grade_word) \
             SELECT $1, t.id, t.id, t.student, t.from_pos, t.to_pos, t.day, t.kind, t.mark, 0, 0, t.target, false, $2, $3, $4, t.word \
               FROM unnest($5, $6, $7, $8, $9, $10, $11, $12, $13) \
                    AS t (id, student, from_pos, to_pos, day, kind, mark, target, word) \
             ON CONFLICT DO NOTHING",
            &[
                (&req.actor.school_id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
                (&sheet, Type::UUID),
                (&from_photo, Type::BOOL),
                (&ids, Type::UUID_ARRAY),
                (&students, Type::UUID_ARRAY),
                (&from, Type::INT4_ARRAY),
                (&to, Type::INT4_ARRAY),
                (&dates, Type::DATE_ARRAY),
                (&kinds, Type::TEXT_ARRAY),
                (&marks, Type::INT2_ARRAY),
                (&targets, Type::INT2_ARRAY),
                (&words, Type::TEXT_ARRAY),
            ],
        )
        .await?;
    Ok(())
}

/// Repetitions done, `(id, lesson root, count)`, credited on `day`. The caller has checked each count
/// against what is left of the assignment.
pub async fn practise_many(req: &Request<'_>, sheet: Uuid, from_photo: bool, day: NaiveDate, rows: &[(Uuid, Uuid, u32)]) -> Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = rows.iter().map(|r| r.0).collect();
    let roots: Vec<Uuid> = rows.iter().map(|r| r.1).collect();
    let counts: Vec<i32> = rows.iter().map(|r| i32::try_from(r.2).unwrap_or(i32::MAX)).collect();
    req.tx
        .execute_typed(
            "INSERT INTO progress_practice (school_id, id, lesson_root_id, count, practised_on, actor_membership_id, sheet_id, from_photo) \
             SELECT $1, t.id, t.root, t.count, $2, $3, $4, $5 FROM unnest($6, $7, $8) AS t (id, root, count) \
             ON CONFLICT DO NOTHING",
            &[
                (&req.actor.school_id, Type::UUID),
                (&day, Type::DATE),
                (&req.actor.membership_id, Type::UUID),
                (&sheet, Type::UUID),
                (&from_photo, Type::BOOL),
                (&ids, Type::UUID_ARRAY),
                (&roots, Type::UUID_ARRAY),
                (&counts, Type::INT4_ARRAY),
            ],
        )
        .await?;
    Ok(())
}

/// The learning units of several pupils; one with no setting is left out.
pub async fn preferences(tx: &impl GenericClient, students: &[Uuid]) -> Result<HashMap<Uuid, Preference>> {
    let rows = tx
        .query_typed(
            "SELECT DISTINCT ON (student_id) student_id, unit::int, verse_group_size::int FROM progress_preferences \
              WHERE student_id = ANY($1) ORDER BY student_id, position DESC",
            &[(&students, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let unit = Unit::from_number(number(r.try_get(1)?)).unwrap_or_default();
            Ok((r.try_get(0)?, Preference { unit, size: number(r.try_get(2)?) }))
        })
        .collect()
}

/// What the class recitation sheet is built from, sent together: every lesson of the pupils, their learning
/// units and who missed `on`.
pub async fn sheet_of(tx: &impl GenericClient, students: &[Uuid], on: NaiveDate) -> Result<(Vec<(Uuid, Entry)>, HashMap<Uuid, Chosen>, HashSet<Uuid>)> {
    tokio::try_join!(lessons_of(tx, students), chosen_of(tx, students), absent_on(tx, students, on))
}

/// Sets the pupil's learning unit and audits the change (FR-025). Nothing recorded moves (FR-019).
/// A `start` of `None` keeps the one already set.
pub async fn set_preference(req: &Request<'_>, id: Uuid, student: Uuid, new: Preference, start: Option<u32>) -> Result<()> {
    set_preference_from(req, id, student, new, start, None).await
}

/// The same, typed from a start sheet (061 FR-018, 060 FR-024).
pub async fn set_preference_from(req: &Request<'_>, id: Uuid, student: Uuid, new: Preference, start: Option<u32>, sheet: Option<(Uuid, bool)>) -> Result<()> {
    let old = preference(&req.tx, student).await?;
    let start = start.or(old.and_then(|o| o.start));
    if old == Some(Chosen { preference: new, start }) {
        return Ok(());
    }
    let small = |n: u32| i16::try_from(n).unwrap_or(i16::MAX);
    req.tx
        .execute_typed(
            "INSERT INTO progress_preferences (school_id, id, student_id, unit, verse_group_size, actor_membership_id, start_pos, sheet_id, from_photo) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&student, Type::UUID),
                (&i16::from(new.unit.number()), Type::INT2),
                (&small(new.size.clamp(1, MAX_GROUP)), Type::INT2),
                (&req.actor.membership_id, Type::UUID),
                (&start.and_then(|s| i32::try_from(s).ok()), Type::INT4),
                (&sheet.map(|(id, _)| id), Type::UUID),
                (&sheet.is_some_and(|(_, from_photo)| from_photo), Type::BOOL),
            ],
        )
        .await?;
    let mut event = AuditEvent::new(actions::UNIT_CHANGED, "progress_preference", student);
    let before = old.map(|o| o.preference);
    if before.map(|p| p.unit) != Some(new.unit) {
        event = event.change("learning_unit", json!(before.map(|p| p.unit.as_str())), json!(new.unit.as_str()));
    }
    if before.map(|p| p.size) != Some(new.size) {
        event = event.change("verse_group_size", json!(before.map(|p| p.size)), json!(new.size));
    }
    if old.and_then(|o| o.start) != start {
        event = event.change("start", json!(old.and_then(|o| o.start)), json!(start));
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}
