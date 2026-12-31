//! Guardian and student homes, API (feature 001 T061; openapi `/m/{membershipId}/children` and the
//! `children` section of `/home`; FR-015), and the family views of feature 002 T063:
//! `GET /m/{membershipId}/children/{studentId}` (a linked child's profile, through a current guardian
//! link only: 403 otherwise, whether the child exists or not) and `GET /m/{membershipId}/me/student`
//! (the student's own profile). Neither ever carries another guardian, a number or a link flag.
//!
//! The same functions as the web pages (`crate::family`) decide what is listed: a child appears only
//! through a guardian link current today, so an unlinked sibling never does. The student's home has
//! no items in 001 (features 003 to 005 fill classes, notices and attendance), so its payload is the
//! plain `Home` of its role.

use std::collections::HashMap;

use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::relationships::LinkedChild;
use domain::Role;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::reply;
use crate::api::context::home_json as plain_home_json;

use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::display_name;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/m/{membershipId}/children", get(children))
        .route("/api/v1/m/{membershipId}/children/{studentId}", get(child))
        .route("/api/v1/m/{membershipId}/me/student", get(own_profile))
        .route("/api/v1/m/{membershipId}/family/timetable-changes", get(change_cards))
        .route("/api/v1/m/{membershipId}/family/timetable-changes/dismiss", post(dismiss_changes))
}

/// openapi `ChildSummary`.
pub fn child_json(child: &LinkedChild) -> Value {
    json!({
        "student_id": child.student_id,
        "name": display_name(child.name_ar.as_deref(), child.name_latin.as_deref()),
        "is_payer": child.is_payer,
        "status": child.status,
    })
}

/// openapi `StudentSummary` of a student on the enrolment queue (no number, no date of birth).
fn queue_item(h: &db::search::StudentHit) -> Value {
    json!({
        "student_id": h.student_id,
        "person_id": h.person_id,
        "school_number": h.school_number,
        "name_ar": h.name_ar,
        "name_latin": h.name_latin,
        "status": h.status.as_str(),
        "adult_learner": h.adult_learner,
        "attention": h.attention.iter().map(|a| a.as_str()).collect::<Vec<_>>(),
    })
}

/// openapi `Home` of the request's membership: the plain home of its role, for a guardian the
/// `children` section filled with the linked children, and for the administrator the
/// `enrolment_queue` section filled with the applicants and students needing attention (at most 20).
pub async fn home_json(req: &Request<'_>) -> db::Result<Value> {
    let mut body = plain_home_json(&req.actor);
    if req.actor.role == Role::Administrator {
        let queued = crate::students::enrolment_queue(req).await?;
        if let Some(sections) = body.get_mut("sections").and_then(Value::as_array_mut) {
            for section in sections.iter_mut().filter(|s| s["id"] == "enrolment_queue") {
                section["items"] = queued.iter().map(queue_item).collect();
                if !queued.is_empty() {
                    section.as_object_mut().map(|o| o.remove("empty_state"));
                }
            }
        }
    }
    // The schedule sections of feature 003 (T115): the teacher's next sessions, a student's classes today and the
    // office's groups today. Items are openapi `SessionView`s.
    {
        use crate::schedule::{Home, session_json};
        let tr = crate::page::translator_for_actor(&req.actor);
        let session_json = |v: &db::timetable::reads::SessionView| session_json(v, tr);
        let (section, items): (&str, Vec<Value>) = match crate::schedule::home_data(req).await? {
            Home::Teacher(views) => ("next_session", views.iter().map(session_json).collect()),
            Home::Student { sessions, .. } => ("todays_classes", sessions.iter().map(session_json).collect()),
            Home::Office { today, .. } => (
                "todays_groups",
                today.groups.iter().flat_map(|(_, _, views)| views.iter()).map(session_json).collect(),
            ),
            Home::Nothing => ("", Vec::new()),
        };
        if !items.is_empty()
            && let Some(sections) = body.get_mut("sections").and_then(Value::as_array_mut)
        {
            for s in sections.iter_mut().filter(|s| s["id"] == section) {
                s["items"] = Value::Array(items.clone());
                s.as_object_mut().map(|o| o.remove("empty_state"));
            }
        }
    }
    if req.actor.role == Role::Guardian {
        let today = crate::students::today(req).await?;
        let linked = crate::family::children(req, today).await?;
        if let Some(sections) = body.get_mut("sections").and_then(Value::as_array_mut) {
            for section in sections.iter_mut().filter(|s| s["id"] == "children") {
                section["items"] = linked.iter().map(child_json).collect();
                if !linked.is_empty() {
                    section.as_object_mut().map(|o| o.remove("empty_state"));
                }
            }
        }
    }
    // 005 FR-017: the phones offer «مراسلة المدرسة» only when this is true.
    if matches!(req.actor.role, Role::Guardian | Role::Student) {
        let children = db::inbox::question_children(req).await.map_err(|e| match e {
            db::inbox::Refusal::Db(e) => e,
            _ => db::Error::Data("question children refused".into()),
        })?;
        body["can_message_school"] = json!(!children.is_empty());
    }
    Ok(body)
}

/// 064 FR-032: the change cards of the guardian's Home.
async fn change_cards(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let cards = crate::family_changes::cards(&req, crate::page::translator_for_actor(&req.actor)).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "cards": cards })))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dismiss {
    student_id: Uuid,
    items: Vec<ItemRef>,
}

#[derive(serde::Deserialize)]
struct ItemRef {
    source: String,
    id: Uuid,
}

/// «فهمت» (064 FR-032b).
async fn dismiss_changes(auth: Auth, Extension(db): Extension<Db>, body: axum::body::Bytes) -> Result<Response, Problem> {
    let body: Dismiss = serde_json::from_slice(&body).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let known = |s: &str| matches!(s, "timetable_change" | "session_cancellation" | "extra_session");
    if !(1..=20).contains(&body.items.len()) || !body.items.iter().all(|i| known(&i.source)) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let items: Vec<(String, Uuid)> = body.items.into_iter().map(|i| (i.source, i.id)).collect();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian || !db::timetable_changes::family::dismiss(&req, body.student_id, &items).await.map_err(|e| auth.internal(e))? {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(axum::response::IntoResponse::into_response(StatusCode::NO_CONTENT))
}

async fn children(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = crate::students::today(&req).await.map_err(|e| auth.internal(e))?;
    let linked = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
    let body = Value::Array(linked.iter().map(child_json).collect());
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// openapi `ChildProfile` of a record the policy let the caller see: the date of birth and sex when
/// the policy allows them, the relationship for a guardian, and the groups from feature 003.
fn profile_json_with_groups(record: &db::students::Record, birth_sex: bool, relationship: Option<&str>, groups: Value) -> Value {
    let mut out = json!({
        "student_id": record.student_id,
        "name_ar": record.name_ar,
        "name_latin": record.name_latin,
        "school_number": record.school_number,
        "status": record.status.as_str(),
    });
    if birth_sex {
        out["date_of_birth"] = json!(record.date_of_birth.to_string());
        out["sex"] = json!(record.sex.as_str());
    }
    if let Some(r) = relationship {
        out["relationship"] = json!(r);
    }
    out["groups"] = groups;
    if let Some((revision, _)) = record.photo {
        out["photo_revision"] = json!(revision);
    }
    out
}

async fn profile_json(req: &db::context::Request<'_>, record: &db::students::Record, birth_sex: bool, relationship: Option<&str>) -> db::Result<Value> {
    let groups = crate::api::students::students::groups_json(req, record.student_id).await?;
    Ok(profile_json_with_groups(record, birth_sex, relationship, groups))
}

/// `GET /children/{studentId}`: a linked child's profile. 403 without a current link (the same answer
/// for a sibling, another payer's child and an id that does not exist), so nothing is discoverable.
async fn child(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let student_id = params.get("studentId").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let loaded = crate::family::load_child(&req, student_id).await.map_err(|e| auth.internal(e))?;
    let child = match loaded {
        Ok(child) => child,
        Err(crate::family::Refusal::Forbidden) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(crate::family::Refusal::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
    };
    let relationship = child.relationship.as_ref().map(|c| c.relationship.as_str());
    let mut body = profile_json_with_groups(&child.record, child.birth_sex, relationship, child.groups);
    if let Some(photo) = crate::profile_photos::inline_media(&req.actor, &services, child.record.person_id, child.record.photo).await {
        body["photo"] = json!(photo);
    }
    Ok(reply(StatusCode::OK, &body))
}

/// `GET /me/student`: the student's own profile. 403 for any other role.
async fn own_profile(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Student {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(own) = crate::family::load_own(&req).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let mut body = profile_json(&req, &own.record, own.birth_sex, None).await.map_err(|e| auth.internal(e))?;
    if let Some(photo) = crate::profile_photos::inline_media(&req.actor, &services, own.record.person_id, own.record.photo).await {
        body["photo"] = json!(photo);
    }
    Ok(reply(StatusCode::OK, &body))
}
