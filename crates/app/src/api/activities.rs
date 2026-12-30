//! School activities JSON API (047; contracts/openapi.yaml of 047): the direction prepares,
//! publishes, invites, records answers and prints; a guardian reads their invitations and answers.
//! Reads and writes are `db::activities`, the input
//! rules `domain::activities`; this module checks the action, reads the body and shapes JSON.

use std::collections::{BTreeMap, HashMap};

use axum::body::Bytes;
use axum::extract::{Path, Query, State as Config_};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::activities::{self, Activity, FamilyAnswer, Invitation, NewAnswer, People, Refusal, GroupKind};
use db::context::Request;
use domain::activities::{self as rules, Answer, Channel, View};
use domain::{Action, Permission};
use i18n::{Args, Translator};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::page::{may, translator_for_actor};
use crate::services::Services;
use crate::web::activities::{field_of, print_list, print_listed, problem, send_invitations, invitation_body, NextChoices, run_next};
use crate::web::listing::ApiPrint;
use crate::render::SchoolFormat;

pub fn routes() -> Router<Config> {
    const A: &str = "/api/v1/m/{membershipId}/activities";
    Router::new()
        .route(A, get(list).post(create))
        .route(&format!("{A}/options"), get(options))
        .route(&format!("{A}/print"), post(print_activities))
        .route(&format!("{A}/{{activityId}}"), get(show).put(update).delete(discard))
        .route(&format!("{A}/{{activityId}}/publish"), post(publish))
        .route(&format!("{A}/{{activityId}}/cancel"), post(cancel))
        .route(&format!("{A}/{{activityId}}/invitations"), post(invite))
        .route(&format!("{A}/{{activityId}}/reminders"), post(remind))
        .route(&format!("{A}/{{activityId}}/supervisor-requests"), post(ask))
        .route(&format!("{A}/{{activityId}}/supervisor-reply"), post(supervisor_reply))
        .route(&format!("{A}/{{activityId}}/supervisor-record"), post(supervisor_record))
        .route(&format!("{A}/{{activityId}}/next"), get(next_preview).post(next_run))
        .route(&format!("{A}/{{activityId}}/groups"), post(create_group))
        .route(&format!("{A}/supervising"), get(supervising))
        .route(&format!("{A}/supervising/{{activityId}}"), get(supervising_one))
        .route(&format!("{A}/invitations"), get(invitations))
        .route(&format!("{A}/invitations/{{noticeId}}/answer"), post(answer_invitation))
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
    let fmt = SchoolFormat::new(&req.actor.school, tr);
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
                "student_id": p.student_id, "name": p.name, "birth_date": p.born.to_string(), "group": p.groups,
                "answer": if a.consent_required { p.answer.map_or("none", Answer::as_str) } else { "not_asked" },
                "note": p.note, "guardian": p.answered_by.clone().or_else(|| p.guardians.first().map(|g| g.name.clone())),
                "guardians": guardians, "no_guardian": p.no_guardian(), "adult": p.adult,
                "channel": p.channel.map(Channel::as_str), "answered_at": p.answered_at.map(|at| at.to_rfc3339()), "invited": p.invited,
            })
        })
        .collect();
    let asked_any = supervisors.iter().any(|s| !s.asked);
    let supervisors: Vec<Value> = supervisors
        .iter()
        .map(|s| {
            let clashing: Vec<&activities::Clash> = clashes.iter().filter(|c| c.person_id == s.person_id).collect();
            json!({
                "id": s.id, "person_id": s.person_id, "name": s.name, "kind": s.kind.as_str(),
                "kind_label": crate::web::activities::kind_word(tr, s.kind),
                "reply": reply_word(s.accepted), "asked": s.asked,
                "clashing_sessions": clashing.iter().map(|c| c.session_id).collect::<Vec<_>>(),
                "clash_labels": clashing.iter()
                    .map(|c| format!("{} {}", c.group, fmt.time_range(c.starts, c.ends)))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let open = a.state == rules::State::Published && a.day >= req.actor.school.today;
    let groups = activities::groups(req, id).await.map_err(|r| problem(auth, r))?;
    let chat = db::conversations::settings::get(req).await.map_err(|e| auth.internal(format!("{e:?}")))?.group_chat_enabled;
    let new_groups: Vec<&str> = [GroupKind::Supervisors, GroupKind::Families]
        .into_iter()
        .filter(|kind| open && chat && !groups.iter().any(|g| g.kind == *kind))
        .map(GroupKind::as_str)
        .collect();
    let groups: Vec<Value> = groups
        .iter()
        .map(|g| json!({ "kind": g.kind.as_str(), "conversation_id": g.conversation_id, "name": g.name, "members": g.members }))
        .collect();
    let now = activities::now(req).await.map_err(|e| auth.internal(e))?;
    let can_answer = rules::guardian_can_answer(&a.timing(), now);
    let mut body = summary(&a, req.actor.school.today);
    let Value::Object(more) = json!({
        "starts": a.starts.format("%H:%M").to_string(), "ends": a.ends.format("%H:%M").to_string(),
        "description": a.description, "bring": a.bring, "consent_required": a.consent_required, "reply_by": a.reply_by.map(|d| d.to_string()),
        "declined": a.declined, "unanswered": a.unanswered(), "cancel_reason": a.cancel_reason,
        "can_change": open, "students": students, "supervisors": supervisors,
        "can_record": rules::office_can_record(req.actor.role, &a.timing(), now),
        "can_invite": a.state == rules::State::Published && a.day >= req.actor.school.today && pupils.iter().any(activities::Pupil::invitable),
        "can_remind": can_answer && pupils.iter().any(|p| p.invited && p.answer.is_none()),
        "can_ask": open && asked_any,
        "groups": groups, "new_groups": new_groups, "chat_enabled": chat,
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

async fn update(auth: Auth, Config_(config): Config_<Config>, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let input: Input = read_json(&headers, &body)?;
    let details = input.check(req.actor.school.today).map_err(|e| refused_fields(&auth, tr, e))?;
    let sent = activities::update(&req, id, &details, &input.people(), uuid_v7((config.now_ms)()), |a| invitation_body(&req.actor, a))
        .await
        .map_err(|r| refusal(&auth, tr, r))?;
    let body = detail(&auth, &req, id).await?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, sent.intents).await;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
struct Cancel {
    reason: String,
}

async fn cancel(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let input: Cancel = read_json(&headers, &body)?;
    let sent = activities::cancel(&req, id, &input.reason).await.map_err(|r| refusal(&auth, tr, r))?;
    let body = detail(&auth, &req, id).await?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, sent.intents).await;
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
    print_list(req, &auth, &services, id, asked.scope.as_deref() == Some("invited"), asked.phones, &Default::default()).await
}

/// The activity after a send, with how many pupils it reached; the alerts go out after the commit.
async fn sent(auth: &Auth, req: Request<'_>, queue: Option<Extension<EventsQueue>>, id: Uuid, done: activities::Sent) -> Result<Response, Problem> {
    let mut body = detail(auth, &req, id).await?;
    body["sent"] = json!(done.count);
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, done.intents).await;
    Ok(reply(StatusCode::OK, &body))
}

async fn invite(auth: Auth, Config_(config): Config_<Config>, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let done = send_invitations(&req, id, (config.now_ms)()).await.map_err(|r| refusal(&auth, tr, r))?;
    sent(&auth, req, queue, id, done).await
}

#[derive(Default, Deserialize)]
struct Remind {
    #[serde(default)]
    student_id: Option<Uuid>,
}

async fn remind(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    // No body reminds everyone who has not answered.
    let asked: Remind = if body.is_empty() { Remind::default() } else { read_json(&headers, &body)? };
    let done = activities::remind(&req, id, asked.student_id).await.map_err(|r| refusal(&auth, tr, r))?;
    sent(&auth, req, queue, id, done).await
}

/// openapi `FamilyActivity`.
fn invitation_json(i: &Invitation, child: &str, tr: Translator) -> Value {
    json!({
        "notice_id": i.notice_id, "student_id": i.student_id, "child_name": child, "activity_id": i.activity_id,
        "title": tr.t_args("activities-invitation-title", &Args::new().str("name", i.name.clone())),
        "name": i.name, "place": i.place, "day": i.day.to_string(),
        "starts": i.starts.format("%H:%M").to_string(), "ends": i.ends.format("%H:%M").to_string(),
        "description": i.description, "bring": i.bring, "consent_required": i.consent_required,
        "reply_by": i.reply_by.map(|d| d.to_string()), "state": i.state.as_str(), "cancel_reason": i.cancel_reason,
        "answer": i.answer.map(Answer::as_str), "note": i.note, "can_answer": i.can_answer,
    })
}

async fn mine(auth: &Auth, req: &Request<'_>, student: Option<Uuid>, open: bool) -> Result<Vec<Value>, Problem> {
    let found = activities::invitations(req, student, open).await.map_err(|r| problem(auth, r))?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let children = crate::family::children(req, req.actor.school.today).await.map_err(|e| auth.internal(e))?;
    let tr = translator_for_actor(&req.actor);
    Ok(found
        .iter()
        .map(|i| {
            let child = children.iter().find(|c| c.student_id == i.student_id);
            let name = child.map(|c| crate::page::display_name(c.name_ar.as_deref(), c.name_latin.as_deref())).unwrap_or_default();
            invitation_json(i, &name, tr)
        })
        .collect())
}

/// FR-009: the guardian's invitations, for Home (`state=open`) and a child's page.
async fn invitations(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let student = q.get("studentId").map(|s| s.parse::<Uuid>().map_err(|_| auth.problem(ProblemCode::ValidationFailed))).transpose()?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let items = mine(&auth, &req, student, q.get("state").map(String::as_str) == Some("open")).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "items": items })))
}

#[derive(Deserialize)]
struct Said {
    client_id: Uuid,
    answer: String,
    #[serde(default)]
    note: Option<String>,
}

/// FR-010: the guardian answers the invitation they can read.
async fn answer_invitation(auth: Auth, Extension(db): Extension<Db>, Path((_, notice)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input: Said = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let found = activities::invitations(&req, None, false).await.map_err(|r| problem(&auth, r))?;
    let i = found.iter().find(|i| i.notice_id == notice).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let bad = |field, key| refused_fields(&auth, tr, BTreeMap::from([(field, key)]));
    let new = FamilyAnswer {
        id: input.client_id,
        answer: Answer::parse(&input.answer).ok_or_else(|| bad("answer", "activities-error-answer"))?,
        note: rules::note(input.note.as_deref().unwrap_or("")).map_err(|key| bad("note", key))?,
        channel: Channel::App,
    };
    activities::answer_as_guardian(&req, i.activity_id, i.student_id, &new).await.map_err(|r| refusal(&auth, tr, r))?;
    let items = mine(&auth, &req, Some(i.student_id), false).await?;
    let item = items.into_iter().find(|v| v["notice_id"] == json!(notice)).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &item))
}

fn reply_word(accepted: Option<bool>) -> &'static str {
    match accepted {
        Some(true) => "accepted",
        Some(false) => "declined",
        None => "none",
    }
}

/// FR-017: asks every supervisor not asked yet; safe to repeat.
/// openapi `NextSteps`: what could be done now; reading it does nothing.
async fn next_preview(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let found = activities::next_steps(&req, id).await.map_err(|r| problem(&auth, r))?;
    Ok(reply(StatusCode::OK, &json!({
        "invite": found.invite, "invite_unreachable": found.invite_unreachable,
        "ask": found.ask, "ask_unreachable": found.ask_unreachable,
        "supervisors_group": found.chat && !found.has_group(GroupKind::Supervisors),
        "families_group": found.chat && !found.has_group(GroupKind::Families),
    })))
}

/// openapi `NextStepsInput`: an absent step is not run.
#[derive(Deserialize)]
struct NextInput {
    #[serde(default)]
    invite: bool,
    #[serde(default)]
    ask: bool,
    #[serde(default)]
    supervisors_group: bool,
    #[serde(default)]
    families_group: bool,
}

async fn next_run(auth: Auth, Config_(config): Config_<Config>, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let input: NextInput = read_json(&headers, &body)?;
    let choices = NextChoices { invite: input.invite, ask: input.ask, supervisors_group: input.supervisors_group, families_group: input.families_group };
    let done = run_next(&req, id, choices, (config.now_ms)()).await.map_err(|r| problem(&auth, r))?;
    sent(&auth, req, queue, id, done).await
}

#[derive(Deserialize)]
struct GroupInput {
    kind: String,
}

async fn create_group(auth: Auth, Config_(config): Config_<Config>, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let input: GroupInput = read_json(&headers, &body)?;
    let Some(kind) = GroupKind::parse(&input.kind) else {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    };
    let choices = NextChoices { supervisors_group: kind == GroupKind::Supervisors, families_group: kind == GroupKind::Families, ..Default::default() };
    let tr = translator_for_actor(&req.actor);
    run_next(&req, id, choices, (config.now_ms)()).await.map_err(|r| refusal(&auth, tr, r))?;
    let body = detail(&auth, &req, id).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn ask(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let done = activities::ask(&req, id).await.map_err(|r| problem(&auth, r))?;
    sent(&auth, req, queue, id, done).await
}

/// openapi `Supervision`: what a supervisor reads of an activity; the pupils only once accepted.
async fn supervision(auth: &Auth, req: &Request<'_>, d: &activities::Duty, with_students: bool) -> Result<Value, Problem> {
    let mut body = json!({
        "activity_id": d.activity_id, "name": d.name, "place": d.place, "day": d.day.to_string(),
        "starts": d.starts.format("%H:%M").to_string(), "ends": d.ends.format("%H:%M").to_string(),
        "description": d.description, "bring": d.bring, "state": d.state.as_str(), "cancel_reason": d.cancel_reason, "consent_required": d.consent_required,
        "reply": reply_word(d.accepted), "can_reply": d.can_reply,
    });
    if with_students && d.reads {
        let pupils = activities::duty_pupils(req, d).await.map_err(|r| problem(auth, r))?;
        body["students"] = json!(pupils.iter().map(|p| json!({
            "name": p.name, "group": p.groups, "note": p.note,
            "answer": if d.consent_required { p.answer.map_or("none", Answer::as_str) } else { "not_asked" },
        })).collect::<Vec<_>>());
    }
    Ok(body)
}

/// The person's own supervisions, for any role's Home.
async fn supervising(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let mut items = Vec::new();
    for d in activities::duties(&req, None).await.map_err(|r| problem(&auth, r))? {
        items.push(supervision(&auth, &req, &d, false).await?);
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "items": items })))
}

async fn supervising_one(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let d = activities::duty(&req, id).await.map_err(|r| problem(&auth, r))?;
    let body = supervision(&auth, &req, &d, true).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
struct SupervisorSaid {
    client_id: Uuid,
    accepted: bool,
}

/// FR-017: the supervisor's own reply.
async fn supervisor_reply(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input: SupervisorSaid = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    activities::reply(&req, id, input.client_id, input.accepted).await.map_err(|r| problem(&auth, r))?;
    let d = activities::duty(&req, id).await.map_err(|r| problem(&auth, r))?;
    let body = supervision(&auth, &req, &d, true).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
struct SupervisorRecorded {
    client_id: Uuid,
    supervisor_id: Uuid,
    accepted: bool,
}

/// The direction's record of a reply given by phone, or of a supervisor without an account.
async fn supervisor_record(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let input: SupervisorRecorded = read_json(&headers, &body)?;
    activities::record_reply(&req, id, input.supervisor_id, input.client_id, input.accepted).await.map_err(|r| problem(&auth, r))?;
    let body = detail(&auth, &req, id).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}
