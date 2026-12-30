//! Editing and cancelling an extra session before it starts (FR-025 to FR-027; research R3, R5, R6).
//!
//! Date, time, room and teacher change through published 003 changes (`time` carries `session_date` for an
//! extra session; `room`; `teacher`, the direction only), each marked `extra` so the reason may be empty.
//! Type and note change on `extra_sessions`. Every edit re-runs the check (FR-025), writes an `edited`
//! history row with the fields before and after, and a 001 audit event. A cancel goes through
//! `db::sessions::cancel` (reason `teacher` or `office`, the optional reason as its note). A teacher's edit
//! or cancel moves `review_reset_at`, so the session is unseen again for the whole direction (FR-021).
//! Date, time, room and cancel changes are announced to the families by the outbox triggers (FR-030, FR-031).

use chrono::{NaiveDate, NaiveTime};
use domain::extra_sessions::Channel;
use domain::extra_sessions::edit::{self as rules, Asked, Facts};
use serde_json::{Map, Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::check::{self, Input};
use super::{Outcome, Refusal, actions, events, is_office, new_ids, staff_of_person, types};
use crate::audit::{AuditEvent, audit};
use crate::changes::publish::{self, ChangeSet};
use crate::context::Request;
use crate::registers::{RegisterMarks, has_marks};
use crate::relationships::teacher::reaches_group;
use crate::sessions::{self, CancelReason};

/// The session and its extra row, as the rules need them.
#[derive(Clone, Debug)]
pub struct Current {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub room_id: Option<Uuid>,
    pub teacher_id: Option<Uuid>,
    pub type_id: Uuid,
    pub note: Option<String>,
    pub added_by: Uuid,
    pub state: sessions::SessionState,
}

/// Reads an extra session, locking the session row when `lock`.
pub async fn current(tx: &impl GenericClient, session_id: Uuid, lock: bool) -> crate::Result<Option<Current>> {
    let Some(state) = sessions::state(tx, session_id, lock).await? else {
        return Ok(None);
    };
    let rows = tx
        .query_typed("SELECT type_id, note, added_by FROM extra_sessions WHERE session_id = $1", &[(&session_id, Type::UUID)])
        .await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    Ok(Some(Current {
        session_id,
        group_id: state.group_id,
        date: state.session_date,
        start: state.start_time,
        end: state.end_time,
        room_id: state.room_id,
        teacher_id: state.teacher_id,
        type_id: r.try_get(0)?,
        note: r.try_get(1)?,
        added_by: r.try_get(2)?,
        state,
    }))
}

/// The rule facts of the actor for this session.
pub async fn facts(req: &Request<'_>, cur: &Current) -> crate::Result<Facts> {
    let office = is_office(req);
    let marks = has_marks(&req.tx, cur.session_id).await?;
    let (actor_is_teacher, actor_assigned) = if office {
        (false, false)
    } else {
        let me = staff_of_person(&req.tx, req.actor.person_id, cur.date).await?;
        (me.is_some() && me == cur.teacher_id, reaches_group(&req.tx, req.actor.person_id, cur.group_id, cur.date).await)
    };
    Ok(Facts {
        status_editable: cur.state.editable(),
        not_started: cur.state.not_started,
        has_marks: marks,
        office,
        added_by_actor: cur.added_by == req.actor.membership_id,
        actor_is_teacher,
        actor_assigned,
    })
}

/// What an edit asks; `None` keeps the field.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub date: Option<NaiveDate>,
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
    /// `Some(None)`: «بلا غرفة».
    pub room_id: Option<Option<Uuid>>,
    pub teacher_id: Option<Uuid>,
    pub type_id: Option<Uuid>,
    /// `Some(None)` clears the note.
    pub note: Option<Option<String>>,
    pub reason: Option<String>,
}

fn refusal(r: rules::Refusal) -> Refusal {
    match r {
        rules::Refusal::NotYours => Refusal::NotReachable,
        rules::Refusal::NotEditable | rules::Refusal::FieldFixed => Refusal::NotEditable,
    }
}

async fn insert_change(req: &Request<'_>, id: Uuid, kind: &str, session_id: Uuid, after: &Value, reason: &str) -> crate::Result<()> {
    req.tx
        .execute_typed(
            "INSERT INTO session_changes (id, school_id, kind, session_id, after, reason, created_by) \
             VALUES ($1, (SELECT app.current_school_id()), $2::text::change_kind, $3, $4, $5, $6)",
            &[
                (&id, Type::UUID),
                (&kind, Type::TEXT),
                (&session_id, Type::UUID),
                (after, Type::JSONB),
                (&reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

/// Edits the session. Nothing that is unchanged is written; an edit that changes nothing is a no-op.
pub async fn edit(req: &Request<'_>, channel: Channel, session_id: Uuid, ch: &Change) -> Outcome<()> {
    let cur = current(&req.tx, session_id, true).await?.ok_or(Refusal::NotFound)?;
    let f = facts(req, &cur).await?;
    let teacher_changes = ch.teacher_id.is_some_and(|t| Some(t) != cur.teacher_id);
    rules::may_change(f, Asked { teacher: teacher_changes, group: false }).map_err(refusal)?;

    let date = ch.date.unwrap_or(cur.date);
    let start = ch.start.unwrap_or(cur.start);
    let end = ch.end.unwrap_or(cur.end);
    let room = ch.room_id.unwrap_or(cur.room_id);
    let teacher = if teacher_changes { ch.teacher_id } else { cur.teacher_id };
    if teacher.is_none() {
        return Err(Refusal::Invalid("teacher_id", "extra-error-teacher-required"));
    }
    let when_changes = date != cur.date || start != cur.start || end != cur.end;
    let room_changes = room != cur.room_id;
    let type_changes = ch.type_id.is_some_and(|t| t != cur.type_id);
    let note_changes = ch.note.as_ref().is_some_and(|n| *n != cur.note);

    if !f.office && date != cur.date && !reaches_group(&req.tx, req.actor.person_id, cur.group_id, date).await {
        return Err(Refusal::NotReachable);
    }
    if let Some(t) = ch.type_id.filter(|_| type_changes) {
        let row = types::get(&req.tx, t).await?.ok_or(Refusal::Invalid("type_id", "validation-choice-invalid"))?;
        if !row.active {
            return Err(Refusal::TypeInactive);
        }
    }
    if when_changes || room_changes || teacher_changes {
        let checked = check::run(&req.tx, &Input { group_id: cur.group_id, date, start, end, teacher_id: teacher, room_id: room, ignore: Some(session_id) }).await?;
        if checked.blocked() {
            return Err(Refusal::Blocked(checked));
        }
    }

    let reason = ch.reason.clone().unwrap_or_default();
    let mut before = Map::new();
    let mut after_fields = Map::new();
    let mut change_ids = Vec::new();
    let [publication_id, time_id, room_id, teacher_id] = new_ids::<4>(&req.tx).await?;
    let hhmm = domain::timetable::format_time;
    if when_changes {
        let mut after = json!({ "start_time": hhmm(start), "end_time": hhmm(end), "extra": true });
        if date != cur.date {
            after["session_date"] = json!(date.to_string());
        }
        insert_change(req, time_id, "time", session_id, &after, &reason).await?;
        change_ids.push(time_id);
        before.insert("date".into(), json!(cur.date.to_string()));
        before.insert("start".into(), json!(hhmm(cur.start)));
        before.insert("end".into(), json!(hhmm(cur.end)));
        after_fields.insert("date".into(), json!(date.to_string()));
        after_fields.insert("start".into(), json!(hhmm(start)));
        after_fields.insert("end".into(), json!(hhmm(end)));
    }
    if room_changes {
        let after = json!({ "room_id": room.map(|r| r.to_string()), "extra": true });
        insert_change(req, room_id, "room", session_id, &after, &reason).await?;
        change_ids.push(room_id);
        before.insert("room_id".into(), json!(cur.room_id.map(|r| r.to_string())));
        after_fields.insert("room_id".into(), json!(room.map(|r| r.to_string())));
    }
    if teacher_changes {
        let after = json!({ "teacher_id": teacher.map(|r| r.to_string()), "extra": true });
        insert_change(req, teacher_id, "teacher", session_id, &after, &reason).await?;
        change_ids.push(teacher_id);
        before.insert("teacher_id".into(), json!(cur.teacher_id.map(|r| r.to_string())));
        after_fields.insert("teacher_id".into(), json!(teacher.map(|r| r.to_string())));
    }
    if !change_ids.is_empty() {
        let today = crate::timetable::today(req).await?;
        let marks = RegisterMarks::new(&req.tx);
        publish::publish(req, &marks, publication_id, today, &ChangeSet { session_changes: change_ids.clone(), exceptions: Vec::new() }).await?;
    }
    if type_changes || note_changes {
        let new_type = ch.type_id.unwrap_or(cur.type_id);
        let new_note = ch.note.clone().unwrap_or(cur.note.clone());
        req.tx
            .execute_typed(
                "UPDATE extra_sessions SET type_id = $2, note = $3, updated_at = now() WHERE session_id = $1",
                &[(&session_id, Type::UUID), (&new_type, Type::UUID), (&new_note, Type::TEXT)],
            )
            .await?;
        if type_changes {
            before.insert("type_id".into(), json!(cur.type_id.to_string()));
            after_fields.insert("type_id".into(), json!(new_type.to_string()));
        }
        if note_changes {
            before.insert("note".into(), json!(cur.note));
            after_fields.insert("note".into(), json!(new_note));
        }
    }
    if before.is_empty() {
        return Ok(());
    }
    if !f.office {
        req.tx
            .execute_typed("UPDATE extra_sessions SET review_reset_at = now(), updated_at = now() WHERE session_id = $1", &[(&session_id, Type::UUID)])
            .await?;
    }
    let reason_given = ch.reason.as_deref().filter(|r| !r.trim().is_empty());
    let occurrence = events::insert(
        &req.tx,
        &events::NewEvent {
            session_id,
            kind: "edited",
            actor: Some(req.actor.membership_id),
            channel,
            reason: reason_given,
            before: Some(Value::Object(before.clone())),
            after: Some(Value::Object(after_fields.clone())),
            change_id: change_ids.first().copied(),
        },
    )
    .await?;
    let mut event = AuditEvent::new(actions::EDITED, "session", session_id);
    for (k, v) in &after_fields {
        event = event.change(k, before.get(k).cloned().unwrap_or(Value::Null), v.clone());
    }
    if let Some(r) = reason_given {
        event = event.reason(r);
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    super::alerts::alert(req, session_id, occurrence, &[cur.teacher_id, teacher]).await?;
    Ok(())
}

/// Cancels the session (FR-026): kept as a cancelled record, dropped from expected registers.
pub async fn cancel(req: &Request<'_>, channel: Channel, session_id: Uuid, reason: Option<&str>) -> Outcome<()> {
    let cur = current(&req.tx, session_id, true).await?.ok_or(Refusal::NotFound)?;
    let f = facts(req, &cur).await?;
    rules::may_change(f, Asked::default()).map_err(refusal)?;
    let reason = reason.filter(|r| !r.trim().is_empty());
    let why = if f.office { CancelReason::Office } else { CancelReason::Teacher };
    let marks = RegisterMarks::new(&req.tx);
    sessions::cancel(req, &marks, session_id, why, reason).await?;
    if !f.office {
        req.tx
            .execute_typed("UPDATE extra_sessions SET review_reset_at = now(), updated_at = now() WHERE session_id = $1", &[(&session_id, Type::UUID)])
            .await?;
    }
    let occurrence = events::insert(
        &req.tx,
        &events::NewEvent { session_id, kind: "cancelled", actor: Some(req.actor.membership_id), channel, reason, before: None, after: None, change_id: None },
    )
    .await?;
    let mut event = AuditEvent::new(actions::CANCELLED, "session", session_id).change("cancel_reason", json!(null), json!(why.as_str()));
    if let Some(r) = reason {
        event = event.reason(r);
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    super::alerts::alert(req, session_id, occurrence, &[cur.teacher_id]).await?;
    Ok(())
}
