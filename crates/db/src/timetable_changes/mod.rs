//! Changing the timetable from the week (064): read what one change needs ([`facts`]), say what it would do
//! ([`preview`]), do it ([`apply`]), take it back ([`undo`]) and list it ([`list`]). What fits is decided by
//! `domain::timetable_change`; SQL reads facts and keeps the constraints.

pub mod add;
pub mod apply;
pub mod facts;
pub mod family;
pub mod list;
pub mod options;
pub mod preview;
mod tell;
pub mod undo;

use chrono::NaiveDate;
use serde_json::{Value, json};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// The families' alert of changes another path made (a published draft, 003).
pub(crate) async fn tell_families(req: &Request<'_>, changes: &[Uuid]) -> crate::Result<Vec<Uuid>> {
    tell::tell(req, changes, false, Some(domain::notifications::Event::LessonChanged)).await
}

pub mod actions {
    pub const APPLIED: &str = "timetable_change.applied";
    pub const UNDONE: &str = "timetable_change.undone";

    pub const ALL: [&str; 2] = [APPLIED, UNDONE];
}

/// The choices of the lesson's window (data-model.md `timetable_changes.action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Move,
    Teacher,
    Room,
    Swap,
    Cancel,
    Add,
    Undo,
}

impl Action {
    pub const ALL: [Action; 7] = [Action::Move, Action::Teacher, Action::Room, Action::Swap, Action::Cancel, Action::Add, Action::Undo];

    pub fn as_str(self) -> &'static str {
        match self {
            Action::Move => "move",
            Action::Teacher => "teacher",
            Action::Room => "room",
            Action::Swap => "swap",
            Action::Cancel => "cancel",
            Action::Add => "add",
            Action::Undo => "undo",
        }
    }

    pub fn parse(text: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| a.as_str() == text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Once,
    Weekly,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Once => "once",
            Scope::Weekly => "weekly",
        }
    }

    pub fn parse(text: &str) -> Option<Scope> {
        [Scope::Once, Scope::Weekly].into_iter().find(|s| s.as_str() == text)
    }
}

/// Why a change, or its preview, was refused.
#[derive(Debug)]
pub enum Refusal {
    /// No such lesson, change, teacher or room in this school.
    NotFound,
    /// The field and the Fluent message id.
    Invalid(&'static str, &'static str),
    /// A fingerprint no longer matches: the lesson as it is now.
    LessonChanged(Option<Box<facts::Lesson>>),
    /// The place is not free; the first week that clashes, for a weekly change.
    PlaceTaken(Option<NaiveDate>),
    LessonStarted,
    RegisterMarked,
    AlreadyUndone,
    Db(crate::Error),
}

impl From<crate::Error> for Refusal {
    fn from(e: crate::Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        match crate::timetable::constraint_of(&e) {
            Some(("23P01", _)) => Refusal::PlaceTaken(None),
            _ => Refusal::Db(crate::Error::Postgres(e)),
        }
    }
}

impl From<crate::timetable::Refusal> for Refusal {
    fn from(e: crate::timetable::Refusal) -> Self {
        use crate::timetable::Refusal as T;
        match e {
            T::Db(e) => Refusal::Db(e),
            T::NotFound => Refusal::NotFound,
            T::SlotClash(_) => Refusal::PlaceTaken(None),
            T::TeacherInactive => Refusal::Invalid("teacherId", "validation-choice-invalid"),
            _ => Refusal::Invalid("action", "validation-choice-invalid"),
        }
    }
}

impl From<crate::groups::Refusal> for Refusal {
    fn from(e: crate::groups::Refusal) -> Self {
        match e {
            crate::groups::Refusal::Db(e) => Refusal::Db(e),
            crate::groups::Refusal::NotFound => Refusal::NotFound,
            _ => Refusal::Invalid("teacherId", "validation-choice-invalid"),
        }
    }
}

pub type Outcome<T> = std::result::Result<T, Refusal>;

/// One row of `timetable_changes`.
pub(crate) struct Record {
    pub id: Uuid,
    pub client_id: Uuid,
    pub action: Action,
    pub scope: Scope,
    pub effective_from: NaiveDate,
    pub timetable_id: Option<Uuid>,
    pub publication_id: Option<Uuid>,
    pub undoes_id: Option<Uuid>,
    pub replaced: Value,
    pub assignment_id: Option<Uuid>,
    pub cancellation_id: Option<Uuid>,
    pub notify_families: bool,
    /// A lesson concerned starts within two hours: the notices do not wait (FR-030).
    pub at_once: bool,
    pub channel: &'static str,
}

impl Record {
    pub(crate) fn new(id: Uuid, client_id: Uuid, action: Action, scope: Scope, effective_from: NaiveDate, channel: &'static str) -> Record {
        Record {
            id,
            client_id,
            action,
            scope,
            effective_from,
            timetable_id: None,
            publication_id: None,
            undoes_id: None,
            replaced: json!([]),
            assignment_id: None,
            cancellation_id: None,
            notify_families: true,
            at_once: false,
            channel,
        }
    }

    /// Writes the row and its audit event (FR-036).
    pub(crate) async fn write(&self, req: &Request<'_>) -> crate::Result<()> {
        let (action, scope, role) = (self.action.as_str(), self.scope.as_str(), req.actor.role.as_str());
        req.tx
            .execute_typed(
                "INSERT INTO timetable_changes (id, school_id, client_id, action, scope, effective_from, timetable_id, publication_id, undoes_id, \
                                                replaced, assignment_id, cancellation_id, notify_families, notices_at, created_by, created_role, channel) \
                 VALUES ($1, (SELECT app.current_school_id()), $2, $3::text::timetable_change_action, $4::text::timetable_change_scope, $5, $6, $7, $8, \
                         $9, $10, $11, $12, now() + CASE WHEN $13 THEN interval '0' ELSE interval '5 minutes' END, $14, $15::text::role, $16)",
                &[
                    (&self.id, Type::UUID),
                    (&self.client_id, Type::UUID),
                    (&action, Type::TEXT),
                    (&scope, Type::TEXT),
                    (&self.effective_from, Type::DATE),
                    (&self.timetable_id, Type::UUID),
                    (&self.publication_id, Type::UUID),
                    (&self.undoes_id, Type::UUID),
                    (&self.replaced, Type::JSONB),
                    (&self.assignment_id, Type::UUID),
                    (&self.cancellation_id, Type::UUID),
                    (&self.notify_families, Type::BOOL),
                    (&self.at_once, Type::BOOL),
                    (&req.actor.membership_id, Type::UUID),
                    (&role, Type::TEXT),
                    (&self.channel, Type::TEXT),
                ],
            )
            .await?;
        let done = if self.action == Action::Undo { actions::UNDONE } else { actions::APPLIED };
        let mut event = AuditEvent::new(done, "timetable_change", self.id)
            .change("action", Value::Null, json!(action))
            .change("scope", Value::Null, json!(scope))
            .change("effective_from", Value::Null, json!(self.effective_from.to_string()));
        if let Some(u) = self.undoes_id {
            event = event.change("undoes_id", Value::Null, json!(u.to_string()));
        }
        audit(&req.tx, req, req.request_id, &event).await
    }
}

/// One confirmation at a time in a school, so that the second one reads what the first wrote.
pub(crate) async fn lock(req: &Request<'_>) -> crate::Result<()> {
    req.tx
        .query_typed("SELECT pg_advisory_xact_lock(hashtextextended('timetable_change:' || app.current_school_id()::text, 0))", &[])
        .await?;
    Ok(())
}

/// The change this `clientId` already made.
pub(crate) async fn replayed(req: &Request<'_>, client_id: Uuid) -> crate::Result<Option<Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT id FROM timetable_changes WHERE school_id = (SELECT app.current_school_id()) AND client_id = $1",
            &[(&client_id, Type::UUID)],
        )
        .await?;
    rows.first().map(|r| r.try_get(0)).transpose().map_err(Into::into)
}
