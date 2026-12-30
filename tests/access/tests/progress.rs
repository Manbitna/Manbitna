//! Feature 029, slice 1: recitations and repetitions. Who reads and records (FR-020 to FR-022, SC-009),
//! school isolation (FR-023), append-only history and its audit trail (FR-024, FR-025), and the same
//! records read by every role (SC-006).

use std::sync::atomic::Ordering;

use crate::attendance_budget::WireCounter;
use access_tests::{TestDb, attendance, new_id, sqlstate};
use db::context::Request;
use db::progress::{self, Refusal};
use db::relationships::Family;
use domain::progress::{Goals, Kind, Lesson, PeriodKind, Preference, Unit, page};
use domain::{Action, Actor, Member, RelationshipProvider, Resource};
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::students::ids as sids;
use uuid::Uuid;

async fn may(request: &Request<'_>, action: Action, student: Uuid) -> bool {
    let a = &request.actor;
    let actor = Actor::Member(Member { school_id: a.school_id, membership_id: a.membership_id, person_id: a.person_id, role: a.role, grants: a.permissions.clone() });
    let resource = Resource::Student { school_id: a.school_id, student_id: student };
    domain::can_with(&actor, action, &resource, &Family::new(&request.tx), a.school.today).await.is_allowed()
}

fn lesson(request: &Request<'_>, page_number: u32) -> Lesson {
    Lesson { passage: page(page_number).unwrap(), taught_on: request.actor.school.today, kind: Kind::New, mark: Some(19), errors: 1, prompts: 0, target: 10 }
}

/// Salma is in «الثانية ب», the second teacher's group, and Amina's daughter.
const PUPIL: Uuid = sids::STUDENT_SALMA;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_right_people_read_and_record_a_pupils_progress() {
    let Some(db) = TestDb::start().await else { return };
    // (membership, reads, records)
    let cases = [
        ("assigned teacher", sids::MEMBERSHIP_SIDR_TEACHER2, true, true),
        ("director", ids::MEMBERSHIP_SIDR_DIRECTOR, true, false),
        ("administrator", ids::MEMBERSHIP_SIDR_YUSUF, true, false),
        ("guardian of the pupil", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, true, false),
        ("teacher of other groups", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, false, false),
        ("unrelated guardian", sids::MEMBERSHIP_SIDR_FATIMA, false, false),
        ("teacher of another school", ids::MEMBERSHIP_NOUR_YUSUF, false, false),
        ("director of another school", ids::MEMBERSHIP_NOUR_DIRECTOR, false, false),
    ];
    for (who, membership, reads, records) in cases {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        // Another school's director passes the policy for "a student of my school": the database holds
        // nothing of Sidr for them, which the isolation test below checks.
        if who != "director of another school" {
            assert_eq!(may(&request, Action::ViewProgress, PUPIL).await, reads, "{who} reads");
        }
        assert_eq!(may(&request, Action::RecordProgress, PUPIL).await, records, "{who} records");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_former_teacher_and_a_substitute_get_nothing() {
    let Some(db) = attendance::start().await else { return };
    let (sidr, _) = attendance::seed_both_schools(&db.owner).await;

    // Khaled covers a session of the group and teaches none of this pupil's groups.
    let pupil: Uuid = db
        .owner
        .query_one(
            "SELECT e.student_id FROM group_enrolments e WHERE e.group_id = $1 AND NOT EXISTS ( \
                 SELECT FROM group_enrolments o JOIN teaching_assignments a ON a.school_id = o.school_id AND a.group_id = o.group_id \
                  WHERE o.student_id = e.student_id AND a.staff_id = $2) LIMIT 1",
            &[&sidr.rows.group, &sidr.substitute],
        )
        .await
        .unwrap()
        .get(0);
    let mut app = db.app().await;
    let substitute = db.act_as(&mut app, seed::attendance::ids::MEMBERSHIP_SIDR_KHALED).await;
    let today = substitute.actor.school.today;
    assert!(
        Family::new(&substitute.tx).teacher_reaches_group(substitute.actor.person_id, sidr.rows.group, today).await,
        "the fixture does give him cover reach, or this proves nothing"
    );
    assert!(!may(&substitute, Action::ViewProgress, pupil).await);
    assert!(!may(&substitute, Action::RecordProgress, pupil).await);
    let sub = &substitute.actor;
    let actor = Actor::Member(Member { school_id: sub.school_id, membership_id: sub.membership_id, person_id: sub.person_id, role: sub.role, grants: sub.permissions.clone() });
    let roster = Resource::Group { school_id: sub.school_id, group_id: sidr.rows.group };
    for action in [Action::ViewProgress, Action::RecordProgress] {
        assert!(!domain::can_with(&actor, action, &roster, &Family::new(&substitute.tx), today).await.is_allowed(), "cover gives no roster and no sheet: {action:?}");
    }
    drop(substitute);

    let mut app = db.app().await;
    let director = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let assignment = db::groups::assignments_of_group(&director.tx, gid::SIDR_SECOND_B).await.unwrap().remove(0);
    db::groups::end_assignment(&director, assignment.id, today, today, "إعادة التوزيع").await.unwrap();
    director.commit().await.unwrap();
    let mut app = db.app().await;
    let former = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    assert!(!may(&former, Action::ViewProgress, PUPIL).await, "the assignment ended today");
    assert!(!may(&former, Action::RecordProgress, PUPIL).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn corrections_and_voids_add_rows_and_are_audited_and_nothing_is_updated() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let today = teacher.actor.school.today;
    let (kept, dropped) = (new_id(), new_id());
    progress::record(&teacher, kept, PUPIL, &lesson(&teacher, 562)).await.unwrap();
    progress::record(&teacher, dropped, PUPIL, &lesson(&teacher, 563)).await.unwrap();

    // Never beyond the target; taking back needs a reason and never goes below zero.
    progress::practise(&teacher, new_id(), PUPIL, kept, 5, today, None).await.unwrap();
    for (count, reason) in [(6, None), (-1, None), (-6, Some("خطأ في العدّ"))] {
        let refused = progress::practise(&teacher, new_id(), PUPIL, kept, count, today, reason).await;
        assert!(matches!(refused, Err(Refusal::OutOfTarget)), "{count}: {refused:?}");
    }
    progress::practise(&teacher, new_id(), PUPIL, kept, -2, today, Some("خطأ في العدّ")).await.unwrap();

    let corrected = Lesson { mark: Some(12), ..lesson(&teacher, 562) };
    progress::correct(&teacher, new_id(), PUPIL, kept, &corrected, "خطأ في العلامة").await.unwrap();
    progress::void(&teacher, new_id(), PUPIL, dropped, "سُجّل مرّتين").await.unwrap();
    assert!(matches!(progress::void(&teacher, new_id(), PUPIL, dropped, "مرّة أخرى").await, Err(Refusal::NotFound)));
    // A lesson is reached through its own pupil only.
    assert!(matches!(progress::void(&teacher, new_id(), sids::STUDENT_AMINE, kept, "خطأ").await, Err(Refusal::NotFound)));
    teacher.commit().await.unwrap();

    // Every reading role gets the same records (SC-006).
    for membership in [sids::MEMBERSHIP_SIDR_TEACHER2, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::MEMBERSHIP_SIDR_DIRECTOR] {
        let mut app = db.app().await;
        let reader = db.act_as(&mut app, membership).await;
        let entries = progress::lessons(&reader.tx, PUPIL).await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!((entries[0].root_id, entries[0].done, entries[0].corrected), (kept, 3, true));
        assert_eq!(entries[0].lesson, corrected);
    }

    let rows: i64 = db.owner.query_one("SELECT count(*) FROM progress_lessons", &[]).await.unwrap().get(0);
    assert_eq!(rows, 4, "two lessons, one correction, one void: the earlier rows stay");
    let trail: Vec<(String, Option<String>)> = db
        .owner
        .query("SELECT action, reason FROM audit_events WHERE entity_type = 'progress_lesson' ORDER BY action", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let actions: Vec<&str> = trail.iter().map(|(a, _)| a.as_str()).collect();
    assert_eq!(actions, ["progress_lesson.corrected", "progress_lesson.voided", "progress_practice.reversed"]);
    assert!(trail.iter().all(|(_, reason)| reason.is_some()));

    for statement in [
        "UPDATE progress_lessons SET mark = 20",
        "DELETE FROM progress_lessons",
        "UPDATE progress_practice SET count = 9",
        "DELETE FROM progress_practice",
    ] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
        let error = request.tx.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "{statement}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_recited_on_a_day_the_pupil_missed() {
    let Some(db) = attendance::start().await else { return };
    let (sidr, _) = attendance::seed_both_schools(&db.owner).await;
    // Yesterday's mark, corrected to absent.
    db.owner
        .execute(
            "INSERT INTO attendance_corrections (id, school_id, mark_id, register_id, student_id, seq, from_mark, to_mark, reason, corrected_by, marked_at, batch_id, op_id) \
             VALUES ($1, $2, $3, $4, $5, 2, 'late', 'absent', 'تصحيح', $6, now(), $7, $8)",
            &[&new_id(), &ids::SIDR, &sidr.mark, &sidr.register, &sidr.rows.student, &sidr.rows.created_by, &sidr.batch, &new_id()],
        )
        .await
        .unwrap();
    let mut app = db.app().await;
    let director = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = director.actor.school.today;
    let missed: chrono::NaiveDate = db.owner.query_one("SELECT register_date FROM registers WHERE id = $1", &[&sidr.register]).await.unwrap().get(0);
    // The policy is the caller's: the data layer is what refuses the day.
    assert_eq!(progress::absence_days(&director.tx, sidr.rows.student, missed, today).await.unwrap(), (0, 1), "one released, unexcused day");
    let on_that_day = Lesson { taught_on: missed, ..lesson(&director, 1) };
    let refused = progress::record(&director, new_id(), sidr.rows.student, &on_that_day).await;
    assert!(matches!(refused, Err(Refusal::Absent)), "{refused:?}");
    progress::record(&director, new_id(), sidr.rows.student, &Lesson { taught_on: today, ..lesson(&director, 1) }).await.unwrap();
    // FR-033: the sheet shows absent exactly the days the write refuses, released to families or not.
    let absent = |on| progress::absent_on(&director.tx, std::slice::from_ref(&sidr.rows.student), on);
    assert!(absent(missed).await.unwrap().contains(&sidr.rows.student));
    assert!(absent(today).await.unwrap().is_empty());
}

/// FR-035: the client's id makes every write repeatable. The same content answers as before and adds nothing,
/// whatever happened to the lesson since; anything else under that id is refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_repeated_client_id_adds_nothing_and_another_content_is_refused() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let today = teacher.actor.school.today;
    let (id, correction, void, practice) = (new_id(), new_id(), new_id(), new_id());
    let first = lesson(&teacher, 562);
    let corrected = Lesson { mark: Some(12), ..first.clone() };
    let reused = |r: Result<bool, Refusal>| assert!(matches!(r, Err(Refusal::Reused)), "{r:?}");

    assert!(progress::record(&teacher, id, PUPIL, &first).await.unwrap());
    assert!(!progress::record(&teacher, id, PUPIL, &first).await.unwrap());
    reused(progress::record(&teacher, id, PUPIL, &corrected).await);
    reused(progress::record(&teacher, id, sids::STUDENT_AMINE, &first).await);

    // Ten of ten: the repeat is not refused at the target.
    assert!(progress::practise(&teacher, practice, PUPIL, id, 10, today, None).await.unwrap());
    assert!(!progress::practise(&teacher, practice, PUPIL, id, 10, today, None).await.unwrap());
    reused(progress::practise(&teacher, practice, PUPIL, id, 9, today, None).await);

    assert!(progress::correct(&teacher, correction, PUPIL, id, &corrected, "خطأ في العلامة").await.unwrap());
    assert!(!progress::correct(&teacher, correction, PUPIL, id, &corrected, "خطأ في العلامة").await.unwrap());
    reused(progress::correct(&teacher, correction, PUPIL, id, &corrected, "سبب آخر").await);
    reused(progress::record(&teacher, correction, PUPIL, &corrected).await);

    assert!(progress::void(&teacher, void, PUPIL, id, "سُجّل خطأً").await.unwrap());
    assert!(!progress::void(&teacher, void, PUPIL, id, "سُجّل خطأً").await.unwrap());
    reused(progress::void(&teacher, void, PUPIL, id, "سبب آخر").await);
    // Late repeats of what came before the void.
    assert!(!progress::record(&teacher, id, PUPIL, &first).await.unwrap());
    assert!(!progress::correct(&teacher, correction, PUPIL, id, &corrected, "خطأ في العلامة").await.unwrap());
    assert!(!progress::practise(&teacher, practice, PUPIL, id, 10, today, None).await.unwrap());
    teacher.commit().await.unwrap();

    let count = async |sql: &str| -> i64 { db.owner.query_one(sql, &[]).await.unwrap().get(0) };
    assert_eq!(count("SELECT count(*) FROM progress_lessons").await, 3);
    assert_eq!(count("SELECT count(*) FROM progress_practice").await, 1);
    assert_eq!(count("SELECT count(*) FROM audit_events WHERE action LIKE 'progress_lesson.%'").await, 2);

    // Two sends at once: the second waits for the first and finds it.
    let (mut one, mut two) = (db.app().await, db.app().await);
    let (one, two) = (db.act_as(&mut one, sids::MEMBERSHIP_SIDR_TEACHER2).await, db.act_as(&mut two, sids::MEMBERSHIP_SIDR_TEACHER2).await);
    let twice = new_id();
    assert!(progress::record(&one, twice, PUPIL, &first).await.unwrap());
    let (second, ()) = tokio::join!(progress::record(&two, twice, PUPIL, &first), async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        one.commit().await.unwrap();
    });
    assert!(!second.unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_school_sees_and_writes_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let root = new_id();
    progress::record(&teacher, root, PUPIL, &lesson(&teacher, 562)).await.unwrap();
    progress::practise(&teacher, new_id(), PUPIL, root, 1, teacher.actor.school.today, None).await.unwrap();
    teacher.commit().await.unwrap();

    let mut app = db.app().await;
    let nour = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(progress::lessons(&nour.tx, PUPIL).await.unwrap().is_empty());
    let count: i64 = nour.tx.query_one("SELECT count(*) FROM progress_practice", &[]).await.unwrap().get(0);
    assert_eq!(count, 0);
    assert!(progress::record(&nour, new_id(), PUPIL, &lesson(&nour, 1)).await.is_err(), "Sidr's pupil is not Nour's");
}

/// FR-020: a student account reads its own records and nothing more.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_student_reads_their_own_progress_only_and_records_nothing() {
    let Some(db) = attendance::start().await else { return };
    let mut app = db.app().await;
    let omar = attendance::act_as(&db, &mut app, attendance::Who::Omar).await;
    let own = db::relationships::student_of_person(&omar.tx, omar.actor.person_id).await.unwrap().unwrap();
    assert!(may(&omar, Action::ViewProgress, own).await);
    assert!(!may(&omar, Action::RecordProgress, own).await);
    assert!(!may(&omar, Action::ViewProgress, PUPIL).await);
    assert!(db::students::get(&omar.tx, own).await.unwrap().is_some(), "the page reads the pupil's name");
    progress::lessons(&omar.tx, own).await.unwrap();
}

/// 029 FR-017 and FR-025: who sets the learning unit, that the newest one wins, that it is audited and
/// never leaves its school.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_learning_unit_is_set_by_staff_audited_and_kept_in_its_school() {
    let Some(db) = TestDb::start().await else { return };
    let cases = [
        (sids::MEMBERSHIP_SIDR_TEACHER2, true),
        (ids::MEMBERSHIP_SIDR_DIRECTOR, true),
        (ids::MEMBERSHIP_SIDR_YUSUF, true),
        (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, false),
        (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, false),
    ];
    for (membership, allowed) in cases {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        assert_eq!(may(&request, Action::SetLearningUnit, PUPIL).await, allowed, "{membership}");
    }

    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    assert_eq!(progress::preference(&teacher.tx, PUPIL).await.unwrap(), None, "nobody chose yet (061 FR-031)");
    let quarter = Preference { unit: Unit::Quarter, size: 3 };
    progress::set_preference(&teacher, new_id(), PUPIL, Preference { unit: Unit::Verses, size: 4 }, None).await.unwrap();
    progress::set_preference(&teacher, new_id(), PUPIL, quarter, None).await.unwrap();
    // Setting the same again adds nothing.
    progress::set_preference(&teacher, new_id(), PUPIL, quarter, None).await.unwrap();
    assert_eq!(progress::preference(&teacher.tx, PUPIL).await.unwrap(), Some(progress::Chosen { preference: quarter, start: None }));
    // A group's unit reaches only those who have none (061 FR-032).
    assert_eq!(progress::without_unit(&teacher.tx, &[PUPIL, sids::STUDENT_SALMA]).await.unwrap().len(), 0);
    assert_eq!(progress::set_missing_preference(&teacher, &[PUPIL], Preference::default(), new_id).await.unwrap(), 0);
    teacher.commit().await.unwrap();
    let rows: i64 = db.owner.query_one("SELECT count(*) FROM progress_preferences", &[]).await.unwrap().get(0);
    let audited: i64 =
        db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'progress_unit.changed'", &[]).await.unwrap().get(0);
    assert_eq!((rows, audited), (2, 2));

    let mut app = db.app().await;
    let nour = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(progress::preference(&nour.tx, PUPIL).await.unwrap(), None);
    assert!(progress::set_preference(&nour, new_id(), PUPIL, quarter, None).await.is_err(), "Sidr's pupil is not Nour's");
    drop(nour);

    for statement in ["UPDATE progress_preferences SET unit = 0", "DELETE FROM progress_preferences"] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
        let error = request.tx.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "{statement}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_deduction_and_the_notes_are_append_only_and_stay_in_their_school() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let director = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(progress::deduction(&director.tx).await.unwrap(), 1, "a school with no row deducts one point");
    progress::set_deduction(&director, new_id(), 3).await.unwrap();
    // The same value again writes nothing.
    progress::set_deduction(&director, new_id(), 3).await.unwrap();
    assert_eq!(progress::deduction(&director.tx).await.unwrap(), 3);
    director.commit().await.unwrap();

    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let term = db::calendar::terms::list(&teacher.tx).await.unwrap().remove(0).id;
    let note = |feedback: &str| progress::Note { feedback: feedback.into(), home_activity: String::new() };
    progress::write_note(&teacher, new_id(), PUPIL, term, &note("أولى")).await.unwrap();
    progress::write_note(&teacher, new_id(), PUPIL, term, &note("ثانية")).await.unwrap();
    assert_eq!(progress::note(&teacher.tx, PUPIL, &[term]).await.unwrap(), Some(note("ثانية")));
    teacher.commit().await.unwrap();

    let rows: i64 = db.owner.query_one("SELECT count(*) FROM progress_notes", &[]).await.unwrap().get(0);
    assert_eq!(rows, 2, "the earlier note stays");
    let audited: i64 =
        db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'progress_settings.changed'", &[]).await.unwrap().get(0);
    assert_eq!(audited, 1);

    let mut app = db.app().await;
    let nour = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(progress::deduction(&nour.tx).await.unwrap(), 1);
    assert_eq!(progress::note(&nour.tx, PUPIL, &[term]).await.unwrap(), None);
    assert!(progress::write_note(&nour, new_id(), PUPIL, term, &note("خطأ")).await.is_err(), "Sidr's pupil is not Nour's");
    drop(nour);

    for statement in [
        "UPDATE progress_settings SET deduction = 0",
        "DELETE FROM progress_settings",
        "UPDATE progress_notes SET feedback = 'x'",
        "DELETE FROM progress_notes",
    ] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let error = request.tx.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "{statement}");
    }
}

/// SC-003: the roster reads every pupil together, so the group's size adds no round trip.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_roster_stays_within_five_round_trips() {
    let Some(db) = TestDb::start().await else { return };
    let mut wire = WireCounter::connect(db.app_config()).await;
    let request = db.act_as(&mut wire.client, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let today = request.actor.school.today;
    wire.flights.store(0, Ordering::SeqCst);

    // What the page asks, in order: the policy, the group and its pupils, the terms, the results.
    let a = &request.actor;
    let actor = Actor::Member(Member { school_id: a.school_id, membership_id: a.membership_id, person_id: a.person_id, role: a.role, grants: a.permissions.clone() });
    let group = Resource::Group { school_id: a.school_id, group_id: gid::SIDR_SECOND_B };
    assert!(domain::can_with(&actor, Action::ViewProgress, &group, &Family::new(&request.tx), today).await.is_allowed());
    let (_, pupils) = progress::group_roster(&request.tx, gid::SIDR_SECOND_B, today).await.unwrap().unwrap();
    db::calendar::terms::list(&request.tx).await.unwrap();
    let ids: Vec<Uuid> = pupils.iter().map(|p| p.student_id).collect();
    progress::results_of(&request.tx, &ids, today - chrono::Duration::days(30), today).await.unwrap();

    let trips = wire.flights.load(Ordering::SeqCst);
    assert!(pupils.len() > 1, "a roster of one proves nothing");
    assert!(trips > 0 && trips <= 5, "roster round trips {trips} out of (0, 5]");
}

/// 029 FR-026 and FR-027: exercises and hand-ins are append-only, reversal and withdrawal are audited,
/// only pupils of the group on the due date have the exercise, and nothing leaves the school.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn homework_is_append_only_audited_and_kept_in_its_group_and_school() {
    let Some(db) = TestDb::start().await else { return };
    let group = gid::SIDR_SECOND_B;
    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let today = teacher.actor.school.today;
    let (_, pupils) = progress::group_roster(&teacher.tx, group, today).await.unwrap().unwrap();
    let pupil = pupils[0].student_id;
    let exercise = new_id();
    progress::create(&teacher, exercise, group, "تمرين", "الرياضيات", today).await.unwrap();
    let of = |rows: Vec<progress::Homework>| rows.iter().map(|h| h.received).collect::<Vec<_>>();
    let span = (today, today + chrono::Duration::days(1));
    assert_eq!(of(progress::homework_of(&teacher.tx, &[pupil], span.0, span.1).await.unwrap()), [false]);

    assert!(progress::hand_in(&teacher, new_id(), group, exercise, pupil, None).await.unwrap());
    assert!(!progress::hand_in(&teacher, new_id(), group, exercise, pupil, None).await.unwrap(), "the same again adds nothing");
    assert!(!progress::hand_in(&teacher, new_id(), group, exercise, new_id(), None).await.unwrap(), "no pupil of the group");
    assert!(!progress::hand_in(&teacher, new_id(), new_id(), exercise, pupil, None).await.unwrap(), "no exercise of that group");
    assert_eq!(progress::received(&teacher.tx, exercise).await.unwrap(), [pupil]);
    assert!(progress::hand_in(&teacher, new_id(), group, exercise, pupil, Some("خطأ")).await.unwrap());
    assert_eq!(progress::received(&teacher.tx, exercise).await.unwrap(), Vec::<Uuid>::new());
    teacher.commit().await.unwrap();

    let mut app = db.app().await;
    let nour = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(progress::exercises(&nour.tx, group).await.unwrap().is_empty());
    assert!(progress::homework_of(&nour.tx, &[pupil], span.0, span.1).await.unwrap().is_empty());
    assert!(!progress::hand_in(&nour, new_id(), group, exercise, pupil, None).await.unwrap());
    drop(nour);

    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    assert!(progress::withdraw(&teacher, new_id(), group, exercise, "مكرّر").await.unwrap());
    assert!(!progress::withdraw(&teacher, new_id(), group, exercise, "مكرّر").await.unwrap());
    assert!(progress::exercises(&teacher.tx, group).await.unwrap().is_empty());
    assert!(progress::homework_of(&teacher.tx, &[pupil], span.0, span.1).await.unwrap().is_empty());
    assert!(!progress::hand_in(&teacher, new_id(), group, exercise, pupil, None).await.unwrap(), "withdrawn");
    teacher.commit().await.unwrap();

    let audited: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action IN ('progress_exercise.withdrawn', 'progress_handin.reversed')", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 2);
    for statement in ["UPDATE progress_exercises SET title = 'x'", "DELETE FROM progress_exercises", "UPDATE progress_handins SET received = true", "DELETE FROM progress_handins"] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
        let error = request.tx.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "{statement}");
    }
}

/// 029 FR-029: goals are append-only, audited and never leave their school.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn goals_are_append_only_audited_and_kept_in_their_school() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let teacher = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let set = Goals { new: 3, revision: 2 };
    assert!(may(&teacher, Action::SetProgressGoals, PUPIL).await);
    progress::set_goals(&teacher, new_id(), PUPIL, PeriodKind::Month, set).await.unwrap();
    progress::set_goals(&teacher, new_id(), PUPIL, PeriodKind::Month, set).await.unwrap();
    assert_eq!(progress::goals(&teacher.tx, PUPIL, PeriodKind::Month).await.unwrap(), set);
    assert_eq!(progress::goals(&teacher.tx, PUPIL, PeriodKind::Term).await.unwrap(), Goals::default());
    teacher.commit().await.unwrap();
    let audited: i64 = db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'progress_goals.changed'", &[]).await.unwrap().get(0);
    assert_eq!(audited, 1);

    let mut app = db.app().await;
    let nour = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(progress::goals(&nour.tx, PUPIL, PeriodKind::Month).await.unwrap(), Goals::default());
    assert!(progress::set_goals(&nour, new_id(), PUPIL, PeriodKind::Month, set).await.is_err(), "Sidr's pupil is not Nour's");
    drop(nour);

    for statement in ["UPDATE progress_goals SET new_target = 0", "DELETE FROM progress_goals"] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, sids::MEMBERSHIP_SIDR_TEACHER2).await;
        let error = request.tx.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "{statement}");
    }
}

/// 029 SC-010: the learning, report and homework journeys work in the second school, and the first
/// school sees none of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_second_school_has_the_same_journeys_of_its_own() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let nour = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let today = nour.actor.school.today;
    let (_, pupils) = progress::group_roster(&nour.tx, gid::NOUR_FIRST, today).await.unwrap().unwrap();
    let pupil = pupils[0].student_id;

    // Slice 1: a recitation with its repetitions.
    let id = new_id();
    let mut recited = lesson(&nour, 562);
    recited.target = 10;
    progress::record(&nour, id, pupil, &recited).await.unwrap();
    progress::practise(&nour, new_id(), pupil, id, 5, today, None).await.unwrap();
    // Slices 3 and 4: the deduction, an exercise and a hand-in, read back together.
    progress::set_deduction(&nour, new_id(), 4).await.unwrap();
    let exercise = new_id();
    progress::create(&nour, exercise, gid::NOUR_FIRST, "تمرين", "اللغة", today).await.unwrap();
    assert!(progress::hand_in(&nour, new_id(), gid::NOUR_FIRST, exercise, pupil, None).await.unwrap());
    let records = progress::results_of(&nour.tx, &[pupil], today, today + chrono::Duration::days(1)).await.unwrap();
    assert_eq!((records.lessons.len(), records.lessons[0].1.done, records.deduction), (1, 5, 4));
    assert!(records.homework.len() == 1 && records.homework[0].received);
    nour.commit().await.unwrap();

    let mut app = db.app().await;
    let sidr = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let records = progress::results_of(&sidr.tx, &[pupil], today, today + chrono::Duration::days(1)).await.unwrap();
    assert_eq!((records.lessons.len(), records.homework.len(), records.deduction), (0, 0, 1));
    assert!(progress::exercises(&sidr.tx, gid::NOUR_FIRST).await.unwrap().is_empty());
}

/// 029 FR-031: the apps read the same progress over the API, read only, with the web's access rules
/// re-checked on every request (FR-020 to FR-023, SC-009).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_apps_read_progress_with_the_webs_access_rules() {
    use crate::common::AttendanceSite;
    use access_tests::attendance::Who;
    use axum::http::{Method, StatusCode};

    let Some(site) = AttendanceSite::start().await else { return };
    let own: Uuid = site
        .db
        .owner
        .query_one("SELECT s.id FROM students s JOIN memberships m ON m.person_id = s.person_id WHERE m.id = $1", &[&Who::Omar.membership()])
        .await
        .unwrap()
        .get(0);
    let pages = ["", "/absences", "/memorization", "/repetition?hizb=60", "/print"];
    // (who, pupil, reads)
    let cases = [
        (Who::Busy, PUPIL, true),
        (Who::Director, PUPIL, true),
        (Who::AminaGuardian, PUPIL, true),
        (Who::Omar, own, true),
        (Who::Amina, PUPIL, false),
        (Who::Fatima, PUPIL, false),
        (Who::Omar, PUPIL, false),
        (Who::NourDirector, PUPIL, false),
    ];
    for (who, pupil, reads) in cases {
        for page in pages {
            let reply = site.api(who, Method::GET, &format!("/students/{pupil}/progress{page}"), None).await;
            match reads {
                true => assert_eq!(reply.status, StatusCode::OK, "{who:?} {page}: {}", reply.body),
                false => assert!(matches!(reply.status, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND), "{who:?} {page}: {}", reply.status),
            }
        }
    }

    let report = site.api(Who::AminaGuardian, Method::GET, &format!("/students/{PUPIL}/progress?period=year"), None).await.json();
    assert_eq!(report["student"]["id"], PUPIL.to_string());
    assert_eq!(report["period"]["kind"], "year");
    let keys: Vec<&str> = report["results"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["absence", "memorization", "repetition"], "three results, never combined (FR-010)");
    let map = site.api(Who::Busy, Method::GET, &format!("/students/{PUPIL}/progress/memorization?hizb=3"), None).await.json();
    assert_eq!((map["juz"].as_array().unwrap().len(), map["hizb"].as_u64()), (30, Some(3)));
    assert!(!map["licence"].as_str().unwrap().is_empty(), "FR-019");
    let print = site.api(Who::Director, Method::GET, &format!("/students/{PUPIL}/progress/print"), None).await;
    assert!(print.headers["content-type"].to_str().unwrap().starts_with("application/pdf"));

    // A guardian whose link receives no attendance reads no absences, and the report says so.
    site.db
        .owner
        .execute(
            "UPDATE guardian_links l SET receives_attendance = false FROM memberships m JOIN guardians g ON g.person_id = m.person_id \
              WHERE m.id = $1 AND l.guardian_id = g.id AND l.student_id = $2",
            &[&Who::AminaGuardian.membership(), &PUPIL],
        )
        .await
        .unwrap();
    let report = site.api(Who::AminaGuardian, Method::GET, &format!("/students/{PUPIL}/progress"), None).await.json();
    assert_eq!(report["attendance"], false);
    assert!(report["results"].as_array().unwrap().iter().all(|r| r["key"] != "absence"));
    let absences = site.api(Who::AminaGuardian, Method::GET, &format!("/students/{PUPIL}/progress/absences"), None).await;
    assert_eq!(absences.status, StatusCode::FORBIDDEN);
}

/// 029 FR-031 to FR-036: an assigned teacher records from the apps by the web's rules; nobody else does (SC-009).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_apps_record_with_the_webs_rules_and_nobody_else_does() {
    use crate::common::AttendanceSite;
    use access_tests::attendance::Who;
    use axum::http::{Method, StatusCode};
    use serde_json::{Value, json};

    let Some(site) = AttendanceSite::start().await else { return };
    let today: String = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date::text", &[]).await.unwrap().get(0);
    let sheet = format!("/groups/{}/recitation", gid::SIDR_SECOND_B);
    let base = format!("/students/{PUPIL}/progress");
    let id = new_id();
    let lesson = format!("{base}/lessons/{id}");
    let body = json!({ "date": today, "kind": "new", "page": 562, "mark": 17, "target": 10 });
    let count = async |sql: &str| -> i64 { site.db.owner.query_one(sql, &[]).await.unwrap().get(0) };

    // The pupil's guardian, the office, another teacher, a pupil and another school.
    for who in [Who::AminaGuardian, Who::Director, Who::Yusuf, Who::Amina, Who::Omar, Who::NourYusuf, Who::NourDirector] {
        let refused = |status: StatusCode| matches!(status, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND);
        for path in [&sheet, &format!("{base}/passages")] {
            assert!(refused(site.api(who, Method::GET, path, None).await.status), "{who:?} {path}");
        }
        assert!(refused(site.api(who, Method::PUT, &lesson, Some(body.clone())).await.status), "{who:?}");
        for (path, body) in [
            ("corrections", json!({ "id": new_id(), "reason": "سبب", "date": today, "kind": "new", "page": 562 })),
            ("void", json!({ "id": new_id(), "reason": "سبب" })),
            ("practice", json!({ "id": new_id(), "count": 1, "date": today })),
        ] {
            assert!(refused(site.api(who, Method::POST, &format!("{lesson}/{path}"), Some(body)).await.status), "{who:?} {path}");
        }
    }
    assert_eq!(count("SELECT count(*) FROM progress_lessons").await, 0);

    // The sheet: every pupil by name, nothing proposed without history (FR-032, FR-034).
    let who = Who::Busy;
    let pupil = async || -> Value {
        let page = site.api(who, Method::GET, &sheet, None).await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.body);
        let page = page.json();
        assert_eq!((page["date"].as_str(), page["kinds"].as_array().unwrap().len(), page["surahs"].as_array().unwrap().len()), (Some(today.as_str()), 3, 114));
        page["pupils"].as_array().unwrap().iter().find(|p| p["studentId"] == PUPIL.to_string()).unwrap().clone()
    };
    let before = pupil().await;
    assert_eq!((&before["suggested"], &before["absent"], before["recorded"].as_array().unwrap().len()), (&Value::Null, &json!(false), 0));

    // Refused fields under the contract's names, and nothing stored.
    let wrong = site.api(who, Method::PUT, &lesson, Some(json!({ "date": today, "kind": "new", "page": 605, "mark": 21, "errors": -1 }))).await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", wrong.body);
    let errors = wrong.json()["errors"].clone();
    assert!(errors["passage"].is_string() && errors["errors"].is_string(), "{errors}");
    assert_eq!(site.api(who, Method::PUT, &lesson, Some(json!({ "date": "2999-01-01", "kind": "new", "page": 1 }))).await.json()["errors"].as_object().unwrap().len(), 1);

    // Recorded once, then the same answer (FR-035).
    assert_eq!(site.api(who, Method::PUT, &lesson, Some(body.clone())).await.status, StatusCode::CREATED);
    let again = site.api(who, Method::PUT, &lesson, Some(body.clone())).await;
    assert_eq!((again.status, again.json()["lessonId"].clone()), (StatusCode::OK, json!(id)));
    let mut other = body.clone();
    other["mark"] = json!(3);
    let reused = site.api(who, Method::PUT, &lesson, Some(other)).await;
    assert_eq!((reused.status, reused.json()["code"].clone()), (StatusCode::CONFLICT, json!("idempotency_key_reused")));
    assert_eq!(count("SELECT count(*) FROM progress_lessons").await, 1);

    // No unit chosen: nothing is proposed, even with a recitation (061 FR-031).
    assert_eq!(pupil().await["suggested"], Value::Null);
    site.db
        .owner
        .execute(
            "INSERT INTO progress_preferences (school_id, id, student_id, unit, verse_group_size, actor_membership_id) VALUES ($1, app.uuid_v7(), $2, 2, 1, $3)",
            &[&ids::SIDR, &PUPIL, &who.membership()],
        )
        .await
        .unwrap();

    // The next page is proposed, with its neighbours, and the options route walks on from any of them.
    let after = pupil().await;
    let next = page(563).unwrap();
    assert_eq!(after["suggested"]["passage"], format!("{}-{}", next.from, next.to));
    assert_eq!(after["recorded"][0]["lessonId"], json!(id));
    let step = after["suggested"]["next"]["passage"].as_str().unwrap().to_owned();
    let options = site.api(who, Method::GET, &format!("{base}/passages?passage={step}"), None).await.json();
    assert_eq!(options["selected"]["previous"]["passage"], after["suggested"]["passage"]);
    assert_eq!(site.api(who, Method::GET, &format!("{base}/passages?passage=1500-2500"), None).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.api(who, Method::GET, &format!("{base}/passages"), None).await.json()["selected"]["passage"], after["suggested"]["passage"]);

    // Practice, a correction and a void, each sent twice. All ten repetitions, so a second credit would be refused.
    let writes = [
        ("practice", json!({ "id": new_id(), "count": 10, "date": today })),
        ("corrections", json!({ "id": new_id(), "reason": "خطأ في العلامة", "date": today, "kind": "new", "page": 562, "mark": 12, "target": 10 })),
    ];
    for (path, body) in &writes {
        for _ in 0..2 {
            let sent = site.api(who, Method::POST, &format!("{lesson}/{path}"), Some(body.clone())).await;
            assert_eq!(sent.status, StatusCode::OK, "{path}: {}", sent.body);
        }
    }
    let beyond = site.api(who, Method::POST, &format!("{lesson}/practice"), Some(json!({ "id": new_id(), "count": 1, "date": today }))).await;
    assert!(beyond.status == StatusCode::UNPROCESSABLE_ENTITY && beyond.json()["errors"]["count"].is_string(), "{}", beyond.body);
    let silent = site.api(who, Method::POST, &format!("{lesson}/void"), Some(json!({ "id": new_id(), "reason": " " }))).await;
    assert!(silent.status == StatusCode::UNPROCESSABLE_ENTITY && silent.json()["errors"]["reason"].is_string(), "{}", silent.body);

    // The teacher's reads hold what the forms need; the guardian's hold nothing more than before (FR-031).
    let report = site.api(who, Method::GET, &base, None).await.json();
    assert_eq!((&report["canRecord"], &report["lessons"][0]["lessonId"]), (&json!(true), &json!(id)));
    let values = &report["lessons"][0]["values"];
    assert_eq!((&values["mark"], &values["target"], &values["done"]), (&json!(12), &json!(10), &json!(10)));
    let page_562 = page(562).unwrap();
    assert_eq!(values["passage"], format!("{}-{}", page_562.from, page_562.to));
    let family = site.api(Who::AminaGuardian, Method::GET, &base, None).await.json();
    assert_eq!(family["canRecord"], json!(false));
    assert!(family["lessons"][0].get("lessonId").is_none() && family["lessons"][0].get("values").is_none());
    let map = site.api(who, Method::GET, &format!("{base}/repetition?hizb={}", domain::progress::hizb_of(page_562.from)), None).await.json();
    let unit = map["units"].as_array().unwrap().iter().find(|u| u["at"] == json!(page_562.from)).unwrap();
    assert_eq!((&map["canRecord"], &unit["assignments"][0]["lessonId"], &unit["passage"]), (&json!(true), &json!(id), &values["passage"]));

    let void = json!({ "id": new_id(), "reason": "سُجّل خطأً" });
    for _ in 0..2 {
        assert_eq!(site.api(who, Method::POST, &format!("{lesson}/void"), Some(void.clone())).await.status, StatusCode::OK);
    }
    assert_eq!(count("SELECT count(*) FROM progress_lessons").await, 3);
    assert_eq!(count("SELECT count(*) FROM progress_practice").await, 1);
    assert_eq!(count("SELECT count(*) FROM audit_events WHERE action LIKE 'progress_lesson.%'").await, 2);
}

/// 029 FR-033 and FR-021: a pupil absent that day is refused without holding back another, and the teacher who
/// only covers the group reaches neither its sheet nor its pupils.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_absent_pupil_is_refused_alone_and_cover_records_nothing() {
    use crate::common::AttendanceSite;
    use access_tests::attendance::Who;
    use axum::http::{Method, StatusCode};
    use serde_json::json;

    let Some(site) = AttendanceSite::start().await else { return };
    let (sidr, _) = attendance::seed_both_schools(&site.db.owner).await;
    site.db
        .owner
        .execute(
            "INSERT INTO attendance_corrections (id, school_id, mark_id, register_id, student_id, seq, from_mark, to_mark, reason, corrected_by, marked_at, batch_id, op_id) \
             VALUES ($1, $2, $3, $4, $5, 2, 'late', 'absent', 'تصحيح', $6, now(), $7, $8)",
            &[&new_id(), &ids::SIDR, &sidr.mark, &sidr.register, &sidr.rows.student, &sidr.rows.created_by, &sidr.batch, &new_id()],
        )
        .await
        .unwrap();
    // The fixture's group holds one pupil: a second one was there.
    let joined = "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
                  SELECT $1, school_id, group_id, $2, starts_on, created_by FROM group_enrolments WHERE group_id = $3";
    site.db.owner.execute(joined, &[&new_id(), &PUPIL, &sidr.rows.group]).await.unwrap();
    let missed: String = site.db.owner.query_one("SELECT register_date::text FROM registers WHERE id = $1", &[&sidr.register]).await.unwrap().get(0);
    let sheet = format!("/groups/{}/recitation?date={missed}", sidr.rows.group);
    let page = site.api(Who::Amina, Method::GET, &sheet, None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let page = page.json();
    let pupils = page["pupils"].as_array().unwrap();
    let absent = pupils.iter().find(|p| p["studentId"] == json!(sidr.rows.student)).unwrap();
    assert_eq!(absent["absent"], json!(true));
    let present = pupils.iter().find(|p| p["absent"] == json!(false)).unwrap()["studentId"].as_str().unwrap().to_owned();

    let body = json!({ "date": missed, "kind": "new", "page": 1, "mark": 15 });
    let put = async |who, pupil: &str| site.api(who, Method::PUT, &format!("/students/{pupil}/progress/lessons/{}", new_id()), Some(body.clone())).await;
    let refused = put(Who::Amina, &sidr.rows.student.to_string()).await;
    assert!(refused.status == StatusCode::UNPROCESSABLE_ENTITY && refused.json()["errors"]["date"].is_string(), "{}", refused.body);
    assert_eq!(put(Who::Amina, &present).await.status, StatusCode::CREATED);

    assert_eq!(site.api(Who::Morning, Method::GET, &sheet, None).await.status, StatusCode::FORBIDDEN);
    let covered: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT e.student_id FROM group_enrolments e WHERE e.group_id = $1 AND NOT EXISTS ( \
                 SELECT FROM group_enrolments o JOIN teaching_assignments a ON a.school_id = o.school_id AND a.group_id = o.group_id \
                  WHERE o.student_id = e.student_id AND a.staff_id = $2) LIMIT 1",
            &[&sidr.rows.group, &sidr.substitute],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(put(Who::Morning, &covered.to_string()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.db.owner.query_one("SELECT count(*) FROM progress_lessons", &[]).await.unwrap().get::<_, i64>(0), 1);
}
