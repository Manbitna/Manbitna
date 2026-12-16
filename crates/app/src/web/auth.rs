//! Sign-in pages (feature 001 T041, T043; FR-008, FR-009, FR-010; web-routes.md "Public pages").
//!
//! - `GET`/`POST /sign-in`: the email address. The answer is the same for an address that has an
//!   account and one that has not: both are sent to the code page. A code is made and emailed only
//!   when the database says the address can sign in.
//! - `GET`/`POST /sign-in/code`: the six digits (Arabic-Indic digits accepted). Success sets the
//!   session cookie and goes to the single home, or to `/choose` when there are several contexts.
//! - `GET`/`POST /account/sign-out`: ends this session only (`app.sign_out`).
//!
//! The code is never stored: the database keeps `HMAC-SHA256(pepper, email ‖ code)`.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::auth::{ClientKind, sign_in_code_status, verify_sign_in_code};
use db::context::MembershipChoice;
use domain::Role;
use domain::auth::{
    CODE_MAX_ATTEMPTS, CODE_RESEND_AFTER_SECONDS, CODE_VALIDITY_MINUTES,
    SESSION_COOKIE_MAX_AGE_SECONDS,
};
use i18n::{Args, Translator};

use crate::Config;
use crate::auth::{Token, clear_session_cookie, session_cookie, session_token};
use crate::code::{code_hmac, generate_code, normalise_code, normalise_email};
use crate::forms::{Form, url_encode};
use crate::http::{Db, Problem, ProblemCode, Surface, translator_for};
use crate::layout::Layout;
use crate::mail::render_sign_in_code;
use crate::page::{home_path, layout_public};
use crate::school_host::SchoolHost;
use crate::services::Services;
use crate::web::{
    client_key, device_label, no_store, problem, render, see_other, see_other_with_cookie,
};

pub fn routes() -> Router<Config> {
    let router = Router::new();
    // The demo serves its own entrance at `/` (010).
    #[cfg(not(feature = "demo"))]
    let router = router.route("/", get(root));
    router
        .route("/sign-in", get(sign_in_page).post(sign_in_submit))
        .route("/sign-in/code", get(code_page).post(code_submit))
        .route("/account/sign-out", get(sign_out_page).post(sign_out))
}

/// A school bookmark with a session resumes at the local role chooser.
#[cfg(not(feature = "demo"))]
async fn root(parts: Parts) -> Response {
    let local_session = parts.extensions.get::<SchoolHost>().is_some()
        && session_token(&parts, Surface::Web).is_some();
    no_store(see_other(if local_session {
        "/choose"
    } else {
        "/sign-in"
    }))
}

#[derive(Template)]
#[template(path = "auth/sign_in.html")]
struct SignInPage {
    layout: Layout,
    tr: Translator,
    email: String,
    error: String,
}

#[derive(Template)]
#[template(path = "auth/code.html")]
struct CodePage {
    layout: Layout,
    tr: Translator,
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

#[derive(Template)]
#[template(path = "auth/sign_out.html")]
struct SignOutPage {
    layout: Layout,
    tr: Translator,
    back_href: String,
}

fn sign_in_form(
    headers: &HeaderMap,
    email: &str,
    error: &str,
    status: StatusCode,
) -> Result<Response, Problem> {
    let tr = translator_for(headers);
    let page = SignInPage {
        layout: layout_public(tr, tr.t("sign-in-title")),
        tr,
        email: email.to_string(),
        error: error.to_string(),
    };
    Ok(no_store(render(status, &page, headers)?))
}

async fn sign_in_page(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let email = query.get("email").map(String::as_str).unwrap_or_default();
    sign_in_form(&headers, email, "", StatusCode::OK)
}

async fn sign_in_submit(
    headers: HeaderMap,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    school_host: Option<Extension<SchoolHost>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let tr = translator_for(&headers);
    let form = Form::parse(&body);
    let raw = form.text("email");
    let Some(email) = normalise_email(&raw) else {
        return sign_in_form(
            &headers,
            &raw,
            &tr.t("validation-email-invalid"),
            StatusCode::UNPROCESSABLE_ENTITY,
        );
    };
    // The per-IP limit depends on the client, not on the address: it reveals nothing about accounts.
    if !services
        .code_limiter
        .allow(&format!("code:{}", client_key(&headers)))
        .await
    {
        if form.get("resend") == Some("1") {
            let mut response = code_form(
                &headers,
                &email,
                String::new(),
                false,
                StatusCode::TOO_MANY_REQUESTS,
                CODE_RESEND_AFTER_SECONDS,
            )?;
            response.headers_mut().insert(
                axum::http::header::RETRY_AFTER,
                CODE_RESEND_AFTER_SECONDS.into(),
            );
            return Ok(response);
        }
        let mut p = problem(ProblemCode::RateLimited, &headers);
        p.retry_after = Some(CODE_RESEND_AFTER_SECONDS);
        return Err(p);
    }

    let code = generate_code();
    let hmac = code_hmac(&services.settings.otp_pepper, &email, &code);
    let send = {
        let conn = db
            .lease()
            .await
            .map_err(|_| problem(ProblemCode::Internal, &headers))?;
        db::auth::request_sign_in_code(&*conn, &email, &hmac)
            .await
            .map_err(|_| problem(ProblemCode::Internal, &headers))?
    };
    let school = school_host
        .as_ref()
        .and_then(|host| host.email_identity(&services.settings.app_origin));
    let message = render_sign_in_code(
        &email,
        &code,
        CODE_VALIDITY_MINUTES,
        tr,
        school.as_ref(),
        services.settings.app_origin.base(),
    )
    .map_err(|e| problem(ProblemCode::Internal, &headers).with_cause(e))?;
    if send {
        // A failed send is not reported: the answer must not depend on whether the address exists.
        // A person who got no email asks again.
        // Off the response path on the Worker, so the time taken does not tell the two cases apart.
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
    Ok(see_other(&format!(
        "/sign-in/code?email={}{resent}",
        url_encode(&email)
    )))
}

fn code_form(
    headers: &HeaderMap,
    email: &str,
    error: String,
    locked: bool,
    status: StatusCode,
    cooldown: u32,
) -> Result<Response, Problem> {
    let tr = translator_for(headers);
    let page = CodePage {
        layout: layout_public(tr, tr.t("sign-in-code-title")),
        tr,
        email: email.to_string(),
        intro: if status == StatusCode::TOO_MANY_REQUESTS {
            tr.t("problem-rate-limited")
        } else {
            tr.t_args(
                "sign-in-code-intro",
                &Args::new().num("count", CODE_VALIDITY_MINUTES),
            )
        },
        error,
        locked,
        locked_message: if locked {
            tr.t("problem-code-locked")
        } else {
            String::new()
        },
        change_href: format!("/sign-in?email={}", url_encode(email)),
        resend_notice: if cooldown > 0 && status.is_success() {
            tr.t("sign-in-code-requested")
        } else {
            String::new()
        },
        wait: if cooldown > 0 {
            tr.t_args(
                "sign-in-code-resend-wait",
                &Args::new().num("count", i64::from(cooldown)),
            )
        } else {
            String::new()
        },
        cooldown,
    };
    Ok(no_store(render(status, &page, headers)?))
}

async fn code_page(
    headers: HeaderMap,
    State(config): State<Config>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let cooldown = query
        .get("resent")
        .and_then(|v| v.parse::<u64>().ok())
        .and_then(|sent| ((config.now_ms)() / 1000).checked_sub(sent))
        .map_or(0, |age| {
            u64::from(CODE_RESEND_AFTER_SECONDS).saturating_sub(age) as u32
        });
    match query.get("email").and_then(|e| normalise_email(e)) {
        Some(email) => code_form(
            &headers,
            &email,
            String::new(),
            false,
            StatusCode::OK,
            cooldown,
        ),
        None => Ok(see_other("/sign-in")),
    }
}

/// Where a person lands after signing in: the home of the one context, or the chooser.
pub fn landing(memberships: &[MembershipChoice]) -> String {
    let usable: Vec<(&str, Role)> = memberships
        .iter()
        .filter(|m| m.membership_id.is_some())
        .filter_map(|m| {
            Some((
                m.school_slug.as_deref()?,
                m.role.as_deref().and_then(Role::parse)?,
            ))
        })
        .collect();
    match usable.as_slice() {
        [(slug, role)] => home_path(slug, *role),
        _ => "/choose".to_string(),
    }
}

async fn code_submit(
    headers: HeaderMap,
    host: Option<Extension<SchoolHost>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let tr = translator_for(&headers);
    let form = Form::parse(&body);
    let Some(email) = normalise_email(&form.text("email")) else {
        return Ok(see_other("/sign-in"));
    };
    let Some(code) = normalise_code(form.get("code").unwrap_or_default()) else {
        return code_form(
            &headers,
            &email,
            tr.t("validation-code-format"),
            false,
            StatusCode::UNPROCESSABLE_ENTITY,
            0,
        );
    };

    let hmac = code_hmac(&services.settings.otp_pepper, &email, &code);
    let token = Token::generate();
    let internal = |e: db::Error| problem(ProblemCode::Internal, &headers).with_cause(e);
    let conn = db.lease().await.map_err(internal)?;
    let mut rows = verify_sign_in_code(
        &*conn,
        &email,
        &hmac,
        &token.hash(),
        ClientKind::Web,
        Some(&device_label(&headers)),
    )
    .await
    .map_err(internal)?;
    if !rows.is_empty() {
        if let Some(Extension(host)) = host {
            rows.retain(|m| host.includes(m));
            if rows.is_empty() {
                db::auth::sign_out(&*conn, &token.hash())
                    .await
                    .map_err(internal)?;
                return Err(problem(ProblemCode::Forbidden, &headers));
            }
        }
        let cookie = session_cookie(&token, SESSION_COOKIE_MAX_AGE_SECONDS);
        let path = super::inbox::resume_link(&headers).unwrap_or_else(|| landing(&rows));
        return Ok(no_store(see_other_with_cookie(&path, &cookie)));
    }

    // The code did not work: say why, as far as the database knows.
    let status = sign_in_code_status(&*conn, &email)
        .await
        .map_err(internal)?;
    let (message, locked, http) = match status {
        Some(s) if s.attempts >= i16::from(CODE_MAX_ATTEMPTS) => {
            (tr.t("problem-code-locked"), true, StatusCode::GONE)
        }
        Some(s) if s.expired && !s.consumed => {
            (tr.t("problem-code-expired"), false, StatusCode::GONE)
        }
        Some(s) if !s.consumed => {
            let left = i64::from(CODE_MAX_ATTEMPTS) - i64::from(s.attempts);
            let text = format!(
                "{} {}",
                tr.t("problem-code-invalid"),
                tr.t_args(
                    "problem-code-attempts-left",
                    &Args::new().num("count", left)
                )
            );
            (text, false, StatusCode::BAD_REQUEST)
        }
        _ => (tr.t("problem-code-invalid"), false, StatusCode::BAD_REQUEST),
    };
    code_form(
        &headers,
        &email,
        if locked { String::new() } else { message },
        locked,
        http,
        0,
    )
}

async fn sign_out_page(parts: Parts, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let tr = translator_for(&parts.headers);
    let Some(token) = session_token(&parts, Surface::Web) else {
        return Ok(see_other("/sign-in"));
    };
    let back_href = {
        let conn = db
            .lease()
            .await
            .map_err(|_| problem(ProblemCode::Internal, &parts.headers))?;
        let mut memberships = db::context::my_memberships(&*conn, &token.hash())
            .await
            .map_err(|_| problem(ProblemCode::Internal, &parts.headers))?;
        if memberships.is_empty() {
            return Ok(see_other("/sign-in"));
        }
        if let Some(host) = parts.extensions.get::<SchoolHost>() {
            memberships.retain(|m| host.includes(m));
        }
        landing(&memberships)
    };
    let page = SignOutPage {
        layout: layout_public(tr, tr.t("action-sign-out")),
        tr,
        back_href,
    };
    Ok(no_store(render(StatusCode::OK, &page, &parts.headers)?))
}

/// Ends this session only; the person's other devices stay signed in (FR-010). The cookie is
/// cleared whether or not the session was still live.
async fn sign_out(parts: Parts, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    if let Some(token) = session_token(&parts, Surface::Web) {
        let conn = db
            .lease()
            .await
            .map_err(|_| problem(ProblemCode::Internal, &parts.headers))?;
        db::auth::sign_out(&*conn, &token.hash())
            .await
            .map_err(|_| problem(ProblemCode::Internal, &parts.headers))?;
    }
    Ok(no_store(see_other_with_cookie(
        "/sign-in",
        &clear_session_cookie(),
    )))
}
