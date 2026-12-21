//! The consumer of 039's `extra_session.notify` outbox rows (FR-028 to FR-033, FR-040a; research R8).
//!
//! One `EVENTS_QUEUE` message carries at most 25 outbox ids of one school, possibly mixed with 004's. This
//! projector takes the 039 rows, plans each one from the session as it is now
//! (`db::extra_sessions::notices::plan`), renders the notice in the school's language, writes it with its
//! recipients and alert intent, and marks the rows processed, in one job transaction. The alert intents are
//! handed to the inbox fan-out like any publication, which pushes in 037's «school notices» category. A
//! replayed message writes nothing twice (`extra_session_notices` is unique per session, kind and row).

use db::context::begin_job;
use db::extra_sessions::notices::{self, Facts, Send};
use i18n::{Args, Lang, Translator};

use super::delivery::Work;
use crate::http::{Db, uuid_v7};
use crate::jobs::{EventsMessage, JobError, job_id};

/// Projects the 039 rows of `message`; the other rows are left for their own consumer.
pub async fn project(db: &Db, message: &EventsMessage, now_ms: u64) -> Result<Vec<Work>, JobError> {
    let mut conn = db.lease().await.map_err(|_| JobError("inbox database unavailable".into()))?;
    let job = begin_job(&mut conn, message.school_id, job_id(now_ms)).await?;
    let ids = notices::notify_ids(&job.tx, &message.outbox_ids).await?;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut intents = Vec::new();
    for f in notices::facts(&job, &ids).await? {
        for what in notices::plan(&f) {
            if let Some(intent) = notices::send(&job, &f, what, uuid_v7(now_ms), &body(&f, what)).await? {
                intents.push(intent);
            }
        }
    }
    notices::processed(&job, &ids).await?;
    job.commit().await?;
    Ok(intents.into_iter().map(|intent_id| Work::InboxFanout { school_id: message.school_id, intent_id }).collect())
}

/// The notice text (FR-029): its first line is the title; date, time, room when chosen, type, teacher and
/// the note to pupils. Never the reason, the check or any pupil's name.
pub fn body(f: &Facts, what: Send) -> String {
    let system = arabic::DigitSystem::from_code(&f.digit_system).unwrap_or(arabic::DigitSystem::Arab);
    let tr = Translator::new(Lang::parse(&f.language).unwrap_or(Lang::DEFAULT), system);
    let digits = |s: String| arabic::digits::localise_digits(&s, system);
    let date = digits(f.date.format("%Y-%m-%d").to_string());
    let start = digits(f.start.format("%H:%M").to_string());
    let end = digits(f.end.format("%H:%M").to_string());
    let group = f.group_label.clone();
    let first_title = tr.t_args("extra-notice-title", &Args::new().str("group", group.clone()));
    let details = || {
        let args = Args::new()
            .str("kind", crate::extra_sessions::type_label(tr, f.type_key.as_deref(), f.type_label.as_deref()))
            .str("group", group.clone())
            .str("date", date.clone())
            .str("start", start.clone())
            .str("to", end.clone())
            .str("teacher", f.teacher_name.clone().unwrap_or_default());
        let mut lines = vec![match &f.room_name {
            Some(room) => tr.t_args("extra-notice-body", &args.str("room", room.clone())),
            None => tr.t_args("extra-notice-body-no-room", &args),
        }];
        if let Some(note) = &f.note {
            lines.push(tr.t_args("extra-notice-note", &Args::new().str("note", note.clone())));
        }
        lines.push(tr.t("extra-notice-week"));
        lines
    };
    let mut lines = Vec::new();
    match what {
        Send::FirstToEligible | Send::FirstToNewlyEligible => {
            lines.push(first_title);
            lines.extend(details());
        }
        Send::UpdateToFirst => {
            lines.push(tr.t_args("extra-notice-update-title", &Args::new().str("group", group.clone())));
            lines.push(tr.t("extra-notice-update-lead"));
            lines.extend(details());
            lines.push(tr.t_args("extra-notice-follows", &Args::new().str("label", first_title)));
        }
        Send::CancelToFirst | Send::CancelToNoLongerEligible => {
            lines.push(tr.t_args("extra-notice-cancel-title", &Args::new().str("group", group.clone())));
            lines.push(tr.t_args("extra-notice-cancel-body", &Args::new().str("date", date.clone()).str("start", start.clone()).str("to", end.clone())));
            lines.push(tr.t_args("extra-notice-follows", &Args::new().str("label", first_title)));
        }
    }
    let text = lines.join("\n");
    // inbox_notice_revisions.body is at most 4000 characters; a note is at most 300, so this never cuts.
    text.chars().take(4000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};
    use uuid::Uuid;

    fn facts(room: Option<&str>, note: Option<&str>) -> Facts {
        Facts {
            event_id: Uuid::nil(),
            session_id: Uuid::nil(),
            language: "ar".into(),
            digit_system: "latn".into(),
            school_label: "مدرسة النور النموذجية".into(),
            group_label: "الأولى أ".into(),
            date: NaiveDate::from_ymd_opt(2026, 12, 16).unwrap(),
            start: NaiveTime::from_hms_opt(13, 30, 0).unwrap(),
            end: NaiveTime::from_hms_opt(14, 30, 0).unwrap(),
            room_name: room.map(Into::into),
            teacher_name: Some("أمينة بوزيد".into()),
            type_key: Some("makeup".into()),
            type_label: None,
            note: note.map(Into::into),
            cancelled: false,
            announced: false,
        }
    }

    #[test]
    fn the_first_notice_states_the_facts_and_drops_the_room_line_without_a_room() {
        let text = body(&facts(Some("غرفة 3"), Some("أحضروا كرّاسة الإملاء.")), Send::FirstToEligible);
        for part in ["الأولى أ", "2026-12-16", "13:30", "14:30", "غرفة 3", "أمينة بوزيد", "حصة تعويضية", "أحضروا كرّاسة الإملاء."] {
            assert!(text.contains(part), "{part}: {text}");
        }
        let no_room = body(&facts(None, None), Send::FirstToEligible);
        assert!(!no_room.contains("غرفة") && !no_room.contains("extra-notice"), "{no_room}");
    }

    #[test]
    fn the_cancel_follow_up_states_the_cancellation_only() {
        let text = body(&facts(Some("غرفة 3"), Some("ملاحظة")), Send::CancelToFirst);
        assert!(text.contains("أُلغيت") && text.contains("2026-12-16"), "{text}");
        assert!(!text.contains("ملاحظة") && !text.contains("أمينة بوزيد"), "{text}");
    }
}
