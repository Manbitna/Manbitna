//! Groups, teaching assignments and memberships (feature 003 US3 T050; FR-008 to FR-010, SC-004;
//! research R6, R16), through the repository the web pages and the API call, with the real migrations
//! and the fixture schools (T064: five Sidr groups, two Nour groups).
//!
//! A new teacher assignment may start in the past; a past roster is never rewritten; the capacity is advisory and
//! needs a reason; a transfer is one transaction; withdrawal ends memberships at `max(effective_on,
//! today)`; every create, end, transfer and capacity override leaves an audit event with its reason.

use access_tests::{TestDb, new_id, sqlstate};
use chrono::{Duration, NaiveDate};
use db::groups::{self, EnrolmentRow, Enrolments, GroupChange, NewAssignment, NewEnrolment, NewGroup, Refusal, Transfer, actions};
use domain::ports::EnrolmentPort;
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff_ids;
use seed::students::ids as sids;
use uuid::Uuid;

const DAY: Duration = Duration::days(1);

async fn today_of(request: &db::context::Request<'_>) -> NaiveDate {
    groups::today(request).await.unwrap()
}

fn enrol(group: Uuid, student: Uuid, starts_on: NaiveDate, reason: Option<&str>) -> NewEnrolment {
    NewEnrolment { id: new_id(), group_id: group, student_id: student, starts_on, capacity_override_reason: reason.map(str::to_string) }
}

/// Sidr students (002's fixtures, status `enrolled`) who are in none of the given groups.
async fn free_students(db: &TestDb, not_in: &[Uuid], n: i64) -> Vec<Uuid> {
    db.owner
        .query(
            "SELECT s.id FROM students s WHERE s.school_id = $1 AND s.status = 'enrolled' \
               AND NOT EXISTS (SELECT 1 FROM group_enrolments e WHERE e.student_id = s.id AND e.group_id = ANY ($2)) \
             ORDER BY s.school_number LIMIT $3",
            &[&ids::SIDR, &not_in, &n],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

/// The actions of the request's audit trail, with their reasons.
async fn trail(request: &db::context::Request<'_>) -> Vec<(String, Option<String>)> {
    request
        .tx
        .query("SELECT action, reason FROM audit_events WHERE request_id = $1 ORDER BY action, id", &[&request.request_id])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

fn new_group(programme: Uuid, term: Uuid, label: &str, capacity: Option<i32>) -> NewGroup {
    NewGroup { id: new_id(), programme_id: programme, term_id: Some(term), academic_year_id: None, active_from: None, active_until: None, label: label.into(), capacity }
}

// ---------------------------------------------------------------------------------------------
// The fixtures and the roster

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_fixtures_hold_the_five_sidr_groups_and_the_two_nour_groups_with_the_rosters_the_tasks_name() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let listed = groups::list(&request.tx, &groups::GroupQuery { limit: 100, ..Default::default() }, today).await.unwrap();
    let count = |label: &str| listed.iter().find(|g| g.label == label).unwrap_or_else(|| panic!("group {label}")).student_count;
    assert_eq!(listed.len(), 5, "the director of Sidr sees the five Sidr groups only");
    assert_eq!(
        ["الأولى أ", "الثانية ب", "الثالثة أ", "العربية للمبتدئين", "حلقة القرآن"].map(count),
        [25, 12, 10, 8, 8]
    );
    // سلمى, Amina's daughter, is in the second teacher's group, whose roster is names only.
    let roster = groups::roster(&request.tx, gid::SIDR_SECOND_B, today).await.unwrap();
    assert!(roster.iter().any(|r| r.student_id == sids::STUDENT_SALMA && r.name == "سلمى بوزيد"), "{roster:?}");
    // One teacher each, assigned from today.
    let teachers = groups::teachers_on(&request.tx, &[gid::SIDR_FIRST_A, gid::SIDR_SECOND_B], today).await.unwrap();
    assert_eq!(teachers[&gid::SIDR_FIRST_A][0].staff_id, staff_ids::STAFF_SIDR_AMINA);
    assert_eq!(teachers[&gid::SIDR_SECOND_B][0].staff_id, gid::STAFF_SIDR_HALA);

    let mut nour_app = db.app().await;
    let nour = db.act_as(&mut nour_app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let today = today_of(&nour).await;
    let listed = groups::list(&nour.tx, &groups::GroupQuery { limit: 100, ..Default::default() }, today).await.unwrap();
    assert_eq!(listed.iter().map(|g| (g.label.as_str(), g.student_count)).collect::<Vec<_>>(), [("الفوج الأول", 8), ("الفوج الثاني", 6)]);
    assert!(groups::get(&nour.tx, gid::SIDR_FIRST_A, today).await.unwrap().is_none(), "no group of the other school");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_roster_on_a_date_lists_only_students_whose_status_is_enrolled_and_follows_the_date_asked() {
    let Some(db) = TestDb::start().await else { return };
    let students = free_students(&db, &[], 2).await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let group = new_group(cal::SIDR_FULL_TIME, cal::SIDR_TERM_1, "قائمة الاختبار", None);
    groups::create(&request, today, &group).await.unwrap();
    groups::add(&request, today, &enrol(group.id, students[0], today, None)).await.unwrap();
    groups::add(&request, today, &enrol(group.id, students[1], today + DAY * 10, None)).await.unwrap();
    request.commit().await.unwrap();

    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let ids_on = |on| groups::roster(&request.tx, group.id, on);
    assert_eq!(ids_on(today - DAY).await.unwrap().len(), 0, "before the first start");
    assert_eq!(ids_on(today).await.unwrap().len(), 1);
    assert_eq!(ids_on(today + DAY * 9).await.unwrap().len(), 1);
    assert_eq!(ids_on(today + DAY * 10).await.unwrap().len(), 2, "the second membership starts on its day");
    assert_eq!(groups::get(&request.tx, group.id, today).await.unwrap().unwrap().student_count, 1);
    drop(request);

    // A student who withdrew (002 status) is off the roster although the membership row is still there.
    db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&students[0]]).await.unwrap();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let roster = groups::roster(&request.tx, group.id, today + DAY * 10).await.unwrap();
    assert_eq!(roster.iter().map(|r| r.student_id).collect::<Vec<_>>(), [students[1]]);
    assert_eq!(groups::get(&request.tx, group.id, today).await.unwrap().unwrap().student_count, 0);
}

// ---------------------------------------------------------------------------------------------
// Memberships

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_student_holds_several_memberships_but_never_two_overlapping_ones_in_one_group() {
    let Some(db) = TestDb::start().await else { return };
    let both = [gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_QURAN_CIRCLE];
    let student = free_students(&db, &both, 1).await[0];
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;

    let arabic = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, today, None)).await.unwrap();
    let quran = groups::add(&request, today, &enrol(gid::SIDR_QURAN_CIRCLE, student, today, None)).await.unwrap();
    assert_eq!((arabic.group_label.as_str(), arabic.programme_name.as_str()), ("العربية للمبتدئين", "العربية"));
    assert_eq!(quran.group_label, "حلقة القرآن");
    let history = groups::enrolments_for_student(&request.tx, student).await.unwrap();
    assert!(both.iter().all(|g| history.iter().any(|h| h.group_id == *g)), "one student, two groups at once (FR-010)");
    request.commit().await.unwrap();

    // The same group again over those dates: refused, and nothing is written.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, today + DAY * 3, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::EnrolmentOverlap), "{err:?}");
    drop(request);

    // After an end, the student may rejoin from the day the first membership stopped covering (half-open).
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    groups::end(&request, arabic.id, today, today + DAY * 5, "إجازة").await.unwrap();
    let back = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, today + DAY * 5, None)).await.unwrap();
    assert_eq!(back.starts_on, today + DAY * 5);
    let in_arabic = groups::enrolments_for_student(&request.tx, student).await.unwrap().iter().filter(|h| h.group_id == gid::SIDR_ARABIC_BEGINNERS).count();
    assert_eq!(in_arabic, 2, "the ended membership stays in the history next to the new one");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_eleventh_add_to_a_group_of_ten_is_refused_then_accepted_with_a_stored_reason_and_audited() {
    let Some(db) = TestDb::start().await else { return };
    let student = free_students(&db, &[gid::SIDR_THIRD_A], 2).await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    assert_eq!(groups::roster_count(&request.tx, gid::SIDR_THIRD_A, today).await.unwrap(), 10, "the fixture group is full");

    let add = |reason| enrol(gid::SIDR_THIRD_A, student[0], today, reason);
    let Err(Refusal::CapacityExceeded(c)) = groups::add(&request, today, &add(None)).await else { panic!("capacity_exceeded expected") };
    assert_eq!((c.capacity, c.count), (10, 10));
    // A reason that is too short is refused too (the same call, with a reason that does not fit).
    let err = groups::add(&request, today, &add(Some("ab"))).await.unwrap_err();
    assert!(matches!(err, Refusal::Reason("validation-reason-required")), "{err:?}");
    assert_eq!(groups::roster_count(&request.tx, gid::SIDR_THIRD_A, today).await.unwrap(), 10, "nothing was written");

    let row = groups::add(&request, today, &add(Some("  طلب من الإدارة  "))).await.unwrap();
    assert_eq!(row.capacity_override_reason.as_deref(), Some("طلب من الإدارة"), "stored, trimmed");
    assert_eq!(groups::roster_count(&request.tx, gid::SIDR_THIRD_A, today).await.unwrap(), 11);

    // A group with room drops a reason nobody needed: it is not stored and not audited as an override.
    let roomy = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student[1], today, Some("لا حاجة لها"))).await.unwrap();
    assert_eq!(roomy.capacity_override_reason, None);

    let events = trail(&request).await;
    let overrides: Vec<_> = events.iter().filter(|(a, _)| a == actions::CAPACITY_OVERRIDDEN).collect();
    assert_eq!(overrides.len(), 1, "{events:?}");
    assert_eq!(overrides[0].1.as_deref(), Some("طلب من الإدارة"));
    assert_eq!(events.iter().filter(|(a, _)| a == actions::ENROLMENT_CREATED).count(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_student_who_left_or_graduated_and_an_archived_group_take_no_new_membership() {
    let Some(db) = TestDb::start().await else { return };
    let student = free_students(&db, &[], 2).await;
    db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&student[0]]).await.unwrap();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let err = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student[0], today, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::StudentNotActive), "{err:?}");
    let err = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, new_id(), today, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::UnknownReference("student_id")), "{err:?}");

    let spare = new_group(cal::SIDR_FULL_TIME, cal::SIDR_TERM_1, "مجموعة مؤرشفة", None);
    groups::create(&request, today, &spare).await.unwrap();
    groups::archive(&request, spare.id, today, "انتهت").await.unwrap();
    let err = groups::add(&request, today, &enrol(spare.id, student[1], today, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::GroupArchived), "{err:?}");
    let err = groups::assign(&request, today, &NewAssignment { id: new_id(), group_id: spare.id, staff_id: staff_ids::STAFF_SIDR_HIND, starts_on: today }).await.unwrap_err();
    assert!(matches!(err, Refusal::GroupArchived), "{err:?}");
}

// ---------------------------------------------------------------------------------------------
// Transfer

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_transfer_ends_the_old_row_and_starts_the_new_one_on_the_same_day_and_changes_no_earlier_roster() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let e = today + DAY * 30;
    let salma = sids::STUDENT_SALMA;
    // سلمى is in «الثانية ب» (full-time) and joins the Qur'an circle too: two groups at once.
    let quran = groups::add(&request, today, &enrol(gid::SIDR_QURAN_CIRCLE, salma, today, None)).await.unwrap();
    let before_second: Vec<EnrolmentRow> = groups::enrolments_for_student(&request.tx, salma).await.unwrap();
    let old = before_second.iter().find(|r| r.group_id == gid::SIDR_SECOND_B).unwrap().clone();

    let moved = groups::transfer(
        &request,
        today,
        &Transfer {
            new_id: new_id(),
            student_id: salma,
            from_group_id: gid::SIDR_SECOND_B,
            to_group_id: gid::SIDR_ARABIC_BEGINNERS,
            effective_on: e,
            reason: "مستوى أنسب".into(),
            capacity_override_reason: None,
        },
    )
    .await
    .unwrap();
    assert_eq!((moved.group_id, moved.starts_on, moved.ends_on), (gid::SIDR_ARABIC_BEGINNERS, e, None));
    assert_eq!(moved.transferred_from_id, Some(old.id), "the new row names the one it replaced");
    let old_after = groups::enrolment(&request.tx, old.id).await.unwrap().unwrap();
    assert_eq!((old_after.ends_on, old_after.ended_reason.as_deref()), (Some(e), Some("مستوى أنسب")));

    // Past rosters are unchanged; from E only the new group lists her. The Qur'an circle is untouched.
    let has = |roster: &[groups::RosterEntry]| roster.iter().any(|r| r.student_id == salma);
    for on in [today, today + DAY * 29] {
        assert!(has(&groups::roster(&request.tx, gid::SIDR_SECOND_B, on).await.unwrap()), "old group on {on}");
        assert!(!has(&groups::roster(&request.tx, gid::SIDR_ARABIC_BEGINNERS, on).await.unwrap()), "new group on {on}");
    }
    assert!(!has(&groups::roster(&request.tx, gid::SIDR_SECOND_B, e).await.unwrap()), "the day E belongs to the new group");
    assert!(has(&groups::roster(&request.tx, gid::SIDR_ARABIC_BEGINNERS, e).await.unwrap()));
    assert!(has(&groups::roster(&request.tx, gid::SIDR_QURAN_CIRCLE, e).await.unwrap()), "her other group is unchanged");
    assert_eq!(groups::enrolment(&request.tx, quran.id).await.unwrap().unwrap().ends_on, None);

    let events = trail(&request).await;
    let transferred: Vec<_> = events.iter().filter(|(a, _)| a == actions::ENROLMENT_TRANSFERRED).collect();
    assert_eq!(transferred.len(), 1, "{events:?}");
    assert_eq!(transferred[0].1.as_deref(), Some("مستوى أنسب"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_transfer_leaves_the_old_membership_open() {
    let Some(db) = TestDb::start().await else { return };
    let student = free_students(&db, &[gid::SIDR_THIRD_A, gid::SIDR_ARABIC_BEGINNERS], 1).await[0];
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let old = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, today, None)).await.unwrap();
    let transfer = |from, to, on, reason| Transfer {
        new_id: new_id(),
        student_id: student,
        from_group_id: from,
        to_group_id: to,
        effective_on: on,
        reason: "سبب النقل".into(),
        capacity_override_reason: reason,
    };

    // The target is full and no reason came: refused, the old row is not ended.
    let err = groups::transfer(&request, today, &transfer(gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_THIRD_A, today + DAY * 7, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::CapacityExceeded(_)), "{err:?}");
    assert_eq!(groups::enrolment(&request.tx, old.id).await.unwrap().unwrap().ends_on, None);
    // The same group, a group the student is not in, and a past date.
    let err = groups::transfer(&request, today, &transfer(gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_ARABIC_BEGINNERS, today, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::SameGroup), "{err:?}");
    let err = groups::transfer(&request, today, &transfer(gid::SIDR_QURAN_CIRCLE, gid::SIDR_THIRD_A, today, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::NotInGroup), "{err:?}");
    let err = groups::transfer(&request, today, &transfer(gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_QURAN_CIRCLE, today - DAY, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "{err:?}");
    // With a reason the over-capacity transfer goes through, and the override is audited.
    let row = groups::transfer(&request, today, &transfer(gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_THIRD_A, today + DAY * 7, Some("استثناء الإدارة".into()))).await.unwrap();
    assert_eq!(row.capacity_override_reason.as_deref(), Some("استثناء الإدارة"));
    let events = trail(&request).await;
    assert!(events.iter().any(|(a, r)| a == actions::CAPACITY_OVERRIDDEN && r.as_deref() == Some("استثناء الإدارة")), "{events:?}");
}

// ---------------------------------------------------------------------------------------------
// Effective dates (V7)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_past_teacher_start_is_allowed_but_enrolment_changes_and_assignment_ends_are_refused() {
    let Some(db) = TestDb::start().await else { return };
    let student = free_students(&db, &[gid::SIDR_ARABIC_BEGINNERS], 1).await[0];
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let yesterday = today - DAY;

    let err = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, yesterday, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "add: {err:?}");
    let assignment = NewAssignment { id: new_id(), group_id: gid::SIDR_ARABIC_BEGINNERS, staff_id: staff_ids::STAFF_SIDR_HIND, starts_on: yesterday };
    let members = groups::enrolments_of_group(&request.tx, gid::SIDR_ARABIC_BEGINNERS, false, today).await.unwrap();
    let one = members.first().unwrap();
    let err = groups::end(&request, one.id, today, yesterday, "سبب").await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "end: {err:?}");
    let teacher = groups::assignments_of_group(&request.tx, gid::SIDR_ARABIC_BEGINNERS).await.unwrap();
    let err = groups::end_assignment(&request, teacher[0].id, today, yesterday, "سبب").await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "end assignment: {err:?}");
    let err = groups::transfer(
        &request,
        today,
        &Transfer { new_id: new_id(), student_id: one.student_id, from_group_id: gid::SIDR_ARABIC_BEGINNERS, to_group_id: gid::SIDR_QURAN_CIRCLE, effective_on: yesterday, reason: "سبب".into(), capacity_override_reason: None },
    )
    .await
    .unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "transfer: {err:?}");

    // Nothing changed from the refusals, and today itself is allowed.
    assert_eq!(groups::enrolments_of_group(&request.tx, gid::SIDR_ARABIC_BEGINNERS, true, today).await.unwrap().len(), 8);
    assert_eq!(groups::enrolment(&request.tx, one.id).await.unwrap().unwrap().ends_on, None);
    groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, today, None)).await.unwrap();

    let saved = groups::assign(&request, today, &assignment).await.unwrap();
    assert_eq!(saved.starts_on, yesterday);
    let reaches = |day| db::relationships::teacher::reaches_group(&request.tx, staff_ids::PERSON_SIDR_HIND, assignment.group_id, day);
    assert!(!reaches(yesterday - DAY).await);
    assert!(reaches(yesterday).await);
    assert!(trail(&request).await.iter().any(|(action, _)| action == actions::ASSIGNMENT_CREATED));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_end_can_come_earlier_never_later_and_never_before_the_record_starts() {
    let Some(db) = TestDb::start().await else { return };
    let student = free_students(&db, &[gid::SIDR_ARABIC_BEGINNERS], 1).await[0];
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let future = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, today + DAY * 10, None)).await.unwrap();

    let err = groups::end(&request, future.id, today, today + DAY * 5, "سبب").await.unwrap_err();
    assert!(matches!(err, Refusal::EndBeforeStart), "{err:?}");
    let ended = groups::end(&request, future.id, today, today + DAY * 20, "سبب أول").await.unwrap();
    assert_eq!(ended.ends_on, Some(today + DAY * 20));
    let err = groups::end(&request, future.id, today, today + DAY * 25, "سبب ثان").await.unwrap_err();
    assert!(matches!(err, Refusal::EndLaterThanCurrent), "{err:?}");
    let earlier = groups::end(&request, future.id, today, today + DAY * 12, "سبب ثالث").await.unwrap();
    assert_eq!((earlier.ends_on, earlier.ended_reason.as_deref()), (Some(today + DAY * 12), Some("سبب ثالث")));
    // Ended on its own start day: an empty period kept for history, which covers no day.
    let empty = groups::end(&request, future.id, today, today + DAY * 10, "إلغاء قبل البدء").await.unwrap();
    assert_eq!(empty.ends_on, Some(empty.starts_on));
    assert!(!empty.covers(today + DAY * 10));
    let events = trail(&request).await;
    assert_eq!(events.iter().filter(|(a, r)| a == actions::ENROLMENT_ENDED && r.is_some()).count(), 3, "{events:?}");
}

// ---------------------------------------------------------------------------------------------
// Withdrawal (002 calls the port)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withdrawal_ends_every_open_membership_at_the_later_of_its_date_and_today_and_a_future_one_at_its_own_start() {
    let Some(db) = TestDb::start().await else { return };
    let student = free_students(&db, &[gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_QURAN_CIRCLE, gid::SIDR_THIRD_A], 1).await[0];
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let open = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, student, today, None)).await.unwrap();
    let future = groups::add(&request, today, &enrol(gid::SIDR_QURAN_CIRCLE, student, today + DAY * 10, None)).await.unwrap();
    let earlier = groups::add(&request, today, &enrol(gid::SIDR_THIRD_A, student, today, Some("سبب"))).await.unwrap();
    groups::end(&request, earlier.id, today, today, "انتهت مبكرًا").await.unwrap();

    // A withdrawal dated twenty days ago: memberships end today, not twenty days ago.
    let port = Enrolments::new(&request);
    let listed = port.list_for_student(student).await.unwrap();
    assert!([open.id, future.id, earlier.id].iter().all(|id| listed.iter().any(|l| l.id == *id)), "the port lists the history");
    assert!(listed.iter().any(|l| l.group_label == "العربية للمبتدئين" && l.programme_name == "العربية"));
    port.end_enrolments_for_student(student, today - DAY * 20, "انسحاب").await.unwrap();
    let get = |id| groups::enrolment(&request.tx, id);
    let open_after = get(open.id).await.unwrap().unwrap();
    assert_eq!((open_after.ends_on, open_after.ended_reason.as_deref()), (Some(today), Some("انسحاب")));
    assert!(groups::roster(&request.tx, gid::SIDR_ARABIC_BEGINNERS, today).await.unwrap().iter().all(|r| r.student_id != student), "off today's roster: ends_on is the first day not covered");
    let future_after = get(future.id).await.unwrap().unwrap();
    assert_eq!(future_after.ends_on, Some(future.starts_on), "ended at its own start: an empty period");
    assert_eq!(get(earlier.id).await.unwrap().unwrap().ended_reason.as_deref(), Some("انتهت مبكرًا"), "a membership that ended earlier is left alone");
    let events = trail(&request).await;
    let ended: Vec<_> = events.iter().filter(|(a, r)| a == actions::ENROLMENT_ENDED && r.as_deref() == Some("انسحاب")).collect();
    let history = groups::enrolments_for_student(&request.tx, student).await.unwrap();
    assert!(history.iter().all(|h| h.ends_on.is_some()), "no membership of the student is left open: {history:?}");
    let by_withdrawal = history.iter().filter(|h| h.ended_reason.as_deref() == Some("انسحاب")).count();
    assert!(by_withdrawal >= 2, "{history:?}");
    assert_eq!(ended.len(), by_withdrawal, "one audit event per membership ended, with the reason: {events:?}");
    request.commit().await.unwrap();

    // A withdrawal dated in the future ends memberships on that day.
    let other = free_students(&db, &[gid::SIDR_ARABIC_BEGINNERS], 1).await[0];
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let row = groups::add(&request, today, &enrol(gid::SIDR_ARABIC_BEGINNERS, other, today, None)).await.unwrap();
    Enrolments::new(&request).end_enrolments_for_student(other, today + DAY * 6, "انسحاب لاحق").await.unwrap();
    assert_eq!(groups::enrolment(&request.tx, row.id).await.unwrap().unwrap().ends_on, Some(today + DAY * 6));
}

// ---------------------------------------------------------------------------------------------
// Groups: structure, archive

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_is_created_changed_and_archived_with_the_rules_of_its_programme_and_term() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;

    let group = new_group(cal::SIDR_ARABIC, cal::SIDR_TERM_1, "الأولى مساءً", Some(12));
    let row = groups::create(&request, today, &group).await.unwrap();
    assert_eq!((row.programme_name.as_str(), row.term_label.as_deref(), row.capacity, row.student_count), ("العربية", Some("الفصل الأول"), Some(12), 0));
    let renamed = groups::update(&request, group.id, today, &GroupChange { label: Some("الأولى صباحًا".into()), capacity: Some(None) }).await.unwrap();
    assert_eq!((renamed.label.as_str(), renamed.capacity), ("الأولى صباحًا", None));
    let unchanged = groups::update(&request, group.id, today, &GroupChange::default()).await.unwrap();
    assert_eq!(unchanged, renamed, "nothing changes, nothing is written");

    let events = trail(&request).await;
    assert_eq!(events.iter().filter(|(a, _)| a == actions::GROUP_CREATED).count(), 1);
    assert_eq!(events.iter().filter(|(a, _)| a == actions::GROUP_UPDATED).count(), 1, "{events:?}");
    request.commit().await.unwrap();

    // A duplicate label in the same term and programme is refused; another programme is fine.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    groups::create(&request, today, &new_group(cal::SIDR_QURAN, cal::SIDR_TERM_1, "الأولى صباحًا", None)).await.unwrap();
    let err = groups::create(&request, today, &new_group(cal::SIDR_ARABIC, cal::SIDR_TERM_1, "الأولى صباحًا", None)).await.unwrap_err();
    assert!(matches!(err, Refusal::DuplicateLabel), "{err:?}");
    drop(request);

    // A disabled programme takes no new groups; an unknown one is a reference error.
    db.owner.execute("UPDATE programmes SET enabled = false WHERE id = $1", &[&cal::SIDR_QURAN]).await.unwrap();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = groups::create(&request, today, &new_group(cal::SIDR_QURAN, cal::SIDR_TERM_1, "حلقة جديدة", None)).await.unwrap_err();
    assert!(matches!(err, Refusal::ProgrammeDisabled), "{err:?}");
    drop(request);
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = groups::create(&request, today, &new_group(new_id(), cal::SIDR_TERM_1, "بلا برنامج", None)).await.unwrap_err();
    assert!(matches!(err, Refusal::UnknownReference("programme_id")), "{err:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_programme_and_the_term_of_a_group_never_change_for_any_role() {
    let Some(db) = TestDb::start().await else { return };
    // The owner: the trigger refuses.
    let err = db.owner.execute("UPDATE groups SET term_id = $2 WHERE id = $1", &[&gid::SIDR_FIRST_A, &cal::SIDR_TERM_2]).await.unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{err}");
    let err = db.owner.execute("UPDATE groups SET programme_id = $2 WHERE id = $1", &[&gid::SIDR_FIRST_A, &cal::SIDR_ARABIC]).await.unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{err}");
    // The application role: it has no privilege on those columns at all.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = request.tx.execute("UPDATE groups SET term_id = $2 WHERE id = $1", &[&gid::SIDR_FIRST_A, &cal::SIDR_TERM_2]).await.unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_with_no_sessions_can_be_archived_and_one_with_sessions_from_today_is_refused_as_in_use() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;

    let plain = new_group(cal::SIDR_FULL_TIME, cal::SIDR_TERM_1, "مجموعة بلا حصص", None);
    groups::create(&request, today, &plain).await.unwrap();
    let archived = groups::archive(&request, plain.id, today, "لم تعد مطلوبة").await.unwrap();
    assert!(archived.archived);
    // Archiving again changes nothing and is not audited twice.
    groups::archive(&request, plain.id, today, "مرة ثانية").await.unwrap();
    let events = trail(&request).await;
    let archive_events: Vec<_> = events.iter().filter(|(a, _)| a == actions::GROUP_ARCHIVED).collect();
    assert_eq!(archive_events.len(), 1);
    assert_eq!(archive_events[0].1.as_deref(), Some("لم تعد مطلوبة"));
    // An archived group is not listed unless asked, and its label is free again.
    let listed = groups::list(&request.tx, &groups::GroupQuery { limit: 100, ..Default::default() }, today).await.unwrap();
    assert!(listed.iter().all(|g| g.id != plain.id));
    request.commit().await.unwrap();

    // The repository reads `sessions`: a session on or after today that is not withdrawn keeps the group.
    let busy = new_group(cal::SIDR_FULL_TIME, cal::SIDR_TERM_1, "مجموعة لها حصص", None);
    let session = new_id();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    groups::create(&request, today, &busy).await.unwrap();
    request.commit().await.unwrap();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, source) \
             VALUES ($1, $2, $3, current_date + 3, '08:00', '09:00', 'one_off')",
            &[&session, &ids::SIDR, &busy.id],
        )
        .await
        .unwrap();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(groups::sessions_in_use(&request.tx, busy.id, today).await.unwrap(), 1);
    let err = groups::archive(&request, busy.id, today, "محاولة").await.unwrap_err();
    assert!(matches!(err, Refusal::GroupInUse), "{err:?}");
    drop(request);
    db.owner.execute("UPDATE sessions SET status = 'withdrawn' WHERE id = $1", &[&session]).await.unwrap();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(groups::archive(&request, busy.id, today, "حُذفت حصصها").await.unwrap().archived, "withdrawn sessions do not keep a group");
}

// ---------------------------------------------------------------------------------------------
// Teaching assignments

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn several_teachers_may_share_a_group_an_assignment_needs_an_active_stint_and_never_overlaps_itself() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let assign = |staff, starts_on| NewAssignment { id: new_id(), group_id: gid::SIDR_FIRST_A, staff_id: staff, starts_on };

    // Hind joins Amina's group: two teachers on one group.
    let hind = groups::assign(&request, today, &assign(staff_ids::STAFF_SIDR_HIND, today + DAY)).await.unwrap();
    assert_eq!((hind.group_label.as_str(), hind.staff_name.as_str(), hind.ends_on), ("الأولى أ", "هند الراشدي", None));
    let on = |d| groups::teachers_on(&request.tx, &[gid::SIDR_FIRST_A], d);
    assert_eq!(on(today).await.unwrap()[&gid::SIDR_FIRST_A].len(), 1, "Hind starts tomorrow");
    assert_eq!(on(today + DAY).await.unwrap()[&gid::SIDR_FIRST_A].len(), 2);
    let ended = groups::end_assignment(&request, hind.id, today, today + DAY * 4, "تغيير التوزيع").await.unwrap();
    assert_eq!((ended.ends_on, ended.ended_reason.as_deref()), (Some(today + DAY * 4), Some("تغيير التوزيع")));
    assert_eq!(on(today + DAY * 4).await.unwrap()[&gid::SIDR_FIRST_A].len(), 1, "the end day is not covered");
    let events = trail(&request).await;
    assert!(events.iter().any(|(a, r)| a == actions::ASSIGNMENT_ENDED && r.as_deref() == Some("تغيير التوزيع")), "{events:?}");
    assert!(events.iter().any(|(a, _)| a == actions::ASSIGNMENT_CREATED));
    request.commit().await.unwrap();

    // Amina is already on this group: a second overlapping assignment is refused.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = groups::assign(&request, today, &assign(staff_ids::STAFF_SIDR_AMINA, today + DAY * 2)).await.unwrap_err();
    assert!(matches!(err, Refusal::AssignmentOverlap), "{err:?}");
    drop(request);

    // Nadia leaves in 35 days: she cannot be assigned from a day her stint no longer covers.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = groups::assign(&request, today, &assign(staff_ids::STAFF_SIDR_NADIA, today + DAY * 40)).await.unwrap_err();
    assert!(matches!(err, Refusal::TeacherInactive), "{err:?}");
    drop(request);

    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // At the end of Nadia's stint, a late entry cannot create a new open assignment for her.
    let err = groups::assign(&request, today + DAY * 35, &assign(staff_ids::STAFF_SIDR_NADIA, today)).await.unwrap_err();
    assert!(matches!(err, Refusal::TeacherInactive), "{err:?}");

    let err = groups::assign(&request, today, &assign(new_id(), today)).await.unwrap_err();
    assert!(matches!(err, Refusal::UnknownReference("staff_id")), "{err:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_of_another_school_is_reachable_through_the_repository() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let today = today_of(&request).await;
    // A Nour director naming a Sidr group, student or teacher finds nothing.
    assert!(groups::get(&request.tx, gid::SIDR_FIRST_A, today).await.unwrap().is_none());
    assert!(groups::roster(&request.tx, gid::SIDR_FIRST_A, today).await.unwrap().is_empty());
    let err = groups::add(&request, today, &enrol(gid::SIDR_FIRST_A, sids::STUDENT_SALMA, today, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::NotFound), "{err:?}");
    let err = groups::assign(&request, today, &NewAssignment { id: new_id(), group_id: gid::NOUR_FIRST, staff_id: staff_ids::STAFF_SIDR_AMINA, starts_on: today - DAY }).await.unwrap_err();
    assert!(matches!(err, Refusal::UnknownReference(_)), "{err:?}");
}

/// 003 FR-010a: several pupils in one action, all or nothing over the capacity, nobody twice.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn several_students_join_in_one_action_and_the_reason_is_stored_only_for_those_over_the_capacity() {
    let Some(db) = TestDb::start().await else { return };
    let students = free_students(&db, &[], 4).await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today_of(&request).await;
    let group = new_group(cal::SIDR_FULL_TIME, cal::SIDR_TERM_1, "إضافة جماعية", Some(3));
    groups::create(&request, today, &group).await.unwrap();
    let rows = |list: &[Uuid]| list.iter().map(|s| (new_id(), *s)).collect::<Vec<_>>();

    // Two at once, one of them named twice.
    let placed = groups::add_many(&request, today, group.id, &rows(&[students[0], students[1], students[0]]), today, None).await.unwrap();
    assert_eq!(placed.added, [students[0], students[1]]);
    // One place left for two: refused as a whole, with the counts, and nothing written.
    let full = groups::add_many(&request, today, group.id, &rows(&students[1..]), today, None).await;
    let Err(Refusal::CapacityExceeded(c)) = full else { panic!("{full:?}") };
    assert_eq!((c.capacity, c.count), (3, 2));
    assert_eq!(groups::roster_count(&request.tx, group.id, today).await.unwrap(), 2);
    // With a reason both join; it is kept for the one over the capacity only. Who was there is counted.
    let placed = groups::add_many(&request, today, group.id, &rows(&students[1..]), today, Some("مكان إضافي")).await.unwrap();
    assert_eq!((placed.added.as_slice(), placed.already.as_slice()), (&students[2..], &students[1..2]));
    let reasons: Vec<Option<String>> = groups::enrolments_of_group(&request.tx, group.id, false, today).await.unwrap().iter().map(|e| e.capacity_override_reason.clone()).collect();
    assert_eq!(reasons.iter().flatten().collect::<Vec<_>>(), ["مكان إضافي"]);
    let trail = trail(&request).await;
    assert_eq!(trail.iter().filter(|(a, _)| a == actions::ENROLMENT_CREATED).count(), 4);
    assert_eq!(trail.iter().filter(|(a, r)| a == actions::CAPACITY_OVERRIDDEN && r.as_deref() == Some("مكان إضافي")).count(), 1);

    // A past date, a pupil who left and an archived group refuse the whole action.
    let past = groups::add_many(&request, today, group.id, &rows(&students[..1]), today - DAY, None).await;
    assert!(matches!(past, Err(Refusal::EffectiveDateInPast)), "{past:?}");
    let left = groups::add_many(&request, today, gid::SIDR_QURAN_CIRCLE, &rows(&[students[0], sids::STUDENT_HUDA]), today, Some("سبب كافٍ")).await;
    assert!(matches!(left, Err(Refusal::StudentNotActive)), "{left:?}");
    groups::archive(&request, group.id, today, "انتهت").await.unwrap();
    let archived = groups::add_many(&request, today, group.id, &rows(&students[..1]), today, None).await;
    assert!(matches!(archived, Err(Refusal::GroupArchived)), "{archived:?}");

    // Neither another school's group nor another school's pupil.
    let theirs = groups::add_many(&request, today, gid::NOUR_FIRST, &rows(&students[..1]), today, None).await;
    assert!(matches!(theirs, Err(Refusal::NotFound)), "{theirs:?}");
    let pupil = groups::add_many(&request, today, gid::SIDR_QURAN_CIRCLE, &rows(&[sids::STUDENT_NOUR_FIRST]), today, None).await;
    assert!(matches!(pupil, Err(Refusal::UnknownReference("student_ids"))), "{pupil:?}");
}
