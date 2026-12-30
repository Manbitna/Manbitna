//! Teacher's own absence pages ("غياباتي", feature 004 US1 T052; web-routes.md "Teacher and substitute").

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::{Extension, Router};
use db::absences::{self, AbsenceRow, ListFilter, NewAbsence, Refusal};
use domain::absence::{AbsenceError, AbsenceStatus};
use domain::{Action, Resource};
use i18n::Translator;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, ListDef, ListState, Row};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::attendance_ui::{
    AbsenceDays, absence_status_chip, allow_action, date_time_input, day_asked, format_datetime_local, now_utc,
    parse_school_datetime, private_no_store, school_today, whole_day,
};
use crate::web::office::attendance::absences::{AffectedRow, affected_rows};
use crate::web::students::common::{chrome, date_cfg, home_path};
use crate::web::{listing, render, see_other};

/// Teacher absence handlers are dispatched from `office::attendance::absences` on `/s/{slug}/{role}/absences…`
/// when `{role}` is `teacher` (so `Auth` always receives `{role}` as a path parameter).
pub fn routes() -> Router<Config> {
    Router::new()
}

#[derive(Template)]
#[template(path = "attendance/teacher/absences.html")]
struct MyAbsencesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    header_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    list: DataView,
}

#[derive(Template)]
#[template(path = "attendance/teacher/absence_new.html")]
struct NewTeacherAbsencePage {
    date_cfg: crate::ui_forms::DateCfg,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    action: String,
    starts_at: String,
    ends_at: String,
    reason: String,
    days: AbsenceDays,
}

#[derive(Template)]
#[template(path = "attendance/teacher/absence_detail.html")]
struct TeacherDetailPage {
    date_cfg: crate::ui_forms::DateCfg,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    period: String,
    starts_input: String,
    ends_input: String,
    status_label: String,
    chip_class: &'static str,
    reason: String,
    withdrawn_reason: String,
    can_edit: bool,
    edit_action: String,
    withdraw_action: String,
    affected: Vec<AffectedRow>,
}

fn refusal_text(r: Refusal, tr: Translator) -> String {
    match r {
        Refusal::Overlaps(_) => tr.t("problem-absence-overlaps"),
        Refusal::Invalid(AbsenceError::ReasonRequired) => tr.t("problem-reason-required"),
        Refusal::StatusInvalid => tr.t("problem-absence-status-invalid"),
        _ => tr.t("problem-validation-failed"),
    }
}

const LIST: ListDef<'static> = ListDef { views: &["upcoming", "past"], filters: &[], aliases: &[] };

/// The caller's own absences: what is still to come or running, soonest first, and what is over.
async fn absence_list(req: &db::context::Request<'_>, tr: Translator, state: &ListState, now: chrono::DateTime<chrono::Utc>) -> db::Result<DataView> {
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut items = match absences::staff_id_for_person(&req.tx, req.actor.person_id, school_today(&req.actor, now)).await? {
        Some(sid) => absences::list(&req.tx, &ListFilter { staff_id: Some(sid), limit: crate::web::directory_print::MAX_ROWS as i64 + 1, ..Default::default() }).await?.0,
        None => Vec::new(),
    };
    items.sort_by_key(|a| a.starts_at);
    let (upcoming, mut past): (Vec<_>, Vec<_>) = items.into_iter().partition(|a| a.ends_at > now);
    past.reverse();
    let mut list = listing::empty_list(tr, "my-absences", tr.t("absence-my-title"), base.clone(), state, tr.t("absence-empty"));
    list.views = listing::views(state, &base, &fmt, &[("upcoming", tr.t("absence-view-upcoming"), upcoming.len()), ("past", tr.t("absence-view-past"), past.len())]);
    list.columns = vec![
        listing::column(tr, "starts", "absence-field-period", 40),
        listing::column(tr, "status", "ui-col-status", 16),
        listing::column(tr, "reason", "absence-field-reason", 0),
    ];
    list.rows = if state.view == "past" { past } else { upcoming }
        .iter()
        .map(|a| {
            let period = fmt.absence_range(a.starts_at, a.ends_at);
            let status = tr.t(&format!("absence-status-{}", a.status.as_str()));
            let kind = match a.status {
                AbsenceStatus::Confirmed => "present",
                AbsenceStatus::Reported => "late",
                AbsenceStatus::Withdrawn => "neutral",
            };
            Row {
                id: a.id.to_string(),
                name: period.clone(),
                href: format!("{base}/{}", a.id),
                second: status.clone(),
                cells: vec![Cell::plain(period), Cell { chip_kind: kind.into(), chip_label: status, ..Cell::default() }, Cell::plain(listing::dash(a.reason.clone().unwrap_or_default()))],
                testid: "my-absence-row".into(),
                ..Row::default()
            }
        })
        .collect();
    Ok(list)
}

pub(crate) async fn list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    if !allow_action(&req, Action::ReportAbsence, &Resource::School(req.actor.school_id), school_today(&req.actor, now)).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = absence_list(&req, tr, &state, now).await.map_err(|e| auth.internal(e))?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, tr));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = tr.t("absence-my-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let header_actions = vec![HeaderAction { icon: "plus".into(), label: tr.t("absence-new-title"), href: format!("{}/new", list.action) }];
    let notice = query.get("notice").map(|k| tr.t(k));
    let page = MyAbsencesPage { layout, tr, shell, title, header_actions, back_href: home_path(&req.actor), notice, list };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

/// The document of the caller's own absences, for the web and the API.
pub(crate) async fn print_mine(auth: Auth, config: &Config, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(config);
    if req.actor.role != domain::Role::Teacher || !allow_action(&req, Action::ReportAbsence, &Resource::School(req.actor.school_id), school_today(&req.actor, now)).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(LIST, form.pairs());
    let list = absence_list(&req, crate::page::translator_for_actor(&req.actor), &state, now).await.map_err(|e| auth.internal(e))?;
    listing::print_rows(req, &auth, services, list, &state, "my-absences", "absence-my-title", form).await
}

pub(crate) async fn new_form(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::ReportAbsence, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("absence-new-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    let (starts_at, ends_at) = whole_day(today);
    let page = NewTeacherAbsencePage {
        date_cfg: date_cfg(&req.actor, tr),
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: base.clone(),
        problem: None,
        action: format!("{base}/new"),
        starts_at,
        ends_at,
        reason: String::new(),
        days: AbsenceDays::new(today),
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

pub(crate) async fn create(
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
    if !allow_action(&req, Action::ReportAbsence, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tr = crate::page::translator_for_actor(&req.actor);
    let tz = req.actor.school.timezone.clone();
    let day = day_asked(&form);
    let (starts_s, ends_s) = day.map_or_else(|| (date_time_input(&form, "starts_at"), date_time_input(&form, "ends_at")), whole_day);
    let reason_s = form.get("reason").unwrap_or("").to_string();
    let base = school_path(&req.actor.school.slug, "/teacher/absences");

    let own_staff = absences::staff_id_for_person(&req.tx, req.actor.person_id, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let res = match (own_staff, parse_school_datetime(&starts_s, &tz), parse_school_datetime(&ends_s, &tz)) {
        // A shortcut set the dates: the form again, nothing written.
        _ if day.is_some() => Err(String::new()),
        (Some(staff_id), Some(starts_at), Some(ends_at)) => absences::report(
            &req,
            &NewAbsence {
                id: uuid_v7((config.now_ms)()),
                outbox_id: uuid_v7((config.now_ms)()),
                staff_id,
                starts_at,
                ends_at,
                reason: (!reason_s.trim().is_empty()).then_some(reason_s.as_str()),
                on_behalf: false,
                late_reason: None,
                reported_at: now,
                confirm: None,
            },
        )
        .await
        .map_err(|r| refusal_text(r, tr)),
        _ => Err(tr.t("problem-validation-failed")),
    };

    match res {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!("{base}/{}?notice=absence-saved-toast", row.id))))
        }
        Err(msg) => {
            let title = tr.t("absence-new-title");
            let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
            let page = NewTeacherAbsencePage {
                date_cfg: date_cfg(&req.actor, tr),
                layout,
                tr,
                shell,
                title,
                no_actions: Vec::new(),
                back_href: base.clone(),
                problem: (!msg.is_empty()).then_some(msg),
                action: format!("{base}/new"),
                starts_at: starts_s,
                ends_at: ends_s,
                reason: reason_s,
                days: AbsenceDays::new(today),
            };
            Ok(private_no_store(render(if day.is_some() { StatusCode::OK } else { StatusCode::UNPROCESSABLE_ENTITY }, &page, &headers)?))
        }
    }
}

async fn render_teacher_detail(
    req: &db::context::Request<'_>,
    auth: &Auth,
    row: &AbsenceRow,
    notice: Option<String>,
    problem: Option<String>,
    status: StatusCode,
    headers: &HeaderMap,
) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("absence-detail-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let tz = &req.actor.school.timezone;
    let page = TeacherDetailPage {
        date_cfg: date_cfg(&req.actor, tr),
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: base.clone(),
        notice,
        problem,
        period: fmt.absence_range(row.starts_at, row.ends_at),
        starts_input: format_datetime_local(row.starts_at, tz),
        ends_input: format_datetime_local(row.ends_at, tz),
        status_label: tr.t(&format!("absence-status-{}", row.status.as_str())),
        chip_class: absence_status_chip(row.status),
        reason: row.reason.clone().unwrap_or_default(),
        withdrawn_reason: row.withdrawn_reason.clone().unwrap_or_default(),
        can_edit: row.status.can_edit(),
        edit_action: format!("{base}/{}", row.id),
        withdraw_action: format!("{base}/{}/withdraw", row.id),
        affected: affected_rows(&row.affected_sessions, tr, &req.actor, false),
    };
    Ok(private_no_store(render(status, &page, headers)?))
}

fn parse_id(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get("absenceId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

pub(crate) async fn detail(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    if row.staff_person_id != req.actor.person_id {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let notice = query.get("notice").map(|k| tr.t(k));
    render_teacher_detail(&req, &auth, &row, notice, None, StatusCode::OK, &headers).await
}

pub(crate) async fn edit(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = parse_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let Some(existing) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    if existing.staff_person_id != req.actor.person_id {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tz = req.actor.school.timezone.clone();
    let tr = crate::page::translator_for_actor(&req.actor);
    let starts_at = parse_school_datetime(&date_time_input(&form, "starts_at"), &tz);
    let ends_at = parse_school_datetime(&date_time_input(&form, "ends_at"), &tz);
    if (form.get("starts_at").is_some() && starts_at.is_none()) || (form.get("ends_at").is_some() && ends_at.is_none()) {
        return render_teacher_detail(&req, &auth, &existing, None, Some(tr.t("problem-validation-failed")), StatusCode::UNPROCESSABLE_ENTITY, &headers).await;
    }
    let reason = form.get("reason").map(|s| if s.trim().is_empty() { None } else { Some(s) });
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    match absences::update(&req, id, starts_at, ends_at, reason).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!("{base}/{}?notice=absence-saved-toast", row.id))))
        }
        Err(r) => render_teacher_detail(&req, &auth, &existing, None, Some(refusal_text(r, tr)), StatusCode::UNPROCESSABLE_ENTITY, &headers).await,
    }
}

pub(crate) async fn withdraw(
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
    let Some(existing) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    if existing.staff_person_id != req.actor.person_id || !existing.status.can_edit() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let reason = form.get("reason").unwrap_or("");
    let tr = crate::page::translator_for_actor(&req.actor);
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    match absences::withdraw(&req, id, uuid_v7((config.now_ms)()), reason).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!("{base}/{}?notice=absence-withdrawn-toast", row.id))))
        }
        Err(r) => render_teacher_detail(&req, &auth, &existing, None, Some(refusal_text(r, tr)), StatusCode::UNPROCESSABLE_ENTITY, &headers).await,
    }
}
