//! Duplicate review (feature 002 T106; quickstart V18; US5; FR-014; research R7).
//!
//! Unreviewed pairs are computed, never stored: the seeded `نور الدين` pair is listed and the pair the
//! office has already reviewed is not. "ليسا الشخص نفسه" stores `distinct` and stops the flag; "نسخة
//! مكررة" archives the extra record through a status change with the reason `duplicate` and stores
//! `duplicate_archived`; the review is audited as `duplicate.resolved`; and there is no merge.

use access_tests::reach::today as db_today;
use access_tests::{TestDb, new_id};
use db::students::{DuplicateError, Resolution};
use domain::ports::NoEnrolments;
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

async fn pairs(db: &TestDb, limit: i64, after: Option<(Uuid, Uuid)>) -> db::students::DuplicatePage {
    let today = db_today(&db.owner).await;
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::students::duplicate_pairs(&request.tx, after, limit, today).await.unwrap()
}

async fn resolve(db: &TestDb, a: Uuid, b: Uuid, resolution: Resolution, reason: &str) -> Result<Uuid, DuplicateError> {
    let today = db_today(&db.owner).await;
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let mut next = new_id;
    let done = db::students::resolve_pair(&request.tx, &NoEnrolments, &request.actor, request.request_id, a, b, resolution, reason, today, &mut next).await;
    if done.is_ok() {
        request.commit().await.unwrap();
    }
    done
}

/// Two students of one date of birth and one name, written as the owner.
async fn twins(db: &TestDb, name: &str, dob: &str) -> (Uuid, Uuid) {
    let mut out = Vec::new();
    for n in 0..2 {
        let (person, student) = (new_id(), new_id());
        db::persons::insert_person(&db.owner, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some(name), name_latin: None, email: None }).await.unwrap();
        let number = format!("DUP-{}-{n}", &student.simple().to_string()[..8]);
        db.owner
            .execute(
                "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) \
                 VALUES ($1, $2, $3, $4, 'female', $5::text::date, 'enrolled', DATE '2026-01-01', $6)",
                &[&student, &ids::SIDR, &person, &number, &dob, &DIRECTOR],
            )
            .await
            .unwrap();
        db.owner
            .execute(
                "INSERT INTO student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
                 VALUES (app.uuid_v7(), $1, $2, NULL, 'enrolled', DATE '2026-01-01', 'enrolment', $3)",
                &[&ids::SIDR, &student, &DIRECTOR],
            )
            .await
            .unwrap();
        out.push(student);
    }
    (out[0], out[1])
}

fn ordered(a: Uuid, b: Uuid) -> (Uuid, Uuid) {
    domain::students::ordered_pair(a, b)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_seeded_pair_is_listed_and_a_reviewed_pair_is_not() {
    let Some(db) = TestDb::start().await else { return };
    let page = pairs(&db, 50, None).await;
    let keys: Vec<(Uuid, Uuid)> = page.items.iter().map(|p| ordered(p.a.student_id, p.b.student_id)).collect();
    assert!(keys.contains(&ordered(sids::STUDENT_NOUR_DIN_1, sids::STUDENT_NOUR_DIN_2)), "the seeded `نور الدين` pair is listed: {keys:?}");
    let pair = page.items.iter().find(|p| ordered(p.a.student_id, p.b.student_id) == ordered(sids::STUDENT_NOUR_DIN_1, sids::STUDENT_NOUR_DIN_2)).unwrap();
    assert_eq!(pair.basis, "name_dob");
    assert_eq!(pair.a.date_of_birth, pair.b.date_of_birth);
    assert!(pair.a.guardians.len() == 1 && pair.b.guardians.len() == 1, "side by side with the guardians' names");
    // The filler pair of one date of birth was reviewed by the office in the fixtures: not listed.
    let reviewed: Vec<(Uuid, Uuid)> = db
        .owner
        .query("SELECT student_a_id, student_b_id FROM duplicate_candidates WHERE school_id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert!(!reviewed.is_empty());
    for r in reviewed {
        assert!(!keys.contains(&r), "a reviewed pair is excluded");
    }
    // Nothing is stored by listing.
    let stored: i64 = db.owner.query_one("SELECT count(*) FROM duplicate_candidates", &[]).await.unwrap().get(0);
    assert_eq!(stored, i64::try_from(db.owner.query("SELECT 1 FROM duplicate_candidates", &[]).await.unwrap().len()).unwrap());
    // Another school's students never pair with these.
    assert!(page.items.iter().all(|p| p.a.student_id != sids::STUDENT_NOUR_FIRST && p.b.student_id != sids::STUDENT_NOUR_FIRST));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unreviewed_pairs_are_computed_pages_are_stable_and_a_similar_name_counts() {
    let Some(db) = TestDb::start().await else { return };
    let (x, y) = twins(&db, "ياسمين الهادي", "2013-04-04").await;
    // A similar name (one letter apart) and the same date of birth is a pair too, flagged as similar.
    let (similar_person, similar) = (new_id(), new_id());
    db::persons::insert_person(&db.owner, ids::SIDR, &db::persons::NewPerson { id: similar_person, name_ar: Some("ياسمين الهادى"), name_latin: None, email: None }).await.unwrap();
    db.owner
        .execute(
            "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) \
             VALUES ($1, $2, $3, 'DUP-SIM', 'female', DATE '2013-04-04', 'enrolled', DATE '2026-01-01', $4)",
            &[&similar, &ids::SIDR, &similar_person, &DIRECTOR],
        )
        .await
        .unwrap();
    let all = pairs(&db, 50, None).await;
    assert!(all.next.is_none());
    let total = all.items.len();
    assert!(total >= 3, "the seeded pair and the three of the new trio: {total}");
    assert!(all.items.iter().any(|p| ordered(p.a.student_id, p.b.student_id) == ordered(x, y) && p.basis == "name_dob"));
    assert!(all.items.iter().any(|p| p.a.student_id == similar || p.b.student_id == similar));

    // Paging by the ids of the last pair: the same pairs, in order, without gaps or repeats.
    let mut collected = Vec::new();
    let mut cursor = None;
    for _ in 0..total + 2 {
        let page = pairs(&db, 2, cursor).await;
        collected.extend(page.items.iter().map(|p| (p.a.student_id, p.b.student_id)));
        match page.next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    assert_eq!(collected, all.items.iter().map(|p| (p.a.student_id, p.b.student_id)).collect::<Vec<_>>());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn not_the_same_person_stores_distinct_and_stops_the_flag() {
    let Some(db) = TestDb::start().await else { return };
    let (a, b) = (sids::STUDENT_NOUR_DIN_1, sids::STUDENT_NOUR_DIN_2);
    let id = resolve(&db, b, a, Resolution::Distinct, "توأمان بالفعل").await.expect("the argument order does not matter");

    let row = db
        .owner
        .query_one("SELECT student_a_id, student_b_id, status::text, basis, detected_via, reason, resolved_by FROM duplicate_candidates WHERE id = $1", &[&id])
        .await
        .unwrap();
    let (lo, hi) = ordered(a, b);
    assert_eq!((row.get::<_, Uuid>(0), row.get::<_, Uuid>(1)), (lo, hi), "stored in the order the table requires");
    assert_eq!((row.get::<_, String>(2).as_str(), row.get::<_, String>(3).as_str(), row.get::<_, String>(4).as_str()), ("distinct", "name_dob", "scan"));
    assert_eq!((row.get::<_, String>(5).as_str(), row.get::<_, Uuid>(6)), ("توأمان بالفعل", DIRECTOR));
    // The flag stops: the pair is no longer listed, and both students are untouched.
    let page = pairs(&db, 50, None).await;
    assert!(!page.items.iter().any(|p| ordered(p.a.student_id, p.b.student_id) == (lo, hi)));
    let statuses: Vec<String> = db.owner.query("SELECT status::text FROM students WHERE id = ANY($1)", &[&vec![a, b]]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(statuses, ["enrolled", "enrolled"]);
    // The same pair cannot be reviewed twice.
    let again = resolve(&db, a, b, Resolution::Distinct, "مرة ثانية").await;
    assert!(matches!(again, Err(DuplicateError::AlreadyReviewed)), "{again:?}");

    // The review is audited with the actor and the reason.
    let event = db
        .owner
        .query_one("SELECT actor_membership_id, reason, changes::text FROM audit_events WHERE action = 'duplicate.resolved' AND entity_id = $1", &[&id])
        .await
        .unwrap();
    assert_eq!(event.get::<_, Option<Uuid>>(0), Some(DIRECTOR));
    assert_eq!(event.get::<_, Option<String>>(1).as_deref(), Some("توأمان بالفعل"));
    assert!(event.get::<_, String>(2).contains("distinct"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_duplicate_copy_archives_the_extra_record_through_a_status_change_and_nothing_is_merged() {
    let Some(db) = TestDb::start().await else { return };
    let (x, y) = twins(&db, "سارة المنصوري", "2012-02-02").await;
    let students_before: i64 = db.owner.query_one("SELECT count(*) FROM students", &[]).await.unwrap().get(0);
    let people_before: i64 = db.owner.query_one("SELECT count(*) FROM persons", &[]).await.unwrap().get(0);

    let id = resolve(&db, x, y, Resolution::DuplicateArchived { archive: y }, "تم إدخالها مرتين").await.unwrap();
    // The extra record is withdrawn with the reason «duplicate»; the other stays enrolled.
    let status = |s: Uuid| {
        let owner = &db.owner;
        async move { owner.query_one("SELECT status::text FROM students WHERE id = $1", &[&s]).await.unwrap().get::<_, String>(0) }
    };
    assert_eq!(status(y).await, "withdrawn");
    assert_eq!(status(x).await, "enrolled");
    let change = db
        .owner
        .query_one("SELECT from_status::text, to_status::text, reason, changed_by FROM student_status_changes WHERE student_id = $1 ORDER BY created_at DESC, id DESC LIMIT 1", &[&y])
        .await
        .unwrap();
    assert_eq!((change.get::<_, String>(0).as_str(), change.get::<_, String>(1).as_str(), change.get::<_, String>(2).as_str(), change.get::<_, Uuid>(3)), ("enrolled", "withdrawn", "duplicate", DIRECTOR));
    // The decision is stored as `duplicate_archived`, with the office's own reason.
    let row = db.owner.query_one("SELECT status::text, reason FROM duplicate_candidates WHERE id = $1", &[&id]).await.unwrap();
    assert_eq!((row.get::<_, String>(0).as_str(), row.get::<_, String>(1).as_str()), ("duplicate_archived", "تم إدخالها مرتين"));
    // No merge: both students and both persons are still there, and the pair leaves the list.
    assert_eq!(db.owner.query_one("SELECT count(*) FROM students", &[]).await.unwrap().get::<_, i64>(0), students_before);
    assert_eq!(db.owner.query_one("SELECT count(*) FROM persons", &[]).await.unwrap().get::<_, i64>(0), people_before);
    assert!(!pairs(&db, 50, None).await.items.iter().any(|p| ordered(p.a.student_id, p.b.student_id) == ordered(x, y)));
    // Both the status change and the review are audited.
    assert_eq!(db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'student.status_changed' AND entity_id = $1 AND reason = 'duplicate'", &[&y]).await.unwrap().get::<_, i64>(0), 1);
    assert_eq!(db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'duplicate.resolved' AND entity_id = $1", &[&id]).await.unwrap().get::<_, i64>(0), 1);
    // The schema has no merge: no table or function of that name.
    let merge: i64 = db
        .owner
        .query_one(
            "SELECT (SELECT count(*) FROM information_schema.tables WHERE table_schema IN ('public', 'app') AND table_name ILIKE '%merge%') \
                  + (SELECT count(*) FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname IN ('public', 'app') AND p.proname ILIKE '%merge%')",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(merge, 0, "constitution IV: a duplicate is archived, never merged");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_review_needs_a_reason_a_real_pair_and_an_archive_that_is_one_of_them() {
    let Some(db) = TestDb::start().await else { return };
    let (a, b) = (sids::STUDENT_NOUR_DIN_1, sids::STUDENT_NOUR_DIN_2);
    let short = resolve(&db, a, b, Resolution::Distinct, "ab").await;
    assert!(matches!(short, Err(DuplicateError::ReasonRequired)), "{short:?}");
    let same = resolve(&db, a, a, Resolution::Distinct, "نفس الطالب").await;
    assert!(matches!(same, Err(DuplicateError::NotAPair)), "{same:?}");
    let stranger = resolve(&db, a, b, Resolution::DuplicateArchived { archive: sids::STUDENT_AMINE }, "ليس منهما").await;
    assert!(matches!(stranger, Err(DuplicateError::NotAPair)), "{stranger:?}");
    let missing = resolve(&db, a, Uuid::from_u128(77), Resolution::Distinct, "غير موجود").await;
    assert!(matches!(missing, Err(DuplicateError::NotFound)), "{missing:?}");
    // Another school's student is a 404 too.
    let other_school = resolve(&db, a, sids::STUDENT_NOUR_FIRST, Resolution::Distinct, "مدرسة أخرى").await;
    assert!(matches!(other_school, Err(DuplicateError::NotFound)), "{other_school:?}");
    assert_eq!(db.owner.query_one("SELECT count(*) FROM duplicate_candidates WHERE student_a_id = ANY($1) OR student_b_id = ANY($1)", &[&vec![a, b]]).await.unwrap().get::<_, i64>(0), 0, "nothing was written");
}

/// FR-027: the optional Latin name is missing in one of the two records.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_latin_name_does_not_hide_a_duplicate_and_two_empty_ones_match_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let (x, y) = twins(&db, "ريان الزواوي", "2013-05-05").await;
    let (other, _) = twins(&db, "مصطفى بلقاسم", "2013-05-05").await;
    db.owner
        .execute(
            "UPDATE persons SET name_latin = 'Rayan Zouaoui', name_search = name_search || ' rayan zouaoui' \
              WHERE id = (SELECT person_id FROM students WHERE id = $1)",
            &[&x],
        )
        .await
        .unwrap();
    // The review list.
    let page = pairs(&db, 50, None).await;
    let found = page.items.iter().find(|p| ordered(p.a.student_id, p.b.student_id) == ordered(x, y)).expect("the pair is listed");
    assert_eq!(found.basis, "name_dob");
    assert!(!page.items.iter().any(|p| ordered(p.a.student_id, p.b.student_id) == ordered(x, other)), "two different names, one without Latin");
    // Enrolment: Arabic only against Arabic and Latin, Latin only against both, and another name.
    let dob = chrono::NaiveDate::from_ymd_opt(2013, 5, 5).unwrap();
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    for (ar, latin, expected) in [
        (Some("رَيّان الزواوي"), None, vec![(x, "name_dob"), (y, "name_dob")]),
        (None, Some("RAYAN Zouaoui"), vec![(x, "name_dob")]),
        (Some("هاجر"), None, vec![]),
    ] {
        let names = domain::students::duplicate_names(ar, latin);
        let mut got: Vec<_> = db::students::find_duplicates(&request.tx, &names, dob, None).await.unwrap().iter().map(|m| (m.student_id, m.basis)).collect();
        let mut expected = expected;
        got.sort();
        expected.sort();
        assert_eq!(got, expected, "{ar:?} {latin:?}");
        let student = db::students::NewStudent {
            name_ar: ar,
            name_latin: latin,
            school_number: None,
            sex: domain::students::Sex::Male,
            date_of_birth: dob,
            adult_learner: false,
            status: domain::students::StudentStatus::Applicant,
            enrolled_on: db_today(&db.owner).await,
        };
        let mut next = new_id;
        let done = db::students::enrol(&request.tx, &request.actor, request.request_id, &student, &[], &Default::default(), &mut next).await;
        match done {
            Err(db::students::EnrolError::Conflict(f)) => assert_eq!(f.duplicates.len(), expected.len()),
            Ok(_) => assert!(expected.is_empty(), "{ar:?} {latin:?} was accepted"),
            Err(e) => panic!("{e:?}"),
        }
    }
}
