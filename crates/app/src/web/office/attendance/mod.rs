//! The office's attendance pages of feature 004 (contracts/web-routes.md "Office"), under
//! `/s/{slug}/{role}/…` for the director and the administrator (the cover pages also for the cover
//! coordinator): absences, the cover desk, outstanding registers, the release queue, the absent-pupils
//! list and the call sheet, pupil attendance and the attendance settings. A skeleton for now: the user
//! stories add their routes and templates (`crates/app/templates/attendance/`) here.

use axum::Router;

use crate::Config;

/// The routes of the office's attendance pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
