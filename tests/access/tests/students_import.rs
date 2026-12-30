//! Importing an existing roster from a spreadsheet (feature 002 T069; quickstart V10 to V12;
//! FR-013, FR-014, FR-015; research R10), against the real migrations.
//!
//! The steps run the way the application runs them, one request per step (`access_tests::imports`).
//! The rows are the canonical rows of `tools/seed/fixtures/roster-sample.canonical.json` or small
//! ones written here; the school is Sidr (region DZ, the director and the desk administrator hold
//! `contact_visibility`) or Nour (its administrator does not). Everything is invented.

use access_tests::family::seed_both_schools;
use access_tests::imports::{self, apply, apply_all, by_no, cancel, codes, confirm, decide, get, row, rows, sample_rows, upload};
use access_tests::{TestDb, new_id};
use db::imports::ImportError;
use domain::import::DateFormat;
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;
const DESK: Uuid = sids::MEMBERSHIP_SIDR_DESK;

async fn count(db: &TestDb, table: &str, school: Uuid) -> i64 {
    db.owner.query_one(&format!("SELECT count(*) FROM {table} WHERE school_id = $1"), &[&school]).await.unwrap().get(0)
}

async fn people_rows(db: &TestDb, school: Uuid) -> (i64, i64, i64, i64) {
    (
        count(db, "persons", school).await,
        count(db, "students", school).await,
        count(db, "guardians", school).await,
        count(db, "guardian_links", school).await,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_preview_flags_the_duplicates_links_the_shared_guardian_once_flags_the_dates_and_creates_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let before = people_rows(&db, ids::SIDR).await;
    let batch = upload(&db, DIRECTOR, &sample_rows(), DateFormat::Auto, true).await;

    let b = get(&db, DIRECTOR, batch).await;
    assert_eq!(b.status, "analysed");
    assert_eq!((b.rows_expected, b.rows_received), (12, 12));
    assert_eq!((b.rows_ready, b.rows_needs_review, b.rows_error), (8, 3, 1), "{b:?}");

    let r = rows(&db, DIRECTOR, batch).await;
    // Both rows of the same student are flagged, each pointing at the other.
    for (no, other) in [(4, 6), (6, 4)] {
        let row = by_no(&r, no);
        assert_eq!(row.status, "needs_review", "row {no}");
        assert_eq!(codes(row), vec!["duplicate_in_file"], "row {no}");
        let related = row.issues[0]["related"]["row_no"].as_i64().unwrap();
        assert_eq!(related, i64::from(other));
    }
    // The guardian shared by two students: created once (first row), linked from the second.
    let first = by_no(&r, 2);
    let second = by_no(&r, 3);
    assert_eq!(first.status, "ready");
    assert_eq!(first.proposal["guardians"][0]["action"], "create");
    assert_eq!(second.status, "ready");
    assert_eq!(second.proposal["guardians"][0]["action"], "link_in_file");
    assert_eq!(second.proposal["guardians"][0]["row_no"], 2);
    // The invalid date is an error; the ambiguous one needs a review.
    assert_eq!((by_no(&r, 7).status.as_str(), codes(by_no(&r, 7))), ("error", vec!["dob_invalid".to_string()]));
    assert_eq!((by_no(&r, 8).status.as_str(), codes(by_no(&r, 8))), ("needs_review", vec!["dob_ambiguous".to_string()]));
    // A national number is read as the school writes it; a row with two guardians proposes two.
    assert_eq!(by_no(&r, 5).proposal["guardians"].as_array().unwrap().len(), 2);
    assert_eq!(by_no(&r, 10).status, "ready");
    // No issue holds a name, a number or an email.
    for row in &r {
        let text = row.issues.to_string();
        assert!(!text.contains('+') && !text.contains('@'), "{text}");
    }

    assert_eq!(people_rows(&db, ids::SIDR).await, before, "the preview creates nothing");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelling_at_the_preview_leaves_nothing_and_erases_the_payload_and_every_derived_key() {
    let Some(db) = TestDb::start().await else { return };
    let before = people_rows(&db, ids::SIDR).await;
    let batch = upload(&db, DIRECTOR, &sample_rows(), DateFormat::Auto, true).await;
    let staged: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM import_rows WHERE batch_id = $1 AND input IS NOT NULL AND student_name_key IS NOT NULL \
             AND student_dob IS NOT NULL OR (batch_id = $1 AND cardinality(guardian_phones) > 0)",
            &[&batch],
        )
        .await
        .unwrap()
        .get(0);
    assert!(staged > 0, "the preview holds the payload");

    let done = cancel(&db, DIRECTOR, batch).await.unwrap();
    assert_eq!(done.status, "cancelled");
    assert!(done.payload_purged);
    assert_eq!(people_rows(&db, ids::SIDR).await, before);

    let left: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM import_rows WHERE batch_id = $1 AND (input IS NOT NULL OR student_name_key IS NOT NULL \
              OR student_dob IS NOT NULL OR cardinality(guardian_name_keys) > 0 OR cardinality(guardian_phones) > 0)",
            &[&batch],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(left, 0, "input, name keys, student_dob and guardian_phones are erased");
    // The skeleton stays for the record: the rows, their status and issue codes.
    let skeleton: i64 = db.owner.query_one("SELECT count(*) FROM import_rows WHERE batch_id = $1 AND jsonb_array_length(issues) >= 0", &[&batch]).await.unwrap().get(0);
    assert_eq!(skeleton, 12);
    // A cancelled batch cannot be cancelled, confirmed or applied again.
    assert!(matches!(cancel(&db, DIRECTOR, batch).await, Err(ImportError::InvalidState)));
    assert!(matches!(confirm(&db, DIRECTOR, batch, true).await, Err(ImportError::InvalidState)));
    assert!(matches!(apply(&db, DIRECTOR, batch).await, Err(ImportError::InvalidState)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn confirming_needs_a_decision_for_every_flagged_row_and_skip_errors_for_the_errors() {
    let Some(db) = TestDb::start().await else { return };
    let batch = upload(&db, DIRECTOR, &sample_rows(), DateFormat::Auto, true).await;

    match confirm(&db, DIRECTOR, batch, true).await {
        Err(ImportError::Unresolved { undecided, .. }) => assert_eq!(undecided, 3),
        other => panic!("{other:?}"),
    }
    // A row with an error cannot be created (the ambiguous date can only be skipped); the others can.
    assert_eq!(decide(&db, DIRECTOR, batch, &[(8, "create")]).await.unwrap(), 0);
    assert_eq!(decide(&db, DIRECTOR, batch, &[(7, "create")]).await.unwrap(), 0, "an error row takes no decision");
    assert_eq!(decide(&db, DIRECTOR, batch, &[(4, "create"), (6, "skip"), (8, "skip")]).await.unwrap(), 3);
    // Errors need skip_errors.
    match confirm(&db, DIRECTOR, batch, false).await {
        Err(ImportError::Unresolved { undecided, errors }) => assert_eq!((undecided, errors), (0, 1)),
        other => panic!("{other:?}"),
    }
    let confirmed = confirm(&db, DIRECTOR, batch, true).await.unwrap();
    assert_eq!(confirmed.status, "applying");
    assert!(confirmed.skip_errors);
    assert_eq!((confirmed.will_create, confirmed.will_skip), (9, 3));
    // Decisions are for the preview only.
    assert!(matches!(decide(&db, DIRECTOR, batch, &[(4, "skip")]).await, Err(ImportError::InvalidState)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn applying_the_sample_creates_students_guardians_and_links_and_records_the_counts() {
    let Some(db) = TestDb::start().await else { return };
    let before = people_rows(&db, ids::SIDR).await;
    let batch = upload(&db, DIRECTOR, &sample_rows(), DateFormat::Auto, true).await;
    decide(&db, DIRECTOR, batch, &[(4, "create"), (6, "skip"), (8, "skip")]).await.unwrap();
    confirm(&db, DIRECTOR, batch, true).await.unwrap();
    let done = apply_all(&db, DIRECTOR, batch).await;

    // 9 students; 10 new guardians; one guardian linked (the sister's mother, shared in the file); 11 links.
    assert_eq!(
        (done.students_created, done.guardians_created, done.guardians_linked, done.links_created, done.rows_skipped, done.rows_failed),
        (9, 10, 1, 11, 3, 0),
        "{done:?}"
    );
    let after = people_rows(&db, ids::SIDR).await;
    assert_eq!((after.1 - before.1, after.2 - before.2, after.3 - before.3), (9, 10, 11));
    assert_eq!(after.0 - before.0, 9 + 10, "one person per student and per new guardian");

    // The record of the import: who, when, what file.
    assert_eq!(done.file_name, "roster-sample.csv");
    assert_eq!((done.source_format.as_str(), done.date_format.as_str()), ("csv", "auto"));
    let who: (Uuid, Uuid) = {
        let r = db.owner.query_one("SELECT created_by, confirmed_by FROM import_batches WHERE id = $1", &[&batch]).await.unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(who, (DIRECTOR, DIRECTOR));
    assert!(done.confirmed_at.is_some() && done.completed_at.is_some());
    assert!(done.payload_purged, "the payload is erased when the batch ends");

    // The sister is linked to the same mother as her brother.
    let r = rows(&db, DIRECTOR, batch).await;
    let (brother, sister) = (by_no(&r, 2).student_id.unwrap(), by_no(&r, 3).student_id.unwrap());
    let guardians: Vec<Uuid> = db
        .owner
        .query("SELECT guardian_id FROM guardian_links WHERE student_id = ANY($1) ORDER BY student_id", &[&vec![brother, sister]])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(guardians.len(), 2);
    assert_eq!(guardians[0], guardians[1], "one guardian shared by two rows is created once");
    // The skipped rows created nothing and said why they were skipped.
    for no in [6, 7, 8] {
        assert_eq!(by_no(&r, no).outcome, "skipped", "row {no}");
        assert!(by_no(&r, no).student_id.is_none());
    }
    // The school ID entered is kept; the others are generated.
    let numbers: Vec<String> = db
        .owner
        .query("SELECT school_number FROM students WHERE id = ANY($1) ORDER BY school_number", &[&vec![by_no(&r, 9).student_id.unwrap()]])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(numbers, vec!["S-101".to_string()]);
    let generated: i64 = db
        .owner
        .query_one("SELECT count(*) FROM students s JOIN import_rows r ON r.student_id = s.id WHERE r.batch_id = $1 AND s.school_number ~ '^[0-9]+$'", &[&batch])
        .await
        .unwrap()
        .get(0);
    assert_eq!(generated, 8);
    // The numbers of a school that holds contact_visibility are stored, as E.164.
    let n: i64 = db.owner.query_one("SELECT count(*) FROM contact_numbers WHERE number_e164 = '+213555800008'", &[]).await.unwrap().get(0);
    assert_eq!(n, 1, "the national number 0555800008 is stored as +213555800008");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_created_student_is_enrolled_from_its_date_and_the_special_rows_are_handled() {
    let Some(db) = TestDb::start().await else { return };
    let mut rows_in = vec![
        row(10, "طالب أول", "2014-02-02", "ذكر", &[("ولي أول", "أب", "+213555810001")]),
        row(11, "طالب ثان", "2014-03-03", "أنثى", &[("ولي ثان", "أم", "")]),
        row(12, "طالب ثالث", "2014-04-04", "ذكر", &[("ولي ثالث", "أب", "")]),
        row(13, "متعلم بالغ", "1990-01-01", "ذكر", &[]),
        row(14, "بلا ولي", "2014-05-05", "ذكر", &[]),
        row(15, "طالب بريد", "2014-06-06", "ذكر", &[("ولي بريد", "أب", "")]),
        row(16, "نور الدين", "2014-09-09", "ذكر", &[("ولي نور", "أب", "+213555810002")]),
    ];
    rows_in[1].student.enrolled_on = "2020-09-01".into();
    rows_in[2].student.enrolled_on = "2099-01-01".into();
    rows_in[3].student.adult_learner = "نعم".into();
    rows_in[5].guardians[0].email = "fatima.benali@example.test".into();

    let batch = upload(&db, DESK, &rows_in, DateFormat::Auto, true).await;
    let r = rows(&db, DESK, batch).await;
    assert_eq!(codes(by_no(&r, 12)), vec!["enrolled_on_invalid"], "a future date is refused");
    assert_eq!(codes(by_no(&r, 14)), vec!["no_guardian"], "a minor needs a guardian");
    assert_eq!(by_no(&r, 13).status, "ready", "an adult learner needs no guardian: {:?}", by_no(&r, 13).issues);
    assert_eq!((by_no(&r, 15).status.as_str(), codes(by_no(&r, 15))), ("ready", vec!["email_in_use".to_string()]), "the email is the warning email_in_use");
    assert_eq!(by_no(&r, 16).status, "needs_review");
    assert_eq!(codes(by_no(&r, 16)), vec!["possible_duplicate", "possible_duplicate"], "both students named نور الدين match");

    decide(&db, DESK, batch, &[(16, "create")]).await.unwrap();
    confirm(&db, DESK, batch, true).await.unwrap();
    let done = apply_all(&db, DESK, batch).await;
    assert_eq!((done.students_created, done.rows_skipped), (5, 2));
    let r = rows(&db, DESK, batch).await;
    let id = |no: i32| by_no(&r, no).student_id.unwrap();

    // Enrolled from the date of the row (blank means today), with the reason `import`.
    let today: chrono::NaiveDate = db.owner.query_one("SELECT (now() AT TIME ZONE timezone)::date FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    for (no, since) in [(10, today), (11, imports::day(2020, 9, 1)), (15, today), (16, today)] {
        let row = db.owner.query_one("SELECT status::text, status_since FROM students WHERE id = $1", &[&id(no)]).await.unwrap();
        assert_eq!((row.get::<_, String>(0), row.get::<_, chrono::NaiveDate>(1)), ("enrolled".to_string(), since), "row {no}");
        let change = db
            .owner
            .query_one("SELECT from_status::text, to_status::text, effective_on, reason FROM student_status_changes WHERE student_id = $1", &[&id(no)])
            .await
            .unwrap();
        assert_eq!(
            (change.get::<_, Option<String>>(0), change.get::<_, String>(1), change.get::<_, chrono::NaiveDate>(2), change.get::<_, String>(3)),
            (None, "enrolled".to_string(), since, "import".to_string()),
            "row {no}"
        );
        let reasons: Vec<String> = db.owner.query("SELECT reason FROM guardian_links WHERE student_id = $1", &[&id(no)]).await.unwrap().iter().map(|r| r.get(0)).collect();
        assert!(reasons.iter().all(|r| r == "import"), "{reasons:?}");
    }
    // The adult learner is their own guardian, payer, with a `self` link and no number.
    let own = db
        .owner
        .query_one(
            "SELECT l.relationship::text, l.priority, l.is_payer, l.receives_attendance, g.person_id = s.person_id, \
                    (SELECT count(*) FROM contact_numbers n WHERE n.person_id = s.person_id) \
               FROM guardian_links l JOIN guardians g ON g.id = l.guardian_id JOIN students s ON s.id = l.student_id WHERE l.student_id = $1",
            &[&id(13)],
        )
        .await
        .unwrap();
    assert_eq!((own.get::<_, String>(0), own.get::<_, i16>(1), own.get::<_, bool>(2), own.get::<_, bool>(3), own.get::<_, bool>(4), own.get::<_, i64>(5)), ("self".to_string(), 1, true, true, true, 0));
    // An email already used by another person: the guardian is created without it.
    let email: Option<String> = db
        .owner
        .query_one("SELECT p.email::text FROM guardian_links l JOIN guardians g ON g.id = l.guardian_id JOIN persons p ON p.id = g.person_id WHERE l.student_id = $1", &[&id(15)])
        .await
        .unwrap()
        .get(0);
    assert_eq!(email, None);
    // A flagged possible duplicate created by decision stores a `distinct` pair per match.
    let pairs = db
        .owner
        .query(
            "SELECT detected_via, status::text, reason, resolved_by FROM duplicate_candidates WHERE student_a_id = $1 OR student_b_id = $1",
            &[&id(16)],
        )
        .await
        .unwrap();
    assert_eq!(pairs.len(), 2);
    for p in &pairs {
        assert_eq!((p.get::<_, String>(0), p.get::<_, String>(1), p.get::<_, String>(2), p.get::<_, Uuid>(3)), ("import".into(), "distinct".into(), "confirmed_distinct_at_import".into(), DESK));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn applying_again_creates_nothing_twice_and_a_batch_left_applying_resumes_from_another_session() {
    let Some(db) = TestDb::start().await else { return };
    let rows_in: Vec<_> = (1..=4).map(|i| row(i + 1, &format!("طالب مستورد {i}"), &format!("2013-05-0{i}"), "ذكر", &[(&format!("ولي مستورد {i}"), "أب", "")])).collect();
    let batch = upload(&db, DIRECTOR, &rows_in, DateFormat::Auto, true).await;
    confirm(&db, DIRECTOR, batch, false).await.unwrap();
    let before = count(&db, "students", ids::SIDR).await;

    // The director applies two rows and closes the browser.
    let chunk = |who: Uuid, limit: i32| {
        let db = &db;
        async move {
            let mut conn = db.app().await;
            let req = db.act_as(&mut conn, who).await;
            let row = req.tx.query_one("SELECT chunk_students, rows_left FROM app.apply_import_chunk($1, $2)", &[&batch, &limit]).await.unwrap();
            let out = (row.get::<_, i32>(0), row.get::<_, i32>(1));
            req.commit().await.unwrap();
            out
        }
    };
    assert_eq!(chunk(DIRECTOR, 2).await, (2, 2));
    assert_eq!(get(&db, DIRECTOR, batch).await.status, "applying");
    // Another administrator resumes: the next two, not the first two again.
    assert_eq!(chunk(DESK, 2).await, (2, 0));
    let done = get(&db, DESK, batch).await;
    assert_eq!((done.status.as_str(), done.students_created), ("completed", 4));
    assert_eq!(count(&db, "students", ids::SIDR).await - before, 4, "nothing twice");
    // Repeating the last call changes nothing: the batch is returned as it is.
    let again = apply(&db, DESK, batch).await.unwrap();
    assert_eq!((again.status.as_str(), again.students_created), ("completed", 4));
    assert_eq!(count(&db, "students", ids::SIDR).await - before, 4);
    // The function itself: a finished batch answers zeros, an unknown one `no_data_found`, one that is not
    // being applied (here a cancelled one) `object_not_in_prerequisite_state`.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DESK).await;
    let zeros = req.tx.query_one("SELECT chunk_students, rows_left FROM app.apply_import_chunk($1, 50)", &[&batch]).await.unwrap();
    assert_eq!((zeros.get::<_, i32>(0), zeros.get::<_, i32>(1)), (0, 0));
    drop(req);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DESK).await;
    let err = req.tx.query_one("SELECT * FROM app.apply_import_chunk($1, 50)", &[&new_id()]).await.expect_err("an unknown batch");
    assert_eq!(access_tests::sqlstate(&err).as_deref(), Some("P0002"));
    drop(req);
    let cancelled = upload(&db, DIRECTOR, &[row(2, "طالب ملغى", "2014-01-01", "ذكر", &[("ولي", "أب", "")])], DateFormat::Auto, true).await;
    cancel(&db, DIRECTOR, cancelled).await.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DESK).await;
    let err = req.tx.query_one("SELECT * FROM app.apply_import_chunk($1, 50)", &[&cancelled]).await.expect_err("a cancelled batch");
    assert_eq!(access_tests::sqlstate(&err).as_deref(), Some("55000"));
    assert!(matches!(apply(&db, DESK, cancelled).await, Err(ImportError::InvalidState)));
    assert!(matches!(apply(&db, DESK, new_id()).await, Err(ImportError::NotFound)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_open_batch_and_a_file_over_two_thousand_rows_are_refused() {
    let Some(db) = TestDb::start().await else { return };
    let first = imports::start(&db, DIRECTOR, 2, DateFormat::Auto).await.unwrap();
    assert!(matches!(imports::start(&db, DESK, 2, DateFormat::Auto).await, Err(ImportError::OpenExists)));
    // The other school is not affected: one open batch per school.
    let nour = imports::start(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, 2, DateFormat::Auto).await;
    assert!(nour.is_ok(), "{nour:?}");
    // More rows than expected are refused.
    let rows_in: Vec<_> = (1..=3).map(|i| row(i + 1, "ط", "2013-05-05", "ذكر", &[("و", "أب", "")])).collect();
    assert!(matches!(imports::stage(&db, DIRECTOR, first, 0, &rows_in, DateFormat::Auto, true).await, Err(ImportError::TooLarge)));
    cancel(&db, DIRECTOR, first).await.unwrap();
    assert!(matches!(imports::start(&db, DIRECTOR, 2001, DateFormat::Auto).await, Err(ImportError::TooLarge)));
    assert!(imports::start(&db, DIRECTOR, 2000, DateFormat::Auto).await.is_ok(), "2,000 rows are allowed; the previous batch was cancelled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_links_by_number_only_when_the_names_are_compatible_and_a_shared_number_alone_never_links() {
    let Some(db) = TestDb::start().await else { return };
    // Fatima (فاطمة بن علي, +213555112233) is a fixture guardian of Sidr.
    let rows_in = vec![
        row(2, "طالب أول", "2014-01-01", "ذكر", &[("فاطمة بن علي", "أم", "+213555112233")]),
        row(3, "طالب ثان", "2014-01-02", "ذكر", &[("سمية الحداد", "أم", "0555112233")]),
        row(4, "طالب ثالث", "2014-01-03", "أنثى", &[("فاطمة", "أم", "+213 555 11 22 33")]),
        row(5, "طالب رابع", "2014-01-04", "ذكر", &[("عمر الحداد", "أب", "+213555820001")]),
        row(6, "طالب خامس", "2014-01-05", "أنثى", &[("ليلى بن سعيد", "أم", "+213555820001")]),
    ];
    let batch = upload(&db, DIRECTOR, &rows_in, DateFormat::Auto, true).await;
    let r = rows(&db, DIRECTOR, batch).await;

    let fatima = sids::GUARDIAN_FATIMA.to_string();
    // Same number and the same name: link to the existing guardian.
    assert_eq!(by_no(&r, 2).status, "ready");
    assert_eq!(by_no(&r, 2).proposal["guardians"][0]["action"], "link_existing");
    assert_eq!(by_no(&r, 2).proposal["guardians"][0]["guardian_id"], fatima.as_str());
    // A name contained in the other is compatible; the row that follows the file's own anchor links through it.
    assert_eq!(by_no(&r, 4).proposal["guardians"][0]["action"], "link_in_file");
    assert_eq!(by_no(&r, 4).proposal["guardians"][0]["row_no"], 2);
    // The same number with another name never links: it needs a review and proposes a new guardian.
    assert_eq!((by_no(&r, 3).status.as_str(), codes(by_no(&r, 3))), ("needs_review", vec!["phone_name_mismatch".to_string()]));
    assert_eq!(by_no(&r, 3).proposal["guardians"][0]["action"], "create_shared_phone");
    assert!(by_no(&r, 3).proposal["guardians"][0].get("guardian_id").is_none());
    // Two rows of the file sharing a number with different names: two guardians, the second flagged.
    assert_eq!(by_no(&r, 5).proposal["guardians"][0]["action"], "create");
    assert_eq!((by_no(&r, 6).status.as_str(), codes(by_no(&r, 6))), ("needs_review", vec!["phone_shared".to_string()]));
    assert_eq!(by_no(&r, 6).proposal["guardians"][0]["action"], "create_shared_phone");

    // Applied, the decided rows create their own guardian: nobody is linked by the number alone.
    decide(&db, DIRECTOR, batch, &[(3, "create"), (6, "create")]).await.unwrap();
    confirm(&db, DIRECTOR, batch, false).await.unwrap();
    let done = apply_all(&db, DIRECTOR, batch).await;
    assert_eq!((done.students_created, done.guardians_created, done.guardians_linked), (5, 3, 2));
    let r = rows(&db, DIRECTOR, batch).await;
    let links_to_fatima: i64 = db
        .owner
        .query_one("SELECT count(*) FROM guardian_links WHERE guardian_id = $1 AND student_id = ANY($2)", &[&sids::GUARDIAN_FATIMA, &vec![by_no(&r, 2).student_id.unwrap(), by_no(&r, 3).student_id.unwrap(), by_no(&r, 4).student_id.unwrap()]])
        .await
        .unwrap()
        .get(0);
    assert_eq!(links_to_fatima, 2, "rows 2 and 4 only");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn matching_never_crosses_schools_even_with_the_same_number_in_both() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let number = access_tests::family::SHARED_NUMBER;
    let rows_in = vec![row(2, "طالب جديد", "2014-01-01", "ذكر", &[("فاطمة بن علي", "أم", number)])];
    for (membership, own, other) in [(DIRECTOR, sidr.guardian, nour.guardian), (ids::MEMBERSHIP_NOUR_DIRECTOR, nour.guardian, sidr.guardian)] {
        let batch = upload(&db, membership, &rows_in, DateFormat::Auto, true).await;
        let r = rows(&db, membership, batch).await;
        let g = &by_no(&r, 2).proposal["guardians"][0];
        assert_eq!(g["action"], "link_existing", "the school's own guardian holds the number");
        assert_eq!(g["guardian_id"], own.to_string().as_str());
        assert_ne!(g["guardian_id"], other.to_string().as_str());
        cancel(&db, membership, batch).await.unwrap();
    }
    // A student of one school never flags a duplicate in the other.
    let mut other_school = vec![row(2, "أمين بن علي", "2015-03-02", "ذكر", &[("ولي", "أب", "")])];
    other_school[0].student.name_latin = "Amine Benali".into();
    let batch = upload(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, &other_school, DateFormat::Auto, true).await;
    let r = rows(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, batch).await;
    let related: Vec<String> = r[0].issues.as_array().unwrap().iter().filter_map(|i| i["related"]["student_id"].as_str().map(str::to_string)).collect();
    assert!(related.contains(&nour.student.to_string()) || related.contains(&nour.other_student.to_string()));
    assert!(!related.contains(&sidr.student.to_string()) && !related.contains(&sidr.other_student.to_string()), "{related:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_contact_visibility_the_phone_column_is_ignored_and_nothing_of_it_is_stored() {
    let Some(db) = TestDb::start().await else { return };
    let admin = sids::MEMBERSHIP_NOUR_ADMIN;
    let rows_in = vec![row(2, "طالب بلا هاتف", "2014-01-01", "ذكر", &[("ولي بلا هاتف", "أب", "+213555830001")])];
    let batch = upload(&db, admin, &rows_in, DateFormat::Auto, false).await;
    let stored = db.owner.query_one("SELECT guardian_phones, input::text FROM import_rows WHERE batch_id = $1", &[&batch]).await.unwrap();
    assert!(stored.get::<_, Vec<Option<String>>>(0).is_empty(), "no number is staged");
    assert!(!stored.get::<_, String>(1).contains("5558300"), "no number in the payload");
    confirm(&db, admin, batch, false).await.unwrap();
    let done = apply_all(&db, admin, batch).await;
    assert_eq!((done.students_created, done.guardians_created), (1, 1));
    let numbers: i64 = db.owner.query_one("SELECT count(*) FROM contact_numbers WHERE number_e164 = '+213555830001'", &[]).await.unwrap().get(0);
    assert_eq!(numbers, 0, "the number was never read");

    // A batch staged with numbers by someone who holds the grant cannot be applied by someone who does not.
    let rows_in = vec![row(2, "طالب بهاتف", "2014-01-02", "ذكر", &[("ولي بهاتف", "أب", "+213555830002")])];
    let batch = upload(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, &rows_in, DateFormat::Auto, true).await;
    confirm(&db, admin, batch, false).await.unwrap();
    assert!(matches!(apply(&db, admin, batch).await, Err(ImportError::ContactNotAllowed)));
    // The director, who holds it, applies.
    assert_eq!(apply_all(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, batch).await.students_created, 1);
    let _ = new_id();
}

/// FR-027: a file without the Latin column still finds the pupils who have one, and a pupil of the
/// same file entered once with it and once without.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_row_without_the_latin_name_is_flagged_against_a_record_that_has_one() {
    let Some(db) = TestDb::start().await else { return };
    let guardian = [("ليلى الزواوي", "mother", "")];
    let mut first = row(2, "ريان الزواوي", "2013-05-05", "male", &guardian);
    first.student.name_latin = "Rayan Zouaoui".into();
    let batch = upload(&db, DIRECTOR, std::slice::from_ref(&first), DateFormat::Ymd, true).await;
    confirm(&db, DIRECTOR, batch, true).await.unwrap();
    apply_all(&db, DIRECTOR, batch).await;

    let file = [row(2, "رَيّان الزواوي", "2013-05-05", "male", &guardian), row(3, "مصطفى بلقاسم", "2013-05-05", "male", &guardian), {
        let mut again = first.clone();
        again.row_no = 4;
        again
    }];
    let batch = upload(&db, DIRECTOR, &file, DateFormat::Ymd, true).await;
    let r = rows(&db, DIRECTOR, batch).await;
    assert_eq!(codes(by_no(&r, 2)), ["duplicate_in_file", "possible_duplicate"]);
    let match_ = by_no(&r, 2).issues.as_array().unwrap().iter().find(|i| i["code"] == "possible_duplicate").unwrap().clone();
    assert_eq!(match_["related"]["basis"], "name_dob");
    assert!(codes(by_no(&r, 3)).is_empty(), "another name without Latin: {:?}", codes(by_no(&r, 3)));
}

/// FR-024: the group column. A pupil never stops the batch: a group that is full or gone by the time the
/// rows are applied leaves the pupil without one, and the row says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn imported_pupils_join_their_group_and_a_full_or_archived_one_never_stops_the_batch() {
    use db::imports::{just_created_with_group, note_group};
    let Some(db) = TestDb::start().await else { return };
    let guardian = [("ليلى الزواوي", "mother", "")];
    let file: Vec<_> = (2..=5).map(|n| row(n, &format!("تلميذ {n}"), &format!("2014-01-0{n}"), "male", &guardian)).collect();
    let batch = imports::start(&db, DIRECTOR, 4, DateFormat::Ymd).await.unwrap();
    // Two groups: one with a single place, one archived after the preview; the last row names none.
    let (small, gone) = (new_id(), new_id());
    for (id, label, capacity) in [(small, "مجموعة صغيرة", Some(1i32)), (gone, "مجموعة قديمة", None)] {
        db.owner
            .execute(
                "INSERT INTO groups (id, school_id, programme_id, academic_year_id, active_from, active_until, label, capacity, created_by) \
                 SELECT $1, g.school_id, g.programme_id, g.academic_year_id, g.active_from, g.active_until, $2, $3, $4 FROM groups g WHERE g.school_id = $5 LIMIT 1",
                &[&id, &label, &capacity, &DIRECTOR, &ids::SIDR],
            )
            .await
            .unwrap();
    }
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, DIRECTOR).await;
        let ctx = db::imports::chunk_context(&request.tx, batch).await.unwrap();
        let check = domain::import::Context { today: ctx.today, date_format: DateFormat::Ymd, phone_region: "DZ", with_phone: true };
        let groups = [Some(small), Some(small), Some(gone), None];
        let staged: Vec<_> = file
            .iter()
            .zip(groups)
            .map(|(r, group_id)| db::imports::StagedRow { group_id, ..db::imports::stage_row(&domain::import::check_row(r, &check)) })
            .collect();
        db::imports::put_chunk(&request.tx, &ctx, 0, &staged).await.unwrap();
        request.commit().await.unwrap();
    }
    imports::analyse(&db, DIRECTOR, batch).await.unwrap();
    confirm(&db, DIRECTOR, batch, true).await.unwrap();
    db.owner.execute("UPDATE groups SET archived_at = now() WHERE id = $1", &[&gone]).await.unwrap();

    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let done = db::imports::apply(&request.tx, batch).await.unwrap();
    assert_eq!((done.status.as_str(), done.students_created, done.payload_purged), ("completed", 4, true));
    let wanted = just_created_with_group(&request.tx, batch).await.unwrap();
    assert_eq!(wanted.len(), 3);
    let rows_: Vec<_> = wanted.iter().map(|(student, group)| (new_id(), *group, *student)).collect();
    let placed = db::groups::place(&request, &rows_, request.actor.school.today).await.unwrap();
    assert_eq!((placed.added.len(), placed.full.len(), placed.archived.len()), (1, 1, 1));
    note_group(&request.tx, batch, &placed.full, domain::import::IssueCode::GroupFull).await.unwrap();
    note_group(&request.tx, batch, &placed.archived, domain::import::IssueCode::GroupArchived).await.unwrap();
    request.commit().await.unwrap();

    let r = rows(&db, DIRECTOR, batch).await;
    assert_eq!((codes(by_no(&r, 3)), codes(by_no(&r, 4))), (vec!["group_full".to_string()], vec!["group_archived".to_string()]));
    // FR-031: the names come from the records, not from the erased payload.
    assert_eq!(by_no(&r, 2).name_ar.as_deref(), Some("تلميذ 2"));
    let left: i64 = db.owner.query_one("SELECT count(*) FROM import_rows WHERE batch_id = $1 AND (input IS NOT NULL OR student_name_key IS NOT NULL)", &[&batch]).await.unwrap().get(0);
    assert_eq!(left, 0);
    // The list of the import, and «بلا مجموعة».
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let search = db::search::StudentSearch { q: "", statuses: &[], attention: None, cursor: None, limit: 100, today: request.actor.school.today, scope: db::search::Scope::School, through_guardians: false };
    let listed = |narrow| db::search::students_narrowed(&request.tx, &search, narrow);
    let imported = db::search::Narrow { import: Some(batch), ..Default::default() };
    assert_eq!(listed(&imported).await.unwrap().items.len(), 4);
    assert_eq!(listed(&db::search::Narrow { ungrouped: true, ..imported }).await.unwrap().items.len(), 3);
}
