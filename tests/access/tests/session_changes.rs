//! One-off session changes, cancels, restores, holidays and their publication (feature 003 US5 T091; FR-014 to
//! FR-016, SC-002; quickstart V2, V13, V15; research R5, R7, R16).
//!
//! A published room change pins only the room, and a later regular timetable leaves the pin alone; a cancel is
//! never resurrected by reconcile and restore or reinstate clear only a cancel of the reason given; reasons are 3
//! to 500 characters and a time change needs a session that has not started; a clash at publish is caught by the
//! deferred constraints and nothing is half applied; a taught or locked session is refused and the trigger rejects
//! a direct update; the stubbed `RegisterMarksPort` says no marks, a fake saying yes proves the refusal; the
//! holiday of US1 scenario 2 leaves no scheduled session on its dates and withdrawing it returns what it cancelled
//! (and never what the office cancelled); each publish writes one `changes` publication and one audit event per
//! change with its reason.

use std::collections::BTreeMap;

use access_tests::timetable::{draft, on_or_after, publish, run_windows, t};
use access_tests::{TestDb, new_id};
use chrono::{Duration, NaiveDate};
use db::changes::drafts::{self, NewChange};
use db::changes::exceptions;
use db::changes::publish::{self as changes_publish, ChangeSet};
use db::changes::{Kind, actions};
use db::context::Request;
use db::registers::RegisterMarks;
use db::sessions::CancelReason;
use db::timetable::slots::{self, SlotChange};
use db::timetable::{Refusal, today};
use domain::ports::{PortError, RegisterMarksPort};
use domain::timetable::Kind as TtKind;
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use uuid::Uuid;

/// A register-marks port that says every session has marks (what feature 004 will answer for a marked one).
struct HasMarks;

impl RegisterMarksPort for HasMarks {
    async fn has_marks(&self, _session_id: Uuid) -> Result<bool, PortError> {
        Ok(true)
    }
}

/// Sidr's week (see `access_tests::timetable::published_sidr_week`).
async fn published_week(db: &TestDb, from_offset: i64) -> (Uuid, BTreeMap<&'static str, Uuid>, NaiveDate, NaiveDate) {
    access_tests::timetable::published_sidr_week(db, from_offset).await
}

async fn session_id(db: &TestDb, key: Uuid, date: NaiveDate) -> Uuid {
    db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&key, &date]).await.unwrap().get(0)
}

/// `(status, room, overridden, start_time)` of a session.
async fn state(db: &TestDb, id: Uuid) -> (String, Option<Uuid>, Vec<String>, String) {
    let r = db
        .owner
        .query_one("SELECT status::text, room_id, overridden::text[], to_char(start_time, 'HH24:MI') FROM sessions WHERE id = $1", &[&id])
        .await
        .unwrap();
    (r.get(0), r.get(1), r.get(2), r.get(3))
}

/// Sessions of Sidr on a date that count towards expected attendance (FR-015).
async fn expected(db: &TestDb, day: NaiveDate) -> i64 {
    db.owner
        .query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND session_date = $2 AND status IN ('scheduled', 'changed', 'taught')", &[&ids::SIDR, &day])
        .await
        .unwrap()
        .get(0)
}

fn change(kind: Kind, session: Option<Uuid>, reason: &str) -> NewChange {
    NewChange { id: new_id(), kind, session_id: session, reason: reason.to_string(), room_id: None, times: None, teacher_id: None, group_id: None, session_date: None }
}

fn room(session: Uuid, room: Option<Uuid>) -> NewChange {
    NewChange { room_id: Some(room), ..change(Kind::Room, Some(session), "الغرفة مشغولة بنشاط آخر") }
}

async fn publish_changes(req: &Request<'_>, marks: &impl RegisterMarksPort, changes: &[Uuid], exceptions: &[Uuid]) -> Result<changes_publish::Applied, Refusal> {
    let today_ = today(req).await.unwrap();
    let set = ChangeSet { session_changes: changes.to_vec(), exceptions: exceptions.to_vec() };
    changes_publish::publish(req, marks, new_id(), today_, &set).await
}

// ---------------------------------------------------------------------------------------------
// FR-014: a room change pins only the room

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_published_room_change_pins_only_the_room_and_a_later_regular_timetable_leaves_the_pin_alone() {
    let Some(db) = TestDb::start().await else { return };
    let (regular, keys, from, today_) = published_week(&db, 7).await;
    let d2 = on_or_after(from + Duration::days(7), 1);
    let d3 = d2 + Duration::days(7);
    let sid = session_id(&db, keys["first_mon"], d2).await;
    let next = session_id(&db, keys["first_mon"], d3).await;
    let usual_room = state(&db, sid).await.1;
    assert_eq!(usual_room, Some(cal::SIDR_ROOM_1));

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let drafted = drafts::create(&req, &RegisterMarks::new(&req.tx), &room(sid, Some(cal::SIDR_ROOM_3))).await.unwrap();
    assert_eq!(drafted.status, "draft");
    assert_eq!(state(&db, sid).await.0, "scheduled", "a draft touches no session");
    let applied = publish_changes(&req, &RegisterMarks::new(&req.tx), &[drafted.id], &[]).await.unwrap();
    assert_eq!(applied.publication.kind, "changes");
    req.commit().await.unwrap();

    let (status, room_now, pinned, start) = state(&db, sid).await;
    assert_eq!((status.as_str(), room_now, pinned, start.as_str()), ("changed", Some(cal::SIDR_ROOM_3), vec!["room".to_string()], "08:00"));
    let (status_next, room_next, pinned_next, _) = state(&db, next).await;
    assert_eq!((status_next.as_str(), room_next, pinned_next.is_empty()), ("scheduled", Some(cal::SIDR_ROOM_1), true), "the next Monday shows the usual room");
    let before: serde_json::Value = db.owner.query_one("SELECT applied_before FROM session_changes WHERE id = $1", &[&drafted.id]).await.unwrap().get(0);
    assert_eq!(before["room_id"], cal::SIDR_ROOM_1.to_string(), "applied_before keeps the previous value");

    // A later regular timetable moves the room and the time of that slot; the pin keeps the room only.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let from2 = from + Duration::days(7);
    let second = draft(&req, today_, TtKind::Regular, "الجدول الجديد", from2, None, Some(regular)).await;
    let slot = slots::list(&req.tx, second.id, second.effective_from).await.unwrap().into_iter().find(|s| s.slot_key == keys["first_mon"]).unwrap();
    slots::update(
        &req,
        today_,
        slot.id,
        slot.revision,
        &SlotChange { start_time: Some(t("09:00")), end_time: Some(t("10:00")), room_id: Some(Some(cal::SIDR_ROOM_2)), ..Default::default() },
        (new_id(), new_id()),
    )
    .await
    .unwrap();
    publish(&req, second.id, today_).await;
    req.commit().await.unwrap();
    let end: NaiveDate = db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0);
    run_windows(&db, ids::SIDR, from2, end).await;

    let (status, room_now, pinned, start) = state(&db, sid).await;
    assert_eq!(room_now, Some(cal::SIDR_ROOM_3), "the pinned room stays");
    assert_eq!((status.as_str(), pinned, start.as_str()), ("changed", vec!["room".to_string()], "09:00"), "the unpinned time follows the new timetable");
    let (_, room_next, _, start_next) = state(&db, next).await;
    assert_eq!((room_next, start_next.as_str()), (Some(cal::SIDR_ROOM_2), "09:00"), "an unpinned session follows the new timetable");
}

// ---------------------------------------------------------------------------------------------
// FR-015: cancel, restore, reinstate

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_leaves_expected_attendance_is_never_resurrected_and_restore_clears_only_its_own_reason() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, _) = published_week(&db, 7).await;
    let day = on_or_after(from + Duration::days(7), 7);
    let sid = session_id(&db, keys["first_sun"], day).await;
    let other = session_id(&db, keys["second_sun"], day).await;
    let before = expected(&db, day).await;

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let drafted = drafts::create(&req, &RegisterMarks::new(&req.tx), &change(Kind::Cancel, Some(sid), "المعلّمة في مهمة رسمية")).await.unwrap();
    publish_changes(&req, &RegisterMarks::new(&req.tx), &[drafted.id], &[]).await.unwrap();
    req.commit().await.unwrap();
    let (reason, note): (String, Option<String>) = {
        let r = db.owner.query_one("SELECT cancel_reason::text, cancel_note FROM sessions WHERE id = $1", &[&sid]).await.unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!((reason.as_str(), note.as_deref()), ("office", Some("المعلّمة في مهمة رسمية")));
    assert_eq!(expected(&db, day).await, before - 1, "a cancelled session leaves the expected attendance");

    // Reconcile never resurrects an office cancel.
    let end: NaiveDate = db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0);
    run_windows(&db, ids::SIDR, from, end).await;
    assert_eq!(state(&db, sid).await.0, "cancelled");
    assert_eq!(state(&db, other).await.0, "scheduled");

    // Reinstate clears only a cancel of the reason it is given.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(db::sessions::reinstate(&req, sid, CancelReason::TeacherAbsence).await, Err(Refusal::SessionNotEditable)));
    assert!(matches!(db::sessions::reinstate(&req, other, CancelReason::Office).await, Err(Refusal::SessionNotEditable)), "a session that is not cancelled");
    let restore = drafts::create(&req, &RegisterMarks::new(&req.tx), &change(Kind::Restore, Some(sid), "عادت المعلّمة")).await.unwrap();
    publish_changes(&req, &RegisterMarks::new(&req.tx), &[restore.id], &[]).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(state(&db, sid).await.0, "scheduled");
    assert_eq!(expected(&db, day).await, before);
}

// ---------------------------------------------------------------------------------------------
// Reasons and what a draft needs

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reason_is_three_to_five_hundred_characters_and_a_field_change_needs_a_session_that_has_not_started() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, today_) = published_week(&db, 7).await;
    let day = on_or_after(from + Duration::days(7), 7);
    let sid = session_id(&db, keys["first_sun"], day).await;

    // The reason: the application rule first, then the database's own CHECK.
    for bad in ["", "ab", &"س".repeat(501)] {
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let form = app::changes::ChangeForm { kind: "cancel".into(), session_id: sid.to_string(), reason: bad.to_string(), ..Default::default() };
        assert!(matches!(app::changes::draft(&req, new_id(), &form).await, Err(app::timetable::Failed::Refused(app::calendar::Refused::Invalid(_)))), "{} characters", bad.chars().count());
    }
    let owner_insert = db
        .owner
        .execute(
            "INSERT INTO session_changes (id, school_id, kind, session_id, reason, created_by) VALUES (app.uuid_v7(), $1, 'cancel', $2, 'ab', $3)",
            &[&ids::SIDR, &sid, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await;
    assert!(owner_insert.is_err(), "the database refuses a reason of two characters too");
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let good = app::changes::ChangeForm { kind: "cancel".into(), session_id: sid.to_string(), reason: "abc".into(), ..Default::default() };
    app::changes::draft(&req, new_id(), &good).await.expect("three characters are enough");

    // A time change needs a session dated today or later that has not started: yesterday's is refused.
    let past = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source) \
             VALUES ($1, $2, $3, $4, '07:00', '08:00', NULL, NULL, 'one_off')",
            &[&past, &ids::SIDR, &gid::SIDR_THIRD_A, &(today_ - Duration::days(1))],
        )
        .await
        .unwrap();
    let mut time = change(Kind::Time, Some(past), "تأخير الحصة");
    time.times = Some((t("09:00"), t("10:00")));
    assert!(matches!(drafts::create(&req, &RegisterMarks::new(&req.tx), &time).await, Err(Refusal::SessionNotEditable)));
    // A cancel of a past session that was never taught is allowed (research R5).
    let cancel = drafts::create(&req, &RegisterMarks::new(&req.tx), &change(Kind::Cancel, Some(past), "لم تعقد الحصة")).await.unwrap();
    publish_changes(&req, &RegisterMarks::new(&req.tx), &[cancel.id], &[]).await.unwrap();
    assert_eq!(state_in(&req, past).await, "cancelled");

    // A teacher change needs a staff member active on the session's date: Khaled's stint ends before it.
    drop(req);
    db.owner
        .execute("UPDATE staff SET ends_on = $2, ended_reason = 'اختبار' WHERE id = $1", &[&staff::STAFF_SIDR_KHALED, &(day - Duration::days(1))])
        .await
        .unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut teacher = change(Kind::Teacher, Some(sid), "تكليف معلّم آخر");
    teacher.teacher_id = Some(Some(staff::STAFF_SIDR_KHALED));
    assert!(matches!(drafts::create(&req, &RegisterMarks::new(&req.tx), &teacher).await, Err(Refusal::TeacherInactive)));
    teacher.teacher_id = Some(Some(gid::STAFF_SIDR_HALA));
    // Hala teaches the second group at the same time: a draft is allowed, the clash is for the publish to catch.
    drafts::create(&req, &RegisterMarks::new(&req.tx), &teacher).await.expect("an active teacher is accepted");
}

async fn state_in(req: &Request<'_>, id: Uuid) -> String {
    req.tx.query_one("SELECT status::text FROM sessions WHERE id = $1", &[&id]).await.unwrap().get(0)
}

// ---------------------------------------------------------------------------------------------
// A clash at publish: nothing half applied

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_clash_at_publish_is_caught_and_nothing_is_half_applied() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, _) = published_week(&db, 7).await;
    let day = on_or_after(from + Duration::days(7), 7);
    let first = session_id(&db, keys["first_sun"], day).await;
    let third = session_id(&db, keys["third_sun"], day).await;
    let second = session_id(&db, keys["second_sun"], day).await;

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // A harmless change, and a time change that puts the third group in the first group's room, with the same teacher.
    let harmless = drafts::create(&req, &RegisterMarks::new(&req.tx), &room(second, Some(cal::SIDR_ROOM_3))).await.unwrap();
    let mut clash = change(Kind::Time, Some(third), "تقديم الحصة");
    clash.times = Some((t("08:30"), t("09:30")));
    let clash = drafts::create(&req, &RegisterMarks::new(&req.tx), &clash).await.unwrap();
    req.commit().await.unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let refused = publish_changes(&req, &RegisterMarks::new(&req.tx), &[harmless.id, clash.id], &[]).await;
    assert!(matches!(refused, Err(Refusal::SlotClash(_))), "{refused:?}");
    drop(req);

    // Nothing was applied: the harmless change did not take effect either, and both are still drafts.
    assert_eq!(state(&db, second).await.1, Some(cal::SIDR_ROOM_2));
    assert_eq!(state(&db, third).await.3, "10:00");
    let statuses: Vec<String> = db
        .owner
        .query("SELECT status::text FROM session_changes WHERE id = ANY ($1) ORDER BY id", &[&vec![harmless.id, clash.id]])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(statuses, ["draft", "draft"]);
    let publications: i64 = db.owner.query_one("SELECT count(*) FROM timetable_publications WHERE kind = 'changes'", &[]).await.unwrap().get(0);
    assert_eq!(publications, 0, "the refused publish left no publication");
    let _ = first;
}

// ---------------------------------------------------------------------------------------------
// V15: taught or locked sessions and the trigger

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_taught_or_locked_session_is_refused_and_the_trigger_rejects_a_direct_update() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, _) = published_week(&db, 7).await;
    let day = on_or_after(from + Duration::days(7), 7);
    let taught = session_id(&db, keys["first_sun"], day).await;
    let locked = session_id(&db, keys["third_sun"], day).await;

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // 004 locks a session when its register is first created and marks it taught when it is submitted.
    req.tx.query_one("SELECT app.lock_session($1, true)", &[&taught]).await.unwrap();
    req.tx.query_one("SELECT app.lock_session($1, false)", &[&locked]).await.unwrap();
    for (id, what) in [(taught, "taught"), (locked, "locked")] {
        assert!(matches!(drafts::create(&req, &RegisterMarks::new(&req.tx), &room(id, Some(cal::SIDR_ROOM_3))).await, Err(Refusal::SessionNotEditable)), "{what}: room");
        assert!(matches!(drafts::create(&req, &RegisterMarks::new(&req.tx), &change(Kind::Cancel, Some(id), "إلغاء حصة")).await, Err(Refusal::SessionNotEditable)), "{what}: cancel");
        assert!(matches!(db::sessions::cancel(&req, &RegisterMarks::new(&req.tx), id, CancelReason::Office, Some("سبب")).await, Err(Refusal::SessionNotEditable)), "{what}: db::sessions::cancel");
    }
    // The database says the same to anyone, in SQL: a direct update of a taught session is rejected by the trigger.
    req.tx.batch_execute("SAVEPOINT direct").await.unwrap();
    let direct = req.tx.execute("UPDATE sessions SET room_id = $2 WHERE id = $1", &[&taught, &cal::SIDR_ROOM_3]).await;
    assert!(direct.is_err(), "the trigger rejects a direct update of a taught session");
    req.tx.batch_execute("ROLLBACK TO SAVEPOINT direct").await.unwrap();
    let status_change = req.tx.execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'office' WHERE id = $1", &[&taught]).await;
    assert!(status_change.is_err(), "a taught session cannot leave `taught`");
}

// ---------------------------------------------------------------------------------------------
// The marks port

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_stubbed_marks_port_says_no_and_a_fake_port_proves_the_refusal() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, _) = published_week(&db, 7).await;
    let day = on_or_after(from + Duration::days(7), 7);
    let sid = session_id(&db, keys["first_sun"], day).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // Until 004 `session_has_marks` is never raised through the stub.
    let ok = drafts::create(&req, &RegisterMarks::new(&req.tx), &change(Kind::Cancel, Some(sid), "إلغاء الحصة")).await.unwrap();
    // With a port that says the session has marks, the draft, the publish and `cancel` are refused.
    assert!(matches!(drafts::create(&req, &HasMarks, &change(Kind::Cancel, Some(sid), "إلغاء الحصة")).await, Err(Refusal::SessionHasMarks)));
    assert!(matches!(db::sessions::cancel(&req, &HasMarks, sid, CancelReason::Office, Some("سبب")).await, Err(Refusal::SessionHasMarks)));
    assert!(matches!(publish_changes(&req, &HasMarks, &[ok.id], &[]).await, Err(Refusal::SessionHasMarks)));
}

// ---------------------------------------------------------------------------------------------
// V2: the holiday, and its withdrawal

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn publishing_a_holiday_leaves_no_session_on_its_dates_and_withdrawing_it_returns_only_what_it_cancelled() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, _, today_) = published_week(&db, 0).await;
    let (starts, ends): (NaiveDate, NaiveDate) = {
        let r = db.owner.query_one("SELECT starts_on, ends_on FROM calendar_exceptions WHERE id = $1", &[&cal::SIDR_HOLIDAY_DRAFT]).await.unwrap();
        (r.get(0), r.get(1))
    };
    // Two sessions inside the holiday: the office cancels the first before the holiday, which must not bring it back.
    let inside: Vec<Uuid> = db
        .owner
        .query(
            "SELECT id FROM sessions WHERE school_id = $1 AND session_date >= $2 AND session_date < $3 AND status = 'scheduled' ORDER BY session_date, start_time, id LIMIT 2",
            &[&ids::SIDR, &starts, &ends],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(inside.len(), 2);
    let (office_cancelled, covered) = (inside[0], inside[1]);
    let _ = &keys;

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let cancel = drafts::create(&req, &RegisterMarks::new(&req.tx), &change(Kind::Cancel, Some(office_cancelled), "المعلّمة مريضة")).await.unwrap();
    publish_changes(&req, &RegisterMarks::new(&req.tx), &[cancel.id], &[]).await.unwrap();
    // The seeded draft holiday is published on its own, with a publication of kind `changes`.
    let applied = publish_changes(&req, &RegisterMarks::new(&req.tx), &[], &[cal::SIDR_HOLIDAY_DRAFT]).await.unwrap();
    assert_eq!(applied.publication.kind, "changes");
    assert!(applied.sessions.cancelled > 0);
    let publication = applied.publication.id;
    req.commit().await.unwrap();
    let end: NaiveDate = db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0);
    run_windows(&db, ids::SIDR, today_, end).await;

    let live: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM sessions WHERE school_id = $1 AND session_date >= $2 AND session_date < $3 AND status IN ('scheduled', 'changed')",
            &[&ids::SIDR, &starts, &ends],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(live, 0, "V2: no scheduled or changed session on the holiday's dates");
    let by_reason: Vec<(String, String)> = db
        .owner
        .query(
            "SELECT status::text, coalesce(cancel_reason::text, '') FROM sessions WHERE id = ANY ($1) ORDER BY id",
            &[&{
                let mut v = vec![office_cancelled, covered];
                v.sort();
                v
            }],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert!(by_reason.contains(&("cancelled".to_string(), "office".to_string())) && by_reason.contains(&("cancelled".to_string(), "holiday".to_string())), "{by_reason:?}");
    let row: (String, Uuid) = {
        let r = db.owner.query_one("SELECT status::text, publication_id FROM calendar_exceptions WHERE id = $1", &[&cal::SIDR_HOLIDAY_DRAFT]).await.unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(row, ("published".to_string(), publication));

    // Withdrawing the published exception lets reconcile restore what it cancelled, not what the office cancelled.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let done = exceptions::withdraw(&req, cal::SIDR_HOLIDAY_DRAFT, new_id(), today_, "أُلغيت العطلة").await.unwrap();
    assert!(done.sessions.updated > 0, "{:?}", done.sessions);
    req.commit().await.unwrap();
    run_windows(&db, ids::SIDR, today_, end).await;
    assert_eq!(state(&db, covered).await.0, "scheduled", "the holiday's cancel is lifted");
    assert_eq!(state(&db, office_cancelled).await.0, "cancelled", "the office's cancel stays");
    let still_cancelled_by_holiday: i64 = db
        .owner
        .query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND cancel_reason IN ('holiday', 'closure')", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(still_cancelled_by_holiday, 0);
}

// ---------------------------------------------------------------------------------------------
// R16: the publication row and the audit trail

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_publish_writes_one_changes_publication_and_an_audit_event_per_change_with_its_reason() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, _) = published_week(&db, 7).await;
    let day = on_or_after(from + Duration::days(7), 7);
    let a = session_id(&db, keys["first_sun"], day).await;
    let b = session_id(&db, keys["third_sun"], day).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let first = drafts::create(&req, &RegisterMarks::new(&req.tx), &room(a, Some(cal::SIDR_ROOM_3))).await.unwrap();
    let second = drafts::create(&req, &RegisterMarks::new(&req.tx), &change(Kind::Cancel, Some(b), "سبب الإلغاء المكتوب")).await.unwrap();
    let before: i64 = req.tx.query_one("SELECT count(*) FROM timetable_publications WHERE kind = 'changes'", &[]).await.unwrap().get(0);
    let applied = publish_changes(&req, &RegisterMarks::new(&req.tx), &[first.id, second.id], &[]).await.unwrap();
    let after: i64 = req.tx.query_one("SELECT count(*) FROM timetable_publications WHERE kind = 'changes'", &[]).await.unwrap().get(0);
    assert_eq!(after, before + 1, "one publication for the whole set");
    assert_eq!((applied.sessions.updated, applied.sessions.cancelled), (1, 1));
    assert!(applied.groups.len() == 2 && !applied.teachers.is_empty());
    let events: Vec<(String, String, Option<String>, serde_json::Value)> = req
        .tx
        .query("SELECT action, entity_type, reason, changes FROM audit_events WHERE request_id = $1 ORDER BY action, reason", &[&req.request_id])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
        .collect();
    let published: Vec<_> = events.iter().filter(|e| e.0 == actions::CHANGE_PUBLISHED).collect();
    assert_eq!(published.len(), 2, "one event per change: {events:?}");
    let reasons: Vec<&str> = published.iter().filter_map(|e| e.2.as_deref()).collect();
    assert!(reasons.contains(&"الغرفة مشغولة بنشاط آخر") && reasons.contains(&"سبب الإلغاء المكتوب"), "{reasons:?}");
    assert!(published.iter().all(|e| e.1 == "session_change"));
    assert!(events.iter().any(|e| e.0 == db::sessions::actions::CANCELLED), "the cancel itself is audited too");
    let published_row: Value2 = req
        .tx
        .query_one("SELECT status::text, publication_id FROM session_changes WHERE id = $1", &[&first.id])
        .await
        .map(|r| (r.get(0), r.get(1)))
        .unwrap();
    assert_eq!(published_row, ("published".to_string(), Some(applied.publication.id)));
    // A published change is never edited: the trigger refuses it.
    assert!(req.tx.execute("UPDATE session_changes SET reason = 'edited reason' WHERE id = $1", &[&first.id]).await.is_err());
}

type Value2 = (String, Option<Uuid>);
