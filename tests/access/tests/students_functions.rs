//! The 002 database functions (feature 002 T025, T026; data-model.md "Database functions"):
//! `app.next_school_number`, `app.reveal_contact_number`, `app.guardian_student_ids` and the stub
//! `app.student_ids_in_reach` with its test-only replacement.

use access_tests::fake_reach::{FakeReachRefused, with_fake_reach};
use access_tests::family::{FamilyRows, date, period_start, seed_family};
use access_tests::{TestDb, new_id};
use chrono::NaiveDate;
use seed::ids;
use uuid::Uuid;

const NUMBER: &str = "+213555112233";

async fn sidr_family(db: &TestDb) -> FamilyRows {
    seed_family(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, NUMBER, "1001").await
}

/// Takes one generated school ID in a request of its own, as the application would.
async fn take(db: &TestDb, membership: Uuid) -> String {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    let school = request.actor.school_id;
    let n: String = request.tx.query_one("SELECT app.next_school_number($1)", &[&school]).await.unwrap().get(0);
    request.commit().await.unwrap();
    n
}

/// A student of Sidr with the given school number (written as the owner).
async fn add_student(db: &TestDb, f: &FamilyRows, school_number: &str) {
    let person = new_id();
    db::persons::insert_person(
        &db.owner,
        f.school,
        &db::persons::NewPerson { id: person, name_ar: Some("طالب"), name_latin: None, email: None },
    )
    .await
    .unwrap();
    db.owner
        .execute(
            "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status_since, created_by) \
             VALUES ($1, $2, $3, $4, 'male', DATE '2015-01-01', $5, $6)",
            &[&new_id(), &f.school, &person, &school_number, &period_start(), &f.created_by],
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_school_number_is_atomic_under_concurrent_callers() {
    let Some(db) = TestDb::start().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let (a, b, c, d) = tokio::join!(take(&db, m), take(&db, m), take(&db, m), take(&db, m));
    let mut got = vec![a, b, c, d];
    got.sort();
    assert_eq!(got, ["1", "2", "3", "4"], "two callers received the same number");
    let next: i64 = db
        .owner
        .query_one("SELECT next_value FROM student_number_counters WHERE school_id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(next, 5);
    // The other school counts on its own.
    assert_eq!(take(&db, ids::MEMBERSHIP_NOUR_DIRECTOR).await, "1");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_school_number_skips_ids_the_office_entered() {
    let Some(db) = TestDb::start().await else { return };
    let f = seed_family(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, NUMBER, "1").await;
    // The seeded counter says 3 (the seed wrote one for the fixture); entered IDs 3 and 4 are taken.
    add_student(&db, &f, "3").await;
    add_student(&db, &f, "4").await;
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    assert_eq!(take(&db, m).await, "5", "3 and 4 were entered by hand");
    add_student(&db, &f, "6").await;
    assert_eq!(take(&db, m).await, "7", "6 was entered by hand");
    assert_eq!(take(&db, m).await, "8");
    // Only a generated number advances the counter: entering one by hand does not.
    let next: i64 = db
        .owner
        .query_one("SELECT next_value FROM student_number_counters WHERE school_id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(next, 9);
}

/// Grants `contact_visibility` to a membership, returning the grant's id.
async fn grant_contact(db: &TestDb, membership: Uuid) -> Uuid {
    let id = new_id();
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, reason) \
             VALUES ($1, $2, $3, 'contact_visibility', 'test')",
            &[&id, &ids::SIDR, &membership],
        )
        .await
        .unwrap();
    id
}

async fn reveals(db: &TestDb, membership: Uuid, person: Uuid, on: NaiveDate) -> Vec<String> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    request
        .tx
        .query("SELECT number_e164 FROM app.reveal_contact_number($1, $2)", &[&person, &on])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_number_is_revealed_only_to_a_holder_of_contact_visibility_or_the_person() {
    let Some(db) = TestDb::start().await else { return };
    let f = sidr_family(&db).await;
    let on = date(2026, 11, 30);
    let want = vec![NUMBER.to_string()];

    // The director holds the grant by default; the administrator does not.
    assert_eq!(reveals(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, f.guardian_person, on).await, want);
    assert!(reveals(&db, ids::MEMBERSHIP_SIDR_YUSUF, f.guardian_person, on).await.is_empty(), "no contact_visibility");
    // A teacher without the grant sees nothing; with it, the number (reach is the calling query's check).
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    assert!(reveals(&db, teacher, f.guardian_person, on).await.is_empty());
    let grant = grant_contact(&db, teacher).await;
    assert_eq!(reveals(&db, teacher, f.guardian_person, on).await, want);
    // The administrator gets it by the same grant.
    grant_contact(&db, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(reveals(&db, ids::MEMBERSHIP_SIDR_YUSUF, f.guardian_person, on).await, want);

    // A revoked grant, and an expired one, reveal nothing from the next request on.
    db.owner
        .execute(
            "UPDATE permission_grants SET revoked_at = now(), revoked_by = $2, revoked_reason = 'انتهى التفويض' WHERE id = $1",
            &[&grant, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert!(reveals(&db, teacher, f.guardian_person, on).await.is_empty(), "revoked");
    db.owner
        .execute(
            "UPDATE permission_grants SET granted_at = now() - interval '2 days', ends_at = now() - interval '1 day' \
              WHERE membership_id = $1 AND permission = 'contact_visibility'",
            &[&ids::MEMBERSHIP_SIDR_YUSUF],
        )
        .await
        .unwrap();
    assert!(reveals(&db, ids::MEMBERSHIP_SIDR_YUSUF, f.guardian_person, on).await.is_empty(), "expired");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_person_reads_their_own_number_and_a_guardian_role_never_reads_anyone_elses() {
    let Some(db) = TestDb::start().await else { return };
    let f = sidr_family(&db).await;
    let on = date(2026, 11, 30);
    // Amina's own number.
    db.owner
        .execute(
            "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) VALUES ($1, $2, $3, '+213555445566', $4, $5)",
            &[&new_id(), &ids::SIDR, &ids::PERSON_SIDR_AMINA, &period_start(), &f.created_by],
        )
        .await
        .unwrap();
    let own = vec!["+213555445566".to_string()];
    for membership in [ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::MEMBERSHIP_SIDR_AMINA_TEACHER] {
        assert_eq!(reveals(&db, membership, ids::PERSON_SIDR_AMINA, on).await, own, "the person themselves");
    }
    // In the guardian context she never reads another guardian's number, grant or no grant.
    assert!(reveals(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, f.guardian_person, on).await.is_empty());
    grant_contact(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert!(reveals(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, f.guardian_person, on).await.is_empty(), "a guardian role with a grant");
    // A person with no number has none to reveal.
    assert!(reveals(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::PERSON_SIDR_YUSUF, on).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_number_is_revealed_only_on_the_dates_it_is_current() {
    let Some(db) = TestDb::start().await else { return };
    let f = sidr_family(&db).await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    // Seeded: open from 2026-09-01. Close it on 2026-12-01 and start the next one that day.
    db.owner
        .execute("UPDATE contact_numbers SET ends_on = $2, ended_reason = 'رقم جديد' WHERE id = $1", &[&f.number, &date(2026, 12, 1)])
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) VALUES ($1, $2, $3, '+213555998877', $4, $5)",
            &[&new_id(), &ids::SIDR, &f.guardian_person, &date(2026, 12, 1), &f.created_by],
        )
        .await
        .unwrap();
    for (on, want) in [
        (date(2026, 8, 31), None),
        (date(2026, 9, 1), Some(NUMBER)),
        (date(2026, 11, 30), Some(NUMBER)),
        (date(2026, 12, 1), Some("+213555998877")),
        (date(2027, 6, 1), Some("+213555998877")),
    ] {
        let got = reveals(&db, director, f.guardian_person, on).await;
        assert_eq!(got.iter().map(String::as_str).collect::<Vec<_>>(), want.into_iter().collect::<Vec<_>>(), "on {on}");
    }
}

async fn student_ids(db: &TestDb, membership: Uuid, person: Uuid, on: NaiveDate) -> Vec<Uuid> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    request
        .tx
        .query("SELECT * FROM app.guardian_student_ids($1, $2)", &[&person, &on])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guardian_student_ids_follows_the_half_open_predicate_on_the_boundary_day() {
    let Some(db) = TestDb::start().await else { return };
    let f = sidr_family(&db).await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    // The link is [2026-09-01, 2026-12-01).
    db.owner
        .execute("UPDATE guardian_links SET ends_on = $2, ended_reason = 'انتهاء الوصاية' WHERE id = $1", &[&f.link, &date(2026, 12, 1)])
        .await
        .unwrap();
    for (on, linked) in [
        (date(2026, 8, 31), false),
        (date(2026, 9, 1), true),
        (date(2026, 11, 30), true),
        (date(2026, 12, 1), false),
        (date(2027, 1, 1), false),
    ] {
        let got = student_ids(&db, director, f.guardian_person, on).await;
        assert_eq!(got, if linked { vec![f.student] } else { vec![] }, "on {on}");
    }

    // A link that has not started yet, and one closed on the day it began, are never current today.
    for (starts, ends, reason) in [
        (date(2027, 1, 1), None, None),
        (date(2026, 10, 1), Some(date(2026, 10, 1)), Some("تصحيح في اليوم نفسه")),
    ] {
        db.owner
            .execute(
                "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, ends_on, ended_reason, reason, created_by) \
                 VALUES ($1, $2, $3, $4, 'mother', 1, $5, $6, $7, 'تسجيل', $8)",
                &[&new_id(), &ids::SIDR, &f.guardian, &f.other_student, &starts, &ends, &reason, &f.created_by],
            )
            .await
            .unwrap();
    }
    let today = date(2026, 11, 30);
    assert_eq!(student_ids(&db, director, f.guardian_person, today).await, vec![f.student]);
    for on in [date(2026, 9, 30), date(2026, 10, 1), date(2026, 10, 2)] {
        assert!(!student_ids(&db, director, f.guardian_person, on).await.contains(&f.other_student), "the empty period on {on}");
    }
    assert!(student_ids(&db, director, f.guardian_person, date(2027, 1, 1)).await.contains(&f.other_student));
    assert!(!student_ids(&db, director, f.guardian_person, date(2026, 12, 31)).await.contains(&f.other_student));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shared_surname_or_phone_links_nobody() {
    let Some(db) = TestDb::start().await else { return };
    let f = sidr_family(&db).await;
    // Another person with the same name and the same registered number, and no link.
    let relative = new_id();
    db::persons::insert_person(
        &db.owner,
        ids::SIDR,
        &db::persons::NewPerson { id: relative, name_ar: Some("فاطمة بن علي"), name_latin: Some("Fatima Benali"), email: None },
    )
    .await
    .unwrap();
    db.owner
        .execute(
            "INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
            &[&new_id(), &ids::SIDR, &relative, &f.created_by],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&new_id(), &ids::SIDR, &relative, &NUMBER, &period_start(), &f.created_by],
        )
        .await
        .unwrap();
    let today = date(2026, 11, 30);
    assert_eq!(student_ids(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, f.guardian_person, today).await, vec![f.student]);
    assert!(student_ids(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, relative, today).await.is_empty());
}

async fn reach(db: &TestDb, membership: Uuid, on: NaiveDate) -> Vec<Uuid> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    request
        .tx
        .query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&membership, &on])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_reach_stub_returns_nobody_and_the_test_only_fake_replaces_it() {
    let Some(db) = TestDb::start().await else { return };
    let f = sidr_family(&db).await;
    let on = date(2026, 11, 30);
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;

    // Shipped behaviour: the stub gives every membership an empty set, teachers included.
    for membership in [teacher, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_YUSUF] {
        assert!(reach(&db, membership, on).await.is_empty(), "the stub must return no row");
    }

    // The fake gives the teacher exactly the listed students, and nobody else any.
    with_fake_reach(&db, &[(teacher, &[f.student])]).await.expect("no group_enrolments yet");
    assert_eq!(reach(&db, teacher, on).await, vec![f.student]);
    assert!(reach(&db, ids::MEMBERSHIP_SIDR_YUSUF, on).await.is_empty());
    assert!(reach(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, on).await.is_empty());
    // A later call replaces the earlier one.
    with_fake_reach(&db, &[(teacher, &[f.other_student]), (ids::MEMBERSHIP_SIDR_YUSUF, &[f.student, f.other_student])]).await.unwrap();
    assert_eq!(reach(&db, teacher, on).await, vec![f.other_student]);
    assert_eq!(reach(&db, ids::MEMBERSHIP_SIDR_YUSUF, on).await.len(), 2);
    with_fake_reach(&db, &[]).await.unwrap();
    assert!(reach(&db, teacher, on).await.is_empty());

    // The replacement kept the privileges: it is still the same, listed, app-callable function.
    let acl_ok: bool = db
        .owner
        .query_one(
            "SELECT has_function_privilege('manbitna_app', 'app.student_ids_in_reach(uuid, date)', 'EXECUTE') \
                AND NOT has_function_privilege('public', 'app.student_ids_in_reach(uuid, date)', 'EXECUTE')",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(acl_ok);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_fake_reach_refuses_once_group_enrolments_exists() {
    let Some(db) = TestDb::start().await else { return };
    let f = sidr_family(&db).await;
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    with_fake_reach(&db, &[(teacher, &[f.student])]).await.unwrap();

    // Feature 003 arrives (its table stands in for it): the fake must not install itself again.
    db.owner.batch_execute("CREATE TABLE public.group_enrolments (id uuid PRIMARY KEY)").await.unwrap();
    let refused = with_fake_reach(&db, &[(teacher, &[f.other_student])]).await;
    assert_eq!(refused, Err(FakeReachRefused::RealReachExists));
    assert!(refused.unwrap_err().to_string().contains("feature 003"));
    // ... and it changed nothing.
    assert_eq!(reach(&db, teacher, date(2026, 11, 30)).await, vec![f.student]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_functions_are_invoker_functions_the_app_role_may_execute() {
    let Some(db) = TestDb::start().await else { return };
    // SECURITY INVOKER (row-level security applies) for all four, none callable by PUBLIC.
    let rows = db
        .owner
        .query(
            "SELECT p.proname::text, p.prosecdef, has_function_privilege('manbitna_app', p.oid, 'EXECUTE'), \
                    has_function_privilege('public', p.oid, 'EXECUTE') \
               FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND p.proname IN \
                    ('next_school_number', 'reveal_contact_number', 'guardian_student_ids', 'student_ids_in_reach', \
                     'check_self_link', 'reject_append_only_change') \
              ORDER BY 1",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 6);
    for r in &rows {
        let name: String = r.get(0);
        assert!(!r.get::<_, bool>(1), "{name} must be SECURITY INVOKER");
        assert!(!r.get::<_, bool>(3), "{name} must not be executable by PUBLIC");
        let app_callable = !matches!(name.as_str(), "check_self_link" | "reject_append_only_change");
        assert_eq!(r.get::<_, bool>(2), app_callable, "{name}: manbitna_app EXECUTE");
    }
}
