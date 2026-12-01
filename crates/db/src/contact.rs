//! Contact attempts (feature 004 User Story 6; data-model.md `Family contact attempt`; research R13). A
//! skeleton for now: the audit action. Starting a call (the guardian's current number through 002's
//! `app.reveal_contact_number`, for the `tel:` URI only) and recording its outcome arrive with User Story 6.
//!
//! A row stores a reference to the number dialled, never the digits, and its outcome is set once. A call
//! and a notice acknowledgement (feature 005) are different events and are never joined.

/// The audit actions of the contact attempts: the attempt, not the number.
pub mod actions {
    pub const ATTEMPTED: &str = "contact.attempted";

    pub const ALL: [&str; 1] = [ATTEMPTED];
}
