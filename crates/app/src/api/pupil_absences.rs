//! Announced absences JSON API (059; contracts/openapi.yaml of 059), for guardians, the office and the assistant.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::pupil_absences::{self as notices, Change, Report, Written};
use domain::Action;
use domain::pupil_absence::{self as rules, Category, Channel, Span};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::inbox::delivery::announce_staff;
use crate::jobs::EventsQueue;
use crate::mcp::dispatch::McpCall;
use crate::pupil_absences::{allow, channel, notice_json, offered, problem};

pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/children/{{studentId}}/absence-notices"), get(list).post(report))
        .route(&format!("{m}/absence-notices/{{noticeId}}"), put(change))
        .route(&format!("{m}/absence-notices/{{noticeId}}/cancel"), post(cancel))
}

type Params = Path<HashMap<String, String>>;
type Queue = Option<Extension<EventsQueue>>;
type Mcp = Option<Extension<McpCall>>;

fn id(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params.get(name).and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn category(auth: &Auth, code: &str) -> Result<Category, Problem> {
    Category::parse(code).ok_or_else(|| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.errors.insert("category".into(), auth.translator.t("absence-notice-problem-category"));
        p
    })
}

fn here(mcp: &Mcp) -> Channel {
    if mcp.is_some() { Channel::Assistant } else { Channel::App }
}

fn day<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NaiveDate, D::Error> {
    String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReportBody {
    client_id: Uuid,
    #[serde(deserialize_with = "day")]
    first_day: NaiveDate,
    #[serde(deserialize_with = "day")]
    last_day: NaiveDate,
    category: String,
    channel: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChangeBody {
    version: i16,
    #[serde(deserialize_with = "day")]
    first_day: NaiveDate,
    #[serde(deserialize_with = "day")]
    last_day: NaiveDate,
    category: String,
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelBody {
    version: i16,
    reason: Option<String>,
}

async fn list(auth: Auth, Path(params): Params, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let student = id(&auth, &params, "studentId")?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req, Action::ReadPupilAbsenceNotice, student).await?;
    let enrolled = db::students::get(&req.tx, student).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?.status
        == domain::students::StudentStatus::Enrolled;
    let items = notices::of_student(&req.tx, student).await.map_err(|e| auth.internal(e))?;
    let body = json!({
        "today": req.actor.school.today.to_string(), "maxDays": rules::MAX_DAYS, "maxDaysAhead": rules::MAX_DAYS_AHEAD,
        "canReport": enrolled && offered(&req, student).await,
        "items": items.iter().map(|n| notice_json(&req, n)).collect::<Vec<_>>(),
    });
    Ok(reply(StatusCode::OK, &body))
}

async fn report(auth: Auth, Path(params): Params, Extension(db): Extension<Db>, queue: Queue, mcp: Mcp, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let student = id(&auth, &params, "studentId")?;
    let body: ReportBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req, Action::AnnouncePupilAbsence, student).await?;
    let new = Report {
        id: body.client_id,
        student,
        span: Span { first: body.first_day, last: body.last_day },
        category: category(&auth, &body.category)?,
        channel: channel(req.actor.role.is_office(), here(&mcp), body.channel.as_deref()).ok_or_else(|| {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.errors.insert("channel".into(), auth.translator.t("absence-notice-problem-channel"));
            p
        })?,
    };
    let done = notices::report(&req, new).await.map_err(|r| problem(&auth, &req, r))?;
    let status = if done.new { StatusCode::CREATED } else { StatusCode::OK };
    finish(&auth, req, queue, done, status).await
}

/// Commits, tells the direction and answers with the report.
async fn finish(auth: &Auth, req: db::context::Request<'_>, queue: Queue, done: Written, status: StatusCode) -> Result<Response, Problem> {
    let body = notice_json(&req, &done.notice);
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    announce_staff(queue.as_ref().map(|q| &q.0), school, done.alerts).await;
    Ok(reply(status, &body))
}

/// The report named in the path, once the caller may act on its pupil. Row-level security already hides it from
/// everyone who may not read it.
async fn authorised(auth: &Auth, req: &db::context::Request<'_>, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    let notice = id(auth, params, "noticeId")?;
    let student = notices::get(&req.tx, notice).await.map_err(|e| auth.internal(e))?.map_or(Uuid::nil(), |n| n.student_id);
    if student.is_nil() && req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    allow(auth, req, Action::AnnouncePupilAbsence, student).await?;
    Ok(notice)
}

async fn change(auth: Auth, Path(params): Params, Extension(db): Extension<Db>, queue: Queue, mcp: Mcp, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let body: ChangeBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let id = authorised(&auth, &req, &params).await?;
    let c = Change { id, version: body.version, channel: here(&mcp), reason: body.reason.as_deref() };
    let span = Span { first: body.first_day, last: body.last_day };
    let done = notices::change(&req, c, span, category(&auth, &body.category)?).await.map_err(|r| problem(&auth, &req, r))?;
    finish(&auth, req, queue, done, StatusCode::OK).await
}

async fn cancel(auth: Auth, Path(params): Params, Extension(db): Extension<Db>, queue: Queue, mcp: Mcp, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let body: CancelBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let id = authorised(&auth, &req, &params).await?;
    let c = Change { id, version: body.version, channel: here(&mcp), reason: body.reason.as_deref() };
    let done = notices::cancel(&req, c).await.map_err(|r| problem(&auth, &req, r))?;
    finish(&auth, req, queue, done, StatusCode::OK).await
}
