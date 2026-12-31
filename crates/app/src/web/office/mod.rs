//! Office pages of feature 003 (contracts/web-routes.md), under
//! `/s/{slug}/{role}/office/…` for the director and the administrator: the calendar and structure,
//! the staff directory, groups and rosters, the timetable editor and the one-off changes.
//!
//! The submodules `calendar`, `staff`, `groups`, `timetable` and `changes` are declared here by the
//! tasks of their user stories, each with its templates in `crates/app/templates/office/`; `calendar`
//! (US1), `staff` (US2), `groups` (US3), `timetable` (US4), `sessions`, `changes` (US5) and `today` (US6) exist.

use axum::Router;

use crate::Config;

pub mod attendance;
pub mod calendar;
pub mod changes;
pub mod groups;
pub mod inventory;
pub mod scan;
pub mod session_list;
pub mod sessions;
pub mod staff;
pub mod timetable;
pub mod timetable_week;
pub mod today;
// 039 exceptional session
pub mod extra_sessions;

/// The routes of the office pages, mounted by [`super::routes`]. `attendance` is feature 004's.
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(attendance::routes())
        .merge(calendar::routes())
        .merge(staff::routes())
        .merge(groups::routes())
        .merge(inventory::routes())
        .merge(timetable::routes())
        .merge(timetable_week::routes())
        .merge(sessions::routes())
        .merge(changes::routes())
        .merge(today::routes())
        .merge(scan::routes())
        // 039 exceptional session
        .merge(extra_sessions::routes())
}
