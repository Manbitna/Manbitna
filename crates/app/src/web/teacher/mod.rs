//! Teacher pages of feature 003 (contracts/web-routes.md), under `/s/{slug}/teacher/…`: the next
//! session first, the week, and the roster of the groups the teacher is assigned to (names only).
//! Templates are in `crates/app/templates/schedule/`.
//!
//! The pages are added by the tasks of the user stories; until then the module has no routes.

use axum::Router;

use crate::Config;

pub mod me;

/// The routes of the teacher pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new().merge(me::routes())
}
