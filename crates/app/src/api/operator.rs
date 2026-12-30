//! Operator access for the phone apps (feature 053 T028; contracts/http.md). An access is opened on
//! the console; here the operator lists the open ones, picks who to be and gets a session bound to
//! that membership, which the apps then use like any other. Its token cannot reach these routes.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::operator_access::{self, OpenAccess};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::account::Session;
use crate::api::auth::ApiClient;
use crate::api::{read_json, reply};
use crate::auth::Token;
use crate::http::{Db, Lease, Problem, ProblemCode};
use crate::page::display_name;
use crate::services::Services;

pub fn routes() -> Router<Config> {
    let one = "/api/v1/operator/accesses/{accessId}";
    Router::new()
        .route("/api/v1/operator/accesses", get(accesses))
        .route(&format!("{one}/members"), get(members))
        .route(&format!("{one}/sessions"), post(enter))
        .route(&format!("{one}/end"), post(end))
}

/// The open accesses of the operator behind the session; 403 for anyone else.
async fn mine(session: &Session, conn: &mut Lease) -> Result<Vec<OpenAccess>, Problem> {
    let hash = session.token.hash();
    if !db::operator::is_operator(conn, &hash).await.map_err(|e| session.internal(e))? {
        return Err(session.problem(ProblemCode::Forbidden));
    }
    operator_access::mine(&**conn, &hash).await.map_err(|e| session.internal(e))
}

async fn open(session: &Session, conn: &mut Lease, params: &HashMap<String, String>) -> Result<OpenAccess, Problem> {
    let id = params.get("accessId").and_then(|v| Uuid::parse_str(v).ok());
    mine(session, conn)
        .await?
        .into_iter()
        .find(|a| Some(a.access_id) == id)
        .ok_or_else(|| session.problem(ProblemCode::NotFound))
}

async fn accesses(session: Session, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let list = mine(&session, &mut conn).await?;
    let body = list
        .iter()
        .map(|a| {
            json!({
                "access_id": a.access_id,
                "school_id": a.school_id,
                "school_slug": a.school_slug,
                "school_name_ar": a.school_name_ar,
                "school_name_latin": a.school_name_latin,
                "level": a.level.as_str(),
                "reason": a.reason,
                "opened_at": a.opened_at.to_rfc3339(),
            })
        })
        .collect();
    Ok(reply(StatusCode::OK, &Value::Array(body)))
}

async fn members(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let access = open(&session, &mut conn, &params).await?;
    let search = query.get("q").map(|q| db::persons::name_search(Some(q), None).trim().to_string()).filter(|q| !q.is_empty());
    let role = query.get("role").and_then(|r| domain::Role::parse(r));
    let found = operator_access::members(&*conn, &session.token.hash(), access.access_id, search.as_deref(), role.map(domain::Role::as_str))
        .await
        .map_err(|e| session.internal(e))?;
    let body = found
        .into_iter()
        .map(|m| {
            json!({
                "membership_id": m.membership_id,
                "name": display_name(m.name_ar.as_deref(), m.name_latin.as_deref()),
                "role": m.role,
                "status": m.status,
                "has_account": m.has_account,
            })
        })
        .collect();
    Ok(reply(StatusCode::OK, &Value::Array(body)))
}

#[derive(Deserialize)]
struct EnterBody {
    /// Left out to enter as "Manbitna support".
    #[serde(default)]
    membership_id: Option<Uuid>,
    #[serde(default)]
    client: ApiClient,
}

async fn enter(
    session: Session,
    headers: HeaderMap,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request: EnterBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let access = open(&session, &mut conn, &params).await?;
    let (ticket, token) = (Token::generate(), Token::generate());
    operator_access::create_ticket(&*conn, &session.token.hash(), access.access_id, request.membership_id, &ticket.hash())
        .await
        .map_err(|e| {
            // The database says 42501 for a membership that is not this school's.
            let cause = e.to_string();
            if cause.ends_with("(42501)") { session.problem(ProblemCode::NotFound) } else { session.internal(cause) }
        })?;
    let client = match request.client {
        ApiClient::Android => "android",
        ApiClient::Ios => "ios",
    };
    let entered = operator_access::redeem_ticket(&*conn, &ticket.hash(), &token.hash(), client)
        .await
        .map_err(|e| session.internal(e))?
        .ok_or_else(|| session.problem(ProblemCode::Forbidden))?;
    Ok(reply(
        StatusCode::CREATED,
        &json!({
            "token": token.encode(),
            "membership_id": entered.membership_id,
            "school_slug": entered.school_slug,
            "role": entered.role,
        }),
    ))
}

async fn end(
    State(config): State<Config>,
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let access = open(&session, &mut conn, &params).await?;
    operator_access::end(&*conn, access.access_id, Some(&session.token.hash()))
        .await
        .map_err(|e| session.internal(e))?;
    crate::obs::biz(crate::obs::BizEvent::OperatorAccessEnded, None, 1);
    drop(conn);
    crate::operator_notices::send_soon(db, &services, access.school_id, (config.now_ms)()).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
