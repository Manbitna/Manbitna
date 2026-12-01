//! Teacher pages of feature 003 (contracts/web-routes.md), under `/s/{slug}/teacher/…`: the next
//! session first, the week, and the roster of the groups the teacher is assigned to (names only).
//! Templates are in `crates/app/templates/schedule/`.
//!
//! `me` (US2) is the teacher's own record and `groups` (US3) their groups and rosters; the schedule
//! pages follow with their stories.

use axum::Router;

use crate::Config;

pub mod groups;
pub mod me;

/// The routes of the teacher pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new().merge(me::routes()).merge(groups::routes())
}
