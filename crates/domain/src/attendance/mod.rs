//! Attendance rules (feature 004; research R1, R2, R6; data-model.md "Entities" and "Sync rules").
//!
//! Pure, no I/O: the types of a mark and a register ([`mark`]), the effective mark and what counts as an
//! absence ([`effective`]), the registers a school expects and when they are due ([`expected`]) and the
//! correction window counted in teaching days ([`window`]). The database implements the same rules in SQL
//! (`app.expected_registers`, `app.correction_window_end`, the view `student_attendance_effective`); the
//! access suite holds the two to each other.
//!
//! Dates are the school's calendar days and times the school's wall-clock times; the instants a rule
//! returns (a due time, the end of a window) are UTC, computed in the school's time zone. Date ranges are
//! half-open.

pub mod effective;
pub mod expected;
pub mod mark;
pub mod settings;
pub mod window;

pub use settings::{AttendanceSettings, ReleasePolicy, SettingsError};
pub use effective::{Correction, counts_as_absence, effective_mark};
pub use expected::{Candidate, DueRules, ExistingRegister, Expected, Mode, Scope, SessionStatus, expected_registers};
pub use mark::{Label, LabelError, Mark, MarkLabels, RegisterState, RegisterStatus, register_state};
pub use window::{OFFLINE_GRACE_DAYS, WindowCheck, check_correction_time, correction_window_end, next_teaching_day};
