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
use crate::school_host::school_path;
use domain::{Action, Role};

pub mod attendance;
pub mod calendar;
pub mod changes;
pub mod groups;
pub mod inventory;
pub mod scan;
pub mod sessions;
pub mod staff;
pub mod timetable;
pub mod today;

/// Daily operations destinations, using each GET route's school-action or office-role guard. Every
/// page that shows these tabs (the six attendance pages, today, sessions and changes) takes them
/// from here, so a tab can never name an address its own page does not serve (015 FR-003).
///
/// The cover coordinator is a teacher-role membership who gets the cover desk and its absences and
/// nothing else of the office (004 R10), so for a teacher the list is those two, under
/// `/teacher/cover…`. `may` cannot decide the designation (a relationship, checked by the cover
/// pages before they render), so the variant is chosen by role: no other page that shows these tabs
/// opens for a teacher.
pub fn daily_ops_tabs(
    actor: &db::context::Actor,
    tr: i18n::Translator,
    active: &str,
) -> Vec<crate::ui::Tab> {
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let office = actor.role.is_office();
    let coordinator = actor.role == Role::Teacher;
    let cover_desk = coordinator || may(actor, Action::CoverDesk);
    [
        (
            "today",
            "office/today",
            "ops-tab-today",
            may(actor, Action::ViewSchedule),
        ),
        (
            "sessions",
            "office/sessions",
            "ops-tab-sessions",
            may(actor, Action::ViewSchedule),
        ),
        ("cover", "cover", "ops-tab-cover", cover_desk),
        (
            "outstanding",
            "registers/outstanding",
            "ops-tab-outstanding",
            office,
        ),
        ("absent", "attendance/absent", "ops-tab-absent", office),
        // The coordinator's own reports stay at `/teacher/absences`; the desk's list is under the desk.
        (
            "absences",
            if coordinator {
                "cover/absences"
            } else {
                "absences"
            },
            "ops-tab-absences",
            cover_desk,
        ),
        ("release", "registers/release", "ops-tab-release", office),
        (
            "settings",
            "admin/attendance-settings",
            "ops-tab-settings",
            may(actor, Action::ManageAttendanceSettings),
        ),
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
        .merge(inventory::routes())
        .merge(timetable::routes())
        .merge(sessions::routes())
        .merge(changes::routes())
        .merge(today::routes())
        .merge(scan::routes())
}
