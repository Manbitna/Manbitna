//! System jobs of feature 001 (T029, T030): invitation delivery by the queue consumer, and the
//! daily jobs of the scheduled dispatcher (research R5, R14, R16).
//!
//! The bodies live here, free of any platform, so the access database tests them natively. The
//! Worker (`crates/worker`) owns only the wiring: which tick runs which job
//! (`schedule.rs`), and the queue and cron entry points.
//!
//! Every job enters the database through `app.begin_job(school_id)` (actor kind `system`). Work
//! that belongs to no school (sign-in code cleanup) needs no context; work on platform tables
//! (`usage_daily`) runs inside the `begin_job` transaction of any active school, which is how the
//! database tells a system job from a member's request (migration 0008).

pub use chrono::NaiveDate;
use chrono::Days;
use db::context::{active_school_ids, begin_job};
use db::usage::{self, record_usage};
use uuid::Uuid;

use crate::http::{Db, uuid_v7};
use crate::mail::{
    Decision, InvitationSender, Mailer, MailError, QueuedInvitation, Quota, Submitted, decide, quota_day,
    render_invitation,
};

/// A failure of a job. Carries a message safe to log: never a token or an address.
#[derive(Debug)]
pub struct JobError(pub String);

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for JobError {}

impl From<db::Error> for JobError {
    fn from(e: db::Error) -> Self {
        JobError(format!("database: {e}"))
    }
}

/// What the queue consumer does with an invitation message after [`deliver_invitation`].
#[derive(Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Emailed and recorded: acknowledge.
    Sent,
    /// Revoked, accepted, expired or already sent meanwhile: acknowledge without sending.
    NoLongerNeeded,
    /// Not due yet: redeliver after this many seconds.
    Wait { retry_in_secs: u32 },
    /// The daily quota is used: redeliver after this many seconds (`queued_until` was recorded).
    Hold { retry_in_secs: u32 },
    /// The provider is busy or unreachable: redeliver later (the provider's hint, if any).
    Retry { retry_in_secs: Option<u32> },
    /// The provider refused the message for good: acknowledge and report.
    Failed(String),
}

/// The UTC day as the date `usage_daily` is keyed by.
pub fn quota_date(now_ms: u64) -> NaiveDate {
    NaiveDate::from_ymd_opt(1970, 1, 1)
        .expect("epoch")
        .checked_add_days(Days::new(quota_day(now_ms)))
        .expect("a date within range")
}

/// The emails the queue consumer has sent on `day` (`usage_daily.emails_sent`).
async fn emails_sent(client: &impl db::tokio_postgres::GenericClient, day: NaiveDate) -> Result<u32, JobError> {
    let next = day.checked_add_days(Days::new(1)).expect("a date within range");
    let rows = usage::usage_summary(client, day, next).await?;
    let value = rows
        .iter()
        .find(|u| u.metric == "emails_sent")
        .map_or(0, |u| u.value);
    Ok(u32::try_from(value.max(0)).unwrap_or(u32::MAX))
}

/// Delivers one queued invitation: checks it is still wanted, checks the day's quota, sends, and
/// records the send, all inside one `begin_job` transaction of the message's school.
///
/// A resend after a crash between the provider's answer and the commit repeats the send; the
/// invitation id as the provider's idempotency key makes that harmless within 24 hours.
pub async fn deliver_invitation(
    db: &Db,
    mailer: &dyn Mailer,
    quota: &Quota,
    message: &QueuedInvitation,
    now_ms: u64,
) -> Result<Delivery, JobError> {
    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, message.school_id, uuid_v7(now_ms)).await?;

    if !db::invitations::is_deliverable(&job.tx, message.invitation_id).await? {
        job.commit().await?;
        return Ok(Delivery::NoLongerNeeded);
    }
    let day = quota_date(now_ms);
    let sent_today = emails_sent(&job.tx, day).await?;
    match decide(now_ms, message.not_before_ms, sent_today, quota) {
        Decision::Wait { retry_in_secs } => {
            job.commit().await?;
            return Ok(Delivery::Wait { retry_in_secs });
        }
        Decision::Hold {
            retry_in_secs,
            until_ms,
        } => {
            db::invitations::set_queued_until(&job.tx, message.invitation_id, until_ms).await?;
            job.commit().await?;
            return Ok(Delivery::Hold { retry_in_secs });
        }
        Decision::Send => {}
    }

    let email = render_invitation(
        &message.to,
        &message.content,
        Some(message.invitation_id.to_string()),
    )
    .map_err(|e| JobError(format!("invitation template: {e}")))?;
    match mailer.send(&email).await {
        Ok(()) => {}
        // Dropping the job rolls the transaction back: nothing is recorded for a send that
        // did not happen.
        Err(MailError::Transient { retry_after_secs, .. }) => {
            return Ok(Delivery::Retry {
                retry_in_secs: retry_after_secs,
            });
        }
        Err(MailError::Permanent(detail)) => return Ok(Delivery::Failed(detail)),
    }
    db::invitations::mark_sent(&job.tx, message.invitation_id).await?;
    record_usage(&job.tx, day, "emails_sent", i64::from(sent_today) + 1).await?;
    job.commit().await?;
    Ok(Delivery::Sent)
}

/// Hands a new invitation to the email queue, after the request that created it has committed (the
/// consumer reads the committed row, so an earlier send could find nothing and drop the email).
///
/// Runs in a `begin_job` transaction of the invitation's school, because the day's count of sent
/// emails (`usage_daily`) is platform data that a member's request cannot read. When the quota of
/// the day is used, the invitation is queued with a delay and `queued_until` records when it goes,
/// for the office to see "queued, sends tomorrow" (data-model.md `Invitation.queued_until`).
pub async fn submit_invitation(
    db: &Db,
    sender: &InvitationSender,
    message: QueuedInvitation,
    now_ms: u64,
) -> Result<Submitted, JobError> {
    let (school_id, invitation_id) = (message.school_id, message.invitation_id);
    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, school_id, uuid_v7(now_ms)).await?;
    let sent_today = emails_sent(&job.tx, quota_date(now_ms)).await?;
    let submitted = sender
        .submit(message, sent_today, now_ms)
        .await
        .map_err(|e| JobError(e.to_string()))?;
    if let Submitted::Held { until_ms } = submitted {
        db::invitations::set_queued_until(&job.tx, invitation_id, until_ms).await?;
    }
    job.commit().await?;
    Ok(submitted)
}

/// Daily: clears stale "queued" labels (`invitations.queued_until` on invitations that are sent,
/// revoked, accepted or expired) in every school. Returns how many were cleared.
pub async fn release_quota_holds(db: &Db, now_ms: u64) -> Result<u64, JobError> {
    let mut conn = db.lease().await?;
    let schools = active_school_ids(&*conn).await?;
    let mut cleared = 0;
    for school in schools {
        let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
        cleared += db::invitations::release_stale_holds(&job.tx).await?;
        job.commit().await?;
    }
    Ok(cleared)
}

/// Daily (feature 002 T083; research R10): in every active school, cancels the import batches left
/// unconfirmed for 7 days and erases the payload and the derived keys of ended batches
/// (`app.purge_stale_imports`, at most 50 batches per school and run). The job does only this small
/// bounded purge, never an import. Returns how many batches it handled.
pub async fn purge_stale_imports(db: &Db, now_ms: u64) -> Result<u64, JobError> {
    let mut conn = db.lease().await?;
    let schools = active_school_ids(&*conn).await?;
    let mut handled = 0;
    for school in schools {
        let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
        handled += u64::try_from(db::imports::purge_stale(&job.tx).await?).unwrap_or(0);
        job.commit().await?;
    }
    Ok(handled)
}

/// Daily: removes sign-in codes older than 24 hours (`app.purge_sign_in_codes`, no school
/// needed). Returns how many were removed.
pub async fn purge_sign_in_codes(db: &Db) -> Result<u64, JobError> {
    let conn = db.lease().await?;
    Ok(db::auth::purge_sign_in_codes(&*conn).await?)
}

/// Where the day's free-tier figures come from (research R14): the Cloudflare analytics and the
/// email provider. The Worker supplies the source; the figures are absolute for the day.
pub trait UsageSource: Send + Sync {
    /// The figures known for `day`, as `(metric, value)` with metrics from `db::usage::METRICS`.
    fn figures<'a>(
        &'a self,
        day: NaiveDate,
    ) -> crate::http::BoxFuture<'a, Result<Vec<(&'static str, i64)>, JobError>>;
}

/// Daily: records yesterday's figures into `usage_daily` through `app.record_usage`, inside the
/// system transaction of the first active school. Returns how many figures were stored. With no
/// active school, or no figures, nothing is stored.
pub async fn record_daily_usage(
    db: &Db,
    source: &dyn UsageSource,
    now_ms: u64,
) -> Result<usize, JobError> {
    let yesterday = quota_date(now_ms)
        .checked_sub_days(Days::new(1))
        .expect("a date within range");
    let figures = source.figures(yesterday).await?;
    if figures.is_empty() {
        return Ok(0);
    }
    let mut conn = db.lease().await?;
    let Some(school) = active_school_ids(&*conn).await?.into_iter().next() else {
        return Ok(0);
    };
    let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
    for (metric, value) in &figures {
        record_usage(&job.tx, yesterday, metric, *value).await?;
    }
    job.commit().await?;
    Ok(figures.len())
}

/// A request id for log lines of jobs that have no database transaction.
pub fn job_id(now_ms: u64) -> Uuid {
    uuid_v7(now_ms)
}
