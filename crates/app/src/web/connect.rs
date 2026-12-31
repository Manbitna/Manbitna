//! Full-screen connect-to-school flow on `manbitna.com` (feature 065).
//!
//! - `GET`/`POST /connect`: email address. Identical answer for known, unknown, disabled, and
//!   store-reviewer addresses. Never writes a cookie or reveals any school.
//! - `GET`/`POST /connect/code`: six-digit code (Arabic-Indic digits accepted). Zero schools shows
//!   the empty state; one school mints a 60s single-use ticket and renders the auto-submitting POST
//!   handoff; two or more schools mints a 5m single-use grant and renders the school chooser.
//! - `GET /connect/schools`, `GET /connect/handoff`: redirect back to `/connect`.
//! - `POST /connect/handoff`: atomically exchanges the 5m grant for a 60s school-bound ticket.
//! - `GET`/`POST /connect/enter`: school-host endpoint only (`404` on apex when school subdomains
//!   are enabled). Redeems the 60s ticket once and sets `__Host-mb_session` on that school's host.

use axum::Router;

use crate::Config;
#[cfg(not(feature = "demo"))]
use {
    crate::auth::{Token, session_cookie},
    crate::code::{ReviewSignIn, code_hmac, generate_code, normalise_code, normalise_email},
    crate::forms::{Form, url_encode},
    crate::http::{Db, Problem, ProblemCode, Surface, accept_language, content_security_policy},
    crate::layout::Layout,
    crate::mail::render_sign_in_code,
    crate::page::{display_name_for, layout_public, role_title},
    crate::school_host::SchoolHost,
    crate::services::Services,
    crate::web::{client_key, device_label, no_store, render, see_other, see_other_with_cookie},
    arabic::DigitSystem,
    askama::Template,
    axum::Extension,
    axum::body::Bytes,
    axum::extract::{Query, State},
    axum::http::header::{self, HeaderValue},
    axum::http::{HeaderMap, StatusCode},
    axum::response::Response,
    axum::routing::get,
    db::auth::{
        ClientKind, ConnectMembership, ConnectSchool, ConnectVerification, exchange_connect_grant,
        redeem_connect_ticket, request_sign_in_code, sign_in_code_status, verify_connect_code,
    },
    domain::Role,
    domain::auth::{
        CODE_MAX_ATTEMPTS, CODE_RESEND_AFTER_SECONDS, CODE_VALIDITY_MINUTES,
        SESSION_COOKIE_MAX_AGE_SECONDS,
    },
    i18n::{Args, Lang, Translator},
    std::collections::HashMap,
};

pub fn routes() -> Router<Config> {
    let router = Router::new();
    #[cfg(not(feature = "demo"))]
    let router = router
        .route("/connect", get(email_page).post(email_submit))
        .route("/connect/code", get(code_page).post(code_submit))
        .route("/connect/schools", get(redirect_to_connect))
        .route("/connect/handoff", get(redirect_to_connect).post(handoff_submit))
        .route("/connect/enter", get(enter_get).post(enter_post));
    router
}

#[cfg(not(feature = "demo"))]
fn resolve_lang(explicit: Option<&str>, headers: &HeaderMap) -> Lang {
    explicit
        .and_then(Lang::parse)
        .unwrap_or_else(|| accept_language(headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok())))
}

#[cfg(not(feature = "demo"))]
fn translator(lang: Lang) -> Translator {
    Translator::new(lang, DigitSystem::Latn)
}

#[cfg(not(feature = "demo"))]
fn home_href(lang: Lang) -> &'static str {
    match lang {
        Lang::Ar => "/",
        Lang::Fr => "/fr",
        Lang::En => "/en",
    }
}

#[cfg(not(feature = "demo"))]
fn connect_href(lang: Lang) -> &'static str {
    match lang {
        Lang::Ar => "/connect?lang=ar",
        Lang::Fr => "/connect?lang=fr",
        Lang::En => "/connect?lang=en",
    }
}

#[cfg(not(feature = "demo"))]
fn lang_suffix(lang: Lang) -> &'static str {
    match lang {
        Lang::Ar => "&lang=ar",
        Lang::Fr => "&lang=fr",
        Lang::En => "&lang=en",
    }
}

#[cfg(not(feature = "demo"))]
fn school_host_label(services: &Services, slug: &str) -> String {
    match services.settings.app_origin.zone() {
        Some((zone, true)) => format!("{slug}.{zone}"),
        _ => services
            .settings
            .app_origin
            .base()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_owned(),
    }
}

#[cfg(not(feature = "demo"))]
#[derive(Template)]
#[template(path = "connect/email.html")]
struct EmailPage {
    layout: Layout,
    tr: Translator,
    lang: &'static str,
    home_href: &'static str,
    back_label: String,
    lang_group_label: String,
    email: String,
    error: String,
}

#[cfg(not(feature = "demo"))]
#[derive(Template)]
#[template(path = "connect/code.html")]
struct CodePage {
    layout: Layout,
    tr: Translator,
    lang: &'static str,
    home_href: &'static str,
    back_label: String,
    email: String,
    intro: String,
    error: String,
    locked: bool,
    locked_message: String,
    change_href: String,
    resend_notice: String,
    wait: String,
    cooldown: u32,
}

#[cfg(not(feature = "demo"))]
struct SchoolOption {
    slug: String,
    name: String,
    summary: String,
    host: String,
    palette_id: String,
}

#[cfg(not(feature = "demo"))]
#[derive(Template)]
#[template(path = "connect/schools.html")]
struct SchoolsPage {
    layout: Layout,
    tr: Translator,
    lang: &'static str,
    home_href: &'static str,
    back_label: String,
    grant: String,
    schools: Vec<SchoolOption>,
}

#[cfg(not(feature = "demo"))]
#[derive(Template)]
#[template(path = "connect/handoff.html")]
struct HandoffPage {
    layout: Layout,
    tr: Translator,
    home_href: &'static str,
    back_label: String,
    school_name: String,
    school_slug: String,
    school_host: String,
    palette_id: String,
    message: String,
    action: String,
    ticket: String,
}

#[cfg(not(feature = "demo"))]
#[derive(Template)]
#[template(path = "connect/empty.html")]
struct EmptyPage {
    layout: Layout,
    tr: Translator,
    home_href: &'static str,
    back_label: String,
    connect_href: &'static str,
    email: String,
}

#[cfg(not(feature = "demo"))]
#[derive(Template)]
#[template(path = "connect/expired.html")]
struct ExpiredPage {
    layout: Layout,
    tr: Translator,
    home_href: &'static str,
    back_label: String,
    connect_href: &'static str,
}

#[cfg(not(feature = "demo"))]
fn email_form(headers: &HeaderMap, lang: Lang, email: &str, error: &str, status: StatusCode) -> Result<Response, Problem> {
    let tr = translator(lang);
    let page = EmailPage {
        layout: layout_public(tr, tr.t("connect-title")),
        tr,
        lang: lang.code(),
        home_href: home_href(lang),
        back_label: tr.t("connect-back-home"),
        lang_group_label: tr.t("vitrine-lang-group"),
        email: email.to_string(),
        error: error.to_string(),
    };
    Ok(no_store(render(status, &page, headers)?))
}

#[cfg(not(feature = "demo"))]
fn code_form(
    headers: &HeaderMap,
    lang: Lang,
    email: &str,
    error: String,
    locked: bool,
    status: StatusCode,
    cooldown: u32,
) -> Result<Response, Problem> {
    let tr = translator(lang);
    let page = CodePage {
        layout: layout_public(tr, tr.t("connect-code-title")),
        tr,
        lang: lang.code(),
        home_href: home_href(lang),
        back_label: tr.t("connect-back-home"),
        email: email.to_string(),
        intro: if status == StatusCode::TOO_MANY_REQUESTS {
            tr.t("problem-rate-limited")
        } else {
            tr.t_args("connect-code-intro", &Args::new().num("count", CODE_VALIDITY_MINUTES))
        },
        error,
        locked,
        locked_message: if locked { tr.t("problem-code-locked") } else { String::new() },
        change_href: format!("/connect?email={}{}", url_encode(email), lang_suffix(lang)),
        resend_notice: if cooldown > 0 && status.is_success() {
            tr.t("sign-in-code-requested")
        } else {
            String::new()
        },
        wait: if cooldown > 0 {
            tr.t_args("sign-in-code-resend-wait", &Args::new().num("count", i64::from(cooldown)))
        } else {
            String::new()
        },
        cooldown,
    };
    Ok(no_store(render(status, &page, headers)?))
}

#[cfg(not(feature = "demo"))]
fn render_handoff(
    headers: &HeaderMap,
    services: &Services,
    lang: Lang,
    school: &ConnectSchool,
    ticket: &Token,
) -> Result<Response, Problem> {
    let tr = translator(lang);
    let school_name = display_name_for(lang, Some(&school.school_name_ar), school.school_name_latin.as_deref());
    let school_host = school_host_label(services, &school.school_slug);
    let origin = services.settings.app_origin.for_school(&school.school_slug);
    let cross_origin = origin != services.settings.app_origin.base();
    let action = if cross_origin {
        format!("{}/connect/enter", origin.trim_end_matches('/'))
    } else {
        "/connect/enter".to_string()
    };
    let message = tr.t_args("connect-handoff-body", &Args::new().str("school", school_name.clone()));
    let page = HandoffPage {
        layout: layout_public(tr, tr.t("connect-handoff-title")),
        tr,
        home_href: home_href(lang),
        back_label: tr.t("connect-back-home"),
        school_name,
        school_slug: school.school_slug.clone(),
        school_host,
        palette_id: school.palette_id.clone(),
        message,
        action,
        ticket: ticket.encode(),
    };
    let nonce = page.layout.nonce.clone();
    let mut response = no_store(render(StatusCode::OK, &page, headers)?);
    if cross_origin {
        let policy = content_security_policy(&nonce)
            .replace("form-action 'self'", &format!("form-action 'self' {}", origin.trim_end_matches('/')));
        if let Ok(value) = HeaderValue::from_str(&policy) {
            response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, value);
        }
    }
    Ok(response)
}

#[cfg(not(feature = "demo"))]
fn group_schools(lang: Lang, tr: Translator, services: &Services, memberships: &[ConnectMembership]) -> Vec<SchoolOption> {
    let mut out: Vec<SchoolOption> = Vec::new();
    let mut roles_by_slug: HashMap<String, (Vec<String>, String)> = HashMap::new();
    for m in memberships {
        let role_label = Role::parse(&m.role)
            .map(|r| role_title(tr, r, m.person_form_of_address.as_deref()))
            .unwrap_or_else(|| m.role.clone());
        let person = display_name_for(lang, m.person_name_ar.as_deref(), m.person_name_latin.as_deref());
        let entry = roles_by_slug.entry(m.school.school_slug.clone()).or_insert_with(|| {
            out.push(SchoolOption {
                slug: m.school.school_slug.clone(),
                name: display_name_for(lang, Some(&m.school.school_name_ar), m.school.school_name_latin.as_deref()),
                summary: String::new(),
                host: school_host_label(services, &m.school.school_slug),
                palette_id: m.school.palette_id.clone(),
            });
            (Vec::new(), person)
        });
        if !entry.0.contains(&role_label) {
            entry.0.push(role_label);
        }
    }
    for opt in &mut out {
        if let Some((roles, person)) = roles_by_slug.remove(&opt.slug) {
            let role_text = roles.join(" · ");
            opt.summary = if person.is_empty() { role_text } else { format!("{role_text} · {person}") };
        }
    }
    out
}

#[cfg(not(feature = "demo"))]
async fn redirect_to_connect(Query(query): Query<HashMap<String, String>>, headers: HeaderMap) -> Response {
    let lang = resolve_lang(query.get("lang").map(String::as_str), &headers);
    no_store(see_other(connect_href(lang)))
}

#[cfg(not(feature = "demo"))]
async fn email_page(headers: HeaderMap, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let lang = resolve_lang(query.get("lang").map(String::as_str), &headers);
    let email = query.get("email").map(String::as_str).unwrap_or_default();
    email_form(&headers, lang, email, "", StatusCode::OK)
}

#[cfg(not(feature = "demo"))]
async fn email_submit(
    headers: HeaderMap,
    State(config): State<Config>,
    db: Option<Extension<Db>>,
    services: Option<Extension<Services>>,
    review: Option<Extension<ReviewSignIn>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let lang = resolve_lang(form.get("lang"), &headers);
    let tr = translator(lang);
    let raw = form.text("email");
    let Some(email) = normalise_email(&raw) else {
        return email_form(&headers, lang, &raw, &tr.t("validation-email-invalid"), StatusCode::UNPROCESSABLE_ENTITY);
    };
    let (Some(Extension(db)), Some(Extension(services))) = (db, services) else {
        return Err(Problem::new(ProblemCode::Internal, Surface::Web, tr).with_cause("connect requires DB and services"));
    };
    if !services.code_limiter.allow(&format!("code:{}", client_key(&headers))).await {
        if form.get("resend") == Some("1") {
            let mut response = code_form(&headers, lang, &email, String::new(), false, StatusCode::TOO_MANY_REQUESTS, CODE_RESEND_AFTER_SECONDS)?;
            response.headers_mut().insert(header::RETRY_AFTER, CODE_RESEND_AFTER_SECONDS.into());
            return Ok(response);
        }
        let mut p = Problem::new(ProblemCode::RateLimited, Surface::Web, tr);
        p.retry_after = Some(CODE_RESEND_AFTER_SECONDS);
        return Err(p);
    }

    // 036 FR-003: never issue a web code for the store reviewer account. Answer identically.
    let reviewer = review.is_some_and(|Extension(r)| r.is_reviewer(&email));
    let code = generate_code();
    let hmac = code_hmac(&services.settings.otp_pepper, &email, &code);
    let send = !reviewer && {
        let conn = db.lease().await.map_err(|_| Problem::new(ProblemCode::Internal, Surface::Web, tr))?;
        request_sign_in_code(&*conn, &email, &hmac)
            .await
            .map_err(|_| Problem::new(ProblemCode::Internal, Surface::Web, tr))?
    };
    let message = render_sign_in_code(
        &email,
        &code,
        CODE_VALIDITY_MINUTES,
        tr,
        None,
        services.settings.app_origin.base(),
    )
    .map_err(|e| Problem::new(ProblemCode::Internal, Surface::Web, tr).with_cause(e))?;
    if send {
        let mailer = services.mailer.clone();
        services
            .background
            .defer(Box::pin(async move {
                let _ = mailer.send(&message).await;
            }))
            .await;
    }
    let resent = if form.get("resend") == Some("1") {
        format!("&resent={}", (config.now_ms)() / 1000)
    } else {
        String::new()
    };
    Ok(no_store(see_other(&format!("/connect/code?email={}{}{resent}", url_encode(&email), lang_suffix(lang)))))
}

#[cfg(not(feature = "demo"))]
async fn code_page(
    headers: HeaderMap,
    State(config): State<Config>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let lang = resolve_lang(query.get("lang").map(String::as_str), &headers);
    let cooldown = query
        .get("resent")
        .and_then(|v| v.parse::<u64>().ok())
        .and_then(|sent| ((config.now_ms)() / 1000).checked_sub(sent))
        .map_or(0, |age| u64::from(CODE_RESEND_AFTER_SECONDS).saturating_sub(age) as u32);
    match query.get("email").and_then(|e| normalise_email(e)) {
        Some(email) => code_form(&headers, lang, &email, String::new(), false, StatusCode::OK, cooldown),
        None => Ok(no_store(see_other(connect_href(lang)))),
    }
}

#[cfg(not(feature = "demo"))]
async fn code_submit(
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    review: Option<Extension<ReviewSignIn>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let lang = resolve_lang(form.get("lang"), &headers);
    let tr = translator(lang);
    let Some(email) = normalise_email(&form.text("email")) else {
        return Ok(no_store(see_other(connect_href(lang))));
    };
    if review.is_some_and(|Extension(r)| r.is_reviewer(&email)) {
        return code_form(&headers, lang, &email, tr.t("problem-code-invalid"), false, StatusCode::BAD_REQUEST, 0);
    }
    let Some(code) = normalise_code(form.get("code").unwrap_or_default()) else {
        return code_form(&headers, lang, &email, tr.t("validation-code-format"), false, StatusCode::UNPROCESSABLE_ENTITY, 0);
    };

    let hmac = code_hmac(&services.settings.otp_pepper, &email, &code);
    let handoff = Token::generate();
    let internal = |e: db::Error| Problem::new(ProblemCode::Internal, Surface::Web, tr).with_cause(e);
    let conn = db.lease().await.map_err(internal)?;
    let outcome = verify_connect_code(&*conn, &email, &hmac, &handoff.hash())
        .await
        .map_err(internal)?;

    match outcome {
        ConnectVerification::Empty => {
            let page = EmptyPage {
                layout: layout_public(tr, tr.t("connect-empty-title")),
                tr,
                home_href: home_href(lang),
                back_label: tr.t("connect-back-home"),
                connect_href: connect_href(lang),
                email,
            };
            Ok(no_store(render(StatusCode::OK, &page, &headers)?))
        }
        ConnectVerification::Ticket { school, .. } => {
            render_handoff(&headers, &services, lang, &school, &handoff)
        }
        ConnectVerification::Grant { memberships } => {
            let schools = group_schools(lang, tr, &services, &memberships);
            let page = SchoolsPage {
                layout: layout_public(tr, tr.t("connect-choose-title")),
                tr,
                lang: lang.code(),
                home_href: home_href(lang),
                back_label: tr.t("connect-back-home"),
                grant: handoff.encode(),
                schools,
            };
            Ok(no_store(render(StatusCode::OK, &page, &headers)?))
        }
        ConnectVerification::Rejected => {
            let status = sign_in_code_status(&*conn, &email).await.map_err(internal)?;
            let (message, locked, http) = match status {
                Some(s) if s.attempts >= i16::from(CODE_MAX_ATTEMPTS) => {
                    (tr.t("problem-code-locked"), true, StatusCode::GONE)
                }
                Some(s) if s.expired && !s.consumed => (tr.t("problem-code-expired"), false, StatusCode::GONE),
                Some(s) if !s.consumed => {
                    let left = i64::from(CODE_MAX_ATTEMPTS) - i64::from(s.attempts);
                    let text = format!(
                        "{} {}",
                        tr.t("problem-code-invalid"),
                        tr.t_args("problem-code-attempts-left", &Args::new().num("count", left))
                    );
                    (text, false, StatusCode::BAD_REQUEST)
                }
                _ => (tr.t("problem-code-invalid"), false, StatusCode::BAD_REQUEST),
            };
            code_form(&headers, lang, &email, if locked { String::new() } else { message }, locked, http, 0)
        }
    }
}

#[cfg(not(feature = "demo"))]
fn expired_page(headers: &HeaderMap, lang: Lang) -> Result<Response, Problem> {
    let tr = translator(lang);
    let page = ExpiredPage {
        layout: layout_public(tr, tr.t("connect-expired-title")),
        tr,
        home_href: home_href(lang),
        back_label: tr.t("connect-back-home"),
        connect_href: connect_href(lang),
    };
    Ok(no_store(render(StatusCode::GONE, &page, headers)?))
}

#[cfg(not(feature = "demo"))]
async fn handoff_submit(
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let lang = resolve_lang(form.get("lang"), &headers);
    let tr = translator(lang);
    let Some(grant) = Token::parse(&form.text("grant")) else {
        return expired_page(&headers, lang);
    };
    let school_slug = form.text("school");
    if school_slug.is_empty() {
        return expired_page(&headers, lang);
    }
    let ticket = Token::generate();
    let internal = |e: db::Error| Problem::new(ProblemCode::Internal, Surface::Web, tr).with_cause(e);
    let conn = db.lease().await.map_err(internal)?;
    let Some(school) = exchange_connect_grant(&*conn, &grant.hash(), &school_slug, &ticket.hash())
        .await
        .map_err(internal)?
    else {
        return expired_page(&headers, lang);
    };
    render_handoff(&headers, &services, lang, &school, &ticket)
}

#[cfg(not(feature = "demo"))]
async fn enter_get(
    headers: HeaderMap,
    host: Option<Extension<SchoolHost>>,
    services: Option<Extension<Services>>,
) -> Result<Response, Problem> {
    let tr = crate::http::translator_for(&headers);
    let school_hosts_enabled = services
        .as_ref()
        .and_then(|Extension(s)| s.settings.app_origin.zone())
        .is_some_and(|(_, enabled)| enabled);
    if school_hosts_enabled && host.is_none() {
        return Err(Problem::new(ProblemCode::NotFound, Surface::Web, tr));
    }
    Ok(no_store(see_other("/sign-in")))
}

#[cfg(not(feature = "demo"))]
async fn enter_post(
    headers: HeaderMap,
    host: Option<Extension<SchoolHost>>,
    db: Option<Extension<Db>>,
    services: Option<Extension<Services>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let tr = crate::http::translator_for(&headers);
    let school_hosts_enabled = services
        .as_ref()
        .and_then(|Extension(s)| s.settings.app_origin.zone())
        .is_some_and(|(_, enabled)| enabled);
    if school_hosts_enabled && host.is_none() {
        return Err(Problem::new(ProblemCode::NotFound, Surface::Web, tr));
    }
    let form = Form::parse(&body);
    let ticket = Token::parse(&form.text("ticket"))
        .ok_or_else(|| Problem::new(ProblemCode::Forbidden, Surface::Web, tr))?;
    let Some(Extension(db)) = db else {
        return Err(Problem::new(ProblemCode::Internal, Surface::Web, tr).with_cause("connect/enter requires DB"));
    };
    let school_slug = host
        .as_ref()
        .map(|Extension(h)| h.slug().to_string())
        .unwrap_or_else(|| form.text("school"));
    if school_slug.is_empty() {
        return Err(Problem::new(ProblemCode::Forbidden, Surface::Web, tr));
    }
    let session = Token::generate();
    let internal = |e: db::Error| Problem::new(ProblemCode::Internal, Surface::Web, tr).with_cause(e);
    let conn = db.lease().await.map_err(internal)?;
    let rows = redeem_connect_ticket(
        &*conn,
        &ticket.hash(),
        &school_slug,
        &session.hash(),
        ClientKind::Web,
        Some(&device_label(&headers)),
    )
    .await
    .map_err(internal)?;
    if rows.is_empty() {
        return Err(Problem::new(ProblemCode::Forbidden, Surface::Web, tr));
    }
    let cookie = session_cookie(&session, SESSION_COOKIE_MAX_AGE_SECONDS);
    let path = super::auth::landing(&rows);
    Ok(no_store(see_other_with_cookie(&path, &cookie)))
}
