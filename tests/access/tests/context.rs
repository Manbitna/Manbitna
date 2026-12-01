//! Several roles or schools for one person: nothing leaks between contexts (feature 001 T064; US4,
//! FR-014; quickstart V8 and V9).
//!
//! - V8: Amina is a teacher and a guardian at Sidr (one person, two memberships). In the guardian
//!   context she reaches her child and no other student; in the teacher context her guardian link
//!   gives her nothing, and her reach is her assigned groups (none until feature 003).
//! - V9: Yusuf is staff in both schools (one account, two memberships). In each school's context
//!   he sees that school's rows and none of the other's.
//!
//! A context is one request: the switch is the choice of membership at `app.begin_request`, never a
//! mutable setting, so a session cannot enter a membership of another account.

use access_tests::family::{date, seed_both_schools, seed_family};
use access_tests::{TestDb, new_id};
use db::context::{Request, begin_request, my_memberships};
use db::persons::{PeopleQuery, list_people};
use db::relationships::Family;
use domain::{Action, Decision, Member, Resource};
use seed::ids;
use uuid::Uuid;

const NUMBER: &str = "+213555112233";

fn member(request: &Request<'_>) -> domain::Actor {
    let a = &request.actor;
    domain::Actor::Member(Member {
        school_id: a.school_id,
        membership_id: a.membership_id,
        person_id: a.person_id,
        role: a.role,
        grants: a.permissions.clone(),
    })
}

/// Makes Amina a guardian row of Sidr, linked to one new child, and returns that child. The student
/// of `seed_family` stays unlinked to her.
async fn amina_has_a_child(db: &TestDb, school_creator: Uuid) -> Uuid {
    let (child_person, child, guardian) = (new_id(), new_id(), new_id());
    db::persons::insert_person(
        &db.owner,
        ids::SIDR,
        &db::persons::NewPerson { id: child_person, name_ar: Some("سلمى بوزيد"), name_latin: Some("Salma Bouzid"), email: None },
    )
    .await
    .unwrap();
    db.owner
        .execute(
            "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) \
             VALUES ($1, $2, $3, '2001', 'female', DATE '2016-04-05', 'enrolled', DATE '2025-09-01', $4)",
            &[&child, &ids::SIDR, &child_person, &school_creator],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
            &[&guardian, &ids::SIDR, &ids::PERSON_SIDR_AMINA, &school_creator],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, is_payer, starts_on, reason, created_by) \
             VALUES ($1, $2, $3, $4, 'mother', 1, true, DATE '2025-09-01', 'تسجيل', $5)",
            &[&new_id(), &ids::SIDR, &guardian, &child, &school_creator],
        )
        .await
        .unwrap();
    child
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn amina_teacher_context_and_guardian_context_reach_different_things() {
    let Some(db) = TestDb::start().await else { return };
    let other_family = seed_family(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, NUMBER, "1001").await;
    let child = amina_has_a_child(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let on = date(2026, 11, 30);
    let school = ids::SIDR;

    // Guardian view: her child, and not the other student of the school.
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
        assert_eq!(request.actor.role, domain::Role::Guardian);
        let family = Family::new(&request.tx);
        let actor = member(&request);
        let provider = &family;
        let ask = |student: Uuid| {
            let actor = actor.clone();
            async move {
                domain::can_with(&actor, Action::ViewChild, &Resource::Student { school_id: school, student_id: student }, provider, on).await
            }
        };
        assert_eq!(ask(child).await, Decision::Allow, "her own child");
        assert!(matches!(ask(other_family.student).await, Decision::Deny(_)), "a student she is not linked to");
        assert!(matches!(ask(other_family.other_student).await, Decision::Deny(_)));
        let linked: Vec<Uuid> = request
            .tx
            .query("SELECT * FROM app.guardian_student_ids($1, $2)", &[&request.actor.person_id, &on])
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert_eq!(linked, vec![child], "exactly her child");
        let role: Option<String> = request.tx.query_one("SELECT app.current_actor_role()", &[]).await.unwrap().get(0);
        assert_eq!(role.as_deref(), Some("guardian"));
    }

    // Teacher view: the same person, the same school; being a guardian opens nothing here.
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
        assert_eq!(request.actor.role, domain::Role::Teacher);
        assert_eq!(request.actor.person_id, ids::PERSON_SIDR_AMINA, "one person in both contexts");
        let family = Family::new(&request.tx);
        let actor = member(&request);
        for student in [child, other_family.student] {
            let decision = domain::can_with(
                &actor,
                Action::ViewChild,
                &Resource::Student { school_id: school, student_id: student },
                &family,
                on,
            )
            .await;
            assert!(matches!(decision, Decision::Deny(_)), "the teacher context must not read a child as a guardian: {decision:?}");
        }
        let in_reach: Vec<Uuid> = request
            .tx
            .query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&request.actor.membership_id, &on])
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert!(in_reach.is_empty(), "a teacher reaches only students of assigned groups (none until feature 003): {in_reach:?}");
        let role: Option<String> = request.tx.query_one("SELECT app.current_actor_role()", &[]).await.unwrap().get(0);
        assert_eq!(role.as_deref(), Some("teacher"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_session_enters_one_membership_per_request_and_never_anothers() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    // One session of Amina's account; her two memberships are two separate requests.
    let token = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    for (membership, role) in [
        (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher"),
        (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "guardian"),
        (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher"),
    ] {
        let request = begin_request(&mut conn, &token, membership, new_id()).await.unwrap().expect("her own membership");
        assert_eq!(request.actor.role.as_str(), role);
        assert_eq!(request.actor.membership_id, membership);
        let current: Option<Uuid> = request.tx.query_one("SELECT app.current_membership_id()", &[]).await.unwrap().get(0);
        assert_eq!(current, Some(membership), "the context is exactly the membership asked for");
        request.commit().await.unwrap();
    }
    // Memberships of other accounts, in her school or the other one, are refused for her session.
    for foreign in [ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_YUSUF, ids::MEMBERSHIP_NOUR_DIRECTOR, ids::MEMBERSHIP_NOUR_YUSUF] {
        assert!(
            begin_request(&mut conn, &token, foreign, new_id()).await.unwrap().is_none(),
            "{foreign} is not Amina's"
        );
    }
    // The chooser lists her two contexts and nothing else.
    let listed = my_memberships(&conn, &token).await.unwrap();
    let mut roles: Vec<&str> = listed.iter().filter_map(|m| m.role.as_deref()).collect();
    roles.sort_unstable();
    assert_eq!(roles, ["guardian", "teacher"]);
    assert!(listed.iter().all(|m| m.school_slug.as_deref() == Some("sidr")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn yusufs_two_schools_never_mix() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr_family, nour_family) = seed_both_schools(&db.owner).await;

    // The chooser: one account, one row per school.
    let token = db.session_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let app = db.app().await;
    let listed = my_memberships(&app, &token).await.unwrap();
    let mut rows: Vec<(String, String)> = listed
        .iter()
        .map(|m| (m.school_slug.clone().unwrap(), m.role.clone().unwrap()))
        .collect();
    rows.sort();
    assert_eq!(rows, [("nour".to_string(), "teacher".to_string()), ("sidr".to_string(), "administrator".to_string())]);

    for (membership, school, own_director, other_director, own_students, other_students) in [
        (
            ids::MEMBERSHIP_SIDR_YUSUF,
            ids::SIDR,
            "ليلى بن علي",
            "كريم الحداد",
            [sidr_family.student, sidr_family.other_student],
            [nour_family.student, nour_family.other_student],
        ),
        (
            ids::MEMBERSHIP_NOUR_YUSUF,
            ids::NOUR,
            "كريم الحداد",
            "ليلى بن علي",
            [nour_family.student, nour_family.other_student],
            [sidr_family.student, sidr_family.other_student],
        ),
    ] {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, membership).await;
        assert_eq!(request.actor.school_id, school);

        // People (the search results of the context): this school's director, never the other's.
        let people = list_people(&request.tx, &PeopleQuery { limit: 100, ..PeopleQuery::default() }).await.unwrap();
        let names: Vec<&str> = people.iter().filter_map(|p| p.name_ar.as_deref()).collect();
        assert!(names.contains(&own_director), "{names:?}");
        assert!(!names.contains(&other_director), "the other school's people leaked: {names:?}");
        let searched = list_people(
            &request.tx,
            &PeopleQuery { q: Some(other_director.to_string()), limit: 100, ..PeopleQuery::default() },
        )
        .await
        .unwrap();
        assert!(searched.is_empty(), "a search cannot find the other school's people");

        // Counts: every tenant table holds only this school's rows.
        for (table, column) in access_tests::TENANT_TABLES.into_iter().chain(access_tests::STUDENT_TABLES) {
            let foreign: i64 = request
                .tx
                .query_one(&format!("SELECT count(*) FROM {table} WHERE {column} <> $1"), &[&school])
                .await
                .unwrap()
                .get(0);
            assert_eq!(foreign, 0, "`{table}` showed {foreign} row(s) of the other school");
        }
        let students: Vec<Uuid> =
            request.tx.query("SELECT id FROM students", &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
        for s in own_students {
            assert!(students.contains(&s));
        }
        for s in other_students {
            assert!(!students.contains(&s), "a student of the other school leaked");
        }
        let memberships: i64 = request.tx.query_one("SELECT count(*) FROM memberships", &[]).await.unwrap().get(0);
        let own: i64 = request
            .tx
            .query_one("SELECT count(*) FROM memberships WHERE school_id = $1", &[&school])
            .await
            .unwrap()
            .get(0);
        assert_eq!(memberships, own, "the memberships count is this school's alone");
        let audit: i64 = request
            .tx
            .query_one("SELECT count(*) FROM audit_events WHERE school_id <> $1", &[&school])
            .await
            .unwrap()
            .get(0);
        assert_eq!(audit, 0, "the audit trail of the other school is invisible");
    }
}
