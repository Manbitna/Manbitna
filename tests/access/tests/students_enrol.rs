//! Enrolling a student with their guardians (feature 002 T028; quickstart V1 to V4 and V18;
//! FR-001, FR-003, FR-005, FR-006).
//!
//! The suites call the `db` functions the web pages and the API call, as the Sidr director (who
//! holds `contact_visibility`), against the real migrations and the 002 fixtures of `tools/seed`.
//! A refused enrolment writes nothing: each case counts rows before and after.

use access_tests::{TestDb, new_id};
use chrono::NaiveDate;
use db::guardians::{DeskVerification, GuardianSource, LinkSettings};
use db::students::{Confirmations, EnrolError, Enrolled, NewGuardian, NewStudent};
use domain::students::{ContactLanguage, Relationship, Sex, StatusError, StudentStatus, VerificationDocument};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

const TODAY: (i32, u32, u32) = (2026, 11, 30);

fn today() -> NaiveDate {
    day(TODAY.0, TODAY.1, TODAY.2)
}

fn student<'a>(name_ar: Option<&'a str>, name_latin: Option<&'a str>, dob: NaiveDate) -> NewStudent<'a> {
    NewStudent {
        name_ar,
        name_latin,
        school_number: None,
        sex: Sex::Male,
        date_of_birth: dob,
        adult_learner: false,
        status: StudentStatus::Enrolled,
        enrolled_on: today(),
    }
}

fn link(relationship: Relationship, payer: bool) -> LinkSettings {
    LinkSettings { relationship, priority: None, receives_attendance: true, can_see_charges: false, is_payer: payer }
}

fn new_guardian<'a>(name: &'a str, phone: Option<&'a str>, email: Option<&'a str>, relationship: Relationship, payer: bool) -> NewGuardian<'a> {
    NewGuardian {
        source: GuardianSource::New { name_ar: Some(name), name_latin: None, email, contact_language: ContactLanguage::Ar, phone_e164: phone },
        link: link(relationship, payer),
        starts_on: today(),
        verification: None,
    }
}

/// Enrols as the Sidr director and commits; the refusal, if any, is returned.
async fn enrol(
    db: &TestDb,
    student: &NewStudent<'_>,
    guardians: &[NewGuardian<'_>],
    confirmations: &Confirmations,
) -> Result<Enrolled, EnrolError> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut next = new_id;
    let done = db::students::enrol(&request.tx, &request.actor, request.request_id, student, guardians, confirmations, &mut next).await?;
    request.commit().await.unwrap();
    Ok(done)
}

async fn count(db: &TestDb, table: &str) -> i64 {
    db.owner.query_one(&format!("SELECT count(*) FROM {table} WHERE school_id = $1"), &[&ids::SIDR]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn siblings_sharing_a_mother_with_the_father_payer_for_one_child_only_are_stored_exactly_as_entered() {
    let Some(db) = TestDb::start().await else { return };

    // أمين-like: mother (not payer) and father (payer); then a half-sister linking the *existing* mother as payer.
    let first = enrol(
        &db,
        &student(Some("سامي الجزائري"), None, day(2014, 4, 4)),
        &[
            new_guardian("هدى الجزائري", Some("+213555700001"), None, Relationship::Mother, false),
            new_guardian("عمر الجزائري", Some("+213555700002"), None, Relationship::Father, true),
        ],
        &Confirmations::default(),
    )
    .await
    .unwrap();
    let mother = first.links[0].guardian_id;
    let second = enrol(
        &db,
        &student(Some("جميلة الجزائري"), None, day(2018, 5, 5)),
        &[NewGuardian {
            source: GuardianSource::Existing { guardian_id: mother },
            link: LinkSettings { relationship: Relationship::Mother, priority: Some(1), receives_attendance: true, can_see_charges: true, is_payer: true },
            starts_on: today(),
            verification: None,
        }],
        &Confirmations::default(),
    )
    .await
    .unwrap();

    // One record for the mother, linked to both children.
    let guardians: i64 = db.owner.query_one("SELECT count(*) FROM guardians g JOIN persons p ON p.id = g.person_id WHERE p.name_ar = 'هدى الجزائري'", &[]).await.unwrap().get(0);
    assert_eq!(guardians, 1);
    assert_eq!(second.links[0].guardian_id, mother);
    assert!(!second.links[0].new_guardian);

    // The flags are stored exactly as entered: (student, guardian, relationship, priority, attendance, charges, payer).
    let rows = db
        .owner
        .query(
            "SELECT l.student_id, l.guardian_id, l.relationship::text, l.priority, l.receives_attendance, l.can_see_charges, l.is_payer \
               FROM guardian_links l WHERE l.student_id = ANY($1) ORDER BY l.student_id, l.priority",
            &[&vec![first.student_id, second.student_id]],
        )
        .await
        .unwrap();
    let got: Vec<(Uuid, Uuid, String, i16, bool, bool, bool)> =
        rows.iter().map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5), r.get(6))).collect();
    let mut expected = vec![
        (first.student_id, mother, "mother".to_string(), 1, true, false, false),
        (first.student_id, first.links[1].guardian_id, "father".to_string(), 2, true, false, true),
        (second.student_id, mother, "mother".to_string(), 1, true, true, true),
    ];
    expected.sort_by_key(|r| (r.0, r.3));
    assert_eq!(got, expected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_name_with_diacritics_is_stored_and_returned_unchanged_and_a_latin_only_name_is_accepted() {
    let Some(db) = TestDb::start().await else { return };
    let name = "مُحَمَّد أَمِينٌ الجَزَائِرِيّ";
    let done = enrol(&db, &student(Some(name), Some("Mohamed Amine"), day(2012, 12, 12)), &[new_guardian("وليّ", None, None, Relationship::Father, true)], &Confirmations::default())
        .await
        .unwrap();
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let record = db::students::get(&request.tx, done.student_id).await.unwrap().unwrap();
    assert_eq!(record.name_ar.as_deref(), Some(name), "every diacritic survives the round trip");
    assert_eq!(record.name_latin.as_deref(), Some("Mohamed Amine"));
    drop(request);
    // The search text is normalised: no diacritics, the letter variants folded.
    let search: String = db.owner.query_one("SELECT name_search FROM persons WHERE id = $1", &[&done.person_id]).await.unwrap().get(0);
    assert_eq!(search, db::persons::name_search(Some(name), Some("Mohamed Amine")));
    assert!(!search.contains('\u{064E}'), "no fatha in the search text");

    // A Latin-only name is accepted; the Arabic name is completed later.
    let latin = enrol(&db, &student(None, Some("Yacine Latin"), day(2013, 1, 1)), &[new_guardian("وليّ آخر", None, None, Relationship::Mother, true)], &Confirmations::default())
        .await
        .unwrap();
    let row = db.owner.query_one("SELECT name_ar, name_latin FROM persons WHERE id = $1", &[&latin.person_id]).await.unwrap();
    assert_eq!(row.get::<_, Option<String>>(0), None);
    assert_eq!(row.get::<_, Option<String>>(1).as_deref(), Some("Yacine Latin"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_school_id_is_generated_when_empty_digits_are_folded_and_a_taken_id_is_refused() {
    let Some(db) = TestDb::start().await else { return };
    let g = |name: &'static str| [new_guardian(name, None, None, Relationship::Father, true)];

    // Generated: the counter starts at 1 and skips an entered ID.
    let a = enrol(&db, &student(Some("طالب أول"), None, day(2014, 1, 1)), &g("وليّ أول"), &Confirmations::default()).await.unwrap();
    assert_eq!(a.school_number, "1");
    let entered = domain::students::check_school_number(Some("٢")).unwrap();
    assert_eq!(entered.as_deref(), Some("2"), "Arabic-Indic digits are stored as Western");
    let mut s = student(Some("طالب ثان"), None, day(2014, 1, 2));
    s.school_number = entered.as_deref();
    let b = enrol(&db, &s, &g("وليّ ثان"), &Confirmations::default()).await.unwrap();
    assert_eq!(b.school_number, "2");
    let c = enrol(&db, &student(Some("طالب ثالث"), None, day(2014, 1, 3)), &g("وليّ ثالث"), &Confirmations::default()).await.unwrap();
    assert_eq!(c.school_number, "3", "the counter moved past the entered ID");
    let stored: String = db.owner.query_one("SELECT school_number FROM students WHERE id = $1", &[&b.student_id]).await.unwrap().get(0);
    assert_eq!(stored, "2");

    // Taken: refused before anything is written.
    let before = (count(&db, "students").await, count(&db, "persons").await, count(&db, "guardian_links").await);
    let mut dup = student(Some("طالب رابع"), None, day(2014, 1, 4));
    dup.school_number = Some("S26-001");
    let err = enrol(&db, &dup, &g("وليّ رابع"), &Confirmations::default()).await.unwrap_err();
    assert!(matches!(err, EnrolError::SchoolNumberTaken), "{err:?}");
    let after = (count(&db, "students").await, count(&db, "persons").await, count(&db, "guardian_links").await);
    assert_eq!(before, after);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_enrolled_minor_needs_a_guardian_but_an_adult_learner_gets_their_own() {
    let Some(db) = TestDb::start().await else { return };
    let before = count(&db, "students").await;
    let err = enrol(&db, &student(Some("قاصر بلا وليّ"), None, day(2014, 1, 1)), &[], &Confirmations::default()).await.unwrap_err();
    assert!(matches!(err, EnrolError::GuardianRequired), "{err:?}");
    assert_eq!(count(&db, "students").await, before, "nothing was written");

    // An applicant may have none; activating it without one is refused, with one it is accepted.
    let mut applicant = student(Some("طالب قيد التسجيل"), None, day(2014, 1, 1));
    applicant.status = StudentStatus::Applicant;
    let app = enrol(&db, &applicant, &[], &Confirmations::default()).await.unwrap();
    let activate = |id: Uuid| {
        let db = &db;
        async move {
            let mut conn = db.app().await;
            let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
            let r = db::status::change_status(&request.tx, &domain::ports::NoEnrolments, &request.actor, request.request_id, id, StudentStatus::Enrolled, today(), "activation", today(), new_id()).await;
            if r.is_ok() {
                request.commit().await.unwrap();
            }
            r
        }
    };
    let refused = activate(app.student_id).await.unwrap_err();
    assert!(matches!(refused, db::status::StatusFailure::Rule(StatusError::GuardianRequired)), "{refused:?}");
    let status: String = db.owner.query_one("SELECT status::text FROM students WHERE id = $1", &[&app.student_id]).await.unwrap().get(0);
    assert_eq!(status, "applicant");
    // A guardian is added, then the activation goes through and the history has both rows.
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let mut next = new_id;
        let add = db::links::AddLink {
            student_id: app.student_id,
            source: GuardianSource::New { name_ar: Some("وليّ لاحق"), name_latin: None, email: None, contact_language: ContactLanguage::Ar, phone_e164: None },
            link: link(Relationship::Mother, true),
            starts_on: None,
            verification: None,
            today: today(),
        };
        db::links::add(&request.tx, &request.actor, request.request_id, &add, &Confirmations::default(), &mut next).await.unwrap();
        request.commit().await.unwrap();
    }
    activate(app.student_id).await.unwrap();
    let history: Vec<(Option<String>, String)> = db
        .owner
        .query("SELECT from_status::text, to_status::text FROM student_status_changes WHERE student_id = $1 ORDER BY created_at, id", &[&app.student_id])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert_eq!(history, [(None, "applicant".to_string()), (Some("applicant".to_string()), "enrolled".to_string())]);

    // The adult learner needs none and gets their own guardian, payer, with a `self` link.
    let mut adult = student(Some("طالب بالغ جديد"), None, day(1995, 5, 5));
    adult.adult_learner = true;
    let done = enrol(&db, &adult, &[], &Confirmations::default()).await.unwrap();
    let row = db
        .owner
        .query_one(
            "SELECT l.relationship::text, l.priority, l.is_payer, l.receives_attendance, g.person_id = s.person_id \
               FROM guardian_links l JOIN guardians g ON g.id = l.guardian_id JOIN students s ON s.id = l.student_id \
              WHERE l.student_id = $1",
            &[&done.student_id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "self");
    assert_eq!(row.get::<_, i16>(1), 1);
    assert!(row.get::<_, bool>(2) && row.get::<_, bool>(3) && row.get::<_, bool>(4));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_number_already_on_another_guardian_is_saved_only_after_shared_phone_is_confirmed() {
    let Some(db) = TestDb::start().await else { return };
    let shared = seed::students::FATIMA_NUMBER_E164;
    let s = student(Some("طالب الرقم المشترك"), None, day(2014, 2, 2));
    let before = (count(&db, "students").await, count(&db, "guardians").await, count(&db, "contact_numbers").await);

    let err = enrol(&db, &s, &[new_guardian("وليّ الرقم المشترك", Some(shared), None, Relationship::Father, true)], &Confirmations::default()).await.unwrap_err();
    let EnrolError::Conflict(findings) = err else { panic!("{err:?}") };
    assert_eq!(findings.needs(), ["shared_phone"]);
    assert_eq!(findings.phones.len(), 1);
    assert_eq!(findings.phones[0].guardian_id, sids::GUARDIAN_FATIMA, "the other guardian is named, not the number");
    assert_eq!(before, (count(&db, "students").await, count(&db, "guardians").await, count(&db, "contact_numbers").await), "nothing is written on the first submit");

    let done = enrol(
        &db,
        &s,
        &[new_guardian("وليّ الرقم المشترك", Some(shared), None, Relationship::Father, true)],
        &Confirmations { shared_phone: true, ..Confirmations::default() },
    )
    .await
    .unwrap();
    // Each guardian keeps separate links; the number is now on two persons.
    let holders: i64 = db.owner.query_one("SELECT count(DISTINCT person_id) FROM contact_numbers WHERE number_e164 = $1 AND school_id = $2 AND ends_on IS NULL", &[&shared, &ids::SIDR]).await.unwrap().get(0);
    assert_eq!(holders, 2);
    let fatima_links: i64 = db.owner.query_one("SELECT count(*) FROM guardian_links WHERE guardian_id = $1 AND student_id = $2", &[&sids::GUARDIAN_FATIMA, &done.student_id]).await.unwrap().get(0);
    assert_eq!(fatima_links, 0, "a shared phone links nothing (constitution III)");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_third_nour_eddine_with_the_seeded_date_of_birth_is_a_possible_duplicate_until_confirmed() {
    let Some(db) = TestDb::start().await else { return };
    let dob = NaiveDate::parse_from_str(seed::students::NOUR_DIN_DOB, "%Y-%m-%d").unwrap();
    let third = student(Some("نور الدين"), None, dob);
    let guardians = || [new_guardian("وليّ الثالث", None, None, Relationship::Father, true)];
    let before = (count(&db, "students").await, count(&db, "persons").await);

    let err = enrol(&db, &third, &guardians(), &Confirmations::default()).await.unwrap_err();
    let EnrolError::Conflict(findings) = err else { panic!("{err:?}") };
    assert_eq!(findings.needs(), ["distinct_from"]);
    let mut listed: Vec<Uuid> = findings.duplicates.iter().map(|m| m.student_id).collect();
    listed.sort();
    let mut seeded = vec![sids::STUDENT_NOUR_DIN_1, sids::STUDENT_NOUR_DIN_2];
    seeded.sort();
    assert_eq!(listed, seeded, "both seeded students are listed");
    assert_eq!(before, (count(&db, "students").await, count(&db, "persons").await), "nothing is written on the first submit");

    // A partial confirmation is not enough.
    let err = enrol(&db, &third, &guardians(), &Confirmations { distinct_from: vec![sids::STUDENT_NOUR_DIN_1], ..Confirmations::default() }).await.unwrap_err();
    assert!(matches!(err, EnrolError::Conflict(_)));

    let done = enrol(&db, &third, &guardians(), &Confirmations { distinct_from: seeded.clone(), ..Confirmations::default() }).await.unwrap();
    let pairs = db
        .owner
        .query(
            "SELECT student_a_id, student_b_id, status::text, reason, detected_via, basis, resolved_by FROM duplicate_candidates \
              WHERE student_a_id = $1 OR student_b_id = $1 ORDER BY student_a_id, student_b_id",
            &[&done.student_id],
        )
        .await
        .unwrap();
    assert_eq!(pairs.len(), 2, "one pair per match");
    for p in &pairs {
        let (a, b): (Uuid, Uuid) = (p.get(0), p.get(1));
        assert!(a < b, "stored in order");
        assert_eq!(p.get::<_, String>(2), "distinct");
        assert_eq!(p.get::<_, String>(3), "confirmed_distinct_at_enrolment");
        assert_eq!(p.get::<_, String>(4), "enrolment");
        assert_eq!(p.get::<_, Uuid>(6), ids::MEMBERSHIP_SIDR_DIRECTOR);
    }
    // The seeded pair itself stays unreviewed: the review page still lists it.
    let seeded_pair: i64 = db
        .owner
        .query_one("SELECT count(*) FROM duplicate_candidates WHERE student_a_id = ANY($1) AND student_b_id = ANY($1)", &[&seeded])
        .await
        .unwrap()
        .get(0);
    assert_eq!(seeded_pair, 0);

    // The same date of birth and the same name again: none of those pairs is flagged again.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let key = domain::students::duplicate_name_key(Some("نور الدين"), None);
    let again = db::students::find_duplicates(&request.tx, &key, dob, Some(done.student_id)).await.unwrap();
    assert!(again.is_empty(), "reviewed pairs are not offered again: {again:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_email_already_used_by_another_person_is_not_stored_and_warns() {
    let Some(db) = TestDb::start().await else { return };
    let done = enrol(
        &db,
        &student(Some("طالب البريد"), None, day(2014, 3, 3)),
        &[
            new_guardian("وليّ أول بالبريد", None, Some(seed::students::FATIMA_EMAIL), Relationship::Father, true),
            new_guardian("وليّ ثان بالبريد", None, Some("second@example.test"), Relationship::Mother, false),
        ],
        &Confirmations::default(),
    )
    .await
    .unwrap();
    assert_eq!(done.warnings, ["email_in_use"]);
    let first: Option<String> = db.owner.query_one("SELECT email::text FROM persons WHERE id = $1", &[&done.links[0].person_id]).await.unwrap().get(0);
    assert_eq!(first, None, "Fatima's address belongs to Fatima");
    let second: Option<String> = db.owner.query_one("SELECT email::text FROM persons WHERE id = $1", &[&done.links[1].person_id]).await.unwrap().get(0);
    assert_eq!(second.as_deref(), Some("second@example.test"));
    let owners: i64 = db.owner.query_one("SELECT count(*) FROM persons WHERE email = $1::text::citext AND school_id = $2", &[&seed::students::FATIMA_EMAIL, &ids::SIDR]).await.unwrap().get(0);
    assert_eq!(owners, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_verified_at_the_desk_stores_who_when_and_the_kind_of_document_and_never_its_number() {
    let Some(db) = TestDb::start().await else { return };
    let mut guardian = new_guardian("وليّ موثّق", Some("+213555700099"), None, Relationship::Mother, true);
    guardian.verification = Some(DeskVerification { document: VerificationDocument::FamilyBooklet });
    let done = enrol(&db, &student(Some("طالب موثّق"), None, day(2014, 6, 6)), &[guardian], &Confirmations::default()).await.unwrap();
    let link = &done.links[0];

    let g = db
        .owner
        .query_one("SELECT identity_verified_by, identity_verified_at IS NOT NULL, identity_verification_document::text FROM guardians WHERE id = $1", &[&link.guardian_id])
        .await
        .unwrap();
    assert_eq!(g.get::<_, Uuid>(0), ids::MEMBERSHIP_SIDR_DIRECTOR);
    assert!(g.get::<_, bool>(1));
    assert_eq!(g.get::<_, String>(2), "family_booklet");
    let l = db.owner.query_one("SELECT verified_by, verified_at IS NOT NULL, verification_document::text FROM guardian_links WHERE id = $1", &[&link.link_id]).await.unwrap();
    assert_eq!(l.get::<_, Uuid>(0), ids::MEMBERSHIP_SIDR_DIRECTOR);
    assert!(l.get::<_, bool>(1));
    assert_eq!(l.get::<_, String>(2), "family_booklet");
    let n = db.owner.query_one("SELECT verified_by, verification_document::text FROM contact_numbers WHERE person_id = $1", &[&link.person_id]).await.unwrap();
    assert_eq!(n.get::<_, Uuid>(0), ids::MEMBERSHIP_SIDR_DIRECTOR);
    assert_eq!(n.get::<_, String>(1), "family_booklet");

    // No column holds a document number: the only document columns are the enum kinds.
    let columns: Vec<String> = db
        .owner
        .query(
            "SELECT table_name || '.' || column_name FROM information_schema.columns \
              WHERE table_schema = 'public' AND table_name IN ('guardians', 'guardian_links', 'contact_numbers', 'students', 'persons') \
                AND (column_name ILIKE '%document%' OR column_name ILIKE '%id_number%' OR column_name ILIKE '%national%')",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(columns.iter().all(|c| c.ends_with("verification_document")), "{columns:?}");
    let types: Vec<String> = db
        .owner
        .query(
            "SELECT DISTINCT data_type || ':' || udt_name FROM information_schema.columns WHERE table_schema = 'public' AND column_name LIKE '%verification_document'",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(types, ["USER-DEFINED:verification_document"], "the kind of document only, never free text");
}
