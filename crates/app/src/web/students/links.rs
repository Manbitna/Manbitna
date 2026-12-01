//! Guardian links, web (feature 002 T041; US1-2, FR-006): the add-guardian page.
//!
//! `GET …/students/{studentId}/guardians/add` searches the existing guardians and the people of the
//! school (a teacher who is also a parent is reused, not duplicated) and shows one guardian
//! section; `?q=` with `HX-Request` returns the candidate rows alone. `POST …/guardians` adds the
//! link in one transaction. The change, end and reorder operations are user story 4's.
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
use i18n::Translator;
use uuid::Uuid;

use super::common::{
    ConflictView, FormErrors, GuardianBlock, allow, block_of, chosen_note, chrome, code_text, conflict_view, empty_block, read_guardian,
    record_path,
};
use super::enrol::{HitPerson, SearchHits};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::students::{AddOutcome, Code, GuardianInput, student_name};
use crate::ui::HeaderAction;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students/{student_id}/guardians";
    Router::new().route(&format!("{base}/add"), get(add_form)).route(base, axum::routing::post(add_save))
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
    guardians: Vec<GuardianBlock>,
    conflict: Option<ConflictView>,
}

#[derive(Template)]
#[template(path = "students/_new_results.html")]
struct Results {
    tr: Translator,
    hits: Option<SearchHits>,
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
                    tr.t_args("guardians-children-count", &i18n::Args::new().num("count", p.children))
                } else {
                    tr.t("guardians-same-person")
                }];
                if !roles.is_empty() {
                    secondary.push(roles);
                }
                HitPerson {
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
        back_href: format!("{record_href}?tab=guardians"),
        problem,
        action: format!("{record_href}/guardians"),
        add_action: format!("{record_href}/guardians/add"),
        q: q.to_string(),
        hits,
        guardians: vec![block],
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
        return Ok(no_store(render(StatusCode::OK, &Results { tr, hits }, &headers)?));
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
    let input = read_guardian(&form, 0);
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
            let mut to = format!("{}?tab=guardians&notice=guardians-added", record_path(&actor, student_id));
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
            let view = conflict_view(&findings, &req.actor, tr);
            let page = build(&req, &auth, student_id, "", None, block(), Some(view), None).await?;
            Ok(no_store(render(Code::PhoneInUse.status(), &page, &HeaderMap::new())?))
        }
    }
}
