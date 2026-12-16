//! The staff directory and weekly availability (feature 003 US2; data-model.md `Staff member`,
//! `Staff availability`; FR-004 to FR-007).
//!
//! - `directory.rs`: the list with Arabic search and the filters, one record, a person's stint and
//!   the teaching assignments of a record. **No query here selects a phone number.**
//! - `stints.rs`: add a stint, change it, end it through `app.end_staff` (which also ends the
//!   person's open assignments in the same transaction).
//! - `availability.rs`: replace the weekly windows in one statement.
//! - `contact.rs`: the only place a staff phone number is read or written, and only through 002's
//!   `app.reveal_contact_number` and `db::numbers::change_number`. 003 has no contact table.
//!
//! Every write runs in the request's transaction and records an audit event in it (research R16).
//! What a person typed is checked by `domain::staff`; these functions refuse what only the database
//! can decide (an overlapping stint, an unknown person, a start that already took effect). There is
//! no compensation field anywhere (FR-007).

use chrono::NaiveDate;
use domain::staff::{StintError, WindowError};

use crate::context::Request;
use crate::{Error, Result};

pub mod availability;
pub mod contact;
pub mod directory;
pub mod stints;

pub use directory::{Assignment, Directory, GroupRef, Query, StaffRow};

/// The audit actions of the staff directory (research R16). Written through the constants so the
/// access suite can assert one event per action. A phone number change is audited by 002's
/// `contact_number.added` and `contact_number.changed`, with the digits reduced to the last four.
pub mod actions {
    pub const STAFF_CREATED: &str = "staff.created";
    pub const STAFF_UPDATED: &str = "staff.updated";
    /// Needs a reason (the `.ended` suffix rule of the audit module).
    pub const STAFF_ENDED: &str = "staff.ended";
    pub const STAFF_AVAILABILITY_REPLACED: &str = "staff.availability_replaced";

    pub const ALL: [&str; 4] = [
        STAFF_CREATED,
        STAFF_UPDATED,
        STAFF_ENDED,
        STAFF_AVAILABILITY_REPLACED,
    ];
}

/// Why a staff write was refused.
#[derive(Debug)]
pub enum Refusal {
    /// No such staff member (or person) in this school.
    NotFound,
    /// An effective date before today (research R6).
    EffectiveDateInPast,
    /// A rule of the stint: an end date is needed, or it covers no day.
    Stint(StintError),
    /// The start date already took effect and is never rewritten.
    StartLocked,
    /// Another stint of the same person overlaps these dates (`staff_no_overlap`).
    StintOverlap,
    /// The person is not in this school.
    UnknownPerson,
    /// A stint can be ended earlier than planned, never later.
    EndLaterThanCurrent,
    /// The end is before the start of the stint.
    EndBeforeStart,
    /// The weekly windows break a rule.
    Window(WindowError),
    /// Replacing a registered number needs a reason.
    ReasonRequired,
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

/// Maps the constraint errors the staff tables can raise to a [`Refusal`].
pub(crate) fn classify(e: tokio_postgres::Error) -> Refusal {
    if let Some(db) = e.as_db_error() {
        match (db.code().code(), db.constraint()) {
            ("23P01", Some("staff_availability_no_overlap")) => {
                return Refusal::Window(WindowError::Overlap);
            }
            ("23P01", _) => return Refusal::StintOverlap,
            ("23503", _) => return Refusal::UnknownPerson,
            _ => {}
        }
    }
    Refusal::Db(Error::Postgres(e))
}

/// The school-local date of the request: today in the school's time zone.
pub async fn today(req: &Request<'_>) -> Result<NaiveDate> {
    crate::calendar::today(req).await
}

/// The CTE of the staff whose current stint ends within `$3` days after `$1` (012 T025, research
/// R7): the same rows as the directory (`directory::list`), in the request's school. Shared by
/// [`contracts_ending`] and the director home statement (`crate::homes`).
pub(crate) const CONTRACTS_ENDING_CTE: &str = "\
    contracts_ending AS ( \
        SELECT s.id, coalesce(p.name_ar, p.name_latin) AS name, s.kind::text AS kind, s.ends_on \
          FROM staff s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
         WHERE s.school_id = (SELECT app.current_school_id()) \
           AND s.starts_on <= $1 AND s.ends_on IS NOT NULL AND s.ends_on > $1 AND s.ends_on <= $1 + $3::int)";

/// A staff stint that ends soon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractEnd {
    pub staff_id: uuid::Uuid,
    pub name: String,
    /// `domain::staff` kind: `regular`, `occasional`, `external`.
    pub kind: String,
    pub ends_on: NaiveDate,
}

/// The staff whose current stint ends within `within_days` of `today`, soonest first. Office homes
/// only (the caller holds `ViewStaffDirectory`).
pub async fn contracts_ending(
    tx: &impl tokio_postgres::GenericClient,
    today: NaiveDate,
    within_days: i32,
) -> Result<Vec<ContractEnd>> {
    let sql = format!(
        "WITH {CONTRACTS_ENDING_CTE} SELECT id, name, kind, ends_on FROM contracts_ending ORDER BY ends_on, name, id"
    );
    // `$2` (the instant) is the home statement's; typed parameters let this one leave it unused.
    let no_instant: Option<chrono::DateTime<chrono::Utc>> = None;
    let rows = tx
        .query_typed(
            &sql,
            &[
                (&today, tokio_postgres::types::Type::DATE),
                (&no_instant, tokio_postgres::types::Type::TIMESTAMPTZ),
                (&within_days, tokio_postgres::types::Type::INT4),
            ],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(ContractEnd {
                staff_id: r.try_get(0)?,
                name: r.try_get(1)?,
                kind: r.try_get(2)?,
                ends_on: r.try_get(3)?,
            })
        })
        .collect()
}
