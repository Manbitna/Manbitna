//! Database access for Manbitna (feature 001 T027).
//!
//! - [`context`]: the transaction of a request (`app.begin_request`) and of a system job
//!   (`app.begin_job`). Everything runs inside that transaction. The context is a row of an
//!   owner-only table keyed by the transaction id (migration 0008), so `manbitna_app` cannot forge
//!   it and it is safe under Hyperdrive's transaction pooling (research R2).
//! - [`audit`]: `audit()` and `audit_many()` write the audit trail in the same transaction.
//! - [`persons`]: persons with their normalised search column.
//! - [`audit_trail`]: the filtered read of the audit trail (T073).
//! - [`account`]: the caller's own account, preferences and live sessions (T067, T072).
//! - [`memberships`]: ending a role and ending a person's sessions (T071, T072).
//! - [`settings`]: the school's settings, logo and campuses, audited (feature 001 US2).
//! - [`auth`]: single sign-out and the daily sign-in code purge.
//! - [`invitations`]: delivery bookkeeping (queued hold, `sent_at`) of invitation emails.
//! - [`usage`]: daily free-tier usage (operator or system transactions only).
//! - [`grants`], [`support`] and [`operator`]: sensitive permission grants (US6), support grants and the
//!   operator console (US7).
//! - Feature 002, student and family records: [`students`], [`guardians`], [`links`], [`numbers`],
//!   [`status`], [`search`], [`imports`] and [`relationships`] (the family side of
//!   `domain::RelationshipProvider`, and the `guardians_of`, `guardian_children` and `payers_of`
//!   queries other features call).
//! - Feature 003, staff, groups and the weekly timetable: [`calendar`], [`staff`], [`groups`],
//!   [`timetable`], [`sessions`], [`changes`] and `relationships::teacher` (the teacher side of
//!   `domain::RelationshipProvider`).
//!
//! - Feature 004, teacher absence, cover and student attendance: [`attendance_settings`] (settings, mode
//!   periods, the cover coordinator), [`outbox`] (the transactional outbox of the events 005 delivers),
//!   `relationships::cover` (the cover coordinator, register access and cover reach) and the skeletons
//!   [`registers`], [`absences`], [`cover`] and [`contact`] that the user stories fill.
//!
//! - Feature 021, the school inventory: [`inventory`].
//!
//! - Feature 006, family tuition: [`tuition`] (the ledger of migration 0065: dated balances and the write
//!   functions, each audited in the request's transaction).
//!
//! - Feature 010, the demo school: [`demo`] (feature `demo` only: copy, enter, start over, erase and the
//!   mailbox, calls to functions that exist only in demo databases).
//!
//! All statements use `query_typed` (unnamed, parameter types declared): no Prepare round trip.
//! The crate builds natively and for `wasm32-unknown-unknown`; it generates no randomness, so ids
//! (UUIDv7) come from the caller.

pub mod absences;
pub mod account;
pub mod activities;
pub mod attendance_settings;
pub mod audit;
pub mod audit_trail;
pub mod auth;
pub mod business_metrics;
pub mod calendar;
pub mod changes;
pub mod check_in;
pub mod contact;
pub mod context;
pub mod conversations;
pub mod cover;
#[cfg(feature = "demo")]
pub mod demo;
pub mod groups;
pub mod insurance;
pub mod grants;
pub mod guardians;
pub mod homes;
pub mod setup;
pub mod mcp;
pub mod imports;
pub mod inbox;
pub mod inventory;
pub mod invitations;
pub mod links;
pub mod memberships;
pub mod menu;
pub mod notification_center;
pub mod notifications;
pub mod paper;
pub mod numbers;
pub mod operator;
pub mod operator_access;
pub mod outbox;
pub mod persons;
pub mod profile_photos;
pub mod progress;
pub mod registers;
pub mod relationships;
pub mod search;
pub mod sessions;
pub mod spotlight;
pub mod staff;
// Foundation 038–040 (2026-12-20): staff alerts
pub mod pupil_absences;
pub mod staff_alerts;
pub mod settings;
pub mod status;
pub mod support;
pub mod students;
pub mod suggestions;
pub mod summaries;
pub mod timetable;
pub mod timetable_changes;
pub mod tuition;
pub mod usage;
pub mod voice_lessons;
// 039 exceptional session
pub mod extra_sessions;
// 038 guardian presence request
pub mod presence;
pub mod session_cancel;
// 040 behaviour notes
pub mod behaviour;

pub use tokio_postgres;

#[cfg(test)]
mod prepared_guard;

/// Errors of this crate.
#[derive(Debug)]
pub enum Error {
    /// The database refused or failed.
    Postgres(tokio_postgres::Error),
    /// A value the database returned or the caller supplied does not fit the model.
    Data(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Postgres(e) => match e.as_db_error() {
                Some(db) => write!(f, "{} ({})", db.message(), db.code().code()),
                None => write!(f, "{e}"),
            },
            Error::Data(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<tokio_postgres::Error> for Error {
    fn from(e: tokio_postgres::Error) -> Self {
        Error::Postgres(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
