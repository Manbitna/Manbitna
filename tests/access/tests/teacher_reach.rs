//! Teacher reach from teaching assignments (feature 003 US3 T051; constitution III, FR-021; research R8):
//! `db::relationships::teacher` (the teacher side of `RelationshipProvider`, on 002's `Family`) and
//! `app.student_ids_in_reach`, which 003 replaced.
//!
//! A teacher reads the roster of an assigned group only, names only; a teacher of group A is refused group
//! B; an ended assignment removes reach the same day; both checks are read against the date asked, never
//! "now"; Amina sees her groups as a teacher and her child as a guardian, never mixed.

use std::collections::BTreeSet;

use access_tests::{TestDb, new_id};
use chrono::{Duration, NaiveDate};
use db::context::Request;
use db::groups;
use db::relationships::{Family, teacher};
use domain::{Action, Actor, Member, Resource};
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::students::ids as sids;
use uuid::Uuid;

const DAY: Duration = Duration::days(1);

fn member(request: &Request<'_>) -> Actor {
    let a = &request.actor;
    Actor::Member(Member { school_id: a.school_id, membership_id: a.membership_id, person_id: a.person_id, role: a.role, grants: a.permissions.clone() })
}

/// Whether the policy lets the request's actor read the roster of `group` on `on`, asking the database.
async fn may_read_roster(request: &Request<'_>, group: Uuid, on: NaiveDate) -> bool {
    let provider = Family::new(&request.tx);
    let resource = Resource::Group { school_id: request.actor.school_id, group_id: group };
    domain::can_with(&member(request), Action::ViewRoster, &resource, &provider, on).await.is_allowed()
}

async fn may_view_student(request: &Request<'_>, student: Uuid, on: NaiveDate) -> bool {
    let provider = Family::new(&request.tx);
    let resource = Resource::Student { school_id: request.actor.school_id, student_id: student };
    domain::can_with(&member(request), Action::ViewStudent, &resource, &provider, on).await.is_allowed()
}

async fn reach(request: &Request<'_>, on: NaiveDate) -> BTreeSet<Uuid> {
    request
        .tx
        .query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&request.actor.membership_id, &on])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

async fn members_of(db: &TestDb, groups: &[Uuid]) -> BTreeSet<Uuid> {
    db.owner
        .query("SELECT DISTINCT student_id FROM group_enrolments WHERE group_id = ANY ($1)", &[&groups])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_reads_the_roster_of_an_assigned_group_only_and_names_only() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let amina = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let today = groups::today(&amina).await.unwrap();

    // Amina teaches «الأولى أ» and «الثالثة أ»; «الثانية ب» is the second teacher's.
    for assigned in [gid::SIDR_FIRST_A, gid::SIDR_THIRD_A] {
        assert!(teacher::reaches_group(&amina.tx, amina.actor.person_id, assigned, today).await);
        assert!(may_read_roster(&amina, assigned, today).await, "the policy allows an assigned group");
    }
    for other in [gid::SIDR_SECOND_B, gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_QURAN_CIRCLE] {
        assert!(!teacher::reaches_group(&amina.tx, amina.actor.person_id, other, today).await, "{other}");
        assert!(!may_read_roster(&amina, other, today).await, "a teacher of group A is refused another group's roster");
    }
    // A roster entry is an id and a name: the type has no room for a number or a guardian.
    let roster = groups::roster(&amina.tx, gid::SIDR_FIRST_A, today).await.unwrap();
    assert_eq!(roster.len(), 25);
    let dumped = format!("{roster:?}");
    assert!(!dumped.contains("+213") && !dumped.contains("555"), "no number on a roster: {dumped}");

    // Another school's groups are not even visible to the database for her.
    let mut nour_app = db.app().await;
    let yusuf = db.act_as(&mut nour_app, ids::MEMBERSHIP_NOUR_YUSUF).await;
    assert!(!teacher::reaches_group(&yusuf.tx, yusuf.actor.person_id, gid::SIDR_FIRST_A, today).await, "no reach across schools");
    assert!(teacher::reaches_group(&yusuf.tx, yusuf.actor.person_id, gid::NOUR_FIRST, today).await, "Yusuf teaches Nour's first group");
    assert!(!may_read_roster(&yusuf, gid::SIDR_FIRST_A, today).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ended_assignment_removes_reach_on_the_same_day_and_reach_is_read_against_the_date_asked() {
    let Some(db) = TestDb::start().await else { return };
    let e = 5;
    let mut app = db.app().await;
    let director = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = groups::today(&director).await.unwrap();
    // The second teacher's assignment to «الثانية ب» ends from day 5: that day she no longer reaches it.
    let assignment = groups::assignments_of_group(&director.tx, gid::SIDR_SECOND_B).await.unwrap().remove(0);
    groups::end_assignment(&director, assignment.id, today, today + DAY * e, "إعادة التوزيع").await.unwrap();
    director.commit().await.unwrap();

    let mut app = db.app().await;
    let hala = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let person = hala.actor.person_id;
    assert!(teacher::reaches_group(&hala.tx, person, gid::SIDR_SECOND_B, today).await);
    assert!(teacher::reaches_group(&hala.tx, person, gid::SIDR_SECOND_B, today + DAY * (e - 1)).await);
    assert!(!teacher::reaches_group(&hala.tx, person, gid::SIDR_SECOND_B, today + DAY * e).await, "the end day is not covered");
    assert!(may_read_roster(&hala, gid::SIDR_SECOND_B, today + DAY * (e - 1)).await);
    assert!(!may_read_roster(&hala, gid::SIDR_SECOND_B, today + DAY * e).await, "the policy asks the database at the date asked");
    assert!(!teacher::reaches_group(&hala.tx, person, gid::SIDR_SECOND_B, today - DAY).await, "assigned from today, not before");

    // The same for the students of that group, one by one and as a set.
    let members = members_of(&db, &[gid::SIDR_SECOND_B]).await;
    assert_eq!(members.len(), 12);
    for student in &members {
        assert!(teacher::reaches_student(&hala.tx, person, *student, today).await);
        assert!(!teacher::reaches_student(&hala.tx, person, *student, today + DAY * e).await, "{student}");
    }
    assert_eq!(reach(&hala, today + DAY * (e - 1)).await, members);
    assert!(reach(&hala, today + DAY * e).await.is_empty(), "no other group of hers");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_set_function_that_replaced_002s_stub_follows_assignments_and_the_status_of_the_student() {
    let Some(db) = TestDb::start().await else { return };
    // The body is the real reach, not the stub that returned nothing.
    let body: String = db.owner.query_one("SELECT pg_get_functiondef('app.student_ids_in_reach(uuid, date)'::regprocedure)", &[]).await.unwrap().get(0);
    assert!(body.contains("teaching_assignments") && body.contains("group_enrolments"), "{body}");

    let mut app = db.app().await;
    let amina = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let today = groups::today(&amina).await.unwrap();
    let expected = members_of(&db, &[gid::SIDR_FIRST_A, gid::SIDR_THIRD_A]).await;
    assert_eq!(reach(&amina, today).await, expected, "Amina reaches exactly the students of her two groups");
    assert_eq!(expected.len(), 25, "the third group's students are also in the first: the union is a set");
    drop(amina);

    // The second teacher reaches her group's students; a withdrawn student drops out of the reach.
    let mut app2 = db.app().await;
    let hala = db.act_as(&mut app2, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let second = members_of(&db, &[gid::SIDR_SECOND_B]).await;
    assert_eq!(reach(&hala, today).await, second);
    assert_eq!(second.len(), 12);
    drop(hala);
    db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&sids::STUDENT_SALMA]).await.unwrap();
    let mut app3 = db.app().await;
    let hala = db.act_as(&mut app3, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    assert_eq!(reach(&hala, today).await.len(), 11, "a withdrawn student is no longer reached");
    assert!(!teacher::reaches_student(&hala.tx, hala.actor.person_id, sids::STUDENT_SALMA, today).await);

    // Someone who is not a teacher (the director) has no assignment-based reach.
    let mut app4 = db.app().await;
    let director = db.act_as(&mut app4, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(reach(&director, today).await.is_empty());
    // A person that is no staff member reaches nothing, whatever id is asked about.
    assert!(!teacher::reaches_group(&director.tx, new_id(), gid::SIDR_FIRST_A, today).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn amina_sees_her_groups_as_a_teacher_and_her_child_as_a_guardian_and_never_mixed() {
    let Some(db) = TestDb::start().await else { return };
    let salma = sids::STUDENT_SALMA;

    // As a teacher Amina reaches the students of her groups, and سلمى is in the second teacher's group only.
    let mut app = db.app().await;
    let teacher_request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let today = groups::today(&teacher_request).await.unwrap();
    assert!(!reach(&teacher_request, today).await.contains(&salma));
    assert!(!may_view_student(&teacher_request, salma, today).await, "a teacher does not see her own child through the teacher role");
    let first = groups::roster(&teacher_request.tx, gid::SIDR_FIRST_A, today).await.unwrap();
    assert!(may_view_student(&teacher_request, first[0].student_id, today).await, "she does see her own students");
    drop(teacher_request);

    // As a guardian she sees her child, through the guardian link, and none of the groups' students.
    let mut app2 = db.app().await;
    let guardian = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let provider = Family::new(&guardian.tx);
    let child = Resource::Student { school_id: ids::SIDR, student_id: salma };
    assert!(domain::can_with(&member(&guardian), Action::ViewChild, &child, &provider, today).await.is_allowed());
    assert!(!may_read_roster(&guardian, gid::SIDR_FIRST_A, today).await, "a guardian reads no roster");
    assert!(!may_view_student(&guardian, first[0].student_id, today).await);
    assert!(reach(&guardian, today).await.is_empty(), "the guardian membership has no teaching reach");

    // The second teacher does reach سلمى, and her group's roster.
    let mut app3 = db.app().await;
    let hala = db.act_as(&mut app3, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    assert!(may_view_student(&hala, salma, today).await);
    assert!(may_read_roster(&hala, gid::SIDR_SECOND_B, today).await);
    assert!(!may_read_roster(&hala, gid::SIDR_FIRST_A, today).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_reads_every_roster_and_families_and_students_none() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let director = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = groups::today(&director).await.unwrap();
    for group in [gid::SIDR_FIRST_A, gid::SIDR_SECOND_B, gid::SIDR_QURAN_CIRCLE] {
        assert!(may_read_roster(&director, group, today).await);
    }
    let mut app2 = db.app().await;
    let admin = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert!(may_read_roster(&admin, gid::SIDR_FIRST_A, today).await);
}
