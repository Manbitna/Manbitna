//! Office pages of feature 003 (contracts/web-routes.md), under
//! `/s/{slug}/{role}/office/…` for the director and the administrator: the calendar and structure,
//! the staff directory, groups and rosters, the timetable editor and the one-off changes.
//!
//! The submodules `calendar`, `staff`, `groups`, `timetable` and `changes` are declared here by the
//! tasks of their user stories, each with its templates in `crates/app/templates/office/`; `calendar`
//! (US1), `staff` (US2), `groups` (US3) and `timetable` (US4) exist, `changes` follows with its story.

use axum::Router;

use crate::Config;

pub mod calendar;
pub mod groups;
pub mod staff;
pub mod timetable;

/// The routes of the office pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new().merge(calendar::routes()).merge(staff::routes()).merge(groups::routes()).merge(timetable::routes())
}
