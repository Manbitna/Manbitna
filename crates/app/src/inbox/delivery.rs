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
    InboxFanout {
        school_id: Uuid,
        intent_id: Uuid,
    },
    InboxDispatch {
        school_id: Uuid,
        dispatch_ids: Vec<Uuid>,
    },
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
            Work::InboxFanout { school_id, .. } | Work::InboxDispatch { school_id, .. } => {
                *school_id
            }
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
                if let Some(id) = deliver(db, ports, settings, school_id, id, now_ms).await? {
                    next.push(id);
                }
            }
            Ok(dispatch_batches(school_id, &next).collect())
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
        job.commit().await?;
        let work: Vec<_> = intents
            .into_iter()
            .map(|intent_id| Work::InboxFanout {
                school_id,
                intent_id,
            })
            .chain(dispatch_batches(school_id, &dispatches))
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
    title: &str,
    prompt: &str,
    tr: i18n::Translator,
    url: &str,
    origin: &str,
) -> Result<Email, JobError> {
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
        title,
        prompt,
        tr,
        url,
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
) -> Result<Option<Uuid>, JobError> {
    let mut conn = db.lease().await.map_err(|_| database_unavailable())?;
    let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
    let claimed = dispatch::claim(&job, id, uuid_v7(now_ms)).await?;
    let Some(target) = claimed.target else {
        job.commit().await?;
        return Ok(claimed.fallback);
    };
    let tr = i18n::Translator::new(
        i18n::Lang::parse(&target.language).unwrap_or(i18n::Lang::DEFAULT),
        arabic::DigitSystem::from_code(&target.digit_system).unwrap_or(arabic::DigitSystem::Arab),
    );
    let path = format!(
        "/inbox/open/{}",
        locator(target.membership_id, target.recipient_id)
    );
    let prompt = tr.t(if target.feature { "notification-school-alert" } else { "inbox-alert-prompt" });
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
                    Completion::Skipped("quota_expired")
                };
                dispatch::finish(&job, &target, outcome).await?;
                job.commit().await?;
                return Ok(None);
            }
        }
        let origin = settings.app_origin.for_school(&target.school_slug);
        let url = format!("{}{}", origin.trim_end_matches('/'), path);
        let email = render_email(&target, &target.school, &prompt, tr, &url, &origin)?;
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
        if !dispatch::store_fingerprint(&job, &target, &fingerprint).await? {
            dispatch::finish(&job, &target, Completion::Skipped("request_changed")).await?;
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
                    })
                    .await
            }
            None => Err(MailError::Permanent("unsupported inbox destination".into())),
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
            (Completion::Retry(0), Some(id))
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
    dispatch::finish(&job, &target, completion).await?;
    job.commit().await?;
    Ok(next)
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
            path: parts.uri.path().to_string(),
            ret: None,
            facts: parts.extensions.get::<crate::obs::RequestFacts>().cloned(),
        },
        recipient,
    ))
}
