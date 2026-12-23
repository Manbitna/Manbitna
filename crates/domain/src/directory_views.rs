//! Which rows belong to a view of the short lists of 046 (`contracts/lists.md`).

/// Choose payer and the family statement: something is still owed.
pub fn owes(outstanding: i64) -> bool {
    outstanding > 0
}

/// Whether a notice recipient counts as having opened it; acknowledging means they did (046).
pub fn opened(state: &str) -> bool {
    matches!(state, "opened" | "acknowledged")
}
