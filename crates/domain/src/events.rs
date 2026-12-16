//! The events feature 004 emits to the outbox and onto `EVENTS_QUEUE` (research R12, R18; data-model.md
//! `Attendance outbox`). Feature 005 delivers them.
//!
//! Six kinds. Each is written to `attendance_outbox` in the same transaction as its change, with a
//! `dedupe_key` that makes a replayed batch, release or tap write nothing twice, and a payload of
//! **ids only**: no names, no numbers. Recipients are not stored: 005 resolves them at delivery, so a
//! guardian's link and flag are checked when the message is sent.
//!
//! The queue message is `{school_id, outbox_ids[<= 25]}`: one school, at most [`MESSAGE_MAX_IDS`] rows
//! ([`chunks`]). The sweep re-enqueues what was never processed ([`sweep_is_due`]), with a spacing that
//! doubles and a cap of [`MAX_ATTEMPTS`], so a missing consumer costs six re-enqueues per row and not one
//! every tick.
//!
//! Pure, no I/O: the database layer turns [`Event::payload`] into jsonb.

use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use uuid::Uuid;

use crate::attendance::Mark;

/// The most outbox rows one queue message carries.
pub const MESSAGE_MAX_IDS: usize = 25;

/// A row is swept at most this many times; at this count it is left alone and only counted in the log.
pub const MAX_ATTEMPTS: u8 = 6;

/// The first sweep spacing, in minutes; it doubles with every attempt.
pub const SWEEP_BASE_MINUTES: i64 = 2;

/// The kind of an event (`outbox_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutboxKind {
    AbsenceReported,
    AbsenceConfirmed,
    AbsenceWithdrawn,
    CoverDecided,
    RegisterReminder,
    AttendanceVisible,
    /// Feature 020: a student checked in; told to the flagged guardians without waiting for release.
    AttendanceArrived,
}

impl OutboxKind {
    pub const ALL: [OutboxKind; 7] = [
        OutboxKind::AbsenceReported,
        OutboxKind::AbsenceConfirmed,
        OutboxKind::AbsenceWithdrawn,
        OutboxKind::CoverDecided,
        OutboxKind::RegisterReminder,
        OutboxKind::AttendanceVisible,
        OutboxKind::AttendanceArrived,
    ];

    /// The database value (`outbox_kind`) and the prefix of the dedupe key.
    pub fn as_str(self) -> &'static str {
        match self {
            OutboxKind::AbsenceReported => "absence.reported",
            OutboxKind::AbsenceConfirmed => "absence.confirmed",
            OutboxKind::AbsenceWithdrawn => "absence.withdrawn",
            OutboxKind::CoverDecided => "cover.decided",
            OutboxKind::RegisterReminder => "register.reminder",
            OutboxKind::AttendanceVisible => "attendance.visible",
            OutboxKind::AttendanceArrived => "attendance.arrived",
        }
    }

    pub fn parse(text: &str) -> Option<OutboxKind> {
        OutboxKind::ALL.into_iter().find(|k| k.as_str() == text)
    }
}

/// A value of a payload: an id, or a count or sequence number. Never a name or a number to dial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadValue {
    Id(Uuid),
    Number(i64),
}

/// An event ready for the outbox: its kind, its dedupe key and its id-only payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub kind: OutboxKind,
    pub dedupe_key: String,
    pub payload: Vec<(&'static str, PayloadValue)>,
}

/// What `attendance.visible` is keyed by: the submitted mark on release, or the correction's `seq`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkOrSeq {
    Mark(Mark),
    Seq(i32),
}

impl MarkOrSeq {
    fn key_part(self) -> String {
        match self {
            MarkOrSeq::Mark(m) => m.as_str().to_string(),
            MarkOrSeq::Seq(n) => n.to_string(),
        }
    }
}

/// The clock hour of the reminder limit, `yyyymmddhh` in UTC.
pub fn hour_stamp(at: DateTime<Utc>) -> String {
    format!(
        "{:04}{:02}{:02}{:02}",
        at.year(),
        at.month(),
        at.day(),
        at.hour()
    )
}

impl Event {
    /// An absence was reported or entered: one per absence.
    pub fn absence_reported(absence_id: Uuid) -> Event {
        Event {
            kind: OutboxKind::AbsenceReported,
            dedupe_key: format!("absence.reported:{absence_id}"),
            payload: vec![("absence_id", PayloadValue::Id(absence_id))],
        }
    }

    /// The office confirmed an absence: one per absence (an amendment confirms its replacement, a new id).
    pub fn absence_confirmed(absence_id: Uuid) -> Event {
        Event {
            kind: OutboxKind::AbsenceConfirmed,
            dedupe_key: format!("absence.confirmed:{absence_id}"),
            payload: vec![("absence_id", PayloadValue::Id(absence_id))],
        }
    }

    /// An absence was withdrawn or replaced: one per absence.
    pub fn absence_withdrawn(absence_id: Uuid) -> Event {
        Event {
            kind: OutboxKind::AbsenceWithdrawn,
            dedupe_key: format!("absence.withdrawn:{absence_id}"),
            payload: vec![("absence_id", PayloadValue::Id(absence_id))],
        }
    }

    /// A cover decision was taken or changed: one per decision, so a change or a removal notifies again.
    pub fn cover_decided(decision_id: Uuid, session_id: Uuid, absence_id: Uuid) -> Event {
        Event {
            kind: OutboxKind::CoverDecided,
            dedupe_key: format!("cover.decided:{decision_id}"),
            payload: vec![
                ("decision_id", PayloadValue::Id(decision_id)),
                ("session_id", PayloadValue::Id(session_id)),
                ("absence_id", PayloadValue::Id(absence_id)),
            ],
        }
    }

    /// The office reminded the teacher of record: at most one per register per UTC clock hour, because a
    /// second one the same hour finds this key (and the operation answers `rate_limited`).
    pub fn register_reminder(session_id: Uuid, at: DateTime<Utc>) -> Event {
        Event {
            kind: OutboxKind::RegisterReminder,
            dedupe_key: format!("register.reminder:{session_id}:{}", hour_stamp(at)),
            payload: vec![("session_id", PayloadValue::Id(session_id))],
        }
    }

    /// An effective mark became visible to families: on release (keyed by the submitted mark) or when a
    /// released mark is corrected (keyed by the correction's `seq`).
    pub fn attendance_visible(
        register_id: Uuid,
        student_id: Uuid,
        mark_id: Uuid,
        key: MarkOrSeq,
    ) -> Event {
        let mut payload = vec![
            ("register_id", PayloadValue::Id(register_id)),
            ("student_id", PayloadValue::Id(student_id)),
            ("mark_id", PayloadValue::Id(mark_id)),
        ];
        if let MarkOrSeq::Seq(seq) = key {
            payload.push(("seq", PayloadValue::Number(i64::from(seq))));
        }
        Event {
            kind: OutboxKind::AttendanceVisible,
            dedupe_key: format!(
                "attendance.visible:{register_id}:{student_id}:{}",
                key.key_part()
            ),
            payload,
        }
    }
}

impl Event {
    /// A student checked in to a register (feature 020 FR-014): one per register and student, so a
    /// replayed scan never notifies twice.
    pub fn attendance_arrived(register_id: Uuid, student_id: Uuid) -> Event {
        Event {
            kind: OutboxKind::AttendanceArrived,
            dedupe_key: format!("attendance.arrived:{register_id}:{student_id}"),
            payload: vec![
                ("register_id", PayloadValue::Id(register_id)),
                ("student_id", PayloadValue::Id(student_id)),
            ],
        }
    }
}

/// Whether an effective mark is told to families when it is released: absent, late and excused are (an
/// excused absence is still an absence); a present mark is not, unless it replaces one a family was told
/// about (a correction back to present), which the caller decides from the old mark.
pub fn mark_is_notified(mark: Mark) -> bool {
    mark != Mark::Present
}

/// The queue message of `EVENTS_QUEUE`, split into messages of at most [`MESSAGE_MAX_IDS`] rows of one
/// school. The rows of one message share the school: the consumer opens a transaction in that school only.
pub fn chunks(ids: &[Uuid]) -> impl Iterator<Item = &[Uuid]> {
    ids.chunks(MESSAGE_MAX_IDS)
}

/// Whether an outbox row that has not been processed is due for the sweep: fewer than [`MAX_ATTEMPTS`]
/// attempts, and the last touch (`enqueued_at`, or `created_at` when it was never enqueued) older than
/// 2 minutes times 2 to the power of the attempts. The SQL of `db::outbox::due_for_sweep` is the same rule.
pub fn sweep_is_due(attempts: u8, last_touch: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    attempts < MAX_ATTEMPTS && now - last_touch > Duration::minutes(SWEEP_BASE_MINUTES << attempts)
}
