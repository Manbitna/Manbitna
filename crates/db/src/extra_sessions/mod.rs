//! Feature 039, the exceptional extra session (data-model.md; research R1 to R8).
//!
//! An extra session is a 003 `sessions` row (source `one_off`) created by a published 003 `add` change,
//! plus one `extra_sessions` row for its type, note, author, channel and review reset time. Every write
//! goes through 003's change and publish path ([`crate::changes`]) or its one cancel path
//! ([`crate::sessions::cancel`]), and adds a history row ([`events`]) and a 001 audit event in the same
//! transaction. The families' notice is announced by the outbox triggers of migration 0089.
//!
//! - [`check`]: `app.extra_session_check` in one round trip, and the office's teacher picker.
//! - [`add`]: a teacher's add (live at once) and the direction's add (live or a draft); the row an extra
//!   `add` creates when it is published.
//! - [`edit`]: edit and cancel before the start, with the 003 changes and the review reset.
//! - [`list`], [`seen`]: the direction's list, one session, its history, and the per-member seen marks.
//! - [`types`]: the school's session types.

use chrono::NaiveDate;
use domain::extra_sessions::Channel;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Error;
use crate::context::Request;

pub mod add;
pub mod alerts;
pub mod check;
pub mod edit;
pub mod events;
pub mod list;
pub mod notices;
pub mod seen;
pub mod types;

/// The audit actions of 039.
pub mod actions {
    pub const ADDED: &str = "extra_session.added";
    pub const EDITED: &str = "extra_session.edited";
    pub const CANCELLED: &str = "extra_session.cancelled";
    pub const SEEN: &str = "extra_session.seen";
    pub const TYPE_ADDED: &str = "extra_session_type.added";
    pub const TYPE_CHANGED: &str = "extra_session_type.changed";

    pub const ALL: [&str; 6] = [ADDED, EDITED, CANCELLED, SEEN, TYPE_ADDED, TYPE_CHANGED];
}

/// Why a 039 write or read is refused.
#[derive(Debug)]
pub enum Refusal {
    /// The teacher does not reach the group on the date, or the session is not hers (403, nothing revealed).
    NotReachable,
    /// No such extra session or type in this school.
    NotFound,
    /// Started, taught, locked, cancelled or with a register mark (`extra_not_editable`).
    NotEditable,
    /// The type is hidden (`extra_type_inactive`).
    TypeInactive,
    /// Fewer than 1 or more than 12 active types (`extra_types_limit`).
    TypesLimit,
    /// A hard block of the availability check; the check is returned for the page.
    Blocked(check::Checked),
    /// A typed value that does not fit: the field and the Fluent id.
    Invalid(&'static str, &'static str),
    /// A refusal of 003's change and publish path.
    Timetable(crate::timetable::Refusal),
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

impl From<crate::timetable::Refusal> for Refusal {
    fn from(e: crate::timetable::Refusal) -> Self {
        match e {
            crate::timetable::Refusal::Db(e) => Refusal::Db(e),
            crate::timetable::Refusal::SessionNotEditable | crate::timetable::Refusal::SessionHasMarks => Refusal::NotEditable,
            other => Refusal::Timetable(other),
        }
    }
}

pub type Outcome<T> = std::result::Result<T, Refusal>;

/// The staff row of a person active on `on` (a teacher adds as herself).
pub async fn staff_of_person(tx: &impl GenericClient, person_id: Uuid, on: NaiveDate) -> crate::Result<Option<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT id FROM staff WHERE person_id = $1 AND starts_on <= $2 AND (ends_on IS NULL OR $2 < ends_on) ORDER BY starts_on DESC LIMIT 1",
            &[(&person_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    Ok(rows.first().map(|r| r.get(0)))
}

/// New ids from the database clock (UUIDv7), in one round trip.
pub(crate) async fn new_ids<const N: usize>(tx: &impl GenericClient) -> crate::Result<[Uuid; N]> {
    let rows = tx.query_typed("SELECT app.uuid_v7() FROM generate_series(1, $1)", &[(&(N as i32), Type::INT4)]).await?;
    let mut out = [Uuid::nil(); N];
    for (slot, row) in out.iter_mut().zip(rows.iter()) {
        *slot = row.try_get(0)?;
    }
    Ok(out)
}

/// Whether the actor is the director or an administrator.
pub fn is_office(req: &Request<'_>) -> bool {
    req.actor.role.is_office()
}

/// The channel as stored (`extra_session_channel`).
pub fn channel_text(c: Channel) -> &'static str {
    c.as_str()
}
