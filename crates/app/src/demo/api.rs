//! The demo operations of the Android app (feature 010 T021, T031; `contracts/openapi.yaml`). Demo
//! builds only; every other build answers 404.
//!
//! - `GET /api/v1/demo/personas`: the roles a visitor can enter as, and whether the visit named by
//!   `X-Demo-Visit` still has its copy.
//! - `POST /api/v1/demo/enter`: `{persona}`; makes the copy on a first visit (no `X-Demo-Visit`) and
//!   returns a session token to use as `Authorization: Bearer`, exactly like 001's code sign-in.
//! - `POST /api/v1/demo/role`: another persona of the same copy; the previous session is revoked.
//! - `GET /api/v1/demo/mailbox`: the copy's demo mailbox (see [`super::mailbox`]).
//! - `POST /api/v1/demo/start-over`: erases the copy and makes a fresh one as the same persona (the
//!   body's `persona`, else the persona of the presented session).
//!
//! Errors are RFC 9457 problem details with the codes `demo_busy`, `demo_rate_limited`,
//! `demo_copy_ended` and `demo_unknown_persona`.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use domain::Role;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    PERSONAS, PeerAddress, Settings, address, persona_of_email, school_today, visit_token,
};
use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::{Token, session_token};
use crate::demo::entrance::language;
use crate::http::{Db, Problem, ProblemCode, Surface, translator_for};
use crate::page::display_name;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/demo/personas", get(personas))
        .route("/api/v1/demo/enter", post(enter))
        .route("/api/v1/demo/role", post(role))
        .route("/api/v1/demo/start-over", post(start_over))
        .route("/api/v1/demo/mailbox", get(super::mailbox::api))
}

fn internal(headers: &HeaderMap, cause: impl std::fmt::Display) -> Problem {
    Problem::new(ProblemCode::Internal, Surface::Api, translator_for(headers)).with_cause(cause)
}

/// A refusal of the database as problem details.
fn refusal(headers: &HeaderMap, error: db::demo::DemoError) -> Response {
    use db::demo::DemoError;
    let (status, message) = match error {
        DemoError::Busy => (StatusCode::TOO_MANY_REQUESTS, "demo-entrance-busy"),
        DemoError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "demo-entrance-limited"),
        DemoError::CopyEnded => (StatusCode::CONFLICT, "demo-entrance-ended"),
        DemoError::UnknownPersona => (StatusCode::UNPROCESSABLE_ENTITY, "demo-entrance-unknown"),
        DemoError::Db(e) => return internal(headers, e).into_response(),
    };
    let tr = translator_for(headers);
    let body = json!({ "type": "about:blank", "title": tr.t(message), "status": status.as_u16(), "code": error.code() });
    let mut response = (status, body.to_string()).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("application/problem+json"),
    );
    response
}

async fn personas(headers: HeaderMap, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let tr = i18n::Translator::new(language(&headers, None), arabic::DigitSystem::Latn);
    let visit = visit_token(&headers, true);
    let conn = db.lease().await.map_err(|e| internal(&headers, e))?;
    let hash = visit.as_ref().map(Token::hash);
    let rows = db::demo::personas(&*conn, hash.as_ref().map(|h| h.as_slice()))
        .await
        .map_err(|e| internal(&headers, e))?;
    let has_copy = rows.first().is_some_and(|p| p.has_copy);
    let personas: Vec<Value> = rows
        .iter()
        .map(|p| {
            let name = if tr.lang == i18n::Lang::Ar {
                display_name(p.name_ar.as_deref(), p.name_latin.as_deref())
            } else {
                display_name(p.name_latin.as_deref(), p.name_ar.as_deref())
            };
            json!({
                "key": p.key,
                "name": name,
                "role": Role::parse(&p.role).map_or_else(String::new, |r| tr.t(r.message_key())),
                "description": tr.t(&format!("demo-persona-{}-line", p.key)),
                "try": super::try_list::for_persona(&p.key)
                    .iter()
                    .map(|s| json!({ "title": super::try_list::title(tr, s), "path": super::try_list::template_path(&p.key, s) }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(reply(
        StatusCode::OK,
        &json!({ "has_copy": has_copy, "personas": personas }),
    ))
}

#[derive(Deserialize)]
struct PersonaBody {
    #[serde(default)]
    persona: String,
    #[serde(default)]
    client: crate::api::auth::ApiClient,
}

fn session(visit: &Token, session: &Token, entered: &db::demo::Entered, persona: &str) -> Response {
    reply(
        StatusCode::OK,
        &json!({
            "session_token": session.encode(),
            "visit_token": visit.encode(),
            "membership_id": entered.membership_id,
            "persona": persona,
        }),
    )
}

async fn sign_in(
    conn: &db::tokio_postgres::Client,
    visit: &Token,
    persona: &str,
    client: crate::api::auth::ApiClient,
) -> Result<Response, db::demo::DemoError> {
    let token = Token::generate();
    // An app's User-Agent is not a browser: the browser label would read "web" (001 FR-010a).
    let entered = db::demo::enter(
        conn,
        &visit.hash(),
        persona,
        &token.hash(),
        client.into(),
        None,
    )
    .await?;
    Ok(session(visit, &token, &entered, persona))
}

async fn enter(
    State(config): State<Config>,
    parts: Parts,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let headers = &parts.headers;
    let request: PersonaBody = read_json(headers, &body)?;
    let conn = db.lease().await.map_err(|e| internal(headers, e))?;
    let settings = parts
        .extensions
        .get::<Settings>()
        .copied()
        .unwrap_or_default();
    let (visit, fresh) = match visit_token(headers, true) {
        Some(t) => (t, false),
        None => (Token::generate(), true),
    };
    if !PERSONAS.contains(&request.persona.as_str()) {
        return Ok(refusal(headers, db::demo::DemoError::UnknownPersona));
    }
    if fresh {
        let made = db::demo::new_copy(
            &*conn,
            &visit.hash(),
            &address(headers, parts.extensions.get::<PeerAddress>()),
            school_today((config.now_ms)()),
            settings.max_copies,
            settings.copies_per_hour,
        )
        .await;
        if let Err(e) = made {
            return Ok(refusal(headers, e));
        }
    }
    Ok(sign_in(&conn, &visit, &request.persona, request.client)
        .await
        .unwrap_or_else(|e| refusal(headers, e)))
}

async fn role(
    parts: Parts,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let headers = &parts.headers;
    let request: PersonaBody = read_json(headers, &body)?;
    let Some(visit) = visit_token(headers, true) else {
        return Ok(refusal(headers, db::demo::DemoError::CopyEnded));
    };
    let conn = db.lease().await.map_err(|e| internal(headers, e))?;
    Ok(sign_in(&conn, &visit, &request.persona, request.client)
        .await
        .unwrap_or_else(|e| refusal(headers, e)))
}

async fn start_over(
    State(config): State<Config>,
    parts: Parts,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let headers = &parts.headers;
    let requested: PersonaBody = if body.is_empty() {
        PersonaBody {
            persona: String::new(),
            client: Default::default(),
        }
    } else {
        read_json(headers, &body)?
    };
    let Some(visit) = visit_token(headers, true) else {
        return Ok(refusal(headers, db::demo::DemoError::CopyEnded));
    };
    let conn = db.lease().await.map_err(|e| internal(headers, e))?;
    let settings = parts
        .extensions
        .get::<Settings>()
        .copied()
        .unwrap_or_default();
    // The same persona: the one asked for, else the one of the session presented.
    let persona = if requested.persona.is_empty() {
        let token = session_token(&parts, Surface::Api);
        let account = match &token {
            Some(t) => db::account::my_account(&*conn, &t.hash())
                .await
                .map_err(|e| internal(headers, e))?,
            None => None,
        };
        account
            .and_then(|a| persona_of_email(&a.email))
            .map(str::to_string)
    } else {
        Some(requested.persona)
    };
    let Some(persona) = persona.filter(|p| PERSONAS.contains(&p.as_str())) else {
        return Ok(refusal(headers, db::demo::DemoError::UnknownPersona));
    };
    let made = db::demo::start_over(
        &*conn,
        &visit.hash(),
        &address(headers, parts.extensions.get::<PeerAddress>()),
        school_today((config.now_ms)()),
        settings.copies_per_hour,
    )
    .await;
    if let Err(e) = made {
        return Ok(refusal(headers, e));
    }
    Ok(sign_in(&conn, &visit, &persona, requested.client)
        .await
        .unwrap_or_else(|e| refusal(headers, e)))
}
