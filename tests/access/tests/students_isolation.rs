//! Tenant isolation of the student and family tables (feature 002 T022; extends 001 T033;
//! constitution II; quickstart V17).
//!
//! Every 002 tenant table returns nothing of the other school, including the **same phone number
//! registered in both fixture schools**; writes into another school fail; composite foreign keys
//! keep a row inside its school. The import tables are added by T077.

use access_tests::family::{SHARED_NUMBER, date, period_start, seed_both_schools};
use access_tests::{ACTIVE_MEMBERSHIPS, STUDENT_TABLES, TestDb, new_id, sqlstate};
use seed::ids;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_student_table_holds_rows_of_both_schools_and_each_actor_sees_only_its_own() {
    let Some(db) = TestDb::start().await else { return };
    seed_both_schools(&db.owner).await;

    // The rows exist in both schools, so the checks below mean something.
    for (table, key) in STUDENT_TABLES {
        for school in [ids::SIDR, ids::NOUR] {
            let n: i64 = db
                .owner
                .query_one(&format!("SELECT count(*) FROM {table} WHERE {key} = $1"), &[&school])
                .await
                .unwrap()
                .get(0);
            assert!(n > 0, "no `{table}` row of school {school}");
        }
    }

    for (who, membership, school) in ACTIVE_MEMBERSHIPS {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        for (table, key) in STUDENT_TABLES {
            let own: i64 = db
                .owner
                .query_one(&format!("SELECT count(*) FROM {table} WHERE {key} = $1"), &[&school])
                .await
                .unwrap()
                .get(0);
            let row = request
                .tx
                .query_one(
                    &format!("SELECT count(*), count(*) FILTER (WHERE {key} <> $1) FROM {table}"),
                    &[&school],
                )
                .await
                .unwrap();
            let (seen, foreign): (i64, i64) = (row.get(0), row.get(1));
            assert_eq!(foreign, 0, "{who} sees {foreign} row(s) of the other school in `{table}`");
            assert_eq!(seen, own, "{who} sees {seen} of its school's {own} rows in `{table}`");
        }
        // The view over the status history follows the same wall.
        let periods: i64 = request.tx.query_one("SELECT count(*) FROM student_enrolment_periods", &[]).await.unwrap().get(0);
        let own_periods: i64 = db
            .owner
            .query_one("SELECT count(*) FROM student_enrolment_periods WHERE school_id = $1", &[&school])
            .await
            .unwrap()
            .get(0);
        assert!(own_periods >= 2);
        assert_eq!(periods, own_periods, "{who}: the enrolment periods of its own school, all of them");
        let foreign: i64 = request
            .tx
            .query_one("SELECT count(*) FROM student_enrolment_periods WHERE school_id <> $1", &[&school])
            .await
            .unwrap()
            .get(0);
        assert_eq!(foreign, 0, "{who}: the view leaks the other school");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_same_phone_number_in_both_schools_is_never_found_across_them() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let on = date(2026, 11, 30);

    // The number really is registered twice, once per school.
    let total: i64 = db
        .owner
        .query_one("SELECT count(*) FROM contact_numbers WHERE number_e164 = $1", &[&SHARED_NUMBER])
        .await
        .unwrap()
        .get(0);
    assert_eq!(total, 2);

    for (membership, own, other) in [
        (ids::MEMBERSHIP_SIDR_DIRECTOR, sidr, nour),
        (ids::MEMBERSHIP_NOUR_DIRECTOR, nour, sidr),
    ] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        // Searching by the number finds this school's row only.
        let found = request
            .tx
            .query("SELECT id, person_id FROM contact_numbers WHERE number_e164 = $1", &[&SHARED_NUMBER])
            .await
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].get::<_, Uuid>(0), own.number);
        assert_eq!(found[0].get::<_, Uuid>(1), own.guardian_person);
        // Revealing goes through the function: the own guardian's number, never the other school's.
        let mine = request
            .tx
            .query("SELECT contact_number_id FROM app.reveal_contact_number($1, $2)", &[&own.guardian_person, &on])
            .await
            .unwrap();
        assert_eq!(mine.len(), 1, "the director holds contact_visibility");
        let theirs = request
            .tx
            .query("SELECT contact_number_id FROM app.reveal_contact_number($1, $2)", &[&other.guardian_person, &on])
            .await
            .unwrap();
        assert!(theirs.is_empty(), "the other school's number was revealed");
        // The family functions know only this school's rows.
        let linked: Vec<Uuid> = request
            .tx
            .query("SELECT * FROM app.guardian_student_ids($1, $2)", &[&other.guardian_person, &on])
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert!(linked.is_empty(), "guardian_student_ids reached the other school");
        let linked: Vec<Uuid> = request
            .tx
            .query("SELECT * FROM app.guardian_student_ids($1, $2)", &[&own.guardian_person, &on])
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert_eq!(linked, vec![own.student]);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_school_number_is_unique_per_school_only() {
    let Some(db) = TestDb::start().await else { return };
    // seed_both_schools gives both schools the school number 1001.
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let numbers: Vec<(Uuid, String)> = db
        .owner
        .query("SELECT school_id, school_number FROM students WHERE id = ANY($1)", &[&vec![sidr.student, nour.student]])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert_eq!(numbers.len(), 2);
    assert!(numbers.iter().all(|(_, n)| n == "1001"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn writes_into_another_school_fail_or_touch_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let (_, nour) = seed_both_schools(&db.owner).await;

    // Updates reach only the caller's rows: the other school's rows are invisible, so 0 are touched.
    {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        for statement in [
            "UPDATE students SET adult_learner = true WHERE school_id = $1",
            "UPDATE guardians SET contact_language = 'fr' WHERE school_id = $1",
            "UPDATE contact_numbers SET ended_reason = 'x' WHERE school_id = $1",
            "UPDATE guardian_links SET ended_by = NULL WHERE school_id = $1",
            "UPDATE student_number_counters SET next_value = 99 WHERE school_id = $1",
        ] {
            let touched = request.tx.execute(statement, &[&nour.school]).await.unwrap();
            assert_eq!(touched, 0, "{statement}");
        }
    }

    // Inserts with the other school's id fail the policy's WITH CHECK. Each failure aborts its
    // transaction, so each gets its own request.
    {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let err = request
            .tx
            .execute(
                "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status_since, created_by) \
                 VALUES ($1, $2, $3, 'X1', 'male', DATE '2015-01-01', DATE '2026-09-01', $4)",
                &[&new_id(), &nour.school, &nour.student_person, &nour.created_by],
            )
            .await
            .expect_err("a student of another school");
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    }
    {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let err = request
            .tx
            .execute("INSERT INTO student_number_counters (school_id, next_value) VALUES ($1, 5)", &[&nour.school])
            .await
            .expect_err("a counter of another school");
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    }

    // The generated school ID of another school is refused by the same policy.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = request
        .tx
        .query("SELECT app.next_school_number($1)", &[&ids::NOUR])
        .await
        .expect_err("a counter of another school");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");

    // Nour's data is untouched.
    let n: i64 = db
        .owner
        .query_one("SELECT next_value FROM student_number_counters WHERE school_id = $1", &[&ids::NOUR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(n, 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn composite_foreign_keys_keep_family_rows_inside_their_school() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;

    // Even the owner cannot link a Sidr row to a Nour row: each statement mixes the schools.
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    let mixes: [(&str, Vec<Box<dyn tokio_postgres::types::ToSql + Sync>>); 5] = [
        (
            // a Sidr link to a Nour student
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, reason, created_by) \
             VALUES ($1, $2, $3, $4, 'father', 2, $5, 'enrolment', $6)",
            vec![Box::new(new_id()), Box::new(ids::SIDR), Box::new(sidr.guardian), Box::new(nour.student), Box::new(period_start()), Box::new(sidr.created_by)],
        ),
        (
            // a Sidr link to a Nour guardian
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, reason, created_by) \
             VALUES ($1, $2, $3, $4, 'father', 2, $5, 'enrolment', $6)",
            vec![Box::new(new_id()), Box::new(ids::SIDR), Box::new(nour.guardian), Box::new(sidr.student), Box::new(period_start()), Box::new(sidr.created_by)],
        ),
        (
            // a Sidr number for a Nour person
            "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) \
             VALUES ($1, $2, $3, '+213555000111', $4, $5)",
            vec![Box::new(new_id()), Box::new(ids::SIDR), Box::new(nour.guardian_person), Box::new(period_start()), Box::new(sidr.created_by)],
        ),
        (
            // a Sidr status change for a Nour student
            "INSERT INTO student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
             VALUES ($1, $2, $3, 'enrolled', 'withdrawn', $4, 'انسحاب', $5)",
            vec![Box::new(new_id()), Box::new(ids::SIDR), Box::new(nour.student), Box::new(date(2026, 10, 1)), Box::new(sidr.created_by)],
        ),
        (
            // a Sidr student made by a Nour membership
            "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status_since, created_by) \
             VALUES ($1, $2, $3, 'X2', 'male', DATE '2015-01-01', $4, $5)",
            vec![Box::new(new_id()), Box::new(ids::SIDR), Box::new(sidr.guardian_person), Box::new(period_start()), Box::new(nour.created_by)],
        ),
    ];
    for (statement, params) in &mixes {
        let refs: Vec<&(dyn tokio_postgres::types::ToSql + Sync)> = params.iter().map(|b| b.as_ref()).collect();
        let savepoint = tx.savepoint("mix").await.unwrap();
        let err = savepoint.execute(*statement, &refs).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("23503"), "{statement}: {err}");
    }
}
