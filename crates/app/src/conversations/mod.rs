//! School conversations application support: live transport port, signed cursors, and outbox delivery
//! (feature 031, FR-007, FR-009–010).

pub mod delivery;
pub mod live;

pub use live::{LiveHandle, LiveNotifier, NoopLiveNotifier};
