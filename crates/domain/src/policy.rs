//! The access policy: `can(actor, action, resource)` (research R7).
//!
//! Defence in depth: row-level security isolates schools in the database; this module decides
//! inside a school. It is pure and deterministic. Facts that come from the database (the active
//! membership, its active grants, the operator's active support grant) are resolved by the caller
//! on every request and passed in the [`Actor`]; ended or expired rows are simply absent.
//!
//! Relationship-scoped actions (guardian to child, teacher to group, ...) cannot be decided
//! without data owned by features 002-004. `can` returns [`Decision::Defer`] for them with the
//! check to run; [`can_with`] runs it against a [`RelationshipProvider`]. Until a feature
//! implements the provider, [`DenyAll`] denies every relationship.

use chrono::NaiveDate;
use uuid::Uuid;

use crate::roles::{Permission, Role};

/// An active membership of a signed-in account in one school, with its active grants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub school_id: Uuid,
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub role: Role,
    /// Permission grants that are active now (not revoked, not past `ends_at`).
    pub grants: Vec<Permission>,
}

impl Member {
    pub fn has(&self, p: Permission) -> bool {
        self.grants.contains(&p)
    }
}

/// A platform operator. Has no standing access to school records (constitution II).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operator {
    /// The school for which this operator holds a support grant active now, if any.
    pub support_grant_school: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Actor {
    Member(Member),
    Operator(Operator),
}

/// What is being acted on. Every school resource names its school.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    /// The operator console (no school).
    Platform,
    /// A school as a whole (its settings, people, homes, audit).
    School(Uuid),
    Student { school_id: Uuid, student_id: Uuid },
    Group { school_id: Uuid, group_id: Uuid },
}

impl Resource {
    pub fn school_id(&self) -> Option<Uuid> {
        match *self {
            Resource::Platform => None,
            Resource::School(s) | Resource::Student { school_id: s, .. } | Resource::Group { school_id: s, .. } => Some(s),
        }
    }
}

/// 001's actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    // Homes (resource: School). The home of a role needs that active role.
    ViewHome(Role),
    // Family and student homes (resource: Student).
    ViewChild,
    ViewChildCharges,
    ViewOwnRecord,
    // Staff reach (resource: Group / Student).
    ViewRoster,
    ViewStudent,
    // School administration (resource: School). Director, or administrator, with `manage_roles`.
    ViewPeople,
    ManagePeople,
    ManageInvitations,
    ManageSettings,
    ManageCampuses,
    ManageMemberships,
    EndSessions,
    ManageGrants,
    ViewAudit,
    ManageSupportGrants,
    // Sensitive areas (resource: School).
    ViewFinanceHome,
    ViewTuition,
    ViewSalary,
    ViewContacts,
    AnnounceCover,
    // Operator console.
    ViewOpsConsole,
    ViewSchoolMetadata,
}

impl Action {
    fn is_admin(self) -> bool {
        use Action::*;
        matches!(
            self,
            ViewPeople | ManagePeople | ManageInvitations | ManageSettings | ManageCampuses
                | ManageMemberships | EndSessions | ManageGrants | ViewAudit | ManageSupportGrants
        )
    }

    /// Reads an operator may perform under an active support grant. Never writes, never
    /// grants, never salary, tuition or phone numbers.
    fn operator_read_under_grant(self) -> bool {
        use Action::*;
        matches!(self, ViewPeople | ViewAudit | ViewStudent | ViewRoster)
    }
}

/// A relationship fact to confirm before allowing (implemented by features 002-004).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipCheck {
    GuardianCanViewChild { person_id: Uuid, student_id: Uuid },
    GuardianCanSeeCharges { person_id: Uuid, student_id: Uuid },
    StudentOwnsRecord { person_id: Uuid, student_id: Uuid },
    TeacherReachesGroup { person_id: Uuid, group_id: Uuid },
    TeacherReachesStudent { person_id: Uuid, student_id: Uuid },
}

impl RelationshipCheck {
    pub async fn evaluate<P: RelationshipProvider>(self, p: &P, on: NaiveDate) -> bool {
        match self {
            Self::GuardianCanViewChild { person_id, student_id } => {
                p.guardian_can_view_child(person_id, student_id, on).await
            }
            Self::GuardianCanSeeCharges { person_id, student_id } => {
                p.guardian_can_see_charges(person_id, student_id, on).await
            }
            Self::StudentOwnsRecord { person_id, student_id } => {
                p.student_owns_record(person_id, student_id).await
            }
            Self::TeacherReachesGroup { person_id, group_id } => {
                p.teacher_reaches_group(person_id, group_id, on).await
            }
            Self::TeacherReachesStudent { person_id, student_id } => {
                p.teacher_reaches_student(person_id, student_id, on).await
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DenyReason {
    /// The resource belongs to another school than the actor's membership.
    OtherSchool,
    /// The active role does not allow this action.
    RoleNotAllowed,
    /// A required permission grant is missing.
    MissingGrant(Permission),
    /// A relationship that must be verified does not hold.
    NoRelationship,
    /// An operator has no active support grant for this school.
    NoSupportGrant,
    /// The action does not apply to this kind of resource.
    WrongResource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(DenyReason),
    /// Allowed only if the relationship holds; ask a [`RelationshipProvider`].
    Defer(RelationshipCheck),
}

impl Decision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Decision::Allow)
    }
}

/// Relationship facts owned by features 002 (guardians, students), 003 (teaching assignments)
/// and 004 (cover). Every method denies by default, so nothing is reachable until a feature
/// implements it. `on` is the date the check applies to; date ranges are half-open
/// `[starts_on, ends_on)`. Ids are those of persons and records of one school: the
/// implementation runs inside that school's request context.
///
/// Listing queries (`guardian_children`, `guardians_of`, `payers_of`) belong to the db layer.
#[allow(async_fn_in_trait, unused_variables)]
pub trait RelationshipProvider {
    /// Guardian to child: the guardian is linked to the student on `on`.
    async fn guardian_can_view_child(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Whether that guardian is a payer who can see the student's charges.
    async fn guardian_can_see_charges(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Whether that guardian receives the student's attendance.
    async fn guardian_receives_attendance(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Student to own record.
    async fn student_owns_record(&self, person_id: Uuid, student_id: Uuid) -> bool {
        false
    }
    /// Teacher to group: a current teaching or cover assignment.
    async fn teacher_reaches_group(&self, person_id: Uuid, group_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Teacher to student: the student is in a group the teacher reaches.
    async fn teacher_reaches_student(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        false
    }
    /// Whether the person coordinates cover on `on`.
    async fn is_cover_coordinator(&self, person_id: Uuid, on: NaiveDate) -> bool {
        false
    }
}

/// The provider used until features 002-004 exist: denies every relationship.
#[derive(Clone, Copy, Debug, Default)]
pub struct DenyAll;

impl RelationshipProvider for DenyAll {}

/// Decide whether `actor` may perform `action` on `resource`. Pure; see the module docs.
pub fn can(actor: &Actor, action: Action, resource: &Resource) -> Decision {
    match actor {
        Actor::Operator(op) => can_operator(op, action, resource),
        Actor::Member(m) => can_member(m, action, resource),
    }
}

/// [`can`], then resolve a [`Decision::Defer`] against the provider.
pub async fn can_with<P: RelationshipProvider>(
    actor: &Actor,
    action: Action,
    resource: &Resource,
    provider: &P,
    on: NaiveDate,
) -> Decision {
    match can(actor, action, resource) {
        Decision::Defer(check) => {
            if check.evaluate(provider, on).await {
                Decision::Allow
            } else {
                Decision::Deny(DenyReason::NoRelationship)
            }
        }
        other => other,
    }
}

fn can_operator(op: &Operator, action: Action, resource: &Resource) -> Decision {
    use Action::*;
    match (action, resource) {
        // Setup, subscription and service status only: no records.
        (ViewOpsConsole, Resource::Platform) => Decision::Allow,
        (ViewSchoolMetadata, Resource::School(_)) => Decision::Allow,
        (ViewOpsConsole, _) | (ViewSchoolMetadata, _) => Decision::Deny(DenyReason::WrongResource),
        (a, r) => match r.school_id() {
            Some(school) if op.support_grant_school == Some(school) && a.operator_read_under_grant() => Decision::Allow,
            Some(school) if op.support_grant_school == Some(school) => Decision::Deny(DenyReason::RoleNotAllowed),
            _ => Decision::Deny(DenyReason::NoSupportGrant),
        },
    }
}

fn can_member(m: &Member, action: Action, resource: &Resource) -> Decision {
    use Action::*;
    use Decision::{Allow, Deny};
    let Some(school) = resource.school_id() else {
        return Deny(DenyReason::WrongResource); // console actions are for operators
    };
    if school != m.school_id {
        return Deny(DenyReason::OtherSchool);
    }
    let role = m.role;
    let need = |p: Permission| if m.has(p) { Allow } else { Deny(DenyReason::MissingGrant(p)) };
    let role_only = |ok: bool| if ok { Allow } else { Deny(DenyReason::RoleNotAllowed) };
    let wrong = Deny(DenyReason::WrongResource);

    match (action, resource) {
        (ViewHome(r), Resource::School(_)) => role_only(role == r),

        (a, Resource::School(_)) if a.is_admin() => {
            if !role.is_office() {
                Deny(DenyReason::RoleNotAllowed)
            } else {
                need(Permission::ManageRoles)
            }
        }

        (ViewFinanceHome, Resource::School(_)) => role_only(role == Role::FinanceOfficer),
        (ViewTuition, Resource::School(_)) => {
            if role.is_finance_capable() { need(Permission::Tuition) } else { Deny(DenyReason::RoleNotAllowed) }
        }
        (ViewSalary, Resource::School(_)) => {
            if role.is_finance_capable() { need(Permission::SalaryVisibility) } else { Deny(DenyReason::RoleNotAllowed) }
        }
        (ViewContacts, Resource::School(_)) => {
            if matches!(role, Role::Student | Role::Guardian) {
                Deny(DenyReason::RoleNotAllowed)
            } else {
                need(Permission::ContactVisibility)
            }
        }
        (AnnounceCover, Resource::School(_)) => {
            if role == Role::Teacher { need(Permission::CoverAnnouncements) } else { Deny(DenyReason::RoleNotAllowed) }
        }

        (ViewChild, Resource::Student { student_id, .. }) => match role {
            Role::Guardian => Decision::Defer(RelationshipCheck::GuardianCanViewChild { person_id: m.person_id, student_id: *student_id }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewChildCharges, Resource::Student { student_id, .. }) => match role {
            Role::Guardian => Decision::Defer(RelationshipCheck::GuardianCanSeeCharges { person_id: m.person_id, student_id: *student_id }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewOwnRecord, Resource::Student { student_id, .. }) => match role {
            Role::Student => Decision::Defer(RelationshipCheck::StudentOwnsRecord { person_id: m.person_id, student_id: *student_id }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewStudent, Resource::Student { student_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherReachesStudent { person_id: m.person_id, student_id: *student_id }),
            Role::Student => Decision::Defer(RelationshipCheck::StudentOwnsRecord { person_id: m.person_id, student_id: *student_id }),
            // Guardians reach a child only through ViewChild; finance has no student records.
            Role::Guardian | Role::FinanceOfficer => Deny(DenyReason::RoleNotAllowed),
        },
        (ViewRoster, Resource::Group { group_id, .. }) => match role {
            Role::Director | Role::Administrator => Allow,
            Role::Teacher => Decision::Defer(RelationshipCheck::TeacherReachesGroup { person_id: m.person_id, group_id: *group_id }),
            _ => Deny(DenyReason::RoleNotAllowed),
        },

        // Console actions and mismatched resource kinds.
        _ => wrong,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = pin!(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    const SCHOOL_A: Uuid = Uuid::from_u128(0xa);
    const SCHOOL_B: Uuid = Uuid::from_u128(0xb);
    const PERSON: Uuid = Uuid::from_u128(1);
    const CHILD: Uuid = Uuid::from_u128(100);
    const GROUP: Uuid = Uuid::from_u128(200);

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
    }

    fn member(role: Role, grants: &[Permission]) -> Actor {
        Actor::Member(Member {
            school_id: SCHOOL_A,
            membership_id: Uuid::from_u128(7),
            person_id: PERSON,
            role,
            grants: grants.to_vec(),
        })
    }

    fn with_defaults(role: Role) -> Actor {
        member(role, crate::roles::default_permissions(role))
    }

    fn school() -> Resource {
        Resource::School(SCHOOL_A)
    }

    fn allowed(a: &Actor, act: Action, r: Resource) -> bool {
        block_on(can_with(a, act, &r, &DenyAll, today())).is_allowed()
    }

    const ADMIN_ACTIONS: [Action; 10] = [
        Action::ViewPeople,
        Action::ManagePeople,
        Action::ManageInvitations,
        Action::ManageSettings,
        Action::ManageCampuses,
        Action::ManageMemberships,
        Action::EndSessions,
        Action::ManageGrants,
        Action::ViewAudit,
        Action::ManageSupportGrants,
    ];

    #[test]
    fn each_role_reaches_only_its_own_home() {
        for r in Role::ALL {
            let a = with_defaults(r);
            for other in Role::ALL {
                assert_eq!(allowed(&a, Action::ViewHome(other), school()), r == other, "{r:?} -> {other:?}");
            }
        }
    }

    #[test]
    fn director_administers_by_default() {
        let a = with_defaults(Role::Director);
        for act in ADMIN_ACTIONS {
            assert!(allowed(&a, act, school()), "{act:?}");
        }
    }

    #[test]
    fn administrator_needs_manage_roles_to_administer() {
        let plain = with_defaults(Role::Administrator);
        let delegated = member(Role::Administrator, &[Permission::ManageRoles]);
        for act in ADMIN_ACTIONS {
            assert_eq!(can(&plain, act, &school()), Decision::Deny(DenyReason::MissingGrant(Permission::ManageRoles)));
            assert!(allowed(&delegated, act, school()));
        }
    }

    #[test]
    fn teacher_never_reaches_finance_or_settings_even_with_grants() {
        let teacher = member(Role::Teacher, &Permission::ALL);
        for act in ADMIN_ACTIONS {
            assert!(!allowed(&teacher, act, school()), "{act:?}");
        }
        for act in [Action::ViewFinanceHome, Action::ViewTuition, Action::ViewSalary] {
            assert!(!allowed(&teacher, act, school()), "{act:?}");
        }
        assert!(!allowed(&with_defaults(Role::Teacher), Action::ManageSettings, school()));
    }

    #[test]
    fn students_and_guardians_have_no_admin_or_finance_even_with_grants() {
        for r in [Role::Student, Role::Guardian] {
            let a = member(r, &Permission::ALL);
            for act in ADMIN_ACTIONS {
                assert!(!allowed(&a, act, school()));
            }
            for act in [Action::ViewTuition, Action::ViewSalary, Action::ViewContacts, Action::ViewFinanceHome] {
                assert!(!allowed(&a, act, school()), "{r:?} {act:?}");
            }
        }
    }

    #[test]
    fn salary_never_by_default_even_for_directors() {
        let director = with_defaults(Role::Director);
        assert_eq!(can(&director, Action::ViewSalary, &school()), Decision::Deny(DenyReason::MissingGrant(Permission::SalaryVisibility)));
        for r in Role::ALL {
            assert!(!allowed(&with_defaults(r), Action::ViewSalary, school()), "{r:?}");
        }
        let granted = member(Role::Director, &[Permission::SalaryVisibility]);
        assert!(allowed(&granted, Action::ViewSalary, school()));
    }

    #[test]
    fn tuition_without_salary_for_administrator() {
        let a = member(Role::Administrator, &[Permission::Tuition]);
        assert!(allowed(&a, Action::ViewTuition, school()));
        assert!(!allowed(&a, Action::ViewSalary, school()));
        assert!(!allowed(&a, Action::ViewContacts, school()));
    }

    #[test]
    fn finance_officer_needs_each_grant() {
        let plain = with_defaults(Role::FinanceOfficer);
        assert!(allowed(&plain, Action::ViewFinanceHome, school()));
        assert!(!allowed(&plain, Action::ViewTuition, school()));
        assert!(!allowed(&plain, Action::ViewSalary, school()));
        assert!(!allowed(&plain, Action::ManageSettings, school()));
        let granted = member(Role::FinanceOfficer, &[Permission::Tuition, Permission::SalaryVisibility]);
        assert!(allowed(&granted, Action::ViewTuition, school()));
        assert!(allowed(&granted, Action::ViewSalary, school()));
    }

    #[test]
    fn contact_numbers_and_cover_announcements_need_grants() {
        assert!(!allowed(&with_defaults(Role::Administrator), Action::ViewContacts, school()));
        assert!(!allowed(&with_defaults(Role::Teacher), Action::ViewContacts, school()));
        assert!(allowed(&with_defaults(Role::Director), Action::ViewContacts, school()));
        assert!(allowed(&member(Role::Teacher, &[Permission::ContactVisibility]), Action::ViewContacts, school()));
        assert!(!allowed(&with_defaults(Role::Teacher), Action::AnnounceCover, school()));
        assert!(allowed(&member(Role::Teacher, &[Permission::CoverAnnouncements]), Action::AnnounceCover, school()));
    }

    #[test]
    fn other_school_is_denied_for_every_action() {
        let a = with_defaults(Role::Director);
        let other = Resource::School(SCHOOL_B);
        for act in ADMIN_ACTIONS {
            assert_eq!(can(&a, act, &other), Decision::Deny(DenyReason::OtherSchool));
        }
        assert_eq!(can(&a, Action::ViewHome(Role::Director), &other), Decision::Deny(DenyReason::OtherSchool));
        let student = Resource::Student { school_id: SCHOOL_B, student_id: CHILD };
        assert_eq!(can(&a, Action::ViewStudent, &student), Decision::Deny(DenyReason::OtherSchool));
    }

    #[test]
    fn operator_reaches_nothing_without_support_grant() {
        let op = Actor::Operator(Operator { support_grant_school: None });
        for act in ADMIN_ACTIONS {
            assert_eq!(can(&op, act, &school()), Decision::Deny(DenyReason::NoSupportGrant));
        }
        for r in Role::ALL {
            assert!(!allowed(&op, Action::ViewHome(r), school()));
        }
        let student = Resource::Student { school_id: SCHOOL_A, student_id: CHILD };
        assert!(!allowed(&op, Action::ViewStudent, student));
        let group = Resource::Group { school_id: SCHOOL_A, group_id: GROUP };
        assert!(!allowed(&op, Action::ViewRoster, group));
        // Console and school metadata only.
        assert!(allowed(&op, Action::ViewOpsConsole, Resource::Platform));
        assert!(allowed(&op, Action::ViewSchoolMetadata, school()));
    }

    #[test]
    fn operator_with_support_grant_reads_only_that_school() {
        let op = Actor::Operator(Operator { support_grant_school: Some(SCHOOL_A) });
        let student = Resource::Student { school_id: SCHOOL_A, student_id: CHILD };
        assert!(allowed(&op, Action::ViewStudent, student));
        assert!(allowed(&op, Action::ViewPeople, school()));
        // Never writes, grants, salary, tuition or phone numbers.
        for act in [
            Action::ManageSettings,
            Action::ManageGrants,
            Action::ManageSupportGrants,
            Action::ManageMemberships,
            Action::ViewSalary,
            Action::ViewTuition,
            Action::ViewContacts,
        ] {
            assert!(!allowed(&op, act, school()), "{act:?}");
        }
        // Another school stays closed.
        assert!(!allowed(&op, Action::ViewPeople, Resource::School(SCHOOL_B)));
    }

    #[test]
    fn members_cannot_use_the_operator_console() {
        let a = with_defaults(Role::Director);
        assert!(!allowed(&a, Action::ViewOpsConsole, Resource::Platform));
    }

    #[test]
    fn relationships_deny_by_default() {
        let student = Resource::Student { school_id: SCHOOL_A, student_id: CHILD };
        let group = Resource::Group { school_id: SCHOOL_A, group_id: GROUP };
        let guardian = with_defaults(Role::Guardian);
        let teacher = with_defaults(Role::Teacher);
        let pupil = with_defaults(Role::Student);
        assert!(matches!(can(&guardian, Action::ViewChild, &student), Decision::Defer(_)));
        assert!(!allowed(&guardian, Action::ViewChild, student));
        assert!(!allowed(&guardian, Action::ViewChildCharges, student));
        assert!(!allowed(&pupil, Action::ViewOwnRecord, student));
        assert!(!allowed(&teacher, Action::ViewRoster, group));
        assert!(!allowed(&teacher, Action::ViewStudent, student));
    }

    struct Linked;
    impl RelationshipProvider for Linked {
        async fn guardian_can_view_child(&self, p: Uuid, s: Uuid, _on: NaiveDate) -> bool {
            p == PERSON && s == CHILD
        }
        async fn student_owns_record(&self, p: Uuid, s: Uuid) -> bool {
            p == PERSON && s == CHILD
        }
        async fn teacher_reaches_group(&self, p: Uuid, g: Uuid, _on: NaiveDate) -> bool {
            p == PERSON && g == GROUP
        }
    }

    #[test]
    fn verified_relationships_allow_exactly_that_link() {
        let child = Resource::Student { school_id: SCHOOL_A, student_id: CHILD };
        let sibling = Resource::Student { school_id: SCHOOL_A, student_id: Uuid::from_u128(101) };
        let guardian = with_defaults(Role::Guardian);
        assert!(block_on(can_with(&guardian, Action::ViewChild, &child, &Linked, today())).is_allowed());
        assert_eq!(
            block_on(can_with(&guardian, Action::ViewChild, &sibling, &Linked, today())),
            Decision::Deny(DenyReason::NoRelationship)
        );
        // Seeing the child does not imply seeing charges.
        assert!(!block_on(can_with(&guardian, Action::ViewChildCharges, &child, &Linked, today())).is_allowed());
        // The teacher-who-is-a-parent: the guardian link grants nothing in the teacher context.
        let teacher = with_defaults(Role::Teacher);
        assert!(!block_on(can_with(&teacher, Action::ViewChild, &child, &Linked, today())).is_allowed());
        assert!(!block_on(can_with(&teacher, Action::ViewStudent, &child, &Linked, today())).is_allowed());
        let group = Resource::Group { school_id: SCHOOL_A, group_id: GROUP };
        assert!(block_on(can_with(&teacher, Action::ViewRoster, &group, &Linked, today())).is_allowed());
        // A guardian cannot use ViewStudent or ViewRoster.
        assert!(!block_on(can_with(&guardian, Action::ViewStudent, &child, &Linked, today())).is_allowed());
        assert!(!block_on(can_with(&guardian, Action::ViewRoster, &group, &Linked, today())).is_allowed());
        let pupil = with_defaults(Role::Student);
        assert!(block_on(can_with(&pupil, Action::ViewOwnRecord, &child, &Linked, today())).is_allowed());
    }

    #[test]
    fn office_reaches_students_and_groups_without_provider() {
        let student = Resource::Student { school_id: SCHOOL_A, student_id: CHILD };
        let group = Resource::Group { school_id: SCHOOL_A, group_id: GROUP };
        for r in [Role::Director, Role::Administrator] {
            let a = with_defaults(r);
            assert!(allowed(&a, Action::ViewStudent, student));
            assert!(allowed(&a, Action::ViewRoster, group));
        }
        let fin = with_defaults(Role::FinanceOfficer);
        assert!(!allowed(&fin, Action::ViewStudent, student));
        assert!(!allowed(&fin, Action::ViewRoster, group));
    }

    #[test]
    fn mismatched_resource_is_denied() {
        let a = with_defaults(Role::Director);
        assert_eq!(can(&a, Action::ViewStudent, &school()), Decision::Deny(DenyReason::WrongResource));
        assert_eq!(can(&a, Action::ManageSettings, &Resource::Platform), Decision::Deny(DenyReason::WrongResource));
    }
}
