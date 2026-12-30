//! Spreadsheet import, API (feature 002 T080; openapi `student-imports`): history, start a batch,
//! upload a chunk of canonical rows, analyse, preview the rows, decide, confirm, apply in chunks and
//! cancel. The same rules as the web pages: both call `crate::imports`.
//!
//! The client (Android, or the web island) has already read the file and mapped its columns; the
//! Worker validates and normalises each row in Rust and never parses a file. Director and
//! administrator only (403 otherwise).

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use i18n::Translator;
use serde_json::json;
use uuid::Uuid;

use super::students::{coded, invalid, limit_of};
use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::imports::{self, BatchIn, ChunkIn, ConfirmIn, DecisionsIn, Failure};
use crate::page::translator_for_actor;

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/student-imports";
    let one = format!("{base}/{{batchId}}");
    Router::new()
        .route(base, get(history).post(create))
        .route(&format!("{base}/print"), post(print))
        .route(&one, get(read))
        .route(&format!("{one}/chunks/{{chunkIndex}}"), put(chunk))
        .route(&format!("{one}/analyse"), post(analyse))
        .route(&format!("{one}/rows"), get(rows))
        .route(&format!("{one}/decisions"), post(decisions))
        .route(&format!("{one}/left-out"), get(left_out))
        .route(&format!("{one}/confirm"), post(confirm))
        .route(&format!("{one}/apply"), post(apply))
        .route(&format!("{one}/cancel"), post(cancel))
}

fn batch_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("batchId").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// What a refusal of `crate::imports` answers: the contract's coded problems (409, 422), a field
/// message per path (422), 403 and 404.
pub fn refusal(auth: &Auth, tr: Translator, failure: Failure) -> Result<Response, Problem> {
    match failure {
        Failure::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        Failure::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        Failure::Invalid(errors) => Err(invalid(auth, tr, &errors)),
        Failure::Coded(code) => Ok(coded(tr, code)),
        Failure::Db(e) => Err(auth.internal(e)),
    }
}

async fn history(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    match imports::history(&req).await {
        Ok(batches) => Ok(reply(StatusCode::OK, &json!({ "items": batches.iter().map(imports::batch_json).collect::<Vec<_>>() }))),
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn create(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let input: BatchIn = read_json(&headers, &body)?;
    match imports::start(&req, &input, (config.now_ms)()).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn read(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    match imports::get(&req, id).await {
        Ok(batch) => Ok(reply(StatusCode::OK, &imports::batch_json(&batch))),
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn chunk(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let index: i64 = params.get("chunkIndex").and_then(|p| p.parse().ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let input: ChunkIn = read_json(&headers, &body)?;
    match imports::stage(&req, id, index, &input).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn analyse(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    match imports::analyse(&req, id).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

/// `GET …/left-out`: the web's CSV of the rows that will not be created; `409 import_invalid_state`
/// once the batch is no longer in preview.
async fn left_out(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    match imports::left_out_csv(&req, tr, id).await {
        Ok(Some(csv)) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(imports::csv_response(csv))
        }
        Ok(None) => refusal(&auth, tr, Failure::Coded(crate::students::Code::ImportInvalidState)),
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn rows(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let bad = |field: &str| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.translator = tr;
        p.errors.insert(field.to_string(), tr.t("validation-choice-invalid"));
        p
    };
    let filter = imports::filter_of(query.get("filter").map(String::as_str)).ok_or_else(|| bad("filter"))?;
    let after: i32 = match query.get("cursor").filter(|c| !c.is_empty()) {
        Some(c) => c.parse().map_err(|_| bad("cursor"))?,
        None => 0,
    };
    let limit = limit_of(&query).ok_or_else(|| bad("limit"))?.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err(bad("limit"));
    }
    match imports::row_page(&req, tr, id, filter, after, limit).await {
        Ok((items, next)) => Ok(reply(
            StatusCode::OK,
            &json!({ "items": items.iter().map(imports::row_json).collect::<Vec<_>>(), "next_cursor": next.map(|n| n.to_string()) }),
        )),
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn decisions(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let input: DecisionsIn = read_json(&headers, &body)?;
    match imports::decide(&req, id, &input).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn confirm(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let input: ConfirmIn = if body.is_empty() { ConfirmIn::default() } else { read_json(&headers, &body)? };
    match imports::confirm(&req, id, input.skip_errors.unwrap_or(false)).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn apply(auth: Auth, Extension(db): Extension<Db>, log: Option<Extension<crate::obs::Logger>>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let result = match log {
        Some(Extension(log)) => imports::apply_logged(&req, id, &log).await,
        None => imports::apply(&req, id, 0).await,
    };
    match result {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            crate::obs::biz(crate::obs::BizEvent::ImportApplied, None, 1);
            Ok(reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn cancel(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    match imports::cancel(&req, id).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::students::import::print_imports(req, &auth, &services, &form).await
}
