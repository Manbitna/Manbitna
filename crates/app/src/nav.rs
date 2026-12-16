//! The navigation of a signed-in person (feature 001, FR-012; web-routes.md "Navigation").
//!
//! One model for every role: [`items`] turns the active membership (role and grants) into the
//! ordered list of pages it can open. The web renders that list twice from the same data, as the
//! side navigation (#20, from 600 px) and the bottom tab bar (#19, phones), and the pages mark
//! their own entry as current.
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

/// Entries the phone bar shows before it folds the rest into "المزيد" (bottom tab bar #19: 3 to 5).
pub const BAR_MAX: usize = 5;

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

use Section::{Admin, Comms, Community, Daily, More, Planning, Today};

/// The roles whose navigation is the office's rail (027 FR-001); the others keep their own.
const OFFICE: &[Role] = &[Role::Director, Role::Administrator];
/// Every role but the office's: entries only the office's rail replaces (027 FR-001).
const NOT_OFFICE: &[Role] = &[
    Role::Teacher,
    Role::Guardian,
    Role::Student,
    Role::FinanceOfficer,
];

/// Every page that has an entry, in the order of the navigation: unsectioned entries first, then
/// each section's entries (FR-015). Pages not listed here do not exist yet.
const DEFS: &[Def] = &[
    Def {
        id: "inbox",
        label: "inbox-title",
        icon: "inbox",
        path: "inbox",
        also: &[],
        action: Action::ViewInbox,
        hide_from: OFFICE,
        section: None,
    },
    Def {
        id: "profile",
        label: "family-profile-title",
        icon: "user",
        path: "profile",
        also: &[],
        action: Action::ViewHome(Role::Student),
        hide_from: &[],
        section: None,
    },
    // The office's rail, in the order of screens.md "Shared layout" (027 FR-001). Every destination the
    // earlier rail had stays: the cover desk, absences and release stay one tab away on these pages
    // (`daily_ops_tabs`), the directories and settings keep their sections below (FR-002).
    Def {
        id: "today",
        label: "today-title",
        icon: "sun",
        path: "office/today",
        also: &["office/changes", "cover", "attendance", "office/attendance"],
        action: Action::ViewSchedule,
        hide_from: &[Role::Teacher],
        section: Some(Daily),
    },
    Def {
        id: "sessions",
        label: "nav-sessions-search",
        icon: "search",
        path: "office/sessions",
        also: &[],
        action: Action::ViewSchedule,
        hide_from: &[Role::Teacher],
        section: Some(Daily),
    },
    Def {
        id: "timetable",
        label: "timetable-title",
        icon: "calendar-days",
        path: "office/timetables",
        also: &["office/publications"],
        action: Action::ViewDraftTimetable,
        hide_from: &[],
        section: Some(Planning),
    },
    Def {
        id: "groups",
        label: "groups-title",
        icon: "users",
        path: "office/groups",
        also: &["office/enrolments", "office/students"],
        action: Action::ViewGroups,
        hide_from: &[],
        section: Some(Planning),
    },
    // Without a selected group the entry asks which group before it opens its week (screens.md).
    Def {
        id: "group-week",
        label: "nav-group-week",
        icon: "calendar-days",
        path: "office/groups?pick=week",
        also: &[],
        action: Action::ViewGroups,
        hide_from: &[],
        section: Some(Planning),
    },
    Def {
        id: "inbox",
        label: "inbox-title",
        icon: "inbox",
        path: "inbox",
        also: &[],
        action: Action::ViewInbox,
        hide_from: NOT_OFFICE,
        section: Some(Comms),
    },
    Def {
        id: "calendar",
        label: "calendar-title",
        icon: "calendar",
        path: "office/calendar",
        also: &["office/rooms"],
        action: Action::ViewCalendar,
        hide_from: &[Role::Teacher],
        section: Some(Comms),
    },
    // Less important than the daily run, so it opens the fold (the user's call, 027 screens.md).
    Def {
        id: "late-registers",
        label: "outstanding-title",
        icon: "clipboard-check",
        path: "registers/outstanding",
        also: &["registers"],
        action: Action::ViewSchedule,
        hide_from: &[Role::Teacher],
        section: Some(More),
    },
    Def {
        id: "my-week",
        label: "schedule-teacher-title",
        icon: "calendar-days",
        path: "schedule",
        also: &["registers", "sessions", "absences"],
        action: Action::ViewOwnSchedule,
        hide_from: &[],
        section: Some(Today),
    },
    Def {
        id: "my-week",
        label: "schedule-family-title",
        icon: "calendar-days",
        path: "schedule",
        also: &[],
        action: Action::ViewHome(Role::Student),
        hide_from: &[],
        section: Some(Today),
    },
    // 019 US4: one entry to the children's weeks; the children themselves stay a switcher (012 FR-017).
    Def {
        id: "children-timetable",
        label: "nav-children-timetable",
        icon: "calendar-days",
        path: "schedule",
        also: &[],
        action: Action::ViewHome(Role::Guardian),
        hide_from: &[],
        section: Some(Today),
    },
    Def {
        id: "students",
        label: "students-directory-title",
        icon: "graduation-cap",
        path: "students",
        also: &[],
        action: Action::ListStudents,
        hide_from: &[Role::Teacher],
        section: Some(Community),
    },
    Def {
        id: "my-groups",
        label: "groups-teacher-title",
        icon: "users",
        path: "groups",
        also: &["students"],
        action: Action::ViewOwnSchedule,
        hide_from: &[],
        section: Some(Community),
    },
    Def {
        id: "staff",
        label: "teachers-directory-title",
        icon: "user",
        path: "office/staff",
        also: &[],
        action: Action::ViewStaffDirectory,
        hide_from: &[],
        section: Some(Community),
    },
    Def {
        id: "my-record",
        label: "staff-me-title",
        icon: "user",
        path: "me",
        also: &[],
        action: Action::ViewOwnSchedule,
        hide_from: &[],
        section: Some(Community),
    },
    Def {
        id: "people",
        label: "admin-nav-people",
        icon: "user-plus",
        path: "admin/people",
        also: &["admin"],
        action: Action::ViewPeople,
        hide_from: &[],
        section: Some(Community),
    },
    Def {
        id: "employees",
        label: "employees-directory-title",
        icon: "users",
        path: "admin/employees",
        also: &[],
        action: Action::ViewStaffDirectory,
        hide_from: &[],
        section: Some(Admin),
    },
    Def {
        id: "inventory",
        label: "inventory-title",
        icon: "layout-grid",
        path: "office/inventory",
        also: &[],
        action: Action::ManageInventory,
        hide_from: &[],
        section: Some(Admin),
    },
    Def {
        id: "tuition",
        label: "area-tuition-title",
        icon: "banknote",
        path: "finance/tuition",
        also: &[],
        action: Action::ViewTuition,
        hide_from: &[],
        section: Some(Admin),
    },
    Def {
        id: "pay",
        label: "area-pay-title",
        icon: "wallet",
        path: "finance/pay",
        also: &[],
        action: Action::ViewSalary,
        hide_from: &[],
        section: Some(Admin),
    },
    Def {
        id: "settings",
        label: "settings-title",
        icon: "settings",
        path: "admin/settings",
        also: &["admin/campuses"],
        action: Action::ManageSettings,
        hide_from: &[],
        section: Some(Admin),
    },
];

fn allowed(member: &Member, action: Action) -> bool {
    matches!(
        domain::can(
            &domain::Actor::Member(member.clone()),
            action,
            &Resource::School(member.school_id)
        ),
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
            let hit = if e.id == "home" {
                path == owned
            } else {
                path == owned || path.strip_prefix(owned).is_some_and(|r| r.starts_with('/'))
            };
            if hit && best.is_none_or(|(_, len)| owned.len() > len) {
                best = Some((i, owned.len()));
            }
        }
    }
    for (i, e) in list.iter_mut().enumerate() {
        e.current = best.is_some_and(|(b, _)| b == i);
    }
}

/// The overflow sheet of the phone bar (opens from the bar's last entry).
#[derive(Clone, Debug, Default)]
pub struct MoreSheet {
    pub id: String,
    pub title: String,
    pub close_label: String,
    pub items: Vec<NavItem>,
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

/// What the layout renders: the side navigation's sections, the bar's list and the sheet behind
/// "المزيد", all from one [`items`] list.
#[derive(Clone, Debug, Default)]
pub struct NavView {
    /// Accessible name of both navigations.
    pub label: String,
    /// The word on the rail's fold.
    pub more_label: String,
    /// The side navigation: every entry, grouped by section in order (FR-015).
    pub side: Vec<NavGroup>,
    /// The phone bar: all entries when there are at most [`BAR_MAX`], else the first four then "المزيد".
    pub bar: Vec<NavItem>,
    /// The rest, when the bar folds them.
    pub more: Option<MoreSheet>,
    /// Account (the side navigation's foot).
    pub foot: Vec<NavItem>,
}

fn view_item(e: &Entry, tr: Translator) -> NavItem {
    NavItem {
        label: tr.t(e.label),
        href: e.href.clone(),
        icon: e.icon.to_string(),
        badge: String::new(),
        badge_label: String::new(),
        current: e.current,
    }
}

/// The words and the three lists of `list`. A person with only a home has nothing to navigate, so
/// there is no navigation (`None`).
pub fn view(list: &[Entry], tr: Translator) -> Option<NavView> {
    if list.len() < 2 {
        return None;
    }
    let flat: Vec<NavItem> = list.iter().map(|e| view_item(e, tr)).collect();
    // DEFS lists sections contiguously, so consecutive entries of one section form its group.
    let mut side: Vec<NavGroup> = Vec::new();
    let mut last: Option<Option<Section>> = None;
    for (e, item) in list.iter().zip(&flat) {
        if last != Some(e.section) {
            side.push(NavGroup {
                label: e
                    .section
                    .filter(|s| *s != More)
                    .map(|s| tr.t(s.label_key()))
                    .unwrap_or_default(),
                items: Vec::new(),
                ..NavGroup::default()
            });
            last = Some(e.section);
        }
        side.last_mut()
            .expect("pushed above")
            .items
            .push(item.clone());
    }
    if list.iter().any(|e| e.section == Some(Section::Office)) {
        let folded = |e: &&Entry| matches!(e.section, Some(More | Community | Admin));
        let count = list
            .iter()
            .filter(folded)
            .filter_map(|e| e.section.map(|s| s.label_key()))
            .collect::<std::collections::HashSet<_>>()
            .len();
        if count > 0 {
            let first = side.len() - count;
            side[first].fold_start = true;
            side[first].fold_open = list.iter().filter(folded).any(|e| e.current);
            side.last_mut().expect("counted above").fold_end = true;
        }
    }
    // The bar's labels must never be cut (FR-017): long ones take their short word there.
    let side_items: Vec<NavItem> = list
        .iter()
        .zip(flat)
        .map(|(e, mut item)| {
            match e.id.as_str() {
                "inbox" => item.label = tr.t("nav-inbox-short"),
                "late-registers" => item.label = tr.t("nav-late-short"),
                "sessions" => item.label = tr.t("nav-sessions-short"),
                "group-week" => item.label = tr.t("nav-group-week-short"),
                "timetable" => item.label = tr.t("nav-timetable-short"),
                "calendar" => item.label = tr.t("nav-calendar-short"),
                _ => {}
            }
            item
        })
        .collect();
    let (bar, more) = if side_items.len() <= BAR_MAX {
        (side_items, None)
    } else {
        let keep = BAR_MAX - 1;
        let rest = side_items[keep..].to_vec();
        let mut bar = side_items[..keep].to_vec();
        let id = "nav-more".to_string();
        bar.push(NavItem {
            label: tr.t("nav-more"),
            href: format!("#{id}"),
            icon: "ellipsis".to_string(),
            // The folded page is under "المزيد", so that is the current tab.
            current: rest.iter().any(|i| i.current),
            ..NavItem::default()
        });
        let sheet = MoreSheet {
            id,
            title: tr.t("nav-more-title"),
            close_label: tr.t("action-close"),
            items: rest,
        };
        (bar, Some(sheet))
    };
    Some(NavView {
        label: tr.t("nav-label"),
        more_label: tr.t("nav-more"),
        side,
        bar,
        more,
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
        Member {
            school_id: Uuid::nil(),
            membership_id: Uuid::nil(),
            person_id: Uuid::nil(),
            role,
            grants: grants.to_vec(),
        }
    }

    fn ids(role: Role, grants: &[Permission]) -> Vec<String> {
        items(&member(role, grants), "sidr")
            .into_iter()
            .map(|e| e.id)
            .collect()
    }

    #[test]
    fn the_office_sees_its_pages_in_order() {
        // FR-012: each role has its own navigation.
        assert_eq!(
            ids(Role::Director, &[]),
            [
                "home",
                "today",
                "sessions",
                "timetable",
                "groups",
                "group-week",
                "inbox",
                "calendar",
                "late-registers",
                "students",
                "staff",
                "employees",
                "inventory"
            ]
        );
        let admin = [Permission::ManageRoles];
        assert_eq!(
            ids(Role::Director, &admin),
            [
                "home",
                "today",
                "sessions",
                "timetable",
                "groups",
                "group-week",
                "inbox",
                "calendar",
                "late-registers",
                "students",
                "staff",
                "people",
                "employees",
                "inventory",
                "settings"
            ]
        );
        // Both office roles get Employees and the inventory. Settings and People still need their own grant.
        assert_eq!(ids(Role::Administrator, &[]), ids(Role::Director, &[]));
        assert_eq!(
            ids(Role::Administrator, &admin),
            ids(Role::Director, &admin)
        );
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
        assert!(
            ids(Role::Administrator, &[Permission::SalaryVisibility]).contains(&"pay".to_string())
        );
    }

    #[test]
    fn contact_visibility_does_not_hide_the_staff_directory() {
        // FR-012: the staff page opens without `contact_visibility`; the page hides the numbers.
        let without = ids(Role::Administrator, &[]);
        assert!(without.contains(&"staff".to_string()));
        assert_eq!(
            without,
            ids(Role::Administrator, &[Permission::ContactVisibility])
        );
    }

    #[test]
    fn a_teacher_never_gets_an_office_item() {
        // FR-012: the teacher's navigation is their own.
        for grants in [&[][..], &Permission::ALL[..]] {
            let got = ids(Role::Teacher, grants);
            for office in [
                "students",
                "staff",
                "groups",
                "timetable",
                "calendar",
                "inventory",
                "people",
                "settings",
                "tuition",
                "pay",
            ] {
                assert!(
                    !got.contains(&office.to_string()),
                    "{office} for a teacher with {grants:?}"
                );
            }
            assert_eq!(got, ["home", "inbox", "my-week", "my-groups", "my-record"]);
        }
        let hrefs: Vec<String> = items(&member(Role::Teacher, &[]), "sidr")
            .into_iter()
            .map(|e| e.href)
            .collect();
        assert!(
            hrefs
                .iter()
                .all(|h| !h.contains("/office/") && !h.contains("/admin/")),
            "{hrefs:?}"
        );
    }

    #[test]
    fn a_guardian_gets_no_child_entries() {
        // 012 FR-017: children are a switcher on the guardian's page, never navigation entries; 019 US4 adds
        // one entry to their weeks.
        assert_eq!(
            ids(Role::Guardian, &Permission::ALL),
            ["home", "inbox", "children-timetable"]
        );
    }

    #[test]
    fn a_student_gets_the_home_and_their_own_record() {
        assert_eq!(
            ids(Role::Student, &Permission::ALL),
            ["home", "inbox", "profile", "my-week"]
        );
    }

    #[test]
    fn a_finance_officer_sees_what_their_grants_open() {
        assert_eq!(ids(Role::FinanceOfficer, &[]), ["home", "inbox"]);
        assert_eq!(
            ids(Role::FinanceOfficer, &[Permission::Tuition]),
            ["home", "inbox", "students", "tuition"]
        );
        assert_eq!(
            ids(Role::FinanceOfficer, &[Permission::SalaryVisibility]),
            ["home", "inbox", "pay"]
        );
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
        assert_eq!(
            at("/s/sidr/director/office/today").as_deref(),
            Some("today")
        );
        assert_eq!(
            at("/s/sidr/director/office/sessions/5").as_deref(),
            Some("sessions")
        );
        assert_eq!(
            at("/s/sidr/director/office/changes/preview").as_deref(),
            Some("today")
        );
        assert_eq!(
            at("/s/sidr/director/students/import").as_deref(),
            Some("students")
        );
        assert_eq!(
            at("/s/sidr/director/office/staff/123").as_deref(),
            Some("staff")
        );
        assert_eq!(
            at("/s/sidr/director/office/inventory/9").as_deref(),
            Some("inventory")
        );
        assert_eq!(
            at("/s/sidr/director/office/publications/9").as_deref(),
            Some("timetable")
        );
        assert_eq!(
            at("/s/sidr/director/admin/employees/new").as_deref(),
            Some("employees")
        );
        assert_eq!(
            at("/s/sidr/director/admin/grants").as_deref(),
            Some("people")
        );
        assert_eq!(
            at("/s/sidr/director/admin/settings").as_deref(),
            Some("settings")
        );
        assert_eq!(
            at("/s/sidr/director/admin/campuses").as_deref(),
            Some("settings")
        );
        // 019 FR-004: a subject's week marks its own section; the timetable item still opens the timetables.
        assert_eq!(
            at("/s/sidr/director/office/groups/7/timetable").as_deref(),
            Some("groups")
        );
        assert_eq!(
            at("/s/sidr/director/office/staff/7/timetable").as_deref(),
            Some("staff")
        );
        assert_eq!(
            at("/s/sidr/director/students/7/timetable").as_deref(),
            Some("students")
        );
        assert_eq!(
            at("/s/sidr/director/office/rooms/7").as_deref(),
            Some("calendar")
        );
        assert_eq!(
            at("/s/sidr/director/inbox/drafts").as_deref(),
            Some("inbox")
        );
        assert_eq!(
            at("/s/sidr/director/office/timetables").as_deref(),
            Some("timetable")
        );
        assert_eq!(
            at("/s/sidr/director/office/staffing"),
            None,
            "a prefix of letters is not a parent"
        );
        // 019 research R5: a teacher's pupil week stays under "my groups".
        assert_eq!(
            current(Role::Teacher, &[], "/s/sidr/teacher/students/7/timetable").as_deref(),
            Some("my-groups")
        );
        assert_eq!(
            current(Role::Teacher, &[], "/s/sidr/teacher/groups/7").as_deref(),
            Some("my-groups")
        );
        assert_eq!(at("/account"), None);
    }

    #[test]
    fn the_phone_bar_folds_past_five_into_more() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        let mut list = items(&member(Role::Director, &[Permission::ManageRoles]), "sidr");
        mark(&mut list, "/s/sidr/director/admin/settings");
        let v = view(&list, tr).unwrap();
        assert_eq!(v.side.iter().map(|g| g.items.len()).sum::<usize>(), 15);
        assert_eq!(v.bar.len(), BAR_MAX);
        assert_eq!(v.bar[BAR_MAX - 1].label, tr.t("nav-more"));
        assert!(
            v.bar[BAR_MAX - 1].current,
            "the current page is under المزيد"
        );
        assert_eq!(v.more.as_ref().unwrap().items.len(), 15 - (BAR_MAX - 1));
        // Few entries: no folding.
        let teacher = items(&member(Role::Teacher, &[]), "sidr");
        let v = view(&teacher, tr).unwrap();
        assert_eq!(v.bar.len(), 5);
        assert!(v.more.is_none());
        // Finance roles also have an inbox for staff notices.
        assert_eq!(
            view(&items(&member(Role::FinanceOfficer, &[]), "sidr"), tr)
                .unwrap()
                .bar
                .len(),
            2
        );
    }

    #[test]
    fn the_side_navigation_groups_the_directors_entries_in_three_sections() {
        // 027 FR-001: the office, the daily follow-up, planning, communication, then the school community and administration.
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        let list = items(
            &member(
                Role::Director,
                &[Permission::ManageRoles, Permission::Tuition],
            ),
            "sidr",
        );
        let v = view(&list, tr).unwrap();
        let groups: Vec<(String, usize)> = v
            .side
            .iter()
            .map(|g| (g.label.clone(), g.items.len()))
            .collect();
        assert_eq!(
            groups,
            [
                (tr.t("nav-section-office"), 1),
                (tr.t("nav-section-daily"), 2),
                (tr.t("nav-section-planning"), 3),
                (tr.t("nav-section-comms"), 2),
                (String::new(), 1),
                (tr.t("nav-section-community"), 3),
                (tr.t("nav-section-admin"), 4),
            ]
        );
    }

    #[test]
    fn daily_operations_and_teacher_registers_keep_their_navigation_entry() {
        for path in [
            "/s/sidr/director/cover",
            "/s/sidr/director/attendance",
            "/s/sidr/director/office/attendance/release",
        ] {
            assert_eq!(
                current(Role::Director, &[], path).as_deref(),
                Some("today"),
                "{path}"
            );
        }
        // 027: the late registers and the search have their own rail entries; a session page keeps the
        // parent it was opened from through its `ret`, and falls back to today.
        for path in [
            "/s/sidr/director/registers/outstanding",
            "/s/sidr/director/registers/release",
        ] {
            assert_eq!(
                current(Role::Director, &[], path).as_deref(),
                Some("late-registers"),
                "{path}"
            );
        }
        assert_eq!(
            current(Role::Director, &[], "/s/sidr/director/office/sessions").as_deref(),
            Some("sessions")
        );
        assert_eq!(
            current(Role::Director, &[], "/s/sidr/director/office/sessions/week").as_deref(),
            Some("sessions")
        );
        assert_eq!(
            current(
                Role::Director,
                &[],
                "/s/sidr/director/office/groups/7/timetable"
            )
            .as_deref(),
            Some("groups")
        );
        for path in [
            "/s/sidr/teacher/registers",
            "/s/sidr/teacher/sessions/123/register",
            "/s/sidr/teacher/absences",
        ] {
            assert_eq!(
                current(Role::Teacher, &[], path).as_deref(),
                Some("my-week")
            );
        }
    }
}
