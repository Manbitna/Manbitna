//! Office pages of feature 003 (contracts/web-routes.md), under
//! `/s/{slug}/{role}/office/…` for the director and the administrator: the calendar and structure,
//! the staff directory, groups and rosters, the timetable editor and the one-off changes.
//!
//! The submodules `calendar`, `staff`, `groups`, `timetable` and `changes` are declared here by the
//! tasks of their user stories, each with its templates in `crates/app/templates/office/`; `calendar`
//! (US1), `staff` (US2), `groups` (US3), `timetable` (US4), `sessions`, `changes` (US5) and `today` (US6) exist.

use axum::Router;

use crate::Config;
use crate::page::may;
use domain::Action;

pub mod attendance;
pub mod calendar;
pub mod changes;
pub mod groups;
pub mod sessions;
pub mod staff;
pub mod timetable;
pub mod today;

/// Daily operations destinations, using each GET route's school-action or office-role guard.
pub fn daily_ops_tabs(actor: &db::context::Actor, tr: i18n::Translator, active: &str) -> Vec<crate::ui::Tab> {
    let root = format!("/s/{}/{}", actor.school.slug, actor.role.as_str());
    let office = actor.role.is_office();
    [
        ("today", "office/today", "ops-tab-today", may(actor, Action::ViewSchedule)),
        ("sessions", "office/sessions", "ops-tab-sessions", may(actor, Action::ViewSchedule)),
        ("cover", "cover", "ops-tab-cover", may(actor, Action::CoverDesk)),
        ("outstanding", "registers/outstanding", "ops-tab-outstanding", office),
        ("absent", "attendance/absent", "ops-tab-absent", office),
        ("absences", "absences", "ops-tab-absences", may(actor, Action::CoverDesk)),
        ("release", "registers/release", "ops-tab-release", office),
        ("settings", "admin/attendance-settings", "ops-tab-settings", may(actor, Action::ManageAttendanceSettings)),
    ]
    .into_iter()
    .filter(|(_, _, _, allowed)| *allowed)
    .map(|(id, path, key, _)| crate::ui::Tab {
        label: tr.t(key),
        href: format!("{root}/{path}"),
        selected: id == active,
        badge: String::new(),
    })
    .collect()
}

/// The routes of the office pages, mounted by [`super::routes`]. `attendance` is feature 004's.
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(attendance::routes())
        .merge(calendar::routes())
        .merge(staff::routes())
        .merge(groups::routes())
        .merge(timetable::routes())
        .merge(sessions::routes())
        .merge(changes::routes())
        .merge(today::routes())
}
