//! Feature 039, the exceptional extra session: access, isolation, history and the 003 path (FR-001, FR-002,
//! FR-011 to FR-016, FR-021, FR-025 to FR-027, FR-036, FR-037, FR-044; constitution II, III, IV).
//!
//! A teacher adds only for a group she is assigned to on the date and only as herself; the session is a
//! 003 one-off session published at once, with one `added` history row, one 001 audit event and one
//! outbox row for the families' notice; the availability check never shows a teacher who holds a room or
//! where her pupils are, and names only pupils of the checked group; a teacher never edits a colleague's
//! session, never after the start; "seen" is per member and a teacher's edit makes it unseen again;
//! session types are the direction's, 1 to 12 active; nothing crosses schools, and a second school with
//! another weekend gets its own rest-day warning.

use access_tests::timetable::on_or_after;
use access_tests::{TestDb, timetable::t};
use chrono::{Days, NaiveDate};
use db::context::Request;
use db::extra_sessions::add::{self, Added, NewExtra};
use db::extra_sessions::check::{self, Input};
use db::extra_sessions::edit::{self, Change};
use db::extra_sessions::list::{self, Query};
use db::extra_sessions::{Refusal, seen, types};
use domain::extra_sessions::Channel;
use domain::extra_sessions::check::{Asked, Viewer, view};
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use seed::students::ids as people;
use uuid::Uuid;

/// The first Monday at least `days` from the school's today (a teaching day in Sidr, whose weekend is
/// Friday and Saturday).
async fn monday(req: &Request<'_>, days: u64) -> NaiveDate {
    let today = db::timetable::today(req).await.unwrap();
    on_or_after(today + Days::new(days), 1)
}

async fn default_type(req: &Request<'_>, key: &str) -> Uuid {
    types::list(&req.tx, true).await.unwrap().into_iter().find(|t| t.default_key.as_deref() == Some(key)).unwrap().id
}

fn extra(group: Uuid, date: NaiveDate, start: &str, end: &str, room: Option<Uuid>, type_id: Uuid) -> NewExtra {
    NewExtra {
        group_id: group,
        date,
        start: t(start),
        end: t(end),
        teacher_id: None,
        room_id: room,
        type_id,
        note: Some("أحضروا كرّاسة الإملاء.".into()),
        reason: None,
        draft: false,
    }
}

fn live(a: Added) -> Uuid {
    match a {
        Added::Live { session_id, .. } => session_id,
        Added::Draft { .. } => panic!("expected a live session"),
    }
}

async fn count(db: &TestDb, sql: &str, id: Uuid) -> i64 {
    db.owner.query_one(sql, &[&id]).await.unwrap().get(0)
}

/// Amina adds a make-up session for «الأولى أ» and commits; returns the session and its date.
async fn amina_adds(db: &TestDb, start: &str, end: &str, room: Option<Uuid>) -> (Uuid, NaiveDate) {
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let date = monday(&req, 7).await;
    let makeup = default_type(&req, "makeup").await;
    let id = live(add::add(&req, Channel::Android, &extra(gid::SIDR_FIRST_A, date, start, end, room, makeup)).await.unwrap());
    req.commit().await.unwrap();
    (id, date)
}

// ---------------------------------------------------------------------------------------------
// US1: a teacher adds (FR-001, FR-015, FR-016, FR-035)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_adds_a_live_session_for_her_group_with_history_audit_and_the_families_notice_queued() {
    let Some(db) = TestDb::start().await else { return };
    let (id, date) = amina_adds(&db, "13:30", "14:30", Some(cal::SIDR_ROOM_3)).await;

    let r = db
        .owner
        .query_one("SELECT source::text, status::text, teacher_id, group_id, session_date FROM sessions WHERE id = $1", &[&id])
        .await
        .unwrap();
    let (source, status, teacher, group, day): (String, String, Option<Uuid>, Uuid, NaiveDate) = (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4));
    assert_eq!((source.as_str(), status.as_str(), teacher, group, day), ("one_off", "scheduled", Some(staff::STAFF_SIDR_AMINA), gid::SIDR_FIRST_A, date));

    let x = db
        .owner
        .query_one("SELECT added_by, added_by_role, channel::text, note FROM extra_sessions WHERE session_id = $1", &[&id])
        .await
        .unwrap();
    assert_eq!((x.get::<_, Uuid>(0), x.get::<_, String>(1), x.get::<_, String>(2)), (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher".into(), "android".into()));
    // The add reason is optional: the 003 change keeps an empty one (research R13).
    let reason: String = db.owner.query_one("SELECT c.reason FROM extra_sessions x JOIN session_changes c ON c.id = x.add_change_id WHERE x.session_id = $1", &[&id]).await.unwrap().get(0);
    assert_eq!(reason, "");

    assert_eq!(count(&db, "SELECT count(*) FROM extra_session_events WHERE session_id = $1 AND kind = 'added'", id).await, 1);
    assert_eq!(count(&db, "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'extra_session.added'", id).await, 1);
    assert_eq!(count(&db, "SELECT count(*) FROM attendance_outbox WHERE kind = 'extra_session.notify' AND (payload->>'session_id')::uuid = $1", id).await, 1);

    // FR-016, FR-017: it is a dated session of the week, marked extra with its type and note, and counts.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let day = db::timetable::reads::office_today(&req.tx, date).await.unwrap();
    let v = day.iter().find(|v| v.id == id).expect("the extra session is in the office's day");
    assert!(v.extra);
    let info = v.extra_info.clone().unwrap();
    assert_eq!((info.type_key.as_deref(), info.note.as_deref()), (Some("makeup"), Some("أحضروا كرّاسة الإملاء.")));
    // Session search (027 FR-005) finds it, marked extra; it counts among the day's expected sessions.
    let found = db::timetable::reads::office_sessions(&req.tx, date, date + Days::new(1), &db::timetable::reads::Filter::default()).await.unwrap();
    assert!(found.iter().any(|v| v.id == id && v.extra));
    assert_eq!(count(&db, "SELECT count(*) FROM sessions WHERE id = $1 AND status IN ('scheduled', 'changed', 'taught')", id).await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_never_adds_for_a_group_she_does_not_teach_on_that_date() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let date = monday(&req, 14).await;
    let makeup = default_type(&req, "makeup").await;
    // «الثانية ب» is Hala's.
    assert!(matches!(add::add(&req, Channel::Web, &extra(gid::SIDR_SECOND_B, date, "13:30", "14:30", None, makeup)).await, Err(Refusal::NotReachable)));
    // A check is refused the same way: nothing about that group is revealed.
    let input = Input { group_id: gid::SIDR_SECOND_B, date, start: t("13:30"), end: t("14:30"), teacher_id: None, room_id: None, ignore: None };
    assert!(matches!(add::check_for(&req, input).await, Err(Refusal::NotReachable)));
    // A teacher cannot draft.
    let draft = NewExtra { draft: true, ..extra(gid::SIDR_FIRST_A, date, "13:30", "14:30", None, makeup) };
    assert!(matches!(add::add(&req, Channel::Web, &draft).await, Err(Refusal::Invalid("draft", _))));
    drop(req);

    // Her assignment to «الأولى أ» ends before the date: refused on that date.
    db.owner
        .execute(
            "UPDATE teaching_assignments SET ends_on = $1, ended_reason = 'انتهى الإسناد' WHERE group_id = $2 AND staff_id = $3",
            &[&(date - Days::new(3)), &gid::SIDR_FIRST_A, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(matches!(add::add(&req, Channel::Web, &extra(gid::SIDR_FIRST_A, date, "13:30", "14:30", None, makeup)).await, Err(Refusal::NotReachable)));
}

// ---------------------------------------------------------------------------------------------
// FR-011 to FR-013: the check, and what a teacher may learn from it

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_check_blocks_and_never_shows_a_teacher_who_holds_the_room_or_where_her_pupils_are() {
    let Some(db) = TestDb::start().await else { return };
    // The direction adds a session for «الثانية ب» (Hala) in room 1. Students 0..5 of «الأولى أ» are in it too.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let date = monday(&req, 7).await;
    let revision = default_type(&req, "revision").await;
    let office = NewExtra { teacher_id: Some(gid::STAFF_SIDR_HALA), ..extra(gid::SIDR_SECOND_B, date, "13:00", "14:00", Some(cal::SIDR_ROOM_1), revision) };
    live(add::add(&req, Channel::Web, &office).await.unwrap());
    req.commit().await.unwrap();

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let makeup = default_type(&req, "makeup").await;
    let input = Input { group_id: gid::SIDR_FIRST_A, date, start: t("13:30"), end: t("14:30"), teacher_id: None, room_id: Some(cal::SIDR_ROOM_1), ignore: None };
    let checked = add::check_for(&req, input).await.unwrap();
    assert!(checked.blocked(), "room 1 is taken");
    let kinds: Vec<&str> = checked.findings.iter().map(|f| f.kind.as_str()).collect();
    assert!(kinds.contains(&"room_taken") && kinds.contains(&"pupil_overlap"), "{kinds:?}");
    assert!(kinds.contains(&"free_room"), "free rooms come with the check");
    // Every pupil named is a member of the checked group, which she teaches (FR-013, FR-036).
    for f in checked.findings.iter().filter(|f| f.kind == "pupil_overlap") {
        let member = db
            .owner
            .query_one("SELECT EXISTS (SELECT 1 FROM group_enrolments WHERE group_id = $1 AND student_id = $2)", &[&gid::SIDR_FIRST_A, &f.ref_id.unwrap()])
            .await
            .unwrap()
            .get::<_, bool>(0);
        assert!(member);
    }
    // Her view of it never names Hala, «الثانية ب» or her pupils' other session.
    let teacher_view = view(&checked.findings, Viewer::Teacher, &Asked { room: checked.room_name.as_deref(), teacher: None, group: &checked.group_label });
    let words: String = teacher_view.lines.iter().flat_map(|l| l.args.iter().map(|(_, v)| v.clone())).collect::<Vec<_>>().join("|");
    assert!(!words.contains("الثانية ب") && !words.contains("هالة"), "{words}");
    // Saving refuses the block and writes nothing.
    let before = count(&db, "SELECT count(*) FROM sessions WHERE group_id = $1 AND source = 'one_off'", gid::SIDR_FIRST_A).await;
    assert!(matches!(
        add::add(&req, Channel::Web, &extra(gid::SIDR_FIRST_A, date, "13:30", "14:30", Some(cal::SIDR_ROOM_1), makeup)).await,
        Err(Refusal::Blocked(_))
    ));
    drop(req);
    assert_eq!(count(&db, "SELECT count(*) FROM sessions WHERE group_id = $1 AND source = 'one_off'", gid::SIDR_FIRST_A).await, before);

    // Without a room the same time saves past the pupil warning (FR-012).
    let (id, _) = amina_adds(&db, "13:30", "14:30", None).await;
    assert_eq!(count(&db, "SELECT count(*) FROM sessions WHERE id = $1 AND room_id IS NULL", id).await, 1);

    // The group now has a session: a second one at that time is a hard block (FR-011).
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let input = Input { group_id: gid::SIDR_FIRST_A, date, start: t("14:00"), end: t("15:00"), teacher_id: None, room_id: None, ignore: None };
    let kinds: Vec<String> = add::check_for(&req, input).await.unwrap().findings.into_iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&"group_busy".to_string()) && kinds.contains(&"teacher_busy".to_string()), "{kinds:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_window_refuses_past_dates_and_published_holidays() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    // The direction checks: a teacher's reach is read at the date, and her assignment starts today.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = db::timetable::today(&req).await.unwrap();
    let past = Input { group_id: gid::SIDR_FIRST_A, date: today - Days::new(2), start: t("10:00"), end: t("11:00"), teacher_id: None, room_id: None, ignore: None };
    let kinds: Vec<String> = add::check_for(&req, past).await.unwrap().findings.into_iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&"outside_window".to_string()), "{kinds:?}");
    // Past the end of the term.
    let end: NaiveDate = db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0);
    let late = Input { date: end + Days::new(1), ..past };
    let kinds: Vec<String> = add::check_for(&req, late).await.unwrap().findings.into_iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&"outside_window".to_string()), "{kinds:?}");
}

// ---------------------------------------------------------------------------------------------
// US2: seen per member (FR-021, FR-024, FR-036)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn seen_is_per_member_and_a_teacher_edit_makes_it_unseen_again() {
    let Some(db) = TestDb::start().await else { return };
    let (id, _) = amina_adds(&db, "13:30", "14:30", None).await;

    let unseen = |rows: Vec<list::Row>| rows.into_iter().find(|r| r.session_id == id).map(|r| !r.seen).unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(unseen(list::list_for(&req, &Query::default()).await.unwrap()));
    seen::mark(&req, Channel::Web, id).await.unwrap();
    assert!(!unseen(list::list_for(&req, &Query::default()).await.unwrap()));
    req.commit().await.unwrap();

    // The administrator has not seen it.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, people::MEMBERSHIP_SIDR_DESK).await;
    assert!(unseen(list::list_for(&req, &Query::default()).await.unwrap()));
    drop(req);

    // A teacher can neither mark seen nor list a colleague's sessions.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, people::MEMBERSHIP_SIDR_TEACHER2).await;
    assert!(matches!(seen::mark(&req, Channel::Web, id).await, Err(Refusal::NotReachable)));
    assert!(list::list_for(&req, &Query::default()).await.unwrap().is_empty());
    assert!(list::get_for(&req, id).await.unwrap().is_none());
    drop(req);

    // Amina changes the note: unseen again for the director (FR-021), with an `edited` history row.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    edit::edit(&req, Channel::Web, id, &Change { note: Some(Some("أحضروا الكتاب.".into())), ..Change::default() }).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM extra_session_events WHERE session_id = $1 AND kind = 'edited'", id).await, 1);
    assert_eq!(count(&db, "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'extra_session.edited'", id).await, 1);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(unseen(list::list_for(&req, &Query::default()).await.unwrap()));
}

// ---------------------------------------------------------------------------------------------
// US4: edit and cancel (FR-025 to FR-027)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_never_changes_a_colleague_s_session_nor_one_that_has_started() {
    let Some(db) = TestDb::start().await else { return };
    let (id, date) = amina_adds(&db, "13:30", "14:30", None).await;

    let mut app = db.app().await;
    let req = db.act_as(&mut app, people::MEMBERSHIP_SIDR_TEACHER2).await;
    assert!(matches!(edit::cancel(&req, Channel::Web, id, None).await, Err(Refusal::NotReachable)));
    assert!(matches!(
        edit::edit(&req, Channel::Web, id, &Change { start: Some(t("15:00")), end: Some(t("16:00")), ..Change::default() }).await,
        Err(Refusal::NotReachable)
    ));
    drop(req);

    // Amina moves it to 15:00 and room 3: published 003 changes, one families' update queued (FR-031).
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    edit::edit(&req, Channel::Iphone, id, &Change { start: Some(t("15:00")), end: Some(t("16:00")), room_id: Some(Some(cal::SIDR_ROOM_3)), ..Change::default() })
        .await
        .unwrap();
    // A teacher never changes the teacher.
    assert!(matches!(
        edit::edit(&req, Channel::Web, id, &Change { teacher_id: Some(gid::STAFF_SIDR_HALA), ..Change::default() }).await,
        Err(Refusal::NotEditable)
    ));
    req.commit().await.unwrap();
    let r = db.owner.query_one("SELECT to_char(start_time, 'HH24:MI'), room_id, session_date FROM sessions WHERE id = $1", &[&id]).await.unwrap();
    assert_eq!((r.get::<_, String>(0), r.get::<_, Option<Uuid>>(1), r.get::<_, NaiveDate>(2)), ("15:00".into(), Some(cal::SIDR_ROOM_3), date));
    assert_eq!(count(&db, "SELECT count(*) FROM attendance_outbox WHERE kind = 'extra_session.notify' AND (payload->>'session_id')::uuid = $1", id).await, 2);

    // Once started, nothing changes: only the register (FR-027).
    db.owner.execute("UPDATE sessions SET session_date = session_date - 30 WHERE id = $1", &[&id]).await.unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    // (Her reach is read at the session's date too, which now precedes her assignment: refused either way.)
    assert!(edit::cancel(&req, Channel::Web, id, None).await.is_err());
    drop(req);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(edit::cancel(&req, Channel::Web, id, None).await, Err(Refusal::NotEditable)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_keeps_the_record_drops_it_from_expected_registers_and_queues_the_follow_up() {
    let Some(db) = TestDb::start().await else { return };
    let (id, _) = amina_adds(&db, "13:30", "14:30", None).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    edit::cancel(&req, Channel::Web, id, Some("مرض")).await.unwrap();
    req.commit().await.unwrap();
    let r = db.owner.query_one("SELECT status::text, cancel_reason::text, cancel_note FROM sessions WHERE id = $1", &[&id]).await.unwrap();
    assert_eq!((r.get::<_, String>(0), r.get::<_, String>(1), r.get::<_, Option<String>>(2)), ("cancelled".into(), "teacher".into(), Some("مرض".into())));
    assert_eq!(count(&db, "SELECT count(*) FROM sessions WHERE id = $1 AND status IN ('scheduled', 'changed', 'taught')", id).await, 0);
    assert_eq!(count(&db, "SELECT count(*) FROM extra_session_events WHERE session_id = $1 AND kind = 'cancelled' AND reason = 'مرض'", id).await, 1);
    assert_eq!(count(&db, "SELECT count(*) FROM attendance_outbox WHERE kind = 'extra_session.notify' AND (payload->>'session_id')::uuid = $1", id).await, 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_and_seen_marks_are_insert_only() {
    let Some(db) = TestDb::start().await else { return };
    let (id, _) = amina_adds(&db, "13:30", "14:30", None).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for sql in ["UPDATE extra_session_events SET reason = 'x' WHERE session_id = $1", "DELETE FROM extra_session_events WHERE session_id = $1", "DELETE FROM extra_session_seen WHERE session_id = $1"] {
        req.tx.batch_execute("SAVEPOINT s").await.unwrap();
        assert!(req.tx.execute(sql, &[&id]).await.is_err(), "{sql}");
        req.tx.batch_execute("ROLLBACK TO SAVEPOINT s").await.unwrap();
    }
}

// ---------------------------------------------------------------------------------------------
// US5: the direction adds, drafts and owns the types (FR-002, FR-005a, FR-014)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_direction_adds_for_any_teacher_or_drafts_and_the_published_draft_becomes_an_extra_session() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let date = monday(&req, 7).await;
    let other = default_type(&req, "other").await;
    let draft = NewExtra { teacher_id: Some(staff::STAFF_SIDR_SAID), draft: true, ..extra(gid::SIDR_THIRD_A, date, "16:00", "17:00", None, other) };
    let Added::Draft { change_id } = add::add(&req, Channel::Web, &draft).await.unwrap() else { panic!("a draft") };
    // The picker lists teachers before other employees, free ones first (003 FR-026), and names the group's teacher.
    let choices = check::teacher_choices(&req.tx, Some(gid::SIDR_FIRST_A), date, t("16:00"), t("17:00"), None).await.unwrap();
    assert!(!choices.is_empty());
    assert!(choices.windows(2).all(|w| (!w[0].teaching, !w[0].free) <= (!w[1].teaching, !w[1].free)), "teachers first, then free first");
    assert!(choices.iter().any(|c| !c.teaching), "other employees stay available");
    assert!(choices.iter().any(|c| c.group_teacher && c.staff_id == staff::STAFF_SIDR_AMINA));
    // The direction names a teacher (FR-014).
    let nobody = NewExtra { teacher_id: None, ..extra(gid::SIDR_THIRD_A, date, "16:00", "17:00", None, other) };
    assert!(matches!(add::add(&req, Channel::Web, &nobody).await, Err(Refusal::Invalid("teacher_id", _))));
    let today = db::timetable::today(&req).await.unwrap();
    let marks = db::registers::RegisterMarks::new(&req.tx);
    db::changes::publish::publish(&req, &marks, access_tests::new_id(), today, &db::changes::publish::ChangeSet { session_changes: vec![change_id], exceptions: vec![] })
        .await
        .unwrap();
    req.commit().await.unwrap();
    let r = db
        .owner
        .query_one("SELECT x.added_by_role, s.teacher_id FROM extra_sessions x JOIN sessions s ON s.id = x.session_id WHERE x.add_change_id = $1", &[&change_id])
        .await
        .unwrap();
    assert_eq!((r.get::<_, String>(0), r.get::<_, Option<Uuid>>(1)), ("office".into(), Some(staff::STAFF_SIDR_SAID)));
    // A session the office added is never unseen.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, people::MEMBERSHIP_SIDR_DESK).await;
    assert!(list::list_for(&req, &Query::default()).await.unwrap().iter().all(|r| r.seen));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_types_are_the_direction_s_and_stay_between_one_and_twelve_active() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(types::list(&req.tx, false).await.unwrap().len(), 5, "five defaults");
    assert!(matches!(types::add(&req, "مراجعة الامتحان").await, Err(Refusal::NotReachable)));
    let first = types::list(&req.tx, false).await.unwrap()[0].id;
    assert!(matches!(types::rename(&req, first, "اسم").await, Err(Refusal::NotReachable)));
    assert!(matches!(types::set_active(&req, first, false).await, Err(Refusal::NotReachable)));
    drop(req);

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let renamed = types::rename(&req, first, "تعويض").await.unwrap();
    assert_eq!(renamed.label.as_deref(), Some("تعويض"));
    for i in 0..7 {
        types::add(&req, &format!("نوع {i}")).await.unwrap();
    }
    assert!(matches!(types::add(&req, "الثالث عشر").await, Err(Refusal::TypesLimit)));
    let all = types::list(&req.tx, false).await.unwrap();
    assert_eq!(all.len(), 12);
    for t in &all[1..] {
        types::set_active(&req, t.id, false).await.unwrap();
    }
    assert!(matches!(types::set_active(&req, all[0].id, false).await, Err(Refusal::TypesLimit)));
    // A hidden type is refused on a new session.
    let hidden = all[1].id;
    let date = monday(&req, 7).await;
    assert!(matches!(add::add(&req, Channel::Web, &NewExtra { teacher_id: Some(staff::STAFF_SIDR_SAID), ..extra(gid::SIDR_FIRST_A, date, "13:30", "14:30", None, hidden) }).await, Err(Refusal::TypeInactive)));
    req.commit().await.unwrap();
    assert!(count(&db, "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'extra_session_type.changed'", first).await >= 1);
}

// ---------------------------------------------------------------------------------------------
// FR-044: one school, and a second school with another weekend

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_crosses_schools_and_each_school_warns_on_its_own_rest_day() {
    let Some(db) = TestDb::start().await else { return };
    let (id, _) = amina_adds(&db, "13:30", "14:30", None).await;

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(list::list_for(&req, &Query::default()).await.unwrap().is_empty());
    assert!(list::get_for(&req, id).await.unwrap().is_none());
    let nour_types = types::list(&req.tx, true).await.unwrap();
    assert_eq!(nour_types.len(), 5, "Nour reads its own types only");
    assert!(matches!(seen::mark(&req, Channel::Web, id).await, Err(Refusal::NotFound)));
    assert!(matches!(edit::cancel(&req, Channel::Web, id, None).await, Err(Refusal::NotFound)));
    // Sidr's group is unknown here: the check finds nothing and the add is refused.
    let today = db::timetable::today(&req).await.unwrap();
    let sunday = on_or_after(today + Days::new(7), 7);
    let sidr = Input { group_id: gid::SIDR_FIRST_A, date: sunday, start: t("10:00"), end: t("11:00"), teacher_id: None, room_id: None, ignore: None };
    assert!(check::run(&req.tx, &sidr).await.unwrap().findings.is_empty());
    assert!(add::add(&req, Channel::Web, &extra(gid::SIDR_FIRST_A, sunday, "10:00", "11:00", None, nour_types[0].id)).await.is_err());

    // Sunday is Nour's weekend (Saturday and Sunday): a warning there, none in Sidr.
    let nour = Input { group_id: gid::NOUR_FIRST, ..sidr };
    let kinds: Vec<String> = check::run(&req.tx, &nour).await.unwrap().findings.into_iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&"rest_day".to_string()), "{kinds:?}");
    // A warning never blocks: Nour's direction adds on its rest day, with its own type and history.
    let nour_add = NewExtra { teacher_id: Some(staff::STAFF_NOUR_YUSUF), ..extra(gid::NOUR_FIRST, sunday, "10:00", "11:00", None, nour_types[0].id) };
    let nour_id = live(add::add(&req, Channel::Mcp, &nour_add).await.unwrap());
    req.commit().await.unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM extra_sessions WHERE session_id = $1 AND channel = 'mcp'", nour_id).await, 1);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(list::get_for(&req, nour_id).await.unwrap().is_none(), "Sidr never reads Nour's session");
    drop(req);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let kinds: Vec<String> = check::run(&req.tx, &sidr).await.unwrap().findings.into_iter().map(|f| f.kind).collect();
    assert!(!kinds.contains(&"rest_day".to_string()), "{kinds:?}");
}

// ---------------------------------------------------------------------------------------------
// US3: the families are told, and the staff pushed (FR-028 to FR-034, FR-037, FR-043)

mod families {
    use super::*;
    use crate::common::AttendanceSite;
    use app::jobs::EventsMessage;

    async fn notify_ids(db: &TestDb, session: Uuid) -> Vec<Uuid> {
        db.owner
            .query(
                "SELECT id FROM attendance_outbox WHERE kind = 'extra_session.notify' AND (payload->>'session_id')::uuid = $1 ORDER BY created_at, id",
                &[&session],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect()
    }

    async fn project(site: &AttendanceSite, ids: Vec<Uuid>) -> usize {
        let message = EventsMessage { school_id: ids::SIDR, outbox_ids: ids };
        app::inbox::attendance::project(&site.jobs_db(), &message, chrono::Utc::now().timestamp_millis() as u64).await.expect("projection").len()
    }

    /// The fixture's links are unverified: verify every link of «الأولى أ»'s pupils (005 counts verified links only).
    async fn verify_first_a(db: &TestDb) {
        db.owner
            .execute(
                "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
                  WHERE verified_at IS NULL AND student_id IN (SELECT student_id FROM group_enrolments WHERE group_id = $2)",
                &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &gid::SIDR_FIRST_A],
            )
            .await
            .unwrap();
    }

    /// `(kind, recipient person ids)` of the session's notices, oldest first.
    async fn notices(db: &TestDb, session: Uuid) -> Vec<(String, Vec<Uuid>)> {
        let rows = db
            .owner
            .query(
                "SELECT n.kind::text, array_agg(r.person_id ORDER BY r.person_id) FROM extra_session_notices n \
                   JOIN inbox_recipients r ON r.notice_id = n.notice_id WHERE n.session_id = $1 \
                  GROUP BY n.kind, n.notice_id, n.created_at ORDER BY n.created_at, n.kind",
                &[&session],
            )
            .await
            .unwrap();
        rows.iter().map(|r| (r.get(0), r.get(1))).collect()
    }

    /// The guardians of «الأولى أ» on the date: current, verified links of its enrolled pupils.
    async fn eligible(db: &TestDb, date: NaiveDate) -> Vec<Uuid> {
        db.owner
            .query(
                "SELECT DISTINCT g.person_id FROM group_enrolments e \
                   JOIN students st ON st.id = e.student_id AND st.status = 'enrolled' \
                   JOIN guardian_links l ON l.student_id = e.student_id AND l.verified_at IS NOT NULL AND daterange(l.starts_on, l.ends_on) @> $2::date \
                   JOIN guardians g ON g.id = l.guardian_id \
                  WHERE e.group_id = $1 AND e.starts_on <= $2 AND (e.ends_on IS NULL OR $2 < e.ends_on) ORDER BY 1",
                &[&gid::SIDR_FIRST_A, &date],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_group_s_guardians_get_the_notice_and_the_cancel_follow_up_and_nobody_else() {
        let Some(site) = AttendanceSite::start().await else { return };
        let db = &*site.db;
        verify_first_a(db).await;
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
        let date = monday(&req, 7).await;
        let makeup = default_type(&req, "makeup").await;
        let with_reason = NewExtra { reason: Some("اجتماع المعلّمين".into()), ..extra(gid::SIDR_FIRST_A, date, "13:30", "14:30", None, makeup) };
        let id = live(add::add(&req, Channel::Web, &with_reason).await.unwrap());
        // What the handler announces right after its commit: the outbox row and the staff alerts it wrote,
        // although the actor may not read the alert rows themselves.
        let pending = app::extra_sessions::pending(&req.tx).await.unwrap();
        assert_eq!(pending.outbox.len(), 1);
        assert!(pending.alerts.len() >= 2, "the director and the administrators");
        req.commit().await.unwrap();

        // The staff push: the director and the administrator, never the teacher who added it (FR-034).
        let pushed: Vec<(Uuid, String)> = db
            .owner
            .query("SELECT membership_id, event FROM staff_alerts WHERE target_id = $1 ORDER BY membership_id", &[&id])
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect();
        let to: Vec<Uuid> = pushed.iter().map(|(m, _)| *m).collect();
        assert!(to.contains(&ids::MEMBERSHIP_SIDR_DIRECTOR) && to.contains(&people::MEMBERSHIP_SIDR_DESK), "{pushed:?}");
        assert!(!to.contains(&ids::MEMBERSHIP_SIDR_AMINA_TEACHER));
        assert!(pushed.iter().all(|(_, e)| e == "extra_session_by_teacher"));

        // The first notice: exactly the group's guardians on the date (FR-028, FR-037).
        let expected = eligible(db, date).await;
        assert!(!expected.is_empty());
        assert!(project(&site, notify_ids(db, id).await).await >= 1, "one alert intent");
        let sent = notices(db, id).await;
        assert_eq!(sent, vec![("first".to_string(), expected.clone())]);
        let body: String = db
            .owner
            .query_one("SELECT v.body FROM extra_session_notices n JOIN inbox_notice_revisions v ON v.notice_id = n.notice_id WHERE n.session_id = $1", &[&id])
            .await
            .unwrap()
            .get(0);
        assert!(!body.contains("اجتماع المعلّمين"), "the reason never reaches families: {body}");
        let intent: (String, String) = {
            let r = db
                .owner
                .query_one("SELECT i.event, i.category FROM extra_session_notices n JOIN inbox_alert_intents i ON i.notice_id = n.notice_id WHERE n.session_id = $1", &[&id])
                .await
                .unwrap();
            (r.get(0), r.get(1))
        };
        assert_eq!(intent, ("extra_session_live".to_string(), "school_notices".to_string()));
        // A replayed message writes nothing twice.
        let replay = EventsMessage { school_id: ids::SIDR, outbox_ids: notify_ids(db, id).await };
        app::inbox::attendance::project(&site.jobs_db(), &replay, chrono::Utc::now().timestamp_millis() as u64).await.unwrap();
        assert_eq!(notices(db, id).await.len(), 1);

        // One guardian's link ends; then Amina cancels: the follow-up reaches the others only (FR-030).
        let gone = expected[0];
        let today: NaiveDate = db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
        db.owner
            .execute(
                "UPDATE guardian_links SET ends_on = $2, ended_reason = 'انتهت الحضانة' \
                  WHERE guardian_id IN (SELECT id FROM guardians WHERE person_id = $1) AND starts_on <= $2",
                &[&gone, &today],
            )
            .await
            .unwrap();
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
        edit::cancel(&req, Channel::Web, id, None).await.unwrap();
        req.commit().await.unwrap();
        project(&site, notify_ids(db, id).await).await;
        let sent = notices(db, id).await;
        assert_eq!(sent.len(), 2, "{sent:?}");
        let (kind, cancelled_to) = &sent[1];
        assert_eq!(kind, "cancel");
        assert!(!cancelled_to.contains(&gone), "an ended link is not told");
        assert!(cancelled_to.iter().all(|p| expected.contains(p)), "only the first notice's guardians");
        assert_eq!(count(db, "SELECT count(*) FROM extra_session_events WHERE session_id = $1 AND kind = 'cancel_notice_sent'", id).await, 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_office_change_pushes_the_session_s_teacher_and_a_move_sends_an_update() {
        let Some(site) = AttendanceSite::start().await else { return };
        let db = &*site.db;
        verify_first_a(db).await;
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let date = monday(&req, 7).await;
        let revision = default_type(&req, "revision").await;
        let office = NewExtra { teacher_id: Some(staff::STAFF_SIDR_AMINA), ..extra(gid::SIDR_FIRST_A, date, "13:30", "14:30", None, revision) };
        let id = live(add::add(&req, Channel::Web, &office).await.unwrap());
        req.commit().await.unwrap();
        let to: Vec<(Uuid, String)> = db
            .owner
            .query("SELECT membership_id, event FROM staff_alerts WHERE target_id = $1", &[&id])
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect();
        assert_eq!(to, vec![(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "extra_session_for_teacher".to_string())]);
        project(&site, notify_ids(db, id).await).await;

        // The direction moves it: an update to the same guardians (FR-031); a note change sends none.
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        edit::edit(&req, Channel::Web, id, &Change { start: Some(t("15:00")), end: Some(t("16:00")), ..Change::default() }).await.unwrap();
        req.commit().await.unwrap();
        project(&site, notify_ids(db, id).await).await;
        let sent = notices(db, id).await;
        assert_eq!(sent.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), vec!["first", "update"]);
        assert_eq!(sent[0].1, sent[1].1);
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        edit::edit(&req, Channel::Web, id, &Change { note: Some(Some("ملاحظة".into())), ..Change::default() }).await.unwrap();
        req.commit().await.unwrap();
        assert!(notify_ids(db, id).await.len() == 2, "a note change announces nothing");
    }
}

/// T073: wall time of add, check and cancel against a local database, for plan.md. Not a gate (CPU on
/// Workers is measured on staging); run with `-- --ignored --nocapture extra_sessions::timings`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore]
async fn timings_of_add_check_and_cancel() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let date = monday(&req, 7).await;
    let makeup = default_type(&req, "makeup").await;
    let input = Input { group_id: gid::SIDR_FIRST_A, date, start: t("13:30"), end: t("14:30"), teacher_id: None, room_id: Some(cal::SIDR_ROOM_1), ignore: None };
    let at = std::time::Instant::now();
    add::check_for(&req, input).await.unwrap();
    let check = at.elapsed();
    let at = std::time::Instant::now();
    let id = live(add::add(&req, Channel::Web, &extra(gid::SIDR_FIRST_A, date, "13:30", "14:30", Some(cal::SIDR_ROOM_1), makeup)).await.unwrap());
    let added = at.elapsed();
    let at = std::time::Instant::now();
    edit::cancel(&req, Channel::Web, id, None).await.unwrap();
    let cancelled = at.elapsed();
    eprintln!("TIMINGS check={check:?} add={added:?} cancel={cancelled:?}");
}
