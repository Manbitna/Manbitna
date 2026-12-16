//! API sign-in (feature 001 T043; openapi `/auth/*`; FR-008, FR-009, FR-010).
//!
//! The same rules as the web pages, answered as JSON. A request for a code always answers 202, with
//! the same body whether or not the address has an account. A verified code or an accepted
//! invitation returns a session token (shown once; the database keeps its hash) and the person's
//! memberships. Single sign-out ends only the presented session (`app.sign_out`); sign-out-all
//! ends every session of the account (`app.revoke_sessions`, audited in the school, or
//! `app.sign_out_all` for a session with no membership).

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use db::auth::{ClientKind, sign_in_code_status, verify_sign_in_code};
use db::context::MembershipChoice;
use domain::Role;
use domain::auth::{
    CODE_MAX_ATTEMPTS, CODE_RESEND_AFTER_SECONDS, CODE_VALIDITY_MINUTES, session_expires_at,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::Config;
use crate::account::Session;
use crate::api::{logo_url, palette_json, problem, read_json, reply, validation};
use crate::auth::{Token, session_token};
use crate::code::{code_hmac, generate_code, normalise_code, normalise_email};
use crate::http::{Db, Problem, ProblemCode, Surface, translator_for, uuid_v7};
use crate::mail::render_sign_in_code;
use crate::page::display_name;
use crate::services::Services;
use crate::web::client_key;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/auth/code/request", post(code_request))
        .route("/api/v1/auth/code/verify", post(code_verify))
        .route("/api/v1/auth/invitations/accept", post(accept))
        .route("/api/v1/auth/sign-out", post(sign_out))
        .route("/api/v1/auth/sign-out-all", post(sign_out_all))
        .route("/api/v1/auth/sessions", get(list_sessions))
        .route(
            "/api/v1/auth/mcp-tokens",
            get(list_mcp_tokens).post(create_mcp_token),
        )
        .route(
            "/api/v1/auth/mcp-tokens/{tokenId}/revoke",
            post(revoke_mcp_token),
        )
}

/// openapi `MembershipSummary` of a usable membership; `None` for the empty row of an account
/// with no membership.
pub fn membership_summary(m: &MembershipChoice) -> Option<Value> {
    let role = m.role.as_deref().and_then(Role::parse)?;
    Some(json!({
        "membership_id": m.membership_id?,
        "role": role.as_str(),
        "person_name": display_name(m.person_name_ar.as_deref(), m.person_name_latin.as_deref()),
        "school": {
            "school_id": m.school_id?,
            "slug": m.school_slug,
            "name_ar": m.school_name_ar,
            "name_latin": m.school_name_latin,
            "logo_url": logo_url(None),
            "palette": palette_json(m.palette_id.as_deref().unwrap_or_default()),
            "typeface": m.typeface,
        },
    }))
}

fn session_response(
    token: &Token,
    now_ms: u64,
    rows: &[MembershipChoice],
    invited: Option<uuid::Uuid>,
) -> Response {
    let now = DateTime::<Utc>::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0))
        .unwrap_or_default();
    let mut body = json!({
        "token": token.encode(),
        "expires_at": session_expires_at(now).to_rfc3339(),
        "memberships": rows.iter().filter_map(membership_summary).collect::<Vec<_>>(),
    });
    if let Some(id) = invited {
        body["invited_membership_id"] = json!(id);
    }
    reply(StatusCode::OK, &body)
}

#[derive(Deserialize)]
struct CodeRequest {
    email: String,
}

async fn code_request(
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let tr = translator_for(&headers);
    let request: CodeRequest = read_json(&headers, &body)?;
    let Some(email) = normalise_email(&request.email) else {
        return Err(validation(
            &headers,
            &[("email", tr.t("validation-email-invalid"))],
        ));
    };
    if !services
        .code_limiter
        .allow(&format!("code:{}", client_key(&headers)))
        .await
    {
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
    let message = render_sign_in_code(
        &email,
        &code,
        CODE_VALIDITY_MINUTES,
        tr,
        None,
        services.settings.app_origin.base(),
    )
    .map_err(|e| problem(ProblemCode::Internal, &headers).with_cause(e))?;
    if send {
        let mailer = services.mailer.clone();
        services
            .background
            .defer(Box::pin(async move {
                let _ = mailer.send(&message).await;
            }))
            .await;
    }
    Ok(reply(
        StatusCode::ACCEPTED,
        &json!({ "resend_after_seconds": CODE_RESEND_AFTER_SECONDS }),
    ))
}

#[derive(Deserialize)]
struct CodeVerify {
    email: String,
    code: String,
    #[serde(default)]
    device_label: String,
    #[serde(default)]
    client: ApiClient,
}

/// The app a JSON API session is for. Builds that predate the field are Android.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ApiClient {
    #[default]
    Android,
    Ios,
}

impl From<ApiClient> for ClientKind {
    fn from(client: ApiClient) -> Self {
        match client {
            ApiClient::Android => ClientKind::Android,
            ApiClient::Ios => ClientKind::Ios,
        }
    }
}

fn device(label: &str) -> Option<String> {
    Some(
        label
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect::<String>(),
    )
    .filter(|l| !l.trim().is_empty())
}

async fn code_verify(
    headers: HeaderMap,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let tr = translator_for(&headers);
    let request: CodeVerify = read_json(&headers, &body)?;
    let Some(email) = normalise_email(&request.email) else {
        return Err(problem(ProblemCode::CodeInvalid, &headers));
    };
    let Some(code) = normalise_code(&request.code) else {
        return Err(validation(
            &headers,
            &[("code", tr.t("validation-code-format"))],
        ));
    };
    let hmac = code_hmac(&services.settings.otp_pepper, &email, &code);
    let token = Token::generate();
    let internal = |_| problem(ProblemCode::Internal, &headers);
    let conn = db.lease().await.map_err(internal)?;
    let rows = verify_sign_in_code(
        &*conn,
        &email,
        &hmac,
        &token.hash(),
        request.client.into(),
        device(&request.device_label).as_deref(),
    )
    .await
    .map_err(internal)?;
    if !rows.is_empty() {
        return Ok(session_response(&token, (config.now_ms)(), &rows, None));
    }
    // Why not: only an address that has a code says more than "wrong code", so an unknown address
    // and a wrong code look the same.
    let mut p = match sign_in_code_status(&*conn, &email)
        .await
        .map_err(internal)?
    {
        Some(s) if s.attempts >= i16::from(CODE_MAX_ATTEMPTS) => {
            problem(ProblemCode::CodeLocked, &headers)
        }
        Some(s) if s.expired && !s.consumed => problem(ProblemCode::CodeExpired, &headers),
        Some(s) if !s.consumed => {
            let mut p = problem(ProblemCode::CodeInvalid, &headers);
            p.attempts_left = Some(
                u32::try_from(i64::from(CODE_MAX_ATTEMPTS) - i64::from(s.attempts)).unwrap_or(0),
            );
            p
        }
        _ => problem(ProblemCode::CodeInvalid, &headers),
    };
    p.surface = Surface::Api;
    Err(p)
}

#[derive(Deserialize)]
struct InvitationAccept {
    token: String,
    #[serde(default)]
    device_label: String,
    #[serde(default)]
    client: ApiClient,
}

async fn accept(
    headers: HeaderMap,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request: InvitationAccept = read_json(&headers, &body)?;
    let Some(invitation) = Token::parse(&request.token) else {
        return Err(problem(ProblemCode::InvitationUnavailable, &headers));
    };
    let internal = |_| problem(ProblemCode::Internal, &headers);
    let conn = db.lease().await.map_err(internal)?;
    let hash = invitation.hash();
    let preview = db::auth::invitation_preview(&*conn, &hash, None)
        .await
        .map_err(internal)?
        .ok_or_else(|| problem(ProblemCode::InvitationUnavailable, &headers))?;
    let session = Token::generate();
    let rows = db::auth::accept_invitation(
        &*conn,
        &hash,
        &session.hash(),
        request.client.into(),
        device(&request.device_label).as_deref(),
    )
    .await
    .map_err(internal)?;
    if rows.is_empty() {
        return Err(problem(ProblemCode::InvitationUnavailable, &headers));
    }
    let invited = rows.iter().find_map(|row| {
        (row.school_slug.as_deref() == Some(preview.school_slug.as_str())
            && row.role.as_deref() == Some(preview.role.as_str()))
        .then_some(row.membership_id)
        .flatten()
    });
    Ok(session_response(
        &session,
        (config.now_ms)(),
        &rows,
        invited,
    ))
}

/// openapi `SessionList` (FR-010a): the live sessions of the caller's account only. The database
/// function returns neither a token nor its hash, and nothing here adds one.
async fn list_sessions(
    session: Session,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let sessions = db::account::my_sessions(&*conn, &session.token.hash())
        .await
        .map_err(|e| session.internal(e))?;
    if sessions.is_empty() {
        return Err(session.problem(ProblemCode::Unauthenticated));
    }
    let entries: Vec<Value> = sessions
        .iter()
        .map(|s| {
            let device_label = if s.client == "web" {
                Some(crate::web::browser_label(
                    s.device_label.as_deref().unwrap_or_default(),
                ))
                .filter(|l| l != "web")
            } else {
                s.device_label.clone()
            };
            let mut entry = json!({
                "session_id": s.session_id,
                "client": s.client,
                "created_at": s.created_at.to_rfc3339(),
                "last_seen_at": s.last_seen_at.to_rfc3339(),
                "is_current": s.is_current,
            });
            if let Some(label) = device_label.filter(|l| !l.is_empty()) {
                entry["device_label"] = json!(label);
            }
            entry
        })
        .collect();
    Ok(reply(StatusCode::OK, &json!({ "sessions": entries })))
}

async fn sign_out(parts: Parts, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    if let Some(token) = session_token(&parts, Surface::Api) {
        let conn = db
            .lease()
            .await
            .map_err(|_| problem(ProblemCode::Internal, &parts.headers))?;
        db::auth::sign_out(&*conn, &token.hash())
            .await
            .map_err(|_| problem(ProblemCode::Internal, &parts.headers))?;
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn sign_out_all(
    parts: Parts,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let internal = |_| problem(ProblemCode::Internal, &parts.headers);
    let Some(token) = session_token(&parts, Surface::Api) else {
        return Err(problem(ProblemCode::Unauthenticated, &parts.headers));
    };
    let hash = token.hash();
    let mut conn = db.lease().await.map_err(internal)?;
    let memberships = db::context::my_memberships(&*conn, &hash)
        .await
        .map_err(internal)?;
    if memberships.is_empty() {
        return Err(problem(ProblemCode::Unauthenticated, &parts.headers));
    }
    match memberships.iter().find_map(|m| m.membership_id) {
        Some(membership_id) => {
            // In the school of a membership, so that the function can audit it.
            let request = db::context::begin_request(
                &mut conn,
                &hash,
                membership_id,
                uuid_v7((config.now_ms)()),
            )
            .await
            .map_err(internal)?
            .ok_or_else(|| problem(ProblemCode::Unauthenticated, &parts.headers))?;
            db::auth::revoke_sessions(&request.tx, request.actor.account_id, "sign out all")
                .await
                .map_err(internal)?;
            request.commit().await.map_err(internal)?;
        }
        None => {
            db::auth::sign_out_all(&*conn, &hash)
                .await
                .map_err(internal)?;
        }
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
struct CreateMcpTokenRequest {
    membership_id: uuid::Uuid,
    label: String,
    #[serde(default = "default_mcp_token_days")]
    expires_in_days: i64,
}

fn default_mcp_token_days() -> i64 {
    90
}

#[derive(Deserialize, Default)]
struct RevokeMcpTokenRequest {
    #[serde(default)]
    reason: String,
}

async fn list_mcp_tokens(
    session: Session,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    if db::account::my_account(&*conn, &session.token.hash())
        .await
        .map_err(|e| session.internal(e))?
        .is_none()
    {
        return Err(session.problem(ProblemCode::Unauthenticated));
    }
    let tokens = db::mcp::list_tokens(&*conn, &session.token.hash())
        .await
        .map_err(|e| session.internal(e))?;
    let items: Vec<Value> = tokens
        .into_iter()
        .map(|t| {
            json!({
                "id": t.id,
                "membership_id": t.membership_id,
                "school_id": t.school_id,
                "school_slug": t.school_slug,
                "school_name_ar": t.school_name_ar,
                "label": t.label,
                "created_at": t.created_at.to_rfc3339(),
                "last_seen_at": t.last_seen_at.to_rfc3339(),
                "expires_at": t.expires_at.to_rfc3339(),
            })
        })
        .collect();
    Ok(reply(StatusCode::OK, &json!({ "tokens": items })))
}

async fn create_mcp_token(
    session: Session,
    headers: HeaderMap,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let req: CreateMcpTokenRequest = read_json(&headers, &body)?;
    let label = req.label.trim();
    let tr = session.translator;
    let mut errs: Vec<(&str, String)> = Vec::new();
    if label.is_empty() || label.chars().count() > 80 {
        errs.push(("label", tr.t("validation-mcp-token-label")));
    }
    if !(1..=365).contains(&req.expires_in_days) {
        errs.push(("expires_in_days", tr.t("validation-mcp-token-expiry")));
    }
    if !errs.is_empty() {
        return Err(validation(&headers, &errs));
    }

    let now = DateTime::<Utc>::from_timestamp_millis(i64::try_from((config.now_ms)()).unwrap_or(0))
        .filter(|d| d.timestamp() > 0)
        .unwrap_or_else(Utc::now);
    let expires_at = now + chrono::Duration::days(req.expires_in_days);
    let pat = Token::generate();
    let request_id = uuid_v7((config.now_ms)());

    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    if db::account::my_account(&*conn, &session.token.hash())
        .await
        .map_err(|e| session.internal(e))?
        .is_none()
    {
        return Err(session.problem(ProblemCode::Unauthenticated));
    }
    let Some(id) = db::mcp::create_token(
        &*conn,
        &session.token.hash(),
        req.membership_id,
        &pat.hash(),
        label,
        expires_at,
        request_id,
    )
    .await
    .map_err(|e| session.internal(e))?
    else {
        return Err(session.problem(ProblemCode::Forbidden));
    };

    Ok(reply(
        StatusCode::CREATED,
        &json!({
            "id": id,
            "token": pat.encode(),
            "membership_id": req.membership_id,
            "label": label,
            "expires_at": expires_at.to_rfc3339(),
        }),
    ))
}

async fn revoke_mcp_token(
    session: Session,
    headers: HeaderMap,
    Path(token_id): Path<uuid::Uuid>,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let req: RevokeMcpTokenRequest = if body.is_empty() {
        RevokeMcpTokenRequest::default()
    } else {
        read_json(&headers, &body)?
    };
    let request_id = uuid_v7((config.now_ms)());
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    if db::account::my_account(&*conn, &session.token.hash())
        .await
        .map_err(|e| session.internal(e))?
        .is_none()
    {
        return Err(session.problem(ProblemCode::Unauthenticated));
    }
    let revoked = db::mcp::revoke_token(
        &*conn,
        &session.token.hash(),
        token_id,
        req.reason.trim(),
        request_id,
    )
    .await
    .map_err(|e| session.internal(e))?;
    if !revoked {
        return Err(session.problem(ProblemCode::NotFound));
    }
    Ok(reply(StatusCode::OK, &json!({ "revoked": true })))
}
