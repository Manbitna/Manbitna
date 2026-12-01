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
}

/// Runs a future with a nonce visible to [`request_nonce`] on every poll. Handlers render their
/// page synchronously inside a poll, so a page always gets the nonce of its own request, even
/// when one thread interleaves several requests.
struct WithNonce<F> {
    nonce: String,
    inner: Pin<Box<F>>,
}

impl<F: Future> Future for WithNonce<F> {
    type Output = F::Output;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let this = &mut *self;
        let previous = CURRENT_NONCE.with(|c| c.replace(Some(this.nonce.clone())));
        let out = this.inner.as_mut().poll(cx);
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

// ---------------------------------------------------------------------------------------------
// Languages

/// The language a request asks for: the first supported tag of `Accept-Language` by weight, else
/// Arabic (research R9).
pub fn accept_language(header: Option<&str>) -> Lang {
    let mut best: Option<(f32, Lang)> = None;
    for part in header.unwrap_or_default().split(',') {
        let mut pieces = part.trim().split(';');
        let tag = pieces.next().unwrap_or_default().trim().to_ascii_lowercase();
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
        if path == "/api" || path.starts_with("/api/") {
            Surface::Api
        } else {
            Surface::Web
        }
    }
}

/// The stable machine codes (`contracts/openapi.yaml`, schema `Problem`, plus the generic ones).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemCode {
    CodeInvalid,
    CodeExpired,
    CodeLocked,
    RateLimited,
    InvitationUnavailable,
    Unauthenticated,
    Forbidden,
    MembershipEnded,
    SchoolSuspended,
    ValidationFailed,
    LastManager,
    FileTooLarge,
    NotFound,
    Internal,
}

impl ProblemCode {
    /// The `code` of the JSON body.
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemCode::CodeInvalid => "code_invalid",
            ProblemCode::CodeExpired => "code_expired",
            ProblemCode::CodeLocked => "code_locked",
            ProblemCode::RateLimited => "rate_limited",
            ProblemCode::InvitationUnavailable => "invitation_unavailable",
            ProblemCode::Unauthenticated => "unauthenticated",
            ProblemCode::Forbidden => "forbidden",
            ProblemCode::MembershipEnded => "membership_ended",
            ProblemCode::SchoolSuspended => "school_suspended",
            ProblemCode::ValidationFailed => "validation_failed",
            ProblemCode::LastManager => "last_manager",
            ProblemCode::FileTooLarge => "file_too_large",
            ProblemCode::NotFound => "not_found",
            ProblemCode::Internal => "internal_error",
        }
    }

    pub fn status(self) -> StatusCode {
        match self {
            ProblemCode::CodeInvalid => StatusCode::BAD_REQUEST,
            ProblemCode::CodeExpired
            | ProblemCode::CodeLocked
            | ProblemCode::InvitationUnavailable => StatusCode::GONE,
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
            ProblemCode::Unauthenticated => "problem-unauthenticated",
            ProblemCode::Forbidden => "problem-forbidden",
            ProblemCode::MembershipEnded => "problem-membership-ended",
            ProblemCode::SchoolSuspended => "problem-school-suspended",
            ProblemCode::ValidationFailed => "problem-validation-failed",
            ProblemCode::LastManager => "problem-last-manager",
            ProblemCode::FileTooLarge => "problem-file-too-large",
            ProblemCode::NotFound => "not-found-title",
            ProblemCode::Internal => "server-error-title",
        }
    }

    /// Fluent messages of the title and the body of the web error page.
    fn page_keys(self) -> (&'static str, &'static str) {
        match self {
            ProblemCode::NotFound => ("not-found-title", "not-found-body"),
            ProblemCode::Forbidden | ProblemCode::MembershipEnded | ProblemCode::SchoolSuspended => {
                ("forbidden-title", "forbidden-body")
            }
            ProblemCode::InvitationUnavailable => ("invitation-gone-title", "invitation-gone-body"),
            ProblemCode::RateLimited => ("rate-limited-title", "rate-limited-body"),
            _ => ("server-error-title", "server-error-body"),
        }
    }
}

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
        }
    }

    /// For the answers built from request headers alone.
    pub fn for_request(code: ProblemCode, path: &str, headers: &axum::http::HeaderMap) -> Problem {
        Problem::new(code, Surface::of_path(path), translator_for(headers))
    }

    /// The localised title.
    pub fn title(&self) -> String {
        match (self.code, &self.size) {
            (ProblemCode::FileTooLarge, Some(size)) => self
                .translator
                .t_args(self.code.title_key(), &Args::new().str("size", size.clone())),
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
        body
    }
}

#[derive(Template)]
#[template(path = "pages/error.html")]
struct ErrorPage {
    layout: Layout,
    title: String,
    body: String,
    home_label: String,
}

/// The page of a refused request (feature 001 T046): 403 with no data of the page asked for.
#[derive(Template)]
#[template(path = "errors/403.html")]
struct ForbiddenPage {
    layout: Layout,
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
                [(header::LOCATION, HeaderValue::from_static("/sign-in"))],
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
        if let Some(seconds) = self.retry_after
            && let Ok(v) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, v);
        }
        response
    }
}

fn status_is_forbidden(code: ProblemCode) -> bool {
    matches!(code, ProblemCode::Forbidden | ProblemCode::MembershipEnded | ProblemCode::SchoolSuspended)
}

impl Problem {
    fn page(&self) -> askama::Result<Response> {
        let (title_key, body_key) = self.code.page_keys();
        let tr = self.translator;
        let mut layout = Layout::arabic(tr.t(title_key), request_nonce(), tr.t("skip-to-content"));
        layout.lang = tr.lang.code();
        layout.dir = tr.lang.dir();
        if status_is_forbidden(self.code) {
            let html = ForbiddenPage {
                layout,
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
            title: tr.t(title_key),
            body: tr.t(body_key),
            home_label: tr.t("action-return-home"),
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
    if let Some(site) = headers
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
    {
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
    let request_id = uuid_v7((config.now_ms)());
    let nonce = fresh_nonce();
    request.extensions_mut().insert(RequestId(request_id));

    let path = request.uri().path().to_string();
    let refused = is_unsafe(request.method())
        && Surface::of_path(&path) == Surface::Web
        && !is_same_origin(request.headers());
    let inner: Pin<Box<dyn Future<Output = Response> + Send>> = if refused {
        let headers = request.headers().clone();
        Box::pin(WithNonce {
            nonce: nonce.clone(),
            inner: Box::pin(async move {
                Problem::for_request(ProblemCode::Forbidden, &path, &headers).into_response()
            }),
        })
    } else {
        Box::pin(WithNonce {
            nonce: nonce.clone(),
            inner: Box::pin(next.run(request)),
        })
    };
    let mut response = inner.await;

    let headers = response.headers_mut();
    // A handler that serves untrusted bytes (a school's logo) sets a stricter policy of its own.
    if !headers.contains_key(header::CONTENT_SECURITY_POLICY) {
        set(headers, header::CONTENT_SECURITY_POLICY, &content_security_policy(&nonce));
    }
    set(headers, header::REFERRER_POLICY, "same-origin");
    set(headers, header::X_FRAME_OPTIONS, "DENY");
    set(headers, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(headers, HeaderName::from_static("x-request-id"), &request_id.to_string());
    response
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
            h.insert(HeaderName::try_from(*k).unwrap(), HeaderValue::from_str(v).unwrap());
        }
        h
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
        assert!(is_same_origin(&headers(&[("sec-fetch-site", "same-origin")])));
        assert!(is_same_origin(&headers(&[("sec-fetch-site", "none")])));
        assert!(!is_same_origin(&headers(&[("sec-fetch-site", "cross-site")])));
        assert!(!is_same_origin(&headers(&[("sec-fetch-site", "same-site")])));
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
        assert!(!is_same_origin(&headers(&[("origin", "null"), ("host", "manbitna.com")])));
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
        assert_ne!(p.title(), "problem-forbidden", "the catalog has the message");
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
            ProblemCode::Unauthenticated,
            ProblemCode::Forbidden,
            ProblemCode::MembershipEnded,
            ProblemCode::SchoolSuspended,
            ProblemCode::ValidationFailed,
            ProblemCode::LastManager,
            ProblemCode::NotFound,
            ProblemCode::Internal,
        ] {
            assert_ne!(tr.t(code.title_key()), code.title_key(), "{code:?}");
            let (t, b) = code.page_keys();
            assert_ne!(tr.t(t), t);
            assert_ne!(tr.t(b), b);
        }
        let mut p = Problem::new(ProblemCode::FileTooLarge, Surface::Api, tr);
        p.size = Some("512 KB".into());
        assert!(p.title().contains("512 KB"));
    }
}
