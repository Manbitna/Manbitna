//! What the layout renders as navigation, from the table of [`crate::places`] (051), and the frozen list of
//! page ids the search still answers for apps released before it.
//!
//! A page appears only when the access policy lets this membership open it: every entry names the
//! [`Action`] its page checks (`page::may`, `domain::can`), so there is no second list of rules to
//! keep in step with the policy.

use domain::{Action, Decision, Member, Resource, Role};
use i18n::Translator;

use crate::page::home_path;
use crate::ui::NavItem;

/// One page an installed app may know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Stable id: `home`, `students`, …
    pub id: String,
    /// Fluent message of the label.
    pub label: &'static str,
    /// Icon of the sprite, without the `i-` prefix.
    pub icon: &'static str,
    pub href: String,
}

/// A page of the table: where it is under `/s/{slug}/{role}/` and which action opens it.
struct Def {
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    path: &'static str,
    action: Action,
    /// Roles the policy would allow but whose area this page is not in. The students directory is
    /// the office's and the finance officer's: a teacher reaches students through their groups. The
    /// calendar page sits in the office area, which a teacher never opens.
    hide_from: &'static [Role],
}

/// The roles whose navigation is the office's rail (027 FR-001); the others keep their own.
const OFFICE: &[Role] = &[Role::Director, Role::Administrator];
/// Every role but the office's: entries only the office's rail replaces (027 FR-001).
const NOT_OFFICE: &[Role] = &[Role::Teacher, Role::Guardian, Role::Student, Role::FinanceOfficer];
// 040 behaviour notes: «ملاحظاتي» is the teacher's alone.
const NOT_TEACHER: &[Role] = &[Role::Director, Role::Administrator, Role::Guardian, Role::Student, Role::FinanceOfficer];

/// The pages and ids the apps released before 051 know. Frozen: new pages belong to [`crate::places`].
const DEFS: &[Def] = &[
    Def { id: "inbox", label: "inbox-title", icon: "inbox", path: "inbox", action: Action::ViewInbox, hide_from: OFFICE },
    Def { id: "profile", label: "family-profile-title", icon: "user", path: "profile", action: Action::ViewHome(Role::Student), hide_from: &[] },
    // The office's rail, in the order of screens.md "Shared layout" (027 FR-001). Every destination the
    // earlier rail had stays: the cover desk, absences and release stay one tab away on these pages
    // (`daily_ops_tabs`), the directories and settings keep their sections below (FR-002).
    Def { id: "today", label: "today-title", icon: "sun", path: "office/today", action: Action::ViewSchedule, hide_from: &[Role::Teacher] },
    Def { id: "sessions", label: "nav-sessions-search", icon: "search", path: "office/sessions", action: Action::ViewSchedule, hide_from: &[Role::Teacher] },
    Def { id: "timetable", label: "timetable-title", icon: "calendar-days", path: "office/timetables", action: Action::ViewDraftTimetable, hide_from: &[] },
    Def { id: "groups", label: "groups-title", icon: "users", path: "office/groups", action: Action::ViewGroups, hide_from: &[] },
    // Without a selected group the entry asks which group before it opens its week (screens.md).
    Def { id: "activities", label: "activities-title", icon: "calendar-days", path: "office/activities", action: Action::ManageActivities, hide_from: &[] },
    Def { id: "group-week", label: "nav-group-week", icon: "calendar-days", path: "office/groups?pick=week", action: Action::ViewGroups, hide_from: &[] },
    Def { id: "notification-center", label: "notification-center-title", icon: "bell", path: "notifications", action: Action::ViewSchedule, hide_from: NOT_OFFICE },
    Def { id: "inbox", label: "inbox-title", icon: "inbox", path: "inbox", action: Action::ViewInbox, hide_from: NOT_OFFICE },
    Def { id: "conversations", label: "conversations-nav", icon: "message-circle", path: "conversations", action: Action::ViewConversations, hide_from: NOT_OFFICE },
    Def { id: "suggestions", label: "suggestions-title", icon: "inbox", path: "suggestions", action: Action::ViewSuggestionBox, hide_from: NOT_OFFICE },
    // 040 behaviour notes: the direction's feed (FR-019), Director role only.
    Def { id: "behaviour-notes", label: "behaviour-feed-title", icon: "thumbs-up", path: "behaviour-notes", action: Action::DirectBehaviourNotes, hide_from: &[] },
    Def { id: "calendar", label: "calendar-title", icon: "calendar", path: "office/calendar", action: Action::ViewCalendar, hide_from: &[Role::Teacher] },
    // Less important than the daily run, so it opens the fold (the user's call, 027 screens.md).
    Def { id: "late-registers", label: "outstanding-title", icon: "clipboard-check", path: "registers/outstanding", action: Action::ViewSchedule, hide_from: &[Role::Teacher] },
    Def { id: "my-week", label: "schedule-teacher-title", icon: "calendar-days", path: "schedule", action: Action::ViewOwnSchedule, hide_from: &[] },
    Def { id: "my-week", label: "schedule-family-title", icon: "calendar-days", path: "schedule", action: Action::ViewHome(Role::Student), hide_from: &[] },
    // 019 US4: one entry to the children's weeks; the children themselves stay a switcher (012 FR-017).
    Def { id: "children-timetable", label: "nav-children-timetable", icon: "calendar-days", path: "schedule", action: Action::ViewHome(Role::Guardian), hide_from: &[] },
    Def { id: "students", label: "students-directory-title", icon: "graduation-cap", path: "students", action: Action::ListStudents, hide_from: &[Role::Teacher] },
    Def { id: "my-groups", label: "groups-teacher-title", icon: "users", path: "groups", action: Action::ViewOwnSchedule, hide_from: &[] },
    // 040 behaviour notes: a teacher's own notes «ملاحظاتي» (FR-024); writing is checked per pupil.
    Def { id: "my-behaviour-notes", label: "behaviour-mine-title", icon: "thumbs-up", path: "behaviour-notes", action: Action::ViewOwnSchedule, hide_from: NOT_TEACHER },
    Def { id: "staff", label: "teachers-directory-title", icon: "user", path: "office/staff", action: Action::ViewStaffDirectory, hide_from: &[] },
    Def { id: "my-record", label: "staff-me-title", icon: "user", path: "me", action: Action::ViewOwnSchedule, hide_from: &[] },
    // Last for the other roles, so it folds into "المزيد" before the daily tabs do.
    Def { id: "conversations", label: "conversations-nav", icon: "message-circle", path: "conversations", action: Action::ViewConversations, hide_from: OFFICE },
    Def { id: "suggestions", label: "suggestions-title", icon: "inbox", path: "suggestions", action: Action::ViewSuggestionBox, hide_from: OFFICE },
    Def { id: "people", label: "admin-nav-people", icon: "user-plus", path: "admin/people", action: Action::ViewPeople, hide_from: &[] },
    Def { id: "employees", label: "employees-directory-title", icon: "users", path: "admin/employees", action: Action::ViewStaffDirectory, hide_from: &[] },
    Def { id: "inventory", label: "inventory-title", icon: "layout-grid", path: "office/inventory", action: Action::ManageInventory, hide_from: &[] },
    Def { id: "tuition", label: "area-tuition-title", icon: "banknote", path: "finance/tuition", action: Action::ViewTuition, hide_from: &[] },
    Def { id: "settings", label: "settings-title", icon: "settings", path: "admin/settings", action: Action::ManageSettings, hide_from: &[] },
    // 051: «إدارة المدرسة», until the new menu replaces the entries above. Both office roles open the inventory,
    // so both have a row.
    Def { id: "admin", label: "nav-administration", icon: "school", path: "admin", action: Action::ManageInventory, hide_from: NOT_OFFICE },
];

pub(crate) fn allowed(member: &Member, action: Action) -> bool {
    matches!(
        domain::can(&domain::Actor::Member(member.clone()), action, &Resource::School(member.school_id)),
        Decision::Allow
    )
}

/// The navigation of `member` in the school `slug`, in order, nothing current yet (see [`mark`]).
/// A guardian's children are not entries: they are a switcher in the guardian's page (FR-017).
pub fn items(member: &Member, slug: &str) -> Vec<Entry> {
    let root = home_path(slug, member.role);
    let mut list = vec![Entry {
        id: "home".to_string(),
        label: "nav-home",
        icon: "house",
        href: root.clone(),
    }];
    for d in DEFS {
        if d.hide_from.contains(&member.role) || !allowed(member, d.action) {
            continue;
        }
        list.push(Entry {
            id: d.id.to_string(),
            label: d.label,
            icon: d.icon,
            href: format!("{root}{}", d.path),
        });
    }
    list
}

/// A run of the side navigation.
#[derive(Clone, Debug, Default)]
pub struct NavGroup {
    pub label: String,
    pub items: Vec<NavItem>,
    /// The run sits at the foot, above the person (051 FR-001).
    pub foot: bool,
}

/// What the layout renders: the side navigation's sections and the phone bar.
#[derive(Clone, Debug, Default)]
pub struct NavView {
    /// Accessible name of both navigations.
    pub label: String,
    /// The side navigation: the menu of 051 ([`crate::places::menu`]), and «إدارة المدرسة» at its foot.
    pub side: Vec<NavGroup>,
    /// Where the menu asks for its counts.
    pub counts_src: String,
    /// The tabs of the page, whose counts the bar asks for too.
    pub tabs: String,
    /// The phone bar ([`crate::places::bar`]).
    pub bar: Vec<NavItem>,
    /// Account (the side navigation's foot).
    pub foot: Vec<NavItem>,
}

/// The words and the three lists of `list`. A person with only a home has nothing to navigate, so
/// there is no navigation (`None`).
pub fn view(menu: &[crate::places::Entry], bar: &[crate::places::Entry], tr: Translator) -> Option<NavView> {
    if menu.len() < 2 {
        return None;
    }
    let item = |e: &crate::places::Entry| NavItem {
        label: tr.t(e.label),
        href: e.href.clone(),
        icon: e.icon.to_string(),
        current: e.current,
        // The count arrives after the page (051 FR-016).
        slot: if e.id == "home" || e.id == "admin" { String::new() } else { e.id.to_string() },
        ..NavItem::default()
    };
    let side = [false, true]
        .into_iter()
        .map(|foot| NavGroup { label: String::new(), items: menu.iter().filter(|e| e.foot == foot).map(item).collect(), foot })
        .filter(|g| !g.items.is_empty())
        .collect();
    let counts_src = menu.first().map(|home| format!("{}menu/counts", home.href)).unwrap_or_default();
    // The bar asks for its own counts: a slot each, filled by `menu/counts` (051 FR-016).
    let bar = bar.iter().map(|e| NavItem { slot: if matches!(e.id, "home" | "school" | "scan") { String::new() } else { e.id.to_string() }, ..item(e) }).collect();
    Some(NavView {
        label: tr.t("nav-label"),
        side,
        counts_src,
        tabs: String::new(),
        bar,
        foot: vec![NavItem {
            label: tr.t("nav-account"),
            href: "/account".to_string(),
            icon: "user".to_string(),
            ..NavItem::default()
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Permission;
    use uuid::Uuid;

    fn ids(role: Role, grants: &[Permission]) -> Vec<String> {
        let member = Member { school_id: Uuid::nil(), membership_id: Uuid::nil(), person_id: Uuid::nil(), role, grants: grants.to_vec() };
        items(&member, "sidr").into_iter().map(|e| e.id).collect()
    }

    #[test]
    fn installed_apps_keep_the_ids_they_know_and_only_those_they_may_open() {
        let director = ids(Role::Director, &[Permission::ManageRoles, Permission::Tuition]);
        assert!(["today", "sessions", "timetable", "group-week", "staff", "tuition"].iter().all(|id| director.iter().any(|x| x == id)));
        let teacher = ids(Role::Teacher, &[]);
        assert!(teacher.iter().any(|x| x == "my-week"));
        assert!(!teacher.iter().any(|x| x == "today" || x == "students" || x == "tuition"));
    }
}
