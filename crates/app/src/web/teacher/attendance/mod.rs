//! The teacher's attendance pages of feature 004 (contracts/web-routes.md "Teacher and substitute"), under
//! `/s/{slug}/teacher/…`: `registers` (my registers), `sessions/{sessionId}/register` (the register, its
//! sync endpoint and the no-JS fallbacks), `absences` (my own reports) and, for the designated cover
//! coordinator, `cover` and `cover/absences`. A skeleton for now: the user stories add their routes and
//! templates (`crates/app/templates/attendance/`) here.

use axum::Router;

use crate::Config;

/// The routes of the teacher's attendance pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
