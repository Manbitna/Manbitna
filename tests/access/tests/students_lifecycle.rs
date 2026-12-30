//! The lifecycle of a student on one record (feature 002 T105; quickstart V16; US5; FR-016 to FR-019;
//! research R9; data-model.md "Student status change").
//!
//! Every arrow of the state diagram works and any other is refused; a change is dated today or
//! earlier and not before the previous one; a withdrawal calls `EnrolmentPort::end_enrolments_for_student`
//! in the same transaction (a recording fake proves the call, the real port of feature 003 proves the
//! effect) and 002 itself writes no `group_enrolments` row; an archived student leaves the directory
//! and the work lists but a guardian still reads their history; a returning student keeps the record,
//! the school ID and the guardians; a mistake is corrected by a new row.

use std::cell::RefCell;

use access_tests::reach::{clear_fixture_reach, give_reach, today as db_today};
use access_tests::{TestDb, new_id};
use chrono::{Days, NaiveDate};
use db::links::EndLink;
use db::relationships::{Family, guardian_children};
use db::search::{Scope, StudentSearch};
use db::status::StatusFailure;
use domain::RelationshipProvider;
use domain::ports::{EnrolmentPort, EnrolmentSummary, NoEnrolments, PortError};
use domain::students::{StatusError, StudentStatus};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

fn minus(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_sub_days(Days::new(days)).unwrap()
}

/// A port that records what it is asked and can be told to fail.
#[derive(Default)]
struct Recorder {
    calls: RefCell<Vec<(Uuid, NaiveDate, String)>>,
    fail: bool,
}

impl EnrolmentPort for Recorder {
    async fn list_for_student(&self, _student_id: Uuid) -> Result<Vec<EnrolmentSummary>, PortError> {
        Ok(Vec::new())
    }

    async fn end_enrolments_for_student(&self, student_id: Uuid, effective_on: NaiveDate, reason: &str) -> Result<(), PortError> {
        self.calls.borrow_mut().push((student_id, effective_on, reason.to_string()));
        if self.fail { Err(PortError("the port failed".into())) } else { Ok(()) }
    }
}

/// Changes a status as the director with `port`, committing when it worked.
async fn change(
    db: &TestDb,
    port: &impl EnrolmentPort,
    student: Uuid,
    to: StudentStatus,
    on: NaiveDate,
    reason: &str,
    today: NaiveDate,
) -> Result<db::status::StatusChanged, StatusFailure> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let done = db::status::change_status(&request.tx, port, &request.actor, request.request_id, student, to, on, reason, today, new_id()).await;
    if done.is_ok() {
        request.commit().await.unwrap();
    }
    done
}

async fn status_of(db: &TestDb, student: Uuid) -> (String, NaiveDate) {
    let r = db.owner.query_one("SELECT status::text, status_since FROM students WHERE id = $1", &[&student]).await.unwrap();
    (r.get(0), r.get(1))
}

async fn rows_of(db: &TestDb, student: Uuid) -> Vec<(Option<String>, String, NaiveDate, String)> {
    db.owner
        .query(
            "SELECT from_status::text, to_status::text, effective_on, reason FROM student_status_changes WHERE student_id = $1 ORDER BY effective_on, created_at, id",
            &[&student],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
        .collect()
}

async fn open_memberships(db: &TestDb, student: Uuid) -> i64 {
    db.owner
        .query_one("SELECT count(*) FROM group_enrolments WHERE student_id = $1 AND (ends_on IS NULL OR ends_on > current_date)", &[&student])
        .await
        .unwrap()
        .get(0)
}

async fn group_rows(db: &TestDb) -> i64 {
    db.owner.query_one("SELECT count(*) FROM group_enrolments", &[]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_arrow_of_the_state_diagram_works_and_any_other_is_refused() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let amine = sids::STUDENT_AMINE;

    // enrolled → graduated → enrolled → withdrawn → enrolled: four arrows, four rows.
    for (to, reason) in [
        (StudentStatus::Graduated, "أتمّ المرحلة"),
        (StudentStatus::Enrolled, "عاد"),
        (StudentStatus::Withdrawn, "انتقل"),
        (StudentStatus::Enrolled, "عاد مرة أخرى"),
    ] {
        let done = change(&db, &NoEnrolments, amine, to, today, reason, today).await.unwrap();
        assert_eq!(done.to, to);
        assert_eq!(status_of(&db, amine).await, (to.as_str().to_string(), today), "the stored status is the status today");
    }
    assert_eq!(rows_of(&db, amine).await.len(), 5, "the enrolment and the four moves");

    // Any other arrow is refused and writes nothing.
    let before = rows_of(&db, amine).await;
    for to in [StudentStatus::Enrolled, StudentStatus::Applicant] {
        let refused = change(&db, &NoEnrolments, amine, to, today, "غير مسموح", today).await;
        assert!(matches!(refused, Err(StatusFailure::Rule(StatusError::InvalidTransition))), "enrolled → {to:?}: {refused:?}");
    }
    change(&db, &NoEnrolments, amine, StudentStatus::Graduated, today, "تخرّج", today).await.unwrap();
    for to in [StudentStatus::Withdrawn, StudentStatus::Graduated, StudentStatus::Applicant] {
        let refused = change(&db, &NoEnrolments, amine, to, today, "غير مسموح", today).await;
        assert!(matches!(refused, Err(StatusFailure::Rule(StatusError::InvalidTransition))), "graduated → {to:?}: {refused:?}");
    }
    assert_eq!(rows_of(&db, amine).await.len(), before.len() + 1, "only the one real move was written");

    // The applicant: declined is an arrow; activating needs a guardian.
    let applicant = sids::STUDENT_APPLICANT;
    let no_guardian = change(&db, &NoEnrolments, applicant, StudentStatus::Enrolled, today, "تفعيل", today).await;
    assert!(matches!(no_guardian, Err(StatusFailure::Rule(StatusError::GuardianRequired))), "{no_guardian:?}");
    assert_eq!(status_of(&db, applicant).await.0, "applicant");
    change(&db, &NoEnrolments, applicant, StudentStatus::Withdrawn, today, "رُفض الطلب", today).await.unwrap();
    assert_eq!(status_of(&db, applicant).await.0, "withdrawn");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_future_date_or_a_date_before_the_previous_change_answers_status_date_invalid() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let amine = sids::STUDENT_AMINE;
    let future = change(&db, &NoEnrolments, amine, StudentStatus::Withdrawn, today.checked_add_days(Days::new(1)).unwrap(), "غدًا", today).await;
    assert!(matches!(future, Err(StatusFailure::Rule(StatusError::DateInvalid))), "{future:?}");
    // The first row of أمين is 2025-09-01: nothing may be dated before it.
    let early = change(&db, &NoEnrolments, amine, StudentStatus::Withdrawn, NaiveDate::from_ymd_opt(2025, 8, 31).unwrap(), "قبل التسجيل", today).await;
    assert!(matches!(early, Err(StatusFailure::Rule(StatusError::DateInvalid))), "{early:?}");
    let short = change(&db, &NoEnrolments, amine, StudentStatus::Withdrawn, today, "ab", today).await;
    assert!(matches!(short, Err(StatusFailure::ReasonRequired)), "{short:?}");
    assert_eq!(rows_of(&db, amine).await.len(), 1, "nothing was written");
    // A past date is fine for the status record, and the next change may not precede it.
    let past = minus(today, 10);
    change(&db, &NoEnrolments, amine, StudentStatus::Withdrawn, past, "انتقل قبل أيام", today).await.unwrap();
    assert_eq!(status_of(&db, amine).await, ("withdrawn".to_string(), past));
    let before_it = change(&db, &NoEnrolments, amine, StudentStatus::Enrolled, minus(today, 11), "قبل الانسحاب", today).await;
    assert!(matches!(before_it, Err(StatusFailure::Rule(StatusError::DateInvalid))), "{before_it:?}");
    change(&db, &NoEnrolments, amine, StudentStatus::Enrolled, past, "اليوم نفسه جائز", today).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withdrawal_calls_the_port_in_the_same_transaction_and_writes_no_membership() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let amine = sids::STUDENT_AMINE;
    let memberships = group_rows(&db).await;

    // Only a move to an archived status calls the port, once, with the date and the reason.
    let recorder = Recorder::default();
    change(&db, &recorder, amine, StudentStatus::Graduated, today, "أتمّ المرحلة", today).await.unwrap();
    change(&db, &recorder, amine, StudentStatus::Enrolled, today, "عاد", today).await.unwrap();
    change(&db, &recorder, amine, StudentStatus::Withdrawn, today, "انتقلت الأسرة", today).await.unwrap();
    assert_eq!(
        *recorder.calls.borrow(),
        [(amine, today, "أتمّ المرحلة".to_string()), (amine, today, "انتقلت الأسرة".to_string())],
        "graduation and withdrawal call it; activation does not"
    );
    assert_eq!(group_rows(&db).await, memberships, "002 writes no group_enrolments row");

    // The call is inside the transaction: when the port fails the whole change rolls back.
    let failing = Recorder { fail: true, ..Recorder::default() };
    change(&db, &NoEnrolments, amine, StudentStatus::Enrolled, today, "عاد مرة أخرى", today).await.unwrap();
    let before = rows_of(&db, amine).await;
    let failed = change(&db, &failing, amine, StudentStatus::Withdrawn, today, "سيفشل", today).await;
    assert!(matches!(failed, Err(StatusFailure::Port(_))), "{failed:?}");
    assert_eq!(rows_of(&db, amine).await, before, "no status row");
    assert_eq!(status_of(&db, amine).await.0, "enrolled");
    assert_eq!(db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'student.status_changed' AND reason = 'سيفشل'", &[]).await.unwrap().get::<_, i64>(0), 0, "no audit event either");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_feature_003_behind_the_port_a_withdrawal_ends_the_memberships_with_it() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;
    let today = db_today(&db.owner).await;
    let student = sids::STUDENT_AMINE;
    // The fixtures already put أمين in groups; the test adds one more, taught by Amina.
    let already = open_memberships(&db, student).await;
    give_reach(&db.owner, ids::SIDR, DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &[student]).await;
    assert_eq!(open_memberships(&db, student).await, already + 1);

    // Rolled back: the status change and the end of the membership go together.
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, DIRECTOR).await;
        let port = db::groups::Enrolments::new(&request);
        db::status::change_status(&request.tx, &port, &request.actor, request.request_id, student, StudentStatus::Withdrawn, today, "انتقل", today, new_id()).await.unwrap();
        // Inside the transaction the membership already ended.
        let ended: i64 = request.tx.query_one("SELECT count(*) FROM group_enrolments WHERE student_id = $1 AND ends_on = $2", &[&student, &today]).await.unwrap().get(0);
        assert_eq!(ended, already + 1, "every open membership");
    }
    assert_eq!(open_memberships(&db, student).await, already + 1, "dropped without commit: still a member");
    assert_eq!(status_of(&db, student).await.0, "enrolled");

    // Committed: the student is archived and the membership ended today, with the reason.
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, DIRECTOR).await;
        let port = db::groups::Enrolments::new(&request);
        db::status::change_status(&request.tx, &port, &request.actor, request.request_id, student, StudentStatus::Withdrawn, today, "انتقل", today, new_id()).await.unwrap();
        request.commit().await.unwrap();
    }
    assert_eq!(open_memberships(&db, student).await, 0, "every open membership ended with the withdrawal");
    let reasons: Vec<String> = db.owner.query("SELECT ended_reason FROM group_enrolments WHERE student_id = $1", &[&student]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(reasons.iter().all(|r| r == "انتقل"), "{reasons:?}");
    // The teacher no longer reaches the archived student, who is out of every current roster.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let reach: Vec<Uuid> = request
        .tx
        .query("SELECT app.student_ids_in_reach($1, $2)", &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &today])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(!reach.contains(&student));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_archived_student_leaves_the_directory_and_the_queue_but_the_guardian_still_reads_the_history() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let amine = sids::STUDENT_AMINE;
    change(&db, &NoEnrolments, amine, StudentStatus::Withdrawn, today, "انتقل", today).await.unwrap();

    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let search = |statuses: &'static [StudentStatus]| StudentSearch { q: "", statuses, attention: None, cursor: None, limit: 100, today, scope: Scope::School, through_guardians: true };
    let current = db::search::students(&request.tx, &search(&[])).await.unwrap().items;
    assert!(!current.iter().any(|h| h.student_id == amine), "absent from the default directory");
    assert!(!current.iter().any(|h| h.student_id == sids::STUDENT_HUDA), "هدى too");
    let archived = db::search::students(&request.tx, &search(&[StudentStatus::Withdrawn, StudentStatus::Graduated])).await.unwrap().items;
    assert!(archived.iter().any(|h| h.student_id == amine) && archived.iter().any(|h| h.student_id == sids::STUDENT_HUDA), "present under the archived filter");
    let queue = db::search::queue(&request.tx, today).await.unwrap();
    assert!(!queue.iter().any(|h| h.student_id == amine), "and not in the work list");
    drop(request);

    // The guardian still reaches the child's record and history, with the status "withdrawn".
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_FATIMA).await;
    let children = guardian_children(&request.tx, sids::PERSON_FATIMA, today).await.unwrap();
    let child = children.iter().find(|c| c.student_id == amine).expect("still linked");
    assert_eq!(child.status, "withdrawn");
    assert!(Family::new(&request.tx).guardian_can_view_child(sids::PERSON_FATIMA, amine, today).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn re_enrolment_reuses_the_record_the_school_id_and_the_guardians_and_needs_a_guardian_unless_adult() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let huda = sids::STUDENT_HUDA;
    let number: String = db.owner.query_one("SELECT school_number FROM students WHERE id = $1", &[&huda]).await.unwrap().get(0);
    let students_before: i64 = db.owner.query_one("SELECT count(*) FROM students", &[]).await.unwrap().get(0);

    // Her mother's link ended meanwhile: a minor cannot return without a guardian.
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, DIRECTOR).await;
        db::links::end_at(
            &request.tx,
            &request.actor,
            request.request_id,
            &EndLink { student_id: huda, guardian_id: sids::GUARDIAN_HUDA_MOTHER, ends_on: today, reason: "انتهت الوصاية", leave_without_guardian: false, payer: db::links::PayerChoice::Nobody, today },
            &mut new_id,
        )
        .await
        .expect("an archived student's last guardian needs no confirmation");
        request.commit().await.unwrap();
    }
    let refused = change(&db, &NoEnrolments, huda, StudentStatus::Enrolled, today, "عودة", today).await;
    assert!(matches!(refused, Err(StatusFailure::Rule(StatusError::GuardianRequired))), "{refused:?}");

    // Her mother is linked again (a new period: the record keeps both) and the return works.
    db.owner
        .execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, is_payer, starts_on, reason, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, 'mother', 1, true, $4, 'added', $5)",
            &[&ids::SIDR, &sids::GUARDIAN_HUDA_MOTHER, &huda, &today, &DIRECTOR],
        )
        .await
        .unwrap();
    change(&db, &NoEnrolments, huda, StudentStatus::Enrolled, today, "عودة بعد سنة", today).await.unwrap();

    // The same record, the same school ID, no new student row.
    assert_eq!(status_of(&db, huda).await, ("enrolled".to_string(), today));
    let after: String = db.owner.query_one("SELECT school_number FROM students WHERE id = $1", &[&huda]).await.unwrap().get(0);
    assert_eq!(after, number);
    assert_eq!(db.owner.query_one("SELECT count(*) FROM students", &[]).await.unwrap().get::<_, i64>(0), students_before, "one students row");
    // The history lists the enrolment, the seeded withdrawal and the return, and the periods are two.
    let rows = rows_of(&db, huda).await;
    assert_eq!(rows.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["enrolled", "withdrawn", "enrolled"]);
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let periods = db::students::enrolment_periods(&request.tx, huda).await.unwrap();
    assert_eq!(periods.len(), 2);
    assert_eq!((periods[0].started_on, periods[0].ended_on), (today, None));
    assert_eq!(periods[1].end_status, Some(StudentStatus::Withdrawn));
    drop(request);

    // An adult learner needs none: عمر withdraws, loses his own link, and returns.
    change(&db, &NoEnrolments, sids::STUDENT_OMAR, StudentStatus::Withdrawn, today, "سفر", today).await.unwrap();
    {
        let mut conn = db.app().await;
        let request = db.act_as(&mut conn, DIRECTOR).await;
        db::links::end_at(
            &request.tx,
            &request.actor,
            request.request_id,
            &EndLink { student_id: sids::STUDENT_OMAR, guardian_id: sids::GUARDIAN_OMAR, ends_on: today, reason: "إنهاء", leave_without_guardian: false, payer: db::links::PayerChoice::Nobody, today },
            &mut new_id,
        )
        .await
        .unwrap();
        request.commit().await.unwrap();
    }
    change(&db, &NoEnrolments, sids::STUDENT_OMAR, StudentStatus::Enrolled, today, "عودة", today).await.expect("an adult learner is their own contact");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_student_in_two_groups_is_one_row_and_both_memberships_are_listed_through_the_port() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;
    let student = sids::STUDENT_SALMA;
    let already = open_memberships(&db, student).await;
    // Two more groups taught at once, one student (FR-004): every membership comes through the port.
    give_reach(&db.owner, ids::SIDR, DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &[student]).await;
    give_reach(&db.owner, ids::SIDR, DIRECTOR, sids::MEMBERSHIP_SIDR_TEACHER2, &[student]).await;

    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let listed = db::groups::Enrolments::new(&request).list_for_student(student).await.unwrap();
    assert_eq!(i64::try_from(listed.len()).unwrap(), already + 2, "the fixture's group and the two added");
    let mut groups: Vec<Uuid> = listed.iter().map(|g| g.group_id).collect();
    groups.sort();
    groups.dedup();
    assert_eq!(groups.len(), listed.len(), "each in a different group");
    assert!(listed.iter().all(|g| g.ends_on.is_none()));
    let rows: i64 = request.tx.query_one("SELECT count(*) FROM students WHERE id = $1", &[&student]).await.unwrap().get(0);
    assert_eq!(rows, 1, "remains one students row");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_event_carries_actor_and_reason_and_a_mistake_is_corrected_by_a_new_row() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let amine = sids::STUDENT_AMINE;
    change(&db, &NoEnrolments, amine, StudentStatus::Withdrawn, today, "سُجّل انسحابه بالخطأ", today).await.unwrap();
    // The correction is a new row (re-enrolling with the reason), never an edit.
    change(&db, &NoEnrolments, amine, StudentStatus::Enrolled, today, "أُدخل بالخطأ", today).await.unwrap();

    let rows = rows_of(&db, amine).await;
    assert_eq!(rows.len(), 3);
    assert_eq!((rows[1].1.as_str(), rows[1].3.as_str()), ("withdrawn", "سُجّل انسحابه بالخطأ"), "the mistaken row is untouched");
    assert_eq!((rows[2].1.as_str(), rows[2].3.as_str()), ("enrolled", "أُدخل بالخطأ"));

    let events = db
        .owner
        .query(
            "SELECT actor_membership_id, reason, changes::text FROM audit_events WHERE action = 'student.status_changed' AND entity_id = $1 ORDER BY occurred_at, id",
            &[&amine],
        )
        .await
        .unwrap();
    assert_eq!(events.len(), 2);
    for e in &events {
        assert_eq!(e.get::<_, Option<Uuid>>(0), Some(DIRECTOR), "the actor");
        assert!(e.get::<_, Option<String>>(1).is_some_and(|r| r.chars().count() >= 3), "the reason");
        assert!(e.get::<_, String>(2).contains("status"), "what changed");
    }
}
