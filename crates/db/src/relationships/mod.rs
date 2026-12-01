//! Relationship facts between people and students (feature 002 T018; research R6).
//!
//! - [`family`]: guardian to child and student to own record, implemented by 002. Re-exported
//!   here, so other features call `db::relationships::guardians_of` and `guardian_children`.
//! - Feature 003 adds `teacher.rs` (teaching-assignment reach) and 004 adds `cover.rs`.

pub mod family;

pub use family::*;
