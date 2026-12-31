//! HTTP plumbing shared by every route (feature 001 T028): the database handle, the per-request
//! nonce, security headers, the same-origin check and RFC 9457 problem details.
//!
//! - [`Db`] is what handlers receive as `Extension<Db>`. It hands out one connection for one
//!   transaction ([`Db::lease`]); how the connection comes about is the platform's business. The
//!   devserver wraps a `deadpool_postgres` pool, the Worker opens a Hyperdrive client per request
//!   ([`Db::single`]), and neither leaks into this crate (research R1, R2).
//! - [`secure`] is the outermost layer of [`crate::router`]. It gives each request an id and a
//!   cryptographic nonce, refuses cross-origin unsafe requests, and sets the security headers
//!   (`contracts/web-routes.md`, "Conventions").
//! - [`Problem`] is an RFC 9457 `application/problem+json` body whose `title` comes from Fluent, or
//!   an Arabic error page for the web surface.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use arabic::DigitSystem;
use askama::Template;
use axum::extract::{Request, State};
use axum::http::header::{self, HeaderName, HeaderValue};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use db::tokio_postgres::Client;
use i18n::{Args, Lang, Translator};
use uuid::Uuid;

use crate::Config;
use crate::browser_telemetry::{BrowserPage, BrowserRequest, BrowserTelemetry};
use crate::layout::Layout;

/// A boxed, sendable future (no `futures` dependency).
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

// ---------------------------------------------------------------------------------------------
// Db

/// Where connections come from. Implemented by the devserver (a pool) and the Worker (one client).
pub trait Source: Send + Sync + 'static {
    /// One connection, held until the [`Lease`] is dropped.
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>>;
}

/// A connection checked out for one transaction. Dereferences to the `tokio_postgres::Client`
/// that `db::context::begin_request` and `begin_job` need exclusive access to.
pub struct Lease {
    holder: Box<dyn Holder>,
}

/// What a [`Lease`] owns. Implemented by the source; the connection goes back (or is dropped)
/// when the holder is.
pub trait Holder: Send {
    fn get(&self) -> &Client;
    fn get_mut(&mut self) -> &mut Client;
}

impl Lease {
    pub fn new(holder: impl Holder + 'static) -> Lease {
        Lease {
            holder: Box::new(holder),
        }
    }
}

impl std::ops::Deref for Lease {
    type Target = Client;
    fn deref(&self) -> &Client {
        self.holder.get()
    }
}

impl std::ops::DerefMut for Lease {
    fn deref_mut(&mut self) -> &mut Client {
        self.holder.get_mut()
    }
}

/// The database handle handlers receive as `Extension<Db>`. Cheap to clone.
#[derive(Clone)]
pub struct Db(Arc<dyn Source>);

impl Db {
    pub fn new(source: impl Source) -> Db {
        Db(Arc::new(source))
    }

    /// A per-request handle that owns one client, opened on first use by `open` (the Worker's
    /// Hyperdrive connection). Pages that need no database never open it. One lease at a time; the
    /// client returns to the handle when the lease is dropped, so a handler may run several
    /// transactions one after another. If `open` fails the error is returned to every caller.
    pub fn single<F>(open: F) -> Db
    where
        F: FnOnce() -> BoxFuture<'static, db::Result<Client>> + Send + 'static,
    {
        Db::new(Single {
            state: Arc::new(Mutex::new(SingleState::Unopened(Some(Box::new(open))))),
        })
    }

    /// Checks out the connection for one transaction.
    pub async fn lease(&self) -> db::Result<Lease> {
        self.0.lease().await
    }
}

type Opener = Box<dyn FnOnce() -> BoxFuture<'static, db::Result<Client>> + Send>;

enum SingleState {
    Unopened(Option<Opener>),
    Idle(Client),
    Leased,
    Failed,
}

struct Single {
    state: Arc<Mutex<SingleState>>,
}

struct SingleHolder {
    client: Option<Client>,
    state: Arc<Mutex<SingleState>>,
}

impl Holder for SingleHolder {
    fn get(&self) -> &Client {
        self.client.as_ref().expect("client present until drop")
    }
    fn get_mut(&mut self) -> &mut Client {
        self.client.as_mut().expect("client present until drop")
    }
}

impl Drop for SingleHolder {
    fn drop(&mut self) {
        if let (Some(client), Ok(mut state)) = (self.client.take(), self.state.lock()) {
            *state = if client.is_closed() {
                SingleState::Failed
            } else {
                SingleState::Idle(client)
            };
        }
    }
}

impl Source for Single {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move {
            let taken = {
                let mut state = self.state.lock().map_err(|_| poisoned())?;
                match std::mem::replace(&mut *state, SingleState::Leased) {
                    SingleState::Idle(client) => Ok(client),
                    SingleState::Unopened(Some(open)) => Err(Some(open)),
                    SingleState::Unopened(None) | SingleState::Failed => {
                        *state = SingleState::Failed;
                        return Err(db::Error::Data("the database connection is closed".into()));
                    }
                    SingleState::Leased => {
                        return Err(db::Error::Data(
                            "the request's connection is already in use".into(),
                        ));
                    }
                }
            };
            let client = match taken {
                Ok(client) => client,
                Err(open) => {
                    let open = open.expect("opener present");
                    match open().await {
                        Ok(client) => client,
                        Err(e) => {
                            if let Ok(mut state) = self.state.lock() {
                                *state = SingleState::Failed;
                            }
                            return Err(e);
                        }
                    }
                }
            };
            Ok(Lease::new(SingleHolder {
                client: Some(client),
                state: self.state.clone(),
            }))
        })
    }
}

fn poisoned() -> db::Error {
    db::Error::Data("connection state poisoned".into())
}

// ---------------------------------------------------------------------------------------------
// Randomness, ids, nonce

/// `N` bytes from the platform's secure random generator.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("the platform's secure random generator is unavailable");
    bytes
}

/// A fresh CSP nonce: 16 random bytes, base64url.
pub fn fresh_nonce() -> String {
    URL_SAFE_NO_PAD.encode(random_bytes::<16>())
}

/// A UUIDv7 for `unix_ms` with random low bits (RFC 9562), used for request ids.
pub fn uuid_v7(unix_ms: u64) -> Uuid {
    let mut bytes = random_bytes::<16>();
    bytes[..6].copy_from_slice(&unix_ms.to_be_bytes()[2..]);
    bytes[6] = 0x70 | (bytes[6] & 0x0F);
    bytes[8] = 0x80 | (bytes[8] & 0x3F);
    Uuid::from_bytes(bytes)
}

/// The request's identity: shown as `X-Request-Id` and passed to `db::begin_request` to correlate
/// audit events.
#[derive(Clone, Copy, Debug)]
pub struct RequestId(pub Uuid);

thread_local! {
    static CURRENT_NONCE: RefCell<Option<String>> = const { RefCell::new(None) };
    static CURRENT_BROWSER: RefCell<Option<BrowserRequest>> = const { RefCell::new(None) };
}

/// Runs a future with a nonce visible to [`request_nonce`] on every poll. Handlers render their
/// page synchronously inside a poll, so a page always gets the nonce of its own request, even
/// when one thread interleaves several requests.
struct WithNonce<F> {
    nonce: String,
    browser: Option<BrowserRequest>,
    inner: Pin<Box<F>>,
}

impl<F: Future> Future for WithNonce<F> {
    type Output = F::Output;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let this = &mut *self;
        let previous = CURRENT_NONCE.with(|c| c.replace(Some(this.nonce.clone())));
        let browser = CURRENT_BROWSER.with(|c| c.replace(this.browser.clone()));
        let out = this.inner.as_mut().poll(cx);
        CURRENT_BROWSER.with(|c| c.replace(browser));
        CURRENT_NONCE.with(|c| *c.borrow_mut() = previous);
        out
    }
}

/// The nonce of the request being handled: the same value [`secure`] puts in the
/// `Content-Security-Policy` header, so the layout's `<style>` and speculation-rules `<script>`
/// carry it. This is [`Config::default`]'s `nonce`. Outside a request (a unit test calling a
/// handler directly) it returns a fresh value.
pub fn request_nonce() -> String {
    CURRENT_NONCE
        .with(|c| c.borrow().clone())
        .unwrap_or_else(fresh_nonce)
}

/// The browser reporter configuration is visible only while rendering this request.
pub fn browser_page() -> Option<BrowserPage> {
    CURRENT_BROWSER.with(|c| c.borrow().as_ref().map(BrowserRequest::page))
}

// ---------------------------------------------------------------------------------------------
// Languages

/// The language a request asks for: the first supported tag of `Accept-Language` by weight, else
/// Arabic (research R9).
pub fn accept_language(header: Option<&str>) -> Lang {
    let mut best: Option<(f32, Lang)> = None;
    for part in header.unwrap_or_default().split(',') {
        let mut pieces = part.trim().split(';');
        let tag = pieces
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let primary = tag.split('-').next().unwrap_or_default();
        let weight = pieces
            .find_map(|p| p.trim().strip_prefix("q="))
            .and_then(|q| q.trim().parse::<f32>().ok())
            .unwrap_or(1.0);
        if let Some(lang) = Lang::parse(primary)
            && weight > 0.0
            && best.is_none_or(|(w, _)| weight > w)
        {
            best = Some((weight, lang));
        }
    }
    best.map_or(Lang::DEFAULT, |(_, lang)| lang)
}

/// The translator for a request with no signed-in person: the `Accept-Language` language and
/// Western digits.
pub fn translator_for(headers: &axum::http::HeaderMap) -> Translator {
    let lang = accept_language(
        headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok()),
    );
    Translator::new(lang, DigitSystem::Latn)
}

// ---------------------------------------------------------------------------------------------
// Problem details

/// Where an error is shown: a person's browser, or the Android app and other API clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Web,
    Api,
}

impl Surface {
    pub fn of_path(path: &str) -> Surface {
        if path == "/api"
            || path.starts_with("/api/")
            || path == "/mcp"
            || path.starts_with("/mcp/")
        {
            Surface::Api
        } else {
            Surface::Web
        }
    }

    /// The register island still uses cookie authentication and web CSRF checks. Only the
    /// representation of its errors differs from the HTML form routes.
    pub(crate) fn for_problem(path: &str, headers: &axum::http::HeaderMap) -> Surface {
        let role_path = if let Some(legacy) = path.strip_prefix("/s/") {
            legacy.split_once('/').map(|(_, role_path)| role_path)
        } else {
            path.strip_prefix('/')
                .filter(|_| crate::school_host::is_role_path(path))
        };
        if let Some(path) = role_path {
            let mut segments = path.split('/');
            if segments.nth(1) == Some("sessions") && segments.nth(1) == Some("register") {
                let action = segments.next();
                if segments.next().is_none()
                    && (action == Some("sync")
                        || (action == Some("corrections") && is_json_request(headers)))
                {
                    return Surface::Api;
                }
            }
        }
        Self::of_path(path)
    }
}

pub(crate) fn is_json_request(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("application/json"))
}

/// The stable machine codes (`contracts/openapi.yaml`, schema `Problem`, plus the generic ones).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemCode {
    CodeInvalid,
    CodeExpired,
    CodeLocked,
    RateLimited,
    InvitationUnavailable,
    /// 053: schools no longer grant support access.
    SupportGrantsRemoved,
    Unauthenticated,
    Forbidden,
    MembershipEnded,
    SchoolSuspended,
    ValidationFailed,
    LastManager,
    FileTooLarge,
    NotFound,
    Internal,
    RequestTimeout,
    DatabaseUnavailable,
    ProfilePhotoUnavailable,
    // Feature 003 (contracts/openapi.yaml, schema `Problem`).
    EffectiveDateInPast,
    SlotClash,
    TeacherNotAssigned,
    OutsideTeachingDays,
    StaleRevision,
    TimetableStale,
    CapacityExceeded,
    GroupInUse,
    SessionNotEditable,
    SessionHasMarks,
    TermHasTaughtSessions,
    TeacherInactive,
    DraftExists,
    NotADraft,
    TimetableStarted,
    TimetableOverlap,
    EnrolmentOverlap,
    PublicationBlocked,
    // Feature 004 (contracts/openapi.yaml, schema `Problem`). `rate_limited` and 003's `session_has_marks`
    // are the ones above.
    BatchIdReused,
    ScanIdReused,
    SessionCancelled,
    SessionInFuture,
    NoRegisterForSession,
    RegisterSubmitted,
    RegisterNotSubmitted,
    RosterIncomplete,
    CorrectionWindowClosed,
    CoverAccessEnded,
    MarkChanged,
    AbsenceOverlaps,
    AbsenceStatusInvalid,
    LateReasonRequired,
    ReasonRequired,
    CoverConflict,
    SubstituteUnavailable,
    OverrideReasonRequired,
    GuardianLinkEnded,
    OutcomeAlreadyRecorded,
    InboxRevisionConflict,
    InboxAudienceChanged,
    InboxKeyReused,
    InboxAcknowledgementUnavailable,
    /// 005 FR-030 (2026-12-20): a selected pupil reaches no guardian and the sender did not confirm.
    InboxPupilsUnconfirmed,
    /// 005 FR-037: the audience of the notice resolves to nobody.
    InboxNoRecipients,
    // Feature 006 (contracts/openapi.yaml). `reason_required`, `validation_failed`, `forbidden` and
    // `not_found` are the ones above.
    AmountInvalid,
    AllocationExceedsPayment,
    AllocationExceedsOutstanding,
    AllocationWrongPayer,
    RefundExceedsCredit,
    AlreadyReversed,
    AboveApprovalLimit,
    AdjustmentBelowPaid,
    InstalmentsMismatch,
    PreviewChanged,
    NoPayer,
    // 038 guardian presence request (contracts/openapi.yaml `Problem.code`).
    PresenceNotHandler,
    PresenceUrgentOpen,
    PresenceClosed,
    PresenceNoRecipient,
    PresenceReasonRequired,
    PresenceSlotsInvalid,
    PresenceAnswerKindInvalid,
    SessionCancelForbidden,
    /// 066: refusals of a timetable change.
    LessonChanged,
    PlaceTaken,
    LessonStarted,
    RegisterMarked,
    AlreadyUndone,
    SessionCancelCallForbidden,
    SessionAlreadyCancelled,
    SessionStarted,
    SessionChanged,
    SessionCancelReasonRequired,
    // 059 announced absence (contracts/openapi.yaml).
    PupilAbsenceOverlap,
    PupilAbsenceStale,
    PupilAbsencePast,
    PupilAbsenceTooLong,
    PupilAbsenceTooFar,
}

impl ProblemCode {
    /// The codes feature 003 adds: stable machine codes with a Fluent title each.
    pub const FEATURE_003: [ProblemCode; 18] = [
        ProblemCode::EffectiveDateInPast,
        ProblemCode::SlotClash,
        ProblemCode::TeacherNotAssigned,
        ProblemCode::OutsideTeachingDays,
        ProblemCode::StaleRevision,
        ProblemCode::TimetableStale,
        ProblemCode::CapacityExceeded,
        ProblemCode::GroupInUse,
        ProblemCode::SessionNotEditable,
        ProblemCode::SessionHasMarks,
        ProblemCode::TermHasTaughtSessions,
        ProblemCode::TeacherInactive,
        ProblemCode::DraftExists,
        ProblemCode::NotADraft,
        ProblemCode::TimetableStarted,
        ProblemCode::TimetableOverlap,
        ProblemCode::EnrolmentOverlap,
        ProblemCode::PublicationBlocked,
    ];

    /// The codes feature 004 adds: stable machine codes with a Fluent title each. `rate_limited` (the reminder
    /// limit) and `session_has_marks` (a cancel refused by the register) are the generic and 003's.
    pub const FEATURE_004: [ProblemCode; 20] = [
        ProblemCode::BatchIdReused,
        ProblemCode::ScanIdReused,
        ProblemCode::SessionCancelled,
        ProblemCode::SessionInFuture,
        ProblemCode::NoRegisterForSession,
        ProblemCode::RegisterSubmitted,
        ProblemCode::RegisterNotSubmitted,
        ProblemCode::RosterIncomplete,
        ProblemCode::CorrectionWindowClosed,
        ProblemCode::CoverAccessEnded,
        ProblemCode::MarkChanged,
        ProblemCode::AbsenceOverlaps,
        ProblemCode::AbsenceStatusInvalid,
        ProblemCode::LateReasonRequired,
        ProblemCode::ReasonRequired,
        ProblemCode::CoverConflict,
        ProblemCode::SubstituteUnavailable,
        ProblemCode::OverrideReasonRequired,
        ProblemCode::GuardianLinkEnded,
        ProblemCode::OutcomeAlreadyRecorded,
    ];

    /// The codes feature 006 adds (the tuition ledger's refusals).
    pub const FEATURE_006: [ProblemCode; 11] = [
        ProblemCode::AmountInvalid,
        ProblemCode::AllocationExceedsPayment,
        ProblemCode::AllocationExceedsOutstanding,
        ProblemCode::AllocationWrongPayer,
        ProblemCode::RefundExceedsCredit,
        ProblemCode::AlreadyReversed,
        ProblemCode::AboveApprovalLimit,
        ProblemCode::AdjustmentBelowPaid,
        ProblemCode::InstalmentsMismatch,
        ProblemCode::PreviewChanged,
        ProblemCode::NoPayer,
    ];

    /// The codes feature 038 adds (guardian presence requests).
    pub const FEATURE_038: [ProblemCode; 13] = [
        ProblemCode::PresenceNotHandler,
        ProblemCode::PresenceUrgentOpen,
        ProblemCode::PresenceClosed,
        ProblemCode::PresenceNoRecipient,
        ProblemCode::PresenceReasonRequired,
        ProblemCode::PresenceSlotsInvalid,
        ProblemCode::PresenceAnswerKindInvalid,
        ProblemCode::SessionCancelForbidden,
        ProblemCode::SessionCancelCallForbidden,
        ProblemCode::SessionAlreadyCancelled,
        ProblemCode::SessionStarted,
        ProblemCode::SessionChanged,
        ProblemCode::SessionCancelReasonRequired,
    ];

    /// 066: refusals of a timetable change.
    pub const FEATURE_066: [ProblemCode; 5] = [
        ProblemCode::LessonChanged,
        ProblemCode::PlaceTaken,
        ProblemCode::LessonStarted,
        ProblemCode::RegisterMarked,
        ProblemCode::AlreadyUndone,
    ];

    /// The ledger refusal of a `db::tuition` problem code, if it is one of 006's.
    pub fn of_tuition(code: &str) -> Option<ProblemCode> {
        ProblemCode::FEATURE_006
            .into_iter()
            .find(|c| c.as_str() == code)
    }

    /// The `code` of the JSON body.
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemCode::CodeInvalid => "code_invalid",
            ProblemCode::CodeExpired => "code_expired",
            ProblemCode::CodeLocked => "code_locked",
            ProblemCode::RateLimited => "rate_limited",
            ProblemCode::InvitationUnavailable => "invitation_unavailable",
            ProblemCode::SupportGrantsRemoved => "support_grants_removed",
            ProblemCode::Unauthenticated => "unauthenticated",
            ProblemCode::Forbidden => "forbidden",
            ProblemCode::MembershipEnded => "membership_ended",
            ProblemCode::SchoolSuspended => "school_suspended",
            ProblemCode::ValidationFailed => "validation_failed",
            ProblemCode::LastManager => "last_manager",
            ProblemCode::FileTooLarge => "file_too_large",
            ProblemCode::NotFound => "not_found",
            ProblemCode::Internal => "internal_error",
            ProblemCode::RequestTimeout => "request_timeout",
            ProblemCode::DatabaseUnavailable => "database_unavailable",
            ProblemCode::ProfilePhotoUnavailable => "profile_photo_unavailable",
            ProblemCode::EffectiveDateInPast => "effective_date_in_past",
            ProblemCode::SlotClash => "slot_clash",
            ProblemCode::TeacherNotAssigned => "teacher_not_assigned",
            ProblemCode::OutsideTeachingDays => "outside_teaching_days",
            ProblemCode::StaleRevision => "stale_revision",
            ProblemCode::TimetableStale => "timetable_stale",
            ProblemCode::CapacityExceeded => "capacity_exceeded",
            ProblemCode::GroupInUse => "group_in_use",
            ProblemCode::SessionNotEditable => "session_not_editable",
            ProblemCode::SessionHasMarks => "session_has_marks",
            ProblemCode::TermHasTaughtSessions => "term_has_taught_sessions",
            ProblemCode::TeacherInactive => "teacher_inactive",
            ProblemCode::DraftExists => "draft_exists",
            ProblemCode::NotADraft => "not_a_draft",
            ProblemCode::TimetableStarted => "timetable_started",
            ProblemCode::TimetableOverlap => "timetable_overlap",
            ProblemCode::EnrolmentOverlap => "enrolment_overlap",
            ProblemCode::PublicationBlocked => "publication_blocked",
            ProblemCode::BatchIdReused => "batch_id_reused",
            ProblemCode::ScanIdReused => "scan_id_reused",
            ProblemCode::SessionCancelled => "session_cancelled",
            ProblemCode::SessionInFuture => "session_in_future",
            ProblemCode::NoRegisterForSession => "no_register_for_session",
            ProblemCode::RegisterSubmitted => "register_submitted",
            ProblemCode::RegisterNotSubmitted => "register_not_submitted",
            ProblemCode::RosterIncomplete => "roster_incomplete",
            ProblemCode::CorrectionWindowClosed => "correction_window_closed",
            ProblemCode::CoverAccessEnded => "cover_access_ended",
            ProblemCode::MarkChanged => "mark_changed",
            ProblemCode::AbsenceOverlaps => "absence_overlaps",
            ProblemCode::AbsenceStatusInvalid => "absence_status_invalid",
            ProblemCode::LateReasonRequired => "late_reason_required",
            ProblemCode::ReasonRequired => "reason_required",
            ProblemCode::CoverConflict => "cover_conflict",
            ProblemCode::SubstituteUnavailable => "substitute_unavailable",
            ProblemCode::OverrideReasonRequired => "override_reason_required",
            ProblemCode::GuardianLinkEnded => "guardian_link_ended",
            ProblemCode::OutcomeAlreadyRecorded => "outcome_already_recorded",
            ProblemCode::InboxRevisionConflict => "revision_conflict",
            ProblemCode::InboxAudienceChanged => "audience_changed",
            ProblemCode::InboxKeyReused => "idempotency_key_reused",
            ProblemCode::InboxAcknowledgementUnavailable => "acknowledgement_unavailable",
            ProblemCode::InboxPupilsUnconfirmed => "pupils_unconfirmed",
            ProblemCode::InboxNoRecipients => "no_recipients",
            ProblemCode::AmountInvalid => "amount_invalid",
            ProblemCode::AllocationExceedsPayment => "allocation_exceeds_payment",
            ProblemCode::AllocationExceedsOutstanding => "allocation_exceeds_outstanding",
            ProblemCode::AllocationWrongPayer => "allocation_wrong_payer",
            ProblemCode::RefundExceedsCredit => "refund_exceeds_credit",
            ProblemCode::AlreadyReversed => "already_reversed",
            ProblemCode::AboveApprovalLimit => "above_approval_limit",
            ProblemCode::AdjustmentBelowPaid => "adjustment_below_paid",
            ProblemCode::InstalmentsMismatch => "instalments_mismatch",
            ProblemCode::PreviewChanged => "preview_changed",
            ProblemCode::NoPayer => "no_payer",
            ProblemCode::PresenceNotHandler => "presence_not_handler",
            ProblemCode::PresenceUrgentOpen => "presence_urgent_open",
            ProblemCode::PresenceClosed => "presence_closed",
            ProblemCode::PresenceNoRecipient => "presence_no_recipient",
            ProblemCode::PresenceReasonRequired => "presence_reason_required",
            ProblemCode::PresenceSlotsInvalid => "presence_slots_invalid",
            ProblemCode::PresenceAnswerKindInvalid => "presence_answer_kind_invalid",
            ProblemCode::SessionCancelForbidden => "session_cancel_forbidden",
            ProblemCode::LessonChanged => "lesson_changed",
            ProblemCode::PlaceTaken => "place_taken",
            ProblemCode::LessonStarted => "lesson_started",
            ProblemCode::RegisterMarked => "register_marked",
            ProblemCode::AlreadyUndone => "already_undone",
            ProblemCode::SessionCancelCallForbidden => "session_cancel_call_forbidden",
            ProblemCode::SessionAlreadyCancelled => "session_already_cancelled",
            ProblemCode::SessionStarted => "session_started",
            ProblemCode::SessionChanged => "session_changed",
            ProblemCode::SessionCancelReasonRequired => "session_cancel_reason_required",
            ProblemCode::PupilAbsenceOverlap => "absence_overlap",
            ProblemCode::PupilAbsenceStale => "stale_version",
            ProblemCode::PupilAbsencePast => "absence_past",
            ProblemCode::PupilAbsenceTooLong => "absence_too_long",
            ProblemCode::PupilAbsenceTooFar => "absence_too_far",
        }
    }

    pub fn status(self) -> StatusCode {
        match self {
            ProblemCode::PupilAbsenceOverlap | ProblemCode::PupilAbsenceStale => StatusCode::CONFLICT,
            ProblemCode::PupilAbsencePast | ProblemCode::PupilAbsenceTooLong | ProblemCode::PupilAbsenceTooFar => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::CodeInvalid => StatusCode::BAD_REQUEST,
            ProblemCode::CodeExpired
            | ProblemCode::CodeLocked
            | ProblemCode::InvitationUnavailable
            | ProblemCode::SupportGrantsRemoved => StatusCode::GONE,
            ProblemCode::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            ProblemCode::Unauthenticated => StatusCode::UNAUTHORIZED,
            ProblemCode::Forbidden
            | ProblemCode::MembershipEnded
            | ProblemCode::SchoolSuspended => StatusCode::FORBIDDEN,
            ProblemCode::ValidationFailed => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::LastManager => StatusCode::CONFLICT,
            ProblemCode::FileTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ProblemCode::NotFound => StatusCode::NOT_FOUND,
            ProblemCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            ProblemCode::RequestTimeout => StatusCode::GATEWAY_TIMEOUT,
            ProblemCode::DatabaseUnavailable | ProblemCode::ProfilePhotoUnavailable => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            ProblemCode::EffectiveDateInPast => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::SlotClash => StatusCode::CONFLICT,
            ProblemCode::TeacherNotAssigned => StatusCode::CONFLICT,
            ProblemCode::OutsideTeachingDays => StatusCode::CONFLICT,
            ProblemCode::StaleRevision => StatusCode::CONFLICT,
            ProblemCode::TimetableStale => StatusCode::CONFLICT,
            ProblemCode::CapacityExceeded => StatusCode::CONFLICT,
            ProblemCode::GroupInUse => StatusCode::CONFLICT,
            ProblemCode::SessionNotEditable => StatusCode::CONFLICT,
            ProblemCode::SessionHasMarks => StatusCode::CONFLICT,
            ProblemCode::TermHasTaughtSessions => StatusCode::CONFLICT,
            ProblemCode::TeacherInactive => StatusCode::CONFLICT,
            ProblemCode::DraftExists => StatusCode::CONFLICT,
            ProblemCode::NotADraft => StatusCode::CONFLICT,
            ProblemCode::TimetableStarted => StatusCode::CONFLICT,
            ProblemCode::TimetableOverlap => StatusCode::CONFLICT,
            ProblemCode::EnrolmentOverlap => StatusCode::CONFLICT,
            ProblemCode::PublicationBlocked => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::BatchIdReused => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::ScanIdReused => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::SessionCancelled => StatusCode::CONFLICT,
            ProblemCode::SessionInFuture => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::NoRegisterForSession => StatusCode::NOT_FOUND,
            ProblemCode::RegisterSubmitted => StatusCode::CONFLICT,
            ProblemCode::RegisterNotSubmitted => StatusCode::CONFLICT,
            ProblemCode::RosterIncomplete => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::CorrectionWindowClosed => StatusCode::LOCKED,
            ProblemCode::CoverAccessEnded => StatusCode::FORBIDDEN,
            ProblemCode::MarkChanged => StatusCode::CONFLICT,
            ProblemCode::AbsenceOverlaps => StatusCode::CONFLICT,
            ProblemCode::AbsenceStatusInvalid => StatusCode::CONFLICT,
            ProblemCode::LateReasonRequired => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::ReasonRequired => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::CoverConflict => StatusCode::CONFLICT,
            ProblemCode::SubstituteUnavailable => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::OverrideReasonRequired => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::GuardianLinkEnded => StatusCode::CONFLICT,
            ProblemCode::OutcomeAlreadyRecorded => StatusCode::CONFLICT,
            ProblemCode::InboxRevisionConflict
            | ProblemCode::InboxAudienceChanged
            | ProblemCode::InboxKeyReused
            | ProblemCode::InboxAcknowledgementUnavailable => StatusCode::CONFLICT,
            ProblemCode::InboxPupilsUnconfirmed => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::InboxNoRecipients => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::AmountInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::AllocationExceedsPayment => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::AllocationExceedsOutstanding => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::AllocationWrongPayer => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::RefundExceedsCredit => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::AlreadyReversed => StatusCode::CONFLICT,
            ProblemCode::AboveApprovalLimit => StatusCode::FORBIDDEN,
            ProblemCode::AdjustmentBelowPaid => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::InstalmentsMismatch => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::PreviewChanged => StatusCode::CONFLICT,
            ProblemCode::NoPayer => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::PresenceNotHandler => StatusCode::FORBIDDEN,
            ProblemCode::PresenceUrgentOpen => StatusCode::CONFLICT,
            ProblemCode::PresenceClosed => StatusCode::CONFLICT,
            ProblemCode::PresenceNoRecipient => StatusCode::CONFLICT,
            ProblemCode::PresenceReasonRequired => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::PresenceSlotsInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::PresenceAnswerKindInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            ProblemCode::SessionCancelForbidden => StatusCode::FORBIDDEN,
            ProblemCode::LessonChanged => StatusCode::CONFLICT,
            ProblemCode::PlaceTaken => StatusCode::CONFLICT,
            ProblemCode::LessonStarted => StatusCode::CONFLICT,
            ProblemCode::RegisterMarked => StatusCode::CONFLICT,
            ProblemCode::AlreadyUndone => StatusCode::CONFLICT,
            ProblemCode::SessionCancelCallForbidden => StatusCode::FORBIDDEN,
            ProblemCode::SessionAlreadyCancelled => StatusCode::CONFLICT,
            ProblemCode::SessionStarted => StatusCode::CONFLICT,
            ProblemCode::SessionChanged => StatusCode::CONFLICT,
            ProblemCode::SessionCancelReasonRequired => StatusCode::UNPROCESSABLE_ENTITY,
        }
    }

    /// Fluent message of the title (`locales/*.ftl`, "Problem titles" and "Error pages").
    pub fn title_key(self) -> &'static str {
        match self {
            ProblemCode::CodeInvalid => "problem-code-invalid",
            ProblemCode::CodeExpired => "problem-code-expired",
            ProblemCode::CodeLocked => "problem-code-locked",
            ProblemCode::RateLimited => "problem-rate-limited",
            ProblemCode::InvitationUnavailable => "problem-invitation-unavailable",
            ProblemCode::SupportGrantsRemoved => "problem-support-grants-removed",
            ProblemCode::Unauthenticated => "problem-unauthenticated",
            ProblemCode::Forbidden => "problem-forbidden",
            ProblemCode::MembershipEnded => "problem-membership-ended",
            ProblemCode::SchoolSuspended => "problem-school-suspended",
            ProblemCode::ValidationFailed => "problem-validation-failed",
            ProblemCode::LastManager => "problem-last-manager",
            ProblemCode::FileTooLarge => "problem-file-too-large",
            ProblemCode::NotFound => "not-found-title",
            ProblemCode::Internal => "server-error-title",
            ProblemCode::RequestTimeout => "request-timeout-title",
            ProblemCode::DatabaseUnavailable => "database-unavailable-title",
            ProblemCode::ProfilePhotoUnavailable => "profile-photo-unavailable",
            ProblemCode::EffectiveDateInPast => "problem-effective-date-in-past",
            ProblemCode::SlotClash => "problem-slot-clash",
            ProblemCode::TeacherNotAssigned => "problem-teacher-not-assigned",
            ProblemCode::OutsideTeachingDays => "problem-outside-teaching-days",
            ProblemCode::StaleRevision => "problem-stale-revision",
            ProblemCode::TimetableStale => "problem-timetable-stale",
            ProblemCode::CapacityExceeded => "problem-capacity-exceeded",
            ProblemCode::GroupInUse => "problem-group-in-use",
            ProblemCode::SessionNotEditable => "problem-session-not-editable",
            ProblemCode::SessionHasMarks => "problem-session-has-marks",
            ProblemCode::TermHasTaughtSessions => "problem-term-has-taught-sessions",
            ProblemCode::TeacherInactive => "problem-teacher-inactive",
            ProblemCode::DraftExists => "problem-draft-exists",
            ProblemCode::NotADraft => "problem-not-a-draft",
            ProblemCode::TimetableStarted => "problem-timetable-started",
            ProblemCode::TimetableOverlap => "problem-timetable-overlap",
            ProblemCode::EnrolmentOverlap => "problem-enrolment-overlap",
            ProblemCode::PublicationBlocked => "problem-publication-blocked",
            ProblemCode::BatchIdReused => "problem-batch-id-reused",
            ProblemCode::ScanIdReused => "problem-scan-id-reused",
            ProblemCode::SessionCancelled => "problem-session-cancelled",
            ProblemCode::SessionInFuture => "problem-session-in-future",
            ProblemCode::NoRegisterForSession => "problem-no-register-for-session",
            ProblemCode::RegisterSubmitted => "problem-register-submitted",
            ProblemCode::RegisterNotSubmitted => "problem-register-not-submitted",
            ProblemCode::RosterIncomplete => "problem-roster-incomplete",
            ProblemCode::CorrectionWindowClosed => "problem-correction-window-closed",
            ProblemCode::CoverAccessEnded => "problem-cover-access-ended",
            ProblemCode::MarkChanged => "problem-mark-changed",
            ProblemCode::AbsenceOverlaps => "problem-absence-overlaps",
            ProblemCode::AbsenceStatusInvalid => "problem-absence-status-invalid",
            ProblemCode::LateReasonRequired => "problem-late-reason-required",
            ProblemCode::ReasonRequired => "problem-reason-required",
            ProblemCode::CoverConflict => "problem-cover-conflict",
            ProblemCode::SubstituteUnavailable => "problem-substitute-unavailable",
            ProblemCode::OverrideReasonRequired => "problem-override-reason-required",
            ProblemCode::GuardianLinkEnded => "problem-guardian-link-ended",
            ProblemCode::OutcomeAlreadyRecorded => "problem-outcome-already-recorded",
            ProblemCode::InboxRevisionConflict => "problem-inbox-revision",
            ProblemCode::InboxAudienceChanged => "problem-inbox-audience",
            ProblemCode::InboxKeyReused => "problem-inbox-key-reused",
            ProblemCode::InboxPupilsUnconfirmed => "inbox-publish-pupils-no-recipient",
            ProblemCode::InboxNoRecipients => "inbox-audience-nobody",
            ProblemCode::InboxAcknowledgementUnavailable => {
                "problem-inbox-acknowledgement-unavailable"
            }
            ProblemCode::AmountInvalid => "problem-amount-invalid",
            ProblemCode::AllocationExceedsPayment => "problem-allocation-exceeds-payment",
            ProblemCode::AllocationExceedsOutstanding => "problem-allocation-exceeds-outstanding",
            ProblemCode::AllocationWrongPayer => "problem-allocation-wrong-payer",
            ProblemCode::RefundExceedsCredit => "problem-refund-exceeds-credit",
            ProblemCode::AlreadyReversed => "problem-already-reversed",
            ProblemCode::AboveApprovalLimit => "problem-above-approval-limit",
            ProblemCode::AdjustmentBelowPaid => "problem-adjustment-below-paid",
            ProblemCode::InstalmentsMismatch => "problem-instalments-mismatch",
            ProblemCode::PreviewChanged => "problem-preview-changed",
            ProblemCode::NoPayer => "problem-no-payer",
            ProblemCode::PresenceNotHandler => "presence-problem-not-handler",
            ProblemCode::PresenceUrgentOpen => "presence-problem-urgent-open",
            ProblemCode::PresenceClosed => "presence-problem-closed",
            ProblemCode::PresenceNoRecipient => "presence-problem-no-recipient",
            ProblemCode::PresenceReasonRequired => "presence-problem-reason-required",
            ProblemCode::PresenceSlotsInvalid => "presence-problem-slots-invalid",
            ProblemCode::PresenceAnswerKindInvalid => "presence-problem-answer-invalid",
            ProblemCode::SessionCancelForbidden => "session-cancel-refused-forbidden",
            ProblemCode::LessonChanged => "change-error-lesson-changed",
            ProblemCode::PlaceTaken => "change-error-place-taken",
            ProblemCode::LessonStarted => "change-error-lesson-started",
            ProblemCode::RegisterMarked => "change-error-register-marked",
            ProblemCode::AlreadyUndone => "change-error-already-undone",
            ProblemCode::SessionCancelCallForbidden => "session-cancel-refused-call",
            ProblemCode::SessionAlreadyCancelled => "session-cancel-refused-cancelled",
            ProblemCode::SessionStarted => "session-cancel-refused-started",
            ProblemCode::SessionChanged => "session-cancel-refused-changed",
            ProblemCode::SessionCancelReasonRequired => "session-cancel-reason-required",
            ProblemCode::PupilAbsenceOverlap => "absence-notice-problem-overlap",
            ProblemCode::PupilAbsenceStale => "absence-notice-problem-stale",
            ProblemCode::PupilAbsencePast => "absence-notice-problem-past",
            ProblemCode::PupilAbsenceTooLong => "absence-notice-problem-too-long",
            ProblemCode::PupilAbsenceTooFar => "absence-notice-problem-too-far",
        }
    }

    /// Fluent messages of the title and the body of the web error page.
    fn page_keys(self) -> (&'static str, &'static str) {
        match self {
            ProblemCode::NotFound => ("not-found-title", "not-found-body"),
            ProblemCode::Forbidden
            | ProblemCode::MembershipEnded
            | ProblemCode::SchoolSuspended => ("forbidden-title", "forbidden-body"),
            ProblemCode::InvitationUnavailable => ("invitation-gone-title", "invitation-gone-body"),
            ProblemCode::RateLimited => ("rate-limited-title", "rate-limited-body"),
            ProblemCode::Internal => ("server-error-title", "server-error-body"),
            ProblemCode::RequestTimeout => ("request-timeout-title", "request-timeout-read"),
            ProblemCode::DatabaseUnavailable => {
                ("database-unavailable-title", "request-timeout-read")
            }
            ProblemCode::ProfilePhotoUnavailable => {
                ("server-error-title", "profile-photo-unavailable")
            }
            // A refusal of the timetable: its own title over a shared hint, never the generic error.
            code if ProblemCode::FEATURE_003.contains(&code)
                || ProblemCode::FEATURE_004.contains(&code)
                || ProblemCode::FEATURE_006.contains(&code)
                || matches!(
                    code,
                    ProblemCode::InboxRevisionConflict
                        | ProblemCode::InboxAudienceChanged
                        | ProblemCode::InboxKeyReused
                        | ProblemCode::InboxAcknowledgementUnavailable
                ) =>
            {
                (code.title_key(), "problem-page-body")
            }
            _ => ("server-error-title", "server-error-body"),
        }
    }
}

/// Internal diagnostic attached to 500 responses for server-side logging only (never serialized
/// into HTTP bodies or headers).
#[derive(Clone, Debug)]
pub struct InternalCause(pub String);

/// The machine code of a problem response, for the request's summary line (feature 032).
#[derive(Clone, Copy, Debug)]
pub struct LoggedCode(pub &'static str);

/// An error answered as problem details (API) or an Arabic page (web).
#[derive(Clone, Debug)]
pub struct Problem {
    pub code: ProblemCode,
    pub surface: Surface,
    pub translator: Translator,
    /// For `code_invalid`: how many tries remain.
    pub attempts_left: Option<u32>,
    /// For `file_too_large`: the limit as the person reads it (for example `512 KB`).
    pub size: Option<String>,
    /// For `validation_failed`: a localised message per field name.
    pub errors: BTreeMap<String, String>,
    /// For `rate_limited`: seconds to wait.
    pub retry_after: Option<u32>,
    /// For `slot_clash`: what is already booked (openapi `Clash` objects).
    pub clashes: Vec<serde_json::Value>,
    /// For `capacity_exceeded`: whether repeating the call with a reason is allowed.
    pub can_override: bool,
    /// Feature 004: the extra properties of a refusal, merged into the JSON body: `existing_absence_id` with
    /// `absence_overlaps`, `current_decision` with `cover_conflict`, `anchor_session_id` with
    /// `no_register_for_session`, `register` with `register_submitted`, `missing` and `roster` with
    /// `roster_incomplete` (openapi `Problem`). Never overrides a standard property.
    pub details: serde_json::Map<String, serde_json::Value>,
    internal_cause: Option<String>,
    page_body_key: Option<&'static str>,
    /// Why a refusal happened, for the log only (feature 032). Never in the response.
    refusal: Option<crate::obs::Refusal>,
}

impl Problem {
    pub fn new(code: ProblemCode, surface: Surface, translator: Translator) -> Problem {
        Problem {
            code,
            surface,
            translator,
            attempts_left: None,
            size: None,
            errors: BTreeMap::new(),
            retry_after: None,
            clashes: Vec::new(),
            can_override: false,
            details: serde_json::Map::new(),
            internal_cause: None,
            page_body_key: None,
            refusal: None,
        }
    }

    /// Records the reason of a refusal for the log: a fixed word, no data.
    pub fn refused(mut self, reason: &'static str) -> Problem {
        self.refusal = Some(crate::obs::Refusal {
            check: None,
            reason,
        });
        self
    }

    /// Records a policy refusal for the log: the action that was checked and why it said no.
    pub fn refused_by(mut self, check: &'static str, reason: &'static str) -> Problem {
        self.refusal = Some(crate::obs::Refusal {
            check: Some(check),
            reason,
        });
        self
    }

    /// Attaches a server-side cause for logging. Never exposed in the HTTP response body or headers.
    pub fn with_cause(mut self, cause: impl std::fmt::Display) -> Problem {
        let cause = cause.to_string();
        // 053 FR-009: under `read` access the database refuses the write; a refusal, not a failure.
        if self.code == ProblemCode::Internal && cause.ends_with("(25006)") {
            self.code = ProblemCode::Forbidden;
        }
        self.internal_cause = Some(cause);
        self
    }

    pub(crate) fn with_page_body(mut self, key: &'static str) -> Problem {
        self.page_body_key = Some(key);
        self
    }

    /// For the answers built from request headers alone.
    pub fn for_request(code: ProblemCode, path: &str, headers: &axum::http::HeaderMap) -> Problem {
        Problem::new(
            code,
            Surface::for_problem(path, headers),
            translator_for(headers),
        )
    }

    /// The localised title.
    pub fn title(&self) -> String {
        match (self.code, &self.size) {
            (ProblemCode::FileTooLarge, Some(size)) => self.translator.t_args(
                self.code.title_key(),
                &Args::new().str("size", size.clone()),
            ),
            _ => self.translator.t(self.code.title_key()),
        }
    }

    /// The RFC 9457 body. `type` is `about:blank`: the `code` is the machine-readable part.
    pub fn body(&self) -> serde_json::Value {
        let mut body = serde_json::json!({
            "type": "about:blank",
            "title": self.title(),
            "status": self.code.status().as_u16(),
            "code": self.code.as_str(),
        });
        if let Some(n) = self.attempts_left {
            body["attempts_left"] = n.into();
        }
        if !self.errors.is_empty() {
            body["errors"] = serde_json::json!(self.errors);
        }
        if !self.clashes.is_empty() {
            body["clashes"] = serde_json::json!(self.clashes);
        }
        if self.can_override {
            body["can_override"] = true.into();
        }
        for (key, value) in &self.details {
            if body.get(key).is_none() {
                body[key.as_str()] = value.clone();
            }
        }
        body
    }
}

#[derive(Template)]
#[template(path = "pages/error.html")]
struct ErrorPage {
    layout: Layout,
    code: &'static str,
    title: String,
    body: String,
    home_label: String,
    reference_label: String,
    reference: Option<String>,
}

/// The page of a refused request (feature 001 T046): 403 with no data of the page asked for.
#[derive(Template)]
#[template(path = "errors/403.html")]
struct ForbiddenPage {
    layout: Layout,
    code: &'static str,
    title: String,
    body: String,
    hint: String,
    home_label: String,
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = self.code.status();
        // A person without a session is sent to sign in (the contract lists no 401 page).
        if self.surface == Surface::Web && self.code == ProblemCode::Unauthenticated {
            return (
                StatusCode::SEE_OTHER,
                [
                    (header::LOCATION, HeaderValue::from_static("/sign-in")),
                    (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
                ],
            )
                .into_response();
        }
        let mut response = match self.surface {
            Surface::Api => {
                let mut r = (status, self.body().to_string()).into_response();
                r.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/problem+json"),
                );
                r
            }
            Surface::Web => self.page().unwrap_or_else(|_| status.into_response()),
        };
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if let Some(seconds) = self.retry_after
            && let Ok(v) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, v);
        }
        if let Some(cause) = self.internal_cause {
            response.extensions_mut().insert(InternalCause(cause));
        }
        // For the request's summary line (032): the code's name and the refusal's reason.
        response
            .extensions_mut()
            .insert(LoggedCode(self.code.as_str()));
        if let Some(refusal) = self.refusal {
            response.extensions_mut().insert(refusal);
        }
        response
    }
}

fn status_is_forbidden(code: ProblemCode) -> bool {
    matches!(
        code,
        ProblemCode::Forbidden | ProblemCode::MembershipEnded | ProblemCode::SchoolSuspended
    )
}

impl Problem {
    fn page(&self) -> askama::Result<Response> {
        let (title_key, body_key) = self.code.page_keys();
        let body_key = self.page_body_key.unwrap_or(body_key);
        let tr = self.translator;
        let mut layout = Layout::arabic(tr.t(title_key), request_nonce(), tr.t("skip-to-content"));
        layout.lang = tr.lang.code();
        layout.dir = tr.lang.dir();
        if status_is_forbidden(self.code) {
            let html = ForbiddenPage {
                layout,
                code: self.code.as_str(),
                title: tr.t(title_key),
                body: tr.t(body_key),
                hint: tr.t("contact-office-hint"),
                home_label: tr.t("action-return-home"),
            }
            .render()?;
            return Ok((self.code.status(), axum::response::Html(html)).into_response());
        }
        let page = ErrorPage {
            layout,
            code: self.code.as_str(),
            title: tr.t(title_key),
            body: tr.t(body_key),
            home_label: tr.t("action-return-home"),
            reference_label: tr.t("request-reference"),
            reference: self
                .details
                .get("request_id")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        };
        let html = page.render()?;
        Ok((self.code.status(), axum::response::Html(html)).into_response())
    }
}

// ---------------------------------------------------------------------------------------------
// The layer

fn is_unsafe(method: &Method) -> bool {
    !matches!(
        *method,
        Method::GET | Method::HEAD | Method::OPTIONS | Method::TRACE
    )
}

/// Same-origin test for an unsafe request (`contracts/web-routes.md`). `Sec-Fetch-Site` decides
/// when the browser sends it (`same-origin`; `none` is a person's own navigation); otherwise the
/// `Origin` must name the host the request was sent to. A request with neither header is not from
/// a browser that can be tricked into sending it, but the contract refuses it too: only
/// `/api/` (bearer tokens, no ambient credentials) is exempt.
pub fn is_same_origin(headers: &axum::http::HeaderMap) -> bool {
    if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        return matches!(site, "same-origin" | "none");
    }
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    match (origin, host) {
        (Some(origin), Some(host)) => origin
            .split_once("://")
            .is_some_and(|(_, authority)| authority.eq_ignore_ascii_case(host)),
        _ => false,
    }
}

/// The console posts an entry ticket from the product's address to a school's (053): another origin of
/// the same site. The ticket itself is the capability, single use and minted for an operator only.
fn is_same_site(headers: &axum::http::HeaderMap) -> bool {
    headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) == Some("same-site")
}

/// The query names that say which part of a list or week a page shows: its search, filters, period and page.
/// Never a one-time word (`notice`, `error`) or what opens a form (`slot`, `new`, `student`), which would
/// come back after the save.
const PAGE_FILTERS: &[&str] = &[
    "archived", "attention", "author", "childId", "cursor", "date", "day", "filter", "follow_up", "from", "group", "hizb",
    "kind", "month", "number", "on", "period", "programme", "q", "range", "room", "schedule", "show", "state", "status",
    "tab", "teacher", "term", "through", "to", "type", "unread", "view", "week", "year",
];

/// The path of the page a form was sent from and the filters in its address. `Referer` names it (`secure`
/// sets `Referrer-Policy: same-origin`, so our own pages send their whole address). A page that shows a
/// refusal has the form's address instead: there `sent_from`, which static/js/ui.js adds, names the list.
/// Only compared with our own redirect and read for [`PAGE_FILTERS`], so a forged one leads nowhere.
fn sent_from(uri: &axum::http::Uri, headers: &axum::http::HeaderMap) -> Option<(String, Vec<(String, String)>)> {
    let split = |address: &str| {
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        (path.to_owned(), form_urlencoded::parse(query.as_bytes()).into_owned().collect::<Vec<_>>())
    };
    let named = |query: &[(String, String)]| query.iter().find(|(k, _)| k == "sent_from").map(|(_, v)| split(v));
    let own = form_urlencoded::parse(uri.query().unwrap_or("").as_bytes()).into_owned().collect::<Vec<_>>();
    let (path, query) = named(&own).or_else(|| {
        let (_, rest) = headers.get(header::REFERER)?.to_str().ok()?.split_once("://")?;
        let page = split(rest[rest.find('/')?..].split('#').next()?);
        Some(named(&page.1).unwrap_or(page))
    })?;
    let filters = query.into_iter().filter(|(k, v)| PAGE_FILTERS.contains(&k.as_str()) && !v.is_empty()).collect();
    Some((path, filters))
}

/// The filters of the page a form was sent from, for a handler that shows that page again with a refusal.
pub fn page_filters(method: &Method, uri: &axum::http::Uri, headers: &axum::http::HeaderMap) -> std::collections::HashMap<String, String> {
    if !is_unsafe(method) {
        return Default::default();
    }
    sent_from(uri, headers).map(|(_, filters)| filters.into_iter().collect()).unwrap_or_default()
}

/// `to` with the filters it does not set itself.
fn with_filters(to: &str, filters: &[(String, String)]) -> String {
    let (address, anchor) = to.split_once('#').map_or((to, None), |(a, b)| (a, Some(b)));
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let set: Vec<_> = form_urlencoded::parse(query.as_bytes()).map(|(k, _)| k).collect();
    let mut query = query.to_owned();
    for (k, v) in filters.iter().filter(|(k, _)| !set.iter().any(|s| s == k)) {
        if !query.is_empty() {
            query.push('&');
        }
        query.push_str(&format!("{k}={}", crate::forms::url_encode(v)));
    }
    let mut to = path.to_owned();
    if !query.is_empty() {
        to.push('?');
        to.push_str(&query);
    }
    if let Some(anchor) = anchor {
        to.push('#');
        to.push_str(anchor);
    }
    to
}

/// A form that returns to the page it was sent from returns to it as it was: same search, filters and
/// page (013 FR-036). A redirect to any other page is left alone.
pub async fn keep_page_filters(request: Request, next: Next) -> Response {
    if !is_unsafe(request.method()) || Surface::of_path(request.uri().path()) != Surface::Web {
        return next.run(request).await;
    }
    let from = sent_from(request.uri(), request.headers());
    let mut response = next.run(request).await;
    let Some((page, filters)) = from.filter(|(_, filters)| !filters.is_empty()) else {
        return response;
    };
    for name in [header::LOCATION, axum::http::HeaderName::from_static("hx-redirect")] {
        let Some(to) = response.headers().get(&name).and_then(|v| v.to_str().ok()) else { continue };
        if to.split(['?', '#']).next() == Some(page.as_str())
            && let Ok(value) = axum::http::HeaderValue::from_str(&with_filters(to, &filters))
        {
            response.headers_mut().insert(name, value);
        }
    }
    response
}

/// The CSP of a response (`contracts/web-routes.md`, with the inline `<style>` of the base layout
/// under the same nonce, and `base-uri`, `form-action` and `object-src` closed).
pub fn content_security_policy(nonce: &str) -> String {
    format!(
        "default-src 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self' 'nonce-{nonce}'; \
         img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; \
         object-src 'none'"
    )
}

/// The outermost layer: request id, nonce, same-origin check, security headers.
pub async fn secure(State(config): State<Config>, mut request: Request, next: Next) -> Response {
    let request_id = request
        .extensions()
        .get::<RequestId>()
        .map_or_else(|| uuid_v7((config.now_ms)()), |id| id.0);
    let nonce = fresh_nonce();
    request.extensions_mut().insert(RequestId(request_id));
    // What this request tells the log (032). The Worker adapter puts its own handle there first, so it
    // can read what the handlers wrote; anywhere else a fresh one is harmless.
    let facts = request
        .extensions()
        .get::<crate::obs::RequestFacts>()
        .cloned()
        .unwrap_or_default();
    if let Some(client) = client_request_id(request.headers()) {
        facts.set_client_request(client);
    }
    let browser = request.extensions().get::<Arc<BrowserTelemetry>>().map(|config| {
        BrowserRequest::new(config.clone(), request_id, facts.clone())
    });
    request.extensions_mut().insert(facts);

    let path = request.uri().path().to_string();
    let cross_origin = is_unsafe(request.method())
        && Surface::of_path(&path) == Surface::Web
        && !is_same_origin(request.headers())
        && !(matches!(path.as_str(), "/support/enter" | "/connect/enter") && is_same_site(request.headers()));
    // 053 FR-016: the account of the member acted as is theirs alone.
    let support = crate::auth::in_support(request.headers());
    let account = support && (path == "/account" || path.starts_with("/account/"));
    let refused = cross_origin || account;
    let inner: Pin<Box<dyn Future<Output = Response> + Send>> = if refused {
        let headers = request.headers().clone();
        Box::pin(WithNonce {
            nonce: nonce.clone(),
            browser: browser.clone(),
            inner: Box::pin(async move {
                Problem::for_request(ProblemCode::Forbidden, &path, &headers)
                    .refused(if account { "support_account" } else { "cross_origin" })
                    .into_response()
            }),
        })
    } else {
        Box::pin(WithNonce {
            nonce: nonce.clone(),
            browser: browser.clone(),
            inner: Box::pin(next.run(request)),
        })
    };
    let mut response = inner.await;
    // A support session that no longer works must not stand in front of the browser's own.
    let to_sign_in = response.status() == axum::http::StatusCode::UNAUTHORIZED
        || response.headers().get(header::LOCATION).is_some_and(|l| l.as_bytes().starts_with(b"/sign-in"));
    if support
        && to_sign_in
        && let Ok(cookie) = HeaderValue::from_str(&crate::auth::clear_support_cookie())
    {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    secure_headers(&mut response, request_id, &nonce, browser.as_ref());
    response
}

/// The longest value `X-Client-Request-ID` may have: a UUID in its canonical form.
const CLIENT_REQUEST_ID_LEN: usize = 36;

/// The apps' per-call ID (feature 032, `contracts/correlation.md`). Only a well-formed UUID counts;
/// anything else is ignored. It is logged beside the server's own ID and never replaces it.
pub fn client_request_id(headers: &axum::http::HeaderMap) -> Option<Uuid> {
    let value = headers.get("x-client-request-id")?.to_str().ok()?;
    if value.len() != CLIENT_REQUEST_ID_LEN {
        return None;
    }
    Uuid::parse_str(value).ok()
}

/// Copies the router's matched route template onto the response, so the Worker's summary line names
/// the route and never the path with its identifiers (032 R3). A request no route matched gets
/// `unmatched`.
pub async fn route_template(request: Request, next: Next) -> Response {
    let template = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map_or_else(crate::obs::RouteTemplate::unmatched, |m| {
            crate::obs::RouteTemplate::matched(m.as_str())
        });
    if let Some(facts) = request.extensions().get::<crate::obs::RequestFacts>() {
        facts.set_route(template.clone());
    }
    let mut response = next.run(request).await;
    response.extensions_mut().insert(template);
    response
}

/// Renders a deadline or transport failure without accessing the database again.
pub async fn interrupted_response(
    code: ProblemCode,
    request_id: RequestId,
    method: &Method,
    path: &str,
    headers: &axum::http::HeaderMap,
    browser: Option<BrowserRequest>,
) -> Response {
    let nonce = fresh_nonce();
    let mut problem = Problem::for_request(code, path, headers);
    let detail = if is_unsafe(method) {
        "request-timeout-write"
    } else {
        "request-timeout-read"
    };
    problem = problem.with_page_body(detail);
    problem
        .details
        .insert("detail".into(), problem.translator.t(detail).into());
    problem
        .details
        .insert("request_id".into(), request_id.0.to_string().into());
    let toast = headers.contains_key("hx-request").then(|| {
        crate::web::office::timetable::error_toast(
            &format!("{}. {}", problem.title(), problem.translator.t(detail)),
            code.as_str(),
            request_id.0,
        )
    });
    let mut response = WithNonce {
        nonce: nonce.clone(),
        browser: browser.clone(),
        inner: Box::pin(async move { problem.into_response() }),
    }
    .await;
    if let Some(toast) = toast {
        response.headers_mut().insert("hx-trigger", toast);
    }
    secure_headers(&mut response, request_id.0, &nonce, browser.as_ref());
    response
}

#[derive(Clone)]
pub(crate) struct VoiceMediaPage;

fn secure_headers(
    response: &mut Response,
    request_id: Uuid,
    nonce: &str,
    browser: Option<&BrowserRequest>,
) {
    let problem_code = response.extensions().get::<LoggedCode>().map(|code| code.0);
    let voice_media = response.extensions().get::<VoiceMediaPage>().is_some();
    let headers = response.headers_mut();
    // A handler that serves untrusted bytes (a school's logo) sets a stricter policy of its own.
    if !headers.contains_key(header::CONTENT_SECURITY_POLICY) {
        let mut policy = content_security_policy(nonce);
        if voice_media || browser.is_some() {
            policy.push_str("; connect-src 'self'");
            if voice_media {
                policy.push_str(" https://*.realtime.cloudflare.com wss://*.realtime.cloudflare.com");
            }
            if let Some(browser) = browser {
                policy.push(' ');
                policy.push_str(&browser.config.origin);
            }
        }
        if voice_media {
            policy.push_str("; worker-src 'self' blob:");
        }
        set(headers, header::CONTENT_SECURITY_POLICY, &policy);
    }
    set(headers, header::REFERRER_POLICY, "same-origin");
    set(headers, header::X_FRAME_OPTIONS, "DENY");
    set(headers, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(
        headers,
        HeaderName::from_static("x-request-id"),
        &request_id.to_string(),
    );
    if let Some(code) = problem_code {
        headers.insert("x-manbitna-problem-code", HeaderValue::from_static(code));
    }
    // A demo build is never indexed (feature 010 FR-015).
    #[cfg(feature = "demo")]
    set(
        headers,
        HeaderName::from_static("x-robots-tag"),
        "noindex, nofollow",
    );
}

fn set(headers: &mut axum::http::HeaderMap, name: HeaderName, value: &str) {
    if let Ok(v) = HeaderValue::from_str(value) {
        headers.insert(name, v);
    }
}

// ---------------------------------------------------------------------------------------------
// Tests

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(
                HeaderName::try_from(*k).unwrap(),
                HeaderValue::from_str(v).unwrap(),
            );
        }
        h
    }

    #[test]
    fn a_redirect_keeps_the_filters_it_does_not_set_and_never_a_one_time_word() {
        let uri = |u: &str| u.parse::<axum::http::Uri>().unwrap();
        let h = headers(&[("referer", "https://m.example/s/x/director/staff?q=a%26b&kind=teacher&notice=saved&slot=1&cursor=")]);
        let (path, filters) = sent_from(&uri("/s/x/director/staff/1/end"), &h).unwrap();
        assert_eq!(path, "/s/x/director/staff");
        assert_eq!(with_filters("/s/x/director/staff?notice=ended#row", &filters), "/s/x/director/staff?notice=ended&q=a%26b&kind=teacher#row");
        assert_eq!(with_filters("/s/x/director/staff?q=new", &filters), "/s/x/director/staff?q=new&kind=teacher");
        // The form's own word wins over the header.
        let (path, filters) = sent_from(&uri("/post?sent_from=%2Flist%3Fday%3D3"), &h).unwrap();
        assert_eq!((path.as_str(), filters), ("/list", vec![("day".to_string(), "3".to_string())]));
        assert!(sent_from(&uri("/post"), &HeaderMap::new()).is_none());
    }

    #[test]
    fn accept_language_prefers_weight_and_defaults_to_arabic() {
        assert_eq!(accept_language(None), Lang::Ar);
        assert_eq!(accept_language(Some("")), Lang::Ar);
        assert_eq!(accept_language(Some("de, es;q=0.5")), Lang::Ar);
        assert_eq!(accept_language(Some("fr-FR")), Lang::Fr);
        assert_eq!(accept_language(Some("fr;q=0.4, en;q=0.8")), Lang::En);
        assert_eq!(accept_language(Some("en;q=0")), Lang::Ar);
    }

    #[test]
    fn same_origin_rules() {
        assert!(is_same_origin(&headers(&[(
            "sec-fetch-site",
            "same-origin"
        )])));
        assert!(is_same_origin(&headers(&[("sec-fetch-site", "none")])));
        assert!(!is_same_origin(&headers(&[(
            "sec-fetch-site",
            "cross-site"
        )])));
        assert!(!is_same_origin(&headers(&[(
            "sec-fetch-site",
            "same-site"
        )])));
        // Sec-Fetch-Site wins over Origin.
        assert!(!is_same_origin(&headers(&[
            ("sec-fetch-site", "cross-site"),
            ("origin", "https://manbitna.com"),
            ("host", "manbitna.com"),
        ])));
        assert!(is_same_origin(&headers(&[
            ("origin", "https://manbitna.com"),
            ("host", "manbitna.com"),
        ])));
        assert!(!is_same_origin(&headers(&[
            ("origin", "https://evil.example"),
            ("host", "manbitna.com"),
        ])));
        assert!(!is_same_origin(&headers(&[
            ("origin", "null"),
            ("host", "manbitna.com")
        ])));
        assert!(!is_same_origin(&headers(&[])));
    }

    #[test]
    fn nonces_are_unpredictable_and_distinct() {
        let a = fresh_nonce();
        let b = fresh_nonce();
        assert_ne!(a, b);
        assert_eq!(URL_SAFE_NO_PAD.decode(&a).unwrap().len(), 16);
    }

    #[test]
    fn uuid_v7_carries_time_version_and_variant() {
        let id = uuid_v7(0x0123_4567_89AB);
        let bytes = id.as_bytes();
        assert_eq!(&bytes[..6], &[0x01, 0x23, 0x45, 0x67, 0x89, 0xAB]);
        assert_eq!(id.get_version_num(), 7);
        assert_eq!(bytes[8] >> 6, 0b10);
        assert_ne!(uuid_v7(1), uuid_v7(1));
    }

    #[test]
    fn problem_body_is_rfc_9457_with_a_localised_title() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let mut p = Problem::new(ProblemCode::CodeInvalid, Surface::Api, tr);
        p.attempts_left = Some(2);
        let body = p.body();
        assert_eq!(body["code"], "code_invalid");
        assert_eq!(body["status"], 400);
        assert_eq!(body["type"], "about:blank");
        assert_eq!(body["attempts_left"], 2);
        assert_eq!(body["title"], tr.t("problem-code-invalid"));
        assert!(body["title"].as_str().unwrap().contains("الرمز"));

        let fr = Translator::new(Lang::Fr, DigitSystem::Latn);
        let p = Problem::new(ProblemCode::Forbidden, Surface::Api, fr);
        assert_eq!(p.title(), fr.t("problem-forbidden"));
        assert_ne!(
            p.title(),
            "problem-forbidden",
            "the catalog has the message"
        );
    }

    #[tokio::test]
    async fn interrupted_responses_keep_the_support_reference_and_explain_uncertain_writes() {
        let id = RequestId(uuid_v7(1));
        let request_headers = headers(&[("accept-language", "en"), ("hx-request", "true")]);
        let response = interrupted_response(
            ProblemCode::RequestTimeout,
            id,
            &Method::POST,
            "/api/v1/example",
            &request_headers,
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::GATEWAY_TIMEOUT);
        assert_eq!(
            response.headers()["x-request-id"].to_str().unwrap(),
            id.0.to_string()
        );
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        assert!(
            response.headers()["hx-trigger"]
                .to_str()
                .unwrap()
                .contains("Check whether the change was saved")
        );
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["code"], "request_timeout");
        assert_eq!(body["request_id"], id.0.to_string());
        assert!(
            body["detail"]
                .as_str()
                .unwrap()
                .contains("Check whether the change was saved")
        );

        let response = interrupted_response(
            ProblemCode::DatabaseUnavailable,
            id,
            &Method::GET,
            "/director/office/timetables",
            &request_headers,
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(
            response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );
        let body = axum::body::to_bytes(response.into_body(), 256 * 1024)
            .await
            .unwrap();
        let html = std::str::from_utf8(&body).unwrap();
        assert!(html.contains(&id.0.to_string()));
        assert!(html.contains("Try again in a moment."));
    }

    #[test]
    fn every_code_has_a_catalog_title() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        for code in [
            ProblemCode::CodeInvalid,
            ProblemCode::CodeExpired,
            ProblemCode::CodeLocked,
            ProblemCode::RateLimited,
            ProblemCode::InvitationUnavailable,
            ProblemCode::SupportGrantsRemoved,
            ProblemCode::Unauthenticated,
            ProblemCode::Forbidden,
            ProblemCode::MembershipEnded,
            ProblemCode::SchoolSuspended,
            ProblemCode::ValidationFailed,
            ProblemCode::LastManager,
            ProblemCode::NotFound,
            ProblemCode::Internal,
        ]
        .into_iter()
        .chain(ProblemCode::FEATURE_003)
        .chain(ProblemCode::FEATURE_004)
        .chain(ProblemCode::FEATURE_006)
        .chain(ProblemCode::FEATURE_038)
        .chain(ProblemCode::FEATURE_066)
        {
            assert_ne!(tr.t(code.title_key()), code.title_key(), "{code:?}");
            let (t, b) = code.page_keys();
            assert_ne!(tr.t(t), t);
            assert_ne!(tr.t(b), b);
        }
        let mut p = Problem::new(ProblemCode::FileTooLarge, Surface::Api, tr);
        p.size = Some("512 KB".into());
        assert!(p.title().contains("512 KB"));
    }

    #[test]
    fn the_003_codes_have_stable_names_statuses_and_extras() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let expected = [
            (
                ProblemCode::EffectiveDateInPast,
                "effective_date_in_past",
                422,
            ),
            (ProblemCode::SlotClash, "slot_clash", 409),
            (ProblemCode::TeacherNotAssigned, "teacher_not_assigned", 409),
            (
                ProblemCode::OutsideTeachingDays,
                "outside_teaching_days",
                409,
            ),
            (ProblemCode::StaleRevision, "stale_revision", 409),
            (ProblemCode::TimetableStale, "timetable_stale", 409),
            (ProblemCode::CapacityExceeded, "capacity_exceeded", 409),
            (ProblemCode::GroupInUse, "group_in_use", 409),
            (ProblemCode::SessionNotEditable, "session_not_editable", 409),
            (ProblemCode::SessionHasMarks, "session_has_marks", 409),
            (
                ProblemCode::TermHasTaughtSessions,
                "term_has_taught_sessions",
                409,
            ),
            (ProblemCode::TeacherInactive, "teacher_inactive", 409),
            (ProblemCode::DraftExists, "draft_exists", 409),
            (ProblemCode::NotADraft, "not_a_draft", 409),
            (ProblemCode::TimetableStarted, "timetable_started", 409),
            (ProblemCode::TimetableOverlap, "timetable_overlap", 409),
            (ProblemCode::EnrolmentOverlap, "enrolment_overlap", 409),
            (ProblemCode::PublicationBlocked, "publication_blocked", 422),
        ];
        assert_eq!(expected.len(), ProblemCode::FEATURE_003.len());
        for (code, name, status) in expected {
            assert!(ProblemCode::FEATURE_003.contains(&code), "{code:?}");
            assert_eq!(code.as_str(), name);
            assert_eq!(code.status().as_u16(), status, "{name}");
        }
        // A clash names what is booked; a capacity refusal says it can be overridden.
        let mut p = Problem::new(ProblemCode::SlotClash, Surface::Api, tr);
        p.clashes.push(serde_json::json!({"resource": "room", "weekday": 7, "start_time": "08:00", "end_time": "09:00"}));
        assert_eq!(p.body()["clashes"][0]["resource"], "room");
        assert!(p.body().get("can_override").is_none());
        let mut p = Problem::new(ProblemCode::CapacityExceeded, Surface::Api, tr);
        p.can_override = true;
        assert_eq!(p.body()["can_override"], true);
        assert!(p.body().get("clashes").is_none());
    }

    #[test]
    fn the_004_codes_have_stable_names_statuses_titles_in_every_language_and_extras() {
        let expected = [
            (ProblemCode::BatchIdReused, "batch_id_reused", 422),
            (ProblemCode::ScanIdReused, "scan_id_reused", 422),
            (ProblemCode::SessionCancelled, "session_cancelled", 409),
            (ProblemCode::SessionInFuture, "session_in_future", 422),
            (
                ProblemCode::NoRegisterForSession,
                "no_register_for_session",
                404,
            ),
            (ProblemCode::RegisterSubmitted, "register_submitted", 409),
            (
                ProblemCode::RegisterNotSubmitted,
                "register_not_submitted",
                409,
            ),
            (ProblemCode::RosterIncomplete, "roster_incomplete", 422),
            (
                ProblemCode::CorrectionWindowClosed,
                "correction_window_closed",
                423,
            ),
            (ProblemCode::CoverAccessEnded, "cover_access_ended", 403),
            (ProblemCode::MarkChanged, "mark_changed", 409),
            (ProblemCode::AbsenceOverlaps, "absence_overlaps", 409),
            (
                ProblemCode::AbsenceStatusInvalid,
                "absence_status_invalid",
                409,
            ),
            (ProblemCode::LateReasonRequired, "late_reason_required", 422),
            (ProblemCode::ReasonRequired, "reason_required", 422),
            (ProblemCode::CoverConflict, "cover_conflict", 409),
            (
                ProblemCode::SubstituteUnavailable,
                "substitute_unavailable",
                422,
            ),
            (
                ProblemCode::OverrideReasonRequired,
                "override_reason_required",
                422,
            ),
            (ProblemCode::GuardianLinkEnded, "guardian_link_ended", 409),
            (
                ProblemCode::OutcomeAlreadyRecorded,
                "outcome_already_recorded",
                409,
            ),
        ];
        assert_eq!(expected.len(), ProblemCode::FEATURE_004.len());
        for (code, name, status) in expected {
            assert!(ProblemCode::FEATURE_004.contains(&code), "{code:?}");
            assert_eq!(code.as_str(), name);
            assert_eq!(code.status().as_u16(), status, "{name}");
            // A title in each language, and the shared page body for the web.
            for lang in [Lang::Ar, Lang::Fr, Lang::En] {
                let tr = Translator::new(lang, DigitSystem::Latn);
                assert_ne!(
                    tr.t(code.title_key()),
                    code.title_key(),
                    "{name} in {lang:?}"
                );
            }
            assert_eq!(
                code.page_keys(),
                (code.title_key(), "problem-page-body"),
                "{name}"
            );
        }
        // The extra properties ride along but never replace a standard one.
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let mut p = Problem::new(ProblemCode::AbsenceOverlaps, Surface::Api, tr);
        p.details.insert(
            "existing_absence_id".into(),
            serde_json::json!("0193-existing"),
        );
        p.details.insert("status".into(), serde_json::json!(1));
        let body = p.body();
        assert_eq!(body["existing_absence_id"], "0193-existing");
        assert_eq!(
            body["status"], 409,
            "a detail never overrides a standard property"
        );
        assert!(
            Problem::new(ProblemCode::NotFound, Surface::Api, tr)
                .body()
                .get("existing_absence_id")
                .is_none()
        );
    }
}
