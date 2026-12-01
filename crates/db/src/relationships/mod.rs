//! Relationship facts between people and students (feature 002 T018; research R6).
//!
//! - [`family`]: guardian to child and student to own record, implemented by 002. Re-exported
//!   here, so other features call `db::relationships::guardians_of` and `guardian_children`.
//! - [`teacher`]: teaching-assignment reach, added by feature 003 (empty until its groups story). 004 adds `cover.rs`.

pub mod family;
pub mod teacher;

pub use family::*;
