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
use uuid::Uuid;

use crate::ui::NavItem;

/// Entries the phone bar shows before it folds the rest into "المزيد" (bottom tab bar #19: 3 to 5).
pub const BAR_MAX: usize = 5;

/// What an entry is called: a Fluent message, or text that is data (a child's name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Label {
    Key(&'static str),
    Text(String),
}

/// One destination of the navigation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Stable id: `home`, `students`, `child-{id}`, … (tests and `data-nav`).
    pub id: String,
    pub label: Label,
    /// Icon of the sprite, without the `i-` prefix.
    pub icon: &'static str,
    pub href: String,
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
}

/// Every page that has an entry, in the order of the navigation. Pages not listed here do not
/// exist yet.
const DEFS: &[Def] = &[
    Def { id: "inbox", label: "inbox-title", icon: "inbox", path: "inbox", also: &[], action: Action::ViewInbox, hide_from: &[] },
    Def { id: "today", label: "today-title", icon: "sun", path: "office/today", also: &["office/sessions", "office/changes", "cover", "registers", "attendance", "office/attendance"], action: Action::ViewSchedule, hide_from: &[Role::Teacher] },
    Def { id: "my-week", label: "schedule-teacher-title", icon: "calendar-days", path: "schedule", also: &["registers", "sessions", "absences"], action: Action::ViewOwnSchedule, hide_from: &[] },
    Def { id: "my-week", label: "schedule-family-title", icon: "calendar-days", path: "schedule", also: &[], action: Action::ViewHome(Role::Student), hide_from: &[] },
    Def { id: "students", label: "students-directory-title", icon: "graduation-cap", path: "students", also: &[], action: Action::ListStudents, hide_from: &[Role::Teacher] },
    Def { id: "staff", label: "staff-title", icon: "user", path: "office/staff", also: &[], action: Action::ViewStaffDirectory, hide_from: &[] },
    Def { id: "groups", label: "groups-title", icon: "users", path: "office/groups", also: &["office/enrolments", "office/students"], action: Action::ViewGroups, hide_from: &[] },
    Def { id: "timetable", label: "timetable-title", icon: "calendar-days", path: "office/timetables", also: &["office/publications"], action: Action::ViewDraftTimetable, hide_from: &[] },
    Def { id: "calendar", label: "calendar-title", icon: "calendar", path: "office/calendar", also: &[], action: Action::ViewCalendar, hide_from: &[Role::Teacher] },
    Def { id: "my-record", label: "staff-me-title", icon: "user", path: "me", also: &[], action: Action::ViewOwnSchedule, hide_from: &[] },
    Def { id: "my-groups", label: "groups-teacher-title", icon: "users", path: "groups", also: &[], action: Action::ViewOwnSchedule, hide_from: &[] },
    Def { id: "profile", label: "family-profile-title", icon: "user", path: "profile", also: &[], action: Action::ViewHome(Role::Student), hide_from: &[] },
    Def { id: "tuition", label: "area-tuition-title", icon: "banknote", path: "finance/tuition", also: &[], action: Action::ViewTuition, hide_from: &[] },
    Def { id: "pay", label: "area-pay-title", icon: "wallet", path: "finance/pay", also: &[], action: Action::ViewSalary, hide_from: &[] },
    Def { id: "people", label: "admin-nav-people", icon: "user-plus", path: "admin/people", also: &["admin"], action: Action::ViewPeople, hide_from: &[] },
    Def { id: "settings", label: "settings-title", icon: "settings", path: "admin/settings", also: &["admin/campuses"], action: Action::ManageSettings, hide_from: &[] },
];

/// A child a guardian is linked to, for the guardian's entries.
#[derive(Clone, Debug)]
pub struct Child {
    pub student_id: Uuid,
    pub name: String,
}

fn allowed(member: &Member, action: Action) -> bool {
    matches!(
        domain::can(&domain::Actor::Member(member.clone()), action, &Resource::School(member.school_id)),
        Decision::Allow
    )
}

fn base(slug: &str, role: Role) -> String {
    format!("/s/{slug}/{}/", role.as_str())
}

/// The navigation of `member` in the school `slug`, in order, nothing current yet (see [`mark`]).
/// `children` are the guardian's linked children (empty for any other role).
pub fn items(member: &Member, slug: &str, children: &[Child]) -> Vec<Entry> {
    let root = base(slug, member.role);
    let mut list = vec![Entry {
        id: "home".to_string(),
        label: Label::Key("nav-home"),
        icon: "house",
        href: root.clone(),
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
            label: Label::Key(d.label),
            icon: d.icon,
            href: format!("{root}{}", d.path),
            current: false,
            owns,
        });
    }
    if member.role == Role::Guardian {
        // The children come after the home: their pages are the guardian's whole product.
        let at = 1.min(list.len());
        for (i, c) in children.iter().enumerate() {
            let href = format!("{root}child/{}", c.student_id);
            list.insert(
                at + i,
                Entry {
                    id: format!("child-{}", c.student_id),
                    label: Label::Text(c.name.clone()),
                    icon: "graduation-cap",
                    owns: vec![href.clone()],
                    href,
                    current: false,
                },
            );
        }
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

/// The overflow sheet of the phone bar (opens from the bar's last entry).
#[derive(Clone, Debug, Default)]
pub struct MoreSheet {
    pub id: String,
    pub title: String,
    pub close_label: String,
    pub items: Vec<NavItem>,
}

/// What the layout renders: the side navigation's list, the bar's list and the sheet behind
/// "المزيد", all from one [`items`] list.
#[derive(Clone, Debug, Default)]
pub struct NavView {
    /// Accessible name of both navigations.
    pub label: String,
    /// The side navigation: every entry.
    pub side: Vec<NavItem>,
    /// The phone bar: all entries when there are at most [`BAR_MAX`], else the first four then "المزيد".
    pub bar: Vec<NavItem>,
    /// The rest, when the bar folds them.
    pub more: Option<MoreSheet>,
    /// Account (the side navigation's foot).
    pub foot: Vec<NavItem>,
}

fn view_item(e: &Entry, tr: Translator) -> NavItem {
    NavItem {
        label: match &e.label {
            Label::Key(k) => tr.t(k),
            Label::Text(t) => t.clone(),
        },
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
    let side: Vec<NavItem> = list.iter().map(|e| view_item(e, tr)).collect();
    let (bar, more) = if side.len() <= BAR_MAX {
        (side.clone(), None)
    } else {
        let keep = BAR_MAX - 1;
        let rest = side[keep..].to_vec();
        let mut bar = side[..keep].to_vec();
        let id = "nav-more".to_string();
        bar.push(NavItem {
            label: tr.t("nav-more"),
            href: format!("#{id}"),
            icon: "ellipsis".to_string(),
            // The folded page is under "المزيد", so that is the current tab.
            current: rest.iter().any(|i| i.current),
            ..NavItem::default()
        });
        let sheet = MoreSheet { id, title: tr.t("nav-more-title"), close_label: tr.t("action-close"), items: rest };
        (bar, Some(sheet))
    };
    Some(NavView {
        label: tr.t("nav-label"),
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

    fn member(role: Role, grants: &[Permission]) -> Member {
        Member { school_id: Uuid::nil(), membership_id: Uuid::nil(), person_id: Uuid::nil(), role, grants: grants.to_vec() }
    }

    fn ids(role: Role, grants: &[Permission], children: &[Child]) -> Vec<String> {
        items(&member(role, grants), "sidr", children).into_iter().map(|e| e.id).collect()
    }

    fn child(n: u128, name: &str) -> Child {
        Child { student_id: Uuid::from_u128(n), name: name.to_string() }
    }

    #[test]
    fn the_office_sees_its_pages_in_order() {
        // FR-012: each role has its own navigation.
        assert_eq!(
            ids(Role::Director, &[], &[]),
            ["home", "inbox", "today", "students", "staff", "groups", "timetable", "calendar"]
        );
        let admin = [Permission::ManageRoles];
        assert_eq!(
            ids(Role::Director, &admin, &[]),
            ["home", "inbox", "today", "students", "staff", "groups", "timetable", "calendar", "people", "settings"]
        );
        // An administrator needs `manage_roles` for the administration pages, like the director.
        assert_eq!(ids(Role::Administrator, &[], &[]), ids(Role::Director, &[], &[]));
        assert_eq!(ids(Role::Administrator, &admin, &[]), ids(Role::Director, &admin, &[]));
    }

    #[test]
    fn the_administration_entries_follow_the_policy_not_the_role_name() {
        // FR-012: an entry exists only where the page would answer.
        let with = ids(Role::Administrator, &[Permission::ManageRoles], &[]);
        assert!(with.contains(&"people".to_string()) && with.contains(&"settings".to_string()));
        assert!(!ids(Role::Administrator, &[Permission::Tuition], &[]).contains(&"people".to_string()));
        // Money areas need their grant, for the office and for finance.
        assert!(ids(Role::Director, &[Permission::Tuition], &[]).contains(&"tuition".to_string()));
        assert!(!ids(Role::Director, &[Permission::Tuition], &[]).contains(&"pay".to_string()));
        assert!(ids(Role::Administrator, &[Permission::SalaryVisibility], &[]).contains(&"pay".to_string()));
    }

    #[test]
    fn contact_visibility_does_not_hide_the_staff_directory() {
        // FR-012: the staff page opens without `contact_visibility`; the page hides the numbers.
        let without = ids(Role::Administrator, &[], &[]);
        assert!(without.contains(&"staff".to_string()));
        assert_eq!(without, ids(Role::Administrator, &[Permission::ContactVisibility], &[]));
    }

    #[test]
    fn a_teacher_never_gets_an_office_item() {
        // FR-012: the teacher's navigation is their own.
        for grants in [&[][..], &Permission::ALL[..]] {
            let got = ids(Role::Teacher, grants, &[]);
            for office in ["students", "staff", "groups", "timetable", "calendar", "people", "settings", "tuition", "pay"] {
                assert!(!got.contains(&office.to_string()), "{office} for a teacher with {grants:?}");
            }
            assert_eq!(got, ["home", "inbox", "my-week", "my-record", "my-groups"]);
        }
        let hrefs: Vec<String> = items(&member(Role::Teacher, &[]), "sidr", &[]).into_iter().map(|e| e.href).collect();
        assert!(hrefs.iter().all(|h| !h.contains("/office/") && !h.contains("/admin/")), "{hrefs:?}");
    }

    #[test]
    fn a_guardian_gets_their_children_only() {
        // FR-012, FR-015: only the linked children, each a page of its own.
        let kids = [child(1, "ليلى"), child(2, "عمر")];
        assert_eq!(ids(Role::Guardian, &Permission::ALL, &kids), ["home", format!("child-{}", Uuid::from_u128(1)).as_str(), format!("child-{}", Uuid::from_u128(2)).as_str(), "inbox"]);
        let list = items(&member(Role::Guardian, &[]), "sidr", &kids);
        assert_eq!(list[1].href, format!("/s/sidr/guardian/child/{}", Uuid::from_u128(1)));
        assert_eq!(list[1].label, Label::Text("ليلى".to_string()));
        assert_eq!(ids(Role::Guardian, &[], &[]), ["home", "inbox"], "no child pages when nobody is linked");
    }

    #[test]
    fn a_student_gets_the_home_and_their_own_record() {
        assert_eq!(ids(Role::Student, &Permission::ALL, &[]), ["home", "inbox", "my-week", "profile"]);
    }

    #[test]
    fn a_finance_officer_sees_what_their_grants_open() {
        assert_eq!(ids(Role::FinanceOfficer, &[], &[]), ["home", "inbox"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::Tuition], &[]), ["home", "inbox", "students", "tuition"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::SalaryVisibility], &[]), ["home", "inbox", "pay"]);
    }

    #[test]
    fn hrefs_carry_the_school_and_the_role() {
        let list = items(&member(Role::Director, &[Permission::ManageRoles]), "nour", &[]);
        let href = |id: &str| list.iter().find(|e| e.id == id).unwrap().href.clone();
        assert_eq!(href("home"), "/s/nour/director/");
        assert_eq!(href("staff"), "/s/nour/director/office/staff");
        assert_eq!(href("settings"), "/s/nour/director/admin/settings");
    }

    fn current(role: Role, grants: &[Permission], path: &str) -> Option<String> {
        let mut list = items(&member(role, grants), "sidr", &[]);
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
        assert_eq!(at("/s/sidr/director/office/sessions/5").as_deref(), Some("today"));
        assert_eq!(at("/s/sidr/director/office/changes/preview").as_deref(), Some("today"));
        assert_eq!(at("/s/sidr/director/students/import").as_deref(), Some("students"));
        assert_eq!(at("/s/sidr/director/office/staff/123").as_deref(), Some("staff"));
        assert_eq!(at("/s/sidr/director/office/publications/9").as_deref(), Some("timetable"));
        assert_eq!(at("/s/sidr/director/admin/grants").as_deref(), Some("people"));
        assert_eq!(at("/s/sidr/director/admin/settings").as_deref(), Some("settings"));
        assert_eq!(at("/s/sidr/director/admin/campuses").as_deref(), Some("settings"));
        assert_eq!(at("/s/sidr/director/office/staffing"), None, "a prefix of letters is not a parent");
        assert_eq!(at("/account"), None);
    }

    #[test]
    fn the_phone_bar_folds_past_five_into_more() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        let mut list = items(&member(Role::Director, &[Permission::ManageRoles]), "sidr", &[]);
        mark(&mut list, "/s/sidr/director/admin/settings");
        let v = view(&list, tr).unwrap();
        assert_eq!(v.side.len(), 10);
        assert_eq!(v.bar.len(), BAR_MAX);
        assert_eq!(v.bar[BAR_MAX - 1].label, tr.t("nav-more"));
        assert!(v.bar[BAR_MAX - 1].current, "the current page is under المزيد");
        assert_eq!(v.more.as_ref().unwrap().items.len(), 10 - (BAR_MAX - 1));
        // Few entries: no folding.
        let teacher = items(&member(Role::Teacher, &[]), "sidr", &[]);
        let v = view(&teacher, tr).unwrap();
        assert_eq!(v.bar.len(), 5);
        assert!(v.more.is_none());
        // Finance roles also have an inbox for staff notices.
        assert_eq!(view(&items(&member(Role::FinanceOfficer, &[]), "sidr", &[]), tr).unwrap().bar.len(), 2);
    }

    #[test]
    fn daily_operations_and_teacher_registers_keep_their_navigation_entry() {
        for path in [
            "/s/sidr/director/cover",
            "/s/sidr/director/registers/outstanding",
            "/s/sidr/director/attendance",
            "/s/sidr/director/office/attendance/release",
        ] {
            assert_eq!(current(Role::Director, &[], path).as_deref(), Some("today"));
        }
        for path in [
            "/s/sidr/teacher/registers",
            "/s/sidr/teacher/sessions/123/register",
            "/s/sidr/teacher/absences",
        ] {
            assert_eq!(current(Role::Teacher, &[], path).as_deref(), Some("my-week"));
        }
    }
}
