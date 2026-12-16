//! The events 004 emits (T031; research R12): the six kinds (and feature 020's arrival), their dedupe keys and id-only payloads, the
//! queue message chunking and the sweep rule. The outbox suite (`tests/access/tests/attendance_outbox.rs`)
//! holds the database to the same rules.

use chrono::{Duration, TimeZone, Utc};
use domain::attendance::Mark;
use domain::events::{
    Event, MAX_ATTEMPTS, MESSAGE_MAX_IDS, MarkOrSeq, OutboxKind, PayloadValue, chunks, hour_stamp,
    mark_is_notified, sweep_is_due,
};
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

#[test]
fn attendance_events_there_are_seven_kinds_with_their_database_names() {
    let names: Vec<&str> = OutboxKind::ALL.iter().map(|k| k.as_str()).collect();
    assert_eq!(
        names,
        [
            "absence.reported",
            "absence.confirmed",
            "absence.withdrawn",
            "cover.decided",
            "register.reminder",
            "attendance.visible",
            "attendance.arrived"
        ]
    );
    for kind in OutboxKind::ALL {
        assert_eq!(OutboxKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(OutboxKind::parse("absence.reported "), None);
}

#[test]
fn attendance_events_the_dedupe_key_of_each_kind_is_the_one_of_the_data_model() {
    let (absence, decision, session, register, student, mark) =
        (id(1), id(2), id(3), id(4), id(5), id(6));
    assert_eq!(
        Event::absence_reported(absence).dedupe_key,
        format!("absence.reported:{absence}")
    );
    assert_eq!(
        Event::absence_confirmed(absence).dedupe_key,
        format!("absence.confirmed:{absence}")
    );
    assert_eq!(
        Event::absence_withdrawn(absence).dedupe_key,
        format!("absence.withdrawn:{absence}")
    );
    assert_eq!(
        Event::cover_decided(decision, session, absence).dedupe_key,
        format!("cover.decided:{decision}")
    );
    let at = Utc.with_ymd_and_hms(2026, 11, 29, 7, 45, 12).unwrap();
    assert_eq!(
        Event::register_reminder(session, at).dedupe_key,
        format!("register.reminder:{session}:2026112907")
    );
    assert_eq!(
        Event::attendance_visible(register, student, mark, MarkOrSeq::Mark(Mark::Absent))
            .dedupe_key,
        format!("attendance.visible:{register}:{student}:absent")
    );
    assert_eq!(
        Event::attendance_visible(register, student, mark, MarkOrSeq::Seq(2)).dedupe_key,
        format!("attendance.visible:{register}:{student}:2")
    );
    // Feature 020: one arrival per register and student, whatever the number of scans.
    assert_eq!(
        Event::attendance_arrived(register, student).dedupe_key,
        format!("attendance.arrived:{register}:{student}")
    );
}

#[test]
fn attendance_events_a_decision_and_a_change_notify_separately_and_an_absence_only_once() {
    // One per decision: a change is a new decision, so it notifies again.
    assert_ne!(
        Event::cover_decided(id(1), id(9), id(8)).dedupe_key,
        Event::cover_decided(id(2), id(9), id(8)).dedupe_key
    );
    // One per absence: replaying the report writes the same key.
    assert_eq!(
        Event::absence_reported(id(1)).dedupe_key,
        Event::absence_reported(id(1)).dedupe_key
    );
    // The same mark released twice is one event; a correction is another.
    let released = Event::attendance_visible(id(1), id(2), id(3), MarkOrSeq::Mark(Mark::Late));
    let corrected = Event::attendance_visible(id(1), id(2), id(3), MarkOrSeq::Seq(1));
    assert_ne!(released.dedupe_key, corrected.dedupe_key);
}

#[test]
fn attendance_events_the_reminder_limit_is_one_per_register_per_utc_clock_hour() {
    let session = id(7);
    let at = |h, m| Utc.with_ymd_and_hms(2026, 11, 29, h, m, 0).unwrap();
    // Two reminders a few minutes apart in the same hour find the same key.
    assert_eq!(
        Event::register_reminder(session, at(8, 1)).dedupe_key,
        Event::register_reminder(session, at(8, 59)).dedupe_key
    );
    // Two a few minutes apart across an hour boundary are allowed.
    assert_ne!(
        Event::register_reminder(session, at(8, 59)).dedupe_key,
        Event::register_reminder(session, at(9, 1)).dedupe_key
    );
    // Another register has its own limit.
    assert_ne!(
        Event::register_reminder(id(8), at(8, 1)).dedupe_key,
        Event::register_reminder(session, at(8, 1)).dedupe_key
    );
    assert_eq!(
        hour_stamp(Utc.with_ymd_and_hms(2027, 3, 5, 0, 0, 0).unwrap()),
        "2027030500"
    );
}

#[test]
fn attendance_events_payloads_hold_ids_and_numbers_only() {
    let events = [
        Event::absence_reported(id(1)),
        Event::absence_confirmed(id(1)),
        Event::absence_withdrawn(id(1)),
        Event::cover_decided(id(2), id(3), id(1)),
        Event::register_reminder(id(3), Utc.with_ymd_and_hms(2026, 11, 29, 8, 0, 0).unwrap()),
        Event::attendance_visible(id(4), id(5), id(6), MarkOrSeq::Seq(3)),
        Event::attendance_arrived(id(4), id(5)),
    ];
    for event in events {
        assert!(!event.payload.is_empty(), "{:?}", event.kind);
        for (name, value) in &event.payload {
            assert!(
                name.ends_with("_id") || *name == "seq",
                "{:?}: `{name}` is not an id or a sequence",
                event.kind
            );
            assert!(matches!(
                value,
                PayloadValue::Id(_) | PayloadValue::Number(_)
            ));
        }
    }
    let visible = Event::attendance_visible(id(4), id(5), id(6), MarkOrSeq::Seq(3));
    assert!(visible.payload.contains(&("seq", PayloadValue::Number(3))));
}

#[test]
fn attendance_events_a_queue_message_carries_at_most_25_ids() {
    assert_eq!(MESSAGE_MAX_IDS, 25);
    let ids: Vec<Uuid> = (0..60).map(id).collect();
    let sizes: Vec<usize> = chunks(&ids).map(<[Uuid]>::len).collect();
    assert_eq!(sizes, vec![25, 25, 10]);
    assert_eq!(chunks(&[]).count(), 0);
    assert_eq!(chunks(&ids[..25]).count(), 1);
}

#[test]
fn attendance_events_the_sweep_spaces_its_retries_and_stops_at_six_attempts() {
    let touched = Utc.with_ymd_and_hms(2026, 11, 29, 8, 0, 0).unwrap();
    // Attempt 0: after 2 minutes; 1: 4; 2: 8; 3: 16; 4: 32; 5: 64. Strictly older than the spacing.
    for attempts in 0..MAX_ATTEMPTS {
        let spacing = Duration::minutes(2 << attempts);
        assert!(
            !sweep_is_due(attempts, touched, touched + spacing),
            "attempts {attempts}: not yet at exactly the spacing"
        );
        assert!(
            sweep_is_due(attempts, touched, touched + spacing + Duration::seconds(1)),
            "attempts {attempts}"
        );
        assert!(
            !sweep_is_due(attempts, touched, touched + spacing - Duration::minutes(1)),
            "attempts {attempts}"
        );
    }
    // At 6 attempts the row is never swept again.
    assert!(!sweep_is_due(
        MAX_ATTEMPTS,
        touched,
        touched + Duration::days(30)
    ));
}

#[test]
fn attendance_events_families_are_told_of_every_mark_but_present() {
    assert!(mark_is_notified(Mark::Absent));
    assert!(mark_is_notified(Mark::Late));
    assert!(mark_is_notified(Mark::Excused));
    assert!(!mark_is_notified(Mark::Present));
}
