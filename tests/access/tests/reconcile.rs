//! Publishing, session generation and the past that must stay intact (feature 003 US4 T066; FR-016, FR-017;
//! quickstart V14, V16, V17, V24; research R4, R7, R12, R16).
//!
//! The same generation message twice, and a consumer killed halfway repaired by the catch-up, leave
//! identical rows; regular → special → regular resumes unchanged and sessions of unchanged slots keep their
//! ids; a publish from next week leaves earlier sessions and a session locked as `taught` alone; a special
//! timetable across a daylight-saving change keeps 08:00 local on both sides; `group_in_use` and
//! `term_has_taught_sessions`; the date rules of a publish; and the audit events of publish, clone, discard and
//! withdraw.

use std::collections::BTreeMap;

use access_tests::timetable::{add_slot, draft, new_slot, on_or_after, owner_change, publish, run_windows, t};
use access_tests::{TestDb, new_id};
use chrono::{Duration, NaiveDate, NaiveTime};
use db::calendar::terms;
use db::context::Request;
use db::groups;
use db::timetable::preview::PublishInput;
use db::timetable::slots::{self, SlotChange};
use db::timetable::{Refusal, actions, today, versions};
use domain::timetable::Kind;
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use uuid::Uuid;

type Row = (Uuid, NaiveTime, NaiveTime, String);

/// The timetable sessions of Sidr by `(slot_key, date)`: id, times and status.
async fn snapshot(db: &TestDb, school: Uuid) -> BTreeMap<(Uuid, NaiveDate), Row> {
    db.owner
        .query(
            "SELECT slot_key, session_date, id, start_time, end_time, status::text FROM sessions WHERE school_id = $1 AND slot_key IS NOT NULL",
            &[&school],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| ((r.get(0), r.get(1)), (r.get(2), r.get(3), r.get(4), r.get(5))))
        .collect()
}

/// The slots of the week the tests use, in one draft, and their keys by name.
async fn week(req: &Request<'_>, today: NaiveDate, tt: Uuid) -> BTreeMap<&'static str, Uuid> {
    let mut keys = BTreeMap::new();
    for (name, group, weekday, start, end, teacher, room) in [
        ("first_sun", gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        ("first_mon", gid::SIDR_FIRST_A, 1, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        ("second_sun", gid::SIDR_SECOND_B, 7, "08:00", "09:00", Some(gid::STAFF_SIDR_HALA), cal::SIDR_ROOM_2),
        ("third_sun", gid::SIDR_THIRD_A, 7, "10:00", "11:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        ("arabic_sat", gid::SIDR_ARABIC_BEGINNERS, 6, "10:00", "11:00", Some(staff::STAFF_SIDR_KHALED), cal::SIDR_ROOM_3),
        ("quran_wed", gid::SIDR_QURAN_CIRCLE, 3, "14:00", "15:00", Some(staff::STAFF_SIDR_SAID), cal::SIDR_ROOM_QURAN),
    ] {
        let slot = new_slot(tt, group, weekday, start, end, teacher, Some(room));
        keys.insert(name, slot.slot_key);
        add_slot(req, today, slot).await;
    }
    keys
}

/// The end of the furthest term of the fixture groups (the end of generation).
async fn term_end(db: &TestDb) -> NaiveDate {
    db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0)
}

/// A publication of the base week from `from`, committed, with every window run. Returns the draft id,
/// the keys of its slots and the first day.
async fn published_week(db: &TestDb, from_offset: i64) -> (Uuid, BTreeMap<&'static str, Uuid>, NaiveDate, NaiveDate) {
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let from = if from_offset == 0 { today } else { on_or_after(today + Duration::days(from_offset), 7) };
    let tt = draft(&req, today, Kind::Regular, "الأسبوع العادي", from, None, None).await;
    let keys = week(&req, today, tt.id).await;
    let published = publish(&req, tt.id, today).await;
    req.commit().await.unwrap();
    let _ = published;
    run_windows(db, ids::SIDR, from, term_end(db).await).await;
    (tt.id, keys, from, today)
}

// ---------------------------------------------------------------------------------------------
// R4: idempotence

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_same_generation_message_twice_leaves_identical_rows_and_a_consumer_killed_halfway_is_repaired_by_the_catch_up() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let from = on_or_after(today + Duration::days(7), 7);
    let tt = draft(&req, today, Kind::Regular, "الأسبوع العادي", from, None, None).await;
    week(&req, today, tt.id).await;
    let published = publish(&req, tt.id, today).await;
    let end = term_end(&db).await;
    // The first 14 days exist at once, within the budget of one window, and the rest is queued as windows.
    assert!(published.first_window.created > 0 && published.first_window.created <= 300, "{:?}", published.first_window);
    assert!(published.windows.len() <= 8, "at most 8 messages for a term: {}", published.windows.len());
    assert_eq!(published.windows.first().map(|w| w.0), Some(from + Duration::days(14)));
    assert!(published.publication.materialised_at.is_none(), "generation is still pending");
    req.commit().await.unwrap();

    // The consumer is killed after the second window: only the first 28 days exist.
    let after_two = from + Duration::days(28);
    run_windows(&db, ids::SIDR, from + Duration::days(14), after_two).await;
    let partial = snapshot(&db, ids::SIDR).await;
    assert!(partial.keys().all(|(_, d)| *d < after_two), "only the first two windows exist");

    // The catch-up covers today to the end of the furthest term, window by window.
    run_windows(&db, ids::SIDR, today, end).await;
    let full = snapshot(&db, ids::SIDR).await;
    assert!(full.len() > partial.len());
    for (key, row) in &partial {
        assert_eq!(full.get(key), Some(row), "rows that existed are not touched again");
    }

    // The same message twice changes nothing: identical rows, the same ids, no duplicates.
    let again = run_windows(&db, ids::SIDR, today, end).await;
    assert_eq!(again, db::timetable::reconcile::Counts::default(), "a second run does nothing");
    assert_eq!(snapshot(&db, ids::SIDR).await, full);
    let duplicates: i64 = db
        .owner
        .query_one("SELECT count(*) - count(DISTINCT (slot_key, session_date)) FROM sessions WHERE school_id = $1 AND slot_key IS NOT NULL", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(duplicates, 0);

    // The rows are exactly what `app.desired_sessions` says should exist.
    let mut app2 = db.app().await;
    let req = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let desired: Vec<(Uuid, NaiveDate, NaiveTime)> = req
        .tx
        .query("SELECT slot_key, session_date, start_time FROM app.desired_sessions($1, $2) ORDER BY 1, 2", &[&today, &end])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    let mut have: Vec<(Uuid, NaiveDate, NaiveTime)> = full.iter().filter(|(_, r)| r.3 == "scheduled").map(|((k, d), r)| (*k, *d, r.1)).collect();
    have.sort();
    assert_eq!(have, desired);
}

// ---------------------------------------------------------------------------------------------
// V16: regular -> special -> regular

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn regular_then_special_then_regular_resumes_unchanged_and_unchanged_slots_keep_their_session_ids() {
    let Some(db) = TestDb::start().await else { return };
    let (regular, keys, from, today_) = published_week(&db, 7).await;
    let before = snapshot(&db, ids::SIDR).await;
    assert!(!before.is_empty());

    // رمضان: a special timetable for three weeks, cloned, with one time changed and one slot dropped.
    let s_from = from + Duration::days(14);
    let s_to = s_from + Duration::days(21);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let special = draft(&req, today_, Kind::Special, "رمضان", s_from, Some(s_to), Some(regular)).await;
    let cloned = slots::list(&req.tx, special.id, special.effective_from).await.unwrap();
    assert_eq!(cloned.len(), 6);
    assert!(cloned.iter().all(|s| keys.values().any(|k| *k == s.slot_key)), "a clone keeps every slot_key");
    let second = cloned.iter().find(|s| s.slot_key == keys["second_sun"]).unwrap();
    slots::update(&req, today_, second.id, second.revision, &SlotChange { start_time: Some(t("09:00")), end_time: Some(t("10:00")), ..Default::default() }, (new_id(), new_id())).await.unwrap();
    let quran = cloned.iter().find(|s| s.slot_key == keys["quran_wed"]).unwrap();
    slots::remove(&req, quran.id, quran.revision).await.unwrap();
    let published = publish(&req, special.id, today_).await;
    assert_eq!(published.plan.replaces.as_ref().map(|r| r.id), None, "a special version replaces nothing");
    assert_eq!((published.plan.affected_from, published.plan.affected_to), (s_from, s_to));
    req.commit().await.unwrap();
    run_windows(&db, ids::SIDR, s_from, s_to).await;

    let during = snapshot(&db, ids::SIDR).await;
    for ((key, date), (id, start, _, status)) in &during {
        let was = &before[&(*key, *date)];
        let inside = *date >= s_from && *date < s_to;
        if !inside {
            assert_eq!(&(*id, *start, was.2, status.clone()), &(was.0, was.1, was.2, was.3.clone()), "{date}: outside the special period nothing changes");
        } else if *key == keys["quran_wed"] {
            assert_eq!((*id, status.as_str()), (was.0, "withdrawn"), "{date}: the dropped slot's sessions are withdrawn, not deleted");
        } else if *key == keys["second_sun"] {
            assert_eq!((*id, *start, status.as_str()), (was.0, t("09:00"), "scheduled"), "{date}: the changed slot keeps its session and moves it");
        } else {
            assert_eq!((*id, *start, status.as_str()), (was.0, was.1, "scheduled"), "{date}: an unchanged slot keeps its session");
        }
    }
    assert_eq!(during.len(), before.len(), "no session was created or deleted by the special period");

    // The regular timetable governs again from the day after: those rows are what they were.
    let after_special: Vec<_> = during.iter().filter(|((_, d), _)| *d >= s_to).collect();
    assert!(!after_special.is_empty());
    for (key, row) in after_special {
        assert_eq!(&before[key], row);
    }

    // Withdrawing the special timetable (it has not started) puts every session back, ids unchanged.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let withdrawn = db::timetable::publish::withdraw(&req, special.id, new_id(), today_, "تراجعنا عن الجدول").await.unwrap();
    assert_eq!(withdrawn.timetable.status, "withdrawn");
    req.commit().await.unwrap();
    run_windows(&db, ids::SIDR, s_from, s_to).await;
    assert_eq!(snapshot(&db, ids::SIDR).await, before, "regular → special → regular resumes unchanged");
}

// ---------------------------------------------------------------------------------------------
// V14: the past is intact

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn publishing_from_next_week_leaves_earlier_sessions_and_a_taught_session_unchanged() {
    let Some(db) = TestDb::start().await else { return };
    let (regular, keys, from, today_) = published_week(&db, 0).await;
    assert_eq!(from, today_);
    let before = snapshot(&db, ids::SIDR).await;

    // A session of «الأولى أ», two weeks ahead, is locked as taught (feature 004's job, here by hand).
    let next = on_or_after(today_ + Duration::days(7), 7);
    let taught_date = next + Duration::days(14);
    let (taught_id, taught_key): (Uuid, Uuid) = {
        let row = before.iter().find(|((k, d), _)| *k == keys["first_sun"] && *d == taught_date).expect("a session two weeks after next Sunday");
        (row.1.0, row.0.0)
    };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let locked: bool = req.tx.query_one("SELECT app.lock_session($1, true)", &[&taught_id]).await.unwrap().get(0);
    assert!(locked);
    req.commit().await.unwrap();

    // The next version moves «الأولى أ» on Sunday to 09:00 and drops the Arabic slot, from next Sunday.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let next_version = draft(&req, today_, Kind::Regular, "الأسبوع الجديد", next, None, Some(regular)).await;
    let cloned = slots::list(&req.tx, next_version.id, next_version.effective_from).await.unwrap();
    let first = cloned.iter().find(|s| s.slot_key == keys["first_sun"]).unwrap();
    slots::update(&req, today_, first.id, first.revision, &SlotChange { start_time: Some(t("09:00")), end_time: Some(t("10:00")), ..Default::default() }, (new_id(), new_id())).await.unwrap();
    let arabic = cloned.iter().find(|s| s.slot_key == keys["arabic_sat"]).unwrap();
    slots::remove(&req, arabic.id, arabic.revision).await.unwrap();
    let published = publish(&req, next_version.id, today_).await;
    assert_eq!(published.plan.replaces.as_ref().map(|r| r.id), Some(regular), "the current regular version is superseded");
    req.commit().await.unwrap();
    run_windows(&db, ids::SIDR, next, term_end(&db).await).await;

    let after = snapshot(&db, ids::SIDR).await;
    for ((key, date), row) in &before {
        if *date < next {
            assert_eq!(&after[&(*key, *date)], row, "{date}: before the new version's first day nothing changes");
        }
    }
    // The taught session still points at the original group and teacher, and its time did not move.
    let taught = db
        .owner
        .query_one("SELECT group_id, teacher_id, start_time, status::text, taught_at IS NOT NULL FROM sessions WHERE id = $1", &[&taught_id])
        .await
        .unwrap();
    assert_eq!(taught.get::<_, Uuid>(0), gid::SIDR_FIRST_A);
    assert_eq!(taught.get::<_, Uuid>(1), staff::STAFF_SIDR_AMINA);
    assert_eq!((taught.get::<_, NaiveTime>(2), taught.get::<_, String>(3), taught.get::<_, bool>(4)), (t("08:00"), "taught".to_string(), true));
    // Its neighbours follow the new version.
    for date in [next, next + Duration::days(7)] {
        let moved = &after[&(taught_key, date)];
        assert_eq!((moved.1, moved.3.as_str()), (t("09:00"), "scheduled"), "{date}");
    }
    let dropped = after.iter().find(|((k, d), _)| *k == keys["arabic_sat"] && *d > next).map(|(_, r)| r.3.clone());
    assert_eq!(dropped.as_deref(), Some("withdrawn"));
}

// ---------------------------------------------------------------------------------------------
// V17: daylight saving

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_special_timetable_across_a_daylight_saving_change_keeps_eight_oclock_on_both_sides() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let today_ = today(&req).await.unwrap();
    let dst = seed::scheduling::timetable::next_dst_change(today_ + Duration::days(2));
    let (s_from, s_to) = (dst - Duration::days(3), dst + Duration::days(4));
    let group = groups::create(&req, today_, &groups::NewGroup {
        id: new_id(),
        programme_id: cal::NOUR_PROGRAMME,
        term_id: None,
        academic_year_id: Some(cal::NOUR_YEAR),
        active_from: None,
        active_until: None,
        label: "مجموعة التوقيت".into(),
        capacity: None,
    })
    .await
    .unwrap()
    .id;
    let special = draft(&req, today_, Kind::Special, "رمضان", s_from, Some(s_to), None).await;
    for weekday in 1..=5 {
        add_slot(&req, today_, new_slot(special.id, group, weekday, "08:00", "09:00", None, Some(cal::NOUR_ROOM))).await;
    }
    publish(&req, special.id, today_).await;
    req.commit().await.unwrap();
    run_windows(&db, ids::NOUR, s_from, s_to).await;

    let rows: Vec<(NaiveDate, NaiveTime, NaiveTime, NaiveTime)> = db
        .owner
        .query(
            "SELECT session_date, start_time, end_time, \
             ((session_date + start_time) AT TIME ZONE 'Europe/Paris' AT TIME ZONE 'UTC')::time \
             FROM sessions WHERE school_id = $1 AND group_id = $2 AND session_date >= $3 AND session_date < $4 ORDER BY session_date",
            &[&ids::NOUR, &group, &s_from, &s_to],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
        .collect();
    assert!(rows.iter().any(|r| r.0 < dst) && rows.iter().any(|r| r.0 >= dst), "sessions on both sides of {dst}: {rows:?}");
    assert!(rows.iter().all(|r| r.1 == t("08:00") && r.2 == t("09:00")), "08:00 local on both sides: {rows:?}");
    assert_ne!(rows.first().unwrap().3, rows.last().unwrap().3, "the same local start crosses a real UTC offset change");
}

// ---------------------------------------------------------------------------------------------
// R12 and US3 T056: what the sessions hold in place

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_with_sessions_is_in_use_until_they_are_withdrawn() {
    let Some(db) = TestDb::start().await else { return };
    let (regular, _, _, today_) = published_week(&db, 7).await;

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let refused = groups::archive(&req, gid::SIDR_QURAN_CIRCLE, today_, "انتهى الفوج").await;
    assert!(matches!(refused, Err(groups::Refusal::GroupInUse)), "{refused:?}");
    drop(req);

    // The version has not started: withdrawing it withdraws every session it made.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    db::timetable::publish::withdraw(&req, regular, new_id(), today_, "نشر بالخطأ").await.unwrap();
    req.commit().await.unwrap();
    run_windows(&db, ids::SIDR, today_, term_end(&db).await).await;
    let live: i64 = db.owner.query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND status <> 'withdrawn'", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(live, 0, "every session is withdrawn, none deleted");

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let archived = groups::archive(&req, gid::SIDR_QURAN_CIRCLE, today_, "انتهى الفوج").await.unwrap();
    assert!(archived.archived);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_term_cannot_end_before_a_taught_session_and_can_end_after_it() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, today_) = published_week(&db, 7).await;
    let date = from + Duration::days(14);
    let id: Uuid = db
        .owner
        .query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &date])
        .await
        .unwrap()
        .get(0);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    req.tx.query_one("SELECT app.lock_session($1, true)", &[&id]).await.unwrap();
    let term = terms::get(&req.tx, cal::SIDR_TERM_1).await.unwrap().unwrap();
    let input = |ends_on| db::calendar::TermInput { label: term.label.clone(), starts_on: term.starts_on, ends_on };

    // The taught session is on `date`: a term that ends on that day (exclusive) leaves it outside.
    let refused = terms::update(&req, term.id, &input(date)).await;
    assert!(matches!(refused, Err(db::calendar::Refusal::TermHasTaughtSessions)), "{refused:?}");
    let accepted = terms::update(&req, term.id, &input(date + Duration::days(1))).await.unwrap();
    assert_eq!(accepted.ends_on, date + Duration::days(1));
    let _ = today_;
}

// ---------------------------------------------------------------------------------------------
// The date rules of a publish, and the audit trail

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn publish_refuses_a_past_first_day_and_a_stale_preview_and_a_withdrawal_reopens_the_predecessor() {
    let Some(db) = TestDb::start().await else { return };
    let (first, keys, from, today_) = published_week(&db, 0).await;

    // A draft whose first day has passed since it was made is refused at publish.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let next = on_or_after(today_ + Duration::days(7), 7);
    let second = draft(&req, today_, Kind::Regular, "الثاني", next, None, Some(first)).await;
    let preview = db::timetable::preview::preview(&req, second.id, today_, &PublishInput::default()).await.unwrap();
    assert_eq!(preview.replaces.as_ref().map(|r| r.id), Some(first));
    // The preview is rolled back: the draft is a draft still and the current version is untouched.
    assert_eq!(versions::get(&req.tx, second.id).await.unwrap().unwrap().status, "draft");
    assert_eq!(versions::get(&req.tx, first).await.unwrap().unwrap().effective_to, None);
    req.commit().await.unwrap();
    db.owner.execute("UPDATE timetables SET effective_from = current_date - 1 WHERE id = $1", &[&second.id]).await.unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let past = db::timetable::publish::publish(&req, second.id, new_id(), today_, &PublishInput::default()).await;
    assert!(matches!(past, Err(Refusal::EffectiveDateInPast)), "{past:?}");
    drop(req);
    db.owner.execute("UPDATE timetables SET effective_from = $2 WHERE id = $1", &[&second.id, &next]).await.unwrap();

    // The first version is published and current; a preview that expected another replaced version is stale.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let stale = db::timetable::publish::publish(&req, second.id, new_id(), today_, &PublishInput { replaces: Some(Some(new_id())), confirm_withdrawn_one_offs: false }).await;
    assert!(matches!(stale, Err(Refusal::TimetableStale)), "{stale:?}");
    drop(req);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let stale_none = db::timetable::publish::publish(&req, second.id, new_id(), today_, &PublishInput { replaces: Some(None), confirm_withdrawn_one_offs: false }).await;
    assert!(matches!(stale_none, Err(Refusal::TimetableStale)), "a preview that saw no predecessor is stale too: {stale_none:?}");
    drop(req);

    // Publish it for real (the preview's own id), then withdraw it before it starts: the first is current again.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let published = db::timetable::publish::publish(&req, second.id, new_id(), today_, &PublishInput { replaces: Some(Some(first)), confirm_withdrawn_one_offs: false }).await.unwrap();
    assert_eq!(published.timetable.replaces_id, Some(first));
    assert_eq!(versions::get(&req.tx, first).await.unwrap().unwrap().status, "superseded");
    assert_eq!(versions::get(&req.tx, first).await.unwrap().unwrap().effective_to, Some(next));
    req.commit().await.unwrap();

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let started = db::timetable::publish::withdraw(&req, first, new_id(), today_, "لا").await;
    assert!(matches!(started, Err(Refusal::NotPublished)), "a superseded version cannot be withdrawn: {started:?}");
    drop(req);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let withdrawn = db::timetable::publish::withdraw(&req, second.id, new_id(), today_, "عدنا إلى الجدول السابق").await.unwrap();
    assert_eq!(withdrawn.timetable.status, "withdrawn");
    let reopened = versions::get(&req.tx, first).await.unwrap().unwrap();
    assert_eq!((reopened.status.as_str(), reopened.effective_to), ("published", None), "the predecessor is open-ended again");
    req.commit().await.unwrap();
    let _ = (keys, from);

    // A version that has started cannot be withdrawn.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let started = db::timetable::publish::withdraw(&req, first, new_id(), today_, "متأخر").await;
    assert!(matches!(started, Err(Refusal::TimetableStarted)), "{started:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn publish_clone_discard_and_withdraw_are_audited_with_who_what_and_why() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today_ = today(&req).await.unwrap();
    let from = on_or_after(today_ + Duration::days(7), 7);
    let tt = draft(&req, today_, Kind::Regular, "الأسبوع", from, None, None).await;
    week(&req, today_, tt.id).await;
    let published = publish(&req, tt.id, today_).await;
    let publication = published.publication.id;
    // A clone and a discard, and a withdrawal with its reason.
    let clone = draft(&req, today_, Kind::Special, "رمضان", from, Some(from + Duration::days(21)), Some(tt.id)).await;
    versions::discard(&req, clone.id, Some("غير مطلوب")).await.unwrap();
    db::timetable::publish::withdraw(&req, tt.id, new_id(), today_, "نشر بالخطأ").await.unwrap();

    let events: Vec<(String, String, Option<String>, serde_json::Value, Uuid)> = req
        .tx
        .query("SELECT action, entity_type, reason, changes, entity_id FROM audit_events WHERE request_id = $1 ORDER BY action", &[&req.request_id])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
        .collect();
    let actions_seen: Vec<&str> = events.iter().map(|e| e.0.as_str()).collect();
    for expected in [actions::CLONED, actions::DISCARDED, actions::PUBLISHED, actions::WITHDRAWN] {
        assert!(actions_seen.contains(&expected), "{expected} in {actions_seen:?}");
    }
    let published_event = events.iter().find(|e| e.0 == actions::PUBLISHED).unwrap();
    assert_eq!((published_event.1.as_str(), published_event.4), ("timetable", tt.id));
    assert_eq!(published_event.3["effective_from"][1], from.to_string(), "{}", published_event.3);
    assert_eq!(published_event.3["slots"][1]["added"], 6);
    assert_eq!(published_event.3["publication_id"][1], publication.to_string());
    let withdrawn = events.iter().find(|e| e.0 == actions::WITHDRAWN).unwrap();
    assert_eq!(withdrawn.2.as_deref(), Some("نشر بالخطأ"));
    let who: (String, Option<Uuid>) = req
        .tx
        .query_one("SELECT actor_kind::text, actor_membership_id FROM audit_events WHERE request_id = $1 AND action = $2", &[&req.request_id, &actions::PUBLISHED])
        .await
        .map(|r| (r.get(0), r.get(1)))
        .unwrap();
    assert_eq!(who, ("user".to_string(), Some(ids::MEMBERSHIP_SIDR_DIRECTOR)), "who published which version");
}

// ---------------------------------------------------------------------------------------------
// 064: the planned date is the key, and a weekly change reconciles only its slots

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lesson_moved_to_another_day_is_not_generated_again_and_a_holiday_on_its_new_day_cancels_it() {
    let Some(db) = TestDb::start().await else { return };
    let (_, keys, from, _) = published_week(&db, 7).await;
    let planned = from + Duration::days(14);
    let moved_to = planned + Duration::days(2);
    db.owner
        .execute("UPDATE sessions SET session_date = $3, overridden = '{date}' WHERE slot_key = $1 AND slot_date = $2", &[&keys["first_sun"], &planned, &moved_to])
        .await
        .unwrap();
    let before = snapshot(&db, ids::SIDR).await;
    assert_eq!(run_windows(&db, ids::SIDR, from, term_end(&db).await).await, db::timetable::reconcile::Counts::default());
    assert_eq!(snapshot(&db, ids::SIDR).await, before);

    let publication = new_id();
    db.owner
        .execute(
            "INSERT INTO timetable_publications (id, school_id, kind, published_by, affected_from, affected_to) VALUES ($1, $2, 'changes', $3, current_date, current_date + 1)",
            &[&publication, &ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, status, publication_id, created_by) \
             VALUES (app.uuid_v7(), $1, 'holiday', 'عطلة', $2, $3, 'published', $4, $5)",
            &[&ids::SIDR, &moved_to, &(moved_to + Duration::days(1)), &publication, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    run_windows(&db, ids::SIDR, from, term_end(&db).await).await;
    let after = snapshot(&db, ids::SIDR).await;
    assert_eq!(after[&(keys["first_sun"], moved_to)].3, "cancelled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconciling_chosen_slots_leaves_the_others_alone_over_the_whole_term() {
    let Some(db) = TestDb::start().await else { return };
    let (tt, keys, from, _) = published_week(&db, 7).await;
    let day = from + Duration::days(14);
    let change = owner_change(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // Two lessons end from `day`; only one is reconciled.
    for name in ["first_sun", "third_sun"] {
        db.owner
            .execute("UPDATE timetable_slots SET valid_to = $3, closed_by_change_id = $4 WHERE timetable_id = $1 AND slot_key = $2", &[&tt, &keys[name], &day, &change])
            .await
            .unwrap();
    }
    let before = snapshot(&db, ids::SIDR).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let counts = db::timetable::reconcile::reconcile_slots(&req.tx, day, term_end(&db).await, &[keys["first_sun"]]).await.unwrap();
    req.commit().await.unwrap();
    let after = snapshot(&db, ids::SIDR).await;
    let changed: Vec<_> = before.iter().filter(|(k, row)| after.get(*k) != Some(*row)).map(|(k, _)| *k).collect();
    assert_eq!(changed.len() as i64, counts.withdrawn);
    assert!(counts.withdrawn > 0 && counts.created == 0);
    assert!(changed.iter().all(|(key, date)| *key == keys["first_sun"] && *date >= day), "{changed:?}");
}
