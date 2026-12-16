//! Teacher's own absence pages ("غياباتي", feature 004 US1 T052; web-routes.md "Teacher and substitute").

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::{Extension, Router};
use db::absences::{self, AbsenceRow, ListFilter, NewAbsence, Refusal};
use domain::absence::AbsenceError;
use domain::{Action, Resource};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::school_host::school_path;
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{
    absence_status_chip, allow_action, date_time_input, format_datetime_local,
    format_school_datetime, now_utc, parse_school_datetime, private_no_store, school_today,
};
use crate::web::office::attendance::absences::{AffectedRow, affected_rows};
use crate::web::students::common::{chrome, date_cfg, home_path};
use crate::web::{render, see_other};

/// Teacher absence handlers are dispatched from `office::attendance::absences` on `/s/{slug}/{role}/absences…`
/// when `{role}` is `teacher` (so `Auth` always receives `{role}` as a path parameter).
pub fn routes() -> Router<Config> {
    Router::new()
}

struct MyRow {
    starts_label: String,
    ends_label: String,
    reason: String,
    status_label: String,
    chip_class: &'static str,
    href: String,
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
    rows: Vec<MyRow>,
}

#[derive(Template)]
#[template(path = "attendance/teacher/absence_new.html")]
struct NewTeacherAbsencePage {
    date_cfg: crate::ui_forms::DateCfg,
    timezone: String,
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
}

#[derive(Template)]
#[template(path = "attendance/teacher/absence_detail.html")]
struct TeacherDetailPage {
    date_cfg: crate::ui_forms::DateCfg,
    timezone: String,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    starts_label: String,
    ends_label: String,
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

pub(crate) async fn list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(
        &req,
        Action::ReportAbsence,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("absence-my-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    let tz = &req.actor.school.timezone;
    let staff_id = absences::staff_id_for_person(&req.tx, req.actor.person_id, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let items = if let Some(sid) = staff_id {
        absences::list(
            &req.tx,
            &ListFilter {
                staff_id: Some(sid),
                limit: 100,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| auth.internal(e))?
        .0
    } else {
        Vec::new()
    };
    let rows = items
        .iter()
        .map(|a| MyRow {
            starts_label: format_school_datetime(a.starts_at, tz),
            ends_label: format_school_datetime(a.ends_at, tz),
            reason: a.reason.clone().unwrap_or_default(),
            status_label: tr.t(&format!("absence-status-{}", a.status.as_str())),
            chip_class: absence_status_chip(a.status),
            href: format!("{base}/{}", a.id),
        })
        .collect();
    let header_actions = vec![HeaderAction {
        icon: "plus".into(),
        label: tr.t("absence-new-title"),
        href: format!("{base}/new"),
    }];
    let notice = query.get("notice").map(|k| tr.t(k));
    let page = MyAbsencesPage {
        layout,
        tr,
        shell,
        title,
        header_actions,
        back_href: home_path(&req.actor),
        notice,
        rows,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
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
    if !allow_action(
        &req,
        Action::ReportAbsence,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("absence-new-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    let page = NewTeacherAbsencePage {
        date_cfg: date_cfg(&req.actor, tr),
        timezone: req.actor.school.timezone.clone(),
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: base.clone(),
        problem: None,
        action: format!("{base}/new"),
        starts_at: String::new(),
        ends_at: String::new(),
        reason: String::new(),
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
    if !allow_action(
        &req,
        Action::ReportAbsence,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tr = crate::page::translator_for_actor(&req.actor);
    let tz = req.actor.school.timezone.clone();
    let starts_s = date_time_input(&form, "starts_at");
    let ends_s = date_time_input(&form, "ends_at");
    let reason_s = form.get("reason").unwrap_or("").to_string();
    let base = school_path(&req.actor.school.slug, "/teacher/absences");

    let own_staff = absences::staff_id_for_person(&req.tx, req.actor.person_id, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let res = match (
        own_staff,
        parse_school_datetime(&starts_s, &tz),
        parse_school_datetime(&ends_s, &tz),
    ) {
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
            },
        )
        .await
        .map_err(|r| refusal_text(r, tr)),
        _ => Err(tr.t("problem-validation-failed")),
    };

    match res {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!(
                "{base}/{}?notice=absence-saved-toast",
                row.id
            ))))
        }
        Err(msg) => {
            let title = tr.t("absence-new-title");
            let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
            let page = NewTeacherAbsencePage {
                date_cfg: date_cfg(&req.actor, tr),
                timezone: tz,
                layout,
                tr,
                shell,
                title,
                no_actions: Vec::new(),
                back_href: base.clone(),
                problem: Some(msg),
                action: format!("{base}/new"),
                starts_at: starts_s,
                ends_at: ends_s,
                reason: reason_s,
            };
            Ok(private_no_store(render(
                StatusCode::UNPROCESSABLE_ENTITY,
                &page,
                &headers,
            )?))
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
    let tz = &req.actor.school.timezone;
    let page = TeacherDetailPage {
        date_cfg: date_cfg(&req.actor, tr),
        timezone: tz.clone(),
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: base.clone(),
        notice,
        problem,
        starts_label: format_school_datetime(row.starts_at, tz),
        ends_label: format_school_datetime(row.ends_at, tz),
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
    let Some(row) = absences::get(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
    else {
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
    let Some(existing) = absences::get(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
    else {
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
    if (form.get("starts_at").is_some() && starts_at.is_none())
        || (form.get("ends_at").is_some() && ends_at.is_none())
    {
        return render_teacher_detail(
            &req,
            &auth,
            &existing,
            None,
            Some(tr.t("problem-validation-failed")),
            StatusCode::UNPROCESSABLE_ENTITY,
            &headers,
        )
        .await;
    }
    let reason = form
        .get("reason")
        .map(|s| if s.trim().is_empty() { None } else { Some(s) });
    let base = school_path(&req.actor.school.slug, "/teacher/absences");
    match absences::update(&req, id, starts_at, ends_at, reason).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!(
                "{base}/{}?notice=absence-saved-toast",
                row.id
            ))))
        }
        Err(r) => {
            render_teacher_detail(
                &req,
                &auth,
                &existing,
                None,
                Some(refusal_text(r, tr)),
                StatusCode::UNPROCESSABLE_ENTITY,
                &headers,
            )
            .await
        }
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
    let Some(existing) = absences::get(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
    else {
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
            Ok(private_no_store(see_other(&format!(
                "{base}/{}?notice=absence-withdrawn-toast",
                row.id
            ))))
        }
        Err(r) => {
            render_teacher_detail(
                &req,
                &auth,
                &existing,
                None,
                Some(refusal_text(r, tr)),
                StatusCode::UNPROCESSABLE_ENTITY,
                &headers,
            )
            .await
        }
    }
}
