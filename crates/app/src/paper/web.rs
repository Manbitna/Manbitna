//! The office's paper sheets (061): who works on paper, printing, entry with a review step, and the
//! link a sheet's square code opens. Every page asks `ManagePaper`.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Request;
use db::paper::{self, Filter};
use domain::attendance::Mark;
use domain::paper::{Kind, State as Sheet};
use domain::{Action, Resource};
use i18n::Translator;
use uuid::Uuid;

use super::{Column, Refused, Standing, code, recitation, standing, standings, week_of};
use crate::Config;
use crate::auth::{Auth, Token, session_token};
use crate::data_view::{Action as RowAction, Bulk, DataView, DvColumn, ListDef, ListState, Row, RowActions};
use crate::ui::Cell;
use crate::web::listing;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, Surface, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, home_path};
use crate::pdf;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::web::attendance_ui::{allow_action, now_utc};
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

mod extras;
mod form;
mod memorise;

/// The web list's views (068 FR-003): the sheets still out first, or those to enter when none is.
const OUT_FIRST: ListDef<'static> = ListDef { views: &["not_returned", "returned", "entered", "unprinted"], filters: &["teacher", "kind"], aliases: &[] };
const BACK_FIRST: ListDef<'static> = ListDef { views: &["returned", "not_returned", "entered", "unprinted"], filters: &["teacher", "kind"], aliases: &[] };

fn is_out(state: Sheet) -> bool {
    matches!(state, Sheet::WithTeacher | Sheet::NotReturned)
}

fn in_web_view(view: &str, state: Sheet) -> bool {
    match view {
        "not_returned" => is_out(state),
        "returned" => state == Sheet::Returned,
        "entered" => state == Sheet::Entered,
        _ => state == Sheet::Unprinted,
    }
}

const BASE: &str = "/s/{slug}/{role}/office/sheets";

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/p/{payload}", get(link))
        .route(BASE, get(list))
        .route(&format!("{BASE}/work"), post(work))
        .route(&format!("{BASE}/print"), post(print))
        .route(&format!("{BASE}/print/preview"), post(preview))
        .route(&format!("{BASE}/choices"), get(extras::choices_page).post(extras::choices_save))
        .route(&format!("{BASE}/check-in"), get(pile).post(take_in))
        .route(&format!("{BASE}/check-in.json"), post(check_in_api))
        .route(&format!("{BASE}/resolve"), post(resolve_api))
        .route(&format!("{BASE}/form"), get(form::page))
        .route(&format!("{BASE}/{{id}}"), get(sheet))
        .route(&format!("{BASE}/{{id}}/entry"), get(entry_api))
        .route(&format!("{BASE}/{{id}}/attendance"), post(attendance_api))
        .route(&format!("{BASE}/{{id}}/save"), axum::routing::put(save_api))
        .route(&format!("{BASE}/{{id}}/enter"), post(enter))
}

/// The school week a print dialog holds (068 FR-007).
pub(crate) struct PrintWeek {
    /// A day of the week, as the print form posts it.
    pub week: String,
    pub range: String,
    pub current: bool,
}

pub(crate) fn print_week(fmt: &SchoolFormat, today: NaiveDate, day: NaiveDate) -> PrintWeek {
    let (from, to) = week_of(day);
    PrintWeek { week: day.to_string(), range: format!("{} – {}", fmt.date(from), fmt.date(to)), current: from == week_of(today).0 }
}

/// A line of a picker.
pub(crate) struct PickItem {
    pub value: Uuid,
    pub label: String,
    pub sub: String,
    pub checked: bool,
}

/// A paper's classes, or the teachers: tick them all at once, or open it and tick some (068 FR-006).
pub(crate) struct Pick {
    pub name: &'static str,
    pub title: String,
    pub items: Vec<PickItem>,
    pub search: bool,
    pub count: String,
    /// The count's words with `%c` chosen and `%t` in all, and the school's digits, for the script.
    pub pattern: String,
    pub digits: String,
}

/// From this many lines a picker can be searched.
const SEARCH_FROM: usize = 7;

impl Pick {
    pub fn new(tr: Translator, fmt: &SchoolFormat, name: &'static str, title: &str, items: Vec<PickItem>) -> Self {
        let words = |chosen: String, total: String| tr.t_args("paper-pick-count", &i18n::Args::new().str("chosen", chosen).str("total", total));
        let chosen = items.iter().filter(|i| i.checked).count();
        Pick {
            name,
            title: tr.t(title),
            search: items.len() >= SEARCH_FROM,
            count: words(fmt.digits(&chosen.to_string()), fmt.digits(&items.len().to_string())),
            pattern: words("%c".into(), "%t".into()),
            digits: fmt.digits("0123456789"),
            items,
        }
    }
}

/// The three papers made class by class; `classes` are `(group, label, memorisation ticked)`.
pub(crate) fn class_picks(tr: Translator, fmt: &SchoolFormat, classes: &[(Uuid, String, bool)]) -> Vec<Pick> {
    if classes.is_empty() {
        return Vec::new();
    }
    [("memorise", "paper-print-memorisation"), ("exercises", "paper-print-exercises"), ("term", "paper-print-term")]
        .into_iter()
        .map(|(name, title)| {
            let items = classes.iter().map(|c| PickItem { value: c.0, label: c.1.clone(), sub: String::new(), checked: name == "memorise" && c.2 }).collect();
            Pick::new(tr, fmt, name, title, items)
        })
        .collect()
}

/// The dialog of `paper/_print_dialog.html`: for the teachers to pick on the sheets page, or for one
/// teacher (068 FR-009).
pub(crate) struct PrintDialog {
    pub id: String,
    pub testid: &'static str,
    /// The sheets page's address.
    pub base: String,
    /// The teachers to pick from; `None` when the dialog is for `teacher` alone.
    pub teachers: Option<Pick>,
    pub teacher: Option<Uuid>,
    pub classes: Vec<Pick>,
    pub week: PrintWeek,
}

struct TeacherRow {
    person: Uuid,
    staff: Uuid,
    name: String,
    groups: String,
    on_paper: bool,
}

#[derive(Template)]
#[template(path = "paper/list.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    back_href: String,
    base: String,
    tabs: Vec<crate::ui::Tab>,
    teachers_tab: bool,
    /// Nobody works on paper and no sheet exists.
    nobody: bool,
    teachers_href: String,
    teachers: Vec<TeacherRow>,
    list: DataView,
    dialogs: Vec<PrintDialog>,
    photo_i18n: String,
    count: String,
    returned_n: usize,
    total_n: usize,
    /// What was just received, and the sheets «تراجع» takes back.
    said: String,
    undo: Vec<Uuid>,
    /// The count is read aloud after receiving or undoing (068 FR-013).
    announce: bool,
    warnings: Vec<String>,
    error: String,
    /// The slip or request dialog, already filled when a scanned code asked for it.
    slip: Option<form::SlipBody>,
}

/// What receiving or undoing leaves to say on the page.
#[derive(Default)]
struct Outcome {
    said: String,
    undo: Vec<Uuid>,
    announce: bool,
    warnings: Vec<String>,
    error: String,
}

async fn open<'a>(auth: &Auth, conn: &'a mut db::tokio_postgres::Client) -> Result<Request<'a>, Problem> {
    let req = auth.begin(conn).await?;
    let today = req.actor.school.today;
    if !allow_action(&req, Action::ManagePaper, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    Ok(req)
}

async fn open_not_found<'a>(auth: &Auth, conn: &'a mut db::tokio_postgres::Client) -> Result<Request<'a>, Problem> {
    let req = auth.begin(conn).await?;
    let today = req.actor.school.today;
    if !allow_action(&req, Action::ManagePaper, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    Ok(req)
}

async fn resolve_api(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open_not_found(&auth, &mut conn).await?;
    let mut out = crate::api::paper::resolve_json(&req, &auth, &config, &services, &headers, &body).await?;
    let base = base(&req);
    if let Some(id) = out.get("sheet").and_then(|s| s.get("id")).and_then(|v| v.as_str()) {
        out["entry_url"] = serde_json::json!(format!("{base}/{id}"));
    }
    if let Some(form) = out.get("form") {
        let form_num = if form.get("kind").and_then(|v| v.as_str()) == Some("behaviour_slip") { 1 } else { 2 };
        let url = match form.get("staff_id").and_then(|v| v.as_str()) {
            Some(staff) => format!("{base}/form?staff={staff}&form={form_num}"),
            None => format!("{base}/form?form={form_num}"),
        };
        out["form_url"] = serde_json::json!(url);
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(crate::api::reply(axum::http::StatusCode::OK, &out)))
}

async fn entry_api(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open_not_found(&auth, &mut conn).await?;
    let found = found(&req, &auth, &config, params.get("id").map_or("", String::as_str)).await?;
    let out = crate::api::paper::sheet_entry(&req, &auth, &found).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(crate::api::reply(axum::http::StatusCode::OK, &out)))
}

async fn check_in_api(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open_not_found(&auth, &mut conn).await?;
    let out = crate::api::paper::check_in_json(&req, &auth, &config, &services, &headers, &body).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(crate::api::reply(axum::http::StatusCode::OK, &out)))
}

async fn attendance_api(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open_not_found(&auth, &mut conn).await?;
    let id = Uuid::parse_str(params.get("id").map_or("", String::as_str)).map_err(|_| auth.problem(ProblemCode::NotFound))?;
    let (out, commit) = crate::api::paper::attendance_json(&req, &auth, &config, id, &headers, &body).await?;
    if commit {
        req.commit().await.map_err(|e| auth.internal(e))?;
    }
    Ok(no_store(crate::api::reply(axum::http::StatusCode::OK, &out)))
}

async fn save_api(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open_not_found(&auth, &mut conn).await?;
    let id = Uuid::parse_str(params.get("id").map_or("", String::as_str)).map_err(|_| auth.problem(ProblemCode::NotFound))?;
    let (status, out) = crate::api::paper::save_json(&req, &auth, &config, id, &headers, &body).await?;
    if status == axum::http::StatusCode::OK {
        req.commit().await.map_err(|e| auth.internal(e))?;
    }
    Ok(no_store(crate::api::reply(status, &out)))
}

pub(crate) fn photo_i18n_json(tr: Translator) -> String {
    const KEYS: &[&str] = &[
        "paper-photo-idle-hint",
        "paper-photo-move-back",
        "paper-photo-reading-progress",
        "paper-photo-read-complete",
        "paper-photo-too-dark",
        "paper-photo-blurry",
        "paper-photo-two-sheets",
        "paper-photo-private-note-web",
        "paper-photo-manual-entry",
        "paper-photo-choose-image",
        "paper-photo-read-from-image",
        "paper-photo-file-unsupported",
        "paper-photo-file-too-dark",
        "paper-photo-file-blurry",
        "paper-photo-file-missing-corners",
        "paper-photo-file-unreadable",
        "paper-photo-nocam-web",
        "paper-photo-nocam-none",
        "paper-photo-layout-new-web",
        "paper-photo-layout-old-web",
        "paper-photo-sheet-progress",
        "paper-photo-page-title",
        "paper-photo-page-duplicate",
        "paper-photo-page-manual",
        "paper-photo-pages-progress",
        "paper-photo-missing-pages",
        "paper-photo-next-missing-page",
        "paper-photo-count-absent",
        "paper-photo-count-late",
        "paper-photo-count-excused",
        "paper-photo-count-present",
        "paper-photo-count-confirm",
        "paper-photo-another-sheet",
        "paper-photo-review",
        "paper-photo-to-confirm-count",
        "paper-photo-clear-count",
        "paper-photo-unread-count",
        "paper-photo-fold-note",
        "paper-photo-reason-double",
        "paper-photo-reason-double-underlined",
        "paper-photo-reason-faint",
        "paper-photo-reason-unread",
        "paper-photo-zoom-underline-hint",
        "paper-photo-zoom-row",
        "paper-photo-confirm-choice",
        "paper-photo-rescan",
        "paper-photo-rescan-missing",
        "paper-photo-joined-pupils",
        "paper-photo-mostly-doubtful-title",
        "paper-photo-mostly-doubtful-body",
        "paper-photo-clear-of-total",
        "paper-photo-replaced-title",
        "paper-photo-replaced-body",
        "paper-photo-open-sheet",
        "paper-photo-slip-title",
        "paper-photo-slip-body",
        "paper-photo-request-title",
        "paper-photo-request-body",
        "paper-photo-open-form",
        "paper-photo-pile-next",
        "paper-photo-queue-title",
        "paper-photo-queue-ready",
        "paper-photo-queue-private-web",
        "paper-photo-queue-start",
        "paper-photo-sent-next",
        "paper-photo-next-sheet",
        "paper-photo-handwriting-count",
        "paper-photo-handwriting-other",
        "paper-photo-handwriting-type",
        "paper-photo-handwriting-empty",
        "paper-photo-taken-unconfirmed",
        "paper-photo-day-sent-locked",
        "paper-photo-back-to-form",
        "paper-photo-reading-error",
        "paper-photo-conflict-sent",
        "paper-photo-clear-rows",
        "paper-photo-change-answer",
        "paper-photo-save-confirm",
        "paper-photo-apply-to-form",
        "paper-photo-skip-sheet",
        "paper-photo-check-in-camera",
        "paper-photo-check-in-only-code",
        "paper-photo-choose-option",
        "paper-photo-clear-empty",
        "paper-photo-drop-reading",
        "paper-photo-sheet-named",
        "paper-photo-network-kept",
        "paper-photo-load-failed",
        "paper-photo-other-pages",
        "paper-photo-try-camera",
        "paper-photo-send-day",
        "paper-photo-review-day",
        "paper-photo-open-register",
        "paper-photo-unknown-sheet",
        "paper-photo-method-read",
        "paper-photo-method-manual",
        "paper-mark-present",
        "paper-mark-absent",
        "paper-mark-late",
        "paper-mark-excused",
        "paper-word-mastered",
        "paper-word-memorized",
        "paper-word-revision",
        "paper-col-owed",
        "paper-col-all",
        "paper-col-half",
        "paper-col-review",
        "paper-col-next",
        "paper-col-other",
        "paper-col-verse",
        "paper-term-goal-new",
        "paper-term-goal-review",
        "paper-term-back-note",
        "paper-exercises-new",
        "paper-review-alerts",
        "paper-review-quiet",
        "paper-notice-sent",
        "paper-notice-saved",
        "paper-taken",
        "progress-kind-new",
        "progress-unit",
        "progress-unit-size",
        "progress-surah",
        "progress-unit-choice-surah",
        "progress-unit-choice-verses",
        "progress-unit-choice-page",
        "progress-unit-choice-eighth",
        "progress-unit-choice-quarter",
        "progress-unit-choice-half",
        "progress-unit-choice-hizb",
        "scan-stop",
        "action-close",
    ];
    let mut map = serde_json::Map::new();
    for key in KEYS {
        map.insert((*key).to_string(), serde_json::Value::String(tr.t(key)));
    }
    serde_json::Value::Object(map).to_string().replace("</", "<\\/")
}

pub(crate) fn base(req: &Request<'_>) -> String {
    school_path(&req.actor.school.slug, format_args!("/{}/office/sheets", req.actor.role.as_str()))
}

pub(crate) fn state_label(tr: Translator, state: Sheet) -> String {
    tr.t(match state {
        Sheet::Unprinted => "paper-state-unprinted",
        Sheet::WithTeacher => "paper-state-with-teacher",
        Sheet::NotReturned => "paper-state-not-returned",
        Sheet::Returned => "paper-state-returned",
        Sheet::Entered => "paper-state-entered",
    })
}

async fn list(
    auth: Auth,
    headers: HeaderMap,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let response = sheets_page(&req, &auth, &config, &headers, &query, Outcome::default()).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}

async fn recent(req: &Request<'_>, config: &Config) -> db::Result<Vec<Standing>> {
    let from = week_of(req.actor.school.today).0 - chrono::Days::new(56);
    standings(req, Filter { from: Some(from), ..Filter::default() }, now_utc(config)).await
}

async fn sheets_page(req: &Request<'_>, auth: &Auth, config: &Config, headers: &HeaderMap, query: &HashMap<String, String>, outcome: Outcome) -> Result<Response, Problem> {
    let today = req.actor.school.today;
    let found = recent(req, config).await.map_err(|e| auth.internal(e))?;
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t("paper-title")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = base(req);
    let def = if found.iter().any(|s| is_out(s.state)) { OUT_FIRST } else { BACK_FIRST };
    let state = ListState::parse(def, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = sheet_list(tr, &fmt, today, &found, &base, &state);
    if listing::wants_list(headers) {
        return listing::fragment(list, headers);
    }
    let returned_n = found.iter().filter(|s| s.state == Sheet::Returned).count();
    let total_n = returned_n + found.iter().filter(|s| is_out(s.state)).count();
    let count = i18n::Args::new().str("returned", fmt.digits(&returned_n.to_string())).str("expected", fmt.digits(&total_n.to_string()));
    let slip = match query.get("slip") {
        Some(form) => Some(form::slip_body(req, auth, tr, query.get("staff").map(String::as_str), form == "2").await?),
        None => None,
    };
    let teachers = paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?;
    let staff: Vec<Uuid> = teachers.iter().map(|t| t.staff_id).collect();
    let taught = paper::teacher_classes(&req.tx, &staff, today).await.map_err(|e| auth.internal(e))?;
    let on: Vec<&paper::Teacher> = teachers.iter().filter(|t| t.on_paper).collect();
    let classes_of = |ids: &[Uuid]| {
        let mut out: Vec<(Uuid, String, bool)> = Vec::new();
        for (_, group, label, ticked) in taught.iter().filter(|c| ids.contains(&c.0)) {
            if !out.iter().any(|o| o.0 == *group) {
                out.push((*group, label.clone(), *ticked));
            }
        }
        out
    };
    let dialog = |id: String, full: bool, who: &[&paper::Teacher]| {
        let groups_of = |staff: Uuid| taught.iter().filter(|c| c.0 == staff).map(|c| c.2.as_str()).collect::<Vec<_>>().join(" · ");
        let items = who.iter().map(|t| PickItem { value: t.staff_id, label: t.name.clone(), sub: groups_of(t.staff_id), checked: true }).collect();
        PrintDialog {
            id,
            testid: "paper-print-form",
            base: base.clone(),
            teachers: full.then(|| Pick::new(tr, &fmt, "teacher", "paper-teachers", items)),
            teacher: who.first().filter(|_| !full).map(|t| t.staff_id),
            classes: class_picks(tr, &fmt, &classes_of(&who.iter().map(|t| t.staff_id).collect::<Vec<_>>())),
            week: print_week(&fmt, today, today),
        }
    };
    let teachers_tab = query.get("tab").is_some_and(|t| t == "teachers");
    let mut dialogs = Vec::new();
    if !on.is_empty() {
        dialogs.push(dialog("print-dialog".into(), true, &on));
    }
    if teachers_tab {
        dialogs.extend(on.iter().map(|t| dialog(format!("print-{}", t.staff_id), false, &[t])));
    }
    let tabs = [(false, "paper-tab-sheets", base.clone()), (true, "paper-tab-teachers", format!("{base}?tab=teachers"))]
        .into_iter()
        .map(|(key, label, href)| crate::ui::Tab { label: tr.t(label), href, selected: key == teachers_tab, badge: String::new() })
        .collect();
    let rows = teachers
        .iter()
        .map(|t| TeacherRow {
            person: t.person_id,
            staff: t.staff_id,
            name: t.name.clone(),
            groups: taught.iter().filter(|c| c.0 == t.staff_id).map(|c| c.2.as_str()).collect::<Vec<_>>().join(" · "),
            on_paper: t.on_paper,
        })
        .collect();
    let page = ListPage {
        back_href: home_path(&req.actor.school.slug, req.actor.role),
        title: tr.t("paper-title"),
        nobody: on.is_empty() && found.is_empty(),
        teachers_href: format!("{base}?tab=teachers"),
        tabs,
        teachers_tab,
        teachers: rows,
        dialogs,
        list,
        photo_i18n: photo_i18n_json(tr),
        count: tr.t_args("paper-check-in-count", &count),
        returned_n,
        total_n,
        said: outcome.said,
        undo: outcome.undo,
        announce: outcome.announce,
        warnings: outcome.warnings,
        error: outcome.error,
        slip,
        layout,
        tr,
        shell,
        base,
    };
    Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The sheets of the chosen view, searched by number, teacher or group (068 FR-003, FR-004).
fn sheet_list(tr: Translator, fmt: &SchoolFormat, today: NaiveDate, found: &[Standing], base: &str, state: &ListState) -> DataView {
    let kind = |s: &Standing| tr.t(&format!("paper-kind-{}", s.sheet.kind.as_str()));
    let (mut teachers, mut kinds) = (Vec::<(String, String)>::new(), Vec::<(String, String)>::new());
    for s in found {
        let teacher = (s.sheet.staff_id.to_string(), s.sheet.teacher.clone());
        if !teachers.contains(&teacher) {
            teachers.push(teacher);
        }
        let k = (s.sheet.kind.as_str().to_string(), kind(s));
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    let q = arabic::normalise(&state.q);
    let rows = found
        .iter()
        .filter(|s| in_web_view(&state.view, s.state))
        .filter(|s| state.filter("teacher").is_empty() || s.sheet.staff_id.to_string() == state.filter("teacher"))
        .filter(|s| state.filter("kind").is_empty() || s.sheet.kind.as_str() == state.filter("kind"))
        .filter_map(|s| {
            let plain = format!("{:04}", s.sheet.number);
            let number = fmt.digits(&plain);
            let (teacher, group) = (s.sheet.teacher.clone(), s.sheet.group_label.clone());
            let hit = q.is_empty() || arabic::normalise(&format!("{plain} {number} {teacher} {group}")).contains(&q);
            if !hit {
                return None;
            }
            let (chip, words) = super::chip(tr, today, s);
            let chip = match chip {
                "done" => "present",
                "missing" => "late",
                "waiting" => "unmarked",
                _ => "neutral",
            };
            let dates = format!("{} – {}", fmt.date(s.sheet.starts_on), fmt.date(s.sheet.ends_on));
            let (id, href) = (s.sheet.id.to_string(), format!("{base}/{}", s.sheet.id));
            let post = |icon: &str, key: &str, field: &str| {
                let mut fields = state.pairs();
                fields.push((field.to_string(), id.clone()));
                RowAction { post: format!("{base}/check-in"), fields, ..RowAction::link(icon, tr.t(key), String::new()) }
            };
            let actions = match s.state {
                Sheet::WithTeacher | Sheet::NotReturned => RowActions { button: Some(post("check", "paper-receive", "id")), items: Vec::new() },
                Sheet::Returned => RowActions { button: Some(RowAction::link("pencil", tr.t("paper-enter"), href.clone())), items: vec![post("circle-x", "paper-check-in-undo", "undo")] },
                _ => RowActions::default(),
            };
            Some(Row {
                id: id.clone(),
                name: number.clone(),
                href: href.clone(),
                actions,
                second: format!("{teacher} · {group} · {words}"),
                cells: vec![Cell::plain(number), Cell::plain(teacher), Cell::plain(group), Cell::plain(kind(s)), Cell::plain(dates), Cell::chip(chip, words)],
                testid: format!("sheet-{}", s.sheet.number),
                ..Row::default()
            })
        })
        .collect();
    let views = [("not_returned", "paper-state-not-returned"), ("returned", "paper-views-to-enter"), ("entered", "paper-state-entered"), ("unprinted", "paper-views-unprinted")]
        .into_iter()
        .map(|(view, label)| (view, tr.t(label), found.iter().filter(|s| in_web_view(view, s.state)).count() as i64))
        .collect();
    let list = listing::Listing {
        id: "paper-sheets",
        title_key: "paper-sheets",
        base: base.to_string(),
        search: Some(tr.t("paper-search")),
        views,
        filters: vec![listing::filter("teacher", tr.t("paper-teacher"), teachers), listing::filter("kind", tr.t("paper-kind"), kinds)],
        columns: vec![
            listing::column(tr, "number", "paper-number", 10),
            listing::column(tr, "teacher", "paper-teacher", 22),
            DvColumn { optional: true, ..listing::column(tr, "group", "paper-group", 20) },
            DvColumn { optional: true, ..listing::column(tr, "kind", "paper-kind", 12) },
            DvColumn { optional: true, ..listing::column(tr, "dates", "paper-dates", 20) },
            listing::column(tr, "state", "paper-state", 16),
        ],
        rows,
        paged: None,
        empty: tr.t("paper-sheets-empty"),
        bulk: Vec::new(),
    };
    let mut list = listing::view_of(list, tr, fmt, state);
    // Rows are ticked only to receive several at once; sheets print from the dialog (068 FR-006, FR-011).
    list.select_only = true;
    list.print = String::new();
    if state.view == "not_returned" && !list.rows.is_empty() {
        let receive = format!("{base}/check-in");
        list.print = receive.clone();
        list.bulk = vec![Bulk { icon: "check".into(), label: tr.t("paper-receive-selected"), action: receive, same_tab: true }];
    }
    list
}

async fn work(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let form = Form::parse(&body);
    let person = Uuid::parse_str(&form.text("person")).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let on = form.text("paper") == "1";
    let today = req.actor.school.today;
    if !paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?.iter().any(|t| t.person_id == person) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    paper::set_work(&req, uuid_v7((config.now_ms)()), person, on).await.map_err(|e| auth.internal(e))?;
    let to = match Uuid::parse_str(&form.text("staff")) {
        Ok(staff) if form.text("back") == "staff" => school_path(&req.actor.school.slug, format_args!("/{}/office/staff/{staff}", req.actor.role.as_str())),
        _ => format!("{}?tab=teachers", base(&req)),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// What a print dialog asks for: the teachers ticked and the sheets wanted on `day`.
async fn asked(req: &Request<'_>, form: &Form, day: NaiveDate) -> db::Result<(Vec<Uuid>, Vec<Uuid>, super::print::Forms)> {
    let ids = |name: &str| form.all(name).into_iter().filter_map(|v| Uuid::parse_str(v).ok()).collect::<Vec<_>>();
    let wanted = ids("teacher");
    // A ticked class counts only when one of the ticked teachers teaches it.
    let optional = async |name: &str| -> db::Result<Vec<Uuid>> {
        let ticked = ids(name);
        if ticked.is_empty() || wanted.is_empty() {
            return Ok(Vec::new());
        }
        Ok(paper::classes(&req.tx, &wanted, day).await?.into_iter().map(|c| c.0).filter(|c| ticked.contains(c)).collect())
    };
    let forms = super::print::Forms {
        slips: form.get("slips").is_some(),
        requests: form.get("requests").is_some(),
        exercises: optional("exercises").await?,
        term: optional("term").await?,
        availability: form.get("availability").is_some(),
    };
    Ok((wanted, ids("memorise"), forms))
}

fn posted_day(auth: &Auth, form: &Form) -> Result<NaiveDate, Problem> {
    form.text("week").parse().map_err(|_| auth.problem(ProblemCode::ValidationFailed))
}

/// Makes the week's sheets of the chosen teachers and returns them as one PDF.
async fn print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let form = Form::parse(&body);
    let day = posted_day(&auth, &form)?;
    let (wanted, memorise, forms) = asked(&req, &form, day).await.map_err(|e| auth.internal(e))?;
    // No box ticked prints nothing, not everyone.
    if wanted.is_empty() {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let bytes = super::print::week(&auth, req, &config, &services, day, &wanted, &memorise, forms).await?;
    Ok(pdf::file(bytes, "sheets"))
}

#[derive(Template)]
#[template(path = "paper/_print_preview.html")]
struct PreviewView {
    tr: Translator,
    d: PrintDialog,
    /// What the dialog says under the choices.
    note: String,
    problem: String,
}

/// The dialog's week block and page count for what it holds now (068 FR-007, FR-008). Nothing is
/// created or recorded.
async fn preview(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let form = Form::parse(&body);
    let today = req.actor.school.today;
    let day = match form.text("step").as_str() {
        "0" => today,
        "-1" => posted_day(&auth, &form)?.checked_sub_days(chrono::Days::new(7)).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?,
        "1" => posted_day(&auth, &form)?.checked_add_days(chrono::Days::new(7)).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?,
        _ => posted_day(&auth, &form)?,
    };
    let (wanted, memorise, forms) = asked(&req, &form, day).await.map_err(|e| auth.internal(e))?;
    let (pages, left_out) = match wanted.is_empty() {
        true => (0, Vec::new()),
        false => super::print::preview(&req, &config, day, &wanted, &memorise, &forms).await.map_err(|e| auth.internal(e))?,
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let count = |n: usize| fmt.digits(&n.to_string());
    let problem = match pages {
        0 => tr.t("paper-print-none"),
        n if n > super::print::MAX_PAGES => tr.t_args("paper-print-too-many", &i18n::Args::new().str("max", count(super::print::MAX_PAGES))),
        _ => String::new(),
    };
    let mut note = match problem.is_empty() {
        true => fmt.digits(&tr.t_args("paper-print-pages", &i18n::Args::new().num("count", pages as i64))),
        false => String::new(),
    };
    if !left_out.is_empty() {
        let names = tr.t_args("paper-print-left-out", &i18n::Args::new().str("names", left_out.join("، ")));
        note = [note, names].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    // Only the id and the week travel back: the choices stay as the person left them.
    let id = Some(form.text("dialog")).filter(|d| d == "print-dialog" || d.strip_prefix("print-").is_some_and(|s| Uuid::parse_str(s).is_ok())).unwrap_or_else(|| "print-dialog".into());
    let d = PrintDialog { id, testid: "paper-print-form", base: base(&req), teachers: None, teacher: None, classes: Vec::new(), week: print_week(&fmt, today, day) };
    let view = PreviewView { tr, d, note, problem };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &view, &HeaderMap::new())?))
}

/// The check-in page is the sheets page (068 FR-011).
async fn pile(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let to = base(&req);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// Receives sheets: one typed or scanned (`sheet`), or rows of the list (`id`); `undo` takes them back.
async fn take_in(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let form = Form::parse(&body);
    let now = now_utc(&config);
    let uuid = || uuid_v7((config.now_ms)());
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let ids = |name: &str| form.all(name).into_iter().filter_map(|v| Uuid::parse_str(v).ok()).collect::<Vec<_>>();
    let (undo, rows, typed) = (ids("undo"), ids("id"), form.text("sheet"));
    let mut outcome = Outcome { announce: true, ..Outcome::default() };

    // The rows named, and the typed or scanned sheet with its page.
    let mut targets: Vec<(Standing, Option<u8>)> = Vec::new();
    if !undo.is_empty() || !rows.is_empty() {
        let mut found = recent(&req, &config).await.map_err(|e| auth.internal(e))?;
        for id in undo.iter().chain(&rows) {
            let at = found.iter().position(|s| s.sheet.id == *id).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            targets.push((found.swap_remove(at), None));
        }
    } else {
        match super::resolve(&req, &services.settings.check_in_secret, &typed, now).await.map_err(|e| auth.internal(e))? {
            None => outcome.error = tr.t("paper-error-unknown"),
            Some(target) => targets.push(target),
        }
    }

    let (mut received, today) = (Vec::new(), req.actor.school.today);
    for (standing, page) in &targets {
        if !undo.is_empty() {
            super::undo_return(&req, standing, uuid).await.map_err(|e| auth.internal(e))?;
            continue;
        }
        if super::check_in(&req, standing, *page, uuid).await.map_err(|e| auth.internal(e))? {
            received.push(standing);
        }
        for key in super::warnings(standing, today) {
            let warning = tr.t(key);
            if !outcome.warnings.contains(&warning) {
                outcome.warnings.push(warning);
            }
        }
    }
    let named = |s: &Standing| format!("{} {} · {}", tr.t("paper-sheet"), fmt.digits(&format!("{:04}", s.sheet.number)), s.sheet.teacher);
    outcome.said = match (received.as_slice(), targets.as_slice()) {
        _ if !undo.is_empty() => String::new(),
        ([one], _) => named(one),
        // Already in, or entered: still say which sheet was read.
        ([], [(one, _)]) => named(one),
        ([], _) => String::new(),
        (many, _) => tr.t_args("paper-received-many", &i18n::Args::new().num("count", many.len() as i64)),
    };
    outcome.said = fmt.digits(&outcome.said);
    outcome.undo = received.iter().map(|s| s.sheet.id).collect();

    // The list returns as it was, search and filters included.
    let query: HashMap<String, String> = ["view", "q", "teacher", "kind", "sort"].into_iter().map(|k| (k.to_string(), form.text(k))).collect();
    let response = sheets_page(&req, &auth, &config, &HeaderMap::new(), &query, outcome).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}

struct Pupil {
    id: Uuid,
    name: String,
    mark: String,
}

struct Day {
    id: Uuid,
    batch: Uuid,
    label: String,
    /// Why nothing can be typed for this day; empty when it can.
    closed: String,
    taken: bool,
    pupils: Vec<Pupil>,
    /// The review of what would be sent.
    summary: String,
    alerts: bool,
    /// Where a scanned sheet opens (FR-047).
    landing: bool,
}

#[derive(Template)]
#[template(path = "paper/sheet.html")]
struct SheetView {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    action: String,
    sheet_id: Uuid,
    sheets_base: String,
    photo_i18n: String,
    from_photo: bool,
    subtitle: String,
    state: String,
    notice: String,
    error: String,
    reviewing: bool,
    days: Vec<Day>,
    warnings: Vec<String>,
}

const MARKS: [(&str, Mark); 3] = [("absent", Mark::Absent), ("late", Mark::Late), ("excused", Mark::Excused)];

/// The columns a posted form holds.
fn columns(form: &Form) -> Vec<Column> {
    let from_photo = form.text("from_photo") == "1";
    form.all("day")
        .into_iter()
        .filter_map(|v| Uuid::parse_str(v).ok())
        .filter_map(|session| {
            let batch_id = Uuid::parse_str(&form.text(&format!("batch_{session}"))).ok()?;
            let taken = form.text(&format!("taken_{session}")) == "1";
            let exceptions = form
                .all(&format!("pupil_{session}"))
                .into_iter()
                .filter_map(|v| Uuid::parse_str(v).ok())
                .filter_map(|student| {
                    let typed = form.text(&format!("mark_{session}_{student}"));
                    MARKS.iter().find(|(k, _)| *k == typed).map(|(_, m)| (student, *m))
                })
                .collect::<Vec<_>>();
            (taken || !exceptions.is_empty()).then_some(Column { session_id: session, batch_id, taken, from_photo, exceptions })
        })
        .collect()
}

fn refusal_key(refused: &Refused) -> Option<&'static str> {
    Some(match refused {
        Refused::NotAllowed => "paper-error-not-allowed",
        Refused::Cancelled => "paper-error-cancelled",
        Refused::Upcoming => "paper-error-upcoming",
        Refused::AlreadySent => "paper-error-sent",
        Refused::NotTaken => "paper-error-not-taken",
        Refused::NotOnRoster => "paper-error-roster",
        Refused::Register(_) => "paper-error-register",
        Refused::Db(_) => return None,
    })
}

#[allow(clippy::too_many_arguments)]
async fn sheet_view(
    req: &Request<'_>,
    auth: &Auth,
    config: &Config,
    found: &Standing,
    typed: &[Column],
    reviewing: bool,
    notice: String,
    error: String,
) -> Result<SheetView, Problem> {
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t("paper-title")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let today = req.actor.school.today;
    let groups: Vec<Uuid> = found.sheet.group_id.into_iter().collect();
    let enrolments = paper::enrolments(&req.tx, &groups, found.sheet.starts_on, found.sheet.ends_on).await.map_err(|e| auth.internal(e))?;
    let mut days = Vec::new();
    for session in &found.sessions {
        let column = typed.iter().find(|c| c.session_id == session.id);
        if reviewing && column.is_none() {
            continue;
        }
        let closed = if !session.held {
            tr.t("paper-error-cancelled")
        } else if session.submitted {
            tr.t("paper-day-sent")
        } else if session.date > today {
            tr.t("paper-error-upcoming")
        } else if session.staff_id != found.sheet.staff_id {
            tr.t("paper-error-not-allowed")
        } else {
            String::new()
        };
        let pupils: Vec<Pupil> = match closed.is_empty() {
            false => Vec::new(),
            true => enrolments
                .iter()
                .filter(|e| e.group_id == session.group_id && e.on(session.date))
                .map(|e| Pupil {
                    id: e.student_id,
                    name: e.name.clone(),
                    mark: column
                        .and_then(|c| c.exceptions.iter().find(|(s, _)| *s == e.student_id))
                        .and_then(|(_, m)| MARKS.iter().find(|(_, v)| v == m))
                        .map_or_else(String::new, |(k, _)| (*k).to_string()),
                })
                .collect(),
        };
        let present = pupils.iter().filter(|p| p.mark.is_empty()).count();
        let summary = i18n::Args::new().str("present", fmt.digits(&present.to_string())).str("others", fmt.digits(&(pupils.len() - present).to_string()));
        days.push(Day {
            id: session.id,
            batch: column.map_or_else(|| uuid_v7((config.now_ms)()), |c| c.batch_id),
            label: format!("{} · {}", fmt.date(session.date), fmt.digits(&session.start.format("%H:%M").to_string())),
            closed,
            taken: column.is_some_and(|c| c.taken),
            summary: tr.t_args("paper-review-counts", &summary),
            alerts: session.date == today,
            landing: super::landing_session(found, today) == Some(session.id),
            pupils,
        });
    }
    Ok(SheetView {
        actions: Vec::new(),
        title: format!("{} {}", tr.t("paper-sheet"), fmt.digits(&format!("{:04}", found.sheet.number))),
        subtitle: format!("{} · {}", found.sheet.teacher, found.sheet.group_label),
        state: state_label(tr, found.state),
        back_href: base(req),
        action: format!("{}/{}/enter", base(req), found.sheet.id),
        sheet_id: found.sheet.id,
        sheets_base: base(req),
        photo_i18n: photo_i18n_json(tr),
        from_photo: typed.iter().any(|c| c.from_photo),
        warnings: super::warnings(found, today).into_iter().map(|k| tr.t(k)).collect(),
        notice,
        error,
        reviewing,
        days,
        layout,
        tr,
        shell,
    })
}

async fn found(req: &Request<'_>, auth: &Auth, config: &Config, id: &str) -> Result<Standing, Problem> {
    let id = Uuid::parse_str(id).map_err(|_| auth.problem(ProblemCode::NotFound))?;
    standing(req, id, now_utc(config)).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn sheet(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let found = found(&req, &auth, &config, params.get("id").map_or("", String::as_str)).await?;
    if matches!(found.sheet.kind, Kind::Recitation | Kind::Start) {
        let page = memorise::view(&req, &auth, &config, &found, &Form::default(), &[], query.contains_key("saved")).await?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?));
    }
    if matches!(found.sheet.kind, Kind::Exercises | Kind::Term | Kind::Availability) {
        let page = extras::view(&req, &auth, &config, &found, &Form::default(), &[], query.contains_key("saved")).await?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?));
    }
    let notice = match query.contains_key("sent") {
        true => crate::page::translator_for_actor(&req.actor).t("paper-notice-sent"),
        false => String::new(),
    };
    let page = sheet_view(&req, &auth, &config, &found, &[], false, notice, String::new()).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?))
}

/// First post: the review. Second, with `confirm`: each reviewed day goes in as the teacher's.
async fn enter(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let found = found(&req, &auth, &config, params.get("id").map_or("", String::as_str)).await?;
    let form = Form::parse(&body);
    if matches!(found.sheet.kind, Kind::Recitation | Kind::Start) {
        match memorise::save(&req, &found, &form, || uuid_v7((config.now_ms)())).await {
            Ok(()) => {
                let to = format!("{}/{}?saved=1", base(&req), found.sheet.id);
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(see_other(&to));
            }
            Err(recitation::Refused::Db(e)) => return Err(auth.internal(e)),
            Err(recitation::Refused::Rows(errors)) => {
                // Nothing of a refused sheet is kept; what was typed stays in the form.
                req.rollback().await.map_err(|e| auth.internal(e))?;
                let req = open(&auth, &mut conn).await?;
                let page = memorise::view(&req, &auth, &config, &found, &form, &errors, false).await?;
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(no_store(render(axum::http::StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?));
            }
        }
    }
    if matches!(found.sheet.kind, Kind::Exercises | Kind::Term | Kind::Availability) {
        match extras::save(&req, &found, &form, || uuid_v7((config.now_ms)())).await {
            Ok(()) => {
                let to = format!("{}/{}?saved=1", base(&req), found.sheet.id);
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(see_other(&to));
            }
            Err(recitation::Refused::Db(e)) => return Err(auth.internal(e)),
            Err(recitation::Refused::Rows(errors)) => {
                req.rollback().await.map_err(|e| auth.internal(e))?;
                let req = open(&auth, &mut conn).await?;
                let page = extras::view(&req, &auth, &config, &found, &form, &errors, false).await?;
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(no_store(render(axum::http::StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?));
            }
        }
    }
    if found.sheet.kind != Kind::Attendance {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let typed = columns(&form);
    let confirm = form.text("confirm") == "1";
    let mut error = if typed.is_empty() { Some("paper-error-nothing") } else { None };
    for column in &typed {
        if error.is_some() {
            break;
        }
        let done = match confirm {
            true => super::send(&req, &found, column, now_utc(&config), || uuid_v7((config.now_ms)())).await,
            false => super::review(&req, &found, column).await.map(|(review, _)| review),
        };
        if let Err(refused) = done {
            let Some(key) = refusal_key(&refused) else { return Err(auth.internal(format!("{refused:?}"))) };
            error = Some(key);
        }
    }
    if confirm && error.is_none() {
        let to = format!("{}/{}?sent=1", base(&req), found.sheet.id);
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(see_other(&to));
    }
    // A refused day sends nothing: whatever it wrote is rolled back.
    req.rollback().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let reviewing = error.is_none();
    let page = sheet_view(&req, &auth, &config, &found, &typed, reviewing, String::new(), error.map(|k| tr.t(k)).unwrap_or_default()).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The square code on a sheet (FR-012, FR-013): it opens the sheet for an office member of the school
/// that signed it, and tells anyone else nothing.
async fn link(
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(payload): Path<String>,
    request: axum::extract::Request,
) -> Result<Response, Problem> {
    let (parts, _) = request.into_parts();
    let surface = Surface::of_path(parts.uri.path());
    let translator = crate::http::translator_for(&parts.headers);
    let missing = || Problem::new(ProblemCode::NotFound, surface, translator);
    let Some(token): Option<Token> = session_token(&parts, surface) else {
        return Ok(no_store(see_other("/sign-in")));
    };
    let conn = db.lease().await.map_err(|e| Problem::new(ProblemCode::Internal, surface, translator).with_cause(e))?;
    let memberships = db::context::my_memberships(&*conn, &token.hash())
        .await
        .map_err(|e| Problem::new(ProblemCode::Internal, surface, translator).with_cause(e))?;
    if memberships.is_empty() {
        return Ok(no_store(see_other("/sign-in")));
    }
    let host = parts.extensions.get::<crate::school_host::SchoolHost>();
    let office = memberships.iter().filter(|m| host.is_none_or(|h| h.includes(m))).find_map(|m| {
        let role = m.role.as_deref().and_then(domain::Role::parse).filter(|r| r.is_office())?;
        let target = code::read(&services.settings.check_in_secret, m.school_id?, &payload)?;
        Some((m.school_slug.clone()?, role, target))
    });
    let Some((slug, role, target)) = office else { return Err(missing()) };
    let path = match target {
        code::Target::Sheet { id, .. } => format!("/{}/office/sheets/{id}", role.as_str()),
        code::Target::Form { staff, form } => format!("/{}/office/sheets/form?staff={staff}&form={form}", role.as_str()),
    };
    Ok(no_store(see_other(&school_path(&slug, format_args!("{path}")))))
}
