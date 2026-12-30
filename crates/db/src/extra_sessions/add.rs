//! Adding an extra session (FR-001, FR-002, FR-015; research R1, R2).
//!
//! [`add`] writes a 003 `add` change whose `after` carries `extra: {type_id, note, channel, role}` and, unless
//! the direction asked for a draft, publishes it in the same transaction through 003's publish (which
//! creates the session and validates the bookings). Publishing any extra `add`, now or later from the
//! drafts page, calls [`on_publish`]: the `extra_sessions` row, the `added` history row and the audit
//! event. The row's insert fires the outbox trigger that announces the families' notice (FR-028).
//!
//! A teacher adds only for a group she is assigned to on the date (`teacher_reaches_group`, read at that
//! date), with herself as the teacher, and never as a draft.

use chrono::{NaiveDate, NaiveTime};
use domain::extra_sessions::Channel;
use serde_json::{Value, json};
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::check::{self, Checked, Input};
use super::{Outcome, Refusal, actions, events, is_office, new_ids, staff_of_person, types};
use crate::audit::{AuditEvent, audit};
use crate::changes::Kind;
use crate::changes::drafts::{self, ChangeRow};
use crate::changes::publish::{self, ChangeSet};
use crate::context::Request;
use crate::registers::RegisterMarks;
use crate::relationships::teacher::reaches_group;

/// What the form gave, already parsed and checked for shape.
#[derive(Clone, Debug)]
pub struct NewExtra {
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// The direction's choice; ignored for a teacher, who is always herself.
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub type_id: Uuid,
    pub note: Option<String>,
    pub reason: Option<String>,
    /// The direction's «حفظ المسودّة».
    pub draft: bool,
}

/// What an add did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Live { session_id: Uuid, change_id: Uuid },
    Draft { change_id: Uuid },
}

/// The teacher the add is for: the direction's choice, or the teacher herself when she reaches the group.
pub async fn teacher_for(req: &Request<'_>, group_id: Uuid, date: NaiveDate, chosen: Option<Uuid>) -> Outcome<Option<Uuid>> {
    if is_office(req) {
        return Ok(chosen);
    }
    if !reaches_group(&req.tx, req.actor.person_id, group_id, date).await {
        return Err(Refusal::NotReachable);
    }
    Ok(Some(staff_of_person(&req.tx, req.actor.person_id, date).await?.ok_or(Refusal::NotReachable)?))
}

/// The check of an add as the actor may run it (a teacher only for a group she reaches on the date).
pub async fn check_for(req: &Request<'_>, input: Input) -> Outcome<Checked> {
    let teacher_id = teacher_for(req, input.group_id, input.date, input.teacher_id).await?;
    Ok(check::run(&req.tx, &Input { teacher_id, ..input }).await?)
}

/// Adds the session: live at once, or the direction's draft.
pub async fn add(req: &Request<'_>, channel: Channel, new: &NewExtra) -> Outcome<Added> {
    let office = is_office(req);
    if new.draft && !office {
        return Err(Refusal::Invalid("draft", "validation-choice-invalid"));
    }
    let teacher_id = teacher_for(req, new.group_id, new.date, new.teacher_id).await?;
    if teacher_id.is_none() {
        return Err(Refusal::Invalid("teacher_id", "extra-error-teacher-required"));
    }
    let t = types::get(&req.tx, new.type_id).await?.ok_or(Refusal::Invalid("type_id", "validation-choice-invalid"))?;
    if !t.active {
        return Err(Refusal::TypeInactive);
    }
    let checked = check::run(
        &req.tx,
        &Input { group_id: new.group_id, date: new.date, start: new.start, end: new.end, teacher_id, room_id: new.room_id, ignore: None },
    )
    .await?;
    if checked.blocked() {
        return Err(Refusal::Blocked(checked));
    }
    let [change_id, publication_id] = new_ids::<2>(&req.tx).await?;
    let id_or_null = |v: Option<Uuid>| v.map_or(Value::Null, |u| json!(u.to_string()));
    let after = json!({
        "group_id": new.group_id.to_string(),
        "session_date": new.date.to_string(),
        "start_time": domain::timetable::format_time(new.start),
        "end_time": domain::timetable::format_time(new.end),
        "teacher_id": id_or_null(teacher_id),
        "room_id": id_or_null(new.room_id),
        "extra": {
            "type_id": new.type_id.to_string(),
            "note": new.note,
            "channel": channel.as_str(),
            "role": if office { "office" } else { "teacher" },
        },
    });
    let marks = RegisterMarks::new(&req.tx);
    drafts::check(&req.tx, &marks, Kind::Add, None, &after).await?;
    let reason = new.reason.clone().unwrap_or_default();
    req.tx
        .execute_typed(
            "INSERT INTO session_changes (id, school_id, kind, session_id, after, reason, created_by) \
             VALUES ($1, (SELECT app.current_school_id()), 'add', NULL, $2, $3, $4)",
            &[(&change_id, Type::UUID), (&after, Type::JSONB), (&reason, Type::TEXT), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    if new.draft {
        return Ok(Added::Draft { change_id });
    }
    let today = crate::timetable::today(req).await?;
    publish::publish(req, &marks, publication_id, today, &ChangeSet { session_changes: vec![change_id], exceptions: Vec::new() }).await?;
    let rows = req.tx.query_typed("SELECT session_id FROM extra_sessions WHERE add_change_id = $1", &[(&change_id, Type::UUID)]).await?;
    let session_id = rows.first().ok_or(Refusal::NotFound)?.try_get(0)?;
    Ok(Added::Live { session_id, change_id })
}

/// Called by 003's publish for an `add` whose `after` carries `extra`, once the session exists: the
/// `extra_sessions` row (its insert announces the families' notice), the history and the audit event.
pub(crate) async fn on_publish(req: &Request<'_>, session_id: Uuid, change: &ChangeRow) -> crate::Result<()> {
    let Some(extra) = change.after.get("extra").filter(|v| v.is_object()) else {
        return Ok(());
    };
    let text = |k: &str| extra.get(k).and_then(Value::as_str).map(str::to_string);
    let type_id = text("type_id").and_then(|s| Uuid::parse_str(&s).ok()).ok_or_else(|| crate::Error::Data("an extra add without a type".into()))?;
    let note = text("note");
    let channel = text("channel").and_then(|c| Channel::parse(&c)).unwrap_or(Channel::Web);
    let role = if text("role").as_deref() == Some("teacher") { "teacher" } else { "office" };
    let channel_text = channel.as_str();
    req.tx
        .execute_typed(
            "INSERT INTO extra_sessions (school_id, session_id, type_id, note, add_change_id, added_by, added_by_role, channel) \
             SELECT c.school_id, $1, $2, $3, c.id, c.created_by, $4, $5::text::extra_session_channel FROM session_changes c WHERE c.id = $6",
            &[
                (&session_id, Type::UUID),
                (&type_id, Type::UUID),
                (&note, Type::TEXT),
                (&role, Type::TEXT),
                (&channel_text, Type::TEXT),
                (&change.id, Type::UUID),
            ],
        )
        .await?;
    let reason = Some(change.reason.as_str()).filter(|r| !r.trim().is_empty());
    let occurrence = events::insert(
        &req.tx,
        &events::NewEvent {
            session_id,
            kind: "added",
            actor: Some(req.actor.membership_id),
            channel,
            reason,
            before: None,
            after: None,
            change_id: Some(change.id),
        },
    )
    .await?;
    let mut event = AuditEvent::new(actions::ADDED, "session", session_id)
        .change("type_id", json!(null), json!(type_id.to_string()))
        .change("added_by_role", json!(null), json!(role))
        .change("channel", json!(null), json!(channel_text));
    if let Some(r) = reason {
        event = event.reason(r);
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    let teacher: Option<Uuid> = req.tx.query_typed("SELECT teacher_id FROM sessions WHERE id = $1", &[(&session_id, Type::UUID)]).await?[0].try_get(0)?;
    super::alerts::alert(req, session_id, occurrence, &[teacher]).await?;
    Ok(())
}
