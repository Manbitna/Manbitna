//! The effective mark (research R2): the latest correction's `to_mark`, else the submitted mark. The
//! database view `student_attendance_effective` computes the same thing and is the only read path.

use super::mark::{Mark, RegisterStatus};

/// A correction of a mark: its sequence number (1, 2, ...) and the mark it set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Correction {
    pub seq: i32,
    pub to_mark: Mark,
}

/// The mark in force: the correction with the highest sequence, else the submitted mark.
pub fn effective_mark(submitted: Mark, corrections: &[Correction]) -> Mark {
    corrections
        .iter()
        .max_by_key(|c| c.seq)
        .map_or(submitted, |c| c.to_mark)
}

/// Whether a pupil counts as absent (SC-005): the register is submitted, the session is not cancelled or
/// withdrawn (`session_counts`), and the effective mark is `absent`. An untouched or in-progress register,
/// and a cancelled session, never produce an absence. (`excused` is an absence the school has accepted
/// and is a separate mark.)
pub fn counts_as_absence(register: RegisterStatus, session_counts: bool, effective: Mark) -> bool {
    register == RegisterStatus::Submitted && session_counts && effective == Mark::Absent
}
