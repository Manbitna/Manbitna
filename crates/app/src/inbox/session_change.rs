//! The consumer of `session_change.notify` outbox rows (003 FR-025): one school notice per published holiday, in
//! the school's language. A changed lesson has no message (066 FR-032): the alerts written with the publication
//! are only announced here. On the pattern of 038's
//! (`super::session_cancel`); the rows are locked and marked processed in the transaction that writes them.

use db::changes::notices::{self, School, Subject};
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
        job.rollback().await?;
        return Ok(Vec::new());
    }
    let mut intents = Vec::new();
    for row in &rows {
        intents.extend(row.intents.iter().copied());
        for subject in &row.subjects {
            intents.extend(notices::send(&job, row, subject, uuid_v7(now_ms), &body(&row.school, subject)).await?);
        }
    }
    notices::processed(&job, &rows.iter().map(|r| r.outbox_id).collect::<Vec<_>>()).await?;
    job.commit().await?;
    Ok(intents.into_iter().map(|intent_id| Work::InboxFanout { school_id: message.school_id, intent_id }).collect())
}

/// The holiday's name and days.
fn body(school: &School, subject: &Subject) -> String {
    let system = arabic::DigitSystem::from_code(&school.digit_system).unwrap_or(arabic::DigitSystem::Arab);
    let tr = Translator::new(Lang::parse(&school.language).unwrap_or(Lang::DEFAULT), system);
    // The facts are already on the school's clock, so the zone is not read.
    let fmt = SchoolFormat::of(tr, &school.month_names, &school.calendar_display, "");
    let Subject::Holiday { label, first, last, .. } = subject;
    let days = Args::new().str("label", label.clone()).str("from", fmt.session_day(*first)).str("to", fmt.session_day(*last));
    [
        tr.t_args("change-notice-holiday-title", &Args::new().str("label", label.clone())),
        tr.t_args(if first == last { "change-notice-holiday-day" } else { "change-notice-holiday-days" }, &days),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use uuid::Uuid;

    fn school() -> School {
        School { language: "ar".into(), digit_system: "latn".into(), month_names: "maghreb".into(), calendar_display: "gregorian".into(), label: "مدرسة".into() }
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
