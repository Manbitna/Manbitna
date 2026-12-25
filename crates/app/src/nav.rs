//! The navigation of a signed-in person (feature 001, FR-012; web-routes.md "Navigation").
//!
//! One model for every role: [`items`] turns the active membership (role and grants) into the
//! ordered list of pages it can open. The side navigation (#20, from 600 px) renders that list. The
//! bottom tab bar (#19, phones) and the School page are the apps' layout of the same pages (033
//! FR-021 to FR-024): [`phone_bar`] and [`school_sections`]. Pages mark their own entry as current.
//!
//! A page appears only when the access policy lets this membership open it: every entry names the
//! [`Action`] its page checks (`page::may`, `domain::can`), so there is no second list of rules to
//! keep in step with the policy. The few entries that the policy would allow but that belong to
//! another role's area (`hide_from`) are the only extra rule, and each says why. A page that does
//! not exist yet has no entry; adding the page adds its row to [`DEFS`].

use domain::{Action, Decision, Member, Resource, Role};
use i18n::Translator;

use crate::page::home_path;
use crate::ui::NavItem;

/// The labelled sections of the side navigation (012 FR-015, research R6). Entries without one (the
/// home, the inbox) come first; the sections follow in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Today,
    Community,
    Admin,
    /// The office's own rail (027 FR-001, screens.md "Shared layout"): "المكتب" holds the home, then the
    /// daily follow-up, the planning and the communication and administration runs.
    Office,
    Daily,
    Planning,
    Comms,
    /// The first run behind the office rail's "المزيد": no heading of its own.
    More,
}

impl Section {
    pub fn label_key(self) -> &'static str {
        match self {
            Section::Today => "nav-section-today",
            Section::Community => "nav-section-community",
            Section::Admin => "nav-section-admin",
            Section::Office => "nav-section-office",
            Section::Daily => "nav-section-daily",
            Section::Planning => "nav-section-planning",
            Section::Comms => "nav-section-comms",
            Section::More => "nav-more",
        }
    }
}

/// One destination of the navigation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Stable id: `home`, `students`, … (tests and `data-nav`).
    pub id: String,
    /// Fluent message of the label.
    pub label: &'static str,
    /// Icon of the sprite, without the `i-` prefix.
    pub icon: &'static str,
    pub href: String,
    pub section: Option<Section>,
    /// True for the entry of the page being shown.
    pub current: bool,
    // 040 behaviour notes
    /// A count shown on the entry (the «ملاحظات السلوك» unread notes); 0 for none.
    pub badge: u32,
    /// Paths (whole addresses) whose pages belong to this entry: the entry's own page and the pages
    /// reached from it (a record from its list).
    pub owns: Vec<String>,
}

/// A page of the table: where it is under `/s/{slug}/{role}/` and which action opens it.
struct Def {
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    path: &'static str,
    /// More pages under the same entry (paths after the role).
    also: &'static [&'static str],
    action: Action,
    /// Roles the policy would allow but whose area this page is not in. The students directory is
    /// the office's and the finance officer's: a teacher reaches students through their groups. The
    /// calendar page sits in the office area, which a teacher never opens.
    hide_from: &'static [Role],
    section: Option<Section>,
}

use Section::{Admin, Community, Comms, Daily, More, Planning, Today};

/// The roles whose navigation is the office's rail (027 FR-001); the others keep their own.
const OFFICE: &[Role] = &[Role::Director, Role::Administrator];
/// Every role but the office's: entries only the office's rail replaces (027 FR-001).
const NOT_OFFICE: &[Role] = &[Role::Teacher, Role::Guardian, Role::Student, Role::FinanceOfficer];
// 040 behaviour notes: «ملاحظاتي» is the teacher's alone.
const NOT_TEACHER: &[Role] = &[Role::Director, Role::Administrator, Role::Guardian, Role::Student, Role::FinanceOfficer];

/// Every page that has an entry, in the order of the navigation: unsectioned entries first, then
/// each section's entries (FR-015). Pages not listed here do not exist yet.
const DEFS: &[Def] = &[
    Def { id: "inbox", label: "inbox-title", icon: "inbox", path: "inbox", also: &[], action: Action::ViewInbox, hide_from: OFFICE, section: None },
    Def { id: "profile", label: "family-profile-title", icon: "user", path: "profile", also: &[], action: Action::ViewHome(Role::Student), hide_from: &[], section: None },
    // The office's rail, in the order of screens.md "Shared layout" (027 FR-001). Every destination the
    // earlier rail had stays: the cover desk, absences and release stay one tab away on these pages
    // (`daily_ops_tabs`), the directories and settings keep their sections below (FR-002).
    Def { id: "today", label: "today-title", icon: "sun", path: "office/today", also: &["office/changes", "cover", "attendance", "office/attendance"], action: Action::ViewSchedule, hide_from: &[Role::Teacher], section: Some(Daily) },
    Def { id: "sessions", label: "nav-sessions-search", icon: "search", path: "office/sessions", also: &[], action: Action::ViewSchedule, hide_from: &[Role::Teacher], section: Some(Daily) },
    Def { id: "timetable", label: "timetable-title", icon: "calendar-days", path: "office/timetables", also: &["office/publications"], action: Action::ViewDraftTimetable, hide_from: &[], section: Some(Planning) },
    Def { id: "groups", label: "groups-title", icon: "users", path: "office/groups", also: &["office/enrolments", "office/students"], action: Action::ViewGroups, hide_from: &[], section: Some(Planning) },
    // Without a selected group the entry asks which group before it opens its week (screens.md).
    Def { id: "activities", label: "activities-title", icon: "calendar-days", path: "office/activities", also: &[], action: Action::ManageActivities, hide_from: &[], section: Some(Planning) },
    Def { id: "group-week", label: "nav-group-week", icon: "calendar-days", path: "office/groups?pick=week", also: &[], action: Action::ViewGroups, hide_from: &[], section: Some(Planning) },
    Def { id: "notification-center", label: "notification-center-title", icon: "bell", path: "notifications", also: &[], action: Action::ViewSchedule, hide_from: NOT_OFFICE, section: Some(Comms) },
    Def { id: "inbox", label: "inbox-title", icon: "inbox", path: "inbox", also: &[], action: Action::ViewInbox, hide_from: NOT_OFFICE, section: Some(Comms) },
    Def { id: "conversations", label: "conversations-nav", icon: "message-circle", path: "conversations", also: &[], action: Action::ViewConversations, hide_from: NOT_OFFICE, section: Some(Comms) },
    Def { id: "suggestions", label: "suggestions-title", icon: "inbox", path: "suggestions", also: &[], action: Action::ViewSuggestionBox, hide_from: NOT_OFFICE, section: Some(Comms) },
    // 040 behaviour notes: the direction's feed (FR-019), Director role only.
    Def { id: "behaviour-notes", label: "behaviour-feed-title", icon: "thumbs-up", path: "behaviour-notes", also: &[], action: Action::DirectBehaviourNotes, hide_from: &[], section: Some(Comms) },
    Def { id: "calendar", label: "calendar-title", icon: "calendar", path: "office/calendar", also: &["office/rooms"], action: Action::ViewCalendar, hide_from: &[Role::Teacher], section: Some(Comms) },
    // Less important than the daily run, so it opens the fold (the user's call, 027 screens.md).
    Def { id: "late-registers", label: "outstanding-title", icon: "clipboard-check", path: "registers/outstanding", also: &["registers"], action: Action::ViewSchedule, hide_from: &[Role::Teacher], section: Some(More) },
    Def { id: "my-week", label: "schedule-teacher-title", icon: "calendar-days", path: "schedule", also: &["registers", "sessions", "absences"], action: Action::ViewOwnSchedule, hide_from: &[], section: Some(Today) },
    Def { id: "my-week", label: "schedule-family-title", icon: "calendar-days", path: "schedule", also: &[], action: Action::ViewHome(Role::Student), hide_from: &[], section: Some(Today) },
    // 019 US4: one entry to the children's weeks; the children themselves stay a switcher (012 FR-017).
    Def { id: "children-timetable", label: "nav-children-timetable", icon: "calendar-days", path: "schedule", also: &[], action: Action::ViewHome(Role::Guardian), hide_from: &[], section: Some(Today) },
    Def { id: "students", label: "students-directory-title", icon: "graduation-cap", path: "students", also: &[], action: Action::ListStudents, hide_from: &[Role::Teacher], section: Some(Community) },
    Def { id: "my-groups", label: "groups-teacher-title", icon: "users", path: "groups", also: &["students"], action: Action::ViewOwnSchedule, hide_from: &[], section: Some(Community) },
    // 040 behaviour notes: a teacher's own notes «ملاحظاتي» (FR-024); writing is checked per pupil.
    Def { id: "my-behaviour-notes", label: "behaviour-mine-title", icon: "thumbs-up", path: "behaviour-notes", also: &[], action: Action::ViewOwnSchedule, hide_from: NOT_TEACHER, section: Some(Community) },
    Def { id: "staff", label: "teachers-directory-title", icon: "user", path: "office/staff", also: &[], action: Action::ViewStaffDirectory, hide_from: &[], section: Some(Community) },
    Def { id: "my-record", label: "staff-me-title", icon: "user", path: "me", also: &[], action: Action::ViewOwnSchedule, hide_from: &[], section: Some(Community) },
    // Last for the other roles, so it folds into "المزيد" before the daily tabs do.
    Def { id: "conversations", label: "conversations-nav", icon: "message-circle", path: "conversations", also: &[], action: Action::ViewConversations, hide_from: OFFICE, section: Some(Community) },
    Def { id: "suggestions", label: "suggestions-title", icon: "inbox", path: "suggestions", also: &[], action: Action::ViewSuggestionBox, hide_from: OFFICE, section: Some(Community) },
    Def { id: "people", label: "admin-nav-people", icon: "user-plus", path: "admin/people", also: &[], action: Action::ViewPeople, hide_from: &[], section: Some(Community) },
    Def { id: "employees", label: "employees-directory-title", icon: "users", path: "admin/employees", also: &[], action: Action::ViewStaffDirectory, hide_from: &[], section: Some(Admin) },
    Def { id: "inventory", label: "inventory-title", icon: "layout-grid", path: "office/inventory", also: &[], action: Action::ManageInventory, hide_from: &[], section: Some(Admin) },
    Def { id: "tuition", label: "area-tuition-title", icon: "banknote", path: "finance/tuition", also: &[], action: Action::ViewTuition, hide_from: &[], section: Some(Admin) },
    Def { id: "pay", label: "area-pay-title", icon: "wallet", path: "finance/pay", also: &[], action: Action::ViewSalary, hide_from: &[], section: Some(Admin) },
    Def { id: "settings", label: "settings-title", icon: "settings", path: "admin/settings", also: &["admin/campuses"], action: Action::ManageSettings, hide_from: &[], section: Some(Admin) },
    // 049: «إدارة المدرسة», until the new menu replaces the entries above. Both office roles open the inventory,
    // so both have a row.
    Def { id: "admin", label: "nav-administration", icon: "school", path: "admin", also: &[], action: Action::ManageInventory, hide_from: NOT_OFFICE, section: Some(Admin) },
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
        section: OFFICE.contains(&member.role).then_some(Section::Office),
        current: false,
        badge: 0,
        // The home owns only itself: every other page is under it.
        owns: vec![root.clone(), root.trim_end_matches('/').to_string()],
    }];
    for d in DEFS {
        if d.hide_from.contains(&member.role) || !allowed(member, d.action) {
            continue;
        }
        let mut owns = vec![format!("{root}{}", d.path)];
        owns.extend(d.also.iter().map(|p| format!("{root}{p}")));
        list.push(Entry {
            id: d.id.to_string(),
            label: d.label,
            icon: d.icon,
            href: format!("{root}{}", d.path),
            section: d.section,
            current: false,
            badge: 0,
            owns,
        });
    }
    list
}

/// Marks the entry of the page at `path`: the one with the longest owned address that is the
/// path or a parent of it. A page that belongs to no entry (the account) marks nothing.
pub fn mark(list: &mut [Entry], path: &str) {
    let path = path.trim_end_matches('/');
    let mut best: Option<(usize, usize)> = None;
    for (i, e) in list.iter().enumerate() {
        for owned in &e.owns {
            let owned = owned.trim_end_matches('/');
            // The home's own address is a prefix of every page of the role: it matches exactly.
            let hit = if e.id == "home" { path == owned } else { path == owned || path.strip_prefix(owned).is_some_and(|r| r.starts_with('/')) };
            if hit && best.is_none_or(|(_, len)| owned.len() > len) {
                best = Some((i, owned.len()));
            }
        }
    }
    for (i, e) in list.iter_mut().enumerate() {
        e.current = best.is_some_and(|(b, _)| b == i);
    }
}

/// The roles whose phone bar ends with the School page (033 FR-019); every other role has the
/// four destinations of the simple layout.
pub const HUB: &[Role] = &[Role::Director, Role::Administrator, Role::Teacher, Role::FinanceOfficer];

fn entry(root: &str, id: &str, label: &'static str, icon: &'static str, path: &str) -> Entry {
    let href = format!("{root}{path}");
    Entry { id: id.to_string(), label, icon, owns: vec![href.clone()], href, section: None, current: false, badge: 0 }
}

/// The phone's bottom bar (033 FR-021), the same destinations as the apps' `RoleLayout.kt`. `list`
/// is [`items`] of the member; `scan` says whether they may use the entrance scanner.
pub fn phone_bar(member: &Member, slug: &str, list: &[Entry], scan: bool, chat: bool) -> Vec<Entry> {
    let root = home_path(slug, member.role);
    let hub = HUB.contains(&member.role);
    let find = |id: &str| list.iter().find(|e| e.id == id);
    let mut bar: Vec<Entry> = find("home").into_iter().cloned().collect();
    if OFFICE.contains(&member.role) {
        bar.extend(find("timetable").cloned().map(|e| Entry { label: "nav-timetable", ..e }));
    } else if member.role == Role::Teacher {
        let mut registers = entry(&root, "registers", "nav-registers", "clipboard-check", "registers");
        registers.owns.push(format!("{root}sessions"));
        bar.push(registers);
    } else if !hub {
        let mut attendance = entry(&root, "attendance", "nav-attendance", "clipboard-check", "attendance");
        attendance.owns.push(format!("{root}child"));
        bar.push(attendance);
        bar.extend(find("my-week").or_else(|| find("children-timetable")).cloned().map(|e| Entry { id: "week".to_string(), label: "nav-week", ..e }));
    }
    if scan && (OFFICE.contains(&member.role) || member.role == Role::Teacher) {
        bar.push(entry(&root, "scan", "nav-scan", "camera", "office/scan"));
    }
    if let Some(first) = find("conversations").filter(|_| chat).or_else(|| find("inbox")) {
        let owns = ["conversations", "inbox", "suggestions"].iter().filter_map(|id| find(id)).flat_map(|e| e.owns.clone()).collect();
        bar.push(Entry { id: "messages".to_string(), label: "nav-messages", icon: "message-circle", owns, badge: 0, ..first.clone() });
    }
    if hub {
        // The School tab stays marked on the pages opened from it: it owns every page it lists.
        let mut school = entry(&root, "school", "nav-school", "layout-grid", "school");
        school.owns.extend(school_sections(member, slug, list, scan).into_iter().flat_map(|(_, e)| e).flat_map(|e| e.owns));
        bar.push(school);
    }
    bar
}

/// The Messages segments of a phone, in order, each with its label key (033 FR-015, FR-025). `list`
/// already holds only the pages the person may open; `chat` is the school's group chat opt-in.
pub fn message_segments(list: &[Entry], chat: bool) -> Vec<(&'static str, &Entry)> {
    [("inbox", "inbox-announcements"), ("conversations", "conversations-nav"), ("suggestions", "suggestions-title")]
        .into_iter()
        .filter(|(id, _)| chat || *id != "conversations")
        .filter_map(|(id, key)| list.iter().find(|e| e.id == id).map(|e| (key, e)))
        .collect()
}

/// One row of a School section: an entry of the side navigation by id, or a page the rail reaches
/// from another page (so it has no entry of its own).
enum Row {
    Nav(&'static str),
    Page(&'static str, &'static str, &'static str, &'static str, Action, &'static [Role]),
}

use Row::{Nav, Page};

const TEACHER: &[Role] = &[Role::Teacher];

/// The School page's sections in order (033 FR-003, `contracts/layouts.md`): the pages the apps
/// have first, then those only the web has (FR-024).
const SCHOOL: &[(&str, &[Row])] = &[
    ("nav-section-community", &[
        Nav("students"),
        Page("guardians", "guardians-directory-title", "users", "guardians", Action::SearchGuardians, OFFICE),
        Nav("groups"),
        Nav("my-groups"),
        Nav("staff"),
        Nav("my-record"),
        Nav("inventory"),
        Nav("notification-center"),
        Nav("behaviour-notes"),
        Nav("my-behaviour-notes"),
    ]),
    ("nav-section-planning", &[
        Nav("my-week"),
        Nav("timetable"),
        Nav("group-week"),
        Nav("calendar"),
        Nav("activities"),
        Page("changes", "changes-title", "refresh-cw", "office/changes", Action::ManageSessionChanges, OFFICE),
        Page("extra-sessions", "extra-list-title", "plus", "office/extra-sessions", Action::ViewSchedule, OFFICE),
        Page("cover", "cover-desk-title", "users", "cover", Action::CoverDesk, OFFICE),
        Page("absences", "absence-office-title", "clock", "absences", Action::CoverDesk, OFFICE),
        Page("my-absences", "absence-my-title", "clock", "absences", Action::ViewOwnSchedule, TEACHER),
    ]),
    ("nav-section-attendance", &[
        Nav("today"),
        Nav("late-registers"),
        Page("absent", "absent-today-title", "user", "attendance/absent", Action::ViewSchedule, OFFICE),
        Page("release", "release-queue-title", "log-out", "registers/release", Action::ViewSchedule, OFFICE),
        Page("registers", "nav-registers", "clipboard-check", "registers", Action::ViewOwnSchedule, TEACHER),
        Page("attendance-settings", "attendance-settings-title", "settings", "admin/attendance-settings", Action::ManageAttendanceSettings, OFFICE),
        Nav("sessions"),
        Page("progress-settings", "progress-settings", "settings", "office/progress-settings", Action::ManageProgressSettings, OFFICE),
    ]),
    ("nav-section-finance", &[Nav("tuition"), Nav("pay")]),
    ("nav-section-admin", &[
        Nav("people"),
        Nav("employees"),
        Nav("settings"),
        Nav("admin"),
        Page("campuses", "admin-nav-campuses", "school", "admin/campuses", Action::ManageCampuses, OFFICE),
        Page("grants", "admin-nav-grants", "shield-check", "admin/grants", Action::ManageGrants, OFFICE),
        Page("audit", "admin-nav-audit", "file-text", "admin/audit", Action::ViewAudit, OFFICE),
        Page("support", "admin-nav-support", "circle-help", "admin/support", Action::ManageSupportGrants, OFFICE),
    ]),
];

/// The School page's sections for `member`: only what they may open, and no empty section (033
/// FR-005). Empty for the simple layout.
pub fn school_sections(member: &Member, slug: &str, list: &[Entry], scan: bool) -> Vec<(&'static str, Vec<Entry>)> {
    if !HUB.contains(&member.role) {
        return Vec::new();
    }
    let root = home_path(slug, member.role);
    let mut out: Vec<(&'static str, Vec<Entry>)> = SCHOOL
        .iter()
        .map(|(key, rows)| {
            let entries = rows
                .iter()
                .filter_map(|row| match row {
                    Nav(id) => list.iter().find(|e| e.id == *id).cloned(),
                    Page(id, label, icon, path, action, roles) => {
                        (roles.contains(&member.role) && allowed(member, *action)).then(|| entry(&root, id, label, icon, path))
                    }
                })
                .collect::<Vec<_>>();
            (*key, entries)
        })
        .collect();
    if scan
        && (OFFICE.contains(&member.role) || member.role == Role::Teacher)
        && let Some((_, rows)) = out.iter_mut().find(|(k, _)| *k == "nav-section-attendance")
    {
        rows.push(entry(&root, "scan", "scan-entrance-title", "camera", "office/scan"));
    }
    out.retain(|(_, rows)| !rows.is_empty());
    out
}

/// A run of the side navigation under one heading (empty for the unsectioned entries).
#[derive(Clone, Debug, Default)]
pub struct NavGroup {
    pub label: String,
    pub items: Vec<NavItem>,
    /// The office rail folds its directories and settings behind "المزيد" so it fits a 900 px window
    /// (027 FR-002): set on the first and the last folded group.
    pub fold_start: bool,
    pub fold_end: bool,
    /// On the first folded group: a folded entry is the current page, so the fold is open.
    pub fold_open: bool,
}

/// The School page's shortcuts (033 FR-008), the same as the apps' `favourites`: up to three, and
/// only what the role may open. "search" is the people search, which the page adds itself.
pub fn favourite_ids(role: Role) -> &'static [&'static str] {
    match role {
        Role::Director | Role::Administrator => &["students", "late-registers", "tuition"],
        Role::FinanceOfficer => &["tuition", "students", "search"],
        _ => &[],
    }
}

/// What the layout renders: the side navigation's sections and the phone bar.
#[derive(Clone, Debug, Default)]
pub struct NavView {
    /// Accessible name of both navigations.
    pub label: String,
    /// The word on the rail's fold.
    pub more_label: String,
    /// The side navigation: every entry, grouped by section in order (FR-015).
    pub side: Vec<NavGroup>,
    /// The phone bar ([`phone_bar`]).
    pub bar: Vec<NavItem>,
    /// Account (the side navigation's foot).
    pub foot: Vec<NavItem>,
}

pub fn view_item(e: &Entry, tr: Translator) -> NavItem {
    NavItem {
        label: tr.t(e.label),
        href: e.href.clone(),
        icon: e.icon.to_string(),
        badge: if e.badge > 0 { crate::ui::badge_text(e.badge) } else { String::new() },
        badge_label: if e.badge > 0 {
            format!("{}، {} {}", tr.t(e.label), crate::ui::badge_text(e.badge), tr.t("behaviour-feed-summary-unread"))
        } else {
            String::new()
        },
        current: e.current,
        // The unread count is asked for once the phone bar is on screen (033 FR-016), so no page pays for it up front.
        badge_src: match e.href.rsplit_once('/') {
            Some((root, _)) if e.id == "messages" => format!("{root}/messages/badge"),
            _ => String::new(),
        },
    }
}

/// The words and the three lists of `list`. A person with only a home has nothing to navigate, so
/// there is no navigation (`None`).
pub fn view(list: &[Entry], bar: &[Entry], tr: Translator) -> Option<NavView> {
    if list.len() < 2 {
        return None;
    }
    let flat: Vec<NavItem> = list.iter().map(|e| view_item(e, tr)).collect();
    // DEFS lists sections contiguously, so consecutive entries of one section form its group.
    let mut side: Vec<NavGroup> = Vec::new();
    let mut last: Option<Option<Section>> = None;
    for (e, item) in list.iter().zip(&flat) {
        if last != Some(e.section) {
            side.push(NavGroup { label: e.section.filter(|s| *s != More).map(|s| tr.t(s.label_key())).unwrap_or_default(), items: Vec::new(), ..NavGroup::default() });
            last = Some(e.section);
        }
        side.last_mut().expect("pushed above").items.push(item.clone());
    }
    if list.iter().any(|e| e.section == Some(Section::Office)) {
        let folded = |e: &&Entry| matches!(e.section, Some(More | Community | Admin));
        let count = list.iter().filter(folded).filter_map(|e| e.section.map(|s| s.label_key())).collect::<std::collections::HashSet<_>>().len();
        if count > 0 {
            let first = side.len() - count;
            side[first].fold_start = true;
            side[first].fold_open = list.iter().filter(folded).any(|e| e.current);
            side.last_mut().expect("counted above").fold_end = true;
        }
    }
    let bar = bar.iter().map(|e| view_item(e, tr)).collect();
    Some(NavView {
        label: tr.t("nav-label"),
        more_label: tr.t("nav-more"),
        side,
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

    fn member(role: Role, grants: &[Permission]) -> Member {
        Member { school_id: Uuid::nil(), membership_id: Uuid::nil(), person_id: Uuid::nil(), role, grants: grants.to_vec() }
    }

    fn ids(role: Role, grants: &[Permission]) -> Vec<String> {
        items(&member(role, grants), "sidr").into_iter().map(|e| e.id).collect()
    }

    #[test]
    fn the_office_sees_its_pages_in_order() {
        // FR-012: each role has its own navigation.
        assert_eq!(
            ids(Role::Director, &[]),
            ["home", "today", "sessions", "timetable", "groups", "activities", "group-week", "notification-center", "inbox", "conversations", "suggestions", "behaviour-notes", "calendar", "late-registers", "students", "staff", "employees", "inventory", "admin"]
        );
        let admin = [Permission::ManageRoles];
        assert_eq!(
            ids(Role::Director, &admin),
            ["home", "today", "sessions", "timetable", "groups", "activities", "group-week", "notification-center", "inbox", "conversations", "suggestions", "behaviour-notes", "calendar", "late-registers", "students", "staff", "people", "employees", "inventory", "settings", "admin"]
        );
        // Both office roles get Employees and the inventory. Settings and People still need their own grant.
        // 040 FR-019: the behaviour feed is the Director role's alone.
        let not_feed = |mut v: Vec<String>| {
            v.retain(|id| id != "behaviour-notes");
            v
        };
        assert_eq!(ids(Role::Administrator, &[]), not_feed(ids(Role::Director, &[])));
        assert_eq!(ids(Role::Administrator, &admin), not_feed(ids(Role::Director, &admin)));
    }

    #[test]
    fn the_administration_entries_follow_the_policy_not_the_role_name() {
        // FR-012: an entry exists only where the page would answer.
        let with = ids(Role::Administrator, &[Permission::ManageRoles]);
        assert!(with.contains(&"people".to_string()) && with.contains(&"settings".to_string()));
        assert!(!ids(Role::Administrator, &[Permission::Tuition]).contains(&"people".to_string()));
        // Money areas need their grant, for the office and for finance.
        assert!(ids(Role::Director, &[Permission::Tuition]).contains(&"tuition".to_string()));
        assert!(!ids(Role::Director, &[Permission::Tuition]).contains(&"pay".to_string()));
        assert!(ids(Role::Administrator, &[Permission::SalaryVisibility]).contains(&"pay".to_string()));
    }

    #[test]
    fn contact_visibility_does_not_hide_the_staff_directory() {
        // FR-012: the staff page opens without `contact_visibility`; the page hides the numbers.
        let without = ids(Role::Administrator, &[]);
        assert!(without.contains(&"staff".to_string()));
        assert_eq!(without, ids(Role::Administrator, &[Permission::ContactVisibility]));
    }

    #[test]
    fn a_teacher_never_gets_an_office_item() {
        // FR-012: the teacher's navigation is their own.
        for grants in [&[][..], &Permission::ALL[..]] {
            let got = ids(Role::Teacher, grants);
            for office in ["students", "staff", "groups", "timetable", "calendar", "activities", "inventory", "people", "settings", "tuition", "pay"] {
                assert!(!got.contains(&office.to_string()), "{office} for a teacher with {grants:?}");
            }
            assert_eq!(got, ["home", "inbox", "my-week", "my-groups", "my-behaviour-notes", "my-record", "conversations", "suggestions"]);
        }
        let hrefs: Vec<String> = items(&member(Role::Teacher, &[]), "sidr").into_iter().map(|e| e.href).collect();
        assert!(hrefs.iter().all(|h| !h.contains("/office/") && !h.contains("/admin/")), "{hrefs:?}");
    }

    #[test]
    fn a_guardian_gets_no_child_entries() {
        // 012 FR-017: children are a switcher on the guardian's page, never navigation entries; 019 US4 adds
        // one entry to their weeks.
        assert_eq!(ids(Role::Guardian, &Permission::ALL), ["home", "inbox", "children-timetable", "conversations", "suggestions"]);
    }

    #[test]
    fn a_student_gets_the_home_and_their_own_record() {
        assert_eq!(ids(Role::Student, &Permission::ALL), ["home", "inbox", "profile", "my-week"]);
    }

    #[test]
    fn a_finance_officer_sees_what_their_grants_open() {
        assert_eq!(ids(Role::FinanceOfficer, &[]), ["home", "inbox", "conversations", "suggestions"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::Tuition]), ["home", "inbox", "students", "conversations", "suggestions", "tuition"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::SalaryVisibility]), ["home", "inbox", "conversations", "suggestions", "pay"]);
    }

    #[test]
    fn hrefs_carry_the_school_and_the_role() {
        let list = items(&member(Role::Director, &[Permission::ManageRoles]), "nour");
        let href = |id: &str| list.iter().find(|e| e.id == id).unwrap().href.clone();
        assert_eq!(href("home"), "/s/nour/director/");
        assert_eq!(href("staff"), "/s/nour/director/office/staff");
        assert_eq!(href("employees"), "/s/nour/director/admin/employees");
        assert_eq!(href("settings"), "/s/nour/director/admin/settings");
    }

    fn current(role: Role, grants: &[Permission], path: &str) -> Option<String> {
        let mut list = items(&member(role, grants), "sidr");
        mark(&mut list, path);
        list.into_iter().find(|e| e.current).map(|e| e.id)
    }

    #[test]
    fn the_page_being_shown_is_the_current_entry() {
        let g = [Permission::ManageRoles];
        let at = |p: &str| current(Role::Director, &g, p);
        assert_eq!(at("/s/sidr/director/").as_deref(), Some("home"));
        assert_eq!(at("/s/sidr/director").as_deref(), Some("home"));
        assert_eq!(at("/s/sidr/director/students").as_deref(), Some("students"));
        assert_eq!(at("/s/sidr/director/office/today").as_deref(), Some("today"));
        assert_eq!(at("/s/sidr/director/office/sessions/5").as_deref(), Some("sessions"));
        assert_eq!(at("/s/sidr/director/office/changes/preview").as_deref(), Some("today"));
        assert_eq!(at("/s/sidr/director/students/import").as_deref(), Some("students"));
        assert_eq!(at("/s/sidr/director/office/staff/123").as_deref(), Some("staff"));
        assert_eq!(at("/s/sidr/director/office/inventory/9").as_deref(), Some("inventory"));
        assert_eq!(at("/s/sidr/director/office/publications/9").as_deref(), Some("timetable"));
        assert_eq!(at("/s/sidr/director/admin/employees/new").as_deref(), Some("employees"));
        assert_eq!(at("/s/sidr/director/admin/grants").as_deref(), Some("admin"));
        assert_eq!(at("/s/sidr/director/admin/settings").as_deref(), Some("settings"));
        assert_eq!(at("/s/sidr/director/admin/campuses").as_deref(), Some("settings"));
        // 019 FR-004: a subject's week marks its own section; the timetable item still opens the timetables.
        assert_eq!(at("/s/sidr/director/office/groups/7/timetable").as_deref(), Some("groups"));
        assert_eq!(at("/s/sidr/director/office/staff/7/timetable").as_deref(), Some("staff"));
        assert_eq!(at("/s/sidr/director/students/7/timetable").as_deref(), Some("students"));
        assert_eq!(at("/s/sidr/director/office/rooms/7").as_deref(), Some("calendar"));
        assert_eq!(at("/s/sidr/director/inbox/drafts").as_deref(), Some("inbox"));
        assert_eq!(at("/s/sidr/director/office/timetables").as_deref(), Some("timetable"));
        assert_eq!(at("/s/sidr/director/office/staffing"), None, "a prefix of letters is not a parent");
        // 019 research R5: a teacher's pupil week stays under "my groups".
        assert_eq!(current(Role::Teacher, &[], "/s/sidr/teacher/students/7/timetable").as_deref(), Some("my-groups"));
        assert_eq!(current(Role::Teacher, &[], "/s/sidr/teacher/groups/7").as_deref(), Some("my-groups"));
        assert_eq!(at("/account"), None);
    }

    fn bar(role: Role, grants: &[Permission], scan: bool) -> Vec<String> {
        let m = member(role, grants);
        phone_bar(&m, "sidr", &items(&m, "sidr"), scan, true).into_iter().map(|e| e.id).collect()
    }

    #[test]
    fn the_phone_bar_is_the_apps_bar() {
        // 033 FR-021: the same destinations in the same order as `RoleLayout.kt`.
        let office = ["home", "timetable", "scan", "messages", "school"];
        assert_eq!(bar(Role::Director, &[], true), office);
        assert_eq!(bar(Role::Administrator, &[], true), office);
        assert_eq!(bar(Role::Director, &[], false), ["home", "timetable", "messages", "school"]);
        assert_eq!(bar(Role::Teacher, &[], true), ["home", "registers", "scan", "messages", "school"]);
        assert_eq!(bar(Role::FinanceOfficer, &[Permission::Tuition], true), ["home", "messages", "school"]);
        for role in [Role::Guardian, Role::Student] {
            assert_eq!(bar(role, &[], true), ["home", "attendance", "week", "messages"], "{role:?}");
        }
    }

    fn school(role: Role, grants: &[Permission]) -> Vec<(&'static str, Vec<String>)> {
        let m = member(role, grants);
        school_sections(&m, "sidr", &items(&m, "sidr"), true).into_iter().map(|(k, e)| (k, e.into_iter().map(|e| e.id).collect())).collect()
    }

    #[test]
    fn the_message_segments_follow_the_role_and_the_school_opt_ins() {
        // 033 FR-015, FR-025.
        let ids = |role: Role, chat: bool| -> Vec<&'static str> {
            let m = member(role, &[]);
            message_segments(&items(&m, "sidr"), chat).into_iter().map(|(key, _)| key).collect()
        };
        let all = ["inbox-announcements", "conversations-nav", "suggestions-title"];
        for role in [Role::Director, Role::Teacher, Role::FinanceOfficer, Role::Guardian] {
            assert_eq!(ids(role, true), all, "{role:?}");
            assert_eq!(ids(role, false), ["inbox-announcements", "suggestions-title"], "{role:?} without group chat");
        }
        // A student has no conversations; a school without the suggestion box drops its entry before this.
        assert!(!ids(Role::Student, true).contains(&"conversations-nav"));
        // Without group chat the الرسائل tab opens the announcements.
        let m = member(Role::Guardian, &[]);
        let href = |chat| phone_bar(&m, "sidr", &items(&m, "sidr"), false, chat).into_iter().find(|e| e.id == "messages").map(|e| e.href);
        assert_eq!(href(true).as_deref(), Some("/s/sidr/guardian/conversations"));
        assert_eq!(href(false).as_deref(), Some("/s/sidr/guardian/inbox"));
    }

    #[test]
    fn every_page_has_one_place_on_the_phone() {
        // 033 FR-023: nothing the rail offers is lost, and nothing is listed twice.
        for role in [Role::Director, Role::Administrator, Role::Teacher, Role::FinanceOfficer] {
            let m = member(role, &Permission::ALL);
            let list = items(&m, "sidr");
            let bar = phone_bar(&m, "sidr", &list, true, true);
            let placed: Vec<Entry> = school_sections(&m, "sidr", &list, true).into_iter().flat_map(|(_, e)| e).collect();
            let mut hrefs: Vec<&str> = placed.iter().map(|e| e.href.as_str()).collect();
            hrefs.sort_unstable();
            let n = hrefs.len();
            hrefs.dedup();
            assert_eq!(hrefs.len(), n, "a page listed twice for {role:?}");
            for e in &list {
                // Messages owns the chat, the announcements and the suggestion box as one destination.
                let reached = bar.iter().any(|b| b.owns.contains(&e.href)) || placed.iter().any(|p| p.href == e.href);
                assert!(reached, "{} is unreachable for {role:?}", e.id);
            }
        }
    }

    #[test]
    fn the_school_page_never_lists_what_the_role_may_not_open() {
        // 033 FR-006, constitution III.
        let teacher: Vec<String> = school(Role::Teacher, &Permission::ALL).into_iter().flat_map(|(_, e)| e).collect();
        for office in ["students", "staff", "cover", "audit", "grants", "people", "settings", "tuition", "campuses"] {
            assert!(!teacher.contains(&office.to_string()), "{office} for a teacher");
        }
        let finance = school(Role::FinanceOfficer, &[]);
        assert!(finance.iter().all(|(k, _)| *k != "nav-section-finance" && *k != "nav-section-admin"), "{finance:?}");
        assert!(school(Role::Guardian, &Permission::ALL).is_empty());
        assert!(school(Role::Student, &Permission::ALL).is_empty());
    }

    #[test]
    fn a_page_pushed_from_a_tab_keeps_that_tab_marked() {
        // 033 FR-001.
        let m = member(Role::Director, &[Permission::ManageRoles]);
        let at = |path: &str| {
            let mut b = phone_bar(&m, "sidr", &items(&m, "sidr"), true, true);
            mark(&mut b, path);
            b.into_iter().find(|e| e.current).map(|e| e.id)
        };
        assert_eq!(at("/s/sidr/director/inbox/drafts").as_deref(), Some("messages"));
        assert_eq!(at("/s/sidr/director/suggestions").as_deref(), Some("messages"));
        assert_eq!(at("/s/sidr/director/students/7").as_deref(), Some("school"));
        assert_eq!(at("/s/sidr/director/school").as_deref(), Some("school"));
        assert_eq!(at("/s/sidr/director/office/timetables").as_deref(), Some("timetable"));
        assert_eq!(at("/s/sidr/director/").as_deref(), Some("home"));
    }

    #[test]
    fn the_side_navigation_groups_the_directors_entries_in_three_sections() {
        // 027 FR-001: the office, the daily follow-up, planning, communication, then the school community and administration.
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        let list = items(&member(Role::Director, &[Permission::ManageRoles, Permission::Tuition]), "sidr");
        let v = view(&list, &[], tr).unwrap();
        let groups: Vec<(String, usize)> = v.side.iter().map(|g| (g.label.clone(), g.items.len())).collect();
        assert_eq!(
            groups,
            [
                (tr.t("nav-section-office"), 1),
                (tr.t("nav-section-daily"), 2),
                (tr.t("nav-section-planning"), 4),
                (tr.t("nav-section-comms"), 6),
                (String::new(), 1),
                (tr.t("nav-section-community"), 3),
                (tr.t("nav-section-admin"), 5),
            ]
        );
    }

    #[test]
    fn daily_operations_and_teacher_registers_keep_their_navigation_entry() {
        for path in ["/s/sidr/director/cover", "/s/sidr/director/attendance", "/s/sidr/director/office/attendance/release"] {
            assert_eq!(current(Role::Director, &[], path).as_deref(), Some("today"), "{path}");
        }
        // 027: the late registers and the search have their own rail entries; a session page keeps the
        // parent it was opened from through its `ret`, and falls back to today.
        for path in ["/s/sidr/director/registers/outstanding", "/s/sidr/director/registers/release"] {
            assert_eq!(current(Role::Director, &[], path).as_deref(), Some("late-registers"), "{path}");
        }
        assert_eq!(current(Role::Director, &[], "/s/sidr/director/office/sessions").as_deref(), Some("sessions"));
        assert_eq!(current(Role::Director, &[], "/s/sidr/director/office/sessions/week").as_deref(), Some("sessions"));
        assert_eq!(current(Role::Director, &[], "/s/sidr/director/office/groups/7/timetable").as_deref(), Some("groups"));
        for path in [
            "/s/sidr/teacher/registers",
            "/s/sidr/teacher/sessions/123/register",
            "/s/sidr/teacher/absences",
        ] {
            assert_eq!(current(Role::Teacher, &[], path).as_deref(), Some("my-week"));
        }
    }
}
