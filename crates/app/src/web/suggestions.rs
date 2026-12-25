//! The suggestion box (feature 030). `…/suggestions` is the sender's box or the director's queue;
//! `…/suggestions/{id}` shows one with its dated actions. Who may do what is checked here on every
//! request and again by row-level security.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::suggestions::{self, Refusal, Suggestion};
use domain::suggestions::{self as rules, Invalid, State as Stage};
use domain::{Action, Role};
use i18n::{Args, Gender, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may, role_title};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::data_view::{Action as RowAction, DataView, ListDef, ListState, Row, RowActions};
use crate::queue::{self, Item, Spec};
use crate::ui::{Cell, HeaderAction};
use crate::ui_forms::Choice;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

pub(crate) const PAGE: i64 = 30;

pub fn routes() -> Router<Config> {
    const BASE: &str = "/s/{slug}/{role}/suggestions";
    Router::new()
        .route(BASE, get(show).post(send))
        .route(&format!("{BASE}/print"), post(print))
        .route(&format!("{BASE}/participation"), post(participation))
        .route(&format!("{BASE}/{{id}}"), get(detail))
        .route(&format!("{BASE}/{{id}}/review"), post(review))
        .route(&format!("{BASE}/{{id}}/decide"), post(decide))
}

/// Opens the request. Without an entry (no relationship and nothing to read) the box does not exist
/// for this person (FR-001, FR-007).
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        if !may(&$req.actor, Action::ViewSuggestionBox) || !$req.actor.suggestion_box {
            return Err($auth.problem(ProblemCode::NotFound));
        }
    };
}

fn base(req: &Request<'_>) -> String {
    school_path(&req.actor.school.slug, format_args!("/{}/suggestions", req.actor.role.as_str()))
}

pub(crate) fn state_key(state: Stage) -> &'static str {
    match state {
        Stage::Received => "suggestions-state-received",
        Stage::Review => "suggestions-state-review",
        Stage::Adopted => "suggestions-state-adopted",
        Stage::Deferred => "suggestions-state-deferred",
    }
}

fn digits_style(tr: Translator) -> &'static str {
    match tr.digits {
        arabic::DigitSystem::Latn => "latn",
        _ => "arab",
    }
}

fn author(tr: Translator, s: &Suggestion) -> String {
    let role = Role::parse(&s.author_role).map(|r| role_title(tr, r, None)).unwrap_or_default();
    format!("{} · {role}", s.author_name)
}

const SORTS: [&str; 1] = ["order"];
/// The director's queue opens on what waits for a decision; a sender's own entries open on all.
const QUEUE: ListDef<'static> = ListDef { views: &["open", "answered", "all"], filters: &[], sorts: &SORTS, aliases: &[("state", "answered", "view", "answered")] };
const OWN: ListDef<'static> = ListDef { views: &["all", "open", "answered"], filters: &[], sorts: &SORTS, aliases: &[] };

pub(crate) fn def(director: bool) -> ListDef<'static> {
    if director { QUEUE } else { OWN }
}

pub(crate) fn spec(tr: Translator, director: bool, base: String) -> Spec {
    let mut views = vec![("open", tr.t("suggestions-open")), ("answered", tr.t("suggestions-answered")), ("all", tr.t("behaviour-filter-all"))];
    if !director {
        views.rotate_right(1);
    }
    let mut columns = vec![("text", tr.t("suggestions-one"), 0), ("state", tr.t("ui-col-status"), 16), ("date", tr.t("ui-col-date"), 14)];
    if director {
        columns.insert(1, ("sender", tr.t("suggestions-col-sender"), 24));
    }
    Spec { id: "suggestions", base, title_key: "suggestions-title", views, filters: Vec::new(), columns, search_label: Some(tr.t("suggestions-search")), empty: tr.t("suggestions-empty") }
}

/// The director's two queues, or the sender's own entries: never anyone else's.
pub(crate) async fn load(req: &Request<'_>, tr: Translator) -> db::Result<(Vec<Item>, Vec<Suggestion>)> {
    let director = may(&req.actor, Action::ReviewSuggestions);
    // shortcut: the first 200 of each; more needs paging in SQL.
    let mut cut;
    let list = match director {
        true => {
            let mut all = suggestions::queue(&req.tx, false, 201, 0).await?;
            cut = all.len() > 200;
            all.truncate(200);
            let mut answered = suggestions::queue(&req.tx, true, 201, 0).await?;
            cut |= answered.len() > 200;
            answered.truncate(200);
            all.extend(answered);
            all
        }
        false => {
            let mut all = suggestions::mine(req, 201, 0).await?;
            cut = all.len() > 200;
            all.truncate(200);
            all
        }
    };
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = base(req);
    let items = list
        .iter()
        .map(|s| {
            let answered = matches!(s.state, Stage::Adopted | Stage::Deferred);
            let href = format!("{base}/{}", s.id);
            let sender = if director { author(tr, s) } else { String::new() };
            let date = fmt.date(s.sent_on);
            let state = tr.t(state_key(s.state));
            let unseen = !director && s.unseen;
            let summary = s.title.clone().unwrap_or_else(|| s.body.clone());
            let mut cells = vec![Cell::plain(summary.clone()), Cell::chip(if unseen { "late" } else { "neutral" }, if unseen { tr.t("suggestions-unseen") } else { state.clone() }), Cell::plain(date.clone())];
            if director {
                cells.insert(1, Cell::plain(sender.clone()));
            }
            Item {
                cut: false,
                id: s.id,
                views: vec!["all", if answered { "answered" } else { "open" }],
                filters: Vec::new(),
                search: format!("{} {} {sender}", s.title.as_deref().unwrap_or_default(), s.body),
                sort: Vec::new(),
                amount: 0,
                row: Row {
                    name: summary,
                    href: href.clone(),
                    cells,
                    second: [date, sender].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · "),
                    actions: RowActions { button: None, items: vec![RowAction::link("eye", tr.t("suggestions-open-one"), href)] },
                    ..Row::default()
                },
            }
        })
        .collect();
    let mut items: Vec<Item> = items;
    crate::queue::mark_cut(&mut items, cut);
    Ok((items, list))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(auth: Auth, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = crate::page::translator_for_actor(&req.actor);
    let director = may(&req.actor, Action::ReviewSuggestions);
    let (items, _) = load(&req, tr).await.map_err(|e| auth.internal(e))?;
    let state = ListState::parse(def(director), form.pairs().filter(|(k, _)| *k != "cursor"));
    queue::print(req, &auth, services, form, &state, &spec(tr, director, String::new()), &items).await
}

struct Participation {
    staff: bool,
    guardians: bool,
    error: String,
}

#[derive(Template)]
#[template(path = "suggestions/box.html")]
struct BoxPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    base: String,
    notice: Option<String>,
    problem: Option<String>,
    can_send: bool,
    prompt: String,
    sender: String,
    send_id: Uuid,
    typed_title: String,
    body: String,
    error: String,
    digits_style: &'static str,
    /// Room used, shown from the start (030 FR-002).
    count: String,
    list: DataView,
    participation: Option<Participation>,
}

#[derive(Default)]
struct Shown {
    /// The id the form carries: kept across a refused send, so a retry is the same suggestion.
    send_id: Option<Uuid>,
    title: String,
    body: String,
    error: Option<&'static str>,
    participation_error: Option<&'static str>,
}

async fn page(
    req: &Request<'_>,
    auth: &Auth,
    cfg: &Config,
    query: &HashMap<String, String>,
    shown: Shown,
    status: StatusCode,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("suggestions-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let base = base(req);
    let director = may(actor, Action::ReviewSuggestions);
    let can_send = suggestions::access(&req.tx, actor).await.map_err(|e| auth.internal(e))?.can_send;
    let participation = match director {
        true => {
            let (staff, guardians) = suggestions::participation(&req.tx).await.map_err(|e| auth.internal(e))?;
            Some(Participation { staff, guardians, error: shown.participation_error.map(|k| tr.t(k)).unwrap_or_default() })
        }
        false => None,
    };

    // A queue that failed to load must not look empty (FR-005): the problem page offers the retry.
    let (items, _) = load(req, tr).await.map_err(|e| auth.internal(e))?;
    let state = ListState::parse(def(director), query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = queue::data_view(tr, &fmt, &state, &spec(tr, director, base.clone()), &SORTS, &items);
    let gender = if actor.form_of_address.as_deref() == Some("f") { Gender::Female } else { Gender::Male };
    let person = actor.person_name_ar.clone().or_else(|| actor.person_name_latin.clone()).unwrap_or_default();
    let school = actor.school.name_ar.clone();
    let page = BoxPage {
        layout,
        tr,
        shell,
        actions: director.then(|| HeaderAction { icon: "users".into(), label: tr.t("suggestions-who"), href: "#who".into() }).into_iter().collect(),
        title,
        notice: query.contains_key("sent").then(|| tr.t("suggestions-sent")).or_else(|| query.contains_key("saved").then(|| tr.t("suggestions-who-saved"))),
        problem: None,
        can_send,
        prompt: tr.t_args("suggestions-prompt", &Args::new().gender(gender)),
        sender: format!("{school} · {} · {person}", role_title(tr, actor.role, actor.form_of_address.as_deref())),
        count: format!("\u{2066}{}\u{2069}", fmt.digits(&format!("{} / {}", shown.body.chars().count(), rules::MAX_TEXT))),
        send_id: shown.send_id.unwrap_or_else(|| uuid_v7((cfg.now_ms)())),
        body: shown.body,
        typed_title: shown.title,
        error: shown.error.map(|k| tr.t(k)).unwrap_or_default(),
        digits_style: digits_style(tr),
        list,
        base,
        participation,
    };
    render(status, &page, &HeaderMap::new()).map(no_store)
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let response = page(&req, &auth, &cfg, &query, Shown::default(), StatusCode::OK).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}

async fn send(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let form = Form::parse(&body);
    let id: Uuid = form.text("id").parse().map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let typed = form.get("body").unwrap_or_default().replace("\r\n", "\n");
    let typed_title = form.get("title").unwrap_or_default().to_owned();
    let title = domain::inbox::title(Some(&typed_title)).map_err(|()| auth.problem(ProblemCode::ValidationFailed))?;
    let Some(text) = rules::text(&typed) else {
        let shown = Shown { send_id: Some(id), title: typed_title, body: typed, error: Some("suggestions-error-text"), ..Shown::default() };
        let response = page(&req, &auth, &cfg, &auth.filters, shown, StatusCode::UNPROCESSABLE_ENTITY).await?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(response);
    };
    let to = format!("{}?sent=1", base(&req));
    suggestions::send(&req, id, &text, title.as_deref()).await.map_err(|r| refused(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// The refusals that end in a problem page.
fn refused(auth: &Auth, refusal: Refusal) -> Problem {
    match refusal {
        Refusal::NotAllowed => auth.problem(ProblemCode::Forbidden),
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::Stale | Refusal::Invalid(_) => auth.problem(ProblemCode::ValidationFailed),
        Refusal::Db(e) => auth.internal(e),
    }
}

async fn participation(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    if !may(&req.actor, Action::ReviewSuggestions) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let to = format!("{}?saved=1", base(&req));
    match suggestions::set_participation(&req, form.get("staff").is_some(), form.get("guardians").is_some(), &form.text("reason")).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(Refusal::Invalid(_)) => {
            let shown = Shown { participation_error: Some("suggestions-error-reason"), ..Shown::default() };
            let response = page(&req, &auth, &cfg, &auth.filters, shown, StatusCode::UNPROCESSABLE_ENTITY).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(response)
        }
        Err(r) => Err(refused(&auth, r)),
    }
}

struct EventRow {
    heading: String,
    explanation: String,
    reason: String,
}

struct Decide {
    version: i32,
    can_review: bool,
    correcting: bool,
    chosen: &'static str,
    choices: Vec<Choice>,
    explanation: String,
    explanation_error: String,
    reason: String,
    reason_error: String,
}

#[derive(Template)]
#[template(path = "suggestions/detail.html")]
struct DetailPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    notice: Option<String>,
    problem: Option<String>,
    meta: String,
    state: String,
    subject: Option<String>,
    text: String,
    digits_style: &'static str,
    events: Vec<EventRow>,
    decide: Option<Decide>,
}

#[derive(Default)]
struct Typed {
    state: Option<Stage>,
    explanation: String,
    reason: String,
    invalid: Option<Invalid>,
    stale: bool,
    saved: bool,
}

async fn record(req: &Request<'_>, auth: &Auth, s: Suggestion, typed: Typed, status: StatusCode) -> Result<Response, Problem> {
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("suggestions-one");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let base = base(req);
    let director = may(actor, Action::ReviewSuggestions);
    let events = suggestions::events(&req.tx, &[s.id]).await.map_err(|e| auth.internal(e))?;
    let events = events
        .into_iter()
        .map(|(_, e)| EventRow {
            heading: format!("{} · {}", tr.t(state_key(e.state)), fmt.date(e.on)),
            explanation: e.explanation.unwrap_or_default(),
            reason: e.correction_reason.unwrap_or_default(),
        })
        .collect();
    let decide = director.then(|| Decide {
        version: s.version,
        can_review: s.state == Stage::Received,
        correcting: s.state.decided(),
        chosen: typed.state.map(Stage::as_str).unwrap_or_default(),
        choices: [Stage::Adopted, Stage::Deferred]
            .into_iter()
            .map(|v| Choice::new(v.as_str(), tr.t(state_key(v))))
            .collect(),
        explanation: typed.explanation.clone(),
        explanation_error: (typed.invalid == Some(Invalid::Explanation)).then(|| tr.t("suggestions-error-explanation")).unwrap_or_default(),
        reason: typed.reason.clone(),
        reason_error: (typed.invalid == Some(Invalid::Reason)).then(|| tr.t("suggestions-error-reason")).unwrap_or_default(),
    });
    let date = fmt.date(s.sent_on);
    let page = DetailPage {
        layout,
        tr,
        shell,
        title,
        actions: Vec::new(),
        back_href: if director && s.state.decided() { format!("{base}?state=answered") } else { base.clone() },
        action: format!("{base}/{}", s.id),
        notice: typed.saved.then(|| tr.t("suggestions-decision-saved")),
        problem: typed.stale.then(|| tr.t("suggestions-stale")),
        meta: if director { format!("{} · {date}", author(tr, &s)) } else { date },
        state: tr.t(state_key(s.state)),
        subject: s.title,
        text: s.body,
        digits_style: digits_style(tr),
        events,
        decide,
    };
    render(status, &page, &HeaderMap::new()).map(no_store)
}

async fn detail(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let s = suggestions::get(&req, id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    // Opening is what marks an answer read, and only for its author (FR-004, FR-005).
    if !may(&req.actor, Action::ReviewSuggestions) {
        suggestions::mark_seen(&req, id).await.map_err(|e| auth.internal(e))?;
    }
    let typed = Typed { saved: query.contains_key("saved"), ..Typed::default() };
    let response = record(&req, &auth, s, typed, StatusCode::OK).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}

async fn review(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    act(auth, db, id, Form::parse(&body), Some(Stage::Review)).await
}

async fn decide(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    act(auth, db, id, Form::parse(&body), None).await
}

async fn act(auth: Auth, db: Db, id: Uuid, form: Form, fixed: Option<Stage>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    if !may(&req.actor, Action::ReviewSuggestions) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let to = fixed
        .or_else(|| Stage::parse(&form.text("state")).filter(|s| s.decided()))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let version: i32 = form.text("version").parse().map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let explanation = form.get("explanation").unwrap_or_default().replace("\r\n", "\n");
    let reason = form.text("reason");
    let done = format!("{}/{id}?saved=1", base(&req));
    let typed = Typed { state: Some(to), explanation: explanation.clone(), reason: reason.clone(), ..Typed::default() };
    let (typed, status) = match suggestions::act(&req, id, version, to, &explanation, &reason).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&done));
        }
        Err(Refusal::Invalid(why)) => (Typed { invalid: Some(why), ..typed }, StatusCode::UNPROCESSABLE_ENTITY),
        Err(Refusal::Stale) => (Typed { stale: true, ..typed }, StatusCode::CONFLICT),
        Err(r) => return Err(refused(&auth, r)),
    };
    // Nothing was written, so the same transaction shows the newer state.
    let s = suggestions::get(&req, id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let response = record(&req, &auth, s, typed, status).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}
