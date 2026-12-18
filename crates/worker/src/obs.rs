//! The Worker's log sink (feature 032): one console call per entry, which Workers Logs indexes as
//! JSON fields. The entry types are in `app::obs`; nothing here sees a value that is not already
//! one of its fixed fields.

use app::obs::{Level, LogSink};

pub struct ConsoleSink;

impl LogSink for ConsoleSink {
    fn write(&self, level: Level, line: &str) {
        match level {
            Level::Error => worker::console_error!("{}", line),
            Level::Warn => worker::console_warn!("{}", line),
            Level::Info | Level::Debug => worker::console_log!("{}", line),
        }
    }
}

use app::obs::{Entry, ErrorClass, JobOutcome, Logger};
use uuid::Uuid;

/// One `ev=job` entry: what ran, for which school, which delivery attempt, how long, how it ended.
/// A failure carries its class; the error text stays out (feature 032 FR-005, FR-006).
pub fn job(
    log: &Logger,
    job: &'static str,
    school: Option<Uuid>,
    attempt: u32,
    started_ms: u64,
    outcome: JobOutcome,
    class: Option<ErrorClass>,
) {
    let mut entry = Entry::job(job)
        .maybe_school(school)
        .attempt(attempt)
        .ms(crate::runtime::now_ms().saturating_sub(started_ms))
        .job_outcome(outcome);
    if outcome == JobOutcome::Failed || outcome == JobOutcome::GaveUp {
        entry = entry.level(app::obs::Level::Error);
    }
    if let Some(class) = class {
        entry = entry.class(class);
    }
    log.emit(&entry);
}
