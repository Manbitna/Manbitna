//! Student progress for the Android and iPhone apps (feature 029 FR-031; contracts/openapi.yaml of 029):
//! the report, the absences, the two maps and the printable report of one pupil, read only. Every
//! reader the web allows reads here, re-checked on each request by the web's own code
//! (`crate::web::progress`), which also words the values.

use std::collections::HashMap;

use axum::extract::{Path, Query};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::web::progress;

use super::students::student_id_of;

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/students/{studentId}/progress";
    Router::new()
        .route(base, get(report))
        .route(&format!("{base}/absences"), get(absences))
        .route(&format!("{base}/absences/print"), post(print_absences))
        .route(&format!("{base}/lessons/print"), post(print_lessons))
        .route(&format!("{base}/memorization"), get(memorization))
        .route(&format!("{base}/repetition"), get(repetition))
        .route(&format!("{base}/print"), get(print))
}

type Params = Path<HashMap<String, String>>;
type Asked = Query<HashMap<String, String>>;

async fn report(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, Query(query): Asked) -> Result<Response, Problem> {
    let student = student_id_of(&auth, &params)?;
    progress::report_json(auth, db, student, query).await
}

async fn absences(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, Query(query): Asked) -> Result<Response, Problem> {
    let student = student_id_of(&auth, &params)?;
    progress::absences_json(auth, db, student, query).await
}

async fn memorization(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, Query(query): Asked) -> Result<Response, Problem> {
    let student = student_id_of(&auth, &params)?;
    progress::map_json(auth, db, student, false, query).await
}

async fn repetition(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, Query(query): Asked) -> Result<Response, Problem> {
    let student = student_id_of(&auth, &params)?;
    progress::map_json(auth, db, student, true, query).await
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(params): Params, Query(query): Asked) -> Result<Response, Problem> {
    let student = student_id_of(&auth, &params)?;
    progress::print_document(auth, db, services, student, query).await
}

async fn print_absences(auth: Auth, Path(params): Params, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let student = student_id_of(&auth, &params)?;
    progress::print_absences(auth, &db, &services, student, &form).await
}

async fn print_lessons(auth: Auth, Path(params): Params, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let student = student_id_of(&auth, &params)?;
    progress::print_lessons(auth, &db, &services, student, &form).await
}
