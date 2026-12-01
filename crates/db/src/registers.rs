//! Registers, marks and corrections (feature 004 User Story 3; data-model.md `Register`, `Attendance mark`,
//! `Attendance correction`, `Register sync receipt`; research R1 to R3). A skeleton for now: the audit
//! actions. The roster, the register fetch, the sync batch (pipelined, with the receipt and the outbox
//! rows), the corrections, the release, `has_marks` (the real `RegisterMarksPort`, replacing 003's stub) and
//! the receipt purge arrive with User Stories 2 to 4.
//!
//! The database already enforces the rules this module will rely on: a submitted register and its marks are
//! frozen, a correction is a compare-and-set in sequence, the effective mark is read only through the view
//! `student_attendance_effective`, and `app.purge_register_syncs()` is the only delete of the feature.

/// The audit actions of the registers (research R16 of 004). `register.submitted_late` and
/// `attendance.corrected` need a reason.
pub mod actions {
    pub const SUBMITTED: &str = "register.submitted";
    /// Needs a reason: a register submitted after its correction window, by the office.
    pub const SUBMITTED_LATE: &str = "register.submitted_late";
    pub const RELEASED: &str = "register.released";
    /// The `.corrected` suffix requires a reason.
    pub const CORRECTED: &str = "attendance.corrected";

    pub const ALL: [&str; 4] = [SUBMITTED, SUBMITTED_LATE, RELEASED, CORRECTED];
}
