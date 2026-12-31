//! Guardian links, web (feature 002 T041; US1-2, FR-006): the add-guardian page.
//!
//! `GET …/students/{studentId}/guardians/add` searches the existing guardians and the people of the
//! school (a teacher who is also a parent is reused, not duplicated) and shows one guardian
//! section; `?q=` with `HX-Request` returns the candidate rows alone. `POST …/guardians` adds the
//! link in one transaction. User story 4 adds the change and end of a link from a date (a dialog on
//! the record, and a page for the no-JavaScript path and for a refusal) and the reorder buttons.
//!
//! Director and administrator only (`Action::WriteStudents`); a number needs `contact_visibility`.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use domain::Action;
use i18n::{Args, Translator};
use uuid::Uuid;

use super::common::{
    ConflictView, FormErrors, GuardianBlock, allow, block_of, chosen_note, chrome, code_text, conflict_view, date_cfg, empty_block, read_guardian,
    record_path, relationship_choices,
};
use super::enrol::{HitPerson, SearchHits};
use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::links::{ChangeInput, ChangeOutcome, EndOutcome, ReorderOutcome};
use crate::students::{AddOutcome, Code, GuardianInput, student_name};
use crate::ui::HeaderAction;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students/{student_id}/guardians";
    Router::new()
        .route(&format!("{base}/add"), get(add_form))
        .route(base, axum::routing::post(add_save))
        .route(&format!("{base}/reorder"), axum::routing::post(reorder_save))
        .route(&format!("{base}/{{guardian_id}}/change"), get(change_form_page).post(change_save))
        .route(&format!("{base}/{{guardian_id}}/end"), get(end_form_page).post(end_save))
}

#[derive(Template)]
#[template(path = "students/_add_guardian_sheet.html")]
#[allow(dead_code)]
struct AddPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    student_name: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    action: String,
    add_action: String,
    q: String,
    hits: Option<SearchHits>,
    guardian_slot: Option<usize>,
    guardians: Vec<GuardianBlock>,
    conflict: Option<ConflictView>,
}

#[derive(Template)]
#[template(path = "students/_new_results.html")]
struct Results {
    tr: Translator,
    hits: Option<SearchHits>,
    guardian_slot: Option<usize>,
}

fn student_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("student_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// The people the office may pick from, as candidate rows that reload this page with the choice.
async fn candidates(req: &Request<'_>, tr: Translator, student_id: Uuid, q: &str) -> db::Result<Option<SearchHits>> {
    if q.trim().is_empty() {
        return Ok(None);
    }
    let today = crate::students::today(req).await?;
    let people = db::guardians::candidates(&req.tx, q, today, 10).await?;
    let add = format!("{}/guardians/add", record_path(&req.actor, student_id));
    Ok(Some(SearchHits {
        students: Vec::new(),
        people: people
            .iter()
            .map(|p| {
                let roles = p.roles.iter().filter_map(|r| domain::Role::parse(r)).map(|r| tr.t(r.message_key())).collect::<Vec<_>>().join("، ");
                let mut secondary = vec![if p.guardian_id.is_some() {
                    super::common::children_line(tr, &p.children_names, p.children)
                } else {
                    tr.t("guardians-same-person")
                }];
                if !roles.is_empty() {
                    secondary.push(roles);
                }
                HitPerson {
                    person_id: p.person_id,
                    guardian_id: p.guardian_id,
                    name: display_name(p.name_ar.as_deref(), p.name_latin.as_deref()),
                    secondary: secondary.join(" · "),
                    href: match p.guardian_id {
                        Some(g) => format!("{add}?guardian_id={g}"),
                        None => format!("{add}?person_id={}", p.person_id),
                    },
                }
            })
            .collect(),
    }))
}

#[allow(clippy::too_many_arguments)]
async fn build(
    req: &Request<'_>,
    auth: &Auth,
    student_id: Uuid,
    q: &str,
    hits: Option<SearchHits>,
    block: GuardianBlock,
    conflict: Option<ConflictView>,
    problem: Option<String>,
) -> Result<AddPage, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let (tr, layout, shell) = chrome(req, auth, &tr.t("guardians-add-title")).await?;
    let record = db::students::get(&req.tx, student_id).await.map_err(|e| auth.internal(e))?;
    let name = record.map(|r| student_name(r.name_ar.as_deref(), r.name_latin.as_deref())).unwrap_or_default();
    let record_href = record_path(&req.actor, student_id);
    Ok(AddPage {
        layout,
        tr,
        shell,
        title: tr.t("guardians-add-title"),
        student_name: name,
        no_actions: Vec::new(),
        back_href: record_href.clone(),
        problem,
        action: format!("{record_href}/guardians"),
        add_action: format!("{record_href}/guardians/add"),
        q: q.to_string(),
        hits,
        guardians: vec![block],
        guardian_slot: None,
        conflict,
    })
}

async fn add_form(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    if db::students::get(&req.tx, student_id).await.map_err(|e| auth.internal(e))?.is_none() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let q = query.get("q").cloned().unwrap_or_default();
    let hits = candidates(&req, tr, student_id, &q).await.map_err(|e| auth.internal(e))?;
    if headers.contains_key("hx-request") {
        return Ok(no_store(render(StatusCode::OK, &Results { tr, hits, guardian_slot: None }, &headers)?));
    }
    let with_phone = crate::page::may(&req.actor, Action::ChangeContactNumber);
    let mut chosen = GuardianInput { receives_attendance: true, ..GuardianInput::default() };
    chosen.guardian_id = query.get("guardian_id").and_then(|v| Uuid::parse_str(v).ok());
    if chosen.guardian_id.is_none() {
        chosen.person_id = query.get("person_id").and_then(|v| Uuid::parse_str(v).ok());
    }
    let block = if chosen.guardian_id.is_some() || chosen.person_id.is_some() {
        let note = chosen_note(&req, &chosen, tr).await.map_err(|e| auth.internal(e))?;
        block_of(0, &chosen, note, tr, with_phone)
    } else {
        empty_block(0, tr, with_phone, false)
    };
    let page = build(&req, &auth, student_id, &q, hits, block, None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn add_save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let mut input = read_guardian(&form, 0);
    super::common::link_existing(&form, std::slice::from_mut(&mut input));
    let with_phone = crate::page::may(&req.actor, Action::ChangeContactNumber);
    let note = chosen_note(&req, &input, tr).await.map_err(|e| auth.internal(e))?;
    let shared_phone = form.get("confirm_phone").is_some();
    let outcome = crate::students::add_guardian(&req, student_id, &input, shared_phone, (config.now_ms)()).await.map_err(|e| auth.internal(e))?;
    let block = || {
        let mut b = block_of(0, &input, note.clone(), tr, with_phone);
        b.errors = FormErrors::default();
        b
    };
    match outcome {
        AddOutcome::Added(added) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            let mut to = format!("{}?notice=guardians-added", record_path(&actor, student_id));
            if !added.warnings.is_empty() {
                to.push_str(&format!("&warn={}", super::common::warn_param(&added.warnings)));
            }
            Ok(see_other(&to))
        }
        AddOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        AddOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        AddOutcome::Invalid(errors) => {
            let mut b = block();
            b.errors = FormErrors::from_errors(&errors, tr);
            let page = build(&req, &auth, student_id, "", None, b, None, None).await?;
            Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?))
        }
        AddOutcome::Problem(code) => {
            let page = build(&req, &auth, student_id, "", None, block(), None, Some(code_text(code, tr))).await?;
            Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
        }
        AddOutcome::Conflict(findings) => {
            let view = conflict_view(&findings, std::slice::from_ref(&input), &req.actor, tr);
            let page = build(&req, &auth, student_id, "", None, block(), Some(view), None).await?;
            Ok(no_store(render(Code::PhoneInUse.status(), &page, &HeaderMap::new())?))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Change, end and reorder (user story 4; T097)

/// The change form of one guardian's link: shown in a dialog on the record and as a page when the
/// server refused a change.
#[derive(Clone, Debug)]
pub struct ChangeFormView {
    pub uid: String,
    pub dialog_id: String,
    pub action: String,
    pub title: String,
    pub guardian_page: bool,
    pub relationships: Vec<Choice>,
    pub relationship: String,
    pub attendance: bool,
    pub charges: bool,
    pub payer: bool,
    /// Who may pay next, for the only payer (FR-028); empty otherwise.
    pub payers: Vec<Choice>,
    pub new_payer: String,
    pub effective_on: String,
    pub reason: String,
    pub errors: FormErrors,
    pub date_cfg: DateCfg,
}

/// The end form of one guardian's link.
#[derive(Clone, Debug)]
pub struct EndFormView {
    pub uid: String,
    pub dialog_id: String,
    pub action: String,
    pub title: String,
    pub ends_on: String,
    pub reason: String,
    /// The last current guardian of an enrolled minor: the confirmation box is shown.
    pub last_guardian: bool,
    pub confirmed: bool,
    /// Who may pay next, for the only payer (FR-028); empty otherwise.
    pub payers: Vec<Choice>,
    pub new_payer: String,
    pub errors: FormErrors,
    pub date_cfg: DateCfg,
}

/// The choices of «who pays now?» when `g` is the only current payer: the other guardians, then
/// nobody. Empty when somebody else pays.
fn payers_after(tr: Translator, g: &db::relationships::GuardianLinkView, all: &[db::relationships::GuardianLinkView]) -> Vec<Choice> {
    let others = || all.iter().filter(|o| o.guardian_id != g.guardian_id);
    if !g.is_payer || others().any(|o| o.is_payer) {
        return Vec::new();
    }
    let mut list = vec![Choice::new("", tr.t("action-choose"))];
    list.extend(others().map(|o| {
        let relationship = domain::students::Relationship::parse(&o.relationship).map_or("relationship-other", |r| r.message_key());
        Choice::new(o.guardian_id.to_string(), format!("{} · {}", display_name(o.name_ar.as_deref(), o.name_latin.as_deref()), tr.t(relationship)))
    }));
    list.push(Choice::new("none", tr.t("links-payer-none")));
    list
}

/// The change form of a current link, pre-filled with what is in force and today's date.
pub fn change_form(tr: Translator, actor: &db::context::Actor, student_id: Uuid, g: &db::relationships::GuardianLinkView, all: &[db::relationships::GuardianLinkView], today: chrono::NaiveDate) -> ChangeFormView {
    let name = display_name(g.name_ar.as_deref(), g.name_latin.as_deref());
    let id = g.guardian_id.simple().to_string();
    ChangeFormView {
        uid: format!("lc-{id}-"),
        dialog_id: format!("link-change-{id}"),
        action: format!("{}/guardians/{}/change", record_path(actor, student_id), g.guardian_id),
        title: tr.t_args("links-change-title", &Args::new().str("name", name)),
        guardian_page: false,
        relationships: relationship_choices(tr).into_iter().filter(|c| !c.value.is_empty()).collect(),
        relationship: g.relationship.clone(),
        attendance: g.receives_attendance,
        charges: g.can_see_charges,
        payer: g.is_payer,
        payers: payers_after(tr, g, all),
        new_payer: String::new(),
        effective_on: today.to_string(),
        reason: String::new(),
        errors: FormErrors::default(),
        date_cfg: date_cfg(actor, tr),
    }
}

/// The end form of a current link.
pub fn end_form(tr: Translator, actor: &db::context::Actor, student_id: Uuid, g: &db::relationships::GuardianLinkView, all: &[db::relationships::GuardianLinkView], today: chrono::NaiveDate) -> EndFormView {
    let name = display_name(g.name_ar.as_deref(), g.name_latin.as_deref());
    let id = g.guardian_id.simple().to_string();
    EndFormView {
        uid: format!("le-{id}-"),
        dialog_id: format!("link-end-{id}"),
        action: format!("{}/guardians/{}/end", record_path(actor, student_id), g.guardian_id),
        title: tr.t_args("links-end-title", &Args::new().str("name", name)),
        ends_on: today.to_string(),
        reason: String::new(),
        last_guardian: false,
        confirmed: false,
        // The last guardian has nobody to hand it to: that question is asked instead.
        payers: if all.len() > 1 { payers_after(tr, g, all) } else { Vec::new() },
        new_payer: String::new(),
        errors: FormErrors::default(),
        date_cfg: date_cfg(actor, tr),
    }
}

#[derive(Template)]
#[template(path = "students/link_op.html")]
#[allow(dead_code)]
struct LinkOpPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    warning: Option<String>,
    kind: &'static str,
    change: Option<ChangeFormView>,
    end: Option<EndFormView>,
}

#[derive(Template)]
#[template(path = "students/reorder_conflict.html")]
struct ReorderConflictPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    current: Vec<String>,
    proposed: Vec<String>,
    reason: String,
}

fn guardian_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("guardian_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// The current link of a guardian to a student, for the form of a change or an end: 404 when the
/// student, or a current link, is not there.
async fn current_link(req: &Request<'_>, auth: &Auth, student_id: Uuid, guardian_id: Uuid) -> Result<(String, db::relationships::GuardianLinkView, Vec<db::relationships::GuardianLinkView>, chrono::NaiveDate), Problem> {
    let today = crate::students::today(req).await.map_err(|e| auth.internal(e))?;
    let Some(record) = db::students::get(&req.tx, student_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let links = db::relationships::guardians_of(&req.tx, student_id, today).await.map_err(|e| auth.internal(e))?;
    let Some(link) = links.iter().find(|l| l.guardian_id == guardian_id).cloned() else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    Ok((student_name(record.name_ar.as_deref(), record.name_latin.as_deref()), link, links, today))
}

#[allow(clippy::too_many_arguments)]
async fn op_page(
    req: &Request<'_>,
    auth: &Auth,
    student_id: Uuid,
    title_key: &str,
    student: &str,
    kind: &'static str,
    change: Option<ChangeFormView>,
    end: Option<EndFormView>,
    problem: Option<String>,
    warning: Option<String>,
) -> Result<LinkOpPage, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t_args(title_key, &Args::new().str("name", student.to_string()));
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    Ok(LinkOpPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: record_path(&req.actor, student_id),
        problem,
        warning,
        kind,
        change,
        end,
    })
}

async fn change_form_page(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let (student, link, all, today) = current_link(&req, &auth, student_id, guardian_id).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let form = change_form(tr, &req.actor, student_id, &link, &all, today);
    let page = op_page(&req, &auth, student_id, "links-change-page-title", &student, "change", Some(form), None, None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn change_save(
    auth: Auth,
    State(config): State<Config>,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let inline = f.get("inline_permissions").is_some();
    let wants_json = inline
        && headers
            .get(axum::http::header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|a| a.contains("application/json"));
    let guardian_page = f.get("guardian_page").is_some();
    let flag = |name| match f.get(name) {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    };
    if inline && ["attendance", "charges", "payer"].iter().any(|name| flag(name).is_none()) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let effective_on = match f.get("effective_on") {
        Some(_) => f.text("effective_on"),
        None if inline => crate::students::today(&req).await.map_err(|e| auth.internal(e))?.to_string(),
        None => String::new(),
    };
    let reason = match f.get("reason") {
        Some(_) => f.text("reason"),
        None if inline => tr.t("guardians-flags-label"),
        None => String::new(),
    };
    let input = ChangeInput {
        relationship: if inline { String::new() } else { f.text("relationship") },
        priority: None,
        receives_attendance: if inline { flag("attendance") } else { Some(f.get("attendance").is_some()) },
        can_see_charges: if inline { flag("charges") } else { Some(f.get("charges").is_some()) },
        is_payer: if inline { flag("payer") } else { Some(f.get("payer").is_some()) },
        effective_on,
        reason,
        payer: posted_payer(&f),
    };
    let outcome = crate::links::change_link(&req, student_id, guardian_id, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))?;
    let new_payer = f.text("new_payer");
    let refuse = |errors: FormErrors, problem: Option<String>, status: StatusCode| {
        let (req, auth, input, new_payer) = (&req, &auth, &input, &new_payer);
        async move {
            let (student, link, all, today) = current_link(req, auth, student_id, guardian_id).await?;
            let mut form = change_form(tr, &req.actor, student_id, &link, &all, today);
            form.guardian_page = guardian_page;
            form.relationship = if input.relationship.is_empty() { form.relationship } else { input.relationship.clone() };
            form.attendance = input.receives_attendance.unwrap_or(form.attendance);
            form.charges = input.can_see_charges.unwrap_or(form.charges);
            form.payer = input.is_payer.unwrap_or(form.payer);
            form.effective_on = input.effective_on.clone();
            form.reason = input.reason.clone();
            form.new_payer = new_payer.clone();
            form.errors = errors;
            let mut page = op_page(req, auth, student_id, "links-change-page-title", &student, "change", Some(form), None, problem, None).await?;
            if guardian_page {
                page.back_href = school_path(&req.actor.school.slug, format_args!("/{}/guardians/{guardian_id}", req.actor.role.as_str()));
            }
            Ok::<Response, Problem>(no_store(render(status, &page, &HeaderMap::new())?))
        }
    };
    match outcome {
        ChangeOutcome::Changed { change } => {
            let actor = req.actor.clone();
            let today = crate::students::today(&req).await.map_err(|e| auth.internal(e))?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            let notice = if change.starts_on > today { "links-changed-scheduled" } else { "links-changed" };
            if wants_json {
                use axum::response::IntoResponse as _;
                return Ok(no_store((StatusCode::OK, axum::Json(serde_json::json!({ "ok": true, "message": tr.t(notice) }))).into_response()));
            }
            let target = if guardian_page {
                school_path(&actor.school.slug, format_args!("/{}/guardians/{guardian_id}?notice={notice}", actor.role.as_str()))
            } else {
                format!("{}?notice={notice}", record_path(&actor, student_id))
            };
            Ok(see_other(&target))
        }
        ChangeOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        ChangeOutcome::Invalid(errors) => {
            if wants_json {
                use axum::response::IntoResponse as _;
                return Ok(no_store((StatusCode::UNPROCESSABLE_ENTITY, axum::Json(serde_json::json!({ "ok": false }))).into_response()));
            }
            refuse(FormErrors::from_errors(&errors, tr), None, StatusCode::UNPROCESSABLE_ENTITY).await
        }
        ChangeOutcome::Problem(code @ Code::NoPayerLeft) => {
            if wants_json {
                use axum::response::IntoResponse as _;
                return Ok(no_store((code.status(), axum::Json(serde_json::json!({ "ok": false }))).into_response()));
            }
            refuse(payer_error(tr), None, code.status()).await
        }
        ChangeOutcome::Problem(code) => {
            if wants_json {
                use axum::response::IntoResponse as _;
                return Ok(no_store((code.status(), axum::Json(serde_json::json!({ "ok": false }))).into_response()));
            }
            refuse(FormErrors::default(), Some(code_text(code, tr)), code.status()).await
        }
    }
}

async fn end_form_page(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let (student, link, all, today) = current_link(&req, &auth, student_id, guardian_id).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let form = end_form(tr, &req.actor, student_id, &link, &all, today);
    let page = op_page(&req, &auth, student_id, "links-end-page-title", &student, "end", None, Some(form), None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

/// The field `new_payer` of the change and end forms: a guardian, `none`, or not said.
fn posted_payer(f: &Form) -> db::links::PayerChoice {
    let text = f.text("new_payer");
    crate::links::payer_choice(Uuid::parse_str(&text).ok(), text == "none")
}

fn payer_error(tr: Translator) -> FormErrors {
    let mut errors = FormErrors::default();
    errors.put("new_payer_id", tr.t(Code::NoPayerLeft.title_key()));
    errors
}

async fn end_save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let ends_on = f.text("ends_on");
    let reason = f.text("reason");
    let confirmed = f.get("leave_without_guardian").is_some();
    let outcome = crate::links::end_link(&req, student_id, guardian_id, &ends_on, &reason, confirmed, posted_payer(&f), (config.now_ms)()).await.map_err(|e| auth.internal(e))?;
    let refuse = |errors: FormErrors, problem: Option<String>, last: bool, status: StatusCode| {
        let (req, auth, ends_on, reason, f) = (&req, &auth, &ends_on, &reason, &f);
        async move {
            let (student, link, all, today) = current_link(req, auth, student_id, guardian_id).await?;
            let mut form = end_form(tr, &req.actor, student_id, &link, &all, today);
            form.ends_on = ends_on.clone();
            form.reason = reason.clone();
            form.errors = errors;
            form.last_guardian = last;
            form.confirmed = confirmed;
            form.new_payer = f.text("new_payer");
            let warning = last.then(|| tr.t("links-last-guardian-banner"));
            let page = op_page(req, auth, student_id, "links-end-page-title", &student, "end", None, Some(form), problem, warning).await?;
            Ok::<Response, Problem>(no_store(render(status, &page, &HeaderMap::new())?))
        }
    };
    match outcome {
        EndOutcome::Ended(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}?notice=links-ended", record_path(&actor, student_id))))
        }
        EndOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        EndOutcome::Invalid(errors) => refuse(FormErrors::from_errors(&errors, tr), None, false, StatusCode::UNPROCESSABLE_ENTITY).await,
        EndOutcome::Problem(code @ Code::NoPayerLeft) => refuse(payer_error(tr), None, false, code.status()).await,
        EndOutcome::Problem(code) => refuse(FormErrors::default(), Some(code_text(code, tr)), false, code.status()).await,
        EndOutcome::LastGuardian => refuse(FormErrors::default(), None, true, StatusCode::CONFLICT).await,
    }
}

/// `POST …/guardians/reorder`: the full order as repeated `guardian_id` fields, first to be called
/// first (the up and down buttons of the guardians tab post it).
async fn reorder_save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let f = Form::parse(&body);
    let ids: Vec<Uuid> = f
        .all("guardian_id")
        .iter()
        .map(|v| Uuid::parse_str(v))
        .collect::<Result<_, _>>()
        .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let expected_fields = f.all("expected_link_id");
    let expected: Vec<Uuid> = expected_fields
        .iter()
        .map(|v| Uuid::parse_str(v))
        .collect::<Result<_, _>>()
        .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let reason = f.get("reason").unwrap_or("").trim();
    if expected.is_empty() || reason.chars().count() < 3 || reason.chars().count() > 500 {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let result = crate::links::reorder_links_guarded(&req, student_id, &ids, Some(&expected), reason, (config.now_ms)()).await
        .map_err(|e| auth.internal(e))?;
    match result {
        ReorderOutcome::Reordered { .. } => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!(
                "{}?notice=links-reordered",
                record_path(&actor, student_id)
            )))
        }
        ReorderOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        ReorderOutcome::Invalid(_) => {
            let tr = crate::page::translator_for_actor(&req.actor);
            let title = tr.t("links-order-edit");
            let (_, layout, shell) = chrome(&req, &auth, &title).await?;
            let back_href = record_path(&req.actor, student_id);
            let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?
                .map_err(|_| auth.problem(ProblemCode::NotFound))?;
            let current: Vec<_> = loaded.guardians.iter()
                .map(|g| display_name(g.name_ar.as_deref(), g.name_latin.as_deref())).collect();
            let proposed: Vec<_> = ids.iter().map(|id| loaded.guardians.iter()
                .find(|g| g.guardian_id == *id)
                .map(|g| display_name(g.name_ar.as_deref(), g.name_latin.as_deref()))
                .unwrap_or_else(|| tr.t("links-order-no-longer-linked"))).collect();
            let page = ReorderConflictPage {
                layout, tr, shell, title, no_actions: Vec::new(), back_href,
                current, proposed, reason: reason.to_string(),
            };
            Ok(no_store(render(StatusCode::CONFLICT, &page, &HeaderMap::new())?))
        }
    }
}
