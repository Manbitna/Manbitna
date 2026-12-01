//! What each role's home shows (feature 001 T045; web-routes.md "Role homes", openapi `Home`).
//!
//! The sections of a role, in order, with the Fluent messages of their titles and of their empty
//! states. In 001 every section is empty: features 002 to 007 fill them. Both surfaces read this
//! table, so the web and the Android app always agree on which sections a role has.

use domain::{Permission, Role};

/// One section of a home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionDef {
    /// The `id` of openapi `HomeSection`.
    pub id: &'static str,
    /// Fluent message of the heading.
    pub title_key: &'static str,
    /// Fluent message of the empty state (`EmptyState.key`).
    pub empty_key: &'static str,
}

const fn section(id: &'static str, title_key: &'static str, empty_key: &'static str) -> SectionDef {
    SectionDef { id, title_key, empty_key }
}

const TODAYS_GROUPS: SectionDef = section("todays_groups", "section-todays-groups", "empty-todays-groups");
const UNCOVERED: SectionDef = section("uncovered_sessions", "section-uncovered-sessions", "empty-uncovered-sessions");
const MISSING_REGISTERS: SectionDef = section("missing_registers", "section-missing-registers", "empty-missing-registers");
const NOTICES: SectionDef = section("notices", "section-notices", "empty-notices");
const BALANCES: SectionDef = section("balances", "section-authorised-balances", "empty-authorised-balances");
const ENROLMENT: SectionDef = section("enrolment_queue", "section-enrolment-queue", "empty-enrolment-queue");
const TIMETABLE: SectionDef = section("timetable", "section-timetable", "empty-timetable");
const COVER_DESK: SectionDef = section("cover_desk", "section-cover-desk", "empty-cover-desk");
const REGISTERS_DUE: SectionDef = section("registers_due", "section-registers-due", "empty-registers-due");
const OFFICE_INBOX: SectionDef = section("office_inbox", "section-office-inbox", "empty-office-inbox");
const NEXT_SESSION: SectionDef = section("next_session", "section-next-session", "empty-next-session");
const TODAYS_CLASSES: SectionDef = section("todays_classes", "section-todays-classes", "empty-todays-classes");
const MY_ATTENDANCE: SectionDef = section("my_attendance", "section-my-attendance", "empty-my-attendance");
const CHILDREN: SectionDef = section("children", "section-child-chooser", "empty-child-chooser");
const DUE_INSTALMENTS: SectionDef = section("due_instalments", "section-due-instalments", "empty-due-instalments");
const RECEIPTS: SectionDef = section("receipts", "section-receipts", "empty-receipts");
const OPEN_PAY_RECORDS: SectionDef = section("open_pay_records", "section-open-pay-records", "empty-open-pay-records");

/// The sections of `role`'s home for a membership holding `permissions`, in order.
///
/// - The director's authorised balances need `tuition` or `salary_visibility`.
/// - The teacher's cover desk exists only for the designated cover coordinator (feature 004), so it
///   is not listed here.
/// - The finance officer's due instalments and receipts need `tuition`; the open pay records need
///   `salary_visibility`. Each is hidden without its grant (web-routes.md).
pub fn sections(role: Role, permissions: &[Permission]) -> Vec<SectionDef> {
    let has = |p: Permission| permissions.contains(&p);
    match role {
        Role::Director => {
            let mut list = vec![TODAYS_GROUPS, UNCOVERED, MISSING_REGISTERS, NOTICES];
            if has(Permission::Tuition) || has(Permission::SalaryVisibility) {
                list.push(BALANCES);
            }
            list
        }
        Role::Administrator => vec![ENROLMENT, TIMETABLE, COVER_DESK, REGISTERS_DUE, OFFICE_INBOX],
        Role::Teacher => vec![NEXT_SESSION, REGISTERS_DUE, NOTICES],
        Role::Student => vec![TODAYS_CLASSES, NOTICES, MY_ATTENDANCE],
        Role::Guardian => vec![CHILDREN],
        Role::FinanceOfficer => {
            let mut list = Vec::new();
            if has(Permission::Tuition) {
                list.push(DUE_INSTALMENTS);
                list.push(RECEIPTS);
            }
            if has(Permission::SalaryVisibility) {
                list.push(OPEN_PAY_RECORDS);
            }
            list
        }
    }
}

/// A sensitive area a home links to (feature 001 T077, FR-017): the tuition area and the teacher pay
/// area. 006 and 007 fill them; until then each shows its empty state. Each exists for a membership
/// only with its own grant, and the page enforces the same rule (`domain::Action::ViewTuition`,
/// `ViewSalary`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaDef {
    pub id: &'static str,
    pub title_key: &'static str,
    pub empty_key: &'static str,
    /// The path after `/s/{slug}/{role}/`.
    pub path: &'static str,
}

pub const TUITION_AREA: AreaDef =
    AreaDef { id: "tuition", title_key: "area-tuition-title", empty_key: "area-tuition-empty", path: "finance/tuition" };
pub const PAY_AREA: AreaDef =
    AreaDef { id: "pay", title_key: "area-pay-title", empty_key: "area-pay-empty", path: "finance/pay" };

/// The sensitive areas of `role`'s home for a membership holding `permissions`: tuition needs
/// `tuition`, teacher pay needs `salary_visibility`, and only a role that can ever reach finance has
/// either. Salary visibility is never a default, so a director sees no pay area until it is granted.
pub fn areas(role: Role, permissions: &[Permission]) -> Vec<AreaDef> {
    let mut list = Vec::new();
    if role.is_finance_capable() {
        if permissions.contains(&Permission::Tuition) {
            list.push(TUITION_AREA);
        }
        if permissions.contains(&Permission::SalaryVisibility) {
            list.push(PAY_AREA);
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use arabic::DigitSystem;
    use i18n::{Lang, Translator};

    fn ids(role: Role, grants: &[Permission]) -> Vec<&'static str> {
        sections(role, grants).iter().map(|s| s.id).collect()
    }

    #[test]
    fn each_role_has_its_sections_in_order() {
        assert_eq!(
            ids(Role::Director, &[]),
            ["todays_groups", "uncovered_sessions", "missing_registers", "notices"]
        );
        assert_eq!(
            ids(Role::Director, &[Permission::Tuition]),
            ["todays_groups", "uncovered_sessions", "missing_registers", "notices", "balances"]
        );
        assert_eq!(
            ids(Role::Administrator, &[]),
            ["enrolment_queue", "timetable", "cover_desk", "registers_due", "office_inbox"]
        );
        assert_eq!(
            ids(Role::Teacher, &[Permission::CoverAnnouncements]),
            ["next_session", "registers_due", "notices"]
        );
        assert_eq!(ids(Role::Student, &[]), ["todays_classes", "notices", "my_attendance"]);
        assert_eq!(ids(Role::Guardian, &[]), ["children"]);
    }

    #[test]
    fn the_finance_officer_sees_only_what_a_grant_allows() {
        assert!(ids(Role::FinanceOfficer, &[]).is_empty());
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::Tuition]), ["due_instalments", "receipts"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::SalaryVisibility]), ["open_pay_records"]);
        assert_eq!(
            ids(Role::FinanceOfficer, &[Permission::Tuition, Permission::SalaryVisibility]),
            ["due_instalments", "receipts", "open_pay_records"]
        );
    }

    #[test]
    fn the_areas_follow_the_grants_and_never_open_with_another() {
        let ids = |role, grants: &[Permission]| areas(role, grants).iter().map(|a| a.id).collect::<Vec<_>>();
        assert!(ids(Role::Director, &[Permission::ManageRoles, Permission::ContactVisibility]).is_empty());
        assert_eq!(ids(Role::Director, &[Permission::Tuition]), ["tuition"]);
        assert_eq!(ids(Role::Administrator, &[Permission::Tuition]), ["tuition"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::SalaryVisibility]), ["pay"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::Tuition, Permission::SalaryVisibility]), ["tuition", "pay"]);
        for role in [Role::Teacher, Role::Student, Role::Guardian] {
            assert!(ids(role, &Permission::ALL).is_empty(), "{role:?}");
        }
    }

    #[test]
    fn every_section_has_arabic_words() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        for role in Role::ALL {
            for s in sections(role, &Permission::ALL) {
                for key in [s.title_key, s.empty_key] {
                    assert_ne!(tr.t(key), key, "{} of {}", key, role.as_str());
                }
            }
        }
    }
}
