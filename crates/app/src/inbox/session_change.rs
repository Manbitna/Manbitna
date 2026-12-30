//! The consumer of `session_change.notify` outbox rows (003 FR-025): one school notice per group and day of a
//! publication of one-off changes, one per published holiday, in the school's language. On the pattern of 038's
//! (`super::session_cancel`); the rows are locked and marked processed in the transaction that writes them.

use db::changes::notices::{self, Lesson, School, Subject};
use db::context::begin_job;
use i18n::{Args, Lang, Translator};

use super::delivery::Work;
use crate::http::{Db, uuid_v7};
use crate::jobs::{EventsMessage, JobError, job_id};
use crate::render::SchoolFormat;

pub async fn project(db: &Db, message: &EventsMessage, now_ms: u64) -> Result<Vec<Work>, JobError> {
    let mut conn = db.lease().await.map_err(|_| JobError("inbox database unavailable".into()))?;
    let job = begin_job(&mut conn, message.school_id, job_id(now_ms)).await?;
    let rows = notices::pending(&job, &message.outbox_ids).await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let mut intents = Vec::new();
    for row in &rows {
        for subject in &row.subjects {
            intents.extend(notices::send(&job, row, subject, uuid_v7(now_ms), &body(&row.school, subject)).await?);
        }
    }
    notices::processed(&job, &rows.iter().map(|r| r.outbox_id).collect::<Vec<_>>()).await?;
    job.commit().await?;
    Ok(intents.into_iter().map(|intent_id| Work::InboxFanout { school_id: message.school_id, intent_id }).collect())
}

/// The title, then the group, the day, the date, the time and the room of each session as it stands. Never the
/// reason, a teacher or a pupil.
fn body(school: &School, subject: &Subject) -> String {
    let system = arabic::DigitSystem::from_code(&school.digit_system).unwrap_or(arabic::DigitSystem::Arab);
    let tr = Translator::new(Lang::parse(&school.language).unwrap_or(Lang::DEFAULT), system);
    // The facts are already on the school's clock, so the zone is not read.
    let fmt = SchoolFormat::of(tr, &school.month_names, &school.calendar_display, "");
    match subject {
        Subject::Group { label, date, lessons, .. } => {
            let line = |l: &Lesson| {
                let args = Args::new()
                    .str("group", label.clone())
                    .str("date", fmt.session_day(*date))
                    .str("start", fmt.digits(&l.start.format("%H:%M").to_string()))
                    .str("to", fmt.digits(&l.end.format("%H:%M").to_string()))
                    .str("room", l.room.clone().unwrap_or_default());
                let key = match (l.cancelled, &l.room) {
                    (true, _) => "change-notice-cancelled",
                    (false, Some(_)) => "change-notice-body",
                    (false, None) => "change-notice-body-no-room",
                };
                tr.t_args(key, &args)
            };
            std::iter::once(tr.t_args("change-notice-title", &Args::new().str("group", label.clone())))
                .chain(lessons.iter().map(line))
                .chain([tr.t("change-notice-week")])
                .collect::<Vec<_>>()
                .join("\n")
        }
        Subject::Holiday { label, first, last, .. } => {
            let days = Args::new().str("label", label.clone()).str("from", fmt.session_day(*first)).str("to", fmt.session_day(*last));
            [
                tr.t_args("change-notice-holiday-title", &Args::new().str("label", label.clone())),
                tr.t_args(if first == last { "change-notice-holiday-day" } else { "change-notice-holiday-days" }, &days),
            ]
            .join("\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};
    use uuid::Uuid;

    fn school() -> School {
        School { language: "ar".into(), digit_system: "latn".into(), month_names: "maghreb".into(), calendar_display: "gregorian".into(), label: "مدرسة".into() }
    }

    fn lesson(hour: u32, room: Option<&str>, cancelled: bool) -> Lesson {
        let at = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
        Lesson { start: at(hour), end: at(hour + 1), room: room.map(Into::into), cancelled }
    }

    /// 003 FR-025: group, day, date, time and room of every changed session of the day, in one notice.
    #[test]
    fn a_change_states_the_sessions_as_they_stand() {
        let on = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let text = body(
            &school(),
            &Subject::Group { group_id: Uuid::nil(), label: "الأولى أ".into(), date: on, lessons: vec![lesson(8, Some("غرفة 3"), false), lesson(10, None, false), lesson(12, Some("غرفة 4"), true)] },
        );
        for part in ["الأولى أ", "الأربعاء 23 ديسمبر 2026", "08:00", "09:00", "غرفة 3", "10:00", "أُلغيت"] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert_eq!(text.lines().count(), 5);
        assert!(!text.contains("change-notice") && !text.contains("غرفة 4"), "{text}");
    }

    #[test]
    fn a_holiday_states_its_name_and_days() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let holiday = |last| Subject::Holiday { exception_id: Uuid::nil(), label: "عطلة الشتاء".into(), first: day(20), last: day(last) };
        let days = body(&school(), &holiday(24));
        assert!(days.contains("عطلة الشتاء") && days.contains("الأحد 20 ديسمبر 2026") && days.contains("الخميس 24 ديسمبر 2026"), "{days}");
        assert!(!body(&school(), &holiday(20)).contains("إلى"));
    }
}
