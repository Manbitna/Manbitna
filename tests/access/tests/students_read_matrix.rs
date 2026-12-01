//! The read-access matrix of the student records (feature 002 T049; quickstart V8; data-model.md
//! "Access rules"; research R6; constitution III): every row of the matrix for the six roles, the
//! field tiers, the contact data and when it appears, and that no read writes an audit event.
//!
//! The policy (`domain::can`) is decided from the actor the request context returned, so the cases
//! below use real fixture memberships; the roles the fixtures do not hold (finance officer, student)
//! are built from the same `Member` shape. The data side is the SQL that reads: the `contact`
//! object leaves the database only through `app.reveal_contact_number` and the caller's grant. What
//! the HTTP answers carry (the absent `contact` key, 403 and 404 pages, no number in any HTML) is
//! checked over the router in `crates/app/tests/students_us2.rs`, where the app layer exists.

use access_tests::reach::{clear_fixture_reach, give_reach, today};
use access_tests::TestDb;
use db::context::Actor as ContextActor;
use db::search::{Scope, StudentSearch};
use domain::{Action, Actor, Decision, DenyReason, Member, Permission, RelationshipCheck, Resource, Role, can};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

fn member(a: &ContextActor) -> Actor {
    Actor::Member(Member { school_id: a.school_id, membership_id: a.membership_id, person_id: a.person_id, role: a.role, grants: a.permissions.clone() })
}

fn role_member(school: Uuid, role: Role, grants: &[Permission]) -> Actor {
    Actor::Member(Member { school_id: school, membership_id: Uuid::from_u128(7), person_id: Uuid::from_u128(8), role, grants: grants.to_vec() })
}

async fn actor(db: &TestDb, membership: Uuid) -> ContextActor {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    request.actor.clone()
}

fn school() -> Resource {
    Resource::School(ids::SIDR)
}

fn student(id: Uuid) -> Resource {
    Resource::Student { school_id: ids::SIDR, student_id: id }
}

fn is_defer(d: Decision, want: fn(&RelationshipCheck) -> bool) -> bool {
    matches!(d, Decision::Defer(c) if want(&c))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_matrix_rows_for_the_six_roles() {
    let Some(db) = TestDb::start().await else { return };
    let director = member(&actor(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await);
    let administrator = member(&actor(&db, ids::MEMBERSHIP_SIDR_YUSUF).await);
    let desk = member(&actor(&db, sids::MEMBERSHIP_SIDR_DESK).await);
    let teacher = member(&actor(&db, sids::MEMBERSHIP_SIDR_TEACHER2).await);
    let guardian = member(&actor(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await);
    let finance = role_member(ids::SIDR, Role::FinanceOfficer, &[Permission::Tuition]);
    let finance_no_tuition = role_member(ids::SIDR, Role::FinanceOfficer, &[]);
    let student_role = role_member(ids::SIDR, Role::Student, &[]);
    let s = student(sids::STUDENT_AMINE);
    let denied = Decision::Deny(DenyReason::RoleNotAllowed);

    // Search and list students: all, all, finance with tuition, a teacher (in reach: the query), nobody else.
    for (who, a, want) in [
        ("director", &director, Decision::Allow),
        ("administrator", &administrator, Decision::Allow),
        ("finance with tuition", &finance, Decision::Allow),
        ("finance without tuition", &finance_no_tuition, Decision::Deny(DenyReason::MissingGrant(Permission::Tuition))),
        ("teacher", &teacher, Decision::Allow),
        ("guardian", &guardian, denied),
        ("student", &student_role, denied),
    ] {
        assert_eq!(can(a, Action::ListStudents, &school()), want, "list: {who}");
    }

    // Student name, school number, status: the office, finance with tuition, a teacher in reach, the linked guardian, the student.
    assert_eq!(can(&director, Action::ViewStudentIdentity, &s), Decision::Allow);
    assert_eq!(can(&administrator, Action::ViewStudentIdentity, &s), Decision::Allow);
    assert_eq!(can(&finance, Action::ViewStudentIdentity, &s), Decision::Allow);
    assert_eq!(can(&finance_no_tuition, Action::ViewStudentIdentity, &s), Decision::Deny(DenyReason::MissingGrant(Permission::Tuition)));
    assert!(is_defer(can(&teacher, Action::ViewStudentIdentity, &s), |c| matches!(c, RelationshipCheck::TeacherReachesStudent { .. })), "a teacher needs reach");
    assert!(is_defer(can(&guardian, Action::ViewStudentIdentity, &s), |c| matches!(c, RelationshipCheck::GuardianCanViewChild { .. })));
    assert!(is_defer(can(&student_role, Action::ViewStudentIdentity, &s), |c| matches!(c, RelationshipCheck::StudentOwnsRecord { .. })));

    // Date of birth and sex: the office, the linked guardian and the student; never a teacher or finance (data minimisation).
    assert_eq!(can(&director, Action::ViewStudentBirthSex, &s), Decision::Allow);
    assert_eq!(can(&administrator, Action::ViewStudentBirthSex, &s), Decision::Allow);
    assert_eq!(can(&teacher, Action::ViewStudentBirthSex, &s), denied, "no date of birth for a teacher, even in reach");
    assert_eq!(can(&finance, Action::ViewStudentBirthSex, &s), denied);
    assert!(is_defer(can(&guardian, Action::ViewStudentBirthSex, &s), |c| matches!(c, RelationshipCheck::GuardianCanViewChild { .. })));
    assert!(is_defer(can(&student_role, Action::ViewStudentBirthSex, &s), |c| matches!(c, RelationshipCheck::StudentOwnsRecord { .. })));

    // Guardian name, relationship, priority: office, finance (payers, with tuition), a teacher in reach, the linked guardian; not a student.
    assert_eq!(can(&director, Action::ViewGuardianNames, &s), Decision::Allow);
    assert_eq!(can(&administrator, Action::ViewGuardianNames, &s), Decision::Allow);
    assert_eq!(can(&finance, Action::ViewGuardianNames, &s), Decision::Allow);
    assert_eq!(can(&finance_no_tuition, Action::ViewGuardianNames, &s), Decision::Deny(DenyReason::MissingGrant(Permission::Tuition)));
    assert!(is_defer(can(&teacher, Action::ViewGuardianNames, &s), |c| matches!(c, RelationshipCheck::TeacherReachesStudent { .. })));
    assert!(is_defer(can(&guardian, Action::ViewGuardianNames, &s), |c| matches!(c, RelationshipCheck::GuardianCanViewChild { .. })));
    assert_eq!(can(&student_role, Action::ViewGuardianNames, &s), denied);

    // Link flags: the office, and finance with tuition; never finance without tuition, a teacher, a guardian or a student.
    assert_eq!(can(&director, Action::ViewLinkFlags, &s), Decision::Allow);
    assert_eq!(can(&administrator, Action::ViewLinkFlags, &s), Decision::Allow);
    assert_eq!(can(&finance, Action::ViewLinkFlags, &s), Decision::Allow);
    assert_eq!(can(&finance_no_tuition, Action::ViewLinkFlags, &s), Decision::Deny(DenyReason::MissingGrant(Permission::Tuition)));
    for (who, a) in [("teacher", &teacher), ("guardian", &guardian), ("student", &student_role)] {
        assert_eq!(can(a, Action::ViewLinkFlags, &s), denied, "flags: {who}");
    }

    // Contact (number, email, verified state) and the call action: the grant, on every role that may have it.
    for action in [Action::ViewGuardianContact, Action::CallGuardian] {
        assert_eq!(can(&director, action, &s), Decision::Allow, "{action:?}: the director holds the grant by default");
        assert_eq!(can(&desk, action, &s), Decision::Allow, "{action:?}: the desk administrator holds it by delegation");
        assert_eq!(can(&administrator, action, &s), Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)), "{action:?}: Yusuf does not");
        assert_eq!(can(&finance, action, &s), Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)));
        assert_eq!(can(&role_member(ids::SIDR, Role::FinanceOfficer, &[Permission::ContactVisibility]), action, &s), Decision::Allow);
        assert_eq!(can(&teacher, action, &s), Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)), "{action:?}: a teacher without the grant");
        let teacher_with = role_member(ids::SIDR, Role::Teacher, &[Permission::ContactVisibility]);
        assert!(is_defer(can(&teacher_with, action, &s), |c| matches!(c, RelationshipCheck::TeacherReachesStudent { .. })), "{action:?}: the grant is not enough, the student must be in reach");
        assert_eq!(can(&guardian, action, &s), denied);
        assert_eq!(can(&student_role, action, &s), denied);
        // A guardian or a student holding the grant by mistake still has no contact data.
        assert_eq!(can(&role_member(ids::SIDR, Role::Guardian, &[Permission::ContactVisibility]), action, &s), denied);
        assert_eq!(can(&role_member(ids::SIDR, Role::Student, &[Permission::ContactVisibility]), action, &s), denied);
    }

    // Writes, search of guardians and number entry: the office only; the number needs the grant.
    for action in [Action::WriteStudents, Action::SearchGuardians, Action::VerifyDeskIdentity] {
        for a in [&director, &administrator, &desk] {
            assert_eq!(can(a, action, &school()), Decision::Allow, "{action:?}");
        }
        for a in [&teacher, &guardian, &finance, &student_role] {
            assert_eq!(can(a, action, &school()), denied, "{action:?}");
        }
    }
    assert_eq!(can(&administrator, Action::ChangeContactNumber, &school()), Decision::Deny(DenyReason::MissingGrant(Permission::ContactVisibility)));
    assert_eq!(can(&desk, Action::ChangeContactNumber, &school()), Decision::Allow);

    // Another school's resource is refused whatever the role.
    let alien = Resource::Student { school_id: ids::NOUR, student_id: sids::STUDENT_NOUR_FIRST };
    for a in [&director, &administrator, &desk, &teacher] {
        assert_eq!(can(a, Action::ViewStudentIdentity, &alien), Decision::Deny(DenyReason::OtherSchool));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_contact_object_leaves_the_database_only_for_the_grant_and_a_person_reads_their_own_number() {
    let Some(db) = TestDb::start().await else { return };
    let on = today(&db.owner).await;
    // `guardians_of` is the record's read: the contact comes through `app.reveal_contact_number`.
    for (who, membership, sees) in [
        ("director", ids::MEMBERSHIP_SIDR_DIRECTOR, true),
        ("desk administrator", sids::MEMBERSHIP_SIDR_DESK, true),
        ("administrator without the grant", ids::MEMBERSHIP_SIDR_YUSUF, false),
        ("teacher without the grant", sids::MEMBERSHIP_SIDR_TEACHER2, false),
        ("Amina the teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, false),
        ("Amina the guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, false),
        ("Fatima the guardian", sids::MEMBERSHIP_SIDR_FATIMA, false),
    ] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, membership).await;
        let links = db::relationships::guardians_of(&req.tx, sids::STUDENT_AMINE, on).await.unwrap();
        assert_eq!(links.len(), 2, "{who}: names and relationships are read");
        for link in &links {
            assert_eq!(link.contact.is_some(), sees, "{who}: contact is absent, never masked, without the grant");
        }
        if sees {
            let fatima = links.iter().find(|l| l.guardian_id == sids::GUARDIAN_FATIMA).unwrap();
            let number = fatima.contact.as_ref().unwrap().number.as_ref().expect("her number");
            assert_eq!(number.number_e164, seed::students::FATIMA_NUMBER_E164);
            assert!(number.verified_at.is_none(), "unverified until the desk stamps it");
            assert_eq!(fatima.contact.as_ref().unwrap().email.as_deref(), Some(seed::students::FATIMA_EMAIL));
        }
    }

    // The grant held by the wrong kind of membership does nothing: a guardian cannot read a co-guardian's number.
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) VALUES (app.uuid_v7(), $1, $2, 'contact_visibility', $3, 'test')",
            &[&ids::SIDR, &sids::MEMBERSHIP_SIDR_KARIM, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_KARIM).await;
    assert!(db::numbers::reveal_number(&req.tx, sids::PERSON_FATIMA, on).await.unwrap().is_none(), "a guardian's grant reveals no other person's number");
    // ... but a person reads their own number, with no grant at all.
    let own = db::numbers::reveal_number(&req.tx, sids::PERSON_KARIM, on).await.unwrap().expect("Karim's own number");
    assert_eq!(own.number_e164, seed::students::KARIM_NUMBER_E164);
    drop(req);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(db::numbers::reveal_number(&req.tx, sids::PERSON_KARIM, on).await.unwrap().is_none());
    assert!(db::numbers::reveal_number(&req.tx, sids::PERSON_FATIMA, on).await.unwrap().is_some(), "her own");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reads_write_no_audit_event_and_a_teacher_with_the_grant_but_no_reach_finds_nothing() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;
    let on = today(&db.owner).await;
    let before: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    let teacher = sids::MEMBERSHIP_SIDR_TEACHER2;
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) VALUES (app.uuid_v7(), $1, $2, 'contact_visibility', $3, 'test')",
            &[&ids::SIDR, &teacher, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    {
        // The grant without reach: the directory is empty, and so is every number search.
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, teacher).await;
        for q in ["", "فاطمة", "112233"] {
            let page = db::search::students(
                &req.tx,
                &StudentSearch { q, statuses: &[], attention: None, cursor: None, limit: 25, today: on, scope: Scope::Reach { membership_id: teacher }, through_guardians: true },
            )
            .await
            .unwrap();
            assert!(page.items.is_empty(), "`{q}`: a teacher with the grant but no reach sees nothing");
        }
        let reach: Vec<Uuid> = req.tx.query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&teacher, &on]).await.unwrap().iter().map(|r| r.get(0)).collect();
        assert!(reach.is_empty());
    }
    // With reach, the same teacher reads the record and the guardians of that student only.
    give_reach(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, teacher, &[sids::STUDENT_AMINE]).await;
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, teacher).await;
        let reach: Vec<Uuid> = req.tx.query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&teacher, &on]).await.unwrap().iter().map(|r| r.get(0)).collect();
        assert_eq!(reach, [sids::STUDENT_AMINE]);
        let links = db::relationships::guardians_of(&req.tx, sids::STUDENT_AMINE, on).await.unwrap();
        assert!(links.iter().all(|l| l.contact.is_some()), "the grant is held and the student is in reach");
    }
    let after: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    assert_eq!(before, after, "no read writes an audit event (research R6)");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn finance_officer_sees_student_identity_and_payers_only_and_same_school_vs_foreign_ids_return_403_vs_404() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;

    // Create a real finance_officer membership in Sidr with the `tuition` grant (no `contact_visibility`).
    let person = access_tests::new_id();
    let account = access_tests::new_id();
    let membership = access_tests::new_id();
    db::persons::insert_person(
        &db.owner,
        ids::SIDR,
        &db::persons::NewPerson { id: person, name_ar: Some("مسؤول المالية"), name_latin: Some("Finance Officer"), email: Some("finance@sidr.example.test") },
    )
    .await
    .unwrap();
    db.owner.execute("INSERT INTO accounts (id, email) VALUES ($1, 'finance@sidr.example.test')", &[&account]).await.unwrap();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, 'finance_officer', 'active', DATE '2025-09-01', $5)",
            &[&membership, &ids::SIDR, &person, &account, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
             VALUES (app.uuid_v7(), $1, $2, 'tuition', $3, 'test')",
            &[&ids::SIDR, &membership, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();

    // With `tuition`: sees Amine's name/number/status and Karim (payer) only — never Fatima (non-payer),
    // never date of birth/sex, and never contact data.
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, membership).await;
        let loaded = app::students::load(&req, sids::STUDENT_AMINE).await.unwrap().expect("finance officer with tuition loads student");
        assert!(!loaded.perms.birth_sex, "FR-020: finance officer sees no date of birth or sex");
        assert!(loaded.perms.flags, "FR-020: finance officer sees payer/charge flags");
        assert!(!loaded.perms.contact, "FR-020: contact needs contact_visibility");
        assert!(!loaded.perms.write, "finance officer cannot write student records");
        let gids: Vec<Uuid> = loaded.guardians.iter().map(|g| g.guardian_id).collect();
        assert_eq!(gids, [sids::GUARDIAN_KARIM], "FR-020: finance officer sees payers only (Karim, not Fatima)");
        assert!(loaded.guardians.iter().all(|g| g.contact.is_none()));
        // Another school's student and an unknown UUID both answer NotFound (404), never Forbidden (403).
        assert_eq!(app::students::load(&req, sids::STUDENT_NOUR_FIRST).await.unwrap().err(), Some(app::students::LoadError::NotFound));
        assert_eq!(app::students::load(&req, Uuid::from_u128(999_999)).await.unwrap().err(), Some(app::students::LoadError::NotFound));
    }

    // Revoking `tuition` immediately closes both the record and the directory (403).
    db.owner
        .execute(
            "UPDATE permission_grants SET revoked_at = now(), revoked_by = $2, revoked_reason = 'test' \
              WHERE membership_id = $1 AND permission = 'tuition'",
            &[&membership, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, membership).await;
        assert_eq!(app::students::load(&req, sids::STUDENT_AMINE).await.unwrap().err(), Some(app::students::LoadError::Forbidden));
        assert!(app::students::directory(&req, &app::students::DirectoryQuery::default()).await.unwrap().is_none());
    }

    // Teacher outside reach: same-school student answers Forbidden (403); other-school student answers NotFound (404).
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_TEACHER2).await;
        assert_eq!(app::students::load(&req, sids::STUDENT_AMINE).await.unwrap().err(), Some(app::students::LoadError::Forbidden));
        assert_eq!(app::students::load(&req, sids::STUDENT_NOUR_FIRST).await.unwrap().err(), Some(app::students::LoadError::NotFound));
    }
}
