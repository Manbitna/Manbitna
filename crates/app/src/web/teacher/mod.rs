//! Teacher pages of feature 003 (contracts/web-routes.md), under `/s/{slug}/teacher/…`: the next
//! session first, the week, and the roster of the groups the teacher is assigned to (names only).
//! Templates are in `crates/app/templates/schedule/`.
//!
//! `me` (US2) is the teacher's own record, `groups` (US3) their groups and rosters, and `schedule` (US6) their week.

use axum::Router;

use crate::Config;

pub mod attendance;
pub mod groups;
pub mod me;
pub mod schedule;
// 039 exceptional session
pub mod extra_sessions;

/// The routes of the teacher pages, mounted by [`super::routes`]. `attendance` is feature 004's.
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(me::routes())
        .merge(groups::routes())
        .merge(schedule::routes())
        .merge(attendance::routes())
        // 039 exceptional session
        .merge(extra_sessions::routes())
}
