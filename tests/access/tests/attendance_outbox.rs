//! The attendance outbox (feature 004 T015; research R12; data-model.md `Attendance outbox`).
//!
//! A row is written in the same transaction as its change and rolls back with it; one `dedupe_key` is one
//! row; payloads hold ids only; the sweep returns what waited long enough with the exponential spacing and the
//! cap of six attempts; messages carry at most 25 ids of one school; a second reminder in the same clock hour
//! finds its key; and the sweep enters each school through `app.begin_job`.

use std::sync::Arc;

use access_tests::attendance::{School004, Who, act_as, seed_both_schools, start};
use access_tests::{TestDb, new_id, sqlstate};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{EventsMessage, MemoryEventsQueue, outbox_sweep};
use chrono::{DateTime, Duration, Utc};
use db::outbox::{self, NewRow};
use db::tokio_postgres::Client;
use domain::events::{Event, MAX_ATTEMPTS};
use seed::ids;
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

async fn setup() -> Option<(TestDb, School004, School004)> {
    let db = start().await?;
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    Some((db, sidr, nour))
}

async fn due(db: &TestDb, now: DateTime<Utc>) -> Vec<Uuid> {
    let mut app = db.app().await;
    let request = act_as(db, &mut app, Who::Director).await;
    outbox::due_for_sweep(&request.tx, now, 100).await.unwrap().into_iter().map(|r| r.id).collect()
}

async fn count(db: &TestDb, key: &str) -> i64 {
    db.owner.query_one("SELECT count(*) FROM attendance_outbox WHERE dedupe_key = $1", &[&key]).await.unwrap().get(0)
}

/// Moves a row's clock back, as the owner (the application role may not write `created_at`).
async fn age(db: &TestDb, id: Uuid, minutes: i64, attempts: i16) {
    db.owner
        .execute(
            "UPDATE attendance_outbox SET created_at = now() - make_interval(mins => $2::int), enqueued_at = NULL, processed_at = NULL, attempts = $3 WHERE id = $1",
            &[&id, &i32::try_from(minutes).unwrap(), &attempts],
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_an_outbox_row_is_written_with_its_change_and_rolls_back_with_it() {
    let Some((db, s, _)) = setup().await else { return };
    let event = Event::absence_reported(new_id());
    let key = event.dedupe_key.clone();

    // Written, then the request is dropped without a commit: nothing remains.
    {
        let mut app = db.app().await;
        let request = act_as(&db, &mut app, Who::Director).await;
        let written = outbox::write(&request.tx, &[NewRow::new(new_id(), event.clone())]).await.unwrap();
        assert_eq!(written.len(), 1);
        assert_eq!(count(&db, &key).await, 0, "not visible before the commit");
    }
    assert_eq!(count(&db, &key).await, 0, "a rolled-back change leaves no event");

    // Written and committed: one row, of the actor's school.
    let mut app = db.app().await;
    let request = act_as(&db, &mut app, Who::Director).await;
    outbox::write(&request.tx, &[NewRow::new(new_id(), event.clone())]).await.unwrap();
    request.commit().await.unwrap();
    assert_eq!(count(&db, &key).await, 1);
    let school: Uuid = db.owner.query_one("SELECT school_id FROM attendance_outbox WHERE dedupe_key = $1", &[&key]).await.unwrap().get(0);
    assert_eq!(school, ids::SIDR);
    let _ = s;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_the_same_dedupe_key_never_creates_a_second_row_and_payloads_hold_ids_only() {
    let Some((db, ..)) = setup().await else { return };
    let (session, absence, decision) = (new_id(), new_id(), new_id());
    let event = Event::cover_decided(decision, session, absence);
    let mut app = db.app().await;
    let request = act_as(&db, &mut app, Who::Director).await;
    let first = outbox::write(&request.tx, &[NewRow::new(new_id(), event.clone())]).await.unwrap();
    let again = outbox::write(&request.tx, &[NewRow::new(new_id(), event.clone()), NewRow::new(new_id(), Event::absence_confirmed(absence))]).await.unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(again.len(), 1, "the replayed event is not written again; the new one is");
    assert_eq!(again[0].dedupe_key, format!("absence.confirmed:{absence}"));
    request.commit().await.unwrap();
    assert_eq!(count(&db, &event.dedupe_key).await, 1);

    // The payload is ids, as strings of uuids.
    let payload: serde_json::Value = db.owner.query_one("SELECT payload FROM attendance_outbox WHERE dedupe_key = $1", &[&event.dedupe_key]).await.unwrap().get(0);
    let object = payload.as_object().expect("an object");
    assert_eq!(object.len(), 3);
    for (name, value) in object {
        let text = value.as_str().unwrap_or_else(|| panic!("{name} is not a string"));
        assert!(Uuid::parse_str(text).is_ok(), "{name} is not an id: {text}");
    }

    // The table refuses a payload that carries a name or a number, whoever writes it.
    for (what, payload) in [
        ("a name", serde_json::json!({"student_name": "Amina"})),
        ("a nested name", serde_json::json!({"ids": [{"label": "Khaled"}]})),
        ("a non-object", serde_json::json!(["x"])),
    ] {
        let err = db
            .owner
            .execute(
                "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) VALUES ($1, $2, 'absence.reported', $3, $4)",
                &[&new_id(), &ids::SIDR, &format!("bad:{}", new_id()), &payload],
            )
            .await
            .expect_err(what);
        assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{what}: {err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_the_sweep_returns_unprocessed_rows_with_exponential_spacing_and_stops_at_six_attempts() {
    let Some((db, ..)) = setup().await else { return };
    let mut app = db.app().await;
    let request = act_as(&db, &mut app, Who::Director).await;
    let rows: Vec<Uuid> = (0..4).map(|_| new_id()).collect();
    let events: Vec<NewRow> = rows.iter().map(|id| NewRow::new(*id, Event::absence_reported(new_id()))).collect();
    outbox::write(&request.tx, &events).await.unwrap();
    request.commit().await.unwrap();
    let now: DateTime<Utc> = db.owner.query_one("SELECT now()", &[]).await.unwrap().get(0);


    // The seeded fixture row is fresh; ours are 1 minute (too young), 3 minutes (due), then attempt 1 at 3 minutes
    // (needs 4: not due) and attempt 1 at 5 minutes (due).
    age(&db, rows[0], 1, 0).await;
    age(&db, rows[1], 3, 0).await;
    age(&db, rows[2], 3, 1).await;
    age(&db, rows[3], 5, 1).await;
    let found = due(&db, now).await;
    assert!(!found.contains(&rows[0]), "younger than 2 minutes");
    assert!(found.contains(&rows[1]), "older than 2 minutes with no attempt");
    assert!(!found.contains(&rows[2]), "one attempt asks for 4 minutes");
    assert!(found.contains(&rows[3]), "one attempt, older than 4 minutes");

    // The spacing is 2 minutes times 2 to the attempts; the rule is the domain's.
    for attempts in 0..MAX_ATTEMPTS {
        let wait = 2i64 << attempts;
        age(&db, rows[0], wait + 1, i16::from(attempts)).await;
        assert!(due(&db, now).await.contains(&rows[0]), "attempt {attempts}: due after {} minutes", wait + 1);
        assert!(domain::events::sweep_is_due(attempts, now - Duration::minutes(wait + 1), now));
        age(&db, rows[0], wait - 1, i16::from(attempts)).await;
        assert!(!due(&db, now).await.contains(&rows[0]), "attempt {attempts}: not due after {} minutes", wait - 1);
    }

    // At six attempts the row is no longer swept, however old, and is only counted.
    age(&db, rows[0], 60 * 24, i16::from(MAX_ATTEMPTS)).await;
    assert!(!due(&db, now).await.contains(&rows[0]));
    let mut app = db.app().await;
    let request = act_as(&db, &mut app, Who::Director).await;
    let scan = outbox::scan(&request.tx, now, 100).await.unwrap();
    assert!(!scan.due.contains(&rows[0]));
    assert!(scan.exhausted >= 1);
    // A processed row is never swept.
    outbox::mark_processed(&request.tx, &[rows[1]], now).await.unwrap();
    let scan = outbox::scan(&request.tx, now, 100).await.unwrap();
    assert!(!scan.due.contains(&rows[1]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_message_carries_at_most_25_ids_of_one_school() {
    let school = ids::SIDR;
    let many: Vec<Uuid> = (0..60).map(|_| new_id()).collect();
    let messages = EventsMessage::for_ids(school, &many);
    assert_eq!(messages.iter().map(|m| m.outbox_ids.len()).collect::<Vec<_>>(), vec![25, 25, 10]);
    assert!(messages.iter().all(|m| m.school_id == school));
    assert_eq!(messages.iter().flat_map(|m| m.outbox_ids.clone()).collect::<Vec<_>>(), many);
    assert!(EventsMessage::for_ids(school, &[]).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_second_reminder_in_the_same_clock_hour_finds_its_key() {
    let Some((db, s, _)) = setup().await else { return };
    let at = Utc::now();
    let first = Event::register_reminder(s.rows.session, at);
    let second = Event::register_reminder(s.rows.session, at + Duration::seconds(1));
    let next_hour = Event::register_reminder(s.rows.session, at + Duration::hours(1));
    // Same hour: the same key; the next hour's is another.
    if domain::events::hour_stamp(at) == domain::events::hour_stamp(at + Duration::seconds(1)) {
        assert_eq!(first.dedupe_key, second.dedupe_key);
    }
    assert_ne!(first.dedupe_key, next_hour.dedupe_key);

    let mut app = db.app().await;
    let request = act_as(&db, &mut app, Who::DeskAdmin).await;
    assert!(outbox::created_at_of(&request.tx, &first.dedupe_key).await.unwrap().is_none());
    assert_eq!(outbox::write(&request.tx, &[NewRow::new(new_id(), first.clone())]).await.unwrap().len(), 1);
    let again = outbox::write(&request.tx, &[NewRow::new(new_id(), first.clone())]).await.unwrap();
    assert!(again.is_empty(), "the second reminder of the hour writes nothing");
    assert!(outbox::created_at_of(&request.tx, &first.dedupe_key).await.unwrap().is_some(), "and the caller can answer with the time of the first");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_the_sweep_enters_each_school_through_begin_job_and_counts_the_attempt() {
    let Some((db, sidr, nour)) = setup().await else { return };
    let db = Arc::new(db);
    let handle = Db::new(TestSource(db.clone()));
    // Both schools hold a fixture outbox row (`seed_both_schools`); make them old enough.
    age(&db, sidr.outbox, 10, 0).await;
    age(&db, nour.outbox, 10, 0).await;
    let queue = MemoryEventsQueue::default();
    let now_ms = u64::try_from(Utc::now().timestamp_millis()).unwrap();
    let summary = outbox_sweep(&handle, &queue, now_ms).await.expect("a sweep");
    assert!(summary.schools >= 2, "every active school is entered: {summary:?}");
    assert_eq!(summary.resent, 2);

    // One message per school, each naming only that school's row.
    let mut messages = queue.messages();
    messages.sort_by_key(|m| m.school_id);
    assert_eq!(messages.len(), 2);
    for message in &messages {
        let expected = if message.school_id == ids::SIDR { sidr.outbox } else { nour.outbox };
        assert_eq!(message.outbox_ids, vec![expected]);
    }
    // The attempt is counted and the time recorded, in the school's own transaction.
    for id in [sidr.outbox, nour.outbox] {
        let row = db.owner.query_one("SELECT attempts, enqueued_at IS NOT NULL FROM attendance_outbox WHERE id = $1", &[&id]).await.unwrap();
        assert_eq!((row.get::<_, i16>(0), row.get::<_, bool>(1)), (1, true));
    }
    // A second tick right after finds nothing due (the next attempt waits 4 minutes).
    let again = outbox_sweep(&handle, &queue, now_ms + 1_000).await.expect("a second sweep");
    assert_eq!(again.resent, 0);
    assert_eq!(queue.messages().len(), 2);
}

/// Features after 004 add kinds this enum does not list (`session_change.notify`). One such row once failed the
/// sweep of every school, so every kind the database accepts goes through it here.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_the_sweep_re_enqueues_every_kind_the_database_accepts() {
    let Some((db, _, _)) = setup().await else { return };
    db.owner.execute("UPDATE attendance_outbox SET processed_at = now()", &[]).await.unwrap();
    let kinds = db
        .owner
        .execute(
            "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload, created_at) \
             SELECT gen_random_uuid(), $1, k, 'every-kind:' || k, '{}', now() - interval '1 hour' \
               FROM unnest(enum_range(NULL::outbox_kind)) k",
            &[&ids::SIDR],
        )
        .await
        .unwrap();
    let handle = Db::new(TestSource(Arc::new(db)));
    let now_ms = u64::try_from(Utc::now().timestamp_millis()).unwrap();
    let summary = outbox_sweep(&handle, &MemoryEventsQueue::default(), now_ms).await.expect("a sweep");
    assert_eq!(summary.resent as u64, kinds);
}
