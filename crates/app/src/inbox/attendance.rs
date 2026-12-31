//! The consumer of feature 004's events (005 T054, FR-028; research R5): one `EVENTS_QUEUE` message
//! `{school_id, outbox_ids}` becomes inbox notices and alert intents, and the intents are handed to
//! the inbox fan-out like any publication. Replaces the mark-only stand-in `jobs::acknowledge_events`.
//!
//! Cutover: rows that are still unprocessed when this ships are projected like new ones; their alert
//! is skipped by the 23-hour window of `dispatch_scope.sql` when they are older, and the notice stays in
//! the inbox. Rows a missing consumer already left at six attempts are not re-enqueued by the sweep and
//! stay as history.

use db::context::begin_job;
use db::inbox::attendance::{self, EventFacts, Projection};
use i18n::{Args, Lang, Translator};

use super::delivery::Work;
use crate::http::{Db, uuid_v7};
use crate::jobs::{EventsMessage, JobError, job_id};
use crate::render::SchoolFormat;

/// Projects the events of `message` and returns the fan-out work of the new intents.
pub async fn project(db: &Db, message: &EventsMessage, now_ms: u64) -> Result<Vec<Work>, JobError> {
    if message.outbox_ids.is_empty() || message.outbox_ids.len() > domain::events::MESSAGE_MAX_IDS {
        return Err(JobError("invalid events message size".into()));
    }
    // 039: the extra-session rows of the message are projected (and marked processed) first.
    let mut work = super::extra_sessions::project(db, message, now_ms).await.map_err(|e| e.at("extra_sessions"))?;
    // 038: likewise the cancelled and restored sessions.
    work.extend(super::session_cancel::project(db, message, now_ms).await.map_err(|e| e.at("session_cancel"))?);
    // 003 FR-025: and the published changes and holidays.
    work.extend(super::session_change::project(db, message, now_ms).await.map_err(|e| e.at("session_change"))?);
    let mut conn = db.lease().await.map_err(|_| JobError("inbox database unavailable".into()))?;
    let job = begin_job(&mut conn, message.school_id, job_id(now_ms)).await?;
    let facts = attendance::facts(&job, &message.outbox_ids).await?;
    let school_label = facts.first().map(|f| f.school_label.clone()).unwrap_or_default();
    let projections: Vec<Projection> = facts
        .iter()
        .filter_map(|f| body(f).map(|body| Projection { event_id: f.id, notice_id: uuid_v7(now_ms), body }))
        .collect();
    let intents = attendance::project(&job, &message.outbox_ids, &projections, &school_label).await?;
    job.commit().await?;
    work.extend(intents.into_iter().map(|intent_id| Work::InboxFanout { school_id: message.school_id, intent_id }));
    Ok(work)
}

/// The notice text of one event, in the school's language. `None` for a kind this consumer does not
/// announce (it is still marked processed).
pub fn body(f: &EventFacts) -> Option<String> {
    let tr = Translator::new(
        Lang::parse(&f.language).unwrap_or(Lang::DEFAULT),
        arabic::DigitSystem::from_code(&f.digit_system).unwrap_or(arabic::DigitSystem::Arab),
    );
    // The facts are already on the school's clock, so the zone is not read.
    let fmt = SchoolFormat::of(tr, &f.month_names, &f.calendar_display, "");
    let date = f.on_date.map(|d| fmt.session_day(d)).unwrap_or_default();
    let time = f.start_time.map(|t| fmt.digits(&t.format("%H:%M").to_string())).unwrap_or_default();
    let group = f.group_label.clone().unwrap_or_default();
    let child = f.child_name.clone().unwrap_or_default();
    let mark = f.mark.as_deref().map(|m| tr.t(&format!("mark-{m}"))).unwrap_or_default();
    let (key, args) = match f.kind.as_str() {
        "absence.reported" => ("inbox-att-absence-reported", Args::new().str("date", date)),
        "absence.confirmed" => ("inbox-att-absence-confirmed", Args::new().str("date", date)),
        "absence.withdrawn" => ("inbox-att-absence-withdrawn", Args::new().str("date", date)),
        "cover.decided" => (
            "inbox-att-cover-decided",
            Args::new().str("group", group).str("date", date).str("time", time),
        ),
        "register.reminder" => ("inbox-att-register-reminder", Args::new().str("group", group).str("date", date)),
        "attendance.visible" => (
            "inbox-att-visible",
            Args::new().str("child", child).str("mark", mark).str("group", group).str("date", date),
        ),
        // 020: the pupil scanned in; sent at once, without waiting for a release.
        "attendance.arrived" => (
            "inbox-att-arrived",
            Args::new().str("child", child).str("group", group).str("date", date).str("time", time),
        ),
        _ => return None,
    };
    Some(tr.t_args(key, &args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};
    use uuid::Uuid;

    fn facts(kind: &str) -> EventFacts {
        EventFacts {
            id: Uuid::nil(),
            kind: kind.into(),
            language: "ar".into(),
            digit_system: "latn".into(),
            month_names: "maghreb".into(),
            calendar_display: "gregorian".into(),
            school_label: "مدرسة".into(),
            child_name: Some("سارة".into()),
            group_label: Some("الأول أ".into()),
            on_date: NaiveDate::from_ymd_opt(2026, 12, 10),
            start_time: NaiveTime::from_hms_opt(8, 30, 0),
            mark: Some("absent".into()),
        }
    }

    #[test]
    fn every_004_kind_has_a_text_that_names_its_facts() {
        for kind in ["absence.reported", "absence.confirmed", "absence.withdrawn", "cover.decided", "register.reminder", "attendance.visible", "attendance.arrived"] {
            let text = body(&facts(kind)).expect(kind);
            assert!(!text.trim().is_empty() && text.chars().count() <= 4000, "{kind}");
            assert!(text.contains("الخميس 10 ديسمبر 2026") && !text.contains("2026-12"), "009 FR-036, {kind}: {text}");
            assert!(!text.contains("inbox-att"), "{kind} has no message: {text}");
        }
        let visible = body(&facts("attendance.visible")).unwrap();
        assert!(visible.contains("سارة") && visible.contains("غائب"), "{visible}");
    }

    #[test]
    fn an_unknown_kind_is_not_announced() {
        assert!(body(&facts("something.else")).is_none());
    }
}
