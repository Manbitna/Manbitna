//! Student progress for the Android and iPhone apps (feature 029 FR-031; contracts/openapi.yaml of 029):
//! the report, the absences, the two maps and the printable report of one pupil, and what an assigned teacher
//! records, for one pupil or on the class sheet. Every request is re-checked by the web's own code
//! (`crate::web::progress`), which also words the values and applies the rules.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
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
        .route(&format!("{base}/passages"), get(passages))
        .route(&format!("{base}/lessons/{{lessonId}}"), put(record))
        .route(&format!("{base}/lessons/{{lessonId}}/corrections"), post(correct))
        .route(&format!("{base}/lessons/{{lessonId}}/void"), post(void))
        .route(&format!("{base}/lessons/{{lessonId}}/practice"), post(practise))
        .route("/api/v1/m/{membershipId}/groups/{groupId}/recitation", get(recitation))
        .route("/api/v1/m/{membershipId}/groups/{groupId}/learning-unit", post(learning_unit))
}

fn id_of(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params.get(name).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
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

async fn print_absences(auth: Auth, Path(params): Params, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let student = student_id_of(&auth, &params)?;
    progress::print_absences(auth, &db, &services, student, &form).await
}

async fn print_lessons(auth: Auth, Path(params): Params, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let student = student_id_of(&auth, &params)?;
    progress::print_lessons(auth, &db, &services, student, &form).await
}

async fn recitation(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, Query(query): Asked) -> Result<Response, Problem> {
    let group = id_of(&auth, &params, "groupId")?;
    progress::sheet_json(auth, db, group, query).await
}

async fn learning_unit(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path(params): Params, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let group = id_of(&auth, &params, "groupId")?;
    progress::group_unit_json(config, auth, db, group, headers, body).await
}

async fn passages(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, Query(query): Asked) -> Result<Response, Problem> {
    let student = student_id_of(&auth, &params)?;
    progress::options_json(auth, db, student, query).await
}

async fn record(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let (student, lesson) = (student_id_of(&auth, &params)?, id_of(&auth, &params, "lessonId")?);
    progress::record_json(auth, db, student, lesson, headers, body).await
}

async fn correct(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let (student, lesson) = (student_id_of(&auth, &params)?, id_of(&auth, &params, "lessonId")?);
    progress::correct_json(auth, db, student, lesson, headers, body).await
}

async fn void(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let (student, lesson) = (student_id_of(&auth, &params)?, id_of(&auth, &params, "lessonId")?);
    progress::void_json(auth, db, student, lesson, headers, body).await
}

async fn practise(auth: Auth, Extension(db): Extension<Db>, Path(params): Params, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let (student, lesson) = (student_id_of(&auth, &params)?, id_of(&auth, &params, "lessonId")?);
    progress::practice_json(auth, db, student, lesson, headers, body).await
}
