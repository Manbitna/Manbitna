//! Roster completeness validation on register submit (feature 004 US3 T092; research R2, R3).

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::attendance::Mark;

/// Every pupil currently on the roster must have a non-null mark before submission succeeds.
/// Returns `Ok(())` when complete, or `Err(missing_student_ids)` in roster order.
pub fn validate_submit(
    roster_ids: &[Uuid],
    marks: &BTreeMap<Uuid, Option<Mark>>,
) -> Result<(), Vec<Uuid>> {
    let missing: Vec<Uuid> = roster_ids
        .iter()
        .copied()
        .filter(|id| marks.get(id).copied().flatten().is_none())
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}

/// Counts marks by value for the `register.submitted` audit event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkCounts {
    pub present: usize,
    pub absent: usize,
    pub late: usize,
    pub excused: usize,
}

pub fn count_marks(roster_ids: &[Uuid], marks: &BTreeMap<Uuid, Option<Mark>>) -> MarkCounts {
    let mut c = MarkCounts::default();
    for id in roster_ids {
        match marks.get(id).copied().flatten() {
            Some(Mark::Present) => c.present += 1,
            Some(Mark::Absent) => c.absent += 1,
            Some(Mark::Late) => c.late += 1,
            Some(Mark::Excused) => c.excused += 1,
            None => {}
        }
    }
    c
}
