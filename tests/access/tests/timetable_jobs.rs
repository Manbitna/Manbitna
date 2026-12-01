//! The queue consumer and the daily catch-up of session generation (feature 003 US4 T070; research R4, R17).
//!
//! `timetable.materialise` enters the database through `app.begin_job(school_id)`, one school per message; a
//! retried message is harmless; a publish sends at most 8 messages per 16-week term, in one batch;
//! `timetable.catch_up` enqueues one message per `app.active_school_ids()` in one batch and does no reconcile
//! work itself; and the consumer of a catch-up message reconciles only its first 14-day window and re-sends the
//! rest of the range as one follow-up message.

use std::sync::Arc;

use access_tests::timetable::{add_slot, draft, new_slot, on_or_after, publish};
use access_tests::{TestDb, new_id};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{MemoryTimetableQueue, TimetableMessage, materialise, materialise_all, send_windows, timetable_catch_up};
use chrono::{Duration, NaiveDate};
use db::tokio_postgres::Client;
use db::timetable::today;
use domain::timetable::Kind;
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use uuid::Uuid;

struct TestSource(Arc<TestDb>);
struct TestHolder(Client);

impl Holder for TestHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for TestSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestHolder(self.0.app().await))) })
    }
}

const NOW_MS: u64 = 1_790_000_000_000;

/// Sidr's week published from next Sunday, committed; only the first 14 days exist. Returns the publication's
/// windows, its id and the dates.
async fn published(db: &Arc<TestDb>) -> (Vec<(NaiveDate, NaiveDate)>, Uuid, NaiveDate, NaiveDate, NaiveDate) {
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let from = on_or_after(today + Duration::days(7), 7);
    let tt = draft(&req, today, Kind::Regular, "الأسبوع", from, None, None).await;
    for (group, weekday, start, end, teacher, room) in [
        (gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        (gid::SIDR_FIRST_A, 1, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        (gid::SIDR_SECOND_B, 7, "08:00", "09:00", Some(gid::STAFF_SIDR_HALA), cal::SIDR_ROOM_2),
        (gid::SIDR_QURAN_CIRCLE, 3, "14:00", "15:00", Some(staff::STAFF_SIDR_SAID), cal::SIDR_ROOM_QURAN),
    ] {
        add_slot(&req, today, new_slot(tt.id, group, weekday, start, end, teacher, Some(room))).await;
    }
    let p = publish(&req, tt.id, today).await;
    req.commit().await.unwrap();
    let end: NaiveDate = db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0);
    (p.windows, p.publication.id, today, from, end)
}

async fn session_count(db: &TestDb, school: Uuid) -> i64 {
    db.owner.query_one("SELECT count(*) FROM sessions WHERE school_id = $1", &[&school]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_consumer_enters_through_begin_job_for_one_school_and_a_retried_message_is_harmless() {
    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    let handle = Db::new(TestSource(db.clone()));
    let (windows, publication, ..) = published(&db).await;
    let nour_before = session_count(&db, ids::NOUR).await;
    let message = TimetableMessage::window(ids::SIDR, Some(publication), windows[0].0, windows[0].1);

    let first = materialise(&handle, &message, NOW_MS).await.unwrap();
    assert!(first.ran && first.counts.created > 0 && first.counts.created <= 300, "{first:?}");
    assert_eq!(first.follow_up, None, "a one-window message has no remainder");
    let rows: Vec<(Uuid, String)> = db
        .owner
        .query("SELECT id, status::text FROM sessions WHERE school_id = $1 ORDER BY id", &[&ids::SIDR])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();

    // The audit trail has the job's summary under the system actor of that school only.
    let events: Vec<(String, String, Uuid)> = db
        .owner
        .query("SELECT action, actor_kind::text, school_id FROM audit_events WHERE action = 'timetable.materialised'", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    assert_eq!(events, vec![("timetable.materialised".to_string(), "system".to_string(), ids::SIDR)]);
    assert_eq!(session_count(&db, ids::NOUR).await, nour_before, "a Sidr message touches no Nour session");

    // The same message again: the same rows, the same ids, nothing changed.
    let again = materialise(&handle, &message, NOW_MS).await.unwrap();
    assert_eq!(again.counts, Default::default());
    let rows_again: Vec<(Uuid, String)> = db
        .owner
        .query("SELECT id, status::text FROM sessions WHERE school_id = $1 ORDER BY id", &[&ids::SIDR])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert_eq!(rows, rows_again);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_sends_at_most_eight_windows_in_one_batch_and_the_progress_banner_finishes() {
    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    let handle = Db::new(TestSource(db.clone()));
    let (windows, publication, today, from, end) = published(&db).await;

    // At most 8 messages for a 16-week term; each window at most 14 days and they follow each other.
    assert!(!windows.is_empty() && windows.len() <= 8, "{windows:?}");
    assert!(windows.iter().all(|(a, b)| (*b - *a).num_days() <= 14));
    assert_eq!(windows.first().unwrap().0, from + Duration::days(14));
    assert_eq!(windows.last().unwrap().1, end);
    assert!(windows.windows(2).all(|w| w[0].1 == w[1].0));
    assert_eq!(domain::timetable::windows(from, from + Duration::days(16 * 7)).len(), 8, "a 16-week term is 8 windows");

    let queue = MemoryTimetableQueue::default();
    send_windows(&queue, ids::SIDR, publication, &windows).await.unwrap();
    assert_eq!(queue.batches().len(), 1, "one batch send");
    let messages = queue.messages();
    assert_eq!(messages.len(), windows.len());
    assert!(messages.iter().all(|m| m.school_id == ids::SIDR && m.publication_id == Some(publication)));

    // The publication is pending until the last window ran, and its progress only moves forward.
    let progress = |db: Arc<TestDb>| async move {
        let r = db.owner.query_one("SELECT materialised_until, materialised_at IS NOT NULL FROM timetable_publications WHERE id = $1", &[&publication]).await.unwrap();
        (r.get::<_, Option<NaiveDate>>(0), r.get::<_, bool>(1))
    };
    assert_eq!(progress(db.clone()).await, (Some(from + Duration::days(14)), false));
    let mut last = None;
    for m in &messages {
        let done = materialise(&handle, m, NOW_MS).await.unwrap();
        assert!(done.counts.created <= 300, "no handler run touches more than one window's rows: {done:?}");
        let (until, finished) = progress(db.clone()).await;
        assert!(until >= last, "progress never goes back");
        last = until;
        assert_eq!(finished, m == messages.last().unwrap());
    }
    assert_eq!(last, Some(end));
    let _ = today;
    let pending: i64 = db.owner.query_one("SELECT count(*) FROM timetable_publications WHERE kind = 'timetable' AND materialised_at IS NULL", &[]).await.unwrap().get(0);
    assert_eq!(pending, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_catch_up_sends_one_message_per_active_school_in_one_batch_and_does_no_reconcile_work() {
    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    let handle = Db::new(TestSource(db.clone()));
    published(&db).await;
    let before = session_count(&db, ids::SIDR).await;
    let audit_before: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);

    let queue = MemoryTimetableQueue::default();
    let sent = timetable_catch_up(&handle, &queue).await.unwrap();
    let batches = queue.batches();
    assert_eq!(batches.len(), 1, "one batch send");
    assert_eq!(sent, batches[0].len());
    let mut schools: Vec<Uuid> = batches[0].iter().map(|m| m.school_id).collect();
    schools.sort();
    let mut active: Vec<Uuid> = db.owner.query("SELECT id FROM schools WHERE status IN ('active', 'suspended')", &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
    active.sort();
    assert_eq!(schools, active, "one message per app.active_school_ids()");
    assert!(batches[0].iter().all(|m| m.publication_id.is_none() && m.from.is_none() && m.to.is_none()), "a catch-up message carries no dates");

    // No reconcile work in the tick: not a session, not an audit event.
    assert_eq!(session_count(&db, ids::SIDR).await, before);
    assert_eq!(db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get::<_, i64>(0), audit_before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_consumer_of_a_catch_up_message_reconciles_one_window_and_re_sends_the_rest_as_one_message() {
    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    let handle = Db::new(TestSource(db.clone()));
    let (_, _, today, from, end) = published(&db).await;
    let message = TimetableMessage::catch_up(ids::SIDR);

    let first = materialise(&handle, &message, NOW_MS).await.unwrap();
    assert!(first.ran);
    // Only [today, today + 14) was reconciled (the publish had made it already, so nothing changed), and the
    // remainder of today .. the end of the furthest term is one follow-up message with explicit dates.
    let follow = first.follow_up.clone().expect("a follow-up for the rest of the range");
    assert_eq!((follow.school_id, follow.publication_id), (ids::SIDR, None));
    assert_eq!(follow.from.as_deref(), Some((today + Duration::days(14)).to_string().as_str()));
    assert_eq!(follow.to.as_deref(), Some(end.to_string().as_str()));

    // Nothing beyond the first window exists yet: the consumer did one window and stopped.
    let beyond: i64 = db
        .owner
        .query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND session_date >= $2", &[&ids::SIDR, &(today + Duration::days(28))])
        .await
        .unwrap()
        .get(0);
    assert_eq!(beyond, 0);
    // Each following message reconciles its own first window again, one at a time, until the term is covered.
    let windows = materialise_all(&handle, follow, NOW_MS).await.unwrap();
    assert!(windows >= 2, "{windows}");
    let last: NaiveDate = db.owner.query_one("SELECT max(session_date) FROM sessions WHERE school_id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    assert!(last >= end - Duration::days(7) && last < end, "{last} against the term end {end}; from {from}");
    // The catch-up repairs a gap: delete nothing, but withdraw a session by hand and let the next day's run restore it.
    db.owner
        .execute("UPDATE sessions SET status = 'withdrawn' WHERE school_id = $1 AND session_date = (SELECT min(session_date) FROM sessions WHERE school_id = $1 AND session_date > $2)", &[&ids::SIDR, &(today + Duration::days(20))])
        .await
        .unwrap();
    let windows = materialise_all(&handle, TimetableMessage::catch_up(ids::SIDR), NOW_MS).await.unwrap();
    assert!(windows >= 1);
    let withdrawn: i64 = db.owner.query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND status = 'withdrawn'", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(withdrawn, 0, "the catch-up restored what was missing");
    let _ = new_id;
}
