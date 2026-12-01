//! The write-access matrix of the student records (feature 002 T030; data-model.md "Access rules";
//! constitution III). Who may enrol and edit, who may enter or stamp a number, and that another
//! school's ids are not there to be found.
//!
//! The policy (`domain::can`) is decided from the actor the request context returned, so the
//! cases below use real fixture memberships; the roles the fixtures do not hold (finance officer,
//! student) are built from the same `Member` shape. The HTTP answers (403 and 404 pages) are
//! checked over the router in `crates/app/tests/students_us1.rs`.

use access_tests::family::revoke_desk_grant;
use access_tests::TestDb;
use db::context::Actor as ContextActor;
use domain::{Action, Actor, Decision, DenyReason, Member, Permission, Resource, Role, can};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

fn member(a: &ContextActor) -> Actor {
    Actor::Member(Member { school_id: a.school_id, membership_id: a.membership_id, person_id: a.person_id, role: a.role, grants: a.permissions.clone() })
}

fn role_member(school: Uuid, role: Role, grants: &[Permission]) -> Actor {
    Actor::Member(Member { school_id: school, membership_id: Uuid::from_u128(7), person_id: Uuid::from_u128(8), role, grants: grants.to_vec() })
}

fn school(id: Uuid) -> Resource {
    Resource::School(id)
}

async fn actor(db: &TestDb, membership: Uuid) -> ContextActor {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    request.actor.clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn director_and_administrator_enrol_and_edit_and_the_other_roles_are_refused() {
    let Some(db) = TestDb::start().await else { return };
    let director = member(&actor(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await);
    let administrator = member(&actor(&db, ids::MEMBERSHIP_SIDR_YUSUF).await);
    let teacher = member(&actor(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await);
    let guardian = member(&actor(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await);
    let finance = role_member(ids::SIDR, Role::FinanceOfficer, &[Permission::Tuition, Permission::ContactVisibility]);
    let student = role_member(ids::SIDR, Role::Student, &[]);

    let writes = [Action::WriteStudents, Action::VerifyDeskIdentity, Action::SearchGuardians, Action::ReviewDuplicates, Action::ImportStudents];
    for action in writes {
        assert_eq!(can(&director, action, &school(ids::SIDR)), Decision::Allow, "director {action:?}");
        assert_eq!(can(&administrator, action, &school(ids::SIDR)), Decision::Allow, "administrator {action:?}");
        for (who, a) in [("finance officer", &finance), ("teacher", &teacher), ("guardian", &guardian), ("student", &student)] {
            assert_eq!(can(a, action, &school(ids::SIDR)), Decision::Deny(DenyReason::RoleNotAllowed), "{who} {action:?} (403)");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn entering_a_number_needs_contact_visibility() {
    let Some(db) = TestDb::start().await else { return };
    let number = Action::ChangeContactNumber;
    // The director has the grant by default and Sidr's desk administrator by the fixtures' delegation.
    for (who, membership) in [("director", ids::MEMBERSHIP_SIDR_DIRECTOR), ("Sidr desk administrator", sids::MEMBERSHIP_SIDR_DESK)] {
        let a = member(&actor(&db, membership).await);
        assert_eq!(can(&a, number, &school(ids::SIDR)), Decision::Allow, "{who}");
    }
    // Nour's administrator never had it: names and links yes, the number step no.
    let nour_admin = member(&actor(&db, sids::MEMBERSHIP_NOUR_ADMIN).await);
    assert_eq!(can(&nour_admin, Action::WriteStudents, &school(ids::NOUR)), Decision::Allow, "names and links");
    assert_eq!(can(&nour_admin, Action::VerifyDeskIdentity, &school(ids::NOUR)), Decision::Allow, "identity and link verification");
    assert_eq!(can(&nour_admin, number, &school(ids::NOUR)), Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)));

    // 001's administrator (Yusuf) never had it either.
    let yusuf = member(&actor(&db, ids::MEMBERSHIP_SIDR_YUSUF).await);
    assert_eq!(can(&yusuf, Action::WriteStudents, &school(ids::SIDR)), Decision::Allow);
    assert_eq!(can(&yusuf, number, &school(ids::SIDR)), Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)));

    // Withdrawing the delegation takes the number step away from the desk administrator at once.
    revoke_desk_grant(&db.owner).await;
    let desk = member(&actor(&db, sids::MEMBERSHIP_SIDR_DESK).await);
    assert_eq!(can(&desk, Action::WriteStudents, &school(ids::SIDR)), Decision::Allow);
    assert_eq!(can(&desk, number, &school(ids::SIDR)), Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)));

    // Roles that never enrol have no number step, grant or not.
    for role in [Role::Teacher, Role::Guardian, Role::Student, Role::FinanceOfficer] {
        let a = role_member(ids::SIDR, role, &Permission::ALL);
        assert_eq!(can(&a, number, &school(ids::SIDR)), Decision::Deny(DenyReason::RoleNotAllowed), "{role:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_schools_ids_are_not_found() {
    let Some(db) = TestDb::start().await else { return };

    // The policy refuses the other school's resource outright.
    let nour_director = member(&actor(&db, ids::MEMBERSHIP_NOUR_DIRECTOR).await);
    let sidr_student = Resource::Student { school_id: ids::SIDR, student_id: sids::STUDENT_AMINE };
    assert_eq!(can(&nour_director, Action::ViewStudentIdentity, &sidr_student), Decision::Deny(DenyReason::OtherSchool));
    assert_eq!(can(&nour_director, Action::WriteStudents, &school(ids::SIDR)), Decision::Deny(DenyReason::OtherSchool));

    // And the database does not have it: each director finds only their own school's rows, so a
    // lookup by the other school's id is a 404, not a 403.
    for (membership, own, foreign) in [
        (ids::MEMBERSHIP_NOUR_DIRECTOR, sids::STUDENT_NOUR_FIRST, sids::STUDENT_AMINE),
        (ids::MEMBERSHIP_SIDR_DIRECTOR, sids::STUDENT_AMINE, sids::STUDENT_NOUR_FIRST),
    ] {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, membership).await;
        assert!(db::students::get(&request.tx, own).await.unwrap().is_some());
        assert!(db::students::get(&request.tx, foreign).await.unwrap().is_none(), "the other school's student is not there");
    }

    // Linking another school's guardian is refused as an unknown guardian: nothing leaks.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let mut next = access_tests::new_id;
    let add = db::links::AddLink {
        student_id: sids::STUDENT_NOUR_FIRST,
        source: db::guardians::GuardianSource::Existing { guardian_id: sids::GUARDIAN_FATIMA },
        link: db::guardians::LinkSettings {
            relationship: domain::students::Relationship::Mother,
            priority: None,
            receives_attendance: true,
            can_see_charges: false,
            is_payer: false,
        },
        starts_on: None,
        verification: None,
        today: chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
    };
    let refused = db::links::add(&request.tx, &request.actor, request.request_id, &add, &db::students::Confirmations::default(), &mut next).await;
    assert!(matches!(refused, Err(db::links::AddError::NoSuchGuardian)), "{refused:?}");
    // And a Nour link to a Sidr student is a student that is not there.
    let add = db::links::AddLink { student_id: sids::STUDENT_AMINE, ..add };
    let refused = db::links::add(&request.tx, &request.actor, request.request_id, &add, &db::students::Confirmations::default(), &mut next).await;
    assert!(matches!(refused, Err(db::links::AddError::StudentNotFound)), "{refused:?}");
}
