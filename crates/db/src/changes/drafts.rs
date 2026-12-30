//! Drafted one-off changes (feature 003 US5 T097; data-model.md `Session change`; FR-014, FR-015; research
//! R5, R7).
//!
//! A change is a `session_changes` row in `draft`. It carries the new values (`after`) and a required
//! reason of 3 to 500 characters, and it touches no session until a changes publication applies it
//! ([`super::publish`]). [`check`] is the one validation: it runs when the draft is made and again at
//! publish, because a session can change in between (taught, cancelled by a holiday, started).
//!
//! - `room`, `time` and `teacher`: the session is editable (scheduled or changed, never locked or taught) and
//!   has not started; a time needs a valid range on the 5-minute step; a teacher needs a staff member
//!   active on the session's date; a room must exist and not be archived.
//! - `cancel`: the session is editable, past or not (the office may clear an outstanding register for a
//!   session that did not happen), and has no register marks (the port).
//! - `restore`: the session is cancelled by the office, has not started and was never locked or taught.
//! - `add`: an extra one-off session of a group that is not archived, on a date from today within the
//!   group's term, with the same teacher and room rules.
//!
//! A clash with another booking is not decided here: it is caught by the deferred constraints at publish
//! (research R3), where nothing is half applied.

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use domain::ports::RegisterMarksPort;
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::Kind;
use crate::context::Request;
use crate::sessions;
use crate::timetable::{Outcome, Refusal, name_of};
use crate::Result;

/// A drafted or published change, with the session it concerns as a page shows it.
#[derive(Clone, Debug)]
pub struct ChangeRow {
    pub id: Uuid,
    pub kind: Kind,
    pub session_id: Option<Uuid>,
    pub after: Value,
    pub reason: String,
    /// `draft`, `published` or `discarded`.
    pub status: String,
    pub publication_id: Option<Uuid>,
    pub created_by_name: String,
    pub created_at: DateTime<Utc>,
    pub group_id: Option<Uuid>,
    pub group_label: String,
    /// The session's date, or for an `add` the date typed.
    pub date: Option<NaiveDate>,
    /// The session's times now, or for an `add` the times typed.
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
}

impl ChangeRow {
    pub fn after_uuid(&self, key: &str) -> Option<Uuid> {
        self.after.get(key).and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok())
    }

    pub fn after_time(&self, key: &str) -> Option<NaiveTime> {
        self.after.get(key).and_then(Value::as_str).and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok())
    }
}

/// What a person asked for. Every field is already parsed; [`check`] decides whether it holds.
#[derive(Clone, Debug)]
pub struct NewChange {
    pub id: Uuid,
    pub kind: Kind,
    pub session_id: Option<Uuid>,
    pub reason: String,
    /// `room`: `Some(None)` clears the room.
    pub room_id: Option<Option<Uuid>>,
    /// `time`, and `add`.
    pub times: Option<(NaiveTime, NaiveTime)>,
    /// `teacher`: `Some(None)` leaves the session without a teacher.
    pub teacher_id: Option<Option<Uuid>>,
    /// `add`.
    pub group_id: Option<Uuid>,
    pub session_date: Option<NaiveDate>,
}

impl NewChange {
    /// The `after` object stored in the row (data-model.md `Session change.after`).
    pub fn after(&self) -> Value {
        let id_or_null = |v: &Option<Uuid>| v.map_or(Value::Null, |u| json!(u.to_string()));
        match self.kind {
            Kind::Room => json!({ "room_id": id_or_null(&self.room_id.flatten()) }),
            Kind::Time => {
                let (s, e) = self.times.unwrap_or_default();
                json!({ "start_time": domain::timetable::format_time(s), "end_time": domain::timetable::format_time(e) })
            }
            Kind::Teacher => json!({ "teacher_id": id_or_null(&self.teacher_id.flatten()) }),
            Kind::Cancel | Kind::Restore => json!({}),
            Kind::Add => {
                let (s, e) = self.times.unwrap_or_default();
                json!({
                    "group_id": id_or_null(&self.group_id),
                    "session_date": self.session_date.map(|d| d.to_string()),
                    "start_time": domain::timetable::format_time(s),
                    "end_time": domain::timetable::format_time(e),
                    "teacher_id": id_or_null(&self.teacher_id.flatten()),
                    "room_id": id_or_null(&self.room_id.flatten()),
                })
            }
        }
    }
}

const SELECT: &str = "SELECT c.id, c.kind::text, c.session_id, c.after, c.reason, c.status::text, c.publication_id, pn.name_ar, pn.name_latin, c.created_at, \
        COALESCE(s.group_id, NULLIF(c.after->>'group_id', '')::uuid), g.label, \
        COALESCE(s.session_date, NULLIF(c.after->>'session_date', '')::date), \
        COALESCE(s.start_time, NULLIF(c.after->>'start_time', '')::time), COALESCE(s.end_time, NULLIF(c.after->>'end_time', '')::time) \
   FROM session_changes c \
   LEFT JOIN sessions s ON s.school_id = c.school_id AND s.id = c.session_id \
   LEFT JOIN groups g ON g.school_id = c.school_id AND g.id = COALESCE(s.group_id, NULLIF(c.after->>'group_id', '')::uuid) \
   LEFT JOIN memberships m ON m.school_id = c.school_id AND m.id = c.created_by \
   LEFT JOIN persons pn ON pn.school_id = m.school_id AND pn.id = m.person_id";

fn row_of(r: &tokio_postgres::Row) -> Result<ChangeRow> {
    let kind: String = r.try_get(1)?;
    Ok(ChangeRow {
        id: r.try_get(0)?,
        kind: Kind::parse(&kind).ok_or_else(|| crate::Error::Data(format!("an unknown change kind `{kind}`")))?,
        session_id: r.try_get(2)?,
        after: r.try_get(3)?,
        reason: r.try_get(4)?,
        status: r.try_get(5)?,
        publication_id: r.try_get(6)?,
        created_by_name: name_of(r.try_get(7)?, r.try_get(8)?),
        created_at: r.try_get(9)?,
        group_id: r.try_get(10)?,
        group_label: r.try_get::<_, Option<String>>(11)?.unwrap_or_default(),
        date: r.try_get(12)?,
        start: r.try_get(13)?,
        end: r.try_get(14)?,
    })
}

/// One change.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<ChangeRow>> {
    let rows = tx.query_typed(&format!("{SELECT} WHERE c.id = $1"), &[(&id, Type::UUID)]).await?;
    rows.first().map(row_of).transpose()
}

/// The changes of a status (`None`: every status), newest first, `limit` of them from `offset`.
pub async fn list(tx: &impl GenericClient, status: Option<&str>, limit: i64, offset: i64) -> Result<Vec<ChangeRow>> {
    let rows = tx
        .query_typed(
            &format!("{SELECT} WHERE ($1::text IS NULL OR c.status::text = $1) ORDER BY c.created_at DESC, c.id LIMIT $2 OFFSET $3"),
            &[(&status, Type::TEXT), (&limit, Type::INT8), (&offset, Type::INT8)],
        )
        .await?;
    rows.iter().map(row_of).collect()
}

/// How many drafts wait to be published: `(session changes, calendar exceptions)`, for the count badge.
pub async fn draft_counts(tx: &impl GenericClient) -> Result<(i64, i64)> {
    let rows = tx
        .query_typed(
            "SELECT (SELECT count(*) FROM session_changes WHERE status = 'draft'), (SELECT count(*) FROM calendar_exceptions WHERE status = 'draft')",
            &[],
        )
        .await?;
    Ok((rows[0].try_get(0)?, rows[0].try_get(1)?))
}

/// A room that exists in the school and is not archived.
async fn room_usable(tx: &impl GenericClient, room: Uuid) -> Result<bool> {
    let rows = tx
        .query_typed("SELECT EXISTS (SELECT 1 FROM rooms WHERE id = $1 AND archived_at IS NULL)", &[(&room, Type::UUID)])
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// A staff member active on `date`: `Ok(true)`, a stint that does not cover it: `Ok(false)`; `None` when
/// there is no such staff member.
async fn staff_active_on(tx: &impl GenericClient, staff: Uuid, date: NaiveDate) -> Result<Option<bool>> {
    let rows = tx
        .query_typed(
            "SELECT starts_on <= $2 AND (ends_on IS NULL OR $2 < ends_on) FROM staff WHERE id = $1",
            &[(&staff, Type::UUID), (&date, Type::DATE)],
        )
        .await?;
    rows.first().map(|r| r.try_get(0)).transpose().map_err(Into::into)
}

/// The group of an `add`: not archived, with its term's dates.
async fn group_term(tx: &impl GenericClient, group: Uuid) -> Result<Option<(bool, NaiveDate, NaiveDate)>> {
    let rows = tx
        .query_typed(
            "SELECT g.archived_at IS NOT NULL, g.active_from, g.active_until FROM groups g WHERE g.id = $1",
            &[(&group, Type::UUID)],
        )
        .await?;
    rows.first().map(|r| Ok((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?))).transpose()
}

/// Validates a change against the database as it is now: see the module docs. `session` is the id of the
/// session of a change that has one; `after` the stored object. Returns the first refusal.
pub async fn check(tx: &impl GenericClient, marks: &impl RegisterMarksPort, kind: Kind, session: Option<Uuid>, after: &Value) -> Outcome<()> {
    let uuid_of = |key: &str| after.get(key).and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok());
    let room_of = || -> Option<Uuid> { uuid_of("room_id") };
    if kind == Kind::Add {
        let group = uuid_of("group_id").ok_or(Refusal::Invalid("group_id", "validation-required"))?;
        let date = after
            .get("session_date")
            .and_then(Value::as_str)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .ok_or(Refusal::Invalid("session_date", "validation-required"))?;
        let (Some(start), Some(end)) = (after.get("start_time").and_then(Value::as_str), after.get("end_time").and_then(Value::as_str)) else {
            return Err(Refusal::Invalid("start_time", "validation-required"));
        };
        domain::timetable::slot_times(start, end).map_err(|(field, key)| Refusal::Invalid(field, key))?;
        let (archived, starts, ends) = group_term(tx, group).await?.ok_or(Refusal::UnknownReference("group_id"))?;
        if archived {
            return Err(Refusal::GroupArchived);
        }
        let today = crate::timetable::local_today(tx).await?;
        if date < today {
            return Err(Refusal::EffectiveDateInPast);
        }
        if date < starts || date >= ends {
            return Err(Refusal::Invalid("session_date", "changes-error-outside-term"));
        }
        if let Some(teacher) = uuid_of("teacher_id") {
            match staff_active_on(tx, teacher, date).await? {
                None => return Err(Refusal::UnknownReference("teacher_id")),
                Some(false) => return Err(Refusal::TeacherInactive),
                Some(true) => {}
            }
        }
        if let Some(room) = room_of()
            && !room_usable(tx, room).await?
        {
            return Err(Refusal::UnknownReference("room_id"));
        }
        return Ok(());
    }

    let id = session.ok_or(Refusal::NotFound)?;
    let state = sessions::state(tx, id, false).await?.ok_or(Refusal::NotFound)?;
    match kind {
        Kind::Room | Kind::Time | Kind::Teacher => {
            if !state.editable() || !state.not_started {
                return Err(Refusal::SessionNotEditable);
            }
        }
        Kind::Cancel => {
            if !state.editable() {
                return Err(Refusal::SessionNotEditable);
            }
            match marks.has_marks(id).await {
                Ok(false) => {}
                Ok(true) => return Err(Refusal::SessionHasMarks),
                Err(e) => return Err(Refusal::Db(crate::Error::Data(format!("{e:?}")))),
            }
        }
        Kind::Restore => {
            if state.status != "cancelled" || state.cancel_reason.as_deref() != Some("office") || state.locked || state.taught || !state.not_started {
                return Err(Refusal::SessionNotEditable);
            }
        }
        Kind::Add => unreachable!("handled above"),
    }
    match kind {
        Kind::Room => {
            if let Some(room) = room_of()
                && !room_usable(tx, room).await?
            {
                return Err(Refusal::UnknownReference("room_id"));
            }
        }
        Kind::Time => {
            let (Some(start), Some(end)) = (after.get("start_time").and_then(Value::as_str), after.get("end_time").and_then(Value::as_str)) else {
                return Err(Refusal::Invalid("start_time", "validation-required"));
            };
            domain::timetable::slot_times(start, end).map_err(|(field, key)| Refusal::Invalid(field, key))?;
            // 039 R3: only an extra session's date moves, never to the past.
            if let Some(date) = after.get("session_date") {
                let date = date.as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).ok_or(Refusal::Invalid("session_date", "validation-required"))?;
                let extra = tx.query_typed("SELECT EXISTS (SELECT 1 FROM extra_sessions WHERE session_id = $1)", &[(&id, Type::UUID)]).await?;
                if !extra[0].try_get::<_, bool>(0)? {
                    return Err(Refusal::Invalid("session_date", "validation-choice-invalid"));
                }
                if date < crate::timetable::local_today(tx).await? {
                    return Err(Refusal::EffectiveDateInPast);
                }
            }
        }
        Kind::Teacher => {
            if let Some(teacher) = uuid_of("teacher_id") {
                match staff_active_on(tx, teacher, state.session_date).await? {
                    None => return Err(Refusal::UnknownReference("teacher_id")),
                    Some(false) => return Err(Refusal::TeacherInactive),
                    Some(true) => {}
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// The change asks for what the session already has (FR-024).
fn same_value(new: &NewChange, now: &sessions::SessionState) -> bool {
    match new.kind {
        Kind::Room => new.room_id == Some(now.room_id),
        Kind::Teacher => new.teacher_id == Some(now.teacher_id),
        Kind::Time => new.times == Some((now.start_time, now.end_time)),
        Kind::Cancel | Kind::Restore | Kind::Add => false,
    }
}

/// Drafts a change; one that would change nothing is refused (FR-024). The reason is checked by the caller (`domain::groups::reason`); the database repeats
/// the 3 to 500 characters.
pub async fn create(req: &Request<'_>, marks: &impl RegisterMarksPort, new: &NewChange) -> Outcome<ChangeRow> {
    let after = new.after();
    check(&req.tx, marks, new.kind, new.session_id, &after).await?;
    if let Some(session) = new.session_id
        && let Some(now) = sessions::state(&req.tx, session, false).await?
        && same_value(new, &now)
    {
        return Err(Refusal::Invalid("kind", "changes-error-nothing"));
    }
    let kind = new.kind.as_str();
    req.tx
        .execute_typed(
            "INSERT INTO session_changes (id, school_id, kind, session_id, after, reason, created_by) \
             VALUES ($1, $2, $3::text::change_kind, $4, $5, $6, $7)",
            &[
                (&new.id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&kind, Type::TEXT),
                (&new.session_id, Type::UUID),
                (&after, Type::JSONB),
                (&new.reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    get(&req.tx, new.id).await?.ok_or(Refusal::NotFound)
}

/// Throws a draft away. Only a draft: a published change is never edited (undoing one is a new change).
pub async fn discard(req: &Request<'_>, id: Uuid) -> Outcome<ChangeRow> {
    let row = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if row.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    req.tx.execute_typed("UPDATE session_changes SET status = 'discarded' WHERE id = $1 AND status = 'draft'", &[(&id, Type::UUID)]).await?;
    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}
