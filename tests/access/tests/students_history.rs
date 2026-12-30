//! A student's readable history (feature 002 T091; US4, US5; FR-019; quickstart V13, V15, V16, V19).
//!
//! `db::students::history` lists the status changes, the link periods (a period starting, and a link
//! ending), the number changes and the desk verifications, newest first, paged by cursor, read from the
//! rows themselves. A teacher gets neither the flags nor the numbers nor the verifications.

use access_tests::reach::today as db_today;
use access_tests::{TestDb, new_id};
use chrono::{Days, NaiveDate};
use db::links::{ChangeLink, EndLink, LinkEdit};
use db::numbers::NumberChange;
use db::students::{HistoryCursor, HistoryEvent, HistoryScope};
use domain::ports::NoEnrolments;
use domain::students::{StudentStatus, VerificationDocument};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

fn plus(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_add_days(Days::new(days)).unwrap()
}

/// Gives أمين a few things to remember: a payer change, a former guardian already in the fixtures, a
/// new number for فاطمة, a desk check, a withdrawal and a return.
async fn make_history(db: &TestDb, today: NaiveDate) {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let mut next = new_id;
    db::links::change_from(
        &request.tx,
        &request.actor,
        request.request_id,
        &ChangeLink {
            student_id: sids::STUDENT_AMINE,
            guardian_id: sids::GUARDIAN_KARIM,
            effective_on: plus(today, 20),
            reason: "الأب لم يعد الدافع",
            edit: LinkEdit { is_payer: Some(false), ..LinkEdit::default() },
            payer: db::links::PayerChoice::Nobody,
            today,
        },
        &mut next,
    )
    .await
    .unwrap();
    db::numbers::change_number(
        &request.tx,
        &request.actor,
        request.request_id,
        &NumberChange { id: new_id(), person_id: sids::PERSON_FATIMA, number_e164: "+213555000111", today, reason: Some("رقم جديد") },
    )
    .await
    .unwrap();
    db::guardians::verify(
        &request.tx,
        &request.actor,
        request.request_id,
        &db::guardians::DeskCheck { guardian_id: sids::GUARDIAN_FATIMA, document: VerificationDocument::IdCard, student_ids: None, verify_number: true, today },
    )
    .await
    .unwrap();
    db::status::change_status(&request.tx, &NoEnrolments, &request.actor, request.request_id, sids::STUDENT_AMINE, StudentStatus::Withdrawn, today, "انتقال", today, new_id())
        .await
        .unwrap();
    // The withdrawal and the return are two requests, as they are in life: the enrolment periods pair
    // them by the time each row was written.
    request.commit().await.unwrap();
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::status::change_status(&request.tx, &NoEnrolments, &request.actor, request.request_id, sids::STUDENT_AMINE, StudentStatus::Enrolled, today, "عودة", today, new_id())
        .await
        .unwrap();
    // A link that ends: the fixtures' former guardian is already ended; end Karim's from a date too.
    db::links::end_at(
        &request.tx,
        &request.actor,
        request.request_id,
        &EndLink { student_id: sids::STUDENT_AMINE, guardian_id: sids::GUARDIAN_KARIM, ends_on: plus(today, 60), reason: "انتهاء مجدول", leave_without_guardian: false, payer: db::links::PayerChoice::Nobody, today },
        &mut new_id,
    )
    .await
    .unwrap();
    request.commit().await.unwrap();
}

async fn page(db: &TestDb, membership: Uuid, student: Uuid, scope: HistoryScope, cursor: Option<&HistoryCursor>, limit: i64) -> db::students::HistoryPage {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    db::students::history(&request.tx, student, scope, cursor, limit).await.unwrap()
}

fn count(events: &[HistoryEvent], kind: &str) -> usize {
    events.iter().filter(|e| e.kind == kind).count()
}

async fn scalar(db: &TestDb, sql: &str, student: Uuid) -> usize {
    usize::try_from(db.owner.query_one(sql, &[&student]).await.unwrap().get::<_, i64>(0)).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_history_lists_every_kind_newest_first_and_equals_the_underlying_rows() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    make_history(&db, today).await;

    let all = page(&db, DIRECTOR, sids::STUDENT_AMINE, HistoryScope::Office, None, 200).await;
    assert!(all.next.is_none());
    let events = all.items;

    // Newest first.
    assert!(events.windows(2).all(|w| (w[0].occurred_at, w[0].id) >= (w[1].occurred_at, w[1].id)), "newest first");
    // The events equal the rows: one per status change, per link period, per pure end, per number row of a
    // linked guardian, and one per desk check.
    assert_eq!(count(&events, "status"), scalar(&db, "SELECT count(*) FROM student_status_changes WHERE student_id = $1", sids::STUDENT_AMINE).await);
    assert_eq!(count(&events, "status"), 3, "enrolment, withdrawal and return");
    let periods = scalar(&db, "SELECT count(*) FROM guardian_links WHERE student_id = $1", sids::STUDENT_AMINE).await;
    let pure_ends = scalar(
        &db,
        "SELECT count(*) FROM guardian_links l WHERE l.student_id = $1 AND l.ends_on IS NOT NULL AND l.ends_on > l.starts_on \
            AND NOT EXISTS (SELECT 1 FROM guardian_links n WHERE n.guardian_id = l.guardian_id AND n.student_id = l.student_id AND n.id <> l.id \
                              AND n.starts_on = l.ends_on AND n.created_at >= l.created_at)",
        sids::STUDENT_AMINE,
    )
    .await;
    assert_eq!(count(&events, "link"), periods + pure_ends);
    assert_eq!(
        events.iter().filter(|e| e.kind == "link" && e.action == "guardian_link.ended").count(),
        pure_ends,
        "the former guardian's end and the scheduled end"
    );
    let numbers = scalar(
        &db,
        "SELECT count(*) FROM contact_numbers n WHERE n.person_id IN (SELECT g.person_id FROM guardians g JOIN guardian_links l ON l.guardian_id = g.id WHERE l.student_id = $1)",
        sids::STUDENT_AMINE,
    )
    .await;
    assert_eq!(count(&events, "number"), numbers);
    assert!(events.iter().any(|e| e.action == "contact_number.changed" && e.reason.as_deref() == Some("رقم جديد")), "the change carries its reason");
    assert_eq!(count(&events, "verification"), 1, "one desk check, whatever number of rows it stamped");
    let desk = events.iter().find(|e| e.kind == "verification").unwrap();
    assert_eq!(desk.details["document"], "id_card");
    assert!(desk.details["covers"].as_array().unwrap().len() >= 2, "identity, relationship and number: {:?}", desk.details);

    // Status changes keep their reasons and actors; a number is only ever its last four digits.
    let withdrawal = events.iter().find(|e| e.action == "student.status_changed" && e.details["to"] == "withdrawn").unwrap();
    assert_eq!(withdrawal.reason.as_deref(), Some("انتقال"));
    assert!(withdrawal.actor_name_ar.is_some() || withdrawal.actor_name_latin.is_some());
    for e in events.iter().filter(|e| e.kind == "number") {
        let masked = e.details["number"].as_str().unwrap();
        assert!(masked.starts_with('…') && masked.chars().count() == 5, "{masked}");
    }
    let everything = serde_json::to_string(&events.iter().map(|e| &e.details).collect::<Vec<_>>()).unwrap();
    assert!(!everything.contains("555112233") && !everything.contains("+213"), "no clear number in the history");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_history_is_paged_by_cursor_without_gaps_or_repeats() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    make_history(&db, today).await;
    let all = page(&db, DIRECTOR, sids::STUDENT_AMINE, HistoryScope::Office, None, 200).await.items;
    assert!(all.len() > 8);
    for size in [1_i64, 3, 5] {
        let mut collected: Vec<Uuid> = Vec::new();
        let mut cursor: Option<HistoryCursor> = None;
        let mut pages = 0;
        loop {
            let p = page(&db, DIRECTOR, sids::STUDENT_AMINE, HistoryScope::Office, cursor.as_ref(), size).await;
            assert!(i64::try_from(p.items.len()).unwrap() <= size);
            collected.extend(p.items.iter().map(|e| e.id));
            pages += 1;
            match p.next {
                // The cursor survives the trip through its text form (a URL).
                Some(next) => cursor = Some(HistoryCursor::decode(&next.encode()).expect("a cursor decodes")),
                None => break,
            }
            assert!(pages < 100);
        }
        assert_eq!(collected, all.iter().map(|e| e.id).collect::<Vec<_>>(), "page size {size}: the same order, no repeats, no gaps");
    }
    assert!(HistoryCursor::decode("nonsense").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_gets_no_flags_no_numbers_and_no_verifications() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    make_history(&db, today).await;

    let office = page(&db, DIRECTOR, sids::STUDENT_AMINE, HistoryScope::Office, None, 200).await.items;
    let teacher = page(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, sids::STUDENT_AMINE, HistoryScope::Teacher, None, 200).await.items;
    assert!(count(&office, "number") > 0 && count(&office, "verification") > 0);
    assert_eq!(count(&teacher, "number"), 0, "no numbers for a teacher");
    assert_eq!(count(&teacher, "verification"), 0, "no desk checks for a teacher");
    assert!(count(&teacher, "status") > 0 && count(&teacher, "link") > 0, "names, relationship and priority stay");
    for e in teacher.iter().filter(|e| e.kind == "link") {
        let object = e.details.as_object().unwrap();
        for flag in ["receives_attendance", "can_see_charges", "is_payer", "ends_on"] {
            assert!(!object.contains_key(flag), "a teacher's link event holds `{flag}`: {object:?}");
        }
        assert!(object.contains_key("relationship") && object.contains_key("priority"));
    }
    // The office's link events do carry the flags.
    assert!(office.iter().filter(|e| e.kind == "link" && e.action != "guardian_link.ended").all(|e| e.details.get("is_payer").is_some()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_enrolment_periods_pair_each_enrolment_with_the_next_departure() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    make_history(&db, today).await;
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let periods = db::students::enrolment_periods(&request.tx, sids::STUDENT_AMINE).await.unwrap();
    assert_eq!(periods.len(), 2, "the first stay and the return, on one record");
    assert_eq!((periods[0].started_on, periods[0].ended_on, periods[0].end_status), (today, None, None), "newest first, open");
    assert_eq!(periods[1].ended_on, Some(today));
    assert_eq!(periods[1].end_status, Some(StudentStatus::Withdrawn));
    // هدى, withdrawn in the fixtures, has one period that ended.
    let huda = db::students::enrolment_periods(&request.tx, sids::STUDENT_HUDA).await.unwrap();
    assert_eq!(huda.len(), 1);
    assert_eq!(huda[0].end_status, Some(StudentStatus::Withdrawn));
}
