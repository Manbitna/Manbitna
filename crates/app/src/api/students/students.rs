//! Students, API (feature 002 T042, T063; contracts/openapi.yaml `/m/{membershipId}/students…`): search
//! and list students, enrol a student with their guardians, read the record, correct it. The same
//! rules and the same audit trail as the web pages: both call `crate::students`.
//!
//! An advisory finding answers `409` with `needs` and `matches` and writes nothing; the client
//! resends the same body with `confirmations` (research R14). The `contact` object of a guardian
//! is present only for a caller holding `contact_visibility`: the key is absent, never `null`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Actor;
use db::students::Findings;
use domain::Action;
use domain::ports::EnrolmentPort;
use i18n::Translator;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply, validation};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::students::{
    Code, CorrectOutcome, CorrectionInput, DirectoryPage, DirectoryQuery, DirectoryView, EnrolInput, EnrolOutcome, GuardianInput, LoadError, Loaded,
    Perms, directory_views, view_count, view_statuses,
};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/students";
    Router::new()
        .route(base, get(list).post(create))
        .route(&format!("{base}/print"), get(print).post(print_selection))
        .route(&format!("{base}/print-cards"), axum::routing::post(print_cards))
        .route(&format!("{base}/insurance"), axum::routing::post(mark_insurance))
        .route(&format!("{base}/{{studentId}}"), get(read).patch(patch))
        .route(&format!("{base}/{{studentId}}/status"), axum::routing::post(status))
        .route(&format!("{base}/{{studentId}}/history"), get(history))
}

// ---------------------------------------------------------------------------------------------
// Request bodies

#[derive(Debug, Default, Deserialize)]
pub struct ApiLink {
    pub relationship: Option<String>,
    pub priority: Option<i16>,
    pub receives_attendance: Option<bool>,
    pub can_see_charges: Option<bool>,
    pub is_payer: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ApiNewGuardian {
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub person_id: Option<Uuid>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub contact_language: Option<String>,
}

/// `GuardianAttach`. `verification_document` is an addition to the contract: the desk check the
/// web form has (the kind of document seen), so both surfaces can stamp at enrolment.
#[derive(Debug, Default, Deserialize)]
pub struct ApiAttach {
    pub send_invitation: Option<bool>,
    pub guardian_id: Option<Uuid>,
    pub new_guardian: Option<ApiNewGuardian>,
    pub link: Option<ApiLink>,
    pub starts_on: Option<String>,
    pub verification_document: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ApiConfirmations {
    pub distinct_from: Option<Vec<Uuid>>,
    pub shared_phone: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ApiStudentCreate {
    pub submission_id: Option<Uuid>,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub sex: Option<String>,
    pub date_of_birth: Option<String>,
    pub school_number: Option<String>,
    pub adult_learner: Option<bool>,
    pub status: Option<String>,
    pub enrolled_on: Option<String>,
    pub group_id: Option<String>,
    pub capacity_override_reason: Option<String>,
    pub guardians: Option<Vec<ApiAttach>>,
    pub confirmations: Option<ApiConfirmations>,
    pub photo: Option<String>,
}

/// A `GuardianAttach` as the shared input of `crate::students`.
pub fn attach_input(a: &ApiAttach) -> GuardianInput {
    let link = a.link.as_ref();
    let new = a.new_guardian.as_ref();
    GuardianInput {
        guardian_id: a.guardian_id,
        person_id: new.and_then(|n| n.person_id),
        name_ar: new.and_then(|n| n.name_ar.clone()).unwrap_or_default(),
        name_latin: new.and_then(|n| n.name_latin.clone()).unwrap_or_default(),
        email: new.and_then(|n| n.email.clone()).unwrap_or_default(),
        send_invitation: a.send_invitation.unwrap_or(false),
        phone: new.and_then(|n| n.phone.clone()).unwrap_or_default(),
        language: new.and_then(|n| n.contact_language.clone()).unwrap_or_default(),
        relationship: link.and_then(|l| l.relationship.clone()).unwrap_or_default(),
        priority: link.and_then(|l| l.priority),
        receives_attendance: link.and_then(|l| l.receives_attendance).unwrap_or(true),
        can_see_charges: link.and_then(|l| l.can_see_charges).unwrap_or(false),
        is_payer: link.and_then(|l| l.is_payer).unwrap_or(false),
        verification: a.verification_document.clone().unwrap_or_default(),
        starts_on: a.starts_on.clone().unwrap_or_default(),
    }
}

// ---------------------------------------------------------------------------------------------
// Answers

fn problem_body(tr: Translator, code: Code, status: StatusCode) -> Value {
    json!({ "type": "about:blank", "title": tr.t(code.title_key()), "status": status.as_u16(), "code": code.as_str() })
}

fn problem_response(status: StatusCode, body: &Value) -> Response {
    let mut response = (status, body.to_string()).into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/problem+json"));
    response
}

/// A refusal with a stable `code` of this contract.
pub fn coded(tr: Translator, code: Code) -> Response {
    problem_response(code.status(), &problem_body(tr, code, code.status()))
}

/// `ConflictMatch` objects for the findings of an enrolment (`matches` of the 409).
pub fn matches_json(findings: &Findings, actor: &Actor) -> Vec<Value> {
    let mut out = Vec::new();
    for m in &findings.duplicates {
        out.push(json!({
            "kind": "student",
            "basis": m.basis,
            "student": {
                "student_id": m.student_id,
                "person_id": m.person_id,
                "school_number": m.school_number,
                "name_ar": m.name_ar,
                "name_latin": m.name_latin,
                "status": m.status.as_str(),
                "date_of_birth": m.date_of_birth.to_string(),
            },
        }));
    }
    for m in &findings.phones {
        out.push(json!({
            "kind": "guardian",
            "basis": "phone",
            "guardian": {
                "guardian_id": m.guardian_id,
                "person_id": m.person_id,
                "name_ar": m.name_ar,
                "name_latin": m.name_latin,
                "identity_verified": m.identity_verified,
                "children_names": m.children,
            },
            "guardian_index": m.section,
        }));
    }
    let _ = actor;
    out
}

/// The `409` of an advisory finding: `needs` and `matches`, nothing written.
pub fn conflict_response(tr: Translator, findings: &Findings, actor: &Actor) -> Response {
    let code = Code::of_findings(findings);
    let mut body = problem_body(tr, code, StatusCode::CONFLICT);
    body["needs"] = json!(findings.needs());
    body["matches"] = json!(matches_json(findings, actor));
    problem_response(StatusCode::CONFLICT, &body)
}

/// The `409` of a refusal that a confirmation can lift: `needs` names the `confirmations` field.
pub fn needs_response(tr: Translator, code: Code, needs: &[&str]) -> Response {
    let mut body = problem_body(tr, code, StatusCode::CONFLICT);
    body["needs"] = json!(needs);
    body["matches"] = json!([]);
    problem_response(StatusCode::CONFLICT, &body)
}

/// A `validation_failed` problem with a message per field path.
pub fn invalid(auth: &Auth, tr: Translator, errors: &crate::students::Errors) -> Problem {
    let mut p = validation(&axum::http::HeaderMap::new(), &[]);
    p.surface = auth.surface;
    p.translator = tr;
    for (path, key) in errors {
        p.errors.insert(path.clone(), tr.t(key));
    }
    p
}

// ---------------------------------------------------------------------------------------------
// openapi `StudentDetail`

fn contact_json(g: &db::relationships::GuardianLinkView, region: &str) -> Option<Value> {
    let c = g.contact.as_ref()?;
    let mut out = Map::new();
    if let Some(n) = &c.number {
        out.insert("phone_e164".into(), json!(n.number_e164));
        out.insert("phone_display".into(), json!(domain::phone::display(&n.number_e164, region)));
        out.insert("phone_verified_at".into(), json!(n.verified_at.map(|t| t.to_rfc3339())));
    }
    out.insert("phone_verified".into(), json!(c.number.as_ref().is_some_and(|n| n.verified_at.is_some())));
    out.insert("email".into(), json!(c.email));
    out.insert("contact_language".into(), json!(c.language));
    Some(Value::Object(out))
}

/// openapi `GuardianLinkView`, narrowed for the caller: flags and verification for the office
/// (a finance officer gets `is_payer` and `can_see_charges` only), names and relationship for a
/// teacher, `contact` only when the policy allowed it.
pub fn link_json(g: &db::relationships::GuardianLinkView, perms: &Perms, region: &str, scheduled: &[db::relationships::ScheduledLinkChange]) -> Value {
    let mut out = json!({
        "link_id": g.link_id,
        "guardian_id": g.guardian_id,
        "person_id": g.person_id,
        "name_ar": g.name_ar,
        "name_latin": g.name_latin,
        "relationship": g.relationship,
        "priority": g.priority,
        "starts_on": g.starts_on.to_string(),
    });
    if perms.flags {
        if perms.role == domain::Role::FinanceOfficer {
            out["flags"] = json!({ "can_see_charges": g.can_see_charges, "is_payer": g.is_payer });
        } else {
            out["flags"] = json!({
                "receives_attendance": g.receives_attendance,
                "can_see_charges": g.can_see_charges,
                "is_payer": g.is_payer,
            });
        }
    }
    if perms.flags && perms.write {
        out["verification"] = match &g.link_verification {
            Some(s) => json!({
                "verified": true,
                "verified_at": s.verified_at.to_rfc3339(),
                "document": s.document,
                "verified_by_name": crate::page::display_name(s.verified_by_name_ar.as_deref(), s.verified_by_name_latin.as_deref()),
            }),
            None => json!({ "verified": false }),
        };
    }
    if perms.flags
        && perms.write
        && let Some(change) = scheduled.iter().find(|c| c.guardian_id == g.guardian_id)
    {
        out["scheduled_change"] = scheduled_json(change);
    }
    if let Some(contact) = contact_json(g, region) {
        out["contact"] = contact;
    }
    out
}

/// openapi `ScheduledChange`: the date, and either `ends` or the fields the next period changes
/// (`flags` holds only the flags that change).
pub fn scheduled_json(c: &db::relationships::ScheduledLinkChange) -> Value {
    let mut out = json!({ "effective_on": c.effective_on.to_string() });
    if c.ends {
        out["ends"] = json!(true);
        return out;
    }
    if let Some(r) = &c.relationship {
        out["relationship"] = json!(r);
    }
    if let Some(p) = c.priority {
        out["priority"] = json!(p);
    }
    let mut flags = Map::new();
    if let Some(v) = c.receives_attendance {
        flags.insert("receives_attendance".into(), json!(v));
    }
    if let Some(v) = c.can_see_charges {
        flags.insert("can_see_charges".into(), json!(v));
    }
    if let Some(v) = c.is_payer {
        flags.insert("is_payer".into(), json!(v));
    }
    if !flags.is_empty() {
        out["flags"] = Value::Object(flags);
    }
    out
}

/// openapi `StudentSummary` plus the fields of `StudentDetail`.
pub async fn detail_json(req: &db::context::Request<'_>, loaded: &Loaded, warnings: &[&str]) -> db::Result<Value> {
    let groups = groups_json(req, loaded.record.student_id).await?;
    let mut body = detail_json_with_groups(req, loaded, warnings, groups);
    add_invite_states(req, &mut body).await?;
    Ok(body)
}

/// 057: the pupil's own `account`, and each guardian's, read in one statement (057 research R1).
async fn add_invite_states(req: &db::context::Request<'_>, body: &mut Value) -> db::Result<()> {
    let Some(mut items) = body.get_mut("guardians").and_then(Value::as_array_mut).map(std::mem::take) else {
        return crate::web::invite::add_accounts(req, std::slice::from_mut(body)).await;
    };
    items.push(body.take());
    let added = crate::web::invite::add_accounts(req, &mut items).await;
    *body = items.pop().unwrap_or_default();
    body["guardians"] = Value::Array(items);
    added
}

/// 049: a record's status, for the office; anyone else gets no field.
pub(crate) async fn add_insured(req: &db::context::Request<'_>, person: Uuid, body: &mut Value) -> db::Result<()> {
    if may(&req.actor, domain::Action::ManageInsurance)
        && let Some(status) = db::insurance::statuses(&req.tx, db::insurance::Rows::Persons, &[person]).await?.get(&person)
    {
        body["insured"] = json!(status.insured);
    }
    Ok(())
}

/// Same as [`detail_json`] when the caller already knows the groups (e.g. `[]` for a newly enrolled student).
pub fn detail_json_with_groups(req: &db::context::Request<'_>, loaded: &Loaded, warnings: &[&str], groups: Value) -> Value {
    let r = &loaded.record;
    let region = req.actor.school.phone_region.as_str();
    let scheduled = &loaded.scheduled;
    let mut out = json!({
        "student_id": r.student_id,
        "person_id": r.person_id,
        "school_number": r.school_number,
        "name_ar": r.name_ar,
        "name_latin": r.name_latin,
        "status": r.status.as_str(),
        "adult_learner": r.adult_learner,
        "status_since": r.status_since.to_string(),
        "guardians": loaded.guardians.iter().map(|g| link_json(g, &loaded.perms, region, scheduled)).collect::<Vec<_>>(),
        "permissions": {
            "can_edit": loaded.perms.write,
            "can_view_contacts": loaded.perms.contact,
            "can_verify": loaded.perms.write,
            "can_call": loaded.perms.contact,
        },
    });
    // 049: for the office only.
    if may(&req.actor, domain::Action::ManageInsurance) {
        out["insured"] = json!(r.insured);
    }
    if loaded.perms.birth_sex {
        out["date_of_birth"] = json!(r.date_of_birth.to_string());
        out["sex"] = json!(r.sex.as_str());
    }
    if let Some(first) = loaded.guardians.first() {
        out["primary_guardian"] = json!({
            "guardian_id": first.guardian_id,
            "name": crate::page::display_name(first.name_ar.as_deref(), first.name_latin.as_deref()),
            "relationship": first.relationship,
        });
    }
    if loaded.perms.write {
        out["account"] = match &r.account {
            Some(a) => json!({ "membership_id": a.membership_id, "status": a.status }),
            None => json!({ "membership_id": null, "status": "none" }),
        };
    }
    out["groups"] = groups;
    if let Some((revision, _)) = r.photo {
        out["photo_revision"] = json!(revision);
    }
    if !warnings.is_empty() {
        out["warnings"] = json!(warnings);
    }
    out
}

/// The groups of a student (openapi `GroupEnrolmentSummary`), from feature 003 through the port.
pub async fn groups_json(req: &db::context::Request<'_>, student_id: Uuid) -> db::Result<Value> {
    let groups = crate::Enrolments::new(req).list_for_student(student_id).await.map_err(|e| db::Error::Data(e.to_string()))?;
    Ok(json!(
        groups
            .iter()
            .map(|g| json!({
                "id": g.id,
                "group_id": g.group_id,
                "group_label": g.group_label,
                "programme_name": g.programme_name,
                "starts_on": g.starts_on.to_string(),
                "ends_on": g.ends_on.map(|d| d.to_string()),
                "ended_reason": g.ended_reason,
            }))
            .collect::<Vec<_>>()
    ))
}

fn refusal(auth: &Auth, e: LoadError) -> Problem {
    auth.problem(match e {
        LoadError::NotFound => ProblemCode::NotFound,
        LoadError::Forbidden => ProblemCode::Forbidden,
    })
}

pub fn student_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("studentId").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

// ---------------------------------------------------------------------------------------------
// openapi `StudentPage`: search and list

pub(crate) fn brief_json(g: &db::search::GuardianBrief) -> Value {
    json!({
        "guardian_id": g.guardian_id,
        "name": crate::page::display_name(g.name_ar.as_deref(), g.name_latin.as_deref()),
        "relationship": g.relationship.map(|r| r.as_str()),
    })
}

/// openapi `StudentSummary` of a search hit, narrowed for the caller: the date of birth for the
/// office only, `attention` for the office only, `matched_via` only when the query matched, and never
/// a number (the call action's input is the record's `contact`).
pub fn hit_json(hit: &db::search::StudentHit, view: &DirectoryView) -> Value {
    let mut out = json!({
        "student_id": hit.student_id,
        "person_id": hit.person_id,
        "school_number": hit.school_number,
        "name_ar": hit.name_ar,
        "name_latin": hit.name_latin,
        "status": hit.status.as_str(),
        "adult_learner": hit.adult_learner,
    });
    if view.birth_sex {
        out["date_of_birth"] = json!(hit.date_of_birth.to_string());
    }
    if let Some(via) = hit.matched_via {
        out["matched_via"] = json!(via.as_str());
    }
    // An addition to the contract: the guardian a `guardian_name` or `guardian_phone` hit matched
    // through, so the client can say "عبر: الأم فاطمة".
    if let Some(g) = &hit.via {
        out["via_guardian"] = brief_json(g);
    }
    if let Some(g) = &hit.primary {
        out["primary_guardian"] = brief_json(g);
    }
    if view.office {
        out["attention"] = json!(hit.attention.iter().map(|a| a.as_str()).collect::<Vec<_>>());
    }
    out
}

/// The `limit` of a request: `None` when absent, `Some(None)` when it is not a number.
pub fn limit_of(query: &HashMap<String, String>) -> Option<Option<i64>> {
    match query.get("limit") {
        None => Some(None),
        Some(text) => text.parse::<i64>().ok().map(Some),
    }
}

fn bad(auth: &Auth, tr: Translator, field: &str) -> Problem {
    let mut p = auth.problem(ProblemCode::ValidationFailed);
    p.translator = tr;
    p.errors.insert(field.to_string(), tr.t("validation-choice-invalid"));
    p
}

/// `GET /students?q=&status=&attention=&view=&group=&guardian=&sort=&cursor=&limit=`. Teachers get
/// only students in their reach; a guardian or a student answers 403. `view` (046) chooses the
/// statuses; without it `status` does, as before, and archived students are excluded unless it asks
/// for them. An unknown `view`, filter or `sort` value never fails the request.
async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let mut statuses = Vec::new();
    for word in query.get("status").map(String::as_str).unwrap_or_default().split(',').filter(|w| !w.is_empty()) {
        statuses.push(domain::students::StudentStatus::parse(word).ok_or_else(|| bad(&auth, tr, "status"))?);
    }
    let attention = match query.get("attention").filter(|a| !a.is_empty()) {
        Some(a) => Some(db::search::Attention::parse(a).ok_or_else(|| bad(&auth, tr, "attention"))?),
        None => None,
    };
    let views = directory_views(req.actor.role);
    let view = query.get("view").map(|v| views.iter().copied().find(|k| k == v).unwrap_or(views[0]));
    if let Some(view) = view {
        statuses = view_statuses(view);
    }
    let descending = query.get("sort").is_some_and(|s| s == "-name");
    let text = query.get("cursor").map(String::as_str).unwrap_or_default();
    let offset = text.strip_prefix("o:").filter(|_| descending).and_then(|n| n.parse::<i64>().ok()).filter(|n| *n >= 0);
    let cursor = match text {
        "" => None,
        _ if offset.is_some() => None,
        c => Some(db::search::Cursor::decode(c).ok_or_else(|| bad(&auth, tr, "cursor"))?),
    };
    let limit = limit_of(&query).ok_or_else(|| bad(&auth, tr, "limit"))?;
    let narrow = db::search::Narrow {
        // `group_id` is the name the MCP tool has always listed.
        group: query.get("group").or_else(|| query.get("group_id")).and_then(|g| Uuid::parse_str(g).ok()),
        ungrouped: req.actor.role.is_office() && query.get("group").is_some_and(|g| g == crate::web::students::directory::NO_GROUP),
        import: query.get("import").and_then(|g| Uuid::parse_str(g).ok()).filter(|_| req.actor.role.is_office()),
        guardian: query.get("guardian").and_then(|g| db::search::GuardianFilter::parse(g)),
        flagged: view == Some("attention") && attention.is_none(),
        ids: None,
        descending,
        offset: offset.unwrap_or(0),
        insured: query.get("insurance").and_then(|v| crate::web::listing::insured_value(v)).filter(|_| may(&req.actor, domain::Action::ManageInsurance)),
    };
    let dq = DirectoryQuery { q: query.get("q").map(|q| q.trim().to_string()).unwrap_or_default(), statuses, attention, cursor, limit };
    let forbidden = || auth.problem(ProblemCode::Forbidden);
    let counts = crate::students::directory_counts(&req, &dq, narrow).await.map_err(|e| auth.internal(e))?.ok_or_else(forbidden)?;
    let DirectoryPage { hits, next, view } = crate::students::directory_narrowed(&req, &dq, narrow).await.map_err(|e| auth.internal(e))?.ok_or_else(forbidden)?;
    let next_cursor = next.map(|n| if descending { format!("o:{}", narrow.offset + hits.len() as i64) } else { n.encode() });
    // The second line of the phone row names the pupil's groups; the first page brings the filter's choices.
    let role = req.actor.role;
    let grouped = role.is_office() || role == domain::Role::Teacher;
    let ids: Vec<Uuid> = hits.iter().map(|h| h.student_id).collect();
    let on = req.actor.school.today;
    let groups = if grouped { db::search::student_groups(&req.tx, &ids, on).await.map_err(|e| auth.internal(e))? } else { HashMap::new() };
    let families = crate::web::invite::Families::load(&req, &ids).await.map_err(|e| auth.internal(e))?;
    let office = may(&req.actor, domain::Action::ManageInsurance);
    let items: Vec<Value> = hits.iter().map(|h| {
        let mut item = hit_json(h, &view);
        if office {
            item["insured"] = json!(h.insured);
        }
        if let Some(account) = families.json(h.student_id) {
            item["guardians_account"] = account;
        }
        if let Some(mine) = groups.get(&h.student_id) {
            item["groups"] = json!(mine.iter().map(|(_, label)| label).collect::<Vec<_>>());
        }
        item
    }).collect();
    let choices = if grouped && text.is_empty() { db::search::student_group_choices(&req.tx, crate::students::directory_scope(&req.actor), on).await.map_err(|e| auth.internal(e))? } else { Vec::new() };
    let mut body = json!({
        "items": items,
        "next_cursor": next_cursor,
        "views": views.iter().map(|key| json!({ "key": key, "count": view_count(&counts, key) })).collect::<Vec<_>>(),
        "total": counts.total,
    });
    if grouped && text.is_empty() {
        body["group_choices"] = json!(choices.iter().map(|(id, label)| json!({ "id": id, "label": label })).collect::<Vec<_>>());
    }
    Ok(reply(StatusCode::OK, &body))
}

/// openapi `StudentPrint` (046): the state of the list and the selection.
#[derive(Debug, Default, Deserialize)]
pub struct ApiPrint {
    pub view: Option<String>,
    pub q: Option<String>,
    pub sort: Option<String>,
    pub title: Option<String>,
    /// The columns the screen shows (056 FR-016).
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub filters: HashMap<String, String>,
    #[serde(default)]
    pub ids: Vec<Uuid>,
    #[serde(default)]
    pub all: bool,
}

/// The same fields as the web's print form.
fn print_fields(body: ApiPrint) -> String {
    let mut out = form_urlencoded::Serializer::new(String::new());
    for (name, value) in [("view", body.view), ("q", body.q), ("sort", body.sort), ("title", body.title)] {
        if let Some(value) = value {
            out.append_pair(name, &value);
        }
    }
    if !body.columns.is_empty() {
        out.append_pair("columns", &body.columns.join(","));
    }
    for name in ["group", "guardian", "attention", "insurance", "import"] {
        if let Some(value) = body.filters.get(name) {
            out.append_pair(name, value);
        }
    }
    for id in &body.ids {
        out.append_pair("id", &id.to_string());
    }
    if body.all {
        out.append_pair("all", "1");
    }
    out.finish()
}

/// `POST /students/print` (046 FR-023): the selected students, or every result of the state.
async fn print_selection(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let fields = print_fields(read_json(&headers, &body)?);
    crate::web::students::directory::print_directory(auth, &db, &services, fields.as_bytes(), false).await
}

/// `POST /students/insurance` (049): marks the selected students, or every result of the state.
async fn mark_insurance(auth: Auth, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input: crate::web::listing::ApiMark = read_json(&headers, &body)?;
    let list = input.list;
    let fields = print_fields(ApiPrint { view: list.view, q: list.q, sort: list.sort, title: list.title, columns: Vec::new(), filters: list.filters, ids: list.ids, all: list.all });
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (_, changed) = crate::web::students::directory::mark(req, &auth, &crate::forms::Form::parse(fields.as_bytes()), input.insured).await?;
    Ok(reply(StatusCode::OK, &json!({ "changed": changed })))
}

/// `POST /students/print-cards` (046 FR-025): the cards of the selection, one batch (30) at most; the
/// phones offer it for no more than that. The office alone.
async fn print_cards(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let fields = print_fields(read_json(&headers, &body)?) + "&batch=1";
    crate::web::students::directory::print_student_cards(auth, &db, &services, fields.as_bytes()).await
}

// ---------------------------------------------------------------------------------------------
// Handlers

async fn read(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
    let groups = groups_json(&req, student_id).await.map_err(|e| auth.internal(e))?;
    let mut body = detail_json_with_groups(&req, &loaded, &[], groups);
    add_invite_states(&req, &mut body).await.map_err(|e| auth.internal(e))?;
    if let Some(photo) = crate::profile_photos::inline_media(&req.actor, &services, loaded.record.person_id, loaded.record.photo).await {
        body["photo"] = json!(photo);
    }
    Ok(reply(StatusCode::OK, &body))
}

async fn create(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiStudentCreate = read_json(&headers, &body)?;
    let photo = crate::profile_photos::decode_json(b.photo.as_deref(), &auth)?;
    let confirmations = b.confirmations.unwrap_or_default();
    let input = EnrolInput {
        name_ar: b.name_ar.unwrap_or_default(),
        name_latin: b.name_latin.unwrap_or_default(),
        sex: b.sex.unwrap_or_default(),
        date_of_birth: b.date_of_birth.unwrap_or_default(),
        school_number: b.school_number.unwrap_or_default(),
        adult_learner: b.adult_learner.unwrap_or(false),
        status: b.status.unwrap_or_default(),
        enrolled_on: b.enrolled_on.unwrap_or_default(),
        group: crate::groups::GroupPick { group_id: b.group_id.unwrap_or_default(), capacity_override_reason: b.capacity_override_reason.unwrap_or_default() },
        guardians: b.guardians.unwrap_or_default().iter().map(attach_input).collect(),
        distinct_from: confirmations.distinct_from.unwrap_or_default(),
        all_distinct: false,
        shared_phone: confirmations.shared_phone.unwrap_or(false),
    };
    let inviting = input.guardians.iter().any(|g| g.send_invitation);
    if inviting && !may(&req.actor, Action::ManageInvitations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    if inviting && b.submission_id.is_none() {
        return Err(validation(&headers, &[("submission_id", tr.t("validation-required"))]));
    }
    let id = b.submission_id.map(|key| crate::people::scoped_submission_id(&req.actor, b"student-enrolment", key));
    if let Some(id) = id
        && db::students::lock_enrolment_submission(&req, id).await.map_err(|e| auth.internal(e))?
    {
        let loaded = crate::students::load(&req, id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
        let mut body = detail_json(&req, &loaded, &[]).await.map_err(|e| auth.internal(e))?;
        if inviting {
            body["invitation_status"] = json!("replayed");
        }
        return Ok(reply(StatusCode::CREATED, &body));
    }
    let now_ms = (config.now_ms)();
    match crate::students::enrol(&req, &input, now_ms, id).await.map_err(|e| auth.internal(e))? {
        EnrolOutcome::Created { enrolled, warnings } => {
            let sent = crate::students::guardian_invitations(&req, &auth, &input.guardians, &enrolled,
                &services.settings.app_origin, now_ms).await?;
            if let Some(photo) = photo {
                crate::profile_photos::set(&req, &auth, &services, enrolled.person_id, photo,
                    db::profile_photos::Change::Enrolment, now_ms).await?;
            }
            let loaded = crate::students::load(&req, enrolled.student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
            let groups = if input.group.group_id.trim().is_empty() { json!([]) } else { groups_json(&req, enrolled.student_id).await.map_err(|e| auth.internal(e))? };
            let mut body = detail_json_with_groups(&req, &loaded, &warnings, groups);
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            if let Some(status) = crate::people::dispatch_created(&db, &services.invitations, sent, now_ms).await {
                body["invitation_status"] = json!(status);
            }
            Ok(reply(StatusCode::CREATED, &body))
        }
        EnrolOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        EnrolOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        EnrolOutcome::Problem(code) => Ok(coded(tr, code)),
        EnrolOutcome::Conflict(findings) => Ok(conflict_response(tr, &findings, &req.actor)),
        EnrolOutcome::GroupFull(_) => Err(group_full(tr)),
    }
}

/// `409 capacity_exceeded` with `can_override`, as `POST /groups/{groupId}/enrolments` answers it.
fn group_full(tr: Translator) -> Problem {
    let mut p = Problem::new(ProblemCode::CapacityExceeded, crate::http::Surface::Api, tr);
    p.can_override = true;
    p
}

/// `PATCH`: only the fields sent change; `null` clears the Latin name.
async fn patch(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let fields: Map<String, Value> = read_json(&headers, &body)?;
    let text = |key: &str| -> Option<String> {
        fields.get(key).map(|v| v.as_str().map(str::to_string).unwrap_or_default())
    };
    let input = CorrectionInput {
        name_ar: text("name_ar"),
        name_latin: text("name_latin"),
        sex: text("sex"),
        date_of_birth: text("date_of_birth"),
        school_number: text("school_number"),
        adult_learner: fields.get("adult_learner").and_then(Value::as_bool),
        reason: text("reason").unwrap_or_default(),
    };
    match crate::students::correct(&req, student_id, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        CorrectOutcome::Saved { warnings, .. } => {
            let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
            let body = detail_json(&req, &loaded, &warnings).await.map_err(|e| auth.internal(e))?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        CorrectOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        CorrectOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        CorrectOutcome::Problem(code) => Ok(coded(tr, code)),
    }
}

// ---------------------------------------------------------------------------------------------
// Status and history (user story 5; T110)

#[derive(Debug, Default, Deserialize)]
pub struct ApiStatus {
    pub to: Option<String>,
    pub effective_on: Option<String>,
    pub reason: Option<String>,
    pub group_id: Option<String>,
    pub capacity_override_reason: Option<String>,
}

/// `POST /students/{studentId}/status`: activate, withdraw, graduate or re-enrol (FR-017, FR-018).
/// A move to an archived status ends the open group enrolments through feature 003's port in the same
/// transaction.
async fn status(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiStatus = read_json(&headers, &body)?;
    let input = crate::lifecycle::StatusInput {
        to: b.to.unwrap_or_default(),
        effective_on: b.effective_on.unwrap_or_default(),
        reason: b.reason.unwrap_or_default(),
        group: crate::groups::GroupPick { group_id: b.group_id.unwrap_or_default(), capacity_override_reason: b.capacity_override_reason.unwrap_or_default() },
    };
    match crate::lifecycle::change_status(&req, student_id, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        crate::lifecycle::StatusOutcome::Changed(_) => {
            let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
            let body = detail_json(&req, &loaded, &[]).await.map_err(|e| auth.internal(e))?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        crate::lifecycle::StatusOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        crate::lifecycle::StatusOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        crate::lifecycle::StatusOutcome::Problem(code) => Ok(coded(tr, code)),
        crate::lifecycle::StatusOutcome::GroupFull(_) => Err(group_full(tr)),
    }
}

/// openapi `HistoryEvent`: one line of the history. Phone numbers are masked in `details`; the link
/// flags are in `details` for the office only.
pub fn history_event_json(tr: Translator, e: &db::students::HistoryEvent, sex: domain::students::Sex) -> Value {
    json!({
        "kind": e.kind,
        "occurred_at": e.occurred_at.to_rfc3339(),
        "effective_on": e.effective_on.map(|d| d.to_string()),
        "actor_name": Some(crate::lifecycle::actor_name(e)).filter(|n| !n.is_empty()),
        "action": e.action,
        "summary": crate::lifecycle::summary(tr, e, sex),
        "reason": e.reason,
        "details": e.details,
    })
}

/// `GET /students/{studentId}/history?cursor=&limit=`: status changes, link periods, number changes,
/// desk checks and group memberships, newest first (FR-019). A teacher gets no flags and no numbers.
/// `enrolment_periods` (an addition to the contract) lists each stay of the student, newest first.
async fn history(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let cursor = match query.get("cursor").filter(|c| !c.is_empty()) {
        Some(c) => Some(db::students::HistoryCursor::decode(c).ok_or_else(|| bad(&auth, tr, "cursor"))?),
        None => None,
    };
    let limit = limit_of(&query).ok_or_else(|| bad(&auth, tr, "limit"))?;
    let (_, view) = crate::lifecycle::history(&req, student_id, cursor.as_ref(), limit).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
    let body = json!({
        "items": view.items.iter().map(|e| history_event_json(tr, e, view.sex)).collect::<Vec<_>>(),
        "next_cursor": view.next.map(|c| c.encode()),
        "enrolment_periods": view.periods.iter().map(|p| json!({
            "started_on": p.started_on.to_string(),
            "ended_on": p.ended_on.map(|d| d.to_string()),
            "end_status": p.end_status.map(|s| s.as_str()),
        })).collect::<Vec<_>>(),
    });
    Ok(reply(StatusCode::OK, &body))
}

/// `GET /students/print?q&status&attention&cursor` (018 FR-004): the same audited print document as
/// the web `POST …/students/print`, as a PDF (045).
pub async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, uri: axum::http::Uri) -> Result<Response, Problem> {
    crate::web::students::directory::print_directory(auth, &db, &services, uri.query().unwrap_or("").as_bytes(), true).await
}
