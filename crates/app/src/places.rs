//! Where every page of the school lives (feature 051; `contracts/navigation.md`): the entries of the
//! menu, the tabs of each entry and the rows of «إدارة المدرسة». One table, so a page has one place.
//!
//! A tab names the [`Action`] its page checks, as `nav.rs` does, and the page checks it again. Ids are
//! stable: installed apps open search results by them, so an id never moves to another page.
//!
//! The menu of computers, the phone bar and «المدرسة» are all drawn from it.

use domain::{Action, Member, Role};

use crate::nav::allowed;
use crate::page::home_path;

/// What decides a tab besides the policy, read with the actor.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    /// The school opted in to group chat, or this person may turn it on.
    pub chat: bool,
    /// The person may use the suggestion box.
    pub suggestions: bool,
    /// The school has a teacher on paper (061 FR-004).
    pub paper: bool,
}

pub struct Tab {
    pub id: &'static str,
    /// Fluent key.
    pub label: &'static str,
    /// The page it opens, under `/s/{slug}/{role}/`.
    pub path: &'static str,
    /// More pages of the tab: records, forms and sibling views.
    pub also: &'static [&'static str],
    pub action: Action,
}

pub struct Place {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub roles: &'static [Role],
    /// One tab is a page without a tab row.
    pub tabs: &'static [Tab],
}

/// A row of «إدارة المدرسة», under the heading `group`.
pub struct Row {
    pub group: &'static str,
    pub icon: &'static str,
    /// Fluent key of the line under the name; empty for none.
    pub hint: &'static str,
    pub tab: Tab,
}

const OFFICE: &[Role] = &[Role::Director, Role::Administrator];
const TEACHER: &[Role] = &[Role::Teacher];
const FINANCE: &[Role] = &[Role::FinanceOfficer];
const GUARDIAN: &[Role] = &[Role::Guardian];
const STUDENT: &[Role] = &[Role::Student];

const fn tab(id: &'static str, label: &'static str, path: &'static str, also: &'static [&'static str], action: Action) -> Tab {
    Tab { id, label, path, also, action }
}

const INBOX: Tab = tab("inbox", "inbox-announcements", "inbox", &[], Action::ViewInbox);
const CHAT: Tab = tab("conversations", "conversations-nav", "conversations", &[], Action::ViewConversations);
const BOX: Tab = tab("suggestions", "suggestions-title", "suggestions", &[], Action::ViewSuggestionBox);
const TUITION: &[Tab] = &[
    tab("tuition", "tuition-followup-title", "finance/tuition", &[], Action::ViewTuition),
    tab("tuition-reconciliation", "tuition-reconciliation-title", "finance/tuition/reconciliation", &[], Action::ViewTuition),
    tab("tuition-schedules", "tuition-schedules-title", "finance/tuition/schedules", &[], Action::ViewTuition),
];

/// The entries in the order of the menu (FR-001, FR-002). The home and «إدارة المدرسة» are not here: the
/// first has no tab, the second is [`ROWS`].
pub const PLACES: &[Place] = &[
    Place { id: "notification-center", label: "notification-center-title", icon: "bell", roles: OFFICE, tabs: &[
        tab("notification-center", "notification-center-title", "notifications", &[], Action::ViewSchedule),
    ] },
    Place { id: "today", label: "place-today", icon: "sun", roles: OFFICE, tabs: &[
        // The day, the search of other days and the extra sessions are one list with its views (R3).
        tab("today", "ops-tab-sessions", "office/today", &["office/sessions", "office/extra-sessions", "extra-sessions", "office/scan", "sessions", "attendance"], Action::ViewSchedule),
        tab("late-registers", "ops-tab-outstanding", "registers/outstanding", &["registers"], Action::ViewSchedule),
        tab("absent", "place-absent", "attendance/absent", &[], Action::ViewSchedule),
        tab("cover", "place-cover", "cover", &["absences"], Action::CoverDesk),
        tab("release", "place-release", "registers/release", &["office/attendance"], Action::ViewSchedule),
    ] },
    Place { id: "week", label: "nav-timetable", icon: "calendar-days", roles: OFFICE, tabs: &[
        tab("timetable", "nav-week", "office/timetables", &[], Action::ViewDraftTimetable),
        tab("activities", "activities-title", "office/activities", &[], Action::ManageActivities),
        tab("closures", "calendar-tab-exceptions", "office/calendar?tab=exceptions", &[], Action::ViewCalendar),
        tab("changes", "place-versions", "office/timetables/versions", &["office/changes", "office/publications"], Action::ViewDraftTimetable),
    ] },
    Place { id: "students", label: "students-directory-title", icon: "graduation-cap", roles: OFFICE, tabs: &[
        tab("students", "students-directory-title", "students", &["office/students", "office/enrolments"], Action::ListStudents),
        tab("guardians", "guardians-directory-title", "guardians", &[], Action::SearchGuardians),
        tab("behaviour-notes", "behaviour-feed-title", "behaviour-notes", &[], Action::DirectBehaviourNotes),
        tab("presence", "presence-web-list-title", "presence", &[], Action::ListStudents),
    ] },
    Place { id: "groups", label: "groups-title", icon: "users", roles: OFFICE, tabs: &[
        tab("groups", "groups-title", "office/groups", &["groups"], Action::ViewGroups),
    ] },
    Place { id: "staff", label: "teachers-directory-title", icon: "user", roles: OFFICE, tabs: &[
        tab("staff", "teachers-directory-title", "office/staff", &[], Action::ViewStaffDirectory),
    ] },
    Place { id: "paper", label: "paper-title", icon: "printer", roles: OFFICE, tabs: &[
        tab("sheets", "paper-title", "office/sheets", &[], Action::ManagePaper),
    ] },
    Place { id: "employees", label: "employees-directory-title", icon: "id-card", roles: OFFICE, tabs: &[
        tab("employees", "employees-directory-title", "admin/employees", &[], Action::ViewStaffDirectory),
    ] },
    Place { id: "week", label: "schedule-teacher-title", icon: "calendar-days", roles: TEACHER, tabs: &[
        tab("my-week", "nav-week", "schedule", &["extra-sessions"], Action::ViewOwnSchedule),
        tab("registers", "nav-registers", "registers", &["sessions"], Action::ViewOwnSchedule),
        tab("my-absences", "absence-my-title", "absences", &[], Action::ViewOwnSchedule),
        // The policy grants the desk through the coordinator relationship, which only the page reads: the tab
        // shows on the desk's own pages.
        tab("cover", "ops-tab-cover", "cover", &[], Action::CoverDesk),
    ] },
    Place { id: "groups", label: "groups-teacher-title", icon: "users", roles: TEACHER, tabs: &[
        tab("my-groups", "groups-teacher-title", "groups", &["students"], Action::ViewOwnSchedule),
        tab("my-behaviour-notes", "behaviour-mine-title", "behaviour-notes", &[], Action::ViewOwnSchedule),
    ] },
    Place { id: "tuition", label: "nav-section-finance", icon: "banknote", roles: FINANCE, tabs: TUITION },
    Place { id: "students", label: "students-directory-title", icon: "graduation-cap", roles: FINANCE, tabs: &[
        tab("students", "students-directory-title", "students", &[], Action::ListStudents),
    ] },
    Place { id: "attendance", label: "nav-attendance", icon: "clipboard-check", roles: GUARDIAN, tabs: &[
        tab("attendance", "nav-attendance", "attendance", &["child"], Action::ViewHome(Role::Guardian)),
    ] },
    Place { id: "week", label: "nav-week", icon: "calendar-days", roles: GUARDIAN, tabs: &[
        tab("children-timetable", "nav-week", "schedule", &[], Action::ViewHome(Role::Guardian)),
    ] },
    Place { id: "attendance", label: "nav-attendance", icon: "clipboard-check", roles: STUDENT, tabs: &[
        tab("attendance", "nav-attendance", "attendance", &["students"], Action::ViewHome(Role::Student)),
    ] },
    Place { id: "week", label: "nav-week", icon: "calendar-days", roles: STUDENT, tabs: &[
        tab("my-week", "nav-week", "schedule", &[], Action::ViewHome(Role::Student)),
    ] },
    Place { id: "messages", label: "nav-messages", icon: "message-circle", roles: &Role::ALL, tabs: &[CHAT, INBOX, BOX] },
    Place { id: "tuition", label: "nav-section-finance", icon: "banknote", roles: OFFICE, tabs: TUITION },
];

const fn row(group: &'static str, icon: &'static str, hint: &'static str, tab: Tab) -> Row {
    Row { group, icon, hint, tab }
}

/// The rows of «إدارة المدرسة» (FR-008), the office's alone.
pub const ROWS: &[Row] = &[
    row("nav-school", "school", "place-settings-hint", tab("settings", "place-settings", "admin/settings", &[], Action::ManageSettings)),
    row("nav-school", "house", "place-campuses-hint", tab("campuses", "admin-nav-campuses", "admin/campuses", &[], Action::ManageCampuses)),
    row("nav-school", "layout-grid", "place-inventory-hint", tab("inventory", "inventory-title", "office/inventory", &[], Action::ManageInventory)),
    row("place-group-year", "calendar", "", tab("years", "calendar-tab-years", "office/calendar?tab=years", &["office/calendar"], Action::ViewCalendar)),
    row("place-group-year", "book-open", "", tab("programmes", "calendar-tab-programmes", "office/calendar?tab=programmes", &["office/programmes"], Action::ViewCalendar)),
    row("place-group-year", "list", "", tab("rooms", "calendar-tab-rooms", "office/calendar?tab=rooms", &["office/rooms"], Action::ViewCalendar)),
    row("place-group-accounts", "user-plus", "place-people-hint", tab("people", "place-people", "admin/people", &["admin"], Action::ViewPeople)),
    row("place-group-accounts", "shield-check", "place-grants-hint", tab("grants", "admin-nav-grants", "admin/grants", &[], Action::ManageGrants)),
    row("place-group-accounts", "circle-help", "", tab("support", "admin-nav-support", "admin/support", &[], Action::ManageSupportGrants)),
    row("place-group-accounts", "file-text", "", tab("audit", "admin-nav-audit", "admin/audit", &[], Action::ViewAudit)),
    row("place-group-rules", "clipboard-check", "place-attendance-hint", tab("attendance-settings", "attendance-settings-title", "admin/attendance-settings", &["admin/settings/extra-session-types"], Action::ManageAttendanceSettings)),
    row("place-group-rules", "chart-bar", "", tab("progress-settings", "progress-settings", "office/progress-settings", &[], Action::ManageProgressSettings)),
    row("place-group-rules", "banknote", "", tab("tuition-settings", "tuition-settings-title", "admin/settings/tuition", &[], Action::ManageTuitionSettings)),
    row("place-group-rules", "mail", "", tab("inbox-settings", "place-inbox-settings", "inbox/settings", &[], Action::ManageSettings)),
];

/// Whether `path` is a page of «إدارة المدرسة»: it then has a back arrow and no tab row.
pub fn is_row(role: Role, root: &str, path: &str) -> bool {
    let Some(tail) = path_of(path).strip_prefix(root.trim_end_matches('/')).map(|t| t.trim_start_matches('/')) else { return false };
    OFFICE.contains(&role) && ROWS.iter().any(|r| owns(&r.tab, tail).is_some())
}

/// The rows of «إدارة المدرسة» the person may open (FR-008), in order; empty for every other role.
pub fn rows(member: &Member) -> impl Iterator<Item = &'static Row> + '_ {
    ROWS.iter().filter(|r| OFFICE.contains(&member.role) && allowed(member, r.tab.action))
}

/// One entry of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub href: String,
    pub current: bool,
    /// «إدارة المدرسة», at the foot of the menu.
    pub foot: bool,
}

/// The menu of `member` on the page at `path` (FR-001 to FR-004): the home, the entries with a tab they may
/// open, each on its first, and «إدارة المدرسة» when a row is theirs. `within` as for [`tabs`].
pub fn menu(member: &Member, slug: &str, facts: Facts, path: &str, within: Option<&str>) -> Vec<Entry> {
    let root = home_path(slug, member.role);
    let on_home = !path.is_empty() && path.trim_end_matches('/') == root.trim_end_matches('/');
    let row = within.is_none() && is_row(member.role, &root, path);
    let here = find(member.role, &root, path, within).map(|(place, _)| place.id);
    let entry = |id, label, icon, href, current| Entry { id, label, icon, href, current, foot: false };
    let mut out = vec![entry("home", "nav-home", "house", root.clone(), on_home)];
    out.extend(PLACES.iter().filter(|p| p.roles.contains(&member.role)).filter_map(|p| {
        let first = p.tabs.iter().find(|t| shown(t, member, facts, None))?;
        Some(entry(p.id, p.label, p.icon, format!("{root}{}", first.path), !row && here == Some(p.id)))
    }));
    if rows(member).next().is_some() {
        out.push(Entry { foot: true, ..entry("admin", "nav-administration", "settings", format!("{root}admin"), row || path.trim_end_matches('/') == format!("{root}admin")) });
    }
    out
}

/// The phone's bottom bar (051 FR-017), the apps' `RoleLayout`. `scan` says whether the person may use the
/// entrance scanner. The office ends with «المدرسة», which lists what the bar has no room for.
pub fn bar(member: &Member, slug: &str, facts: Facts, scan: bool, path: &str) -> Vec<Entry> {
    let root = home_path(slug, member.role);
    let path = path.trim_end_matches('/');
    let menu = menu(member, slug, facts, path, None);
    let ids: &[&str] = match member.role {
        Role::Director | Role::Administrator => &["home", "today", "scan", "messages"],
        Role::Teacher => &["home", "week", "scan", "groups", "messages"],
        Role::FinanceOfficer => &["home", "tuition", "students", "messages"],
        _ => &["home", "attendance", "week", "messages"],
    };
    let entry = |id, label, icon, href, current| Entry { id, label, icon, href, current, foot: false };
    let scan_path = format!("{root}office/scan");
    let scanning = ids.contains(&"scan") && scan && path == scan_path;
    let mut out: Vec<Entry> = ids
        .iter()
        .filter_map(|id| match *id {
            "scan" => scan.then(|| entry("scan", "nav-scan", "camera", scan_path.clone(), scanning)),
            _ => menu.iter().find(|e| e.id == *id).cloned(),
        })
        .collect();
    for e in &mut out {
        if scanning && e.id != "scan" {
            e.current = false;
        }
        if e.id == "messages" && facts.chat && allowed(member, CHAT.action) {
            e.href = format!("{root}{}", CHAT.path);
        }
        // The notifications are a bell on the home (FR-019).
        if e.id == "home" {
            e.current |= menu.iter().any(|m| m.current && m.id == "notification-center");
        }
    }
    if OFFICE.contains(&member.role) {
        // Marked on its own page and on every page reached from it.
        let current = path == format!("{root}school") || (!out.iter().any(|e| e.current) && menu.iter().any(|m| m.current));
        out.push(entry("school", "nav-school", "layout-grid", format!("{root}school"), current));
    }
    out
}

/// The office's «المدرسة» (FR-018): the entries the bar has no room for, in the menu's order, then
/// «إدارة المدرسة», each with the Fluent key of the line naming what is inside.
pub fn school(member: &Member, slug: &str, facts: Facts) -> Vec<(Entry, &'static str)> {
    menu(member, slug, facts, "", None)
        .into_iter()
        .filter_map(|e| {
            let line = match e.id {
                "week" => "school-line-week",
                "students" if member.role == Role::Director => "school-line-students",
                "students" => "school-line-students-admin",
                "groups" => "school-line-groups",
                "staff" => "school-line-staff",
                "paper" => "school-line-paper",
                "employees" => "school-line-employees",
                "tuition" => "school-line-tuition",
                "admin" => "school-line-admin",
                _ => return None,
            };
            Some((e, line))
        })
        .collect()
}

/// Every page of a tab or a row the person may open, once: `(id, label, icon, address)`, for the search.
pub fn openable(member: &Member, slug: &str, facts: Facts) -> Vec<(&'static str, &'static str, &'static str, String)> {
    let root = home_path(slug, member.role);
    let mut out: Vec<(&'static str, &'static str, &'static str, String)> = Vec::new();
    let tabs = PLACES.iter().filter(|p| p.roles.contains(&member.role)).flat_map(|p| p.tabs.iter().filter(|t| shown(t, member, facts, None)).map(|t| (t, p.icon)));
    for (t, icon) in tabs.chain(rows(member).map(|r| (&r.tab, r.icon))) {
        out.push((t.id, t.label, icon, format!("{root}{}", t.path)));
    }
    out
}

/// One tab a person may open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub id: &'static str,
    pub label: &'static str,
    pub href: String,
}

fn shown(t: &Tab, member: &Member, facts: Facts, here: Option<&str>) -> bool {
    match t.id {
        "conversations" if !facts.chat => false,
        "suggestions" if !facts.suggestions => false,
        "sheets" if !facts.paper => false,
        // Reached only by a coordinator, whom the page has already checked.
        "cover" if member.role == Role::Teacher => here == Some("cover"),
        _ => allowed(member, t.action),
    }
}

fn path_of(address: &str) -> &str {
    address.split('?').next().unwrap_or(address).trim_end_matches('/')
}

/// The pages of a tab. A tab opened by a query (`?tab=`) owns its address only through `also`: the page says
/// which one it is ([`tabs`]' `within`).
fn owns(t: &Tab, tail: &str) -> Option<usize> {
    let own = (!t.path.contains('?')).then_some(t.path);
    own.into_iter()
        .chain(t.also.iter().copied())
        .filter(|p| tail == *p || tail.strip_prefix(p).is_some_and(|r| r.starts_with('/')))
        .map(str::len)
        .max()
}

/// The tab ids and the entry of the page at `path`: the longest owned address wins. `within` names the tab when
/// the address alone cannot.
fn find(role: Role, root: &str, path: &str, within: Option<&str>) -> Option<(&'static Place, &'static str)> {
    let tail = path_of(path).strip_prefix(root.trim_end_matches('/'))?.trim_start_matches('/');
    let rows = OFFICE.contains(&role).then_some(ROWS).into_iter().flatten().filter_map(|r| owns(&r.tab, tail)).max();
    let places = PLACES.iter().filter(|p| p.roles.contains(&role));
    if let Some(id) = within {
        return places.flat_map(|p| p.tabs.iter().map(move |t| (p, t.id))).find(|(_, t)| *t == id);
    }
    let best = places.flat_map(|p| p.tabs.iter().filter_map(move |t| Some((owns(t, tail)?, p, t.id)))).max_by_key(|(len, ..)| *len)?;
    // A page of «إدارة المدرسة» is in no tab.
    (rows.is_none_or(|r| r < best.0)).then_some((best.1, best.2))
}

/// The office's row on one group's pages: its students, its timetable and its memorisation.
fn group_row(member: &Member, root: &str, path: &str) -> Option<Vec<(Open, bool)>> {
    if !OFFICE.contains(&member.role) {
        return None;
    }
    let tail = path_of(path).strip_prefix(root.trim_end_matches('/'))?.trim_start_matches('/');
    let parts: Vec<&str> = tail.split('/').collect();
    let (id, here) = match parts.as_slice() {
        ["office", "groups", id] => (*id, "roster"),
        ["office", "groups", id, "timetable"] => (*id, "group-timetable"),
        ["groups", id, "progress"] => (*id, "group-progress"),
        _ => return None,
    };
    let row = [
        ("roster", "place-group-roster", format!("{root}office/groups/{id}")),
        ("group-timetable", "nav-timetable", format!("{root}office/groups/{id}/timetable")),
        ("group-progress", "place-group-progress", format!("{root}groups/{id}/progress")),
    ];
    Some(row.into_iter().map(|(key, label, href)| (Open { id: key, label, href }, key == here)).collect())
}

/// The tab row of the page at `path`: each tab the person may open, and whether it is this page's. Empty when
/// the entry has a single tab for them (FR-003, FR-014).
pub fn tabs(member: &Member, slug: &str, facts: Facts, path: &str, within: Option<&str>) -> Vec<(Open, bool)> {
    let root = home_path(slug, member.role);
    if let Some(row) = group_row(member, &root, path) {
        return row;
    }
    let Some((place, here)) = find(member.role, &root, path, within) else { return Vec::new() };
    let row: Vec<(Open, bool)> = place
        .tabs
        .iter()
        .filter(|t| shown(t, member, facts, Some(here)))
        .map(|t| (Open { id: t.id, label: t.label, href: format!("{root}{}", t.path) }, t.id == here))
        .collect();
    if row.len() > 1 { row } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Permission;
    use std::collections::BTreeMap;
    use uuid::Uuid;

    fn member(role: Role, grants: &[Permission]) -> Member {
        Member { school_id: Uuid::nil(), membership_id: Uuid::nil(), person_id: Uuid::nil(), role, grants: grants.to_vec() }
    }

    const ALL: Facts = Facts { chat: true, suggestions: true, paper: true };

    /// `entry: tab tab …` for each entry with a tab the person may open.
    fn map(role: Role, grants: &[Permission], facts: Facts) -> Vec<String> {
        let m = member(role, grants);
        PLACES
            .iter()
            .filter(|p| p.roles.contains(&role))
            .filter_map(|p| {
                let t: Vec<&str> = p.tabs.iter().filter(|t| shown(t, &m, facts, None)).map(|t| t.id).collect();
                (!t.is_empty()).then(|| format!("{}: {}", p.id, t.join(" ")))
            })
            .collect()
    }

    #[test]
    fn the_places_are_the_contract() {
        // 051 FR-001, FR-002, FR-007, FR-013.
        let director = [
            "notification-center: notification-center",
            "today: today late-registers absent cover release",
            "week: timetable activities closures changes",
            "students: students guardians behaviour-notes presence",
            "groups: groups",
            "staff: staff", "paper: sheets",
            "employees: employees",
            "messages: conversations inbox suggestions",
            "tuition: tuition tuition-reconciliation tuition-schedules",
        ];
        assert_eq!(map(Role::Director, &Permission::ALL, ALL), director);
        // An administrator never has the behaviour feed; without the grant there is no fee entry.
        let admin = map(Role::Administrator, &[], ALL);
        assert!(admin.contains(&"students: students guardians presence".to_string()) && !admin.iter().any(|e| e.starts_with("tuition")), "{admin:?}");
        assert_eq!(
            map(Role::Teacher, &Permission::ALL, ALL),
            ["week: my-week registers my-absences", "groups: my-groups my-behaviour-notes", "messages: conversations inbox suggestions"]
        );
        assert_eq!(
            map(Role::FinanceOfficer, &[Permission::Tuition], ALL),
            ["tuition: tuition tuition-reconciliation tuition-schedules", "students: students", "messages: conversations inbox suggestions"]
        );
        assert_eq!(map(Role::FinanceOfficer, &[], ALL), ["messages: conversations inbox suggestions"]);
        assert_eq!(map(Role::Guardian, &[], ALL), ["attendance: attendance", "week: children-timetable", "messages: conversations inbox suggestions"]);
        // A student has no chat, and the box is never theirs.
        assert_eq!(map(Role::Student, &[], Facts::default()), ["attendance: attendance", "week: my-week", "messages: inbox"]);
    }

    #[test]
    fn a_page_has_one_place() {
        // 051 FR-007, FR-027: among a role's tabs and rows no address is owned twice.
        for role in Role::ALL {
            let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
            let rows = OFFICE.contains(&role).then_some(ROWS).into_iter().flatten().map(|r| &r.tab);
            for t in PLACES.iter().filter(|p| p.roles.contains(&role)).flat_map(|p| p.tabs).chain(rows) {
                for address in std::iter::once(t.path).chain(t.also.iter().copied()) {
                    if let Some(other) = seen.insert(address, t.id) {
                        panic!("{address} is in both {other} and {} for {role:?}", t.id);
                    }
                }
            }
        }
    }

    #[test]
    fn an_id_names_one_page() {
        // Installed apps open a search result by its id: `staff` is the teachers, `employees` everyone else.
        let at = |id: &str| PLACES.iter().flat_map(|p| p.tabs).chain(ROWS.iter().map(|r| &r.tab)).find(|t| t.id == id).map(|t| t.path);
        for (id, path) in [("staff", "office/staff"), ("employees", "admin/employees"), ("today", "office/today"), ("timetable", "office/timetables"), ("late-registers", "registers/outstanding"), ("people", "admin/people"), ("settings", "admin/settings")] {
            assert_eq!(at(id), Some(path), "{id}");
        }
    }

    fn here(role: Role, path: &str, within: Option<&str>) -> Option<&'static str> {
        find(role, &format!("/s/sidr/{}/", role.as_str()), &format!("/s/sidr/{}/{path}", role.as_str()), within).map(|(_, t)| t)
    }

    #[test]
    fn the_rows_of_the_administration_follow_the_policy() {
        // 051 FR-003, FR-008.
        let ids = |role: Role, grants: &[Permission]| rows(&member(role, grants)).map(|r| r.tab.id).collect::<Vec<_>>();
        let all = ids(Role::Director, &Permission::ALL);
        assert_eq!(all.len(), ROWS.len(), "a director with every grant opens every row");
        let plain = ids(Role::Administrator, &[]);
        assert!(!plain.contains(&"people") && !plain.contains(&"grants") && plain.contains(&"rooms"), "{plain:?}");
        for role in [Role::Teacher, Role::FinanceOfficer, Role::Guardian, Role::Student] {
            assert!(ids(role, &Permission::ALL).is_empty(), "{role:?}");
        }
        assert!(is_row(Role::Director, "/s/sidr/director/", "/s/sidr/director/office/inventory/9"));
        assert!(!is_row(Role::Director, "/s/sidr/director/", "/s/sidr/director/office/today"));
    }

    #[test]
    fn every_id_has_its_words() {
        // The search reads `spotlight-alias-page-{id}` for each page; a missing one would show its key.
        for lang in [i18n::Lang::Ar, i18n::Lang::Fr, i18n::Lang::En] {
            let tr = i18n::Translator::new(lang, arabic::DigitSystem::Latn);
            for t in PLACES.iter().flat_map(|p| p.tabs).chain(ROWS.iter().map(|r| &r.tab)) {
                let key = format!("spotlight-alias-page-{}", t.id);
                assert_ne!(tr.t(&key), key, "{lang:?} {key}");
            }
        }
    }

    #[test]
    fn the_menu_of_each_role() {
        // 051 FR-001, FR-002, FR-004, FR-010.
        let ids = |role: Role, grants: &[Permission]| menu(&member(role, grants), "sidr", ALL, "", None).into_iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(
            ids(Role::Director, &Permission::ALL),
            ["home", "notification-center", "today", "week", "students", "groups", "staff", "paper", "employees", "messages", "tuition", "admin"]
        );
        assert!(!ids(Role::Administrator, &[]).contains(&"tuition"), "no fee entry without the grant");
        assert_eq!(ids(Role::Teacher, &Permission::ALL), ["home", "week", "groups", "messages"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::Tuition]), ["home", "tuition", "students", "messages"]);
        assert_eq!(ids(Role::FinanceOfficer, &[]), ["home", "messages"]);
        assert_eq!(ids(Role::Guardian, &Permission::ALL), ["home", "attendance", "week", "messages"]);
        assert_eq!(ids(Role::Student, &Permission::ALL), ["home", "attendance", "week", "messages"]);
        let current = |role: Role, path: &str, within: Option<&str>| -> Vec<&'static str> {
            menu(&member(role, &Permission::ALL), "sidr", ALL, &format!("/s/sidr/{}/{path}", role.as_str()), within).into_iter().filter(|e| e.current).map(|e| e.id).collect()
        };
        assert_eq!(current(Role::Director, "", None), ["home"]);
        assert_eq!(current(Role::Director, "students/7", None), ["students"]);
        assert_eq!(current(Role::Director, "admin", None), ["admin"]);
        assert_eq!(current(Role::Director, "office/calendar", None), ["admin"]);
        assert_eq!(current(Role::Director, "office/calendar", Some("closures")), ["week"]);
        assert_eq!(current(Role::Teacher, "registers", None), ["week"]);
    }

    #[test]
    fn a_page_finds_its_tab() {
        // 051 FR-004: lists, records and forms.
        for (path, tab) in [
            ("office/today", "today"), ("office/sessions", "today"), ("office/extra-sessions", "today"), ("sessions/5/register", "today"),
            ("registers/outstanding", "late-registers"), ("attendance/absent", "absent"), ("cover/sessions/7", "cover"), ("absences/7", "cover"),
            ("registers/release", "release"), ("office/publications/9", "changes"), ("office/timetables/versions", "changes"), ("office/changes", "changes"), ("office/timetables/5", "timetable"), ("students/import", "students"), ("presence/groups/4", "presence"),
            ("finance/tuition/schedules", "tuition-schedules"), ("finance/tuition/payers/3", "tuition"), ("inbox/drafts", "inbox"),
        ] {
            assert_eq!(here(Role::Director, path, None), Some(tab), "{path}");
        }
        // The closures and the rest of the calendar share an address, so the page says which it is.
        assert_eq!(here(Role::Director, "office/calendar", Some("closures")), Some("closures"));
        for path in ["office/calendar", "office/rooms/7", "admin/grants", "admin/settings/tuition", "inbox/settings", "office/inventory/9", "", "account"] {
            assert_eq!(here(Role::Director, path, None), None, "{path} is in no tab");
        }
        assert_eq!(here(Role::Teacher, "students/7/timetable", None), Some("my-groups"));
        assert_eq!(here(Role::Teacher, "cover/absences", None), Some("cover"));
    }

    #[test]
    fn the_row_holds_only_what_the_person_may_open() {
        // 051 FR-003, FR-014.
        let ids = |role: Role, grants: &[Permission], path: &str, facts: Facts| -> Vec<&'static str> {
            tabs(&member(role, grants), "sidr", facts, &format!("/s/sidr/{}/{path}", role.as_str()), None).into_iter().map(|(t, _)| t.id).collect()
        };
        assert_eq!(ids(Role::Administrator, &[], "students", ALL), ["students", "guardians", "presence"]);
        assert_eq!(ids(Role::Director, &[], "inbox", Facts { chat: false, suggestions: true, paper: false }), ["inbox", "suggestions"]);
        assert!(ids(Role::Director, &[], "inbox", Facts::default()).is_empty(), "a single tab is no row");
        assert!(ids(Role::Director, &[], "office/groups", ALL).is_empty());
        // One group has its own row.
        assert_eq!(ids(Role::Director, &[], "office/groups/7/timetable", ALL), ["roster", "group-timetable", "group-progress"]);
        // The desk's tab is the coordinator's: a teacher sees it on the desk only.
        assert_eq!(ids(Role::Teacher, &[], "registers", ALL), ["my-week", "registers", "my-absences"]);
        assert_eq!(ids(Role::Teacher, &[], "cover", ALL), ["my-week", "registers", "my-absences", "cover"]);
    }
}
