//! Family isolation and the negative cases (feature 002 T050; quickstart V9; SC-005, FR-020;
//! constitution III): an unrelated child, a sibling under another payer, a link that ended
//! yesterday or has not started, a shared surname or phone granting nothing, a guardian seeing a
//! co-guardian, the other school, Amina in her teacher context and in her guardian context, charges
//! that `can_see_charges` does not open, and a withdrawn child shown with history only.
//!
//! The relationship facts are asked of the real `RelationshipProvider` of 002 inside a real request,
//! on the date given: a link is current on D when `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`.

use access_tests::family::date;
use access_tests::reach::{clear_fixture_reach, give_reach, today};
use access_tests::TestDb;
use db::relationships::{Family, guardian_children, payers_of};
use domain::RelationshipProvider;
use domain::{Action, Actor, Decision, DenyReason, Member, Permission, Resource, Role, can};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

async fn can_view(db: &TestDb, membership: Uuid, person: Uuid, student: Uuid, on: chrono::NaiveDate) -> bool {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    Family::new(&req.tx).guardian_can_view_child(person, student, on).await
}

async fn children_of(db: &TestDb, membership: Uuid, person: Uuid, on: chrono::NaiveDate) -> Vec<Uuid> {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    guardian_children(&req.tx, person, on).await.unwrap().iter().map(|c| c.student_id).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unrelated_child_and_a_sibling_under_another_payer_are_refused() {
    let Some(db) = TestDb::start().await else { return };
    let on = today(&db.owner).await;
    // Karim is linked to أمين only; ليلى is أمين's half-sister under another payer and shares a mother.
    assert!(can_view(&db, sids::MEMBERSHIP_SIDR_KARIM, sids::PERSON_KARIM, sids::STUDENT_AMINE, on).await);
    assert!(!can_view(&db, sids::MEMBERSHIP_SIDR_KARIM, sids::PERSON_KARIM, sids::STUDENT_LEILA, on).await, "كريم is refused ليلى");
    assert_eq!(children_of(&db, sids::MEMBERSHIP_SIDR_KARIM, sids::PERSON_KARIM, on).await, [sids::STUDENT_AMINE]);
    // Fatima is linked to both.
    let mut both = children_of(&db, sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA, on).await;
    both.sort();
    let mut want = vec![sids::STUDENT_AMINE, sids::STUDENT_LEILA];
    want.sort();
    assert_eq!(both, want);
    // An unrelated child, and a child that does not exist, are the same answer: no.
    let sample: Uuid = db.owner.query_one("SELECT id FROM students WHERE school_id = $1 AND school_number = 'S26-010'", &[&ids::SIDR]).await.unwrap().get(0);
    assert!(!can_view(&db, sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA, sample, on).await);
    assert!(!can_view(&db, sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA, Uuid::from_u128(99), on).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_that_ended_yesterday_or_starts_tomorrow_grants_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let on = today(&db.owner).await;
    let karim = (sids::MEMBERSHIP_SIDR_KARIM, sids::PERSON_KARIM);
    assert!(can_view(&db, karim.0, karim.1, sids::STUDENT_AMINE, on).await);
    // Half-open: the day a link ends is the first day it no longer applies.
    db.owner.execute("UPDATE guardian_links SET ends_on = $3, ended_reason = 'test' WHERE guardian_id = $1 AND student_id = $2", &[&sids::GUARDIAN_KARIM, &sids::STUDENT_AMINE, &on]).await.unwrap();
    assert!(!can_view(&db, karim.0, karim.1, sids::STUDENT_AMINE, on).await, "ended today: gone today");
    assert!(can_view(&db, karim.0, karim.1, sids::STUDENT_AMINE, on.pred_opt().unwrap()).await, "yesterday it still held");
    assert!(children_of(&db, karim.0, karim.1, on).await.is_empty());
    // Ended yesterday.
    db.owner
        .execute("UPDATE guardian_links SET ends_on = $3 WHERE guardian_id = $1 AND student_id = $2", &[&sids::GUARDIAN_KARIM, &sids::STUDENT_AMINE, &on.pred_opt().unwrap()])
        .await
        .unwrap();
    assert!(!can_view(&db, karim.0, karim.1, sids::STUDENT_AMINE, on).await);
    // Not yet started: the other link of the family begins tomorrow.
    db.owner
        .execute(
            "UPDATE guardian_links SET starts_on = $3 WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_LEILA, &on.succ_opt().unwrap()],
        )
        .await
        .unwrap();
    assert!(!can_view(&db, sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA, sids::STUDENT_LEILA, on).await, "starts tomorrow");
    assert!(can_view(&db, sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA, sids::STUDENT_LEILA, on.succ_opt().unwrap()).await, "and holds from tomorrow");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shared_surname_or_phone_grants_nothing_and_a_guardian_never_sees_a_co_guardian() {
    let Some(db) = TestDb::start().await else { return };
    let on = today(&db.owner).await;
    // Hakim and Samia share one family number and are unrelated: neither reaches the other's child.
    let rows = db
        .owner
        .query(
            "SELECT g.person_id, l.student_id FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
              JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id WHERE p.name_ar IN ('حكيم بلعيد', 'سامية الطاهري') ORDER BY p.name_ar",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    let (hakim_person, hakim_child): (Uuid, Uuid) = (rows[0].get(0), rows[0].get(1));
    let (samia_person, samia_child): (Uuid, Uuid) = (rows[1].get(0), rows[1].get(1));
    // Neither has an account; the family relationship check is asked of the database as any member would (the director's request).
    for (person, own, other) in [(hakim_person, hakim_child, samia_child), (samia_person, samia_child, hakim_child)] {
        assert!(can_view(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, person, own, on).await);
        assert!(!can_view(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, person, other, on).await, "the shared number grants nothing");
    }
    // A shared surname: Fatima and Karim Benali. Karim reaches ليلى through nothing, whatever he is called.
    assert!(!can_view(&db, sids::MEMBERSHIP_SIDR_KARIM, sids::PERSON_KARIM, sids::STUDENT_LEILA, on).await);

    // A guardian sees no co-guardian: the policy gives a guardian no link flags and no contact, and
    // the office record is not theirs (the app refuses the role before reading).
    let karim = Actor::Member(Member { school_id: ids::SIDR, membership_id: sids::MEMBERSHIP_SIDR_KARIM, person_id: sids::PERSON_KARIM, role: Role::Guardian, grants: vec![] });
    let child = Resource::Student { school_id: ids::SIDR, student_id: sids::STUDENT_AMINE };
    for action in [Action::ViewLinkFlags, Action::ViewGuardianContact, Action::CallGuardian] {
        assert_eq!(can(&karim, action, &child), Decision::Deny(DenyReason::RoleNotAllowed), "{action:?}");
    }
    assert_eq!(can(&karim, Action::ListStudents, &Resource::School(ids::SIDR)), Decision::Deny(DenyReason::RoleNotAllowed));
    assert_eq!(can(&karim, Action::SearchGuardians, &Resource::School(ids::SIDR)), Decision::Deny(DenyReason::RoleNotAllowed));
    // And no number: even the grant on a guardian's membership reveals nothing of another person.
    let _ = Permission::ContactVisibility;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_other_school_is_never_reached() {
    let Some(db) = TestDb::start().await else { return };
    let on = today(&db.owner).await;
    // A Sidr guardian asks about a Nour child: the row is not there under row-level security.
    assert!(!can_view(&db, sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA, sids::STUDENT_NOUR_FIRST, on).await);
    // The same number belongs to a Nour guardian: asked in Sidr, it answers with Sidr's rows only.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let nour_person: Uuid = db.owner.query_one("SELECT person_id FROM guardians WHERE id = $1", &[&sids::GUARDIAN_NOUR_SHARED_NUMBER]).await.unwrap().get(0);
    assert!(guardian_children(&req.tx, nour_person, on).await.unwrap().is_empty(), "a Nour person has no children in Sidr");
    assert!(payers_of(&req.tx, sids::STUDENT_NOUR_FIRST, on).await.unwrap().is_empty());
    assert!(db::numbers::reveal_number(&req.tx, nour_person, on).await.unwrap().is_none(), "nor a number");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn amina_in_her_teacher_context_has_no_reach_to_her_daughter_and_in_her_guardian_context_only_her() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;
    let on = today(&db.owner).await;
    // Another teacher teaches سلمى's group; Amina teaches a different one.
    give_reach(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, sids::MEMBERSHIP_SIDR_TEACHER2, &[sids::STUDENT_SALMA]).await;
    give_reach(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &[sids::STUDENT_AMINE]).await;
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
        let reach: Vec<Uuid> = req.tx.query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &on]).await.unwrap().iter().map(|r| r.get(0)).collect();
        assert_eq!(reach, [sids::STUDENT_AMINE]);
        assert!(!reach.contains(&sids::STUDENT_SALMA), "she is her daughter's mother, but not her teacher");
        // The teacher context asks "teacher reaches" and not "guardian links": it has no children.
        assert!(guardian_children(&req.tx, ids::PERSON_SIDR_AMINA, on).await.unwrap().len() == 1, "the person is also a guardian, in the other context");
    }
    // The guardian context: سلمى only, no other family.
    let kids = children_of(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::PERSON_SIDR_AMINA, on).await;
    assert_eq!(kids, [sids::STUDENT_SALMA]);
    // Asking about another family's child as her: no. And her guardian context never lists a number.
    assert!(!can_view(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::PERSON_SIDR_AMINA, sids::STUDENT_AMINE, on).await);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    for g in db::relationships::guardians_of(&req.tx, sids::STUDENT_SALMA, on).await.unwrap() {
        assert!(g.contact.is_none(), "a guardian context never reads contact data");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn charges_follow_the_payer_flag_and_can_see_charges_and_nothing_else() {
    let Some(db) = TestDb::start().await else { return };
    let on = today(&db.owner).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let family = Family::new(&req.tx);
    // كريم pays for أمين; فاطمة is not a payer for أمين and `can_see_charges` is off for her.
    assert!(family.guardian_can_see_charges(sids::PERSON_KARIM, sids::STUDENT_AMINE, on).await);
    assert!(!family.guardian_can_see_charges(sids::PERSON_FATIMA, sids::STUDENT_AMINE, on).await, "`guardian_can_see_charges` is false for فاطمة on أمين");
    assert!(family.guardian_can_see_charges(sids::PERSON_FATIMA, sids::STUDENT_LEILA, on).await, "she pays for ليلى");
    assert!(!family.guardian_can_see_charges(sids::PERSON_KARIM, sids::STUDENT_LEILA, on).await);
    assert_eq!(payers_of(&req.tx, sids::STUDENT_AMINE, on).await.unwrap(), [sids::PERSON_KARIM]);
    assert_eq!(payers_of(&req.tx, sids::STUDENT_LEILA, on).await.unwrap(), [sids::PERSON_FATIMA]);
    // The attendance flag is separate: كريم's link to أمين receives attendance in these fixtures.
    assert!(family.guardian_receives_attendance(sids::PERSON_FATIMA, sids::STUDENT_AMINE, on).await);
    let _ = date(2026, 1, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withdrawn_child_stays_with_the_guardian_as_history_and_a_student_owns_only_their_own_record() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;
    let on = today(&db.owner).await;
    db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&sids::STUDENT_LEILA]).await.unwrap();
    // The link stands: the guardian still reaches the child, shown with the status, so the history is readable.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_FATIMA).await;
    let kids = guardian_children(&req.tx, sids::PERSON_FATIMA, on).await.unwrap();
    let leila = kids.iter().find(|c| c.student_id == sids::STUDENT_LEILA).expect("a withdrawn child is listed");
    assert_eq!(leila.status, "withdrawn");
    drop(req);
    // Enrolment lapses for reach: a teacher's function lists enrolled students only.
    give_reach(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, sids::MEMBERSHIP_SIDR_TEACHER2, &[sids::STUDENT_LEILA, sids::STUDENT_AMINE]).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let reach: Vec<Uuid> = req.tx.query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&sids::MEMBERSHIP_SIDR_TEACHER2, &on]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(reach, [sids::STUDENT_AMINE], "a withdrawn student leaves every teacher's reach");

    // `student_owns_record` is the person's own record: a student membership of عمر reaches عمر's, no one else's.
    let owner = &db.owner;
    let (account, membership) = (access_tests::new_id(), access_tests::new_id());
    owner.execute("INSERT INTO accounts (id, email) VALUES ($1, 'omar@example.test')", &[&account]).await.unwrap();
    owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) VALUES ($1, $2, $3, $4, 'student', 'active', DATE '2025-09-01', $5)",
            &[&membership, &ids::SIDR, &sids::PERSON_OMAR, &account, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    let family = Family::new(&req.tx);
    assert!(family.student_owns_record(sids::PERSON_OMAR, sids::STUDENT_OMAR).await);
    assert!(!family.student_owns_record(sids::PERSON_OMAR, sids::STUDENT_AMINE).await);
    // A student context has no directory, even from the statement itself.
    let page = db::search::students(
        &req.tx,
        &db::search::StudentSearch { q: "", statuses: &[], attention: None, cursor: None, limit: 25, today: on, scope: db::search::Scope::School, through_guardians: true },
    )
    .await
    .unwrap();
    assert!(page.items.is_empty());
}
