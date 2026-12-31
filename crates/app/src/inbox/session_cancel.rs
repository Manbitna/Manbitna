//! The consumer of 038's `session_cancel.notify` outbox rows (FR-055, FR-056, FR-059; research R17), on the
//! pattern of 039's: it takes its rows out of a mixed message, writes one notice per cancellation or
//! restoration in the school's language, and hands the alert intents to the inbox fan-out. A replayed
//! message writes nothing twice.

use db::context::begin_job;
use db::session_cancel::notices::{self, Facts};
use i18n::{Lang, Translator};

use super::delivery::Work;
use crate::http::{Db, uuid_v7};
use crate::jobs::{EventsMessage, JobError, job_id};
use crate::render::SchoolFormat;

pub async fn project(db: &Db, message: &EventsMessage, now_ms: u64) -> Result<Vec<Work>, JobError> {
    let mut conn = db.lease().await.map_err(|_| JobError("inbox database unavailable".into()))?;
    let job = begin_job(&mut conn, message.school_id, job_id(now_ms)).await?;
    let rows = notices::facts(&job, &message.outbox_ids).await?;
    if rows.is_empty() {
        job.rollback().await?;
        return Ok(Vec::new());
    }
    let mut intents = Vec::new();
    // Restored before its notice left, or cancelled again: that state has its own row.
    for f in rows.iter().filter(|f| f.current) {
        intents.extend(notices::send(&job, f, uuid_v7(now_ms), &body(f)).await?);
    }
    notices::processed(&job, &rows.iter().map(|f| f.outbox_id).collect::<Vec<_>>()).await?;
    job.commit().await?;
    Ok(intents.into_iter().map(|intent_id| Work::InboxFanout { school_id: message.school_id, intent_id }).collect())
}

fn body(f: &Facts) -> String {
    let system = arabic::DigitSystem::from_code(&f.digit_system).unwrap_or(arabic::DigitSystem::Arab);
    let tr = Translator::new(Lang::parse(&f.language).unwrap_or(Lang::DEFAULT), system);
    let digits = |s: String| arabic::digits::localise_digits(&s, system);
    crate::session_cancel::notice_body(
        tr,
        f.restored,
        &f.group_label,
        // The facts are already on the school's clock, so the zone is not read.
        &SchoolFormat::of(tr, &f.month_names, &f.calendar_display, "").date(f.date),
        &digits(crate::session_cancel::hm(f.start)),
        &digits(crate::session_cancel::hm(f.end)),
        f.date,
    )
}
