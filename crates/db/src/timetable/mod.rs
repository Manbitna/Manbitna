//! Timetable versions and slots, the clone, the check, the preview and the publish, session
//! generation (`reconcile_window`) and the schedule reads (feature 003, research R2-R4, R9, R14).
//!
//! - [`slots`]: create, change (with the `revision` it read) and remove a slot of a draft, with the
//!   validation, the write and the warnings together; a double booking is refused by the database
//!   (`23P01`) and named by the rows it clashes with.
//! - [`versions`] and [`clone`]: list, create (blank or cloned, keeping each `slot_key`), change the
//!   label and dates, discard and withdraw a version.
//! - [`check`]: the blocking items and the warnings of a draft.
//! - [`preview`]: who is affected if a draft is published, computed through `app.desired_sessions`
//!   inside a savepoint that is rolled back, the same path as the publish.
//! - [`reconcile`]: `reconcile_window`, the two idempotent statements that make the sessions of a date
//!   window equal `app.desired_sessions`; [`publish`]: `publish` and `withdraw`, which reconcile the
//!   first 14 days at once and return the further windows for the queue.
//! - [`audience`] and [`free`]: the audience of a publication for feature 005 and the teachers free at
//!   a time for feature 004.
//!
//! Every write runs in the request's transaction (or the job's) and the audited ones record one event
//! in it (research R16). Slot edits inside a draft are not audited one by one. The schedule reads
//! `teacher_sessions`, `needs_teacher` go in `reads.rs` with the schedule story; feature 004 extends
//! them (cover, `absent_uncovered`).

use chrono::NaiveDate;
use domain::timetable::{Blocking, Clash};
use tokio_postgres::GenericClient;

use crate::context::Request;
use crate::{Error, Result};

pub mod audience;
pub mod check;
pub mod clone;
pub mod free;
pub mod preview;
pub mod publish;
pub mod reads;
pub mod reconcile;
pub mod slots;
pub mod versions;

/// The audit actions of the timetable (research R16). Written through the constants so the access
/// suite can assert one event per action. Slot edits in a draft are not audited.
pub mod actions {
    /// A draft created by cloning a version (a blank draft is scratch work and is not audited).
    pub const CLONED: &str = "timetable.cloned";
    pub const DISCARDED: &str = "timetable.discarded";
    /// Who published which version, from when, and what changed.
    pub const PUBLISHED: &str = "timetable.published";
    /// Needs a reason (`audit::REASON_REQUIRED`).
    pub const WITHDRAWN: &str = "timetable.withdrawn";
    /// The queue job's summary counts of one generation window (actor kind `system`).
    pub const MATERIALISED: &str = "timetable.materialised";

    pub const ALL: [&str; 5] = [CLONED, DISCARDED, PUBLISHED, WITHDRAWN, MATERIALISED];
}

/// Why a write of this module was refused.
#[derive(Debug)]
pub enum Refusal {
    /// No such timetable, slot, group, teacher or room in this school.
    NotFound,
    /// The version is not a draft any more (`not_a_draft`).
    NotADraft,
    /// Only a published version can be withdrawn.
    NotPublished,
    /// An effective date before today (`effective_date_in_past`, research R6).
    EffectiveDateInPast,
    /// Another draft regular version exists (`draft_exists`).
    DraftExists,
    /// A published version whose first day has come cannot be withdrawn (`timetable_started`).
    TimetableStarted,
    /// A published version of this kind already covers part of the dates (`timetable_overlap`).
    TimetableOverlap,
    /// The version this one replaces changed since the preview (`timetable_stale`).
    TimetableStale,
    /// A group, a room or a teacher booked twice, with what they are booked on (`slot_clash`).
    SlotClash(Vec<Clash>),
    /// The teacher holds no assignment to the group in the version's dates (`teacher_not_assigned`).
    TeacherNotAssigned,
    /// The staff member is not active on the version's first day (`teacher_inactive`).
    TeacherInactive,
    /// The weekday is not a teaching day of the group's programme (`outside_teaching_days`).
    OutsideTeachingDays,
    /// The slot changed since it was read (`stale_revision`).
    StaleRevision,
    /// A typed value that does not fit: the field and the Fluent message id.
    Invalid(&'static str, &'static str),
    /// Blocking items in the draft (`publication_blocked`).
    PublicationBlocked(Vec<Blocking>),
    /// One-off changes would be dropped and the office did not confirm (`publication_blocked`).
    OrphanedOneOffs(i64),
    /// A group, teacher or room that does not exist in this school (the field).
    UnknownReference(&'static str),
    /// The group is archived and takes no new slot.
    GroupArchived,
    /// The group's term does not overlap the version's dates.
    GroupTermOutside,
    /// The session is taught, locked, started (for a room, time or teacher change) or no longer in the
    /// status the change needs (`session_not_editable`, research R7).
    SessionNotEditable,
    /// The session has register marks (`session_has_marks`): it cannot be cancelled.
    SessionHasMarks,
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

/// The constraint that raised a database error, with its SQLSTATE.
pub(crate) fn constraint_of(e: &tokio_postgres::Error) -> Option<(&str, &str)> {
    e.as_db_error()
        .map(|db| (db.code().code(), db.constraint().unwrap_or_default()))
}

/// The school-local date of the transaction's school (a request's or a job's).
pub async fn local_today(tx: &impl GenericClient) -> Result<NaiveDate> {
    let rows = tx
        .query_typed(
            "SELECT (now() AT TIME ZONE s.timezone)::date FROM schools s WHERE s.id = (SELECT app.current_school_id())",
            &[],
        )
        .await?;
    match rows.first() {
        Some(row) => Ok(row.try_get(0)?),
        None => Err(Error::Data("no school context".into())),
    }
}

/// The school-local date of the request.
pub async fn today(req: &Request<'_>) -> Result<NaiveDate> {
    crate::calendar::today(req).await
}

pub(crate) fn name_of(ar: Option<String>, latin: Option<String>) -> String {
    ar.filter(|n| !n.trim().is_empty())
        .or(latin)
        .unwrap_or_default()
}
