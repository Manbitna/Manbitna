//! Email (feature 001 T029, research R5).
//!
//! - [`Mailer`] is the port. [`DevMailer`] prints to the console (`EMAIL_API_KEY=dev`);
//!   [`ResendMailer`] posts to Resend through the small [`HttpClient`] trait, so the Worker can
//!   back it with `fetch` and tests with a fake. Brevo or Cloudflare Email Sending would be
//!   further adapters.
//! - [`render_invitation`] and [`render_sign_in_code`] build the Arabic (or French, English)
//!   messages from Fluent and `templates/email/`. The invitation carries the school's identity with
//!   a small Manbitna endorsement (FR-004); the sign-in code email is Manbitna's own, in ink.
//! - Invitations travel through a queue ([`EmailQueue`], the Worker's `EMAIL_QUEUE`) so a burst
//!   stays inside the provider's daily cap. [`InvitationSender::submit`] enqueues, with a delay
//!   when the quota of the day is used; [`decide`] is what the queue consumer asks before each
//!   send. Sign-in codes are never queued; [`Quota::reserved_for_codes`] keeps room for them.
//!
//! The queue message carries the invitation link, because only the token's hash is stored
//! (research R4). It is the one place the raw token waits, which is why the queue is private to the
//! Worker.

use std::sync::{Arc, Mutex};

use arabic::DigitSystem;
use askama::Template;
use design::{Colours, INK, NEUTRALS_LIGHT, PALETTES, Palette};
use domain::Role;
use i18n::{Args, Lang, Translator};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::http::BoxFuture;

// ---------------------------------------------------------------------------------------------
// Port

/// A message ready to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub html: String,
    pub text: String,
    /// Stops a retried send from delivering twice (Resend's `Idempotency-Key`, valid for 24 hours).
    pub idempotency_key: Option<String>,
}

/// Why a send failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailError {
    /// Try again later: the provider is busy, over its limit or unreachable.
    Transient {
        retry_after_secs: Option<u32>,
        detail: String,
    },
    /// Retrying cannot help: the provider refused this message or our credentials.
    Permanent(String),
}

impl std::fmt::Display for MailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailError::Transient { detail, .. } => write!(f, "mail send failed, retryable: {detail}"),
            MailError::Permanent(detail) => write!(f, "mail send refused: {detail}"),
        }
    }
}

impl std::error::Error for MailError {}

/// Sends one email.
pub trait Mailer: Send + Sync {
    fn send<'a>(&'a self, email: &'a Email) -> BoxFuture<'a, Result<(), MailError>>;

    /// Whether this is the demo mailbox, which delivers nothing (feature 010 R6). The test that no
    /// demo build wires a real sender reads it.
    #[cfg(feature = "demo")]
    fn is_demo(&self) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------------------------
// Dev mailer

const DEV_OUTBOX_LIMIT: usize = 100;

/// Prints each message to the console instead of sending it, and keeps the last
/// [`DEV_OUTBOX_LIMIT`] in memory for tests. The Worker passes `console.log` as the printer
/// (`println!` has no stdout there).
#[derive(Clone)]
pub struct DevMailer {
    print: fn(&str),
    outbox: Arc<Mutex<Vec<Email>>>,
}

impl DevMailer {
    pub fn new(print: fn(&str)) -> DevMailer {
        DevMailer {
            print,
            outbox: Arc::default(),
        }
    }

    /// Prints to standard output (the devserver).
    pub fn stdout() -> DevMailer {
        DevMailer::new(|line| println!("{line}"))
    }

    /// The messages kept so far, oldest first.
    pub fn outbox(&self) -> Vec<Email> {
        self.outbox.lock().map(|o| o.clone()).unwrap_or_default()
    }
}

impl Mailer for DevMailer {
    fn send<'a>(&'a self, email: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            (self.print)(&format!(
                "dev mailer: to {}\n  subject: {}\n{}",
                email.to,
                email.subject,
                email.text.lines().map(|l| format!("  | {l}")).collect::<Vec<_>>().join("\n")
            ));
            if let Ok(mut outbox) = self.outbox.lock() {
                if outbox.len() == DEV_OUTBOX_LIMIT {
                    outbox.remove(0);
                }
                outbox.push(email.clone());
            }
            Ok(())
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Resend adapter

/// What an HTTP call returned.
#[derive(Clone, Debug)]
pub struct HttpReply {
    pub status: u16,
    pub body: String,
    /// Seconds from a `Retry-After` header, when there is one.
    pub retry_after_secs: Option<u32>,
}

/// The one HTTP call the mail adapters need. The Worker implements it with `fetch`.
pub trait HttpClient: Send + Sync {
    /// POSTs `body` (JSON) to `url` with `headers`. An `Err` is a network failure.
    fn post_json<'a>(
        &'a self,
        url: &'a str,
        headers: &'a [(&'a str, String)],
        body: String,
    ) -> BoxFuture<'a, Result<HttpReply, String>>;
}

const RESEND_URL: &str = "https://api.resend.com/emails";

/// Sends through Resend's HTTP API. The key comes from the `EMAIL_API_KEY` Worker secret; the
/// sender from `EMAIL_FROM` or the default.
#[derive(Clone)]
pub struct ResendMailer {
    http: Arc<dyn HttpClient>,
    api_key: String,
    from: String,
}

/// Default sender (research R5): `no-reply@manbitna.com` under the product's name.
pub const DEFAULT_FROM: &str = "منبتنا <no-reply@manbitna.com>";

impl ResendMailer {
    pub fn new(http: Arc<dyn HttpClient>, api_key: impl Into<String>, from: impl Into<String>) -> Self {
        ResendMailer {
            http,
            api_key: api_key.into(),
            from: from.into(),
        }
    }

    fn payload(&self, email: &Email) -> String {
        serde_json::json!({
            "from": self.from,
            "to": [email.to],
            "subject": email.subject,
            "html": email.html,
            "text": email.text,
        })
        .to_string()
    }
}

impl std::fmt::Debug for ResendMailer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResendMailer").field("from", &self.from).finish_non_exhaustive()
    }
}

impl Mailer for ResendMailer {
    fn send<'a>(&'a self, email: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            let mut headers = vec![
                ("Authorization", format!("Bearer {}", self.api_key)),
                ("Content-Type", "application/json".to_string()),
            ];
            if let Some(key) = &email.idempotency_key {
                headers.push(("Idempotency-Key", key.clone()));
            }
            let reply = self
                .http
                .post_json(RESEND_URL, &headers, self.payload(email))
                .await
                .map_err(|detail| MailError::Transient {
                    retry_after_secs: None,
                    detail,
                })?;
            match reply.status {
                200..=299 => Ok(()),
                // Busy, over the plan's limit, or an idempotent request still in flight.
                408 | 409 | 425 | 429 | 500..=599 => Err(MailError::Transient {
                    retry_after_secs: reply.retry_after_secs,
                    detail: format!("Resend answered {}", reply.status),
                }),
                status => Err(MailError::Permanent(format!(
                    "Resend answered {status}: {}",
                    reply.body.chars().take(200).collect::<String>()
                ))),
            }
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Rendering

/// A school's identity as an email shows it (FR-004).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchoolIdentity {
    pub name_ar: String,
    pub name_latin: Option<String>,
    /// Catalog palette id; an unknown one falls back to ink.
    pub palette_id: String,
    /// Absolute URL of the logo, when the school has one. Without it the email shows the first
    /// letter of the name on the palette's colour.
    pub logo_url: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_address: Option<String>,
}

impl SchoolIdentity {
    fn palette(&self) -> &'static Palette {
        PALETTES.iter().find(|p| p.id == self.palette_id).unwrap_or(&INK)
    }
}

fn colours(palette: &'static Palette) -> &'static Colours {
    &palette.light
}

#[derive(Template)]
#[template(path = "email/invitation.html")]
struct InvitationHtml {
    lang: &'static str,
    dir: &'static str,
    subject: String,
    bg: &'static str,
    raised: &'static str,
    line: &'static str,
    fg: &'static str,
    fg2: &'static str,
    stone: &'static str,
    main: &'static str,
    on_main: &'static str,
    school_name: String,
    school_name_latin: Option<String>,
    logo_url: Option<String>,
    initial: String,
    greeting: String,
    body: String,
    button: String,
    link: String,
    expiry: String,
    ignore: String,
    has_contacts: bool,
    phone_label: String,
    phone: Option<String>,
    email_label: String,
    email: Option<String>,
    address_label: String,
    address: Option<String>,
    endorsement: String,
}

#[derive(Template)]
#[template(path = "email/sign_in_code.html")]
struct SignInCodeHtml {
    lang: &'static str,
    dir: &'static str,
    subject: String,
    bg: &'static str,
    raised: &'static str,
    line: &'static str,
    fg: &'static str,
    fg2: &'static str,
    ink: &'static str,
    on_ink: &'static str,
    tint: &'static str,
    app_name: String,
    greeting: String,
    body_before: String,
    code: String,
    expiry: String,
    ignore: String,
}

/// Everything an invitation email says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvitationContent {
    pub recipient_name: String,
    pub school: SchoolIdentity,
    /// Database value of the role (`teacher`, `finance_officer`, …).
    pub role: String,
    /// `https://manbitna.com/i/{token}`.
    pub link: String,
    /// Whole days until the invitation expires, shown in the school's digits.
    pub expires_in_days: i64,
    /// `ar`, `fr` or `en`: the school's default language.
    pub lang: String,
    /// `arab` or `latn`.
    pub digits: String,
}

impl InvitationContent {
    fn translator(&self) -> Translator {
        Translator::new(
            Lang::parse(&self.lang).unwrap_or(Lang::DEFAULT),
            DigitSystem::from_code(&self.digits).unwrap_or(DigitSystem::Latn),
        )
    }
}

/// The invitation email for `to`. `idempotency_key` is normally the invitation id.
pub fn render_invitation(
    to: &str,
    content: &InvitationContent,
    idempotency_key: Option<String>,
) -> askama::Result<Email> {
    let tr = content.translator();
    let school = &content.school;
    let c = colours(school.palette());
    let n = NEUTRALS_LIGHT;
    let role_name = Role::parse(&content.role).map_or_else(String::new, |r| tr.t(r.message_key()));


    let subject = tr.t_args("email-invitation-subject", &Args::new().str("school", school.name_ar.clone()));
    let greeting = tr.t_args(
        "email-invitation-greeting",
        &Args::new().str("name", content.recipient_name.clone()),
    );
    let body = tr.t_args(
        "email-invitation-body",
        &Args::new().str("school", school.name_ar.clone()).str("role", role_name),
    );
    let expiry = tr.t_args(
        "email-invitation-expiry",
        &Args::new().num("count", content.expires_in_days),
    );
    let ignore = tr.t("email-invitation-ignore");
    let button = tr.t("invitation-accept");
    let endorsement = tr.t("provider-endorsement");

    let mut text = vec![
        school.name_ar.clone(),
        greeting.clone(),
        body.clone(),
        content.link.clone(),
        expiry.clone(),
        ignore.clone(),
    ];
    for (label, value) in [
        ("setting-contact-phone", &school.contact_phone),
        ("setting-contact-email", &school.contact_email),
        ("setting-contact-address", &school.contact_address),
    ] {
        if let Some(value) = value {
            text.push(format!("{}: {}", tr.t(label), value));
        }
    }
    text.push(endorsement.clone());

    let html = InvitationHtml {
        lang: tr.lang.code(),
        dir: tr.lang.dir(),
        subject: subject.clone(),
        bg: n.surface,
        raised: n.raised,
        line: n.line,
        fg: n.fg,
        fg2: n.fg2,
        stone: n.stone,
        main: c.main,
        on_main: c.on_main,
        school_name: school.name_ar.clone(),
        school_name_latin: school.name_latin.clone(),
        logo_url: school.logo_url.clone(),
        initial: school.name_ar.chars().next().map_or_else(String::new, |ch| ch.to_string()),
        greeting,
        body,
        button,
        link: content.link.clone(),
        expiry,
        ignore,
        has_contacts: school.contact_phone.is_some()
            || school.contact_email.is_some()
            || school.contact_address.is_some(),
        phone_label: tr.t("setting-contact-phone"),
        phone: school.contact_phone.clone(),
        email_label: tr.t("setting-contact-email"),
        email: school.contact_email.clone(),
        address_label: tr.t("setting-contact-address"),
        address: school.contact_address.clone(),
        endorsement,
    }
    .render()?;
    Ok(Email {
        to: to.to_string(),
        subject,
        html,
        text: text.join("\n\n"),
        idempotency_key,
    })
}

/// The sign-in code email: Manbitna's own, in ink, with no school identity. `code` is shown as
/// given (Western digits, so it can be copied as typed; the form also accepts Arabic-Indic).
pub fn render_sign_in_code(
    to: &str,
    code: &str,
    valid_minutes: i64,
    tr: Translator,
) -> askama::Result<Email> {
    let n = NEUTRALS_LIGHT;
    let subject = tr.t("email-code-subject");
    let greeting = tr.t("email-code-greeting");
    let body = tr.t_args("email-code-body", &Args::new().str("code", code));
    let body_before = tr
        .t_args("email-code-body", &Args::new().str("code", ""))
        .trim()
        .to_string();
    let expiry = tr.t_args("email-code-expiry", &Args::new().num("count", valid_minutes));
    let ignore = tr.t("email-code-ignore");
    let html = SignInCodeHtml {
        lang: tr.lang.code(),
        dir: tr.lang.dir(),
        subject: subject.clone(),
        bg: n.surface,
        raised: n.raised,
        line: n.line,
        fg: n.fg,
        fg2: n.fg2,
        ink: INK.light.main,
        on_ink: INK.light.on_main,
        tint: INK.light.main_tint,
        app_name: tr.t("app-name"),
        greeting: greeting.clone(),
        body_before,
        code: code.to_string(),
        expiry: expiry.clone(),
        ignore: ignore.clone(),
    }
    .render()?;
    Ok(Email {
        to: to.to_string(),
        subject,
        html,
        text: [greeting, body, expiry, ignore].join("\n\n"),
        idempotency_key: None,
    })
}

// ---------------------------------------------------------------------------------------------
// Quota and queue

/// Resend's free plan: 100 emails a day (research R5).
pub const DAILY_LIMIT: u32 = 100;
/// Emails of the day kept for sign-in codes, which are sent at once and never queued.
pub const CODE_RESERVE: u32 = 20;
/// Cloudflare Queues accepts a delay of at most 12 hours.
pub const MAX_QUEUE_DELAY_SECS: u32 = 12 * 60 * 60;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// The daily email quota. The day is the UTC day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    pub daily_limit: u32,
    pub reserved_for_codes: u32,
}

impl Default for Quota {
    fn default() -> Self {
        Quota {
            daily_limit: DAILY_LIMIT,
            reserved_for_codes: CODE_RESERVE,
        }
    }
}

impl Quota {
    /// Whether another invitation may go out today, given how many the queue consumer sent.
    pub fn admits_invitation(&self, sent_today: u32) -> bool {
        sent_today < self.daily_limit.saturating_sub(self.reserved_for_codes)
    }
}

/// The start of the next UTC day after `now_ms`: when the quota is fresh.
pub fn next_quota_day_ms(now_ms: u64) -> u64 {
    (now_ms / DAY_MS + 1) * DAY_MS
}

/// The UTC day number (days since the epoch) of `now_ms`, to key the day's count.
pub fn quota_day(now_ms: u64) -> u64 {
    now_ms / DAY_MS
}

/// An invitation waiting in the queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedInvitation {
    pub school_id: Uuid,
    pub invitation_id: Uuid,
    pub to: String,
    pub content: InvitationContent,
    /// Do not send before this instant (Unix milliseconds): the start of the next quota day when
    /// the quota was used at submission, else the submission time.
    pub not_before_ms: u64,
}

/// Why a queue operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueError(pub String);

impl std::fmt::Display for QueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "queue error: {}", self.0)
    }
}

impl std::error::Error for QueueError {}

/// The producer side of `EMAIL_QUEUE`.
pub trait EmailQueue: Send + Sync {
    /// Enqueues the message, to be delivered after `delay_secs` (at most [`MAX_QUEUE_DELAY_SECS`]).
    fn enqueue<'a>(
        &'a self,
        message: &'a QueuedInvitation,
        delay_secs: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>>;

    /// Whether this is the demo mailbox, which delivers nothing (feature 010 R6).
    #[cfg(feature = "demo")]
    fn is_demo(&self) -> bool {
        false
    }
}

/// What happened to a submitted invitation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submitted {
    /// Queued for sending now.
    Sending,
    /// The quota of today is used: held until `until_ms`. The caller records it as
    /// `invitations.queued_until` (`db::invitations::set_queued_until`) so the office sees
    /// "queued, sends tomorrow".
    Held { until_ms: u64 },
}

/// Hands invitations to the queue, respecting the daily quota (data-model.md
/// `Invitation.queued_until`).
#[derive(Clone)]
pub struct InvitationSender {
    queue: Arc<dyn EmailQueue>,
    quota: Quota,
}

impl InvitationSender {
    pub fn new(queue: Arc<dyn EmailQueue>, quota: Quota) -> Self {
        InvitationSender { queue, quota }
    }

    /// The queue invitations go to (feature 010's test that a demo build sends nothing reads it).
    #[cfg(feature = "demo")]
    pub fn queue(&self) -> &dyn EmailQueue {
        &*self.queue
    }

    /// Queues `invitation`. `sent_today` is the count of the day's queued sends so far
    /// ([`sent_today`] callers read it from `usage_daily`). The invitation row's id must already
    /// exist (the caller inserted it in its transaction).
    pub async fn submit(
        &self,
        mut invitation: QueuedInvitation,
        sent_today: u32,
        now_ms: u64,
    ) -> Result<Submitted, QueueError> {
        if self.quota.admits_invitation(sent_today) {
            invitation.not_before_ms = now_ms;
            self.queue.enqueue(&invitation, 0).await?;
            return Ok(Submitted::Sending);
        }
        let until_ms = next_quota_day_ms(now_ms);
        invitation.not_before_ms = until_ms;
        let delay = u32::try_from((until_ms - now_ms) / 1000).unwrap_or(u32::MAX);
        self.queue
            .enqueue(&invitation, delay.min(MAX_QUEUE_DELAY_SECS))
            .await?;
        Ok(Submitted::Held { until_ms })
    }
}

/// What the queue consumer does with an invitation message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Send it now.
    Send,
    /// Too early (`not_before_ms` is ahead, or a delay was capped at 12 hours): redeliver after
    /// `retry_in_secs`.
    Wait { retry_in_secs: u32 },
    /// The quota of the day is used: redeliver after `retry_in_secs`, and record
    /// `queued_until = until_ms`.
    Hold { retry_in_secs: u32, until_ms: u64 },
}

/// The consumer's decision for a message, from the clock and the day's count.
pub fn decide(now_ms: u64, not_before_ms: u64, sent_today: u32, quota: &Quota) -> Decision {
    let secs_until = |t: u64| u32::try_from(t.saturating_sub(now_ms).div_ceil(1000)).unwrap_or(u32::MAX);
    if now_ms < not_before_ms {
        return Decision::Wait {
            retry_in_secs: secs_until(not_before_ms).clamp(1, MAX_QUEUE_DELAY_SECS),
        };
    }
    if quota.admits_invitation(sent_today) {
        return Decision::Send;
    }
    let until_ms = next_quota_day_ms(now_ms);
    Decision::Hold {
        retry_in_secs: secs_until(until_ms).clamp(1, MAX_QUEUE_DELAY_SECS),
        until_ms,
    }
}

// ---------------------------------------------------------------------------------------------
// Tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn school() -> SchoolIdentity {
        SchoolIdentity {
            name_ar: "مدرسة السدر".into(),
            name_latin: Some("Sidr School".into()),
            palette_id: "sidr".into(),
            logo_url: None,
            contact_phone: Some("+213 555 01 02 03".into()),
            contact_email: Some("office@sidr.example".into()),
            contact_address: Some("شارع النخيل، الجزائر".into()),
        }
    }

    fn content() -> InvitationContent {
        InvitationContent {
            recipient_name: "أمينة".into(),
            school: school(),
            role: "teacher".into(),
            link: "https://manbitna.com/i/AbCdEf".into(),
            expires_in_days: 7,
            lang: "ar".into(),
            digits: "latn".into(),
        }
    }

    #[test]
    fn invitation_is_arabic_rtl_with_the_schools_identity() {
        let email = render_invitation("amina@example.test", &content(), Some("k".into())).unwrap();
        assert_eq!(email.to, "amina@example.test");
        assert_eq!(email.subject, "دعوة للانضمام إلى مدرسة السدر");
        assert!(email.html.contains(r#"<html lang="ar" dir="rtl">"#));
        assert!(email.html.contains("مدرسة السدر"));
        assert!(email.html.contains("Sidr School"));
        assert!(email.html.contains(design::palette("sidr").unwrap().light.main), "the school's main colour");
        assert!(email.html.contains(">م</div>"), "coloured initial when there is no logo");
        assert!(email.html.contains("المعلّم"), "role from Fluent");
        assert!(email.html.contains("قبول الدعوة"));
        assert!(email.html.contains(r#"href="https://manbitna.com/i/AbCdEf""#));
        assert!(email.html.contains(r#"<bdi dir="ltr">office@sidr.example</bdi>"#), "isolated email");
        assert!(email.html.contains("بدعم من منبتنا"), "the small endorsement");
        assert!(email.html.contains("تنتهي صلاحية الدعوة بعد 7 أيام"));
        assert!(email.text.contains("https://manbitna.com/i/AbCdEf"));
        assert!(email.text.contains("office@sidr.example"));
        assert_eq!(email.idempotency_key.as_deref(), Some("k"));
        assert!(!email.html.contains("<script") && !email.html.contains("<svg"));
        assert!(!email.html.contains("stylesheet"), "inline styles only");
    }

    #[test]
    fn invitation_uses_the_logo_and_the_schools_digits() {
        let mut c = content();
        c.school.logo_url = Some("https://manbitna.com/logos/sidr.png".into());
        c.school.contact_phone = None;
        c.school.contact_email = None;
        c.school.contact_address = None;
        c.digits = "arab".into();
        let email = render_invitation("a@example.test", &c, None).unwrap();
        assert!(email.html.contains(r#"<img src="https://manbitna.com/logos/sidr.png""#));
        assert!(!email.html.contains(">م</div>"));
        assert!(email.html.contains("٧"), "Arabic-Indic digits: {}", email.text);
        assert!(!email.html.contains("هاتف المدرسة"), "no contact block without contacts");
    }

    #[test]
    fn invitation_follows_the_schools_language() {
        let mut c = content();
        c.lang = "fr".into();
        let email = render_invitation("a@example.test", &c, None).unwrap();
        assert!(email.html.contains(r#"<html lang="fr" dir="ltr">"#));
        assert!(email.subject.contains("مدرسة السدر"));
        assert!(!email.subject.contains("دعوة"), "French catalog: {}", email.subject);
    }

    #[test]
    fn hostile_names_are_escaped() {
        let mut c = content();
        c.recipient_name = "<script>alert(1)</script>".into();
        c.school.name_ar = "\"><img src=x onerror=alert(1)>".into();
        let email = render_invitation("a@example.test", &c, None).unwrap();
        assert!(!email.html.contains("<script>alert"));
        assert!(!email.html.contains("<img src=x"));
    }

    #[test]
    fn sign_in_code_email_is_manbitnas_own_in_ink() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let email = render_sign_in_code("a@example.test", "482913", 10, tr).unwrap();
        assert_eq!(email.subject, "رمز الدخول إلى منبتنا");
        assert!(email.html.contains(r#"<html lang="ar" dir="rtl">"#));
        assert!(email.html.contains(r#"<bdi dir="ltr""#) && email.html.contains("482913"));
        assert!(email.html.contains("#121417"), "ink");
        assert!(!email.html.contains("#1D5C4A"), "no school colour");
        assert!(email.text.contains("رمز الدخول الخاص بك هو 482913"));
        assert!(email.text.contains("10 دقائق"));
        assert!(email.idempotency_key.is_none(), "a code email is never retried blindly");
    }

    // --- adapters ---

    /// A recorded call: url, headers, body.
    type Seen = (String, Vec<(String, String)>, String);

    struct FakeHttp {
        status: u16,
        retry_after: Option<u32>,
        seen: Mutex<Vec<Seen>>,
        fail: bool,
    }

    impl HttpClient for FakeHttp {
        fn post_json<'a>(
            &'a self,
            url: &'a str,
            headers: &'a [(&'a str, String)],
            body: String,
        ) -> BoxFuture<'a, Result<HttpReply, String>> {
            Box::pin(async move {
                self.seen.lock().unwrap().push((
                    url.to_string(),
                    headers.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
                    body,
                ));
                if self.fail {
                    return Err("connection reset".into());
                }
                Ok(HttpReply {
                    status: self.status,
                    body: "{}".into(),
                    retry_after_secs: self.retry_after,
                })
            })
        }
    }

    fn fake(status: u16) -> Arc<FakeHttp> {
        Arc::new(FakeHttp {
            status,
            retry_after: None,
            seen: Mutex::default(),
            fail: false,
        })
    }

    fn email() -> Email {
        Email {
            to: "a@example.test".into(),
            subject: "s".into(),
            html: "<p>h</p>".into(),
            text: "t".into(),
            idempotency_key: Some("inv-1".into()),
        }
    }

    #[tokio::test]
    async fn resend_posts_json_with_key_and_idempotency_header() {
        let http = fake(200);
        let mailer = ResendMailer::new(http.clone(), "re_test_key", DEFAULT_FROM);
        mailer.send(&email()).await.unwrap();
        let seen = http.seen.lock().unwrap();
        let (url, headers, body) = &seen[0];
        assert_eq!(url, "https://api.resend.com/emails");
        assert!(headers.contains(&("Authorization".into(), "Bearer re_test_key".into())));
        assert!(headers.contains(&("Idempotency-Key".into(), "inv-1".into())));
        let json: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(json["from"], DEFAULT_FROM);
        assert_eq!(json["to"][0], "a@example.test");
        assert_eq!(json["html"], "<p>h</p>");
        assert!(!format!("{mailer:?}").contains("re_test_key"), "the key is never printed");
    }

    #[tokio::test]
    async fn resend_errors_are_classified() {
        for (status, transient) in [(429, true), (500, true), (503, true), (409, true), (400, false), (401, false), (422, false)] {
            let mailer = ResendMailer::new(fake(status), "k", DEFAULT_FROM);
            let err = mailer.send(&email()).await.unwrap_err();
            assert_eq!(matches!(err, MailError::Transient { .. }), transient, "{status}");
        }
        let http = Arc::new(FakeHttp {
            status: 429,
            retry_after: Some(30),
            seen: Mutex::default(),
            fail: false,
        });
        let err = ResendMailer::new(http, "k", DEFAULT_FROM).send(&email()).await.unwrap_err();
        assert!(matches!(err, MailError::Transient { retry_after_secs: Some(30), .. }));
        let down = Arc::new(FakeHttp { status: 0, retry_after: None, seen: Mutex::default(), fail: true });
        let err = ResendMailer::new(down, "k", DEFAULT_FROM).send(&email()).await.unwrap_err();
        assert!(matches!(err, MailError::Transient { .. }), "network failure is retryable");
    }

    static PRINTED: AtomicU32 = AtomicU32::new(0);

    #[tokio::test]
    async fn dev_mailer_prints_and_keeps_the_message() {
        let mailer = DevMailer::new(|line| {
            assert!(line.contains("a@example.test") && line.contains("| t"));
            PRINTED.fetch_add(1, Ordering::SeqCst);
        });
        mailer.send(&email()).await.unwrap();
        assert_eq!(PRINTED.load(Ordering::SeqCst), 1);
        assert_eq!(mailer.outbox(), vec![email()]);
    }

    // --- quota and queue ---

    #[test]
    fn quota_keeps_room_for_sign_in_codes() {
        let q = Quota::default();
        assert!(q.admits_invitation(0));
        assert!(q.admits_invitation(79));
        assert!(!q.admits_invitation(80));
        assert!(!q.admits_invitation(200));
        let tiny = Quota { daily_limit: 10, reserved_for_codes: 20 };
        assert!(!tiny.admits_invitation(0), "a reserve larger than the limit admits nothing");
    }

    #[test]
    fn quota_day_rolls_over_at_utc_midnight() {
        let noon = 20_000 * DAY_MS + 12 * 3_600_000;
        assert_eq!(quota_day(noon), 20_000);
        assert_eq!(next_quota_day_ms(noon), 20_001 * DAY_MS);
        assert_eq!(next_quota_day_ms(20_001 * DAY_MS), 20_002 * DAY_MS);
    }

    #[test]
    fn consumer_decisions() {
        let q = Quota::default();
        let now = 20_000 * DAY_MS + 3_600_000;
        assert_eq!(decide(now, now, 0, &q), Decision::Send);
        assert_eq!(decide(now, now - 5, 79, &q), Decision::Send);
        // Quota used: hold until the next UTC midnight, in 12-hour steps at most.
        match decide(now, now, 80, &q) {
            Decision::Hold { retry_in_secs, until_ms } => {
                assert_eq!(until_ms, 20_001 * DAY_MS);
                assert_eq!(retry_in_secs, MAX_QUEUE_DELAY_SECS, "23 hours to midnight, capped at 12");
            }
            other => panic!("{other:?}"),
        }
        // Not yet due: wait, never more than 12 hours at a time.
        assert_eq!(decide(now, now + 30_000, 0, &q), Decision::Wait { retry_in_secs: 30 });
        assert_eq!(
            decide(now, now + 20 * 3_600_000, 0, &q),
            Decision::Wait { retry_in_secs: MAX_QUEUE_DELAY_SECS }
        );
        // A due message is checked against the quota again, even if it was held for it.
        assert_eq!(decide(20_001 * DAY_MS, 20_001 * DAY_MS, 0, &q), Decision::Send);
    }

    struct FakeQueue(Mutex<Vec<(QueuedInvitation, u32)>>);

    impl EmailQueue for FakeQueue {
        fn enqueue<'a>(&'a self, m: &'a QueuedInvitation, delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
            Box::pin(async move {
                self.0.lock().unwrap().push((m.clone(), delay));
                Ok(())
            })
        }
    }

    fn queued() -> QueuedInvitation {
        QueuedInvitation {
            school_id: Uuid::from_u128(1),
            invitation_id: Uuid::from_u128(2),
            to: "a@example.test".into(),
            content: content(),
            not_before_ms: 0,
        }
    }

    #[tokio::test]
    async fn sender_queues_now_within_quota_and_holds_beyond_it() {
        let queue = Arc::new(FakeQueue(Mutex::default()));
        let sender = InvitationSender::new(queue.clone(), Quota::default());
        let now = 20_000 * DAY_MS + 22 * 3_600_000;

        assert_eq!(sender.submit(queued(), 3, now).await.unwrap(), Submitted::Sending);
        assert_eq!(sender.submit(queued(), 80, now).await.unwrap(), Submitted::Held { until_ms: 20_001 * DAY_MS });

        let sent = queue.0.lock().unwrap();
        assert_eq!(sent[0].1, 0);
        assert_eq!(sent[0].0.not_before_ms, now);
        assert_eq!(sent[1].1, 2 * 3600, "delayed to the next quota day");
        assert_eq!(sent[1].0.not_before_ms, 20_001 * DAY_MS);
    }

    #[test]
    fn queue_message_round_trips_as_json() {
        let m = queued();
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<QueuedInvitation>(&json).unwrap(), m);
    }
}
