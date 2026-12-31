//! 064: changing a lesson from the week. What one change does once and every week, what it refuses, how it is
//! undone, and who may not reach it (FR-010 to FR-019, FR-024, FR-025, FR-035, FR-048, FR-049, FR-051,
//! SC-004, SC-009).

use std::collections::{BTreeMap, BTreeSet};

use access_tests::timetable::{add_slot, draft, new_slot, on_or_after, publish, published_sidr_week, run_windows, t};
use access_tests::{TestDb, new_id};
use chrono::{Days, NaiveDate, NaiveTime};
use db::timetable::slots::{self, SlotChange};
use db::timetable::today;
use db::timetable_changes::apply::{self, Confirm};
use db::timetable_changes::preview::{self, ChangeRequest, Preview};
use db::timetable_changes::undo::{self, Undo};
use db::timetable_changes::{Action, Outcome, Refusal, Scope, list};
use domain::extra_sessions::Channel;
use domain::timetable::Kind;
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

/// Sidr's week published from the Sunday at least a week ahead, its groups running for 38 weeks.
struct Week {
    db: TestDb,
    timetable: Uuid,
    keys: BTreeMap<&'static str, Uuid>,
    /// The first Sunday.
    from: NaiveDate,
}

async fn long_terms(db: &TestDb, until: NaiveDate) {
    // A group's period cannot be changed by the product; the fixture stretches it.
    db.owner.batch_execute(&format!("ALTER TABLE groups DISABLE TRIGGER USER; UPDATE groups SET active_until = '{until}' WHERE archived_at IS NULL; ALTER TABLE groups ENABLE TRIGGER USER")).await.unwrap();
}

async fn week() -> Option<Week> {
    let db = TestDb::start().await?;
    let (timetable, keys, from, _) = published_sidr_week(&db, 7).await;
    // 38 weeks, ending on a Wednesday so that a lesson moved later in the week keeps its last one.
    long_terms(&db, from + Days::new(262)).await;
    run_windows(&db, ids::SIDR, from, from + Days::new(270)).await;
    Some(Week { db, timetable, keys, from })
}

impl Week {
    fn sunday(&self, week: u64) -> NaiveDate {
        self.from + Days::new(7 * week)
    }

    async fn lesson(&self, key: &str, date: NaiveDate) -> Uuid {
        self.db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2 AND status <> 'withdrawn'", &[&self.keys[key], &date]).await.unwrap().get(0)
    }

    /// `(date, start, room, teacher, status)` of a session.
    async fn state(&self, id: Uuid) -> (NaiveDate, String, Option<Uuid>, Option<Uuid>, String) {
        let r = self
            .db
            .owner
            .query_one("SELECT session_date, to_char(start_time, 'HH24:MI'), room_id, teacher_id, status::text FROM sessions WHERE id = $1", &[&id])
            .await
            .unwrap();
        (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4))
    }

    /// `(date, start)` of the lessons of a slot that take place from a date.
    async fn times(&self, key: &str, from: NaiveDate) -> Vec<(NaiveDate, String)> {
        self.db
            .owner
            .query(
                "SELECT session_date, to_char(start_time, 'HH24:MI') FROM sessions WHERE slot_key = $1 AND session_date >= $2 \
                    AND status IN ('scheduled', 'changed', 'taught') ORDER BY session_date",
                &[&self.keys[key], &from],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect()
    }

    async fn count(&self, sql: &str) -> i64 {
        self.db.owner.query_one(sql, &[]).await.unwrap().get(0)
    }

    async fn preview(&self, change: &ChangeRequest) -> Outcome<Preview> {
        let mut app = self.db.app().await;
        let req = self.db.act_as(&mut app, DIRECTOR).await;
        preview::preview(&req, change).await
    }

    /// Confirms what a preview showed, in its own request.
    async fn confirm(&self, change: &ChangeRequest, confirm: &Confirm) -> Outcome<apply::Applied> {
        let mut app = self.db.app().await;
        let req = self.db.act_as(&mut app, DIRECTOR).await;
        let done = apply::apply(&req, change, confirm).await?;
        req.commit().await.unwrap();
        Ok(done)
    }

    async fn apply(&self, change: &ChangeRequest, scope: Scope) -> Outcome<Uuid> {
        let shown = self.preview(change).await?;
        Ok(self.confirm(change, &confirmation(&shown, scope)).await?.id)
    }

    async fn undo(&self, id: Uuid) -> Outcome<undo::Done> {
        let mut app = self.db.app().await;
        let req = self.db.act_as(&mut app, DIRECTOR).await;
        let done = undo::undo(&req, id, &Undo { client_id: new_id(), change_id: new_id(), publication_id: new_id(), channel: Channel::Web, reason: "تراجع" }).await?;
        req.commit().await.unwrap();
        Ok(done)
    }

    async fn recent(&self) -> Vec<list::Change> {
        let mut app = self.db.app().await;
        let req = self.db.act_as(&mut app, DIRECTOR).await;
        list::recent(&req, 50, 0).await.unwrap()
    }
}

fn confirmation(shown: &Preview, scope: Scope) -> Confirm {
    Confirm {
        client_id: new_id(),
        scope,
        notify_families: true,
        replace: false,
        fingerprints: shown.fingerprints.clone(),
        channel: "web",
        change_id: new_id(),
        publication_id: new_id(),
        assignment_id: new_id(),
    }
}

fn move_to(session: Uuid, date: NaiveDate, start: &str, end: &str) -> ChangeRequest {
    ChangeRequest { date: Some(date), start: Some(t(start)), end: Some(t(end)), ..ChangeRequest::new(Action::Move, session) }
}

fn teacher(session: Uuid, teacher: Uuid) -> ChangeRequest {
    ChangeRequest { teacher_id: Some(teacher), ..ChangeRequest::new(Action::Teacher, session) }
}

fn room(session: Uuid, room: Uuid) -> ChangeRequest {
    ChangeRequest { room_id: Some(Some(room)), ..ChangeRequest::new(Action::Room, session) }
}

fn swap(a: Uuid, b: Uuid) -> ChangeRequest {
    ChangeRequest { with_session_id: Some(b), ..ChangeRequest::new(Action::Swap, a) }
}

fn time_of(time: NaiveTime) -> String {
    time.format("%H:%M").to_string()
}

/// Running assignments of a teacher to «الأولى أ».
async fn assigned(w: &Week, teacher: Uuid) -> i64 {
    let group = gid::SIDR_FIRST_A;
    w.count(&format!("SELECT count(*) FROM teaching_assignments WHERE group_id = '{group}' AND staff_id = '{teacher}' AND (ends_on IS NULL OR ends_on > starts_on)")).await
}

/// The start of the first year's Sunday lesson in a timetable being prepared.
async fn in_draft(w: &Week, timetable: Uuid) -> String {
    let sql = "SELECT to_char(start_time, 'HH24:MI') FROM timetable_slots WHERE timetable_id = $1 AND slot_key = $2";
    w.db.owner.query_one(sql, &[&timetable, &w.keys["first_sun"]]).await.unwrap().get(0)
}

// ---------------------------------------------------------------------------------------------
// US1: once

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_made_once_changes_one_lesson_and_undo_gives_it_back() {
    let Some(w) = week().await else { return };
    let d = w.sunday(1);
    let lesson = w.lesson("first_sun", d).await;
    let change = move_to(lesson, d, "11:30", "12:30");
    let shown = w.preview(&change).await.unwrap();
    assert!(shown.once.allowed && shown.weekly.allowed, "{:?} {:?}", shown.once, shown.weekly);
    assert_eq!(shown.groups.len(), 1);

    let id = w.apply(&change, Scope::Once).await.unwrap();
    assert_eq!(w.state(lesson).await.1, "11:30");
    assert_eq!(w.times("first_sun", w.sunday(2)).await[0].1, "08:00");
    let recent = w.recent().await;
    assert_eq!((recent.len(), recent[0].id, recent[0].can_undo), (1, id, true));
    assert_eq!((recent[0].items[0].before.start.map(time_of), recent[0].items[0].after.start.map(time_of)), (Some("08:00".into()), Some("11:30".into())));

    w.undo(id).await.unwrap();
    let (date, start, .., status) = w.state(lesson).await;
    assert_eq!((date, start.as_str(), status.as_str()), (d, "08:00", "scheduled"));
    assert!(matches!(w.undo(id).await, Err(Refusal::AlreadyUndone)));
    assert!(w.recent().await[0].undone);
    for action in ["timetable_change.applied", "timetable_change.undone"] {
        assert_eq!(w.count(&format!("SELECT count(*) FROM audit_events WHERE action = '{action}'")).await, 1, "{action}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lesson_moved_to_another_day_is_not_created_again() {
    let Some(w) = week().await else { return };
    let monday = on_or_after(w.sunday(1), 1);
    let lesson = w.lesson("first_mon", monday).await;
    let tuesday = monday + Days::new(1);
    let id = w.apply(&move_to(lesson, tuesday, "08:00", "09:00"), Scope::Once).await.unwrap();
    run_windows(&w.db, ids::SIDR, w.from, w.from + Days::new(28)).await;
    assert_eq!(w.state(lesson).await.0, tuesday);
    assert!(!w.times("first_mon", monday).await.iter().any(|(d, _)| *d == monday));
    w.undo(id).await.unwrap();
    assert_eq!(w.state(lesson).await.0, monday);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_swap_made_once_and_every_week_exchanges_the_times() {
    let Some(w) = week().await else { return };
    let d = w.sunday(1);
    let (first, third) = (w.lesson("first_sun", d).await, w.lesson("third_sun", d).await);
    let id = w.apply(&swap(first, third), Scope::Once).await.unwrap();
    assert_eq!((w.state(first).await.1, w.state(third).await.1), ("10:00".into(), "08:00".into()));
    w.undo(id).await.unwrap();
    assert_eq!((w.state(first).await.1, w.state(third).await.1), ("08:00".into(), "10:00".into()));

    let id = w.apply(&swap(first, third), Scope::Weekly).await.unwrap();
    for week in [1, 20] {
        assert_eq!(w.times("first_sun", w.sunday(week)).await[0].1, "10:00", "week {week}");
        assert_eq!(w.times("third_sun", w.sunday(week)).await[0].1, "08:00", "week {week}");
    }
    w.undo(id).await.unwrap();
    assert_eq!((w.times("first_sun", w.from).await[3].1.as_str(), w.times("third_sun", w.from).await[3].1.as_str()), ("08:00", "10:00"));
}

// ---------------------------------------------------------------------------------------------
// US1: every week

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_weekly_move_to_another_day_runs_to_the_end_and_undo_brings_the_old_lessons_back() {
    let Some(w) = week().await else { return };
    let before = w.times("third_sun", w.from).await;
    let lesson = w.lesson("third_sun", w.sunday(1)).await;
    let tuesday = w.sunday(1) + Days::new(2);
    let change = move_to(lesson, tuesday, "10:00", "11:00");
    let shown = w.preview(&change).await.unwrap();
    assert_eq!((shown.weekly.from, shown.weekly.until, shown.weekly.prepared), (w.from, None, "none"));

    let id = w.apply(&change, Scope::Weekly).await.unwrap();
    let after = w.times("third_sun", w.from).await;
    assert_eq!(after.len(), before.len(), "no week loses its lesson");
    assert_eq!(after.first().map(|a| a.0), Some(w.from + Days::new(2)));
    assert!(after.iter().all(|(d, _)| (*d - w.from).num_days() % 7 == 2), "{after:?}");
    assert_eq!(w.state(lesson).await.0, tuesday, "the lesson that was moved is the same one");
    // Reconcile agrees with what the change wrote (R4).
    run_windows(&w.db, ids::SIDR, w.from, w.from + Days::new(270)).await;
    assert_eq!(w.times("third_sun", w.from).await, after);

    w.undo(id).await.unwrap();
    run_windows(&w.db, ids::SIDR, w.from, w.from + Days::new(270)).await;
    assert_eq!(w.times("third_sun", w.from).await, before);
    // The ended rows stay ended: nothing is rewritten (constitution IV).
    assert_eq!(w.count("SELECT count(*) FROM timetable_slots WHERE closed_by_change_id IS NOT NULL").await, 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_clash_in_a_later_week_names_the_week_and_writes_nothing() {
    let Some(w) = week().await else { return };
    let third = w.sunday(3);
    w.db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source) VALUES ($1, $2, $3, $4, '11:30', '12:30', $5, 'one_off')",
            &[&new_id(), &ids::SIDR, &gid::SIDR_SECOND_B, &third, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    let change = move_to(lesson, w.sunday(1), "11:30", "12:30");
    let shown = w.preview(&change).await.unwrap();
    assert!(shown.once.allowed && !shown.weekly.allowed);
    assert_eq!(shown.weekly.clash_week, Some(third));
    assert!(matches!(w.apply(&change, Scope::Weekly).await, Err(Refusal::PlaceTaken(Some(d))) if d == third));
    assert_eq!(w.count("SELECT count(*) FROM timetable_changes").await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn single_changes_of_later_weeks_are_kept_or_replaced() {
    let Some(w) = week().await else { return };
    let monday = on_or_after(w.sunday(2), 1);
    let later = w.lesson("first_mon", monday).await;
    w.apply(&room(later, cal::SIDR_ROOM_3), Scope::Once).await.unwrap();

    let lesson = w.lesson("first_mon", on_or_after(w.sunday(1), 1)).await;
    let change = move_to(lesson, on_or_after(w.sunday(1), 1), "12:00", "13:00");
    let shown = w.preview(&change).await.unwrap();
    assert_eq!(shown.weekly.single_changes.iter().map(|l| l.id).collect::<Vec<_>>(), [later]);
    let id = w.apply(&change, Scope::Weekly).await.unwrap();
    let kept = w.state(later).await;
    assert_eq!((kept.1.as_str(), kept.2, kept.4.as_str()), ("12:00", Some(cal::SIDR_ROOM_3), "changed"));
    w.undo(id).await.unwrap();

    let shown = w.preview(&change).await.unwrap();
    w.confirm(&change, &Confirm { replace: true, ..confirmation(&shown, Scope::Weekly) }).await.unwrap();
    let replaced = w.state(later).await;
    assert_eq!((replaced.1.as_str(), replaced.2, replaced.4.as_str()), ("12:00", Some(cal::SIDR_ROOM_1), "scheduled"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_weekly_change_keeps_what_one_planned_for_later_does_not_touch() {
    let Some(w) = week().await else { return };
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    w.apply(&room(lesson, cal::SIDR_ROOM_3), Scope::Weekly).await.unwrap();
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    let id = w.apply(&move_to(lesson, w.sunday(1), "12:00", "13:00"), Scope::Weekly).await.unwrap();
    let (_, start, room_now, ..) = w.state(w.lesson("first_sun", w.sunday(4)).await).await;
    assert_eq!((start.as_str(), room_now), ("12:00", Some(cal::SIDR_ROOM_3)));
    w.undo(id).await.unwrap();
    let (_, start, room_now, ..) = w.state(w.lesson("first_sun", w.sunday(4)).await).await;
    assert_eq!((start.as_str(), room_now), ("08:00", Some(cal::SIDR_ROOM_3)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_holiday_week_has_no_lesson_and_does_not_stop_the_change() {
    let Some(w) = week().await else { return };
    let holiday = w.sunday(2);
    let publication = new_id();
    w.db.owner
        .batch_execute(&format!(
            "INSERT INTO timetable_publications (id, school_id, kind, published_by, affected_from, affected_to) VALUES ('{publication}', '{school}', 'changes', '{DIRECTOR}', '{holiday}', '{holiday}'::date + 1); \
             INSERT INTO calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, created_by, status, publication_id) \
             VALUES ('{id}', '{school}', 'holiday', 'عطلة', '{holiday}', '{holiday}'::date + 1, '{DIRECTOR}', 'published', '{publication}')",
            school = ids::SIDR,
            id = new_id()
        ))
        .await
        .unwrap();
    run_windows(&w.db, ids::SIDR, w.from, w.from + Days::new(28)).await;
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    w.apply(&move_to(lesson, w.sunday(1), "12:00", "13:00"), Scope::Weekly).await.unwrap();
    let times = w.times("first_sun", w.sunday(1)).await;
    assert_eq!((times[0].clone(), times[1].clone()), ((w.sunday(1), "12:00".into()), (w.sunday(3), "12:00".into())));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_temporary_timetable_is_changed_until_it_ends_and_the_regular_one_is_untouched() {
    let Some(w) = week().await else { return };
    let (start, end) = (w.sunday(2), w.sunday(4));
    let mut app = w.db.app().await;
    let req = w.db.act_as(&mut app, DIRECTOR).await;
    let today_ = today(&req).await.unwrap();
    let special = draft(&req, today_, Kind::Special, "رمضان", start, Some(end), None).await;
    let slot = new_slot(special.id, gid::SIDR_FIRST_A, 7, "09:00", "09:45", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1));
    let key = slot.slot_key;
    add_slot(&req, today_, slot).await;
    publish(&req, special.id, today_).await;
    req.commit().await.unwrap();
    run_windows(&w.db, ids::SIDR, w.from, w.from + Days::new(42)).await;

    let lesson: Uuid = w.db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&key, &start]).await.unwrap().get(0);
    let change = move_to(lesson, start, "12:00", "12:45");
    let shown = w.preview(&change).await.unwrap();
    assert_eq!((shown.weekly.from, shown.weekly.until), (start, end.pred_opt()));
    w.apply(&change, Scope::Weekly).await.unwrap();
    assert_eq!(w.times("first_sun", end).await[0], (end, "08:00".to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_published_next_timetable_keeps_its_own_and_one_being_prepared_follows() {
    let Some(w) = week().await else { return };
    let next = w.sunday(3);
    let mut app = w.db.app().await;
    let req = w.db.act_as(&mut app, DIRECTOR).await;
    let today_ = today(&req).await.unwrap();
    let second = draft(&req, today_, Kind::Regular, "الجدول القادم", next, None, Some(w.timetable)).await;
    publish(&req, second.id, today_).await;
    req.commit().await.unwrap();
    run_windows(&w.db, ids::SIDR, w.from, w.from + Days::new(42)).await;

    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    let change = move_to(lesson, w.sunday(1), "12:00", "13:00");
    let shown = w.preview(&change).await.unwrap();
    assert_eq!((shown.weekly.until, shown.weekly.prepared), (next.pred_opt(), "none"));
    let id = w.apply(&change, Scope::Weekly).await.unwrap();
    assert_eq!(w.times("first_sun", next).await[0].1, "08:00");
    w.undo(id).await.unwrap();

    // A timetable being prepared, still the same: the change reaches it, and undo takes it back.
    let mut app = w.db.app().await;
    let req = w.db.act_as(&mut app, DIRECTOR).await;
    let prepared = draft(&req, today_, Kind::Regular, "قيد الإعداد", w.sunday(6), None, Some(second.id)).await;
    req.commit().await.unwrap();
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    let change = move_to(lesson, w.sunday(1), "12:00", "13:00");
    assert_eq!(w.preview(&change).await.unwrap().weekly.prepared, "also_changed");
    let id = w.apply(&change, Scope::Weekly).await.unwrap();
    assert_eq!(in_draft(&w, prepared.id).await, "12:00");
    w.undo(id).await.unwrap();
    assert_eq!(in_draft(&w, prepared.id).await, "08:00");

    // One that was already changed there keeps its own.
    let mut app = w.db.app().await;
    let req = w.db.act_as(&mut app, DIRECTOR).await;
    let slot = slots::list(&req.tx, prepared.id, prepared.effective_from).await.unwrap().into_iter().find(|s| s.slot_key == w.keys["first_sun"]).unwrap();
    slots::update(&req, today_, slot.id, slot.revision, &SlotChange { start_time: Some(t("13:00")), end_time: Some(t("14:00")), ..Default::default() }, (new_id(), new_id()))
        .await
        .unwrap();
    req.commit().await.unwrap();
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    let change = move_to(lesson, w.sunday(1), "12:00", "13:00");
    assert_eq!(w.preview(&change).await.unwrap().weekly.prepared, "kept_its_own");
    w.apply(&change, Scope::Weekly).await.unwrap();
    assert_eq!(in_draft(&w, prepared.id).await, "13:00");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_is_refused_when_the_place_is_taken_a_mark_exists_or_the_old_time_has_passed() {
    let Some(w) = week().await else { return };
    let d = w.sunday(1);
    let first = w.lesson("first_sun", d).await;
    let moved = w.apply(&move_to(first, d, "12:00", "13:00"), Scope::Once).await.unwrap();
    // Another lesson of the group takes the old time.
    let taken = new_id();
    w.db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source) VALUES ($1, $2, $3, $4, '08:00', '09:00', NULL, 'one_off')",
            &[&taken, &ids::SIDR, &gid::SIDR_FIRST_A, &d],
        )
        .await
        .unwrap();
    assert!(matches!(w.undo(moved).await, Err(Refusal::PlaceTaken(_))));

    let other = w.sunday(2);
    let lesson = w.lesson("first_sun", other).await;
    let marked = w.apply(&move_to(lesson, other, "12:00", "13:00"), Scope::Once).await.unwrap();
    w.db.owner.execute("UPDATE sessions SET locked_at = now() WHERE id = $1", &[&lesson]).await.unwrap();
    assert!(matches!(w.undo(marked).await, Err(Refusal::RegisterMarked)));
    assert!(matches!(w.preview(&move_to(lesson, other, "14:00", "15:00")).await, Err(Refusal::RegisterMarked)));

    // A change whose old time has passed, written as it would have been yesterday.
    let change = new_id();
    let publication = new_id();
    let coming = w.lesson("first_sun", w.sunday(3)).await;
    w.db.owner
        .batch_execute(&format!(
            "INSERT INTO timetable_publications (id, school_id, kind, published_by, affected_from, affected_to) VALUES ('{publication}', '{school}', 'changes', '{DIRECTOR}', current_date, current_date + 1); \
             INSERT INTO timetable_changes (id, school_id, client_id, action, scope, effective_from, notify_families, notices_at, created_by, created_role, channel) \
             VALUES ('{change}', '{school}', app.uuid_v7(), 'move', 'once', current_date - 1, false, now(), '{DIRECTOR}', 'director', 'web'); \
             INSERT INTO session_changes (id, school_id, kind, session_id, reason, status, created_by, publication_id, change_id, applied_before) \
             VALUES (app.uuid_v7(), '{school}', 'time', '{coming}', '', 'published', '{DIRECTOR}', '{publication}', '{change}', \
                     jsonb_build_object('session_date', current_date - 1, 'start_time', '08:00', 'end_time', '09:00'))",
            school = ids::SIDR
        ))
        .await
        .unwrap();
    assert!(matches!(w.undo(change).await, Err(Refusal::LessonStarted)));
}

// ---------------------------------------------------------------------------------------------
// Access and concurrency (FR-025, FR-048, FR-049, SC-004)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_schools_lesson_teacher_and_room_are_not_found() {
    let Some(w) = week().await else { return };
    let mut app = w.db.app().await;
    let req = w.db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let sidr = w.lesson("first_sun", w.sunday(1)).await;
    assert!(matches!(preview::preview(&req, &room(sidr, cal::NOUR_ROOM)).await, Err(Refusal::NotFound)));
    assert!(matches!(
        undo::undo(&req, new_id(), &Undo { client_id: new_id(), change_id: new_id(), publication_id: new_id(), channel: Channel::Web, reason: "تراجع" }).await,
        Err(Refusal::NotFound)
    ));
    drop(req);
    assert!(matches!(w.preview(&teacher(sidr, staff::STAFF_NOUR_YUSUF)).await, Err(Refusal::NotFound)));
    assert!(matches!(w.preview(&room(sidr, cal::NOUR_ROOM)).await, Err(Refusal::NotFound)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_office_may_change_the_timetable() {
    let Some(w) = week().await else { return };
    for (membership, may) in [
        (DIRECTOR, true),
        (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, false),
        (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, false),
    ] {
        let mut app = w.db.app().await;
        let req = w.db.act_as(&mut app, membership).await;
        // The action every office page, API route and tool asks for (the same the draft changes of 003 ask).
        assert_eq!(app::page::may(&req.actor, domain::Action::ManageSessionChanges), may, "{membership}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stale_window_is_refused_and_a_repeat_writes_once() {
    let Some(w) = week().await else { return };
    let d = w.sunday(1);
    let lesson = w.lesson("first_sun", d).await;
    let change = move_to(lesson, d, "12:00", "13:00");
    let shown = w.preview(&change).await.unwrap();
    let first = confirmation(&shown, Scope::Once);
    let second = confirmation(&shown, Scope::Once);
    // Two confirmations at once: one is applied, the other is told the lesson changed.
    let (a, b) = tokio::join!(w.confirm(&change, &first), w.confirm(&change, &second));
    assert_eq!([a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count(), 1, "{a:?} {b:?}");
    let winner = if a.is_ok() { &first } else { &second };
    for refused in [a, b].into_iter().filter_map(Result::err) {
        assert!(matches!(refused, Refusal::LessonChanged(_)), "{refused:?}");
    }
    let again = w.confirm(&change, winner).await.unwrap();
    assert!(again.replayed);
    assert_eq!(w.count("SELECT count(*) FROM timetable_changes").await, 1);
    let stale = Confirm { fingerprints: shown.fingerprints.clone(), ..confirmation(&shown, Scope::Once) };
    assert!(matches!(w.confirm(&move_to(lesson, d, "14:00", "15:00"), &stale).await, Err(Refusal::LessonChanged(Some(l))) if time_of(l.start) == "12:00"));
}

// ---------------------------------------------------------------------------------------------
// US2: teacher, room, cancel

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_weekly_teacher_who_is_new_to_the_group_is_assigned_and_undo_ends_it() {
    let Some(w) = week().await else { return };
    let d = w.sunday(1);
    let lesson = w.lesson("first_sun", d).await;
    assert_eq!(assigned(&w, staff::STAFF_SIDR_SAID).await, 0);
    let change = teacher(lesson, staff::STAFF_SIDR_SAID);
    let shown = w.preview(&change).await.unwrap();
    assert!(shown.weekly.teacher_joins_group && !shown.once.teacher_joins_group);

    let id = w.apply(&change, Scope::Once).await.unwrap();
    assert_eq!((w.state(lesson).await.3, assigned(&w, staff::STAFF_SIDR_SAID).await), (Some(staff::STAFF_SIDR_SAID), 0));
    w.undo(id).await.unwrap();

    let id = w.apply(&change, Scope::Weekly).await.unwrap();
    assert_eq!(assigned(&w, staff::STAFF_SIDR_SAID).await, 1);
    assert_eq!(w.state(w.lesson("first_sun", w.sunday(10)).await).await.3, Some(staff::STAFF_SIDR_SAID));
    w.undo(id).await.unwrap();
    assert_eq!(assigned(&w, staff::STAFF_SIDR_SAID).await, 0);
    assert_eq!(w.state(w.lesson("first_sun", w.sunday(10)).await).await.3, Some(staff::STAFF_SIDR_AMINA));

    // A teacher who already had the group keeps it after the undo.
    let had = assigned(&w, staff::STAFF_SIDR_AMINA).await;
    let monday = w.lesson("first_mon", on_or_after(d, 1)).await;
    w.apply(&teacher(monday, staff::STAFF_SIDR_SAID), Scope::Weekly).await.unwrap();
    let lesson = w.lesson("first_mon", on_or_after(d, 1)).await;
    let back = w.apply(&teacher(lesson, staff::STAFF_SIDR_AMINA), Scope::Weekly).await.unwrap();
    w.undo(back).await.unwrap();
    assert!(assigned(&w, staff::STAFF_SIDR_AMINA).await >= had);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_room_changes_once_or_every_week_and_a_taken_one_is_refused() {
    let Some(w) = week().await else { return };
    let d = w.sunday(1);
    let lesson = w.lesson("first_sun", d).await;
    // Room 2 holds the second year then.
    assert!(matches!(w.apply(&room(lesson, cal::SIDR_ROOM_2), Scope::Once).await, Err(Refusal::PlaceTaken(_))));
    w.apply(&room(lesson, cal::SIDR_ROOM_3), Scope::Once).await.unwrap();
    assert_eq!((w.state(lesson).await.2, w.state(w.lesson("first_sun", w.sunday(2)).await).await.2), (Some(cal::SIDR_ROOM_3), Some(cal::SIDR_ROOM_1)));
    w.apply(&room(w.lesson("first_sun", w.sunday(2)).await, cal::SIDR_ROOM_3), Scope::Weekly).await.unwrap();
    assert_eq!(w.state(w.lesson("first_sun", w.sunday(20)).await).await.2, Some(cal::SIDR_ROOM_3));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_to_a_time_that_holds_the_room_proposes_an_empty_one() {
    let Some(w) = week().await else { return };
    let d = w.sunday(1);
    // The Arabic group goes to Sunday 12:00 in room 1, then the first year is moved there.
    let arabic = w.lesson("arabic_sat", d + Days::new(6)).await;
    let there = ChangeRequest { room_id: Some(Some(cal::SIDR_ROOM_1)), ..move_to(arabic, d, "12:00", "13:00") };
    w.apply(&there, Scope::Once).await.unwrap();
    let lesson = w.lesson("first_sun", d).await;
    let change = move_to(lesson, d, "12:00", "13:00");
    let shown = w.preview(&change).await.unwrap();
    assert!(shown.after[0].room_changed && shown.once.allowed, "{:?}", shown.after[0]);
    let proposed = shown.after[0].room.clone().unwrap().id;
    assert_eq!(shown.fingerprints.get("room"), Some(&proposed.to_string()));
    w.apply(&change, Scope::Once).await.unwrap();
    assert_eq!(w.state(lesson).await.2, Some(proposed));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lesson_cancelled_every_week_stops_and_keeps_its_registers_and_can_come_back() {
    let Some(w) = week().await else { return };
    let kept = w.lesson("first_sun", w.sunday(2)).await;
    w.db.owner.execute("UPDATE sessions SET locked_at = now() WHERE id = $1", &[&kept]).await.unwrap();
    let before = w.times("first_sun", w.from).await;
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    let change = ChangeRequest::new(Action::Cancel, lesson);
    assert!(matches!(w.apply(&change, Scope::Once).await, Err(Refusal::Invalid("scope", _))));
    let id = w.apply(&change, Scope::Weekly).await.unwrap();
    assert_eq!(w.times("first_sun", w.from).await, [(w.sunday(2), "08:00".to_string())], "only the lesson with a register stays");
    assert!(matches!(w.undo(id).await, Err(Refusal::RegisterMarked)));

    let lesson = w.lesson("third_sun", w.sunday(1)).await;
    let all = w.times("third_sun", w.from).await;
    let id = w.apply(&ChangeRequest::new(Action::Cancel, lesson), Scope::Weekly).await.unwrap();
    assert!(w.times("third_sun", w.from).await.is_empty());
    w.undo(id).await.unwrap();
    assert_eq!(w.times("third_sun", w.from).await, all);
    assert!(before.len() > 20);
}

// ---------------------------------------------------------------------------------------------
// What published apps and 038 write (research R5)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_draft_publication_and_a_cancellation_are_recent_changes_that_can_be_undone() {
    let Some(w) = week().await else { return };
    let lesson = w.lesson("first_sun", w.sunday(1)).await;
    let mut app = w.db.app().await;
    let req = w.db.act_as(&mut app, DIRECTOR).await;
    let new = db::changes::drafts::NewChange {
        id: new_id(),
        kind: db::changes::Kind::Room,
        session_id: Some(lesson),
        reason: "سبب الاختبار".into(),
        room_id: Some(Some(cal::SIDR_ROOM_3)),
        times: None,
        teacher_id: None,
        group_id: None,
        session_date: None,
    };
    let marks = db::registers::RegisterMarks::new(&req.tx);
    let drafted = db::changes::drafts::create(&req, &marks, &new).await.unwrap();
    let today_ = today(&req).await.unwrap();
    let set = db::changes::publish::ChangeSet { session_changes: vec![drafted.id], exceptions: Vec::new() };
    db::changes::publish::publish(&req, &marks, new_id(), today_, &set).await.unwrap();
    req.commit().await.unwrap();

    let recent = w.recent().await;
    assert_eq!((recent.len(), recent[0].action, recent[0].can_undo), (1, Action::Room, true));
    w.undo(recent[0].id).await.unwrap();
    assert_eq!(w.state(lesson).await.2, Some(cal::SIDR_ROOM_1));

    // 038: cancel, undo from the list; cancel, restore from the lesson.
    for restore_from_038 in [false, true] {
        let cancellation = new_id();
        let mut app = w.db.app().await;
        let req = w.db.act_as(&mut app, DIRECTOR).await;
        let view = db::session_cancel::view(&req, lesson).await.unwrap().unwrap();
        let input = db::session_cancel::Cancel {
            id: cancellation,
            revision: &view.revision,
            channel: Channel::Web,
            reason: Some((domain::session_cancel::Reason::SchoolCircumstance, None)),
            note: None,
            notify_families: false,
            now: chrono::Utc::now(),
        };
        db::session_cancel::cancel(&req, lesson, &input).await.unwrap();
        req.commit().await.unwrap();
        let recent = w.recent().await;
        let cancel = recent.iter().find(|c| c.id == cancellation).expect("the cancellation is listed");
        assert_eq!((cancel.action, cancel.can_undo), (Action::Cancel, true));
        if restore_from_038 {
            let mut app = w.db.app().await;
            let req = w.db.act_as(&mut app, DIRECTOR).await;
            db::session_cancel::restore(&req, lesson, Channel::Web).await.unwrap();
            req.commit().await.unwrap();
        } else {
            w.undo(cancellation).await.unwrap();
        }
        assert_eq!(w.state(lesson).await.4, "scheduled");
        assert!(w.recent().await.iter().find(|c| c.id == cancellation).unwrap().undone);
        assert!(matches!(w.undo(cancellation).await, Err(Refusal::AlreadyUndone)));
    }
}

/// 064 FR-051: the second school, with its own days.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_second_school_changes_its_own_week() {
    let Some(db) = TestDb::start().await else { return };
    let until: NaiveDate = db.owner.query_one("SELECT current_date + 270", &[]).await.unwrap().get(0);
    long_terms(&db, until).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let today_ = today(&req).await.unwrap();
    let from = on_or_after(today_ + Days::new(7), 1);
    let tt = draft(&req, today_, Kind::Regular, "الأسبوع", from, None, None).await;
    let slot = new_slot(tt.id, gid::NOUR_FIRST, 2, "09:00", "10:00", None, Some(cal::NOUR_ROOM));
    let key = slot.slot_key;
    add_slot(&req, today_, slot).await;
    publish(&req, tt.id, today_).await;
    req.commit().await.unwrap();
    run_windows(&db, ids::NOUR, from, from + Days::new(270)).await;

    let tuesday = on_or_after(from, 2);
    let lesson: Uuid = db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&key, &tuesday]).await.unwrap().get(0);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let change = move_to(lesson, tuesday, "11:00", "12:00");
    let shown = preview::preview(&req, &change).await.unwrap();
    apply::apply(&req, &change, &confirmation(&shown, Scope::Weekly)).await.unwrap();
    req.commit().await.unwrap();
    let times: BTreeSet<String> = db
        .owner
        .query("SELECT to_char(start_time, 'HH24:MI') FROM sessions WHERE slot_key = $1 AND status = 'scheduled'", &[&key])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(times, BTreeSet::from(["11:00".to_string()]));
}
