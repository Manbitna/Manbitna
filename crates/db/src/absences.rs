//! Teacher absences (feature 004 User Story 1; data-model.md `Teacher absence`; research R8, R10). A
//! skeleton for now: the audit actions. Report, edit, confirm, withdraw, amend, the lists, the affected
//! sessions (`app.affected_sessions`) and `report_audience` (the coordinator if one is designated, else the
//! administrators, and always the directors) arrive with User Story 1.
//!
//! An absence is evidence for feature 007 and never changes pay or creates a charge (FR-003): no function
//! here touches a pay table.

/// The audit actions of the absences. `absence.withdrawn` needs a reason.
pub mod actions {
    pub const REPORTED: &str = "absence.reported";
    pub const UPDATED: &str = "absence.updated";
    pub const CONFIRMED: &str = "absence.confirmed";
    /// Needs a reason: also written for the original of an amendment.
    pub const WITHDRAWN: &str = "absence.withdrawn";

    pub const ALL: [&str; 4] = [REPORTED, UPDATED, CONFIRMED, WITHDRAWN];
}
