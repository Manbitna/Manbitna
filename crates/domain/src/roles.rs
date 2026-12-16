//! Roles and sensitive permissions (data-model.md "Enumerations" and "Role defaults").

/// A school role. The platform operator is not a school role (see `policy::Operator`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Director,
    Administrator,
    Teacher,
    Student,
    Guardian,
    FinanceOfficer,
}

impl Role {
    pub const ALL: [Role; 6] = [
        Role::Director,
        Role::Administrator,
        Role::Teacher,
        Role::Student,
        Role::Guardian,
        Role::FinanceOfficer,
    ];

    /// Database value, also the `{role}` URL segment.
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Director => "director",
            Role::Administrator => "administrator",
            Role::Teacher => "teacher",
            Role::Student => "student",
            Role::Guardian => "guardian",
            Role::FinanceOfficer => "finance_officer",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.as_str() == s)
    }

    /// Translation key of the role name (see `locales/*.ftl`).
    pub fn message_key(self) -> &'static str {
        match self {
            Role::Director => "role-director",
            Role::Administrator => "role-administrator",
            Role::Teacher => "role-teacher",
            Role::Student => "role-student",
            Role::Guardian => "role-guardian",
            Role::FinanceOfficer => "role-finance-officer",
        }
    }

    /// Director and administrator: the roles that can reach school administration (when they
    /// also hold `manage_roles`).
    pub fn is_office(self) -> bool {
        matches!(self, Role::Director | Role::Administrator)
    }

    /// Roles whose holders can ever see finance data (each still needs its grant).
    pub fn is_finance_capable(self) -> bool {
        matches!(
            self,
            Role::Director | Role::Administrator | Role::FinanceOfficer
        )
    }
}

/// A sensitive permission, stored as a row in `permission_grants`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    ManageRoles,
    Tuition,
    SalaryVisibility,
    /// Phone numbers of guardians and staff.
    ContactVisibility,
    CoverAnnouncements,
    /// Scan student cards at the entrance (027 FR-015). Gives no roster, contact or finance access.
    CardScanning,
}

impl Permission {
    pub const ALL: [Permission; 6] = [
        Permission::ManageRoles,
        Permission::Tuition,
        Permission::SalaryVisibility,
        Permission::ContactVisibility,
        Permission::CoverAnnouncements,
        Permission::CardScanning,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Permission::ManageRoles => "manage_roles",
            Permission::Tuition => "tuition",
            Permission::SalaryVisibility => "salary_visibility",
            Permission::ContactVisibility => "contact_visibility",
            Permission::CoverAnnouncements => "cover_announcements",
            Permission::CardScanning => "card_scanning",
        }
    }

    pub fn parse(s: &str) -> Option<Permission> {
        Permission::ALL.into_iter().find(|p| p.as_str() == s)
    }

    /// Whether the permission means anything for the role: the access policy denies the rest
    /// whatever is granted (`policy::can`), so the grant forms refuse them too (FR-017). Salary
    /// visibility and tuition are for the roles that can ever reach finance; phone numbers are not
    /// for students and guardians; cover announcements are for teachers; managing roles is for the
    /// office.
    pub fn applies_to(self, role: Role) -> bool {
        match self {
            Permission::ManageRoles => role.is_office(),
            Permission::Tuition | Permission::SalaryVisibility => role.is_finance_capable(),
            Permission::ContactVisibility => !matches!(role, Role::Student | Role::Guardian),
            Permission::CoverAnnouncements => role == Role::Teacher,
            // Staff only: students and guardians can never scan (027 FR-015).
            Permission::CardScanning => !matches!(role, Role::Student | Role::Guardian),
        }
    }

    pub fn message_key(self) -> &'static str {
        match self {
            Permission::ManageRoles => "permission-manage-roles",
            Permission::Tuition => "permission-tuition",
            Permission::SalaryVisibility => "permission-salary-visibility",
            Permission::ContactVisibility => "permission-contact-visibility",
            Permission::CoverAnnouncements => "permission-cover-announcements",
            Permission::CardScanning => "permission-card-scanning",
        }
    }
}

/// Grants created with the membership when a person is invited (data-model.md). Only the
/// director receives any. Salary visibility is never a default, for any role.
pub fn default_permissions(role: Role) -> &'static [Permission] {
    match role {
        Role::Director => &[
            Permission::ManageRoles,
            Permission::Tuition,
            Permission::ContactVisibility,
        ],
        Role::Administrator
        | Role::Teacher
        | Role::Student
        | Role::Guardian
        | Role::FinanceOfficer => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for r in Role::ALL {
            assert_eq!(Role::parse(r.as_str()), Some(r));
        }
        for p in Permission::ALL {
            assert_eq!(Permission::parse(p.as_str()), Some(p));
        }
        assert_eq!(Role::parse("operator"), None);
        assert_eq!(Permission::parse("guardian_contacts"), None);
    }

    #[test]
    fn a_permission_applies_only_to_the_roles_the_policy_can_ever_allow_it_for() {
        for role in Role::ALL {
            assert_eq!(
                Permission::ManageRoles.applies_to(role),
                role.is_office(),
                "{role:?}"
            );
            assert_eq!(
                Permission::Tuition.applies_to(role),
                role.is_finance_capable(),
                "{role:?}"
            );
            assert_eq!(
                Permission::SalaryVisibility.applies_to(role),
                role.is_finance_capable(),
                "{role:?}"
            );
            assert_eq!(
                Permission::CoverAnnouncements.applies_to(role),
                role == Role::Teacher,
                "{role:?}"
            );
        }
        assert!(Permission::ContactVisibility.applies_to(Role::Teacher));
        assert!(!Permission::ContactVisibility.applies_to(Role::Guardian));
        assert!(!Permission::ContactVisibility.applies_to(Role::Student));
        for role in Role::ALL {
            assert_eq!(
                Permission::CardScanning.applies_to(role),
                !matches!(role, Role::Student | Role::Guardian),
                "{role:?}"
            );
        }
    }

    #[test]
    fn director_defaults() {
        assert_eq!(
            default_permissions(Role::Director),
            &[
                Permission::ManageRoles,
                Permission::Tuition,
                Permission::ContactVisibility
            ]
        );
    }

    #[test]
    fn salary_is_never_a_default() {
        for r in Role::ALL {
            assert!(
                !default_permissions(r).contains(&Permission::SalaryVisibility),
                "{r:?}"
            );
        }
    }

    #[test]
    fn only_director_has_defaults() {
        for r in Role::ALL {
            assert_eq!(
                default_permissions(r).is_empty(),
                r != Role::Director,
                "{r:?}"
            );
        }
    }
}
