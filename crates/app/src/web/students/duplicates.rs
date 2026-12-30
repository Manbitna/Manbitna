//! Duplicate review, web (feature 002 T113; US5, FR-014, research R7; web-routes.md "Duplicates").
//!
//! `GET /s/{slug}/{role}/students/duplicates?cursor=` lists the pairs of students of one date of
//! birth and a similar name that nobody has reviewed yet, side by side: name, date of birth, school
//! ID, status and the guardians' names. `POST …/duplicates/resolve` records the review with a reason:
//! "ليسا الشخص نفسه" stores `distinct` and stops the flag; "نسخة مكررة" archives the chosen record
//! through a status change with the reason «duplicate» and stores `duplicate_archived`. There is no
//! merge: nothing is rewritten. Director and administrator only.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::students::{DuplicatePair, DuplicateSide};
use domain::Action;
use i18n::{Args, Translator};
use uuid::Uuid;

use super::common::{FormErrors, allow, base_path, chrome, code_text, record_path};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::lifecycle::{self, ResolveInput, ResolveOutcome};
use crate::page::{Shell, display_name};
use crate::students::status_word;
use crate::ui::HeaderAction;
use crate::web::{no_store, render, see_other};
use crate::render::SchoolFormat;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students/duplicates";
    Router::new().route(base, get(index)).route(&format!("{base}/resolve"), axum::routing::post(resolve))
}

/// One side of a pair, as the cards show it.
pub struct SideView {
    pub id: String,
    pub name: String,
    pub href: String,
    pub school_number: String,
    pub dob: String,
    pub status: String,
    pub guardians: Vec<String>,
}

/// A pair and the form that reviews it.
pub struct PairView {
    pub a: SideView,
    pub b: SideView,
    pub basis: String,
    /// The reason typed before a refusal, so it is not lost.
    pub reason: String,
    pub error: String,
}

#[derive(Template)]
#[template(path = "students/duplicates.html")]
#[allow(dead_code)]
struct DuplicatesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    action: String,
    pairs: Vec<PairView>,
    next_href: Option<String>,
    count_text: String,
}

fn side_view(tr: Translator, actor: &db::context::Actor, s: &DuplicateSide) -> SideView {
    let fmt = SchoolFormat::new(&actor.school, tr);
    SideView {
        id: s.student_id.to_string(),
        name: display_name(s.name_ar.as_deref(), s.name_latin.as_deref()),
        href: record_path(actor, s.student_id),
        school_number: arabic::digits::localise_digits(&s.school_number, tr.digits),
        dob: fmt.date(s.date_of_birth),
        status: status_word(tr, s.status, s.sex),
        guardians: s
            .guardians
            .iter()
            .map(|(ar, latin, relationship)| {
                let gender = if s.sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male };
                let relationship = domain::students::Relationship::parse(relationship)
                    .map_or_else(|| tr.t("relationship-other"), |r| tr.t_args(r.message_key(), &Args::new().gender(gender)));
                tr.t_args(
                    "students-row-guardian",
                    &Args::new().str("relationship", relationship).str("name", display_name(ar.as_deref(), latin.as_deref())),
                )
            })
            .collect(),
    }
}

fn pair_view(tr: Translator, actor: &db::context::Actor, p: &DuplicatePair) -> PairView {
    PairView {
        a: side_view(tr, actor, &p.a),
        b: side_view(tr, actor, &p.b),
        basis: tr.t(if p.basis == "name_dob" { "duplicates-basis-same" } else { "duplicates-basis-similar" }),
        reason: String::new(),
        error: String::new(),
    }
}

async fn page(
    req: &db::context::Request<'_>,
    auth: &Auth,
    cursor: Option<(Uuid, Uuid)>,
    notice: Option<&'static str>,
    problem: Option<String>,
    refused: Option<(Uuid, Uuid, String, String)>,
) -> Result<DuplicatesPage, Problem> {
    let Some((found, _)) = lifecycle::duplicates(req, cursor, None).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let (tr, layout, shell) = chrome(req, auth, &tr.t("duplicates-title")).await?;
    let mut pairs: Vec<PairView> = found.items.iter().map(|p| pair_view(tr, actor, p)).collect();
    if let Some((a, b, reason, error)) = refused {
        // The pair a refusal came from keeps what was typed.
        if let Some(view) = pairs.iter_mut().find(|v| v.a.id == a.to_string() && v.b.id == b.to_string()) {
            view.reason = reason;
            view.error = error;
        }
    }
    let base = format!("{}/duplicates", base_path(actor));
    // shortcut: counts up to the reader's 100 pairs; a school with more needs a count query.
    let (total, cut) = lifecycle::duplicates(req, None, Some(100)).await.map_err(|e| auth.internal(e))?.map_or((0, false), |(p, _)| (p.items.len(), p.next.is_some()));
    let digits = |n: usize| arabic::digits::localise_digits(&n.to_string(), tr.digits);
    let count_text = tr.t_args("dv-count", &Args::new().str("loaded", digits(pairs.len())).str("total", digits(total) + if cut { "+" } else { "" }));
    Ok(DuplicatesPage {
        layout,
        tr,
        shell,
        title: tr.t("duplicates-title"),
        no_actions: Vec::new(),
        back_href: base_path(actor),
        notice: notice.map(|k| tr.t(k)),
        problem,
        action: format!("{base}/resolve"),
        pairs,
        count_text,
        next_href: found.next.map(|p| format!("{base}?cursor={}", lifecycle::pair_cursor(p))),
    })
}

async fn index(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ReviewDuplicates)?;
    let cursor = query.get("cursor").and_then(|c| lifecycle::parse_pair_cursor(c));
    let notice = match query.get("notice").map(String::as_str) {
        Some("duplicates-resolved") => Some("duplicates-resolved"),
        _ => None,
    };
    let mut found = page(&req, &auth, cursor, notice, None, None).await?;
    // Resolving the last pair of a page: back to the first one, not "no duplicates".
    if found.pairs.is_empty() && cursor.is_some() {
        found = page(&req, &auth, None, notice, None, None).await?;
    }
    let page = found;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn resolve(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ReviewDuplicates)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let a = Uuid::parse_str(&f.text("student_a_id")).ok();
    let b = Uuid::parse_str(&f.text("student_b_id")).ok();
    // One button per outcome: "distinct", or the record that is the extra one.
    let (resolution, archive) = match f.text("action").as_str() {
        "archive_a" => ("duplicate_archived", a),
        "archive_b" => ("duplicate_archived", b),
        _ => ("distinct", None),
    };
    let input = ResolveInput { student_a_id: a, student_b_id: b, resolution: resolution.to_string(), archive_student_id: archive, reason: f.text("reason") };
    let outcome = lifecycle::resolve_duplicate(&req, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))?;
    let (status, problem, error) = match outcome {
        ResolveOutcome::Resolved => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&format!("{}/duplicates?notice=duplicates-resolved", base_path(&actor))));
        }
        ResolveOutcome::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        ResolveOutcome::Invalid(errors) => {
            let message = errors.first().map(|(_, key)| tr.t(key)).unwrap_or_default();
            (StatusCode::UNPROCESSABLE_ENTITY, None, message)
        }
        ResolveOutcome::Problem(code) => (code.status(), Some(code_text(code, tr)), String::new()),
    };
    let refused = a.zip(b).map(|(a, b)| {
        let (a, b) = domain::students::ordered_pair(a, b);
        (a, b, input.reason.clone(), error)
    });
    let page = page(&req, &auth, None, None, problem, refused).await?;
    let _ = FormErrors::default();
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}
