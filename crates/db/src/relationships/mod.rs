//! Relationship facts between people and students (feature 002 T018; research R6).
//!
//! - [`family`]: guardian to child and student to own record, implemented by 002. Re-exported
//!   here, so other features call `db::relationships::guardians_of` and `guardian_children`.
//! - [`teacher`]: teaching-assignment reach, added by feature 003.
//! - [`cover`]: feature 004's part: the cover coordinator, access to a register (teacher of record,
//!   submitter inside the window, teaching-assignment read) and the cover reach of a substitute.

pub mod cover;
pub mod family;
pub mod teacher;

pub use family::*;
