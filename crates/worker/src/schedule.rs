//! The scheduled handler's job dispatch table (research R16).
//!
//! The cron schedule is set per environment in `infra/` (`cron_schedules`): once a day on staging and
//! demo; in production every 10 minutes during the school day and hourly outside it. Every tick wakes the
//! database, which Neon bills by the time it stays awake. Every tick runs the jobs of
//! [`Cadence::EveryTick`]; the tick at 02:00 UTC also runs those of [`Cadence::Daily`]. Features
//! register a job by adding a row to [`JOBS`]; they never add a cron trigger. A job enqueues work
//! or does a small, chunked step, so a tick stays within the Worker's CPU limit. A failing job is
//! reported and the others still run.
//!
//! The job bodies are in `app::jobs` (testable natively against PostgreSQL); this module decides
//! which run when. It is free of Workers calls, so the table is tested natively too.

use std::sync::Arc;

use app::http::{BoxFuture, Db};
use app::jobs::{self, EventsQueue, JobError, TimetableQueue, UsageSource};

/// When a job runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    /// On every tick: 10 minutes to a day apart, depending on the environment and the hour.
    EveryTick,
    /// In the first tick of each UTC hour (`:00`..`:09`).
    Hourly,
    /// In the tick that starts at 02:00 UTC, once a day.
    Daily,
}

/// What a job receives.
pub struct JobContext {
    pub db: Db,
    /// The tick's scheduled time, Unix milliseconds.
    pub now_ms: u64,
    /// The producer side of `TIMETABLE_QUEUE`, for the daily catch-up (feature 003).
    pub timetable: TimetableQueue,
    /// The producer side of `EVENTS_QUEUE`, for the outbox sweep (feature 004).
    pub events: EventsQueue,
    /// Source of the day's free-tier figures (feature 001 T084; research R14).
    pub usage: Arc<dyn UsageSource>,
    /// The sender of 053's access notices and the origin their links start with.
    pub notices: Option<(Arc<dyn app::mail::Mailer>, app::school_host::WebOrigin)>,
    /// Exporter for feature 062 aggregate business metrics (Noop outside production).
    pub metrics: Arc<dyn app::business_metrics::MetricsExporter>,
    pub environment: &'static str,
    pub revision: String,
}

/// A job's result: a short line for the log (counts, never personal data), or the failure.
pub type JobResult = Result<String, JobError>;

/// A job: a function from the context to its result.
pub type JobFn = for<'a> fn(&'a JobContext) -> BoxFuture<'a, JobResult>;

/// One row of the dispatch table.
pub struct Job {
    pub name: &'static str,
    pub cadence: Cadence,
    pub run: JobFn,
}

/// The table. 001 registers three daily jobs, 002 adds `import_purge` (the 7-day purge of spreadsheet
/// imports) and 003 the daily timetable catch-up (no cron trigger of its own: it runs in the 02:00 UTC
/// tick) and 004 the every-tick `outbox_sweep` (no cron trigger of its own either). A demo build (feature 010) adds
/// `demo.erase_expired` on every tick: no cron trigger is added.
pub const JOB_COUNT: usize = 13 + cfg!(feature = "demo") as usize;

pub static JOBS: [Job; JOB_COUNT] = [
    Job {
        name: "email_quota_release",
        cadence: Cadence::Daily,
        run: email_quota_release,
    },
    Job {
        name: "sign_in_code_purge",
        cadence: Cadence::Daily,
        run: sign_in_code_purge,
    },
    Job {
        name: "usage_daily",
        cadence: Cadence::Daily,
        run: usage_daily,
    },
    Job {
        name: "import_purge",
        cadence: Cadence::Daily,
        run: import_purge,
    },
    Job {
        name: "timetable.catch_up",
        cadence: Cadence::Daily,
        run: timetable_catch_up,
    },
    Job {
        name: "register_syncs_purge",
        cadence: Cadence::Daily,
        run: register_syncs_purge,
    },
    Job {
        name: "outbox_sweep",
        cadence: Cadence::EveryTick,
        run: outbox_sweep,
    },
    // 038 guardian presence request: the escalation backstop (R6) and the medical-label retention (R4).
    Job {
        name: "presence.escalate_backstop",
        cadence: Cadence::EveryTick,
        run: presence_escalate_backstop,
    },
    Job {
        name: "presence.retention",
        cadence: Cadence::Daily,
        run: presence_retention,
    },
    // 059 FR-017: erases the reasons of old announced absences.
    Job {
        name: "pupil_absence.retention",
        cadence: Cadence::Daily,
        run: pupil_absence_retention,
    },
    // 062: aggregate business metrics exported to Grafana Cloud (production only).
    Job {
        name: "business_metrics.hourly",
        cadence: Cadence::Hourly,
        run: business_metrics_hourly,
    },
    Job {
        name: "business_metrics.daily",
        cadence: Cadence::Daily,
        run: business_metrics_daily,
    },
    // 037 FR-034: rolls the last 7 UTC days of push stats into push_daily_stats.
    Job {
        name: "push_stats_daily",
        cadence: Cadence::Daily,
        run: push_stats_daily,
    },
    #[cfg(feature = "demo")]
    Job {
        name: "demo.erase_expired",
        cadence: Cadence::EveryTick,
        run: demo_erase_expired,
    },
];

const MINUTE_MS: u64 = 60_000;
const DAY_MINUTES: u64 = 24 * 60;
/// The daily tick is the one in [02:00, 02:10) UTC: with ticks at least 10 minutes apart that is exactly one.
const DAILY_FROM_MINUTE: u64 = 2 * 60;
const TICK_MINUTES: u64 = 10;

/// Whether the tick scheduled at `scheduled_ms` (Unix milliseconds) is the daily one.
pub fn is_daily_tick(scheduled_ms: u64) -> bool {
    let minute_of_day = (scheduled_ms / MINUTE_MS) % DAY_MINUTES;
    (DAILY_FROM_MINUTE..DAILY_FROM_MINUTE + TICK_MINUTES).contains(&minute_of_day)
}

/// Whether the tick scheduled at `scheduled_ms` is the first tick of its UTC hour.
pub fn is_hourly_tick(scheduled_ms: u64) -> bool {
    let minute_of_hour = (scheduled_ms / MINUTE_MS) % 60;
    minute_of_hour < TICK_MINUTES
}

/// The rows of `jobs` due at this tick, in table order.
pub fn due(jobs: &[Job], scheduled_ms: u64) -> impl Iterator<Item = &Job> {
    let daily = is_daily_tick(scheduled_ms);
    let hourly = is_hourly_tick(scheduled_ms);
    jobs.iter().filter(move |job| match job.cadence {
        Cadence::EveryTick => true,
        Cadence::Hourly => hourly,
        Cadence::Daily => daily,
    })
}

/// Runs the due jobs one after another and returns each one's result. One failing job does not
/// stop the rest.
pub async fn run_jobs(
    jobs: &[Job],
    ctx: &JobContext,
    scheduled_ms: u64,
) -> Vec<(&'static str, JobResult)> {
    let mut results = Vec::new();
    for job in due(jobs, scheduled_ms) {
        results.push((job.name, (job.run)(ctx).await));
    }
    results
}

// ---------------------------------------------------------------------------------------------
// The 001 jobs

fn email_quota_release(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let cleared = jobs::release_quota_holds(&ctx.db, ctx.now_ms).await?;
        Ok(format!("cleared {cleared} stale invitation holds"))
    })
}

fn sign_in_code_purge(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let removed = jobs::purge_sign_in_codes(&ctx.db).await?;
        Ok(format!("removed {removed} sign-in codes"))
    })
}

fn usage_daily(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let stored = jobs::record_daily_usage(&ctx.db, ctx.usage.as_ref(), ctx.now_ms).await?;
        Ok(format!("stored {stored} usage figures"))
    })
}

// ---------------------------------------------------------------------------------------------
// The 002 job

/// Cancels the spreadsheet imports left unconfirmed for 7 days and erases the payload of ended ones, in
/// every active school (`app.purge_stale_imports`; research R10). Counts only in the log.
fn import_purge(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let handled = jobs::purge_stale_imports(&ctx.db, ctx.now_ms).await?;
        Ok(format!("purged {handled} import batches"))
    })
}

// Feature 003

/// Daily: one catch-up message per active school to `TIMETABLE_QUEUE`, in one batch. It does no reconcile
/// work in the tick: each school's consumer reconciles one 14-day window and re-sends the rest (research R4).
fn timetable_catch_up(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let sent = jobs::timetable_catch_up(&ctx.db, ctx.timetable.as_ref()).await?;
        Ok(format!("queued {sent} timetable catch-up messages"))
    })
}

// Feature 004

/// Daily (02:00 UTC tick): purges expired `register_syncs` receipts (> 30 days, max 2,000 per school).
fn register_syncs_purge(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let removed = jobs::purge_register_syncs(&ctx.db, ctx.now_ms).await?;
        Ok(format!("purged {removed} expired register sync receipts and check-in attempts"))
    })
}

/// Every tick: re-enqueues the attendance outbox rows that were never processed (2 minutes times 2 to the
/// power of the attempts, at most 6 attempts each), for at most 10 schools, each entered through
/// `app.begin_job(school_id)`. An idle school costs one query. Counts only in the log (research R19).
fn outbox_sweep(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        // Stops at the first failure: a failed part leaves its rollback unanswered on this connection, and
        // Hyperdrive has left the next query without an answer until its 10 minute limit.
        let inbox = app::inbox::delivery::sweep(&ctx.db, ctx.events.as_ref(), ctx.now_ms).await.map_err(|e| e.at("inbox"))?;
        let done = jobs::outbox_sweep(&ctx.db, ctx.events.as_ref(), ctx.now_ms).await.map_err(|e| e.at("outbox"))?;
        // 053: access notices whose email has not left yet. A failure stays in the outbox.
        let notices = match &ctx.notices {
            Some((mailer, origin)) => {
                app::operator_notices::sweep(&ctx.db, &**mailer, origin, ctx.now_ms).await.map_err(|e| e.at("notices"))?
            }
            None => 0,
        };
        let beyond = if done.exhausted > 0 { format!(", {} rows beyond their attempts", done.exhausted) } else { String::new() };
        Ok(format!("swept {} schools, re-enqueued {} rows in {} messages and queued {inbox} inbox jobs, sent {notices} access notices{beyond}", done.schools, done.resent, done.messages))
    })
}

// 038 guardian presence request

/// Every tick: escalates urgent presence requests whose delayed queue check was lost (R6). Counts only.
fn presence_escalate_backstop(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let n = app::presence::escalate_backstop(&ctx.db, ctx.events.as_ref(), ctx.now_ms).await?;
        Ok(format!("escalated {n} overdue presence requests"))
    })
}

/// Daily: removes the medical label of presence requests closed long ago (R4, gate G2). Counts only.
fn presence_retention(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let n = app::presence::retention(&ctx.db, ctx.now_ms).await?;
        Ok(format!("removed {n} presence request labels"))
    })
}

/// Daily: erases the reason of announced absences 90 days past (059 FR-017). Counts only.
fn pupil_absence_retention(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let n = app::pupil_absences::retention(&ctx.db, ctx.now_ms).await?;
        Ok(format!("erased {n} reasons of announced absences"))
    })
}

/// Hourly (062): exports live operational business metrics to Grafana Cloud (production only).
fn business_metrics_hourly(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let n = app::business_metrics::collect_and_export_hourly(
            &ctx.db,
            ctx.metrics.as_ref(),
            ctx.environment,
            &ctx.revision,
            ctx.now_ms,
        )
        .await?;
        Ok(format!("exported {n} hourly business metrics"))
    })
}

/// Daily (062): exports full stock, funnel, learning, and finance metrics (production only).
fn business_metrics_daily(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let n = app::business_metrics::collect_and_export_daily(
            &ctx.db,
            ctx.metrics.as_ref(),
            ctx.environment,
            &ctx.revision,
            ctx.now_ms,
        )
        .await?;
        Ok(format!("exported {n} daily business metrics"))
    })
}

/// Daily: rolls the last 7 UTC days of push delivery stats into `push_daily_stats` (037 FR-034).
fn push_stats_daily(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let n = jobs::rollup_push_stats(&ctx.db, ctx.now_ms).await?;
        Ok(format!("rolled up {n} push stat rows"))
    })
}

// Feature 010

/// Every tick, demo builds only: erases the copies idle for 7 days and prunes the address counts
/// (`app.demo_erase_expired`). Counts only in the log.
#[cfg(feature = "demo")]
fn demo_erase_expired(ctx: &JobContext) -> BoxFuture<'_, JobResult> {
    Box::pin(async move {
        let erased = jobs::demo_erase_expired(&ctx.db).await?;
        Ok(format!("erased {erased} demo copies"))
    })
}

/// A no-op usage source for tests that do not exercise analytics collection.
pub struct NoUsage;

impl UsageSource for NoUsage {
    fn figures<'a>(
        &'a self,
        _day: jobs::NaiveDate,
    ) -> BoxFuture<'a, Result<Vec<(&'static str, i64)>, JobError>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 24 * 60 * MINUTE_MS;
    const BASE: u64 = 20_000 * DAY;

    fn at(hour: u64, minute: u64) -> u64 {
        BASE + (hour * 60 + minute) * MINUTE_MS
    }

    #[test]
    fn exactly_one_tick_a_day_is_the_daily_tick() {
        let daily: Vec<(u64, u64)> = (0..24)
            .flat_map(|h| (0..60).step_by(10).map(move |m| (h, m)))
            .filter(|&(h, m)| is_daily_tick(at(h, m)))
            .collect();
        assert_eq!(daily, vec![(2, 0)]);
        assert!(is_daily_tick(at(2, 9)), "a tick that runs a few minutes late is still the 02:00 one");
        assert!(!is_daily_tick(at(1, 59)));
        assert!(!is_daily_tick(at(2, 10)));
        // The same on another day.
        assert!(is_daily_tick(at(2, 0) + 400 * DAY));
    }

    fn noop(_: &JobContext) -> BoxFuture<'_, JobResult> {
        Box::pin(async { Ok("ok".into()) })
    }

    fn boom(_: &JobContext) -> BoxFuture<'_, JobResult> {
        Box::pin(async { Err(JobError("boom".into())) })
    }

    #[test]
    fn the_table_registers_the_daily_jobs_and_adds_no_cron_trigger() {
        let names: Vec<_> = JOBS.iter().map(|j| (j.name, j.cadence)).collect();
        let mut expected = vec![
            ("email_quota_release", Cadence::Daily),
            ("sign_in_code_purge", Cadence::Daily),
            ("usage_daily", Cadence::Daily),
            ("import_purge", Cadence::Daily),
            ("timetable.catch_up", Cadence::Daily),
            ("register_syncs_purge", Cadence::Daily),
            ("outbox_sweep", Cadence::EveryTick),
            ("presence.escalate_backstop", Cadence::EveryTick),
            ("presence.retention", Cadence::Daily),
            ("pupil_absence.retention", Cadence::Daily),
            ("business_metrics.hourly", Cadence::Hourly),
            ("business_metrics.daily", Cadence::Daily),
            ("push_stats_daily", Cadence::Daily),
        ];
        // Feature 010: the demo build adds its cleanup, and only it (no cron trigger of its own).
        if cfg!(feature = "demo") {
            expected.push(("demo.erase_expired", Cadence::EveryTick));
        }
        assert_eq!(names, expected);
        let every_tick = expected.iter().filter(|(_, c)| *c == Cadence::EveryTick).count();
        assert_eq!(due(&JOBS, at(3, 10)).count(), every_tick, "no hourly/daily job on :10 tick");
        assert_eq!(due(&JOBS, at(3, 0)).count(), every_tick + 1, "hourly job runs on :00 tick");
        assert_eq!(due(&JOBS, at(2, 0)).count(), expected.len());
        assert!(due(&JOBS, at(2, 0)).any(|j| j.name == "import_purge"), "the purge runs in the 02:00 UTC tick");
        // Feature 004: the sweep runs on every tick, in the table, with no trigger of its own.
        assert!(due(&JOBS, at(3, 0)).any(|j| j.name == "outbox_sweep"), "the sweep runs on every tick");
        assert!(due(&JOBS, at(2, 0)).any(|j| j.name == "outbox_sweep"));
    }

    #[test]
    fn hourly_tick_fires_once_per_hour() {
        let hourly_count = (0..24)
            .flat_map(|h| (0..60).step_by(10).map(move |m| (h, m)))
            .filter(|&(h, m)| is_hourly_tick(at(h, m)))
            .count();
        assert_eq!(hourly_count, 24);
        assert!(is_hourly_tick(at(7, 9)));
        assert!(!is_hourly_tick(at(7, 10)));
    }

    #[test]
    fn every_tick_jobs_run_on_each_tick_and_daily_ones_once() {
        let table = [
            Job { name: "sweep", cadence: Cadence::EveryTick, run: noop },
            Job { name: "daily", cadence: Cadence::Daily, run: noop },
        ];
        let names = |t| due(&table, t).map(|j| j.name).collect::<Vec<_>>();
        assert_eq!(names(at(5, 30)), vec!["sweep"]);
        assert_eq!(names(at(2, 0)), vec!["sweep", "daily"]);
    }

    #[tokio::test]
    async fn a_failing_job_does_not_stop_the_others() {
        let table = [
            Job { name: "first", cadence: Cadence::EveryTick, run: boom },
            Job { name: "second", cadence: Cadence::EveryTick, run: noop },
        ];
        // No job here touches the database, so a handle that cannot connect is enough.
        let db = Db::single(|| Box::pin(async { Err(db::Error::Data("unused".into())) }));
        let ctx = JobContext {
            db,
            now_ms: at(5, 30),
            timetable: std::sync::Arc::new(jobs::MemoryTimetableQueue::default()),
            events: std::sync::Arc::new(jobs::MemoryEventsQueue::default()),
            usage: Arc::new(NoUsage),
            notices: None,
            metrics: Arc::new(app::business_metrics::NoopMetricsExporter),
            environment: "dev",
            revision: "test".into(),
        };
        let results = run_jobs(&table, &ctx, at(5, 30)).await;
        assert_eq!(results.len(), 2);
        assert!(results[0].1.is_err());
        assert_eq!(results[1].1.as_deref().unwrap(), "ok");
    }
}
