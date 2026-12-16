//! The policy matrix of feature 004 (T014; constitution III; research R7, R10): every 004 action against
//! every role, with and without the relationship that the action needs. The cover coordinator holds a
//! teacher membership and gets the cover desk and nothing else; the director is the backup; a guardian, a
//! student and a teacher who is also a parent see only what their own role and link allow.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use chrono::NaiveDate;
use domain::{
    Action, Actor, Decision, DenyReason, Member, Operator, Permission, RelationshipCheck,
    RelationshipProvider, Resource, Role, can, can_with,
};
use uuid::Uuid;

const SCHOOL: Uuid = Uuid::from_u128(0xA);
const OTHER_SCHOOL: Uuid = Uuid::from_u128(0xB);
const ME: Uuid = Uuid::from_u128(0x10);
const MEMBERSHIP: Uuid = Uuid::from_u128(0x11);
const SESSION: Uuid = Uuid::from_u128(0x20);
const CHILD: Uuid = Uuid::from_u128(0x30);

fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
}

fn actor(role: Role, grants: &[Permission]) -> Actor {
    Actor::Member(Member {
        school_id: SCHOOL,
        membership_id: MEMBERSHIP,
        person_id: ME,
        role,
        grants: grants.to_vec(),
    })
}

/// A provider whose every relationship is one switch.
#[derive(Clone, Copy, Default)]
struct Facts {
    writer: bool,
    reader: bool,
    coordinator: bool,
    excuse_role: bool,
    teacher_reaches: bool,
    guardian_linked: bool,
    student_owns: bool,
}

impl Facts {
    const ALL: Facts = Facts {
        writer: true,
        reader: true,
        coordinator: true,
        excuse_role: true,
        teacher_reaches: true,
        guardian_linked: true,
        student_owns: true,
    };
}

impl RelationshipProvider for Facts {
    async fn guardian_can_view_child(&self, _: Uuid, _: Uuid, _: NaiveDate) -> bool {
        self.guardian_linked
    }
    async fn student_owns_record(&self, _: Uuid, _: Uuid) -> bool {
        self.student_owns
    }
    async fn teacher_reaches_student(&self, _: Uuid, _: Uuid, _: NaiveDate) -> bool {
        self.teacher_reaches
    }
    async fn is_cover_coordinator(&self, membership_id: Uuid, _: NaiveDate) -> bool {
        self.coordinator && membership_id == MEMBERSHIP
    }
    async fn can_write_register(
        &self,
        membership_id: Uuid,
        session_id: Uuid,
        _: NaiveDate,
    ) -> bool {
        self.writer && membership_id == MEMBERSHIP && session_id == SESSION
    }
    async fn can_read_register(&self, membership_id: Uuid, session_id: Uuid, _: NaiveDate) -> bool {
        (self.reader || self.writer) && membership_id == MEMBERSHIP && session_id == SESSION
    }
    async fn can_convert_to_excused(
        &self,
        membership_id: Uuid,
        role: Role,
        session_id: Uuid,
        _: NaiveDate,
    ) -> bool {
        // A teacher must also be a writer of the register; an administrator needs only the setting.
        self.excuse_role
            && membership_id == MEMBERSHIP
            && session_id == SESSION
            && (role != Role::Teacher || self.writer)
    }
}

fn school() -> Resource {
    Resource::School(SCHOOL)
}

fn session() -> Resource {
    Resource::Session {
        school_id: SCHOOL,
        session_id: SESSION,
    }
}

fn child() -> Resource {
    Resource::Student {
        school_id: SCHOOL,
        student_id: CHILD,
    }
}

/// The access an action gives a role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    /// Always, with no relationship.
    Always,
    /// Only when the relationship the policy asks for holds.
    Related,
    /// Never.
    Never,
}
use Cell::{Always as A, Never as N, Related as R};

/// Director, administrator, teacher, student, guardian, finance officer.
const ROLES: [Role; 6] = [
    Role::Director,
    Role::Administrator,
    Role::Teacher,
    Role::Student,
    Role::Guardian,
    Role::FinanceOfficer,
];

fn matrix() -> Vec<(Action, Resource, [Cell; 6])> {
    vec![
        // The register of a session.
        (Action::OpenRoster, session(), [A, A, R, N, N, N]),
        (Action::WriteRegister, session(), [A, A, R, N, N, N]),
        (Action::CorrectMark, session(), [A, A, R, N, N, N]),
        (Action::ConvertToExcused, session(), [A, R, R, N, N, N]),
        (Action::SubmitLate, session(), [A, A, N, N, N, N]),
        (Action::ReleaseRegister, session(), [A, A, N, N, N, N]),
        (Action::RemindTeacher, session(), [A, A, N, N, N, N]),
        // Absence and cover.
        (Action::ReportAbsence, school(), [A, A, A, N, N, N]),
        (Action::ConfirmAbsence, school(), [A, A, R, N, N, N]),
        (Action::CoverDesk, school(), [A, A, R, N, N, N]),
        (Action::DecideCover, school(), [A, A, R, N, N, N]),
        (Action::AmendAbsence, school(), [A, A, N, N, N, N]),
        (
            Action::ManageAttendanceSettings,
            school(),
            [A, A, N, N, N, N],
        ),
        // A child's attendance.
        (Action::ViewChildAttendance, child(), [A, A, R, R, R, N]),
    ]
}

/// What `can_with` says for `role` with the given facts.
fn decide(role: Role, action: Action, resource: Resource, facts: Facts) -> Decision {
    block_on(can_with(
        &actor(role, &Permission::ALL),
        action,
        &resource,
        &facts,
        today(),
    ))
}

#[test]
fn attendance_every_004_action_follows_the_matrix_for_every_role() {
    for (action, resource, cells) in matrix() {
        for (role, cell) in ROLES.into_iter().zip(cells) {
            let none = decide(role, action, resource, Facts::default());
            let all = decide(role, action, resource, Facts::ALL);
            match cell {
                Cell::Always => {
                    assert_eq!(
                        none,
                        Decision::Allow,
                        "{action:?} for {role:?} without a relationship"
                    );
                    assert_eq!(all, Decision::Allow, "{action:?} for {role:?}");
                }
                Cell::Related => {
                    assert!(
                        !none.is_allowed(),
                        "{action:?} for {role:?} must need a relationship, got {none:?}"
                    );
                    assert_eq!(
                        none,
                        Decision::Deny(DenyReason::NoRelationship),
                        "{action:?} for {role:?}"
                    );
                    assert_eq!(
                        all,
                        Decision::Allow,
                        "{action:?} for {role:?} with the relationship"
                    );
                }
                Cell::Never => {
                    assert!(!none.is_allowed(), "{action:?} for {role:?}: {none:?}");
                    assert!(
                        !all.is_allowed(),
                        "{action:?} for {role:?} must never be allowed, even with every relationship: {all:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn attendance_the_matrix_has_a_row_for_every_004_action() {
    let listed: Vec<Action> = matrix().into_iter().map(|(a, _, _)| a).collect();
    // StartContactAttempt depends on a permission rather than a relationship: its own test below.
    let all_004 = [
        Action::OpenRoster,
        Action::WriteRegister,
        Action::CorrectMark,
        Action::ConvertToExcused,
        Action::SubmitLate,
        Action::ReleaseRegister,
        Action::RemindTeacher,
        Action::ReportAbsence,
        Action::ConfirmAbsence,
        Action::AmendAbsence,
        Action::CoverDesk,
        Action::DecideCover,
        Action::ViewChildAttendance,
        Action::StartContactAttempt,
        Action::ManageAttendanceSettings,
    ];
    for action in all_004 {
        assert!(
            listed.contains(&action) || action == Action::StartContactAttempt,
            "{action:?} has no row in the matrix"
        );
    }
    assert_eq!(listed.len(), all_004.len() - 1);
}

#[test]
fn attendance_the_cover_coordinator_gets_the_cover_desk_and_nothing_else() {
    // A teacher-role membership designated coordinator.
    let facts = Facts {
        coordinator: true,
        ..Facts::default()
    };
    for action in [
        Action::CoverDesk,
        Action::ConfirmAbsence,
        Action::DecideCover,
    ] {
        assert_eq!(
            decide(Role::Teacher, action, school(), facts),
            Decision::Allow,
            "{action:?}"
        );
    }
    // Nothing else opens: not the register of a session she does not teach, not the settings, not an
    // amendment, not a release, not a child's attendance.
    for (action, resource) in [
        (Action::OpenRoster, session()),
        (Action::WriteRegister, session()),
        (Action::CorrectMark, session()),
        (Action::ConvertToExcused, session()),
        (Action::SubmitLate, session()),
        (Action::ReleaseRegister, session()),
        (Action::RemindTeacher, session()),
        (Action::AmendAbsence, school()),
        (Action::ManageAttendanceSettings, school()),
        (Action::ViewChildAttendance, child()),
        (Action::StartContactAttempt, child()),
        (Action::ViewPeople, school()),
        (Action::ManageTimetable, school()),
        (Action::ViewSalary, school()),
    ] {
        assert!(
            !decide(Role::Teacher, action, resource, facts).is_allowed(),
            "the coordinator must not get {action:?}"
        );
    }
    // Another teacher, and a coordinator whose designation ended, get no desk.
    for action in [
        Action::CoverDesk,
        Action::ConfirmAbsence,
        Action::DecideCover,
    ] {
        assert_eq!(
            decide(Role::Teacher, action, school(), Facts::default()),
            Decision::Deny(DenyReason::NoRelationship),
            "{action:?}"
        );
    }
}

#[test]
fn attendance_the_designation_belongs_to_the_membership_not_to_the_person() {
    // The coordinator's other membership (as a guardian, the same person) does not carry it.
    let facts = Facts {
        coordinator: true,
        ..Facts::default()
    };
    for role in [Role::Guardian, Role::Student, Role::FinanceOfficer] {
        assert!(
            !decide(role, Action::CoverDesk, school(), facts).is_allowed(),
            "{role:?}"
        );
    }
    // The check names the membership.
    assert_eq!(
        can(&actor(Role::Teacher, &[]), Action::CoverDesk, &school()),
        Decision::Defer(RelationshipCheck::CoverCoordinator {
            membership_id: MEMBERSHIP
        })
    );
}

#[test]
fn attendance_the_director_and_the_administrator_are_the_backup_of_the_cover_desk_without_any_designation()
 {
    for role in [Role::Director, Role::Administrator] {
        for action in [
            Action::CoverDesk,
            Action::ConfirmAbsence,
            Action::DecideCover,
        ] {
            assert_eq!(
                can(&actor(role, &[]), action, &school()),
                Decision::Allow,
                "{role:?} {action:?}"
            );
        }
    }
}

#[test]
fn attendance_a_teacher_with_an_assignment_reads_a_register_but_does_not_write_it() {
    let reader_only = Facts {
        reader: true,
        ..Facts::default()
    };
    assert_eq!(
        decide(Role::Teacher, Action::OpenRoster, session(), reader_only),
        Decision::Allow
    );
    for action in [
        Action::WriteRegister,
        Action::CorrectMark,
        Action::ConvertToExcused,
    ] {
        assert_eq!(
            decide(Role::Teacher, action, session(), reader_only),
            Decision::Deny(DenyReason::NoRelationship),
            "{action:?}"
        );
    }
    // The teacher of record (or the substitute who submitted it) writes and, being a writer, reads.
    let writer = Facts {
        writer: true,
        ..Facts::default()
    };
    for action in [
        Action::OpenRoster,
        Action::WriteRegister,
        Action::CorrectMark,
    ] {
        assert_eq!(
            decide(Role::Teacher, action, session(), writer),
            Decision::Allow,
            "{action:?}"
        );
    }
    // Teacher of record but the role is not in `excuse_conversion_roles`: no conversion.
    assert_eq!(
        decide(Role::Teacher, Action::ConvertToExcused, session(), writer),
        Decision::Deny(DenyReason::NoRelationship)
    );
    let may_convert = Facts {
        writer: true,
        excuse_role: true,
        ..Facts::default()
    };
    assert_eq!(
        decide(
            Role::Teacher,
            Action::ConvertToExcused,
            session(),
            may_convert
        ),
        Decision::Allow
    );
    // The setting alone is not enough for a teacher who does not hold the register.
    let setting_only = Facts {
        excuse_role: true,
        ..Facts::default()
    };
    assert_eq!(
        decide(
            Role::Teacher,
            Action::ConvertToExcused,
            session(),
            setting_only
        ),
        Decision::Deny(DenyReason::NoRelationship)
    );
}

#[test]
fn attendance_the_excuse_conversion_follows_the_setting_for_the_administrator_and_always_allows_the_director()
 {
    assert_eq!(
        decide(
            Role::Director,
            Action::ConvertToExcused,
            session(),
            Facts::default()
        ),
        Decision::Allow,
        "FR-025"
    );
    assert_eq!(
        decide(
            Role::Administrator,
            Action::ConvertToExcused,
            session(),
            Facts::default()
        ),
        Decision::Deny(DenyReason::NoRelationship)
    );
    let listed = Facts {
        excuse_role: true,
        ..Facts::default()
    };
    assert_eq!(
        decide(
            Role::Administrator,
            Action::ConvertToExcused,
            session(),
            listed
        ),
        Decision::Allow
    );
}

#[test]
fn attendance_a_teacher_who_is_also_a_parent_sees_a_child_only_through_the_role_that_reaches_it() {
    // In the teacher context the child is in reach only through a teaching assignment or cover, never
    // through the family link: Amina cannot read her own daughter's attendance as a teacher.
    let family_only = Facts {
        guardian_linked: true,
        ..Facts::default()
    };
    assert_eq!(
        decide(
            Role::Teacher,
            Action::ViewChildAttendance,
            child(),
            family_only
        ),
        Decision::Deny(DenyReason::NoRelationship)
    );
    // In the guardian context she sees her child through the link, and only that child.
    assert_eq!(
        decide(
            Role::Guardian,
            Action::ViewChildAttendance,
            child(),
            family_only
        ),
        Decision::Allow
    );
    assert_eq!(
        decide(
            Role::Guardian,
            Action::ViewChildAttendance,
            child(),
            Facts::default()
        ),
        Decision::Deny(DenyReason::NoRelationship)
    );
    // As a teacher of the child's group she may.
    let teaches = Facts {
        teacher_reaches: true,
        ..Facts::default()
    };
    assert_eq!(
        decide(Role::Teacher, Action::ViewChildAttendance, child(), teaches),
        Decision::Allow
    );
    // A student reads only their own record, and the link of a guardian is no help to them.
    assert_eq!(
        decide(
            Role::Student,
            Action::ViewChildAttendance,
            child(),
            family_only
        ),
        Decision::Deny(DenyReason::NoRelationship)
    );
    let own = Facts {
        student_owns: true,
        ..Facts::default()
    };
    assert_eq!(
        decide(Role::Student, Action::ViewChildAttendance, child(), own),
        Decision::Allow
    );
}

#[test]
fn attendance_a_call_to_a_guardian_needs_contact_visibility_and_is_the_offices_alone() {
    let start = |role, grants: &[Permission]| {
        can(&actor(role, grants), Action::StartContactAttempt, &child())
    };
    for role in [Role::Director, Role::Administrator] {
        assert_eq!(
            start(role, &[Permission::ContactVisibility]),
            Decision::Allow,
            "{role:?}"
        );
        assert_eq!(
            start(role, &[]),
            Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)),
            "{role:?} without the grant"
        );
        // Every other grant is no substitute.
        let others = [
            Permission::ManageRoles,
            Permission::Tuition,
            Permission::SalaryVisibility,
            Permission::CoverAnnouncements,
        ];
        assert!(!start(role, &others).is_allowed(), "{role:?}");
    }
    for role in [
        Role::Teacher,
        Role::Student,
        Role::Guardian,
        Role::FinanceOfficer,
    ] {
        assert!(
            !start(role, &Permission::ALL).is_allowed(),
            "{role:?} never starts a call, whatever the grants"
        );
    }
}

#[test]
fn attendance_another_schools_ids_are_denied_for_every_action_and_an_operator_reaches_nothing() {
    let foreign_session = Resource::Session {
        school_id: OTHER_SCHOOL,
        session_id: SESSION,
    };
    let foreign_school = Resource::School(OTHER_SCHOOL);
    let foreign_child = Resource::Student {
        school_id: OTHER_SCHOOL,
        student_id: CHILD,
    };
    for (action, resource, _) in matrix() {
        let foreign = match resource {
            Resource::Session { .. } => foreign_session,
            Resource::Student { .. } => foreign_child,
            _ => foreign_school,
        };
        for role in ROLES {
            assert_eq!(
                can(&actor(role, &Permission::ALL), action, &foreign),
                Decision::Deny(DenyReason::OtherSchool),
                "{action:?} {role:?}"
            );
        }
        // An operator, with a support grant for this very school, reads no attendance.
        let operator = Actor::Operator(Operator {
            support_grant_school: Some(SCHOOL),
        });
        assert!(
            !can(&operator, action, &resource).is_allowed(),
            "{action:?}: an operator reaches no attendance"
        );
        let without = Actor::Operator(Operator {
            support_grant_school: None,
        });
        assert!(!can(&without, action, &resource).is_allowed(), "{action:?}");
    }
    assert!(
        !can(
            &Actor::Operator(Operator {
                support_grant_school: Some(SCHOOL)
            }),
            Action::StartContactAttempt,
            &child()
        )
        .is_allowed()
    );
}

#[test]
fn attendance_an_action_on_the_wrong_kind_of_resource_is_denied() {
    let director = actor(Role::Director, &Permission::ALL);
    assert_eq!(
        can(&director, Action::OpenRoster, &school()),
        Decision::Deny(DenyReason::WrongResource)
    );
    assert_eq!(
        can(&director, Action::CoverDesk, &session()),
        Decision::Deny(DenyReason::WrongResource)
    );
    assert_eq!(
        can(&director, Action::ViewChildAttendance, &session()),
        Decision::Deny(DenyReason::WrongResource)
    );
    assert_eq!(
        can(&director, Action::StartContactAttempt, &school()),
        Decision::Deny(DenyReason::WrongResource)
    );
}

#[test]
fn attendance_a_relationship_check_names_the_membership_and_the_session_it_is_about() {
    let teacher = actor(Role::Teacher, &[]);
    assert_eq!(
        can(&teacher, Action::WriteRegister, &session()),
        Decision::Defer(RelationshipCheck::RegisterWriter {
            membership_id: MEMBERSHIP,
            session_id: SESSION
        })
    );
    assert_eq!(
        can(&teacher, Action::OpenRoster, &session()),
        Decision::Defer(RelationshipCheck::RegisterReader {
            membership_id: MEMBERSHIP,
            session_id: SESSION
        })
    );
    // A different session is no help: the provider is asked about this one.
    let elsewhere = Resource::Session {
        school_id: SCHOOL,
        session_id: Uuid::from_u128(0x99),
    };
    assert_eq!(
        block_on(can_with(
            &teacher,
            Action::WriteRegister,
            &elsewhere,
            &Facts {
                writer: true,
                ..Facts::default()
            },
            today()
        )),
        Decision::Deny(DenyReason::NoRelationship)
    );
}
