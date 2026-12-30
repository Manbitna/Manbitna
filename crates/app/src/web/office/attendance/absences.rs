//! Office & cover coordinator absence pages (feature 004 US1 T053; web-routes.md "Office").
//! Serves both `/s/{slug}/{role}/absences…` (director/administrator) and
//! `/s/{slug}/teacher/cover/absences…` (designated cover coordinator).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::absences::{self, AbsenceRow, AffectedSession, AmendAbsence, ListFilter, NewAbsence, Refusal};
use domain::absence::{AbsenceError, AbsenceStatus};
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action as DvAction, DataView, ListDef, ListState, Row as DvRow, RowActions, ViewTab};
use crate::queue::{self, Frame, Item, Spec};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, with_return};
use crate::render::SchoolFormat;
use crate::ui::{Cell, HeaderAction};
use crate::ui_forms::Choice;
use crate::web::attendance_ui::{
    AbsenceDays, absence_status_chip, allow_action, date_time_input, day_asked, format_datetime_local,
    now_utc, parse_school_datetime, private_no_store, school_today, whole_day,
};
use crate::web::students::common::{chrome, date_cfg};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/absences", get(list_dispatch))
        .route("/s/{slug}/{role}/absences/print", post(print_dispatch))
        .route("/s/{slug}/{role}/cover/absences/print", post(absences_print))
        .route("/s/{slug}/{role}/absences/new", get(new_form_dispatch).post(create_dispatch))
        .route("/s/{slug}/{role}/absences/{absenceId}", get(detail_dispatch).post(edit_dispatch))
        .route("/s/{slug}/{role}/absences/{absenceId}/confirm", post(confirm))
        .route("/s/{slug}/{role}/absences/{absenceId}/withdraw", post(withdraw_dispatch))
        .route("/s/{slug}/{role}/absences/{absenceId}/amend", post(amend))
        .route("/s/{slug}/{role}/absences/{absenceId}/print", post(affected_print))
        .route("/s/{slug}/{role}/cover/absences/{absenceId}/print", post(affected_print))
        // Coordinator routes under `/teacher/cover/absences…` (uses `{role}` so `Auth` resolves it).
        .route("/s/{slug}/{role}/cover/absences", get(list))
        .route("/s/{slug}/{role}/cover/absences/new", get(new_form).post(create))
        .route("/s/{slug}/{role}/cover/absences/{absenceId}", get(detail).post(edit))
        .route("/s/{slug}/{role}/cover/absences/{absenceId}/confirm", post(confirm))
        .route("/s/{slug}/{role}/cover/absences/{absenceId}/withdraw", post(withdraw))
}

fn is_teacher_role(params: &HashMap<String, String>) -> bool {
    params.get("role").map(String::as_str) == Some("teacher")
}

async fn list_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if is_teacher_role(&params) {
        crate::web::teacher::attendance::absences::list(auth, State(config), Extension(db), Query(query), headers).await
    } else {
        list(auth, State(config), Extension(db), Query(query.into_iter().collect()), headers).await
    }
}

async fn new_form_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    query: Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if is_teacher_role(&params) {
        crate::web::teacher::attendance::absences::new_form(auth, State(config), Extension(db), headers).await
    } else {
        new_form(auth, State(config), query, Extension(db), headers).await
    }
}

async fn create_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    if is_teacher_role(&params) {
        crate::web::teacher::attendance::absences::create(auth, State(config), Extension(db), headers, body).await
    } else {
        create(auth, State(config), Extension(db), headers, body).await
    }
}

async fn detail_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if is_teacher_role(&params) {
        crate::web::teacher::attendance::absences::detail(auth, Path(params), Query(query), Extension(db), headers).await
    } else {
        detail(auth, State(config), Path(params), Query(query), Extension(db), headers).await
    }
}

async fn edit_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    if is_teacher_role(&params) {
        crate::web::teacher::attendance::absences::edit(auth, Path(params), Extension(db), headers, body).await
    } else {
        edit(auth, State(config), Path(params), Extension(db), headers, body).await
    }
}

async fn withdraw_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    if is_teacher_role(&params) {
        crate::web::teacher::attendance::absences::withdraw(auth, State(config), Path(params), Extension(db), headers, body).await
    } else {
        withdraw(auth, State(config), Path(params), Extension(db), headers, body).await
    }
}

fn base_for(actor: &db::context::Actor) -> String {
    if actor.role == Role::Teacher {
        school_path(&actor.school.slug, "/teacher/cover/absences")
    } else {
        school_path(&actor.school.slug, format_args!("/{}/absences", actor.role.as_str()))
    }
}

fn cover_base_for(actor: &db::context::Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/cover", actor.role.as_str()))
}

pub struct AffectedRow {
    pub group_label: String,
    pub date_label: String,
    pub time_label: String,
    pub room_label: String,
    pub substitute_label: String,
    pub state: String,
    pub state_label: String,
    pub chip_kind: &'static str,
    pub chip_icon: &'static str,
    pub decide_href: String,
}

pub fn affected_rows(
    items: &[AffectedSession],
    tr: Translator,
    actor: &db::context::Actor,
    show_decide: bool,
) -> Vec<AffectedRow> {
    let fmt = SchoolFormat::new(&actor.school, tr);
    let cover_base = cover_base_for(actor);
    items
        .iter()
        .map(|s| {
            let state_key = format!("desk-state-{}", s.state.as_str());
            let substitute_label = s
                .decision
                .as_ref()
                .and_then(|d| d.substitute_name.clone())
                .unwrap_or_default();
            let decide_href = if show_decide && s.absence_status == AbsenceStatus::Confirmed {
                // The session's own options page, not the desk list for its date (015 FR-027).
                format!("{cover_base}/sessions/{}", s.session_id)
            } else {
                String::new()
            };
            AffectedRow {
                group_label: s.group_label.clone(),
                date_label: fmt.session_day(s.session_date),
                time_label: fmt.time_range(s.start_time, s.end_time),
                room_label: s.room_name.clone().unwrap_or_default(),
                substitute_label,
                state: s.state.as_str().to_string(),
                state_label: tr.t(&state_key),
                chip_kind: match s.state {
                    domain::absence::DeskState::Assigned => "present",
                    domain::absence::DeskState::Uncovered => "absent",
                    domain::absence::DeskState::Pending | domain::absence::DeskState::PendingConfirmation => "late",
                    domain::absence::DeskState::Cancelled => "neutral",
                },
                chip_icon: if s.state == domain::absence::DeskState::Cancelled { "x" } else { "clock" },
                decide_href,
            }
        })
        .collect()
}


#[derive(Template)]
#[template(path = "attendance/office/absence_new.html")]
struct NewPage {
    date_cfg: crate::ui_forms::DateCfg,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    action: String,
    staff: Vec<Choice>,
    typed: Typed,
    staff_error: String,
    /// A reason is needed: a session the absence affects has started (FR-011).
    late_required: bool,
    late_error: String,
    days: AbsenceDays,
}

/// What the form holds, as it was typed.
#[derive(Default)]
struct Typed {
    staff_id: String,
    starts_at: String,
    ends_at: String,
    reason: String,
    late_reason: String,
}

#[derive(Template)]
#[template(path = "attendance/office/absence_detail.html")]
struct DetailPage {
    date_cfg: crate::ui_forms::DateCfg,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    staff_name: String,
    period: String,
    starts_input: String,
    ends_input: String,
    status_label: String,
    chip_class: &'static str,
    reported_by_line: String,
    on_behalf_line: String,
    entered_after_start: bool,
    confirmed_by_line: String,
    reason: String,
    late_reason: String,
    withdrawn_reason: String,
    can_confirm: bool,
    can_edit: bool,
    can_amend: bool,
    can_withdraw: bool,
    confirm_action: String,
    edit_action: String,
    amend_action: String,
    withdraw_action: String,
    list: DataView,
}

fn refusal_text(r: Refusal, tr: Translator) -> String {
    match r {
        Refusal::Overlaps(_) => tr.t("problem-absence-overlaps"),
        Refusal::Invalid(AbsenceError::LateReasonRequired) => tr.t("problem-late-reason-required"),
        Refusal::Invalid(AbsenceError::ReasonRequired) => tr.t("problem-reason-required"),
        Refusal::StatusInvalid => tr.t("problem-absence-status-invalid"),
        _ => tr.t("problem-validation-failed"),
    }
}

const SORTS: [&str; 3] = ["order", "name", "starts"];
pub(crate) const DEF: ListDef<'static> = ListDef { views: &["reported", "confirmed", "past"], filters: &["teacher", "from", "to"], aliases: &[] };

pub(crate) fn spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "absences",
        base,
        title_key: "absence-office-title",
        views: vec![("reported", tr.t("absence-status-reported")), ("confirmed", tr.t("absence-status-confirmed")), ("past", tr.t("absence-view-past"))],
        filters: vec![("teacher", tr.t("absence-field-teacher")), ("from", tr.t("absence-field-starts")), ("to", tr.t("absence-field-ends"))],
        columns: vec![("name", tr.t("absence-field-teacher"), 0), ("status", tr.t("ui-col-status"), 16), ("starts", tr.t("absence-field-period"), 34)],
        search_label: Some(tr.t("absence-search")),
        empty: tr.t("absence-empty"),
    }
}

/// The absences of the period the filters name; one that ended or was withdrawn is in «past».
pub(crate) async fn load(req: &db::context::Request<'_>, tr: Translator, state: &ListState, now: chrono::DateTime<chrono::Utc>) -> db::Result<(Vec<Item>, Vec<AbsenceRow>)> {
    let day = |name: &str| NaiveDate::parse_from_str(state.filter(name), "%Y-%m-%d").ok();
    // shortcut: the newest 200 of the period; a school with more narrows the dates.
    let (raw, cut) = absences::list(&req.tx, &ListFilter { from: day("from"), to: day("to"), limit: 200, ..Default::default() }).await?;
    let base = base_for(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let items = raw
        .iter()
        .map(|a| {
            let view = match a.status {
                AbsenceStatus::Withdrawn => "past",
                _ if a.ends_at <= now => "past",
                AbsenceStatus::Reported => "reported",
                AbsenceStatus::Confirmed => "confirmed",
            };
            let status = tr.t(&format!("absence-status-{}", a.status.as_str()));
            let kind = match a.status {
                AbsenceStatus::Confirmed => "present",
                AbsenceStatus::Reported => "late",
                AbsenceStatus::Withdrawn => "neutral",
            };
            let period = fmt.absence_range(a.starts_at, a.ends_at);
            let href = format!("{base}/{}", a.id);
            Item {
                cut: false,
                id: a.id,
                views: vec![view],
                filters: vec![("teacher", a.staff_id.to_string(), a.staff_name.clone())],
                search: a.staff_name.clone(),
                sort: vec![("name", a.staff_name.clone()), ("starts", a.starts_at.to_rfc3339())],
                amount: 0,
                row: DvRow {
                    name: a.staff_name.clone(),
                    href: href.clone(),
                    cells: vec![Cell::plain(a.staff_name.clone()), Cell::chip(kind, status), Cell::plain(period.clone())],
                    second: period,
                    actions: RowActions {
                        button: (view == "reported").then(|| DvAction { label: tr.t("absence-action-confirm"), icon: "check".into(), post: format!("{href}/confirm"), ..DvAction::default() }),
                        items: vec![DvAction::link("calendar", tr.t("absence-action-open"), href)],
                    },
                    ..DvRow::default()
                },
            }
        })
        .collect();
    let mut items: Vec<Item> = items;
    crate::queue::mark_cut(&mut items, cut);
    Ok((items, raw))
}

async fn list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (items, _) = load(&req, tr, &state, now).await.map_err(|e| auth.internal(e))?;
    let base = base_for(&req.actor);
    let mut list = queue::data_view(tr, &fmt, &state, &spec(tr, base.clone()), &items);
    // The other half of the tab (051 FR-011).
    list.views.insert(0, ViewTab { label: tr.t("place-cover-decide"), href: super::cover::cover_root(&req.actor), ..ViewTab::default() });
    let frame = Frame {
        actions: vec![HeaderAction { icon: "plus".into(), label: tr.t("absence-record"), href: format!("{base}/new") }],
        notice: query.iter().find(|(k, _)| k == "notice").map(|(_, v)| tr.t(v)),
        ..Frame::default()
    };
    queue::respond(&req, &auth, &headers, list, "absence-office-title", frame).await
}

async fn absences_print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &config, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let (items, _) = load(&req, tr, &state, now).await.map_err(|e| auth.internal(e))?;
    queue::print(req, &auth, services, form, &state, &spec(tr, String::new()), &items).await
}

async fn new_form(
    auth: Auth,
    State(config): State<Config>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    // 044 FR-013: Spotlight names the teacher and the day; without one it is the whole of today (FR-041).
    let day = query.get("date").and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).unwrap_or(today);
    let (starts_at, ends_at) = whole_day(day);
    let typed = Typed { staff_id: query.get("staff").cloned().unwrap_or_default(), starts_at, ends_at, ..Typed::default() };
    render_new(&req, &auth, &headers, now, typed, None).await
}

/// The form; `refused` is the field a refusal is shown on (empty: the whole form) and its message.
async fn render_new(
    req: &db::context::Request<'_>,
    auth: &Auth,
    headers: &HeaderMap,
    now: chrono::DateTime<chrono::Utc>,
    typed: Typed,
    refused: Option<(&'static str, String)>,
) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let (tr, layout, shell) = chrome(req, auth, &tr.t("absence-on-behalf-title")).await?;
    let today = school_today(&req.actor, now);
    let staff = db::staff::directory::list(&req.tx, &db::staff::Query { limit: 500, ..Default::default() }, today).await.map_err(|e| auth.internal(e))?;
    let mut choices = vec![Choice::new("", tr.t("ui-empty-cell"))];
    choices.extend(crate::staff::choices(&staff, tr));
    let tz = &req.actor.school.timezone;
    let window = (Uuid::parse_str(typed.staff_id.trim()).ok(), parse_school_datetime(&typed.starts_at, tz), parse_school_datetime(&typed.ends_at, tz));
    let late_required = match window {
        (Some(staff), Some(from), Some(to)) if from < to => absences::session_started(&req.tx, staff, from, to, now).await.map_err(|e| auth.internal(e))?,
        _ => false,
    };
    let status = if refused.is_some() { StatusCode::UNPROCESSABLE_ENTITY } else { StatusCode::OK };
    let (field, message) = refused.unwrap_or_default();
    let on = |name: &str| if field == name { message.clone() } else { String::new() };
    let base = base_for(&req.actor);
    let page = NewPage {
        date_cfg: date_cfg(&req.actor, tr),
        layout,
        tr,
        shell,
        title: tr.t("absence-on-behalf-title"),
        no_actions: Vec::new(),
        back_href: auth.return_to(&req.actor.school.slug).map_or_else(|| base.clone(), |r| r.href),
        problem: (field.is_empty() && !message.is_empty()).then(|| message.clone()),
        action: format!("{base}/new"),
        staff: choices,
        typed,
        staff_error: on("staff_id"),
        late_required,
        late_error: on("late_reason"),
        days: AbsenceDays::new(today),
    };
    Ok(private_no_store(render(status, &page, headers)?))
}

async fn create(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tr = crate::page::translator_for_actor(&req.actor);
    let tz = req.actor.school.timezone.clone();
    let mut typed = Typed {
        staff_id: form.text("staff_id"),
        starts_at: date_time_input(&form, "starts_at"),
        ends_at: date_time_input(&form, "ends_at"),
        reason: form.text("reason"),
        late_reason: form.text("late_reason"),
    };
    if let Some(day) = day_asked(&form) {
        (typed.starts_at, typed.ends_at) = whole_day(day);
        return render_new(&req, &auth, &headers, now, typed, None).await;
    }
    let Ok(staff_id) = Uuid::parse_str(typed.staff_id.trim()) else {
        return render_new(&req, &auth, &headers, now, typed, Some(("staff_id", tr.t("absence-teacher-required")))).await;
    };
    let (Some(starts_at), Some(ends_at)) = (parse_school_datetime(&typed.starts_at, &tz), parse_school_datetime(&typed.ends_at, &tz)) else {
        return render_new(&req, &auth, &headers, now, typed, Some(("", tr.t("problem-validation-failed")))).await;
    };
    let reported = absences::report(
        &req,
        &NewAbsence {
            id: uuid_v7((config.now_ms)()),
            outbox_id: uuid_v7((config.now_ms)()),
            staff_id,
            starts_at,
            ends_at,
            reason: Some(typed.reason.as_str()),
            on_behalf: true,
            late_reason: Some(typed.late_reason.as_str()),
            reported_at: now,
            confirm: Some(uuid_v7((config.now_ms)())),
        },
    )
    .await;
    let base = base_for(&req.actor);
    match reported {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!("{base}/{}?notice=absence-saved-toast", row.id))))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(r) => {
            let field = if matches!(r, Refusal::Invalid(AbsenceError::LateReasonRequired)) { "late_reason" } else { "" };
            render_new(&req, &auth, &headers, now, typed, Some((field, refusal_text(r, tr)))).await
        }
    }
}

#[allow(clippy::too_many_arguments)]
const AFFECTED_SORTS: [&str; 2] = ["order", "group"];
pub(crate) const AFFECTED: ListDef<'static> = ListDef { views: &["todecide", "decided"], filters: &[], aliases: &[] };

pub(crate) fn affected_spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "affected",
        base,
        title_key: "absence-affected-title",
        views: vec![("todecide", tr.t("cover-view-to-decide")), ("decided", tr.t("cover-view-decided"))],
        filters: Vec::new(),
        columns: vec![("group", tr.t("ui-col-group"), 18), ("status", tr.t("records-decision"), 16), ("teacher", tr.t("records-substitute"), 0), ("time", tr.t("records-session"), 18)],
        search_label: None,
        empty: tr.t("absence-affected-empty"),
    }
}

/// The sessions an absence hits: the desk's rows, with the day in the time.
pub(crate) fn affected_items(req: &db::context::Request<'_>, tr: Translator, row: &AbsenceRow) -> Vec<Item> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    row.affected_sessions
        .iter()
        .map(|s| {
            let mut item = crate::web::office::attendance::cover::session_item(s, tr, &fmt, &req.actor, s.session_date, row.status == AbsenceStatus::Confirmed);
            item.filters.clear();
            // A decision comes back to this absence (FR-041).
            let options = with_return(&item.row.href, &format!("{}/{}", base_for(&req.actor), row.id));
            item.row.href = options.clone();
            if let Some(button) = &mut item.row.actions.button {
                button.href = options;
            }
            // Nothing is decided, and no cover page is offered, before the absence is confirmed.
            if row.status != AbsenceStatus::Confirmed {
                item.row.href.clear();
                item.row.actions.items.clear();
            }
            let time = fmt.time_range(s.start_time, s.end_time);
            let when = format!("{} {time}", fmt.session_day(s.session_date));
            // The day first, and nothing after the times: a phone shows one line (046, FR-041).
            let short = when.clone();
            let substitute = s.decision.as_ref().and_then(|d| d.substitute_name.clone());
            item.row.cells[2] = Cell::plain(substitute.clone().unwrap_or_else(|| tr.t("ui-empty-cell")));
            item.row.cells[3] = Cell::plain(when.clone());
            item.row.second = substitute.map(|name| format!("{short} · {name}")).unwrap_or(short);
            item
        })
        .collect()
}

async fn affected_print(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    print_affected(auth, &config, &db, &services, id, &Form::parse(&body)).await
}

pub(crate) async fn print_affected(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, id: Uuid, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(AFFECTED, form.pairs().filter(|(k, _)| *k != "cursor"));
    let items = affected_items(&req, tr, &row);
    queue::print(req, &auth, services, form, &state, &affected_spec(tr, String::new()), &items).await
}

async fn render_detail(
    req: &db::context::Request<'_>,
    auth: &Auth,
    row: &AbsenceRow,
    today: chrono::NaiveDate,
    notice: Option<String>,
    problem: Option<String>,
    status: StatusCode,
    headers: &HeaderMap,
    query: &[(String, String)],
) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut state = ListState::parse(AFFECTED, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let items = affected_items(req, tr, row);
    // Everything is decided: the person who just decided sees the result (FR-041).
    if !query.iter().any(|(k, _)| k == "view") && !items.is_empty() && items.iter().all(|i| i.views == ["decided"]) {
        state.view = "decided".into();
    }
    let mut spec = affected_spec(tr, format!("{}/{}", base_for(&req.actor), row.id));
    if !items.is_empty() {
        // Sessions are affected: this view of them alone is empty.
        spec.empty = tr.t(if state.view == "todecide" { "absence-affected-none-open" } else { "absence-affected-none-decided" });
    }
    let mut list = queue::data_view(tr, &fmt, &state, &spec, &items);
    // The first view's address names no view, which opens «decided» when nothing waits: this one says it.
    if let Some(first) = list.views.first_mut() {
        first.href.push_str(if first.href.contains('?') { "&view=todecide" } else { "?view=todecide" });
    }
    // Only the list's own reload takes the list alone: a refused confirmation answers with the page.
    if status == StatusCode::OK && headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(private_no_store(render(status, &crate::data_view::Fragment { v: list }, headers)?));
    }
    let title = tr.t("absence-detail-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let base = base_for(&req.actor);
    let tz = &req.actor.school.timezone;
    let can_amend_role = allow_action(req, Action::AmendAbsence, &Resource::School(req.actor.school_id), today).await;
    let page = DetailPage {
        date_cfg: date_cfg(&req.actor, tr),
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: base.clone(),
        notice,
        problem,
        staff_name: row.staff_name.clone(),
        period: fmt.absence_range(row.starts_at, row.ends_at),
        starts_input: format_datetime_local(row.starts_at, tz),
        ends_input: format_datetime_local(row.ends_at, tz),
        status_label: tr.t(&format!("absence-status-{}", row.status.as_str())),
        chip_class: absence_status_chip(row.status),
        reported_by_line: tr.t_args("absence-reported-by", &Args::new().str("by", &row.reported_by_name)),
        on_behalf_line: if row.on_behalf {
            tr.t_args("absence-on-behalf-note", &Args::new().str("by", &row.reported_by_name))
        } else {
            String::new()
        },
        // A whole day entered in the morning is not late: only a started session made it so (FR-011).
        entered_after_start: row.entered_after_start && (!row.on_behalf || row.late_reason.is_some()),
        confirmed_by_line: row
            .confirmed_by_name
            .as_deref()
            .map(|n| tr.t_args("absence-confirmed-by", &Args::new().str("by", n)))
            .unwrap_or_default(),
        reason: row.reason.clone().unwrap_or_default(),
        late_reason: row.late_reason.clone().unwrap_or_default(),
        withdrawn_reason: row.withdrawn_reason.clone().unwrap_or_default(),
        can_confirm: row.status.can_confirm(),
        can_edit: row.status.can_edit(),
        can_amend: row.status.can_amend() && can_amend_role,
        can_withdraw: row.status.can_withdraw(),
        confirm_action: format!("{base}/{}/confirm", row.id),
        edit_action: format!("{base}/{}", row.id),
        amend_action: format!("{base}/{}/amend", row.id),
        withdraw_action: format!("{base}/{}/withdraw", row.id),
        list,
    };
    Ok(private_no_store(render(status, &page, headers)?))
}

fn parse_id(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get("absenceId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn detail(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let notice = query.get("notice").map(|k| tr.t(k));
    let query: Vec<(String, String)> = query.into_iter().collect();
    render_detail(&req, &auth, &row, today, notice, None, StatusCode::OK, &headers, &query).await
}

async fn edit(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tz = req.actor.school.timezone.clone();
    let tr = crate::page::translator_for_actor(&req.actor);
    let starts_at = parse_school_datetime(&date_time_input(&form, "starts_at"), &tz);
    let ends_at = parse_school_datetime(&date_time_input(&form, "ends_at"), &tz);
    if (form.get("starts_at").is_some() && starts_at.is_none()) || (form.get("ends_at").is_some() && ends_at.is_none()) {
        let row = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        return render_detail(&req, &auth, &row, today, None, Some(tr.t("problem-validation-failed")), StatusCode::UNPROCESSABLE_ENTITY, &headers, &[]).await;
    }
    let reason = form.get("reason").map(|s| if s.trim().is_empty() { None } else { Some(s) });
    let base = base_for(&req.actor);
    match absences::update(&req, id, starts_at, ends_at, reason).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!("{base}/{}?notice=absence-saved-toast", row.id))))
        }
        Err(r) => {
            let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_detail(&req, &auth, &row, today, None, Some(refusal_text(r, tr)), StatusCode::UNPROCESSABLE_ENTITY, &headers, &[]).await
        }
    }
}

async fn confirm(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::ConfirmAbsence, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let base = base_for(&req.actor);
    let req_slug = req.actor.school.slug.clone();
    match absences::confirm(&req, id, uuid_v7((config.now_ms)())).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            // The whole page again (015 FR-029): the status, the actions and the affected sessions all
            // change together, so nothing is left showing the state before the confirmation.
            // Opened from a decision page, back to it with its form (004 FR-042).
            let to = auth.return_to(&req_slug).map_or_else(|| format!("{base}/{}", row.id), |r| r.href);
            Ok(private_no_store(see_other(&crate::page::with_notice(&to, "absence-confirmed-toast"))))
        }
        Err(r) => {
            let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            // A refusal is explained on the absence itself, which shows the state it is really in.
            let text = match r {
                Refusal::StatusInvalid => tr.t("problem-absence-confirm-refused"),
                other => refusal_text(other, tr),
            };
            render_detail(&req, &auth, &row, today, None, Some(text), StatusCode::CONFLICT, &headers, &[]).await
        }
    }
}

async fn withdraw(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let reason = form.get("reason").unwrap_or("");
    let tr = crate::page::translator_for_actor(&req.actor);
    let base = base_for(&req.actor);
    match absences::withdraw(&req, id, uuid_v7((config.now_ms)()), reason).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!("{base}/{}?notice=absence-withdrawn-toast", row.id))))
        }
        Err(r) => {
            let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_detail(&req, &auth, &row, today, None, Some(refusal_text(r, tr)), StatusCode::UNPROCESSABLE_ENTITY, &headers, &[]).await
        }
    }
}

async fn amend(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::AmendAbsence, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tz = req.actor.school.timezone.clone();
    let tr = crate::page::translator_for_actor(&req.actor);
    let base = base_for(&req.actor);
    let starts_at = parse_school_datetime(&date_time_input(&form, "starts_at"), &tz);
    let ends_at = parse_school_datetime(&date_time_input(&form, "ends_at"), &tz);
    let reason = form.get("reason").filter(|s| !s.trim().is_empty());
    let change_reason = form.get("change_reason").unwrap_or("");
    let res = match (starts_at, ends_at) {
        (Some(s), Some(e)) => absences::amend(
            &req,
            &AmendAbsence {
                original_id: id,
                replacement_id: uuid_v7((config.now_ms)()),
                withdrawn_outbox_id: uuid_v7((config.now_ms)()),
                confirmed_outbox_id: uuid_v7((config.now_ms)()),
                starts_at: s,
                ends_at: e,
                reason,
                change_reason,
            },
        )
        .await
        .map_err(|r| refusal_text(r, tr)),
        _ => Err(tr.t("problem-validation-failed")),
    };
    match res {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!("{base}/{}?notice=absence-amended-toast", row.id))))
        }
        Err(msg) => {
            let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_detail(&req, &auth, &row, today, None, Some(msg), StatusCode::UNPROCESSABLE_ENTITY, &headers, &[]).await
        }
    }
}

/// A teacher prints their own absences, the office the school's.
async fn print_dispatch(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(params): Path<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    if params.get("role").is_some_and(|r| r == "teacher") {
        crate::web::teacher::attendance::absences::print_mine(auth, &config, &db, &services, &form).await
    } else {
        print_list(auth, &config, &db, &services, &form).await
    }
}
