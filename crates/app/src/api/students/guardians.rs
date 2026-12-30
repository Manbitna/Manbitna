//! Guardian search, record, number and desk verification, API (feature 002 T063, T100; openapi
//! `/m/{membershipId}/guardians…`). `GET /guardians/{guardianId}` and `PATCH` read and correct the
//! guardian, `POST …/number` changes the registered number and `POST …/verify` records the desk check
//! (US4). The search: guardians by
//! name and, with `contact_visibility`, by the last digits of their number. Director and
//! administrator only (403 otherwise). `phone_display` and `phone_verified` are present only for a
//! holder of `contact_visibility`: the keys are absent, never `null`, without it.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Action;
use serde::Deserialize;
use serde_json::{Value, json};

use super::students::{coded, conflict_response, invalid, limit_of};
use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::students::Code;
use crate::web::students::guardians::{every_guardian, in_view};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/guardians";
    Router::new()
        .route(base, get(list))
        .route(&format!("{base}/print"), axum::routing::post(print))
        .route(&format!("{base}/{{guardianId}}"), get(read).patch(patch))
        .route(&format!("{base}/{{guardianId}}/number"), axum::routing::post(number))
        .route(&format!("{base}/{{guardianId}}/verify"), axum::routing::post(verify))
        .route(&format!("{base}/{{guardianId}}/merge"), get(merge_review).post(merge))
}

/// openapi `GuardianSummary`.
pub fn hit_json(hit: &db::search::GuardianHit, contact: bool, region: &str) -> Value {
    let mut out = json!({
        "guardian_id": hit.guardian_id,
        "person_id": hit.person_id,
        "name_ar": hit.name_ar,
        "name_latin": hit.name_latin,
        "children_count": hit.children,
        "identity_verified": hit.identity_verified,
    });
    if let (true, Some(n)) = (contact, &hit.number) {
        out["phone_display"] = json!(domain::phone::display(&n.number_e164, region));
        out["phone_verified"] = json!(n.verified_at.is_some());
    }
    out
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let bad = |field: &str| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.translator = tr;
        p.errors.insert(field.to_string(), tr.t("validation-choice-invalid"));
        p
    };
    let offset = match query.get("cursor").filter(|c| !c.is_empty()) {
        Some(c) => c.strip_prefix("o:").and_then(|n| n.parse::<usize>().ok()).ok_or_else(|| bad("cursor"))?,
        None => 0,
    };
    let limit = db::search::page_size(limit_of(&query).ok_or_else(|| bad("limit"))?) as usize;
    let q = query.get("q").map(|q| q.trim().to_string()).unwrap_or_default();
    let Some((hits, contact)) = every_guardian(&req, &q).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    // As on the web: the number's state is contact data, so its view needs the grant.
    let view = query.get("view").map(String::as_str).filter(|v| contact || *v != "unverified").unwrap_or("all");
    let mut shown: Vec<_> = hits.iter().filter(|h| in_view(h, view)).collect();
    if query.get("sort").is_some_and(|s| s == "-name") {
        shown.reverse();
    }
    let count = |key: &str| hits.iter().filter(|h| in_view(h, key)).count();
    let mut views = vec![json!({ "key": "all", "count": hits.len() }), json!({ "key": "identity", "count": count("identity") })];
    if contact {
        views.push(json!({ "key": "unverified", "count": count("unverified") }));
    }
    let region = req.actor.school.phone_region.as_str();
    let mut items: Vec<Value> = shown.iter().skip(offset).take(limit).map(|h| hit_json(h, contact, region)).collect();
    crate::web::invite::add_accounts(&req, &mut items).await.map_err(|e| auth.internal(e))?;
    let body = json!({
        "items": items,
        "next_cursor": (offset + limit < shown.len()).then(|| format!("o:{}", offset + limit)),
        "views": views,
        "total": shown.len(),
    });
    Ok(reply(StatusCode::OK, &body))
}

/// `POST /guardians/print` (046 FR-023): the selected guardians, or every result of the state.
async fn print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let body: crate::web::listing::ApiPrint = read_json(&headers, &body)?;
    crate::web::students::guardians::print_form(auth, &db, &services, &body.form(&[])).await
}

// ---------------------------------------------------------------------------------------------
// The guardian record, number and desk verification (user story 4; T100)

#[derive(Debug, Default, Deserialize)]
struct ApiGuardianUpdate {
    name_ar: Option<String>,
    name_latin: Option<Value>,
    email: Option<Value>,
    contact_language: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ApiNumberChange {
    phone: Option<String>,
    reason: Option<String>,
    confirmations: Option<ApiNumberConfirmations>,
}

#[derive(Debug, Default, Deserialize)]
struct ApiNumberConfirmations {
    shared_phone: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
struct ApiVerify {
    document: Option<String>,
    verify_number: Option<bool>,
    student_ids: Option<Vec<uuid::Uuid>>,
}

fn guardian_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<uuid::Uuid, Problem> {
    params.get("guardianId").and_then(|p| uuid::Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn stamp_json(s: &db::relationships::DeskStamp) -> Value {
    json!({
        "verified": true,
        "verified_at": s.verified_at.to_rfc3339(),
        "document": s.document,
        "verified_by_name": crate::page::display_name(s.verified_by_name_ar.as_deref(), s.verified_by_name_latin.as_deref()),
    })
}

/// openapi `GuardianDetail`: the guardian with their children (archived ones included). The contact,
/// the number history and the guardians sharing the number are present only for a holder of
/// `contact_visibility`: the keys are absent, never `null`.
pub fn guardian_detail_json(g: &crate::links::GuardianLoaded, region: &str) -> Value {
    let mut out = json!({
        "guardian_id": g.row.guardian_id,
        "person_id": g.row.person_id,
        "name_ar": g.row.name_ar,
        "name_latin": g.row.name_latin,
        "children_count": g.children.len(),
        "identity_verified": g.row.identity.is_some(),
        "children": g.children.iter().map(|c| {
            let mut child = json!({
                "student": {
                    "student_id": c.student_id,
                    "person_id": c.person_id,
                    "school_number": c.school_number,
                    "name_ar": c.name_ar,
                    "name_latin": c.name_latin,
                    "status": c.status,
                },
                "link_id": c.link_id,
                "relationship": c.relationship,
                "priority": c.priority,
                "starts_on": c.starts_on.to_string(),
                "flags": {
                    "receives_attendance": c.receives_attendance,
                    "can_see_charges": c.can_see_charges,
                    "is_payer": c.is_payer,
                },
                "verification": c.link_verification.as_ref().map_or_else(|| json!({ "verified": false }), stamp_json),
            });
            if let Some(change) = g.scheduled.iter().find(|s| s.student_id == c.student_id) {
                child["scheduled_change"] = super::students::scheduled_json(change);
            }
            child
        }).collect::<Vec<_>>(),
        "account": match &g.row.account {
            Some(a) => json!({ "membership_id": a.membership_id, "status": a.status }),
            None => json!({ "membership_id": null, "status": "none" }),
        },
    });
    if let Some((id, ar, latin)) = &g.row.merged_into {
        out["merged_into"] = json!({ "guardian_id": id, "name": crate::page::display_name(ar.as_deref(), latin.as_deref()) });
    }
    if let Some(stamp) = &g.row.identity {
        out["identity_verification"] = stamp_json(stamp);
    }
    if g.contact {
        let mut contact = serde_json::Map::new();
        if let Some(n) = &g.number {
            contact.insert("phone_e164".into(), json!(n.number_e164));
            contact.insert("phone_display".into(), json!(domain::phone::display(&n.number_e164, region)));
            contact.insert("phone_verified_at".into(), json!(n.verified_at.map(|t| t.to_rfc3339())));
            out["phone_display"] = json!(domain::phone::display(&n.number_e164, region));
        }
        let verified = g.number.as_ref().is_some_and(|n| n.verified_at.is_some());
        contact.insert("phone_verified".into(), json!(verified));
        out["phone_verified"] = json!(verified);
        contact.insert("email".into(), json!(g.row.email));
        contact.insert("contact_language".into(), json!(g.row.contact_language.as_str()));
        out["contact"] = Value::Object(contact);
        out["other_guardians_on_number"] = json!(g
            .shared_with
            .iter()
            .map(|m| json!({
                "guardian_id": m.guardian_id,
                "name": crate::page::display_name(m.name_ar.as_deref(), m.name_latin.as_deref()),
            }))
            .collect::<Vec<_>>());
        out["number_history"] = json!(g
            .number_history
            .iter()
            .map(|n| json!({
                "phone_masked": n.masked,
                "starts_on": n.starts_on.to_string(),
                "ends_on": n.ends_on.map(|d| d.to_string()),
                "ended_reason": n.ended_reason,
                "verified": n.verified,
            }))
            .collect::<Vec<_>>());
    }
    out
}

async fn detail_of(auth: &Auth, req: &db::context::Request<'_>, guardian_id: uuid::Uuid) -> Result<Value, Problem> {
    let Some(loaded) = crate::links::load_guardian(req, guardian_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let mut body = guardian_detail_json(&loaded, req.actor.school.phone_region.as_str());
    crate::web::invite::add_accounts(req, std::slice::from_mut(&mut body)).await.map_err(|e| auth.internal(e))?;
    Ok(body)
}

/// `GET /guardians/{guardianId}`: director and administrator.
async fn read(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::SearchGuardians) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let body = detail_of(&auth, &req, guardian_id).await?;
    Ok(reply(StatusCode::OK, &body))
}

/// `PATCH /guardians/{guardianId}`: correct the name, the language and the email (audited). The email
/// needs `contact_visibility`.
async fn patch(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiGuardianUpdate = read_json(&headers, &body)?;
    // `null` clears a Latin name or an email: any present key counts, whatever its value.
    let text = |v: &Option<Value>| v.as_ref().map(|v| v.as_str().unwrap_or_default().to_string());
    let input = crate::links::GuardianInput {
        name_ar: b.name_ar,
        name_latin: text(&b.name_latin),
        email: text(&b.email),
        contact_language: b.contact_language,
    };
    match crate::links::update_guardian(&req, guardian_id, &input).await.map_err(|e| auth.internal(e))? {
        crate::links::GuardianUpdateOutcome::Saved(_) => {
            let detail = detail_of(&auth, &req, guardian_id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &detail))
        }
        crate::links::GuardianUpdateOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        crate::links::GuardianUpdateOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        crate::links::GuardianUpdateOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        crate::links::GuardianUpdateOutcome::Problem(code) => Ok(coded(tr, code)),
    }
}

/// `POST /guardians/{guardianId}/number`: change the registered number (needs `contact_visibility`).
/// The old number stays in the history and the new one is unverified. A number another guardian holds
/// answers `409 phone_in_use` until `confirmations.shared_phone`.
async fn number(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiNumberChange = read_json(&headers, &body)?;
    let shared = b.confirmations.and_then(|c| c.shared_phone).unwrap_or(false);
    let outcome = crate::links::change_number(&req, guardian_id, &b.phone.unwrap_or_default(), &b.reason.unwrap_or_default(), shared, (config.now_ms)())
        .await
        .map_err(|e| auth.internal(e))?;
    use crate::links::NumberOutcome as N;
    match outcome {
        N::Changed | N::Unchanged => {
            let detail = detail_of(&auth, &req, guardian_id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &detail))
        }
        N::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        N::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        N::Invalid(errors) => {
            // An unparseable number is its own code, like the enrolment's.
            if errors.iter().any(|(path, _)| path == "phone") {
                return Ok(coded(tr, Code::PhoneInvalid));
            }
            Err(invalid(&auth, tr, &errors))
        }
        N::Conflict(matches) => {
            let findings = db::students::Findings { duplicates: Vec::new(), phones: matches };
            Ok(conflict_response(tr, &findings, &req.actor))
        }
    }
}

/// `POST /guardians/{guardianId}/verify`: one desk check. The guardian's identity and the chosen links
/// (default every current link) are always stamped; the number only with `verify_number` for a holder
/// of `contact_visibility` (asking for it without the grant answers 403). Never a document number.
async fn verify(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::VerifyDeskIdentity) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiVerify = read_json(&headers, &body)?;
    let input = crate::links::VerifyInput { document: b.document.unwrap_or_default(), verify_number: b.verify_number, student_ids: b.student_ids };
    match crate::links::verify(&req, guardian_id, &input).await.map_err(|e| auth.internal(e))? {
        crate::links::VerifyOutcome::Verified(_) => {
            let detail = detail_of(&auth, &req, guardian_id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &detail))
        }
        crate::links::VerifyOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        crate::links::VerifyOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        crate::links::VerifyOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
    }
}

// ---------------------------------------------------------------------------------------------
// Merge a duplicate (002 FR-026)

#[derive(Debug, Default, Deserialize)]
struct ApiMerge {
    into_guardian_id: Option<uuid::Uuid>,
    reason: Option<String>,
    unite_flags: Option<bool>,
    verification_document: Option<String>,
}

/// `GET /guardians/{guardianId}/merge?into=`: what merging this duplicate would move, for the review.
async fn merge_review(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let into = query.get("into").and_then(|id| uuid::Uuid::parse_str(id).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let r = crate::links::merge_review(&req, guardian_id, into).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let person = |g: &db::guardians::GuardianRow| json!({ "guardian_id": g.guardian_id, "person_id": g.person_id, "name_ar": g.name_ar, "name_latin": g.name_latin });
    let mut body = json!({
        "duplicate": person(&r.duplicate),
        "keep": person(&r.keep),
        "children": r.children.iter().map(|c| json!({
            "student_id": c.student_id,
            "name_ar": c.name_ar,
            "name_latin": c.name_latin,
            "relationship": c.relationship.as_str(),
            "flags": { "receives_attendance": c.receives_attendance, "can_see_charges": c.can_see_charges, "is_payer": c.is_payer },
            "shared": c.shared,
            "flags_differ": c.flags_differ,
        })).collect::<Vec<_>>(),
        "duplicate_has_account": r.duplicate_has_account,
        "pending_invitation": r.pending_invitation,
    });
    if may(&req.actor, Action::ViewTuition) {
        body["outstanding"] = json!(r.outstanding);
    }
    Ok(reply(StatusCode::OK, &body))
}

/// `POST /guardians/{guardianId}/merge`: the duplicate's links pass to `into_guardian_id` from today.
/// Answers the kept guardian. `409 merge_flags_differ` until `unite_flags` says whether a shared
/// child's flags are united.
async fn merge(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiMerge = read_json(&headers, &body)?;
    let input = crate::links::MergeInput {
        into: b.into_guardian_id,
        reason: b.reason.unwrap_or_default(),
        unite_flags: b.unite_flags,
        verification: b.verification_document.unwrap_or_default(),
    };
    use crate::links::MergeOutcome as M;
    match crate::links::merge_guardian(&req, guardian_id, &input).await.map_err(|e| auth.internal(e))? {
        M::Merged { into, .. } => {
            let body = detail_of(&auth, &req, into).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        M::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        M::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        M::Problem(code @ Code::MergeFlagsDiffer) => Ok(super::students::needs_response(tr, code, &["unite_flags"])),
        M::Problem(code) => Ok(coded(tr, code)),
    }
}
