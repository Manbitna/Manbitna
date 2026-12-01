//! The cover desk (feature 004 User Story 2; data-model.md `Cover decision`, `Cover assignment`; research
//! R7 to R11). A skeleton for now: the audit actions. The desk, the options (one query with 003's
//! availability), the decision (supersede, insert, assignment, grant, audit and outbox in one go, with
//! `expected_decision_id` against concurrent desks) and the history arrive with User Story 2.
//!
//! The table side is in place: one current decision per session, one active assignment per session, a
//! guard that refuses a substitute who is the absent person, absent themselves or off the staff, and the
//! view `app.session_teacher_of_record`, which shows the substitute as the teacher of record.

/// The audit actions of the cover desk. `cover.changed` needs a reason.
pub mod actions {
    pub const DECIDED: &str = "cover.decided";
    /// Needs a reason: a decision that replaces another, including the removal of a substitute.
    pub const CHANGED: &str = "cover.changed";

    pub const ALL: [&str; 2] = [DECIDED, CHANGED];
}
