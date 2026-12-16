//! Academic years, terms, programmes, rooms and calendar exceptions (feature 003, data-model.md
//! `Academic year`, `Term`, `Programme`, `Room`, `Calendar exception`).
//!
//! `years.rs`, `terms.rs`, `programmes.rs`, `rooms.rs` and `exceptions.rs` hold hand-written SQL
//! through `query_typed`. Every write runs in the request's transaction and records one audit event
//! in it (research R16), with the reason where the action needs one. The validation of what a person
//! typed lives in `domain::calendar`; these functions refuse what only the database can decide (an
//! overlap, a name already taken, a taught session in the way, a draft that is no longer a draft).
//!
//! Publishing and withdrawing a published exception belong to feature 003's changes story: here an
//! exception is only drafted, changed and discarded.

use crate::context::Request;
use crate::{Error, Result};
use chrono::NaiveDate;

pub mod exceptions;
pub mod programmes;
pub mod rooms;
pub mod terms;
pub mod years;

pub use exceptions::{CalendarException, ExceptionInput};
pub use programmes::{Programme, ProgrammeInput};
pub use rooms::{Room, RoomInput};
pub use terms::{Term, TermInput};
pub use years::{AcademicYear, YearInput};

/// The audit actions of the calendar (research R16). Features write these names through the
/// constants, never as literals, so the access suite can assert one event per action.
pub mod actions {
    pub const YEAR_CREATED: &str = "academic_year.created";
    pub const YEAR_UPDATED: &str = "academic_year.updated";
    pub const TERM_CREATED: &str = "term.created";
    pub const TERM_UPDATED: &str = "term.updated";
    pub const PROGRAMME_CREATED: &str = "programme.created";
    pub const PROGRAMME_UPDATED: &str = "programme.updated";
    pub const ROOM_CREATED: &str = "room.created";
    pub const ROOM_UPDATED: &str = "room.updated";
    pub const ROOM_ARCHIVED: &str = "room.archived";
    pub const EXCEPTION_DRAFTED: &str = "calendar_exception.drafted";
    pub const EXCEPTION_UPDATED: &str = "calendar_exception.updated";
    /// A draft thrown away. Its reason is required (`audit::REASON_REQUIRED`).
    pub const EXCEPTION_DISCARDED: &str = "calendar_exception.discarded";

    /// Every calendar action, for the suites that assert one event per action.
    pub const ALL: [&str; 12] = [
        YEAR_CREATED,
        YEAR_UPDATED,
        TERM_CREATED,
        TERM_UPDATED,
        PROGRAMME_CREATED,
        PROGRAMME_UPDATED,
        ROOM_CREATED,
        ROOM_UPDATED,
        ROOM_ARCHIVED,
        EXCEPTION_DRAFTED,
        EXCEPTION_UPDATED,
        EXCEPTION_DISCARDED,
    ];
}

/// Why a calendar write was refused.
#[derive(Debug)]
pub enum Refusal {
    /// No such row in this school (or it is archived and cannot change).
    NotFound,
    /// Another row already has this label or name: the field to show the message on.
    Duplicate(&'static str),
    /// The term overlaps another term of the school (`terms_no_overlap`).
    TermOverlap,
    /// The term is not inside its academic year.
    TermOutsideYear,
    /// Some terms of the year would fall outside the year's new dates.
    YearExcludesTerms,
    /// Some group activity dates would fall outside the year's new dates.
    YearExcludesGroups,
    /// A taught session of a group of the term would fall outside the term's new dates (research
    /// R12).
    TermHasTaughtSessions,
    /// The exception is no longer a draft, so it cannot change.
    NotADraft,
    /// The start date is before today (research R6).
    EffectiveDateInPast,
    /// A programme or a campus that is not in this school: the field.
    UnknownReference(&'static str),
    /// The database failed.
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::Postgres(e))
    }
}

pub type Outcome<T> = std::result::Result<T, Refusal>;

/// Maps the constraint errors the calendar tables can raise to a [`Refusal`]; anything else stays a
/// database failure. `unique_field` names the field a unique violation is shown on.
pub(crate) fn classify(
    e: tokio_postgres::Error,
    unique_field: &'static str,
    reference_field: &'static str,
) -> Refusal {
    if let Some(db) = e.as_db_error() {
        match db.code().code() {
            "23505" => return Refusal::Duplicate(unique_field),
            "23P01" if db.table() == Some("terms") => return Refusal::TermOverlap,
            "23503" => return Refusal::UnknownReference(reference_field),
            _ => {}
        }
    }
    Refusal::Db(Error::Postgres(e))
}

/// The school-local date of the request: today in the school's time zone.
pub async fn today(req: &Request<'_>) -> Result<NaiveDate> {
    crate::students::school_today(&req.tx, &req.actor.school.timezone).await
}
