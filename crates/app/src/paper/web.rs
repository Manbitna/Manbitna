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
use crate::data_view::{DataView, DvColumn, ListDef, ListState, Row};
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

const SHEETS: ListDef<'static> = ListDef { views: &["all"], filters: &[], aliases: &[] };

const BASE: &str = "/s/{slug}/{role}/office/sheets";

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/p/{payload}", get(link))
        .route(BASE, get(list))
        .route(&format!("{BASE}/work"), post(work))
        .route(&format!("{BASE}/print"), post(print))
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

struct TeacherRow {
    person: Uuid,
    staff: Uuid,
    name: String,
    on_paper: bool,
}

#[derive(Template)]
#[template(path = "paper/list.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    base: String,
    week: String,
    paper: Vec<TeacherRow>,
    others: Vec<TeacherRow>,
    /// `(group, label, ticked)`.
    classes: Vec<(Uuid, String, bool)>,
    list: DataView,
    check_in: String,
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
    let today = req.actor.school.today;
    let day = query.get("week").and_then(|w| w.parse::<NaiveDate>().ok()).unwrap_or(today);
    let teachers = paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?;
    // What still waits, and this week's.
    let found = standings(&req, Filter { from: Some(week_of(today).0 - chrono::Days::new(56)), ..Filter::default() }, now_utc(&config))
        .await
        .map_err(|e| auth.internal(e))?;
    let (tr, layout, shell) = chrome(&req, &auth, &crate::page::translator_for_actor(&req.actor).t("paper-title")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = base(&req);
    let state = ListState::parse(SHEETS, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let mut list = listing::empty_list(tr, "paper-sheets", tr.t("paper-sheets"), base.clone(), &state, tr.t("paper-sheets-empty"));
    list.columns = vec![
        listing::column(tr, "number", "paper-number", 12),
        listing::column(tr, "teacher", "paper-teacher", 28),
        DvColumn { optional: true, ..listing::column(tr, "group", "paper-group", 18) },
        DvColumn { optional: true, ..listing::column(tr, "dates", "paper-dates", 28) },
        listing::column(tr, "state", "paper-state", 14),
    ];
    list.rows = found
        .iter()
        .filter(|s| s.state.waiting() || s.sheet.ends_on >= week_of(today).0)
        .map(|s| {
            let number = fmt.digits(&format!("{:04}", s.sheet.number));
            let dates = format!("{} – {}", fmt.date(s.sheet.starts_on), fmt.date(s.sheet.ends_on));
            let label = state_label(tr, s.state);
            let (teacher, group) = (s.sheet.teacher.clone(), s.sheet.group_label.clone());
            Row {
                id: s.sheet.id.to_string(),
                name: number.clone(),
                href: format!("{base}/{}", s.sheet.id),
                second: format!("{teacher} · {group} · {label}"),
                cells: vec![Cell::plain(number), Cell::plain(teacher), Cell::plain(group), Cell::plain(dates), Cell::plain(label)],
                testid: format!("sheet-{}", s.sheet.number),
                ..Row::default()
            }
        })
        .collect();
    let list = listing::paged(list, &state, &fmt);
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    // From a teacher's page the print choices hold that teacher alone, on paper or not (FR-003, FR-009).
    let only = query.get("teacher").and_then(|t| t.parse::<Uuid>().ok());
    let (on, off): (Vec<_>, Vec<_>) = teachers.into_iter().partition(|t| only.map_or(t.on_paper, |id| t.staff_id == id));
    let staff: Vec<Uuid> = on.iter().map(|t| t.staff_id).collect();
    let classes = paper::classes(&req.tx, &staff, today).await.map_err(|e| auth.internal(e))?;
    let row = |t: paper::Teacher| TeacherRow { person: t.person_id, staff: t.staff_id, name: t.name, on_paper: t.on_paper };
    let page = ListPage {
        back_href: home_path(&req.actor.school.slug, req.actor.role),
        title: tr.t("paper-title"),
        actions: Vec::new(),
        week: day.to_string(),
        paper: on.into_iter().map(row).collect(),
        others: off.into_iter().map(row).collect(),
        classes,
        list,
        check_in: format!("{base}/check-in"),
        layout,
        tr,
        shell,
        base,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?))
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
        _ => base(&req),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// Makes the week's attendance sheets of the chosen paper teachers and returns them as one PDF.
async fn print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let form = Form::parse(&body);
    let day = form.text("week").parse::<NaiveDate>().map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let wanted: Vec<Uuid> = form.all("teacher").into_iter().filter_map(|v| Uuid::parse_str(v).ok()).collect();
    // No box ticked prints nothing, not everyone.
    if wanted.is_empty() {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let memorise: Vec<Uuid> = form.all("memorise").into_iter().filter_map(|v| Uuid::parse_str(v).ok()).collect();
    let exercises = if form.get("exercises").is_some() {
        paper::classes(&req.tx, &wanted, day).await.map_err(|e| auth.internal(e))?.into_iter().map(|c| c.0).collect()
    } else {
        Vec::new()
    };
    let term = if form.get("term").is_some() {
        paper::classes(&req.tx, &wanted, day).await.map_err(|e| auth.internal(e))?.into_iter().map(|c| c.0).collect()
    } else {
        Vec::new()
    };
    let forms = super::print::Forms {
        slips: form.get("slips").is_some(),
        requests: form.get("requests").is_some(),
        exercises,
        term,
        availability: form.get("availability").is_some(),
    };
    let bytes = super::print::week(&auth, req, &config, &services, day, &wanted, &memorise, forms).await?;
    Ok(pdf::file(bytes, "sheets"))
}

#[derive(Default)]
struct PileRow {
    id: Uuid,
    number: String,
    teacher: String,
    group: String,
    href: String,
}

#[derive(Template)]
#[template(path = "paper/check_in.html")]
struct CheckInPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    action: String,
    sheets_base: String,
    photo_i18n: String,
    count: String,
    said: String,
    warnings: Vec<String>,
    error: String,
    expected: Vec<PileRow>,
    returned: Vec<PileRow>,
}

async fn check_in_view(req: &Request<'_>, auth: &Auth, config: &Config, said: String, warnings: Vec<String>, error: String) -> Result<CheckInPage, Problem> {
    let today = req.actor.school.today;
    let found = standings(req, Filter { from: Some(week_of(today).0 - chrono::Days::new(56)), ..Filter::default() }, now_utc(config))
        .await
        .map_err(|e| auth.internal(e))?;
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t("paper-check-in")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = base(req);
    let row = |s: &&Standing| PileRow {
        id: s.sheet.id,
        number: fmt.digits(&format!("{:04}", s.sheet.number)),
        teacher: s.sheet.teacher.clone(),
        group: s.sheet.group_label.clone(),
        href: format!("{base}/{}", s.sheet.id),
    };
    let (returned, expected) = super::pile(&found);
    let count = i18n::Args::new()
        .str("returned", fmt.digits(&returned.len().to_string()))
        .str("expected", fmt.digits(&(returned.len() + expected.len()).to_string()));
    Ok(CheckInPage {
        title: tr.t("paper-check-in"),
        actions: Vec::new(),
        back_href: base.clone(),
        action: format!("{base}/check-in"),
        sheets_base: base.clone(),
        photo_i18n: photo_i18n_json(tr),
        count: tr.t_args("paper-check-in-count", &count),
        returned: returned.iter().map(row).collect(),
        expected: expected.iter().map(row).collect(),
        said,
        warnings,
        error,
        layout,
        tr,
        shell,
    })
}

async fn pile(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let page = check_in_view(&req, &auth, &config, String::new(), Vec::new(), String::new()).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?))
}

/// A typed number or a link read by a hand scanner checks a sheet in; `undo` takes it back.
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
    let undo = Uuid::parse_str(&form.text("undo")).ok();
    let (mut said, mut warnings, mut error) = (String::new(), Vec::new(), String::new());
    if let Some(id) = undo {
        let found = standing(&req, id, now).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        super::undo_return(&req, &found, uuid).await.map_err(|e| auth.internal(e))?;
    } else {
        match super::resolve(&req, &services.settings.check_in_secret, &form.text("sheet"), now).await.map_err(|e| auth.internal(e))? {
            None => error = tr.t("paper-error-unknown"),
            Some((found, page)) => {
                super::check_in(&req, &found, page, uuid).await.map_err(|e| auth.internal(e))?;
                let after = standing(&req, found.sheet.id, now).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
                said = format!("{} {} · {}", tr.t("paper-sheet"), fmt.digits(&format!("{:04}", after.sheet.number)), after.sheet.teacher);
                warnings = super::warnings(&after, req.actor.school.today).into_iter().map(|k| tr.t(k)).collect();
            }
        }
    }
    let page = check_in_view(&req, &auth, &config, said, warnings, error).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?))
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
