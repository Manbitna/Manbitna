//! System jobs of feature 001 (T029, T030): invitation delivery by the queue consumer, and the
//! daily jobs of the scheduled dispatcher (research R5, R14, R16).
//!
//! The bodies live here, free of any platform, so the access database tests them natively. The
//! Worker (`crates/worker`) owns only the wiring: which tick runs which job
//! (`schedule.rs`), and the queue and cron entry points.
//!
//! Feature 003 adds the timetable's generation: [`TimetableMessage`] and the [`TimetableJobs`] port that
//! publish sends through, [`materialise`] (the consumer of `TIMETABLE_QUEUE`) and
//! [`timetable_catch_up`] (the daily job in the dispatch table). One message is one school and at most
//! one 14-day window (research R4, R17).
//!
//! Every job enters the database through `app.begin_job(school_id)` (actor kind `system`). Work
//! that belongs to no school (sign-in code cleanup) needs no context; work on platform tables
//! (`usage_daily`) runs inside the `begin_job` transaction of any active school, which is how the
//! database tells a system job from a member's request (migration 0008).

pub use chrono::NaiveDate;
use chrono::Days;
use db::context::{active_school_ids, begin_invitation_job, begin_job};
use db::usage::{self, MailKind, record_usage};
use serde::{Deserialize, Serialize};
pub use uuid::Uuid;

use crate::http::{BoxFuture, Db, uuid_v7};
use crate::obs::{ErrorClass, SqlState};
use crate::mail::{
    Decision, InvitationSender, Mailer, MailError, QueueError, QueuedInvitation, Quota, Submitted, decide, quota_day,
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

/// The steps a job failure can name in the log (`what`, feature 032): fixed words only.
const STEPS: [&str; 7] =
    ["extra_sessions", "session_cancel", "session_change", "events_queue", "inbox", "outbox", "notices"];

impl JobError {
    /// Names the step that failed, one of [`STEPS`].
    pub fn at(self, step: &'static str) -> JobError {
        debug_assert!(STEPS.contains(&step), "unknown step {step}");
        JobError(format!("{step}: {}", self.0))
    }

    /// What may be logged of the failure (032 FR-005, FR-006): its step, its class and the SQLSTATE when
    /// Postgres answered with an error. Never the text. `database` with no SQLSTATE is a lost connection.
    pub fn evidence(&self) -> (Option<&'static str>, ErrorClass, Option<SqlState>) {
        let step = self.0.split_once(": ").and_then(|(head, _)| STEPS.into_iter().find(|s| *s == head));
        if !self.0.contains("database") {
            return (step, ErrorClass::Internal, None);
        }
        // `db::Error` ends a server error's text with ` (SQLSTATE)`.
        let code = self.0.strip_suffix(')').and_then(|s| s.rsplit_once(" (")).and_then(|(_, c)| SqlState::parse(c.as_bytes()));
        (step, ErrorClass::Database, code)
    }
}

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

/// Reserves the non-OTP budget before sending. The provider's idempotency key protects
/// retries between acceptance and the database commit within its 24-hour window.
pub async fn deliver_invitation(
    db: &Db,
    mailer: &dyn Mailer,
    quota: &Quota,
    message: &QueuedInvitation,
    now_ms: u64,
) -> Result<Delivery, JobError> {
    let mut conn = db.lease().await?;
    let job = begin_invitation_job(&mut conn, message.school_id, message.invitation_id, uuid_v7(now_ms)).await?;

    if !db::invitations::is_deliverable(&job.tx, message.invitation_id).await? {
        job.commit().await?;
        return Ok(Delivery::NoLongerNeeded);
    }
    let day = quota_date(now_ms);
    let capacity = quota.daily_limit.saturating_sub(quota.reserved_for_codes);
    let admitted = now_ms >= message.not_before_ms
        && usage::reserve_mail(&job.tx, day, MailKind::Invitation, message.invitation_id, capacity).await?;
    let decision = if admitted { Decision::Send } else { decide(now_ms, message.not_before_ms, capacity, quota) };
    match decision {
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

    job.commit().await?;
    let job = begin_invitation_job(&mut conn, message.school_id, message.invitation_id, uuid_v7(now_ms)).await?;
    if !db::invitations::is_deliverable(&job.tx, message.invitation_id).await? {
        job.commit().await?;
        return Ok(Delivery::NoLongerNeeded);
    }
    let email = render_invitation(
        &message.to,
        &message.content,
        Some(message.invitation_id.to_string()),
    )
    .map_err(|e| JobError(format!("invitation template: {e}")))?;
    match mailer.send(&email).await {
        Ok(()) => {}
        // The committed reservation remains available for a retry of the same invitation.
        Err(MailError::Transient { retry_after_secs, .. }) => {
            return Ok(Delivery::Retry {
                retry_in_secs: retry_after_secs,
            });
        }
        Err(MailError::Permanent(detail)) => return Ok(Delivery::Failed(detail)),
    }
    db::invitations::mark_sent(&job.tx, message.invitation_id).await?;
    usage::confirm_mail(&job.tx, day, MailKind::Invitation, message.invitation_id).await?;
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
    let job = begin_invitation_job(&mut conn, school_id, invitation_id, uuid_v7(now_ms)).await?;
    let sent_today = usage::non_otp_mail_used(&job.tx, quota_date(now_ms)).await?;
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

/// How many emails of today's allowance are used or spoken for, in a job transaction of the school.
async fn mail_used(job: &db::context::Job<'_>, now_ms: u64, except: &[Uuid]) -> Result<u32, JobError> {
    let sent = usage::non_otp_mail_used(&job.tx, quota_date(now_ms)).await?;
    let day_start = crate::mail::next_quota_day_ms(now_ms) - 24 * 60 * 60 * 1000;
    Ok(sent.saturating_add(db::invitations::count_on_the_way(&job.tx, day_start, except).await?))
}

/// How many invitations of this school may still go out today: what the summary of a bulk invitation
/// tells before anything is sent (057 FR-011).
pub async fn invitation_room(db: &Db, sender: &InvitationSender, school_id: Uuid, now_ms: u64) -> Result<usize, JobError> {
    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, school_id, uuid_v7(now_ms)).await?;
    let used = mail_used(&job, now_ms, &[]).await?;
    job.commit().await?;
    Ok(sender.room(used))
}

/// [`submit_invitation`] for the committed invitations of one bulk request, all of `school_id`: the
/// allowance is read once and what does not fit is held until tomorrow. Returns how many are held.
pub async fn submit_invitations(db: &Db, sender: &InvitationSender, school_id: Uuid, messages: Vec<QueuedInvitation>, now_ms: u64) -> Result<usize, JobError> {
    let ids: Vec<Uuid> = messages.iter().map(|m| m.invitation_id).collect();
    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, school_id, uuid_v7(now_ms)).await?;
    let used = mail_used(&job, now_ms, &ids).await?;
    let (held, until_ms) = sender.submit_many(messages, used, now_ms).await.map_err(|e| JobError(e.to_string()))?;
    if !held.is_empty() {
        db::invitations::set_many_queued_until(&job.tx, &held, until_ms).await?;
    }
    job.commit().await?;
    Ok(held.len())
}

/// Daily: clears stale "queued" labels (`invitations.queued_until` on invitations that are sent,
/// revoked, accepted or expired) in every school. Returns how many were cleared.
pub async fn release_quota_holds(db: &Db, now_ms: u64) -> Result<u64, JobError> {
    let mut conn = db.lease().await?;
    let schools = active_school_ids(&*conn).await?;
    let mut cleared = 0;
    for (index, school) in schools.into_iter().enumerate() {
        let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
        if index == 0 {
            usage::prune_mail(&job.tx, quota_date(now_ms)).await?;
        }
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

/// How many copies one call of the demo's cleanup erases, in one transaction (feature 010 research R8).
#[cfg(feature = "demo")]
const DEMO_ERASE_PER_CALL: i32 = 5;

/// The demo's cleanup, `demo.erase_expired` (feature 010 T029; FR-010, FR-016): erases the
/// copies idle for 7 days, at most the demo's default capacity, and prunes the address counts and salts
/// older than a day. The demo ticks once a day, so one run clears them all. Returns the number erased.
/// Demo builds only.
#[cfg(feature = "demo")]
pub async fn demo_erase_expired(db: &Db) -> Result<i32, JobError> {
    let conn = db.lease().await?;
    let mut total = 0;
    while total < db::demo::DEFAULT_MAX_COPIES {
        let erased = db::demo::erase_expired(&*conn, DEMO_ERASE_PER_CALL).await?;
        total += erased;
        if erased < DEMO_ERASE_PER_CALL {
            break;
        }
    }
    Ok(total)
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

/// Daily: rolls the last 7 UTC days of push delivery counts into `push_daily_stats` inside the
/// system transaction of the first active school (037 FR-034). Returns how many rows were written.
pub async fn rollup_push_stats(db: &Db, now_ms: u64) -> Result<i64, JobError> {
    let today = quota_date(now_ms);
    let mut conn = db.lease().await?;
    let Some(school) = active_school_ids(&*conn).await?.into_iter().next() else {
        return Ok(0);
    };
    let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
    let mut total: i64 = 0;
    for offset in 0..=6_u64 {
        if let Some(day) = today.checked_sub_days(Days::new(offset)) {
            total += db::operator::rollup_push_daily_stats(&job.tx, day).await?;
        }
    }
    job.commit().await?;
    Ok(total)
}

/// A request id for log lines of jobs that have no database transaction.
pub fn job_id(now_ms: u64) -> Uuid {
    uuid_v7(now_ms)
}

/// Daily (02:00 UTC tick, feature 004 T097; research R19): purges `register_syncs` older than 30
/// days, up to 2,000 per school, entering each active school through `app.begin_job`.
pub async fn purge_register_syncs(db: &Db, now_ms: u64) -> Result<i64, JobError> {
    let mut conn = db.lease().await?;
    let schools = active_school_ids(&*conn).await?;
    let mut total: i64 = 0;
    for school in schools {
        let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
        let removed = db::registers::purge_register_syncs(&job.tx).await?;
        job.commit().await?;
        total += i64::from(removed);
    }
    Ok(total)
}

// ---------------------------------------------------------------------------------------------
// Feature 003: session generation (research R4, R17)

/// One message of `TIMETABLE_QUEUE` (`timetable.materialise`): reconcile the sessions of one school over
/// `[from, to)`. A publish sends one message per further 14-day window; the daily catch-up sends one
/// per school with no dates, which the consumer fills in (today to the end of the furthest term). Dates
/// are `YYYY-MM-DD`, school-local.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimetableMessage {
    pub school_id: Uuid,
    /// The publication whose progress this window advances (none for a catch-up).
    pub publication_id: Option<Uuid>,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl TimetableMessage {
    /// The window of a publication.
    pub fn window(school_id: Uuid, publication_id: Option<Uuid>, from: NaiveDate, to: NaiveDate) -> TimetableMessage {
        TimetableMessage { school_id, publication_id, from: Some(from.to_string()), to: Some(to.to_string()) }
    }

    /// The daily catch-up of a school: no dates, no publication.
    pub fn catch_up(school_id: Uuid) -> TimetableMessage {
        TimetableMessage { school_id, publication_id: None, from: None, to: None }
    }

    fn date(text: &Option<String>) -> Result<Option<NaiveDate>, JobError> {
        text.as_deref()
            .map(|t| NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|e| JobError(format!("timetable message date `{t}`: {e}"))))
            .transpose()
    }
}

/// The producer side of `TIMETABLE_QUEUE`: sends messages in **one batch**.
pub trait TimetableJobs: Send + Sync {
    fn send<'a>(&'a self, messages: &'a [TimetableMessage]) -> BoxFuture<'a, Result<(), QueueError>>;
}

/// The handle handlers receive as `Extension<TimetableQueue>`: the Worker's binding, the devserver's
/// in-process consumer, or a recording queue in tests.
pub type TimetableQueue = std::sync::Arc<dyn TimetableJobs>;

/// A queue that keeps what was sent, batch by batch (tests).
#[derive(Clone, Default)]
pub struct MemoryTimetableQueue(std::sync::Arc<std::sync::Mutex<Vec<Vec<TimetableMessage>>>>);

impl MemoryTimetableQueue {
    /// The batches sent so far.
    pub fn batches(&self) -> Vec<Vec<TimetableMessage>> {
        self.0.lock().map(|b| b.clone()).unwrap_or_default()
    }

    /// Every message sent so far, in order.
    pub fn messages(&self) -> Vec<TimetableMessage> {
        self.batches().into_iter().flatten().collect()
    }

    /// Takes the messages sent so far.
    pub fn drain(&self) -> Vec<TimetableMessage> {
        self.0.lock().map(|mut b| std::mem::take(&mut *b).into_iter().flatten().collect()).unwrap_or_default()
    }
}

impl TimetableJobs for MemoryTimetableQueue {
    fn send<'a>(&'a self, messages: &'a [TimetableMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            self.0.lock().map_err(|_| QueueError("poisoned".into()))?.push(messages.to_vec());
            Ok(())
        })
    }
}

/// Sends the windows a publish left (each at most 14 days) as one batch, after the publish committed.
/// A failure is not the publish's: the committed rows stay, and the daily catch-up repairs the gap.
pub async fn send_windows(
    queue: &dyn TimetableJobs,
    school_id: Uuid,
    publication_id: Uuid,
    windows: &[(NaiveDate, NaiveDate)],
) -> Result<(), QueueError> {
    if windows.is_empty() {
        return Ok(());
    }
    let messages: Vec<TimetableMessage> =
        windows.iter().map(|(from, to)| TimetableMessage::window(school_id, Some(publication_id), *from, *to)).collect();
    queue.send(&messages).await
}

/// What the consumer did with one message.
#[derive(Debug, PartialEq, Eq)]
pub struct Materialised {
    pub counts: db::timetable::reconcile::Counts,
    /// The rest of the range, when the message covered more than one window: one follow-up message.
    pub follow_up: Option<TimetableMessage>,
    /// The window ran (false when there was nothing to do: no term ahead, or an empty range).
    pub ran: bool,
}

/// The consumer of one `TIMETABLE_QUEUE` message: enters through `app.begin_job(school_id)`, reconciles
/// **only the first 14-day window** of its range and re-sends the remainder as one follow-up message,
/// advances the publication's progress, and records the counts in the audit trail (actor kind `system`).
/// It is idempotent: a retried or duplicated message changes nothing the second time.
///
/// Dates before today are never reconciled (the past is not rewritten): the range starts at the later
/// of its start and today.
pub async fn materialise(db: &Db, message: &TimetableMessage, now_ms: u64) -> Result<Materialised, JobError> {
    use db::audit::{AuditEvent, audit};
    use db::timetable::{local_today, publish::record_progress, reconcile};
    use domain::timetable::first_window;
    use serde_json::json;

    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, message.school_id, uuid_v7(now_ms)).await?;
    let today = local_today(&job.tx).await?;
    let from = TimetableMessage::date(&message.from)?.map_or(today, |f| f.max(today));
    let to = match TimetableMessage::date(&message.to)? {
        Some(to) => Some(to),
        None => reconcile::furthest_term_end(&job.tx, from).await?,
    };
    let Some((first, rest)) = to.and_then(|to| first_window(from, to)) else {
        // Nothing ahead: the range is over or empty. A publication waiting on it is done.
        if let (Some(publication), Some(to)) = (message.publication_id, to) {
            record_progress(&job.tx, publication, to).await?;
        }
        job.commit().await?;
        return Ok(Materialised { counts: Default::default(), follow_up: None, ran: false });
    };
    let counts = reconcile::reconcile_window(&job.tx, first.0, first.1).await?;
    if let Some(publication) = message.publication_id {
        record_progress(&job.tx, publication, first.1).await?;
    }
    if counts != Default::default() || message.publication_id.is_some() {
        let entity = message.publication_id.unwrap_or(message.school_id);
        let event = AuditEvent::new(db::timetable::actions::MATERIALISED, "timetable_publication", entity)
            .change("from", json!(null), json!(first.0.to_string()))
            .change("to", json!(null), json!(first.1.to_string()))
            .change("sessions_created", json!(null), json!(counts.created))
            .change("sessions_updated", json!(null), json!(counts.updated))
            .change("sessions_withdrawn", json!(null), json!(counts.withdrawn))
            .change("sessions_cancelled", json!(null), json!(counts.cancelled));
        audit(&job.tx, &job, job.request_id, &event).await?;
    }
    job.commit().await?;
    let follow_up = rest.map(|(f, t)| TimetableMessage::window(message.school_id, message.publication_id, f, t));
    Ok(Materialised { counts, follow_up, ran: true })
}

/// Daily (the 02:00 UTC tick): lists the schools with `app.active_school_ids()` and sends one catch-up
/// message per school to `TIMETABLE_QUEUE` in **a single batch**. It does no reconcile work itself, so
/// a tick stays within the Worker's CPU limit however many schools there are. Returns how many
/// messages were sent.
pub async fn timetable_catch_up(db: &Db, queue: &dyn TimetableJobs) -> Result<usize, JobError> {
    let conn = db.lease().await?;
    let schools = active_school_ids(&*conn).await?;
    drop(conn);
    if schools.is_empty() {
        return Ok(0);
    }
    let messages: Vec<TimetableMessage> = schools.into_iter().map(TimetableMessage::catch_up).collect();
    queue.send(&messages).await.map_err(|e| JobError(e.to_string()))?;
    Ok(messages.len())
}

/// Runs a message and its follow-ups to the end, one window at a time (the devserver's in-process
/// consumer, and tests that want the whole range generated). Returns the windows run.
pub async fn materialise_all(db: &Db, message: TimetableMessage, now_ms: u64) -> Result<usize, JobError> {
    let mut current = Some(message);
    let mut windows = 0;
    while let Some(message) = current.take() {
        let done = materialise(db, &message, now_ms).await?;
        windows += usize::from(done.ran);
        current = done.follow_up;
    }
    Ok(windows)
}

// ---------------------------------------------------------------------------------------------
// Feature 004: the events queue (research R12, R19)

/// One message of `EVENTS_QUEUE` (queue `<prefix>-events`): `{school_id, outbox_ids[<= 25]}`, the schema
/// shared with feature 005, whose consumer resolves the recipients at delivery. Ids only; one school per
/// message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventsMessage {
    pub school_id: Uuid,
    pub outbox_ids: Vec<Uuid>,
}

impl EventsMessage {
    /// The messages that announce `ids` of one school: chunks of at most
    /// [`domain::events::MESSAGE_MAX_IDS`].
    pub fn for_ids(school_id: Uuid, ids: &[Uuid]) -> Vec<EventsMessage> {
        domain::events::chunks(ids).map(|chunk| EventsMessage { school_id, outbox_ids: chunk.to_vec() }).collect()
    }
}

/// The producer side of `EVENTS_QUEUE`: sends messages in one batch. 004 only produces; feature 005 adds the
/// consumer.
pub trait EventsJobs: Send + Sync {
    fn send<'a>(&'a self, messages: &'a [EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>>;
    fn send_inbox<'a>(&'a self, _messages: &'a [crate::inbox::delivery::Work]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Err(QueueError("inbox queue unavailable".into())) })
    }
    /// 038 R6: inbox work delivered after `delay_secs`. Without it the tick backstop escalates.
    fn send_inbox_delayed<'a>(
        &'a self,
        _messages: &'a [crate::inbox::delivery::Work],
        _delay_secs: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Err(QueueError("delayed inbox queue unavailable".into())) })
    }
}

/// The handle jobs and handlers receive: the Worker's binding, the devserver's in-process stand-in, or a
/// recording queue in tests.
pub type EventsQueue = std::sync::Arc<dyn EventsJobs>;

/// A queue that keeps what was sent, batch by batch (tests).
#[derive(Clone, Default)]
pub struct MemoryEventsQueue(std::sync::Arc<std::sync::Mutex<Vec<Vec<EventsMessage>>>>);

impl MemoryEventsQueue {
    /// The batches sent so far.
    pub fn batches(&self) -> Vec<Vec<EventsMessage>> {
        self.0.lock().map(|b| b.clone()).unwrap_or_default()
    }

    /// Every message sent so far, in order.
    pub fn messages(&self) -> Vec<EventsMessage> {
        self.batches().into_iter().flatten().collect()
    }
}

impl EventsJobs for MemoryEventsQueue {
    fn send<'a>(&'a self, messages: &'a [EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            self.0.lock().map_err(|_| QueueError("poisoned".into()))?.push(messages.to_vec());
            Ok(())
        })
    }
}

/// A queue that is not there: every send fails, so the rows stay in the outbox for the sweep. The Worker uses
/// it when the binding is missing, and the devserver when it has no database.
pub struct UnavailableEvents;

impl EventsJobs for UnavailableEvents {
    fn send<'a>(&'a self, _messages: &'a [EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Err(QueueError("EVENTS_QUEUE is not available".into())) })
    }
}

/// After the commit that wrote the outbox rows `ids`: puts them on the queue (chunks of 25, one batch) and
/// records the time on the rows. A failed send is not the change's failure: the committed rows stay and the
/// sweep re-enqueues them. Returns how many messages were sent.
pub async fn enqueue_events(
    db: &Db,
    queue: &dyn EventsJobs,
    school_id: Uuid,
    ids: &[Uuid],
    now_ms: u64,
) -> Result<usize, JobError> {
    let messages = EventsMessage::for_ids(school_id, ids);
    if messages.is_empty() {
        return Ok(0);
    }
    queue.send(&messages).await.map_err(|e| JobError(e.to_string()))?;
    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, school_id, uuid_v7(now_ms)).await?;
    db::outbox::mark_enqueued(&job.tx, ids, instant(now_ms)).await?;
    job.commit().await?;
    Ok(messages.len())
}

/// The stand-in consumer of one `EVENTS_QUEUE` message, for the devserver and the tests: marks the rows it
/// names processed, in a `begin_job(school_id)` transaction of that school, and delivers nothing. Feature 005
/// replaces it with the real consumer, which resolves the recipients (inbox, push) at delivery. Returns how
/// many rows changed.
pub async fn acknowledge_events(db: &Db, message: &EventsMessage, now_ms: u64) -> Result<u64, JobError> {
    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, message.school_id, uuid_v7(now_ms)).await?;
    let changed = db::outbox::mark_processed(&job.tx, &message.outbox_ids, instant(now_ms)).await?;
    job.commit().await?;
    Ok(changed)
}

/// A Unix-millisecond clock reading as an instant.
fn instant(now_ms: u64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0)).unwrap_or_default()
}

/// How many schools one tick of the sweep handles (research R19: within the Worker's subrequests). The pilot
/// has fewer; a larger roll-out moves the sweep to a queue fan-out.
pub const SWEEP_SCHOOLS_PER_TICK: usize = 10;

/// How many outbox rows one pass of one school re-enqueues at most: eight messages of 25.
pub const SWEEP_ROWS_PER_SCHOOL: i64 = 200;

/// What a sweep tick did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SweepSummary {
    pub schools: usize,
    pub resent: usize,
    pub messages: usize,
    /// Unprocessed rows that used up their attempts (logged once per tick).
    pub exhausted: i64,
}

/// The schools of this tick: at most [`SWEEP_SCHOOLS_PER_TICK`], taken from `schools` in rotation, so a
/// roll-out of more schools than that still reaches every school over a few ticks.
pub fn sweep_schools(schools: &[Uuid], now_ms: u64) -> Vec<Uuid> {
    if schools.len() <= SWEEP_SCHOOLS_PER_TICK {
        return schools.to_vec();
    }
    let tick = usize::try_from(now_ms / (10 * 60_000)).unwrap_or(0);
    let start = (tick * SWEEP_SCHOOLS_PER_TICK) % schools.len();
    (0..SWEEP_SCHOOLS_PER_TICK).map(|i| schools[(start + i) % schools.len()]).collect()
}

/// Every tick (`outbox_sweep`, research R19): in each of the tick's schools, entered through
/// `app.begin_job(school_id)`, re-enqueues the outbox rows that were never processed and have waited 2 minutes
/// times 2 to the power of their attempts, at most 6 times each (`db::outbox::scan`), counts the attempt on
/// each, and reports the rows left beyond help. Sends before it records, so a crash in between repeats a
/// message (the consumer is idempotent) and never loses one. An idle school costs one query.
pub async fn outbox_sweep(db: &Db, queue: &dyn EventsJobs, now_ms: u64) -> Result<SweepSummary, JobError> {
    let now = instant(now_ms);
    let mut conn = db.lease().await?;
    let schools = active_school_ids(&*conn).await?;
    let mut summary = SweepSummary::default();
    for school in sweep_schools(&schools, now_ms) {
        let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
        let scan = db::outbox::scan(&job.tx, now, SWEEP_ROWS_PER_SCHOOL).await?;
        job.commit().await?;
        summary.schools += 1;
        summary.exhausted += scan.exhausted;
        if scan.due.is_empty() {
            continue;
        }
        let ids = scan.due;
        let messages = EventsMessage::for_ids(school, &ids);
        queue.send(&messages).await.map_err(|e| JobError(e.to_string()))?;
        let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
        db::outbox::mark_resent(&job.tx, &ids, now).await?;
        job.commit().await?;
        summary.resent += ids.len();
        summary.messages += messages.len();
    }
    Ok(summary)
}
