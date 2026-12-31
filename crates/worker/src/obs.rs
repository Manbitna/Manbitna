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

use app::jobs::JobError;
use app::obs::{DbFailure, Entry, ErrorClass, Fault, JobOutcome, Logger};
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
    log.emit(&entry(job, school, attempt, started_ms, outcome, class));
}

/// [`job`] for a failure whose error is known: adds the failing step and the SQLSTATE (FR-025).
pub fn job_failed(
    log: &Logger,
    job: &'static str,
    school: Option<Uuid>,
    attempt: u32,
    started_ms: u64,
    outcome: JobOutcome,
    error: &JobError,
) {
    let (step, class, sqlstate) = error.evidence();
    let mut entry = entry(job, school, attempt, started_ms, outcome, Some(class)).db_failure(
        sqlstate.map(|code| DbFailure { fault: Fault::ServerError, sqlstate: Some(code), source: None, text: None }),
    );
    if let Some(step) = step {
        entry = entry.what(step);
    }
    log.emit(&entry);
}

fn entry(
    job: &'static str,
    school: Option<Uuid>,
    attempt: u32,
    started_ms: u64,
    outcome: JobOutcome,
    class: Option<ErrorClass>,
) -> Entry {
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
    entry
}
