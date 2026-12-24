//! School activities JSON API (047; contracts/openapi.yaml of 047), milestone 1: the direction
//! prepares, publishes, records answers and prints. Reads and writes are `db::activities`, the input
//! rules `domain::activities`; this module checks the action, reads the body and shapes JSON.

use std::collections::{BTreeMap, HashMap};

use axum::body::Bytes;
use axum::extract::{Path, Query, State as Config_};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::activities::{self, Activity, NewAnswer, People, Refusal};
use db::context::Request;
use domain::activities::{self as rules, Answer, Channel, View};
use domain::{Action, Permission};
use i18n::Translator;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::page::{may, translator_for_actor};
use crate::services::Services;
use crate::web::activities::{field_of, print_list, print_listed, problem};
use crate::web::listing::ApiPrint;

pub fn routes() -> Router<Config> {
    const A: &str = "/api/v1/m/{membershipId}/activities";
    Router::new()
        .route(A, get(list).post(create))
        .route(&format!("{A}/options"), get(options))
        .route(&format!("{A}/print"), post(print_activities))
        .route(&format!("{A}/{{activityId}}"), get(show).put(update).delete(discard))
        .route(&format!("{A}/{{activityId}}/publish"), post(publish))
        .route(&format!("{A}/{{activityId}}/answers"), post(answer))
        .route(&format!("{A}/{{activityId}}/print"), post(print))
}

/// Opens the request and checks `ManageActivities` (FR-001): any other role is 403.
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        if !may(&$req.actor, Action::ManageActivities) {
            return Err($auth.problem(ProblemCode::Forbidden));
        }
    };
}

fn refused_fields(auth: &Auth, tr: Translator, fields: BTreeMap<&str, &str>) -> Problem {
    let mut p = auth.problem(ProblemCode::ValidationFailed);
    for (field, key) in fields {
        p.errors.insert(field.to_string(), tr.t(key));
    }
    p
}

fn refusal(auth: &Auth, tr: Translator, r: Refusal) -> Problem {
    match field_of(&r) {
        Some(field) => refused_fields(auth, tr, BTreeMap::from([field])),
        None => problem(auth, r),
    }
}

fn summary(a: &Activity, today: chrono::NaiveDate) -> Value {
    json!({
        "id": a.id, "name": a.name, "place": a.place, "day": a.day.to_string(), "state": rules::state_word(a.state, a.day, today),
        "invited": a.invited, "agreed": a.consent_required.then_some(a.agreed), "unanswered": a.consent_required.then_some(a.unanswered()),
    })
}

/// openapi `Activity`: the summary, the details and the two lists, for the direction.
async fn detail(auth: &Auth, req: &Request<'_>, id: Uuid) -> Result<Value, Problem> {
    let tr = translator_for_actor(&req.actor);
    let a = activities::get(req, id).await.map_err(|r| problem(auth, r))?;
    let phones = req.actor.permissions.contains(&Permission::ContactVisibility);
    let pupils = activities::pupils(req, id, phones).await.map_err(|r| problem(auth, r))?;
    let supervisors = activities::supervisors(req, id).await.map_err(|r| problem(auth, r))?;
    let clashes = activities::clashes(req, a.day, a.starts, a.ends).await.map_err(|r| problem(auth, r))?;
    let students: Vec<Value> = pupils
        .iter()
        .map(|p| {
            let guardians: Vec<Value> = p
                .guardians
                .iter()
                .map(|g| json!({ "id": g.id, "name": g.name, "relationship": g.relationship, "phone": g.phone }))
                .collect();
            json!({
                "student_id": p.student_id, "name": p.name, "group": p.groups,
                "answer": if a.consent_required { p.answer.map_or("none", Answer::as_str) } else { "not_asked" },
                "note": p.note, "guardian": p.answered_by.clone().or_else(|| p.guardians.first().map(|g| g.name.clone())),
                "guardians": guardians, "no_guardian": p.no_guardian(), "adult": p.adult,
                "channel": p.channel.map(Channel::as_str), "answered_at": p.answered_at.map(|at| at.to_rfc3339()),
            })
        })
        .collect();
    let supervisors: Vec<Value> = supervisors
        .iter()
        .map(|s| {
            let clashing: Vec<&activities::Clash> = clashes.iter().filter(|c| c.person_id == s.person_id).collect();
            json!({
                "id": s.id, "person_id": s.person_id, "name": s.name, "kind": s.kind.as_str(),
                "kind_label": crate::web::activities::kind_word(tr, s.kind),
                "reply": match s.accepted { Some(true) => "accepted", Some(false) => "declined", None => "none" },
                "clashing_sessions": clashing.iter().map(|c| c.session_id).collect::<Vec<_>>(),
                "clash_labels": clashing.iter()
                    .map(|c| format!("{} {}–{}", c.group, c.starts.format("%H:%M"), c.ends.format("%H:%M")))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut body = summary(&a, req.actor.school.today);
    let Value::Object(more) = json!({
        "starts": a.starts.format("%H:%M").to_string(), "ends": a.ends.format("%H:%M").to_string(),
        "description": a.description, "bring": a.bring, "consent_required": a.consent_required, "reply_by": a.reply_by.map(|d| d.to_string()),
        "declined": a.declined, "unanswered": a.unanswered(), "students": students, "supervisors": supervisors,
        "can_record": rules::office_can_record(req.actor.role, &a.timing(), activities::now(req).await.map_err(|e| auth.internal(e))?),
    }) else {
        return Ok(body);
    };
    if let Value::Object(fields) = &mut body {
        fields.extend(more);
    }
    Ok(body)
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let view = match q.get("view").map(String::as_str).filter(|v| !v.is_empty()) {
        None => View::Upcoming,
        Some(v) => View::parse(v).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?,
    };
    let today = req.actor.school.today;
    let mut found = activities::list(&req).await.map_err(|r| problem(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let needle = arabic::normalise(q.get("q").map_or("", String::as_str));
    found.retain(|a| needle.is_empty() || arabic::normalise(&format!("{} {}", a.name, a.place)).contains(&needle));
    let views: Vec<Value> = [("upcoming", View::Upcoming), ("drafts", View::Drafts), ("past", View::Past)]
        .into_iter()
        .map(|(key, view)| json!({ "key": key, "count": found.iter().filter(|a| rules::view(a.state, a.day, today) == Some(view)).count() }))
        .collect();
    found.retain(|a| rules::view(a.state, a.day, today) == Some(view));
    // The newest past one first.
    if view == View::Past {
        found.reverse();
    }
    let items: Vec<Value> = found.iter().map(|a| summary(a, today)).collect();
    Ok(reply(StatusCode::OK, &json!({ "total": items.len(), "items": items, "views": views })))
}

/// The list as printed (046): the same rows as the web's.
async fn print_activities(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let asked: ApiPrint = serde_json::from_slice(&body).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    begin!(auth, db, conn, req);
    print_listed(req, &auth, &services, &asked.form(&[])).await
}

/// What the form's pickers offer: the classes, the enrolled pupils and who may supervise.
async fn options(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let choices = activities::choices(&req).await.map_err(|r| problem(&auth, r))?;
    let tr = translator_for_actor(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let groups: Vec<Value> = choices.groups.iter().map(|g| json!({ "id": g.id, "label": g.label, "students": g.students })).collect();
    let students: Vec<Value> = choices.students.iter().map(|s| json!({ "id": s.id, "name": s.name, "group": s.groups })).collect();
    let supervisors: Vec<Value> = choices
        .supervisors
        .iter()
        .map(|c| json!({ "person_id": c.person_id, "name": c.name, "kind": c.kind.as_str(), "kind_label": crate::web::activities::kind_word(tr, c.kind) }))
        .collect();
    Ok(reply(StatusCode::OK, &json!({ "groups": groups, "students": students, "supervisors": supervisors })))
}

#[derive(Deserialize)]
struct Chosen {
    person_id: Uuid,
}

#[derive(Deserialize)]
struct Input {
    client_id: Option<Uuid>,
    name: String,
    place: String,
    day: String,
    starts: String,
    ends: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    bring: Option<String>,
    consent_required: bool,
    #[serde(default)]
    reply_by: Option<String>,
    group_ids: Vec<Uuid>,
    student_ids: Vec<Uuid>,
    supervisors: Vec<Chosen>,
}

impl Input {
    fn people(&self) -> People {
        People {
            group_ids: self.group_ids.clone(),
            student_ids: self.student_ids.clone(),
            supervisor_ids: self.supervisors.iter().map(|s| s.person_id).collect(),
        }
    }

    fn check(&self, today: chrono::NaiveDate) -> Result<rules::Details, rules::Errors> {
        let text = |v: &Option<String>| v.clone().unwrap_or_default();
        rules::check(
            &rules::Raw {
                name: self.name.clone(),
                place: self.place.clone(),
                day: self.day.clone(),
                starts: self.starts.clone(),
                ends: self.ends.clone(),
                description: text(&self.description),
                bring: text(&self.bring),
                consent_required: self.consent_required,
                reply_by: text(&self.reply_by),
            },
            today,
        )
    }
}

async fn create(auth: Auth, Config_(config): Config_<Config>, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let input: Input = read_json(&headers, &body)?;
    let details = input.check(req.actor.school.today).map_err(|e| refused_fields(&auth, tr, e))?;
    let id = input.client_id.unwrap_or_else(|| uuid_v7((config.now_ms)()));
    activities::create(&req, id, &details, &input.people()).await.map_err(|r| refusal(&auth, tr, r))?;
    let body = detail(&auth, &req, id).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &body))
}

async fn show(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let body = detail(&auth, &req, id).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn update(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let input: Input = read_json(&headers, &body)?;
    let details = input.check(req.actor.school.today).map_err(|e| refused_fields(&auth, tr, e))?;
    activities::update_draft(&req, id, &details, &input.people()).await.map_err(|r| refusal(&auth, tr, r))?;
    let body = detail(&auth, &req, id).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn discard(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    activities::discard(&req, id).await.map_err(|r| problem(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn publish(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    activities::publish(&req, id).await.map_err(|r| refusal(&auth, tr, r))?;
    let body = detail(&auth, &req, id).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// openapi `answerActivity`, the office branch: the direction records for a family (FR-012).
#[derive(Deserialize)]
struct Recorded {
    client_id: Uuid,
    student_id: Uuid,
    answer: String,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    guardian_id: Option<Uuid>,
    channel: String,
}

async fn answer(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let input: Recorded = read_json(&headers, &body)?;
    let bad = |field, key| refused_fields(&auth, tr, BTreeMap::from([(field, key)]));
    let new = NewAnswer {
        id: input.client_id,
        student_id: input.student_id,
        answer: Answer::parse(&input.answer).ok_or_else(|| bad("answer", "activities-error-answer"))?,
        note: rules::note(input.note.as_deref().unwrap_or("")).map_err(|key| bad("note", key))?,
        guardian_id: input.guardian_id,
        channel: match Channel::parse(&input.channel) {
            Some(c @ (Channel::Phone | Channel::Desk)) => c,
            _ => return Err(bad("channel", "activities-error-channel")),
        },
    };
    activities::record_answer(&req, id, &new).await.map_err(|r| refusal(&auth, tr, r))?;
    let body = detail(&auth, &req, id).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
struct Print {
    scope: Option<String>,
    #[serde(default)]
    phones: bool,
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let asked: Print = read_json(&headers, &body)?;
    begin!(auth, db, conn, req);
    print_list(req, &auth, &services, id, asked.scope.as_deref() == Some("invited"), asked.phones).await
}
