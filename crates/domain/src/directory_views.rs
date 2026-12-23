//! Which rows belong to a view of the short lists of 046 (`contracts/lists.md`).

/// Choose payer and the family statement: something is still owed.
pub fn owes(outstanding: i64) -> bool {
    outstanding > 0
}
