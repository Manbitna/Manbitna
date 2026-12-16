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
use db::absences::{
    self, AbsenceRow, AffectedSession, AmendAbsence, ListFilter, NewAbsence, Refusal,
};
use domain::absence::{AbsenceError, AbsenceStatus};
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{
    absence_status_chip, allow_action, date_time_input, format_datetime_local,
    format_school_datetime, now_utc, parse_school_datetime, private_no_store, school_today,
};
use crate::web::students::common::{chrome, date_cfg, home_path};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/absences", get(list_dispatch))
        .route(
            "/s/{slug}/{role}/absences/new",
            get(new_form_dispatch).post(create_dispatch),
        )
        .route(
            "/s/{slug}/{role}/absences/{absenceId}",
            get(detail_dispatch).post(edit_dispatch),
        )
        .route(
            "/s/{slug}/{role}/absences/{absenceId}/confirm",
            post(confirm),
        )
        .route(
            "/s/{slug}/{role}/absences/{absenceId}/withdraw",
            post(withdraw_dispatch),
        )
        .route("/s/{slug}/{role}/absences/{absenceId}/amend", post(amend))
        // Coordinator routes under `/teacher/cover/absences…` (uses `{role}` so `Auth` resolves it).
        .route("/s/{slug}/{role}/cover/absences", get(list))
        .route(
            "/s/{slug}/{role}/cover/absences/new",
            get(new_form).post(create),
        )
        .route(
            "/s/{slug}/{role}/cover/absences/{absenceId}",
            get(detail).post(edit),
        )
        .route(
            "/s/{slug}/{role}/cover/absences/{absenceId}/confirm",
            post(confirm),
        )
        .route(
            "/s/{slug}/{role}/cover/absences/{absenceId}/withdraw",
            post(withdraw),
        )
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
        crate::web::teacher::attendance::absences::list(
            auth,
            State(config),
            Extension(db),
            Query(query),
            headers,
        )
        .await
    } else {
        list(auth, State(config), Extension(db), Query(query), headers).await
    }
}

async fn new_form_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if is_teacher_role(&params) {
        crate::web::teacher::attendance::absences::new_form(
            auth,
            State(config),
            Extension(db),
            headers,
        )
        .await
    } else {
        new_form(auth, State(config), Extension(db), headers).await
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
        crate::web::teacher::attendance::absences::create(
            auth,
            State(config),
            Extension(db),
            headers,
            body,
        )
        .await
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
        crate::web::teacher::attendance::absences::detail(
            auth,
            Path(params),
            Query(query),
            Extension(db),
            headers,
        )
        .await
    } else {
        detail(
            auth,
            State(config),
            Path(params),
            Query(query),
            Extension(db),
            headers,
        )
        .await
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
        crate::web::teacher::attendance::absences::edit(
            auth,
            Path(params),
            Extension(db),
            headers,
            body,
        )
        .await
    } else {
        edit(
            auth,
            State(config),
            Path(params),
            Extension(db),
            headers,
            body,
        )
        .await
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
        crate::web::teacher::attendance::absences::withdraw(
            auth,
            State(config),
            Path(params),
            Extension(db),
            headers,
            body,
        )
        .await
    } else {
        withdraw(
            auth,
            State(config),
            Path(params),
            Extension(db),
            headers,
            body,
        )
        .await
    }
}

fn base_for(actor: &db::context::Actor) -> String {
    if actor.role == Role::Teacher {
        school_path(&actor.school.slug, "/teacher/cover/absences")
    } else {
        school_path(
            &actor.school.slug,
            format_args!("/{}/absences", actor.role.as_str()),
        )
    }
}

fn cover_base_for(actor: &db::context::Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/cover", actor.role.as_str()),
    )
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
                date_label: fmt.date(s.session_date),
                time_label: fmt.digits(&format!(
                    "{}-{}",
                    s.start_time.format("%H:%M"),
                    s.end_time.format("%H:%M")
                )),
                room_label: s.room_name.clone().unwrap_or_default(),
                substitute_label,
                state: s.state.as_str().to_string(),
                state_label: tr.t(&state_key),
                chip_kind: match s.state {
                    domain::absence::DeskState::Assigned => "present",
                    domain::absence::DeskState::Uncovered => "absent",
                    domain::absence::DeskState::Pending
                    | domain::absence::DeskState::PendingConfirmation => "late",
                    domain::absence::DeskState::Cancelled => "neutral",
                },
                chip_icon: if s.state == domain::absence::DeskState::Cancelled {
                    "x"
                } else {
                    "clock"
                },
                decide_href,
            }
        })
        .collect()
}

struct ListRow {
    staff_name: String,
    starts_label: String,
    ends_label: String,
    status_label: String,
    chip_class: &'static str,
    href: String,
}

#[derive(Template)]
#[template(path = "attendance/office/absences.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    header_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    action: String,
    from_input: String,
    to_input: String,
    back_href: String,
    notice: Option<String>,
    rows: Vec<ListRow>,
}

struct StaffOption {
    id: String,
    label: String,
    selected: bool,
}

#[derive(Template)]
#[template(path = "attendance/office/absence_new.html")]
struct NewPage {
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
    staff_options: Vec<StaffOption>,
    starts_at: String,
    ends_at: String,
    reason: String,
    late_reason: String,
}

#[derive(Template)]
#[template(path = "attendance/office/absence_detail.html")]
struct DetailPage {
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
    staff_name: String,
    starts_label: String,
    ends_label: String,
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
    affected: Vec<AffectedRow>,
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

async fn load_staff_options(
    tx: &impl db::tokio_postgres::GenericClient,
    selected: Option<&str>,
) -> db::Result<Vec<StaffOption>> {
    let rows = tx
        .query_typed(
            "SELECT st.id, coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, '') \
               FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              WHERE st.school_id = (SELECT app.current_school_id()) \
              ORDER BY 2, st.id",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            let id: Uuid = r.get(0);
            let s = id.to_string();
            StaffOption {
                selected: selected == Some(s.as_str()),
                id: s,
                label: r.get(1),
            }
        })
        .collect())
}

async fn list(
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
        Action::CoverDesk,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("absence-office-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let from = query
        .get("from")
        .and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok());
    let to = query
        .get("to")
        .and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok());
    let (items, _) = absences::list(
        &req.tx,
        &ListFilter {
            from,
            to,
            limit: 100,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let base = base_for(&req.actor);
    let tz = &req.actor.school.timezone;
    let rows = items
        .iter()
        .map(|a| ListRow {
            staff_name: a.staff_name.clone(),
            starts_label: format_school_datetime(a.starts_at, tz),
            ends_label: format_school_datetime(a.ends_at, tz),
            status_label: tr.t(&format!("absence-status-{}", a.status.as_str())),
            chip_class: absence_status_chip(a.status),
            href: format!("{base}/{}", a.id),
        })
        .collect();
    let header_actions = vec![HeaderAction {
        icon: "plus".into(),
        label: tr.t("absence-on-behalf-title"),
        href: format!("{base}/new"),
    }];
    let notice = query.get("notice").map(|k| tr.t(k));
    let page = ListPage {
        layout,
        tr,
        shell,
        title,
        header_actions,
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "absences"),
        action: base,
        from_input: from.map(|v| v.to_string()).unwrap_or_default(),
        to_input: to.map(|v| v.to_string()).unwrap_or_default(),
        back_href: home_path(&req.actor),
        notice,
        rows,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn new_form(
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
        Action::CoverDesk,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("absence-on-behalf-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let staff_options = load_staff_options(&req.tx, None)
        .await
        .map_err(|e| auth.internal(e))?;
    let base = base_for(&req.actor);
    let page = NewPage {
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
        staff_options,
        starts_at: String::new(),
        ends_at: String::new(),
        reason: String::new(),
        late_reason: String::new(),
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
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
    if !allow_action(
        &req,
        Action::CoverDesk,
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
    let staff_s = form.get("staff_id").unwrap_or("").to_string();
    let starts_s = date_time_input(&form, "starts_at");
    let ends_s = date_time_input(&form, "ends_at");
    let reason_s = form.get("reason").unwrap_or("").to_string();
    let late_s = form.get("late_reason").unwrap_or("").to_string();
    let base = base_for(&req.actor);

    let parsed = (|| -> Result<(Uuid, chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>), String> {
        let sid = Uuid::parse_str(staff_s.trim()).map_err(|_| tr.t("problem-validation-failed"))?;
        let s = parse_school_datetime(&starts_s, &tz).ok_or_else(|| tr.t("problem-validation-failed"))?;
        let e = parse_school_datetime(&ends_s, &tz).ok_or_else(|| tr.t("problem-validation-failed"))?;
        Ok((sid, s, e))
    })();

    let res = match parsed {
        Ok((staff_id, starts_at, ends_at)) => {
            let id = uuid_v7((config.now_ms)());
            absences::report(
                &req,
                &NewAbsence {
                    id,
                    outbox_id: uuid_v7((config.now_ms)()),
                    staff_id,
                    starts_at,
                    ends_at,
                    reason: (!reason_s.trim().is_empty()).then_some(reason_s.as_str()),
                    on_behalf: true,
                    late_reason: (!late_s.trim().is_empty()).then_some(late_s.as_str()),
                    reported_at: now,
                },
            )
            .await
            .map_err(|r| refusal_text(r, tr))
        }
        Err(msg) => Err(msg),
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
            let title = tr.t("absence-on-behalf-title");
            let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
            let staff_options = load_staff_options(&req.tx, Some(&staff_s))
                .await
                .map_err(|e| auth.internal(e))?;
            let page = NewPage {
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
                staff_options,
                starts_at: starts_s,
                ends_at: ends_s,
                reason: reason_s,
                late_reason: late_s,
            };
            Ok(private_no_store(render(
                StatusCode::UNPROCESSABLE_ENTITY,
                &page,
                &headers,
            )?))
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn render_detail(
    req: &db::context::Request<'_>,
    auth: &Auth,
    row: &AbsenceRow,
    today: chrono::NaiveDate,
    notice: Option<String>,
    problem: Option<String>,
    status: StatusCode,
    headers: &HeaderMap,
) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("absence-detail-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let base = base_for(&req.actor);
    let tz = &req.actor.school.timezone;
    let can_amend_role = allow_action(
        req,
        Action::AmendAbsence,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await;
    let page = DetailPage {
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
        staff_name: row.staff_name.clone(),
        starts_label: format_school_datetime(row.starts_at, tz),
        ends_label: format_school_datetime(row.ends_at, tz),
        starts_input: format_datetime_local(row.starts_at, tz),
        ends_input: format_datetime_local(row.ends_at, tz),
        status_label: tr.t(&format!("absence-status-{}", row.status.as_str())),
        chip_class: absence_status_chip(row.status),
        reported_by_line: tr.t_args(
            "absence-reported-by",
            &Args::new().str("by", &row.reported_by_name),
        ),
        on_behalf_line: if row.on_behalf {
            tr.t_args(
                "absence-on-behalf-note",
                &Args::new().str("by", &row.reported_by_name),
            )
        } else {
            String::new()
        },
        entered_after_start: row.entered_after_start,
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
        affected: affected_rows(&row.affected_sessions, tr, &req.actor, true),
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
    if !allow_action(
        &req,
        Action::CoverDesk,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(row) = absences::get(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let notice = query.get("notice").map(|k| tr.t(k));
    render_detail(
        &req,
        &auth,
        &row,
        today,
        notice,
        None,
        StatusCode::OK,
        &headers,
    )
    .await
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
    if !allow_action(
        &req,
        Action::CoverDesk,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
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
        let row = absences::get(&req.tx, id)
            .await
            .map_err(|e| auth.internal(e))?
            .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        return render_detail(
            &req,
            &auth,
            &row,
            today,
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
    let base = base_for(&req.actor);
    match absences::update(&req, id, starts_at, ends_at, reason).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!(
                "{base}/{}?notice=absence-saved-toast",
                row.id
            ))))
        }
        Err(r) => {
            let Some(row) = absences::get(&req.tx, id)
                .await
                .map_err(|e| auth.internal(e))?
            else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_detail(
                &req,
                &auth,
                &row,
                today,
                None,
                Some(refusal_text(r, tr)),
                StatusCode::UNPROCESSABLE_ENTITY,
                &headers,
            )
            .await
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
    if !allow_action(
        &req,
        Action::ConfirmAbsence,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let base = base_for(&req.actor);
    match absences::confirm(&req, id, uuid_v7((config.now_ms)())).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            // The whole page again (015 FR-029): the status, the actions and the affected sessions all
            // change together, so nothing is left showing the state before the confirmation.
            Ok(private_no_store(see_other(&format!(
                "{base}/{}?notice=absence-confirmed-toast",
                row.id
            ))))
        }
        Err(r) => {
            let Some(row) = absences::get(&req.tx, id)
                .await
                .map_err(|e| auth.internal(e))?
            else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            // A refusal is explained on the absence itself, which shows the state it is really in.
            let text = match r {
                Refusal::StatusInvalid => tr.t("problem-absence-confirm-refused"),
                other => refusal_text(other, tr),
            };
            render_detail(
                &req,
                &auth,
                &row,
                today,
                None,
                Some(text),
                StatusCode::CONFLICT,
                &headers,
            )
            .await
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
    if !allow_action(
        &req,
        Action::CoverDesk,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let reason = form.get("reason").unwrap_or("");
    let tr = crate::page::translator_for_actor(&req.actor);
    let base = base_for(&req.actor);
    match absences::withdraw(&req, id, uuid_v7((config.now_ms)()), reason).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&format!(
                "{base}/{}?notice=absence-withdrawn-toast",
                row.id
            ))))
        }
        Err(r) => {
            let Some(row) = absences::get(&req.tx, id)
                .await
                .map_err(|e| auth.internal(e))?
            else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_detail(
                &req,
                &auth,
                &row,
                today,
                None,
                Some(refusal_text(r, tr)),
                StatusCode::UNPROCESSABLE_ENTITY,
                &headers,
            )
            .await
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
    if !allow_action(
        &req,
        Action::AmendAbsence,
        &Resource::School(req.actor.school_id),
        today,
    )
    .await
    {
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
            Ok(private_no_store(see_other(&format!(
                "{base}/{}?notice=absence-amended-toast",
                row.id
            ))))
        }
        Err(msg) => {
            let Some(row) = absences::get(&req.tx, id)
                .await
                .map_err(|e| auth.internal(e))?
            else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_detail(
                &req,
                &auth,
                &row,
                today,
                None,
                Some(msg),
                StatusCode::UNPROCESSABLE_ENTITY,
                &headers,
            )
            .await
        }
    }
}
