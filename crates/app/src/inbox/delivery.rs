//! School-aware outbound ports. The provider does not receive notice content.

use std::sync::Arc;
use uuid::Uuid;

use crate::{
    http::BoxFuture,
    mail::{Email, MailError},
};

#[derive(Clone, Copy)]
pub enum PushDestination<'a> {
    Fcm(&'a str),
    Apns(&'a str),
    WebPush {
        endpoint: &'a str,
        p256dh: &'a str,
        auth: &'a str,
    },
    Demo {
        label: &'a str,
    },
}

pub struct PushAlert<'a> {
    pub school_id: Uuid,
    pub dispatch_id: Uuid,
    pub ttl_seconds: u32,
    pub destination: PushDestination<'a>,
    pub title: &'a str,
    pub prompt: &'a str,
    pub path: &'a str,
    /// 037 category code (contract D). Urgent presence requests get their own presentation (FR-016).
    pub category: &'a str,
    /// 038: the 037 inventory row (`domain::notifications::Event` code), when the alert names one.
    pub event: Option<&'a str>,
    /// 032 FR-045: recipient role code and dispatch queue lag for telemetry only (never sent in payload).
    pub role: &'a str,
    pub lag_ms: u64,
}

/// FCM data and APNs custom keys besides the alert: the category always, and the Android channel
/// for urgent presence requests only (037 FR-016; every other alert keeps the app's channel).
pub fn push_payload(alert: &PushAlert<'_>) -> serde_json::Value {
    let mut payload = serde_json::json!({
        "id": alert.dispatch_id, "title": alert.title, "prompt": alert.prompt, "path": alert.path,
        "category": alert.category,
    });
    if alert.category == domain::notifications::Category::UrgentPresenceRequests.code() {
        payload["channel"] = "presence_urgent".into();
    }
    // 038 FR-031: the event names the alert, and only an urgent request to guardians carries the
    // iPhone category whose lock-screen replies need the phone unlocked.
    if let Some(event) = alert.event {
        payload["event"] = event.into();
        if matches!(event, "urgent_request_sent" | "urgent_request_reminded") {
            payload["apnsCategory"] = "PRESENCE_URGENT".into();
        }
    }
    payload
}

pub trait Push: Send + Sync {
    fn send<'a>(&'a self, alert: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>>;

    #[cfg(feature = "demo")]
    fn is_demo(&self) -> bool {
        false
    }
}

pub struct ScopedEmail<'a> {
    pub school_id: Uuid,
    pub dispatch_id: Uuid,
    pub message: &'a Email,
}

pub trait InboxEmail: Send + Sync {
    fn send<'a>(&'a self, email: &'a ScopedEmail<'_>) -> BoxFuture<'a, Result<(), MailError>>;

    #[cfg(feature = "demo")]
    fn is_demo(&self) -> bool {
        false
    }
}

#[derive(Clone)]
pub struct Outbound {
    pub push: Arc<dyn Push>,
    pub email: Arc<dyn InboxEmail>,
    /// 055: lesson alerts stop when the lesson's release is explicitly off.
    pub releases: &'static crate::release::Releases,
    /// 032 FR-045: optional logger for `ev=push_skip` entries.
    pub log: Option<crate::obs::Logger>,
}

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use db::context::begin_job;
use db::inbox::dispatch::{self, Completion, Target};
use serde::{Deserialize, Serialize};

use crate::{
    http::{Db, uuid_v7},
    jobs::{EventsJobs, EventsQueue, JobError, job_id, sweep_schools},
    services::Settings,
};

const DISPATCH_BATCH: usize = 3;

pub const DESTINATION_EXPIRED: &str = "destination_expired";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Work {
    VoiceExpiry { school_id: Uuid, lesson_id: Uuid },
    InboxFanout {
        school_id: Uuid,
        intent_id: Uuid,
    },
    InboxDispatch {
        school_id: Uuid,
        dispatch_ids: Vec<Uuid>,
    },
    /// 038 R6: a delayed check that escalates unanswered urgent presence requests (at most 25 per
    /// message, so a group request is a few messages, not one per pupil: FR-045).
    PresenceEscalate {
        school_id: Uuid,
        request_ids: Vec<Uuid>,
        level: i16,
    },
    // Foundation 038–040 (2026-12-20): staff alerts, same queue and push port.
    StaffAlerts {
        school_id: Uuid,
        alert_ids: Vec<Uuid>,
    },
    StaffAlertDispatch {
        school_id: Uuid,
        dispatch_ids: Vec<Uuid>,
    },
}

/// Foundation 038–040 (2026-12-20): staff alerts. Announces the alerts `enqueue_staff_alert`
/// returned, after the caller commits; the sweep also finds them.
pub async fn announce_staff(queue: Option<&EventsQueue>, school_id: Uuid, alert_ids: Vec<Uuid>) {
    if let (Some(queue), false) = (queue, alert_ids.is_empty()) {
        let _ = queue
            .send_inbox(&[Work::StaffAlerts {
                school_id,
                alert_ids,
            }])
            .await;
    }
}

fn staff_batches(school_id: Uuid, ids: &[Uuid]) -> impl Iterator<Item = Work> + '_ {
    ids.chunks(DISPATCH_BATCH)
        .map(move |chunk| Work::StaffAlertDispatch {
            school_id,
            dispatch_ids: chunk.to_vec(),
        })
}

pub async fn announce(queue: Option<&EventsQueue>, school_id: Uuid, intent_id: Option<Uuid>) {
    if let (Some(queue), Some(intent_id)) = (queue, intent_id) {
        // The committed intent is also picked up by the sweep.
        let _ = queue
            .send_inbox(&[Work::InboxFanout {
                school_id,
                intent_id,
            }])
            .await;
    }
}

/// Announces every alert of one publication (each pupil's copy of a child-specific item) in one
/// `send_inbox` call, which the Worker sends as `sendBatch` chunks of at most 100 messages: 40 pupils
/// cost one subrequest, not 40 (constitution: 50 subrequests per request). Each message still names its
/// own intent, and fan-out is idempotent per intent; the sweep picks up anything a failed send leaves.
pub async fn announce_all(queue: Option<&EventsQueue>, school_id: Uuid, intents: Vec<Uuid>) {
    let Some(queue) = queue else { return };
    let work: Vec<Work> = intents
        .into_iter()
        .map(|intent_id| Work::InboxFanout { school_id, intent_id })
        .collect();
    if !work.is_empty() {
        let _ = queue.send_inbox(&work).await;
    }
}

fn dispatch_batches(school_id: Uuid, ids: &[Uuid]) -> impl Iterator<Item = Work> + '_ {
    ids.chunks(DISPATCH_BATCH)
        .map(move |chunk| Work::InboxDispatch {
            school_id,
            dispatch_ids: chunk.to_vec(),
        })
}

pub async fn process(
    db: &Db,
    ports: &Outbound,
    settings: &Settings,
    work: Work,
    now_ms: u64,
) -> Result<Vec<Work>, JobError> {
    #[cfg(feature = "demo")]
    {
        if !ports.push.is_demo() || !ports.email.is_demo() {
            return Err(JobError("inbox demo transport required".into()));
        }
        let school = match &work {
            Work::VoiceExpiry { school_id, .. }
            | Work::InboxFanout { school_id, .. }
            | Work::InboxDispatch { school_id, .. }
            | Work::PresenceEscalate { school_id, .. }
            | Work::StaffAlerts { school_id, .. }
            | Work::StaffAlertDispatch { school_id, .. } => *school_id,
        };
        let conn = db.lease().await.map_err(|_| database_unavailable())?;
        if db::demo::inbox_copies(&*conn, Some(school))
            .await?
            .is_empty()
        {
            return Ok(vec![]);
        }
    }
    match work {
        Work::VoiceExpiry { .. } => Ok(vec![]),
        Work::InboxFanout {
            school_id,
            intent_id,
        } => {
            let mut conn = db.lease().await.map_err(|_| database_unavailable())?;
            let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
            let page = dispatch::expand(&job, intent_id).await?;
            job.commit().await?;
            let mut next: Vec<_> = dispatch_batches(school_id, &page.dispatches).collect();
            if page.more {
                next.push(Work::InboxFanout {
                    school_id,
                    intent_id,
                });
            }
            Ok(next)
        }
        Work::InboxDispatch {
            school_id,
            dispatch_ids,
        } => {
            if dispatch_ids.is_empty() || dispatch_ids.len() > DISPATCH_BATCH {
                return Err(JobError("invalid inbox job batch size".into()));
            }
            let mut next = Vec::new();
            for id in dispatch_ids {
                if let Some(id) = deliver(db, ports, settings, school_id, id, now_ms, false).await? {
                    next.push(id);
                }
            }
            Ok(dispatch_batches(school_id, &next).collect())
        }
        Work::PresenceEscalate {
            school_id,
            request_ids,
            level,
        } => {
            if request_ids.is_empty() || request_ids.len() > 25 {
                return Err(JobError("invalid presence escalation batch size".into()));
            }
            let mut conn = db.lease().await.map_err(|_| database_unavailable())?;
            let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
            let now = chrono::DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(i64::MAX))
                .unwrap_or_default();
            let mut alert_ids = Vec::new();
            for request in request_ids {
                alert_ids.extend(db::presence::escalate_check(&job, request, level, now).await?);
            }
            job.commit().await?;
            Ok((!alert_ids.is_empty()).then_some(Work::StaffAlerts { school_id, alert_ids }).into_iter().collect())
        }
        Work::StaffAlerts {
            school_id,
            alert_ids,
        } => {
            if alert_ids.is_empty() || alert_ids.len() > 25 {
                return Err(JobError("invalid staff alert batch size".into()));
            }
            let mut conn = db.lease().await.map_err(|_| database_unavailable())?;
            let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
            let mut dispatches = Vec::new();
            for alert in alert_ids {
                dispatches.extend(db::inbox::staff_dispatch::expand(&job, alert).await?);
            }
            job.commit().await?;
            Ok(staff_batches(school_id, &dispatches).collect())
        }
        Work::StaffAlertDispatch {
            school_id,
            dispatch_ids,
        } => {
            if dispatch_ids.is_empty() || dispatch_ids.len() > DISPATCH_BATCH {
                return Err(JobError("invalid staff alert job batch size".into()));
            }
            let mut next = Vec::new();
            for id in dispatch_ids {
                if let Some(id) = deliver(db, ports, settings, school_id, id, now_ms, true).await? {
                    next.push(id);
                }
            }
            Ok(staff_batches(school_id, &next).collect())
        }
    }
}

fn database_unavailable() -> JobError {
    JobError("inbox database unavailable".into())
}

pub async fn sweep(db: &Db, queue: &dyn EventsJobs, now_ms: u64) -> Result<usize, JobError> {
    let mut conn = db.lease().await.map_err(|_| database_unavailable())?;
    #[cfg(feature = "demo")]
    let schools = db::demo::inbox_copies(&*conn, None).await?;
    #[cfg(not(feature = "demo"))]
    let schools = db::context::active_school_ids(&*conn).await?;
    let mut count = 0;
    for school_id in sweep_schools(&schools, now_ms) {
        let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
        let (intents, dispatches) = dispatch::recover(&job).await?;
        // Foundation 038–040 (2026-12-20): staff alerts.
        let (alerts, staff) = db::inbox::staff_dispatch::recover(&job).await?;
        job.commit().await?;
        let work: Vec<_> = intents
            .into_iter()
            .map(|intent_id| Work::InboxFanout {
                school_id,
                intent_id,
            })
            .chain(dispatch_batches(school_id, &dispatches))
            .chain((!alerts.is_empty()).then(|| Work::StaffAlerts {
                school_id,
                alert_ids: alerts,
            }))
            .chain(staff_batches(school_id, &staff))
            .collect();
        if !work.is_empty() {
            queue
                .send_inbox(&work)
                .await
                .map_err(|_| JobError("inbox queue unavailable".into()))?;
            count += work.len();
        }
    }
    Ok(count)
}

pub fn locator(membership: Uuid, recipient: Uuid) -> String {
    let mut bytes = [0; 32];
    bytes[..16].copy_from_slice(membership.as_bytes());
    bytes[16..].copy_from_slice(recipient.as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn decode_locator(value: &str) -> Option<(Uuid, Uuid)> {
    if value.len() != 43 {
        return None;
    }
    let mut bytes = [0; 32];
    if URL_SAFE_NO_PAD.decode_slice(value, &mut bytes).ok()? != bytes.len() {
        return None;
    }
    Some((
        Uuid::from_slice(&bytes[..16]).ok()?,
        Uuid::from_slice(&bytes[16..]).ok()?,
    ))
}

fn render_email(
    target: &Target,
    line: &str,
    details: &[(String, String)],
    tr: i18n::Translator,
    path: &str,
    settings: &Settings,
) -> Result<Email, JobError> {
    let origin = settings.app_origin.for_school(&target.school_slug);
    let url = format!("{}{path}", origin.trim_end_matches('/'));
    // 050 US3: the preferences of the role that received it, behind sign-in.
    let preferences_url = domain::Role::parse(&target.role).map_or_else(
        || url.clone(),
        |role| format!("{}notifications/preferences", settings.app_origin.school_home_url(&target.school_slug, role)),
    );
    let address = if cfg!(feature = "demo") {
        &target.demo_label
    } else {
        &target.email
    };
    let school = crate::mail::SchoolIdentity {
        name_ar: target.school_name_ar.clone(),
        name_latin: target.school_name_latin.clone(),
        palette_id: target.palette_id.clone(),
        logo_url: target
            .logo_object_key
            .as_ref()
            .map(|key| format!("{}/logos/{key}", origin.trim_end_matches('/'))),
        contact_phone: None,
        contact_email: None,
        contact_address: None,
    };
    crate::mail::render_inbox_alert(
        address,
        &school,
        &crate::mail::InboxAlert {
            line,
            details,
            category: &target.category,
            url: &url,
            preferences_url: &preferences_url,
        },
        tr,
        format!("inbox/{}", target.dispatch_id),
    )
    .map_err(|_| JobError("inbox email rendering failed".into()))
}

async fn deliver(
    db: &Db,
    ports: &Outbound,
    settings: &Settings,
    school_id: Uuid,
    id: Uuid,
    now_ms: u64,
    staff: bool,
) -> Result<Option<Uuid>, JobError> {
    let mut conn = db.lease().await.map_err(|_| database_unavailable())?;
    let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
    let claimed = if staff {
        db::inbox::staff_dispatch::claim(&job, id, uuid_v7(now_ms)).await?
    } else {
        dispatch::claim(&job, id, uuid_v7(now_ms)).await?
    };
    if let Some(skipped) = claimed.skipped {
        emit_skip(&ports.log, school_id, skipped.dispatch_id, &skipped.category, skipped.event.as_deref(), &skipped.role, skipped.reason);
    }
    let Some(target) = claimed.target else {
        job.commit().await?;
        return Ok(None);
    };
    let tr = i18n::Translator::new(
        i18n::Lang::parse(&target.language).unwrap_or(i18n::Lang::DEFAULT),
        arabic::DigitSystem::from_code(&target.digit_system).unwrap_or(arabic::DigitSystem::Arab),
    );
    let path = format!(
        "/inbox/open/{}",
        locator(target.membership_id, target.recipient_id)
    );
    // 050 FR-019: the line that says what happened, else the general one.
    let found = if staff {
        db::inbox::facts::for_staff_alert(&job, id, target.membership_id).await?
    } else {
        db::inbox::facts::for_dispatch(&job, id, target.membership_id, target.feature).await?
    };
    let message = found.and_then(|found| {
        let fmt = crate::render::SchoolFormat::of(tr, &found.month_names, &found.calendar_display, &found.timezone);
        let today = chrono::DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(i64::MAX)).unwrap_or_default();
        super::message::render(found.kind, &found.facts, tr, &fmt, fmt.local_date(today))
    });
    let (mut line, details) = message.map_or_else(Default::default, |m| (Some(m.line), m.details));
    if target.category == "voice_lessons" {
        let Some(words) = dispatch::voice_alert_words(&job, id).await? else {
            emit_skip(&ports.log, school_id, id, &target.category, target.event.as_deref(), &target.role, "ineligible");
            finish(&job, &target, staff, Completion::Skipped("ineligible")).await?;
            job.commit().await?;
            return Ok(None);
        };
        if ports.releases.lesson(school_id, words.host_membership).await == crate::release::Release::Off {
            emit_skip(&ports.log, school_id, id, &target.category, target.event.as_deref(), &target.role, "release_off");
            finish(&job, &target, staff, Completion::Skipped("ineligible")).await?;
            job.commit().await?;
            return Ok(None);
        }
        let pupil = words.pupil.split_whitespace().next().unwrap_or(&words.pupil);
        line = Some(tr.t_args("voice-alert-started", &i18n::Args::new()
            .str("child", pupil).str("group", words.group).str("teacher", words.teacher)));
    }
    // 066 FR-031: a changed lesson says what changed.
    let changed_lesson = !staff && target.feature && target.event.as_deref().is_some_and(|e| e.starts_with("lesson_change") || e == "session_changed_by_office");
    if changed_lesson && let Some(alert) = db::inbox::lesson_alert::for_dispatch(&job, id).await? {
        let fmt = crate::render::SchoolFormat::of(tr, &alert.month_names, &alert.calendar_display, "");
        line = Some(super::lesson_alert::line(&alert, tr, &fmt));
    }
    let prompt = line.unwrap_or_else(|| {
        tr.t_args(
            if target.feature {
                "notification-school-alert"
            } else {
                domain::notifications::prompt_key(target.event.as_deref())
            },
            &i18n::Args::new().str("school", target.school.clone()),
        )
    });
    // An account without a verified address is never emailed (050 FR-006); demo builds use the mailbox.
    if target.kind.is_none() && !cfg!(feature = "demo") && target.email.is_empty() {
        finish(&job, &target, staff, Completion::Skipped("no_address")).await?;
        job.commit().await?;
        return Ok(None);
    }
    let email = if target.kind.is_none() {
        #[cfg(not(feature = "demo"))]
        {
            use db::usage::{self, MailKind};
            let quota = crate::mail::Quota::default();
            let day = crate::jobs::quota_date(now_ms);
            let capacity = quota.daily_limit.saturating_sub(quota.reserved_for_codes);
            if !usage::reserve_mail(&job.tx, day, MailKind::Inbox, id, capacity).await? {
                let retry = (crate::mail::next_quota_day_ms(now_ms) - now_ms).div_ceil(1000) as u32;
                let outcome = if retry < target.ttl_seconds {
                    Completion::Retry(retry)
                } else {
                    // 050 FR-016: the operator sees how many, never which.
                    usage::record_usage(&job.tx, day, "emails_skipped", 1).await?;
                    Completion::Skipped("quota_expired")
                };
                finish(&job, &target, staff, outcome).await?;
                job.commit().await?;
                return Ok(None);
            }
        }
        let email = render_email(&target, &prompt, &details, tr, &path, settings)?;
        let request = serde_json::json!([
            email.to,
            email.subject,
            email.html,
            email.text,
            email.idempotency_key
        ]);
        let fingerprint = crate::code::hmac_sha256(
            settings.otp_pepper.as_bytes(),
            format!("inbox/email/{request}").as_bytes(),
        );
        let same = if staff {
            db::inbox::staff_dispatch::store_fingerprint(&job, &target, &fingerprint).await?
        } else {
            dispatch::store_fingerprint(&job, &target, &fingerprint).await?
        };
        if !same {
            finish(&job, &target, staff, Completion::Skipped("request_changed")).await?;
            job.commit().await?;
            return Ok(None);
        }
        Some(email)
    } else {
        None
    };
    job.commit().await?;
    drop(conn);

    let result = if let Some(email) = email.as_ref() {
        ports
            .email
            .send(&ScopedEmail {
                school_id,
                dispatch_id: id,
                message: email,
            })
            .await
    } else {
        let destination = match (
            target.kind.as_deref(),
            target.destination.as_deref(),
            target.p256dh.as_deref(),
            target.auth.as_deref(),
        ) {
            (Some("fcm"), Some(token), _, _) if !cfg!(feature = "demo") => {
                Some(PushDestination::Fcm(token))
            }
            (Some("apns"), Some(token), _, _) if !cfg!(feature = "demo") => {
                Some(PushDestination::Apns(token))
            }
            (Some("web_push"), Some(endpoint), Some(p256dh), Some(auth))
                if !cfg!(feature = "demo") =>
            {
                Some(PushDestination::WebPush {
                    endpoint,
                    p256dh,
                    auth,
                })
            }
            (Some("demo"), _, _, _) if cfg!(feature = "demo") => Some(PushDestination::Demo {
                label: &target.demo_label,
            }),
            _ => None,
        };
        match destination {
            Some(destination) => {
                ports
                    .push
                    .send(&PushAlert {
                        school_id,
                        dispatch_id: id,
                        ttl_seconds: target.ttl_seconds,
                        destination,
                        title: &target.school,
                        prompt: &prompt,
                        path: &path,
                        category: &target.category,
                        event: target.event.as_deref(),
                        role: &target.role,
                        lag_ms: target.lag_ms,
                    })
                    .await
            }
            None => {
                emit_skip(&ports.log, school_id, id, &target.category, target.event.as_deref(), &target.role, "unsupported_destination");
                Err(MailError::Permanent("unsupported inbox destination".into()))
            }
        }
    };
    let mut conn = db.lease().await.map_err(|_| database_unavailable())?;
    let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
    let (completion, next) = match result {
        Ok(()) => {
            #[cfg(not(feature = "demo"))]
            if email.is_some() {
                db::usage::confirm_mail(
                    &job.tx,
                    crate::jobs::quota_date(now_ms),
                    db::usage::MailKind::Inbox,
                    id,
                )
                .await?;
            }
            (Completion::Accepted, None)
        }
        Err(MailError::Permanent(reason))
            if reason == DESTINATION_EXPIRED && target.registration_id.is_some() =>
        {
            if let Some(registration) = target.registration_id {
                dispatch::retire(&job, registration).await?;
            }
            emit_skip(&ports.log, school_id, id, &target.category, target.event.as_deref(), &target.role, DESTINATION_EXPIRED);
            (Completion::Skipped(DESTINATION_EXPIRED), None)
        }
        Err(MailError::Transient {
            retry_after_secs, ..
        }) if target.attempts < 6 => {
            let backoff = 60 * (1 << (target.attempts - 1));
            (
                Completion::Retry(
                    retry_after_secs
                        .unwrap_or(backoff)
                        .max(backoff)
                        .min(23 * 3600),
                ),
                None,
            )
        }
        Err(_) => (Completion::Failed("provider_refused"), None),
    };
    finish(&job, &target, staff, completion).await?;
    job.commit().await?;
    Ok(next)
}

fn emit_skip(
    log: &Option<crate::obs::Logger>,
    school_id: Uuid,
    dispatch_id: Uuid,
    category: &str,
    event: Option<&str>,
    role: &str,
    reason: &'static str,
) {
    if let Some(log) = log {
        log.emit(
            &crate::obs::Entry::push_skip(school_id)
                .dispatch(dispatch_id)
                .category(category)
                .event(event)
                .role(role)
                .reason(reason),
        );
    }
}

/// Parses the optional `?d=<uuid>` push dispatch ID from a link query string (037 FR-033).
pub fn parse_dispatch_query(query: Option<&str>) -> Option<Uuid> {
    let query = query?;
    for pair in query.split('&') {
        if let Some(value) = pair.strip_prefix("d=") {
            return Uuid::parse_str(value).ok();
        }
    }
    None
}

/// Stamps `opened_at` for an accepted push dispatch belonging to the caller and emits `ev=push_open`.
pub async fn record_and_log_open(
    req: &db::context::Request<'_>,
    parts: &axum::http::request::Parts,
    dispatch_id: Option<Uuid>,
    recipient_id: Uuid,
    resolve_outcome: &'static str,
) {
    let Some(dispatch_id) = dispatch_id else {
        return;
    };
    let opened = db::inbox::dispatch::record_push_open(req, dispatch_id, recipient_id)
        .await
        .ok()
        .flatten();
    let Some(log) = parts.extensions.get::<crate::obs::Logger>() else {
        return;
    };
    let req_id = parts
        .extensions
        .get::<crate::http::RequestId>()
        .map_or_else(Uuid::nil, |r| r.0);
    if let Some(info) = opened {
        let mut entry = crate::obs::Entry::push_open(req_id, req.actor.school_id)
            .dispatch(dispatch_id)
            .channel_code(&info.channel)
            .category(&info.category)
            .event((!info.event.is_empty()).then_some(info.event.as_str()))
            .role(&info.role)
            .resolve_outcome(resolve_outcome)
            .first_open(info.first_open);
        if let Some(sent_at) = info.sent_at {
            let now_ms = i64::try_from(log.now_ms()).unwrap_or(i64::MAX);
            let sent_ms = sent_at.timestamp_millis();
            if now_ms >= sent_ms {
                entry = entry.time_to_open_ms(u64::try_from(now_ms - sent_ms).unwrap_or(0));
            }
        }
        log.emit(&entry);
    } else if resolve_outcome != "ok" {
        log.emit(
            &crate::obs::Entry::push_open(req_id, req.actor.school_id)
                .dispatch(dispatch_id)
                .channel_code("unknown")
                .role(req.actor.role.as_str())
                .resolve_outcome(resolve_outcome)
                .first_open(false),
        );
    }
}

async fn finish(
    job: &db::context::Job<'_>,
    target: &Target,
    staff: bool,
    result: Completion,
) -> Result<(), JobError> {
    if staff {
        db::inbox::staff_dispatch::finish(job, target, result).await?;
    } else {
        dispatch::finish(job, target, result).await?;
    }
    Ok(())
}

pub struct MailTransport(pub Arc<dyn crate::mail::Mailer>);

impl InboxEmail for MailTransport {
    fn send<'a>(&'a self, email: &'a ScopedEmail<'_>) -> BoxFuture<'a, Result<(), MailError>> {
        self.0.send(email.message)
    }
}

#[derive(Clone)]
pub struct WebPushPublicKey(pub String);

pub fn valid_fcm_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 4096
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b':'))
}

pub fn valid_apns_token(token: &str) -> bool {
    (64..=200).contains(&token.len())
        && token
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}

pub fn valid_web_push(endpoint: &str, p256dh: &str, auth: &str) -> bool {
    if endpoint.len() > 2048 || p256dh.len() != 87 || auth.len() != 22 || endpoint.contains('#') {
        return false;
    }
    let Ok(url) = endpoint.parse::<axum::http::Uri>() else {
        return false;
    };
    if url.scheme_str() != Some("https")
        || !matches!(
            url.authority().map(|a| a.as_str()),
            Some("fcm.googleapis.com" | "updates.push.services.mozilla.com" | "web.push.apple.com")
        )
        || !url.path().starts_with('/')
        || url.path().len() <= 1
    {
        return false;
    }
    URL_SAFE_NO_PAD
        .decode(p256dh)
        .is_ok_and(|key| key.len() == 65 && key[0] == 4)
        && URL_SAFE_NO_PAD
            .decode(auth)
            .is_ok_and(|key| key.len() == 16)
}

pub fn link_auth(
    parts: &axum::http::request::Parts,
    value: &str,
) -> Result<(crate::auth::Auth, Uuid), crate::http::Problem> {
    use crate::{
        auth::{Auth, Target, session_token},
        http::{Problem, ProblemCode, RequestId, Surface, translator_for},
    };
    let surface = Surface::of_path(parts.uri.path());
    let translator = translator_for(&parts.headers);
    let (membership, recipient) = decode_locator(value)
        .ok_or_else(|| Problem::new(ProblemCode::NotFound, surface, translator))?;
    let token = session_token(parts, surface)
        .ok_or_else(|| Problem::new(ProblemCode::Unauthenticated, surface, translator))?;
    Ok((
        Auth {
            token,
            target: Target::Membership(membership),
            school_host: parts
                .extensions
                .get::<crate::school_host::SchoolHost>()
                .cloned(),
            request_id: parts
                .extensions
                .get::<RequestId>()
                .map_or(Uuid::nil(), |id| id.0),
            surface,
            translator,
            line: format!("{} {}", parts.method, parts.uri.path()),
            path: parts.uri.path().to_string(),
            ret: None,
            filters: Default::default(),
            facts: parts.extensions.get::<crate::obs::RequestFacts>().cloned(),
        },
        recipient,
    ))
}

#[cfg(test)]
mod payload_tests {
    use super::*;

    #[test]
    fn only_urgent_presence_requests_name_the_android_channel() {
        let alert = |category| PushAlert {
            school_id: Uuid::nil(),
            dispatch_id: Uuid::nil(),
            ttl_seconds: 60,
            destination: PushDestination::Demo { label: "x" },
            title: "مدرسة",
            prompt: "سطر",
            path: "/inbox/open/x",
            category,
            event: None,
            role: "guardian",
            lag_ms: 0,
        };
        let urgent = push_payload(&alert("urgent_presence_requests"));
        assert_eq!(urgent["channel"], "presence_urgent");
        assert_eq!(urgent["category"], "urgent_presence_requests");
        for category in ["school_notices", "teacher_notes", "extra_sessions"] {
            let payload = push_payload(&alert(category));
            assert!(payload.get("channel").is_none(), "{category}");
            // FCM data values must all be strings.
            assert!(payload.as_object().unwrap().values().all(|v| v.is_string()));
        }
    }

    /// 038 FR-031: quick replies only on an urgent request (or its reminder) to guardians.
    #[test]
    fn only_urgent_requests_carry_the_quick_reply_category() {
        let alert = |event| PushAlert {
            school_id: Uuid::nil(),
            dispatch_id: Uuid::nil(),
            ttl_seconds: 60,
            destination: PushDestination::Demo { label: "x" },
            title: "مدرسة",
            prompt: "سطر",
            path: "/inbox/open/x",
            category: "urgent_presence_requests",
            event: Some(event),
            role: "guardian",
            lag_ms: 0,
        };
        for event in ["urgent_request_sent", "urgent_request_reminded"] {
            let payload = push_payload(&alert(event));
            assert_eq!(payload["apnsCategory"], "PRESENCE_URGENT");
            assert_eq!(payload["event"], event);
        }
        for event in ["urgent_request_escalated", "urgent_request_cancelled"] {
            assert!(push_payload(&alert(event)).get("apnsCategory").is_none(), "{event}");
        }
    }
}

// Foundation 038–040 (2026-12-20): the subrequest budget of a multi-pupil publication.
#[cfg(test)]
mod announce_tests {
    use super::*;
    use crate::jobs::{EventsJobs, EventsMessage};
    use crate::mail::QueueError;
    use std::sync::Mutex;

    /// Counts `send_inbox` calls and the `sendBatch` chunks the Worker would make of each (100 max).
    #[derive(Default)]
    struct Counting(Mutex<(usize, usize, Vec<Work>)>);

    impl EventsJobs for Counting {
        fn send<'a>(&'a self, _m: &'a [EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
            Box::pin(async { Ok(()) })
        }
        fn send_inbox<'a>(&'a self, work: &'a [Work]) -> BoxFuture<'a, Result<(), QueueError>> {
            Box::pin(async move {
                let mut c = self.0.lock().unwrap();
                c.0 += 1;
                c.1 += work.len().div_ceil(100);
                c.2.extend_from_slice(work);
                Ok(())
            })
        }
    }

    #[tokio::test]
    async fn forty_pupils_cost_one_queue_call_and_keep_one_message_per_intent() {
        let counting = Arc::new(Counting::default());
        let queue: EventsQueue = counting.clone();
        let school = Uuid::from_u128(1);
        let intents: Vec<Uuid> = (1..=40).map(Uuid::from_u128).collect();
        announce_all(Some(&queue), school, intents.clone()).await;
        let (calls, batches, work) = counting.0.lock().unwrap().clone();
        assert_eq!((calls, batches), (1, 1), "one sendBatch for 40 intents");
        let sent: Vec<Uuid> = work
            .iter()
            .map(|w| match w {
                Work::InboxFanout { school_id, intent_id } if *school_id == school => *intent_id,
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(sent, intents, "one message per intent, so fan-out stays idempotent per intent");

        let many: Vec<Uuid> = (1..=150).map(Uuid::from_u128).collect();
        announce_all(Some(&queue), school, many).await;
        let (calls, batches, _) = counting.0.lock().unwrap().clone();
        assert_eq!((calls, batches), (2, 3), "150 more intents: one call, two batches of at most 100");
        announce_all(Some(&queue), school, Vec::new()).await;
        assert_eq!(counting.0.lock().unwrap().0, 2, "nothing to announce sends nothing");
    }
}
