//! Teacher absence rules (feature 004 US1; data-model.md `Teacher absence`; research R8). No I/O.

pub mod affected;
pub mod state;
pub mod validate;

pub use affected::{
    DeskState, SessionCandidate, affected_sessions, local_to_utc, session_overlaps_absence,
};
pub use state::AbsenceStatus;
pub use validate::{
    AbsenceError, MAX_ABSENCE_DAYS, MAX_TEXT_CHARS, MIN_REASON_CHARS, ValidatedReport,
    clean_optional_reason, validate_edit, validate_range, validate_report,
    validate_required_reason,
};
