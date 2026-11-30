//! Arabic text helpers for Manbitna (constitution principle I). Pure, no I/O, no dependencies,
//! builds for `wasm32-unknown-unknown`.
//!
//! - [`normalise`]: search normalisation (stored spelling is never altered).
//! - [`digits`]: Arabic-Indic / Western digit formatting and parsing.
//! - [`months`]: Gregorian and Hijri month names, date formatting.
//! - [`hijri`]: Umm al-Qura conversion from Gregorian dates (display only).
//! - [`bidi`]: isolates for emails, phone numbers and IDs.

pub mod bidi;
pub mod digits;
pub mod hijri;
pub mod months;
pub mod normalise;

pub use digits::DigitSystem;
pub use months::MonthNames;
pub use normalise::normalise;
