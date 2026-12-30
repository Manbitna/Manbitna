//! People and invitations, API (feature 001 T044, T047; openapi `/m/{membershipId}/admin/people`,
//! `/admin/invitations`; FR-006, FR-007, FR-020, FR-025). The same rules and the same audit trail as
//! the web pages: both call `crate::people`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Actor;
use db::invitations::{InvitationRecord, InvitationState};
use db::persons::{PeopleFilter, PeopleQuery, PersonEntry};
use domain::{Action, Permission, Role};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::people::{
    EmailOutcome, InviteInput, PersonInput, create_person, dispatch, Invited, invite_or_resend, invite_error_message, resend, set_email,
    validate_person,
};
use crate::services::Services;
use crate::web::listing::ApiPrint;

const PAGE_SIZE: i64 = 30;

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/admin";
    Router::new()
        .route(&format!("{base}/people"), get(list).post(add_person))
        .route(&format!("{base}/people/print"), post(print))
        .route(&format!("{base}/people/insurance"), post(mark_insurance))
        .route(&format!("{base}/people/{{personId}}/email"), put(save_email))
        .route(&format!("{base}/invitations"), post(add_invitation))
        .route(&format!("{base}/invitations/bulk"), post(invite_many))
        .route(&format!("{base}/invitations/{{invitationId}}/revoke"), post(revoke_invitation))
        .route(&format!("{base}/invitations/{{invitationId}}/resend"), post(resend_invitation))
}

fn allow(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// The permissions that mean something for a role (057 FR-016): the apps offer only these.
pub(super) fn applicable_permissions(role: Role) -> Vec<&'static str> {
    Permission::ALL.into_iter().filter(|p| p.applies_to(role)).map(Permission::as_str).collect()
}

/// openapi `Person`. A guardian's email is left out unless the viewer holds `contact_visibility`.
pub fn person_json(actor: &Actor, p: &PersonEntry) -> Value {
    let mut out = json!({
        "person_id": p.person_id,
        "name_ar": p.name_ar,
        "name_latin": p.name_latin,
        "memberships": p.memberships.iter().map(|m| json!({
            "membership_id": m.membership_id,
            "role": m.role.as_str(),
            "status": m.status,
            "starts_on": m.starts_on.to_string(),
            "ends_on": m.ends_on.map(|d| d.to_string()),
            "applicable_permissions": applicable_permissions(m.role),
            "grants": m.grants.iter().map(|g| json!({
                "grant_id": g.grant_id,
                "membership_id": m.membership_id,
                "permission": g.permission.as_str(),
                "granted_at": g.granted_at.to_rfc3339(),
                "ends_at": g.ends_at.map(|d| d.to_rfc3339()),
                "revoked_at": null,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    if let Some(day) = p.date_of_birth {
        out["date_of_birth"] = json!(day.to_string());
    }
    if !p.is_guardian() || actor.has_permission(Permission::ContactVisibility) {
        out["email"] = json!(p.email);
    }
    out
}

/// openapi `Invitation`.
pub fn invitation_json(r: &InvitationRecord) -> Value {
    json!({
        "invitation_id": r.invitation_id,
        "membership_id": r.membership_id,
        "email": r.email,
        "role": r.role.as_str(),
        "status": r.state.as_str(),
        "expires_at": r.expires_at.to_rfc3339(),
        "queued_until": r.queued_until.map(|d| d.to_rfc3339()),
    })
}

fn invite_problem(auth: &Auth, tr: i18n::Translator, e: db::invitations::InviteError) -> Problem {
    match invite_error_message(&e) {
        Some(("", key)) => {
            let mut p = auth.problem(ProblemCode::InvitationUnavailable);
            let _ = key;
            p.translator = tr;
            p
        }
        Some((field, key)) => {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.errors.insert(field.to_string(), tr.t(key));
            p
        }
        None => auth.internal(e),
    }
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewPeople)?;
    let offset = query.get("cursor").and_then(|c| c.parse::<i64>().ok()).unwrap_or(0).max(0);
    let q = PeopleQuery {
        q: query.get("q").cloned(),
        role: query.get("role").and_then(|r| Role::parse(r)),
        status: query.get("status").filter(|s| ["invited", "active", "ended"].contains(&s.as_str())).cloned(),
        // `show=staff|guardians|students|all`; without it, everyone (the contract's default).
        audience: query.get("show").and_then(|s| db::persons::Audience::parse(s)).unwrap_or_default(),
        limit: PAGE_SIZE + 1,
        offset,
        // The view of the list (046).
        filter: query.get("view").and_then(|v| PeopleFilter::parse(v)),
        insured: query.get("insurance").and_then(|v| crate::web::listing::insured_value(v)).filter(|_| may(&req.actor, Action::ManageInsurance)),
    };
    let (mut entries, counts) = db::persons::list_people_with_facets(&req.tx, &q).await.map_err(|e| auth.internal(e))?;
    let more = entries.len() as i64 > PAGE_SIZE;
    entries.truncate(PAGE_SIZE as usize);
    let ids: Vec<Uuid> = entries.iter().map(|p| p.person_id).collect();
    let insured = if may(&req.actor, Action::ManageInsurance) { db::insurance::statuses(&req.tx, db::insurance::Rows::Persons, &ids).await.map_err(|e| auth.internal(e))? } else { HashMap::new() };
    let views = [("all", counts.all), ("without-email", counts.without_email), ("address-unset", counts.address_unset), ("invited", counts.invited)]
        .into_iter()
        .map(|(key, count)| json!({"key": key, "count": count}))
        .collect::<Vec<_>>();
    let mut items = entries.iter().map(|p| {
        let mut item = person_json(&req.actor, p);
        if let Some(status) = insured.get(&p.person_id) {
            item["insured"] = json!(status.insured);
        }
        item
    }).collect::<Vec<_>>();
    crate::web::invite::add_accounts(&req, &mut items).await.map_err(|e| auth.internal(e))?;
    let body = json!({
        "items": items,
        "next_cursor": more.then(|| (offset + PAGE_SIZE).to_string()),
        "views": views,
        "total": match q.filter {
            None => counts.all,
            Some(PeopleFilter::WithoutEmail) => counts.without_email,
            Some(PeopleFilter::AddressUnset) => counts.address_unset,
            Some(PeopleFilter::Invited) => counts.invited,
        },
    });
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// The PDF of the selected people, or of every result of the state (046 FR-023).
async fn print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewPeople)?;
    let mut input: ApiPrint = read_json(&headers, &body)?;
    // The API's list is about everyone unless asked otherwise.
    input.filters.entry("show".to_string()).or_insert_with(|| "all".to_string());
    crate::web::admin::people::print_people(req, &auth, &services, &axum::http::HeaderMap::new(), &input.form(&["show", "role", "insurance"])).await
}

/// 049: marks the selected people, or every result of the state.
async fn mark_insurance(auth: Auth, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let mut input: crate::web::listing::ApiMark = read_json(&headers, &body)?;
    input.list.filters.entry("show".to_string()).or_insert_with(|| "all".to_string());
    let form = input.list.form(&["show", "role", "insurance"]);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (_, changed) = crate::web::admin::people::mark(req, &auth, &form, input.insured).await?;
    Ok(reply(StatusCode::OK, &json!({ "changed": changed })))
}

#[derive(Deserialize)]
struct PersonCreate {
    name_ar: Option<String>,
    name_latin: Option<String>,
    email: Option<String>,
}

async fn add_person(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let tr = translator_for_actor(&req.actor);
    let input: PersonCreate = read_json(&headers, &body)?;
    let result = match validate_person(&PersonInput {
        name_ar: input.name_ar,
        name_latin: input.name_latin,
        email: input.email,
    }) {
        Ok(valid) => create_person(&req, &valid, (config.now_ms)()).await,
        Err(errors) => Err(errors),
    };
    match result {
        Ok(person) => {
            let body = person_json(&req.actor, &person);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &body))
        }
        Err(errors) if errors.contains_key("") => Err(auth.problem(ProblemCode::Internal)),
        Err(errors) => {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            for (field, key) in errors {
                p.errors.insert(field.to_string(), tr.t(key));
            }
            Err(p)
        }
    }
}

#[derive(Deserialize)]
struct EmailSet {
    email: Option<String>,
}

async fn save_email(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let tr = translator_for_actor(&req.actor);
    let person_id = params
        .get("personId")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let input: EmailSet = read_json(&headers, &body)?;
    match set_email(&req, person_id, input.email.as_deref()).await.map_err(|e| auth.internal(e))? {
        EmailOutcome::Saved => {
            let person = db::persons::get_person(&req.tx, person_id)
                .await
                .map_err(|e| auth.internal(e))?
                .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            let body = person_json(&req.actor, &person);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        EmailOutcome::NoSuchPerson => Err(auth.problem(ProblemCode::NotFound)),
        EmailOutcome::Refused(key) => {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.errors.insert("email".into(), tr.t(key));
            Err(p)
        }
    }
}

#[derive(Deserialize)]
struct InvitationCreate {
    person_id: Uuid,
    role: String,
    #[serde(default)]
    grants: Vec<String>,
    starts_on: Option<String>,
    ends_on: Option<String>,
    photo: Option<String>,
}

fn day(auth: &Auth, tr: i18n::Translator, field: &str, text: &Option<String>) -> Result<Option<NaiveDate>, Problem> {
    match text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => NaiveDate::parse_from_str(t, "%Y-%m-%d").map(Some).map_err(|_| {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.errors.insert(field.to_string(), tr.t("validation-date-invalid"));
            p
        }),
    }
}

async fn add_invitation(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInvitations)?;
    let tr = translator_for_actor(&req.actor);
    let input: InvitationCreate = read_json(&headers, &body)?;
    let role = Role::parse(&input.role).ok_or_else(|| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.errors.insert("role".into(), tr.t("validation-required"));
        p
    })?;
    let mut grants = Vec::new();
    for g in &input.grants {
        grants.push(Permission::parse(g).ok_or_else(|| {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.errors.insert("grants".into(), tr.t("validation-required"));
            p
        })?);
    }
    let invite_input = InviteInput {
        person_id: input.person_id,
        role,
        grants,
        starts_on: day(&auth, tr, "starts_on", &input.starts_on)?,
        ends_on: day(&auth, tr, "ends_on", &input.ends_on)?,
    };
    let now_ms = (config.now_ms)();
    let photo = crate::profile_photos::decode_json(input.photo.as_deref(), &auth)?;
    if photo.is_some() && !crate::profile_photos::eligible_role(role) {
        return Err(crate::profile_photos::invalid(&auth));
    }
    let sent = match invite_or_resend(&req, &invite_input, &services.settings.app_origin, now_ms)
        .await
        .map_err(|e| invite_problem(&auth, tr, e))?
    {
        Invited::Sent(sent) => *sent,
        Invited::Already(record) => return Ok(reply(StatusCode::OK, &invitation_json(&record))),
    };
    if let Some(photo) = photo {
        crate::profile_photos::set(&req, &auth, &services, input.person_id, photo,
            db::profile_photos::Change::Invitation, now_ms).await?;
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    let record = dispatch(&db, conn, &services.invitations, sent, now_ms)
        .await
        .map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &invitation_json(&record)))
}

/// openapi `InviteMany`: exactly one of the three says whom.
#[derive(Deserialize)]
struct InviteMany {
    role: Option<String>,
    person_ids: Option<Vec<Uuid>>,
    student_ids: Option<Vec<Uuid>>,
    group_id: Option<Uuid>,
}

/// `POST /admin/invitations/bulk` (057 FR-010, FR-011, FR-021).
async fn invite_many(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Query(query): Query<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInvitations)?;
    let tr = translator_for_actor(&req.actor);
    let invalid = |field: &str| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.errors.insert(field.into(), tr.t("validation-choice-invalid"));
        p
    };
    let input: InviteMany = read_json(&headers, &body)?;
    if input.role.as_deref().is_some_and(|r| r != Role::Guardian.as_str()) {
        return Err(invalid("role"));
    }
    // An unreadable flag must not turn a preview into a send.
    let preview = match query.get("preview").map(String::as_str) {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err(invalid("preview")),
    };
    if input.person_ids.iter().chain(&input.student_ids).any(|ids| ids.len() > crate::people::INVITE_MAX) {
        return Err(invalid(if input.person_ids.is_some() { "person_ids" } else { "student_ids" }));
    }
    let people = match (input.person_ids, input.student_ids, input.group_id) {
        (Some(people), None, None) => people,
        (None, Some(students), None) => crate::people::guardians_of(&req, &students).await.map_err(|e| auth.internal(e))?,
        (None, None, Some(group)) => {
            let roster = db::groups::roster(&req.tx, group, req.actor.school.today).await.map_err(|e| auth.internal(e))?;
            let students: Vec<Uuid> = roster.iter().map(|r| r.student_id).collect();
            crate::people::guardians_of(&req, &students).await.map_err(|e| auth.internal(e))?
        }
        _ => return Err(invalid("person_ids")),
    };
    let (school, now_ms) = (req.actor.school_id, (config.now_ms)());
    let plan = crate::people::plan_invitations(&req, &people).await.map_err(|e| auth.internal(e))?;
    let counts = if preview {
        req.commit().await.map_err(|e| auth.internal(e))?;
        drop(conn);
        plan.summary(crate::jobs::invitation_room(&db, &services.invitations, school, now_ms).await.map_err(|e| auth.internal(e))?)
    } else {
        let (counts, messages) = crate::people::invite_many(&req, plan, &services.settings.app_origin, now_ms).await.map_err(|e| auth.internal(e))?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        crate::people::dispatch_many(&db, conn, &services.invitations, school, counts, messages, now_ms).await.map_err(|e| auth.internal(e))?
    };
    Ok(reply(StatusCode::OK, &serde_json::json!(counts)))
}

#[derive(Deserialize)]
struct Reason {
    reason: String,
}

fn invitation_id(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params
        .get("invitationId")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn revoke_invitation(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInvitations)?;
    let tr = translator_for_actor(&req.actor);
    let id = invitation_id(&auth, &params)?;
    let input: Reason = read_json(&headers, &body)?;
    if input.reason.trim().chars().count() < 3 {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.errors.insert("reason".into(), tr.t("validation-reason-required"));
        return Err(p);
    }
    let record = db::invitations::revoke(&req, id, input.reason.trim())
        .await
        .map_err(|e| invite_problem(&auth, tr, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &invitation_json(&record)))
}

async fn resend_invitation(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInvitations)?;
    let tr = translator_for_actor(&req.actor);
    let id = invitation_id(&auth, &params)?;
    let now_ms = (config.now_ms)();
    let sent = resend(&req, id, &services.settings.app_origin, now_ms)
        .await
        .map_err(|e| invite_problem(&auth, tr, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let record = dispatch(&db, conn, &services.invitations, sent, now_ms)
        .await
        .map_err(|e| auth.internal(e))?;
    let _ = InvitationState::Queued;
    Ok(reply(StatusCode::CREATED, &invitation_json(&record)))
}
