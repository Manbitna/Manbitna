//! Cover desk, options sheet and history web pages (feature 004 US2 T074; web-routes.md "Office").
//! Served under `/s/{slug}/{role}/cover` (director, administrator, and teacher for the coordinator).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::cover::{self, CandidateRow, CoverOptions, DecideInput, Refusal};
use domain::absence::AbsenceStatus;
use domain::cover::{CoverError, DecisionKind};
use domain::{Action, Resource, Role};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::{Auth, Token};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{
    allow_action, desk_state_chip, format_school_datetime, now_utc, private_no_store, school_today,
};
use crate::web::students::common::{chrome, home_path};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/cover", get(desk))
        .route("/s/{slug}/{role}/cover/sessions/{sessionId}", get(options).post(decide))
        .route("/s/{slug}/{role}/cover/sessions/{sessionId}/history", get(history))
}

struct DeskRow {
    session_id: String,
    group_label: String,
    absent_teacher: String,
    time_label: String,
    room_label: String,
    substitute_label: String,
    state: String,
    state_label: String,
    chip_class: &'static str,
    can_decide: bool,
    options_href: String,
    history_href: String,
}

#[derive(Template)]
#[template(path = "attendance/office/cover_desk.html")]
struct DeskPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    header_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    back_href: String,
    date_label: String,
    date_input: String,
    desk_action: String,
    notice: Option<String>,
    items: Vec<DeskRow>,
}

struct CandView {
    staff_id: String,
    name: String,
    has_account: bool,
    flags_label: String,
    reasons_label: String,
}

#[derive(Template)]
#[template(path = "attendance/office/cover_options.html")]
struct OptionsFragment {
    tr: Translator,
    group_label: String,
    time_label: String,
    problem: Option<String>,
    decide_action: String,
    absence_id: String,
    expected_decision_id: String,
    date_input: String,
    has_current: bool,
    free: Vec<CandView>,
    override_list: Vec<CandView>,
    blocked: Vec<CandView>,
}

#[derive(Template)]
#[template(path = "attendance/office/cover_options_page.html")]
struct OptionsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    group_label: String,
    time_label: String,
    problem: Option<String>,
    decide_action: String,
    absence_id: String,
    expected_decision_id: String,
    date_input: String,
    has_current: bool,
    free: Vec<CandView>,
    override_list: Vec<CandView>,
    blocked: Vec<CandView>,
}

struct HistoryRow {
    kind_label: String,
    substitute_name: String,
    decided_by: String,
    decided_at: String,
    change_reason: String,
    note: String,
    end_cause: String,
}

#[derive(Template)]
#[template(path = "attendance/office/cover_history.html")]
struct HistoryPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    rows: Vec<HistoryRow>,
}

fn cover_root(actor: &db::context::Actor) -> String {
    format!("/s/{}/{}/cover", actor.school.slug, actor.role.as_str())
}

fn absences_root(actor: &db::context::Actor) -> String {
    if actor.role == Role::Teacher {
        format!("/s/{}/teacher/cover/absences", actor.school.slug)
    } else {
        format!("/s/{}/{}/absences", actor.school.slug, actor.role.as_str())
    }
}

pub(super) fn daily_tabs(actor: &db::context::Actor, tr: Translator, active: &str) -> Vec<Tab> {
    let root = format!("/s/{}/{}", actor.school.slug, actor.role.as_str());
    let destinations = if actor.role == Role::Teacher {
        vec![
            ("cover", "ops-tab-cover", format!("{root}/cover")),
            ("absences", "ops-tab-absences", absences_root(actor)),
        ]
    } else {
        vec![
            ("today", "ops-tab-today", format!("{root}/today")),
            ("sessions", "ops-tab-sessions", format!("{root}/sessions")),
            ("cover", "ops-tab-cover", format!("{root}/cover")),
            ("outstanding", "ops-tab-outstanding", format!("{root}/registers/outstanding")),
            ("absent", "ops-tab-absent", format!("{root}/attendance/absent")),
            ("absences", "ops-tab-absences", absences_root(actor)),
            ("release", "ops-tab-release", format!("{root}/registers/release")),
            ("settings", "ops-tab-settings", format!("{root}/admin/attendance-settings")),
        ]
    };
    destinations
        .into_iter()
        .map(|(id, key, href)| Tab {
            label: tr.t(key),
            href,
            selected: id == active,
            badge: String::new(),
        })
        .collect()
}

fn parse_session_id(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn cand_view(c: &CandidateRow, tr: Translator) -> CandView {
    let flags_label = c
        .override_flags
        .iter()
        .map(|f| tr.t(&format!("cover-flag-{}", f.as_str())))
        .collect::<Vec<_>>()
        .join(" · ");
    let reasons_label = c
        .blocked_reasons
        .iter()
        .map(|b| tr.t(&format!("cover-blocked-{}", b.as_str())))
        .collect::<Vec<_>>()
        .join(" · ");
    CandView {
        staff_id: c.staff_id.to_string(),
        name: c.name.clone(),
        has_account: c.has_account,
        flags_label,
        reasons_label,
    }
}

async fn desk(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let date = query
        .get("date")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or(today);
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("cover-desk-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = cover_root(&req.actor);
    let raw = cover::desk(&req.tx, date).await.map_err(|e| auth.internal(e))?;
    let items = raw
        .iter()
        .map(|s| DeskRow {
            session_id: s.session_id.to_string(),
            group_label: s.group_label.clone(),
            absent_teacher: s.absent_staff_name.clone(),
            time_label: format!("{}-{}", s.start_time.format("%H:%M"), s.end_time.format("%H:%M")),
            room_label: s.room_name.clone().unwrap_or_default(),
            substitute_label: s.decision.as_ref().and_then(|d| d.substitute_name.clone()).unwrap_or_default(),
            state: s.state.as_str().to_string(),
            state_label: tr.t(&format!("desk-state-{}", s.state.as_str())),
            chip_class: desk_state_chip(s.state),
            can_decide: s.absence_status == AbsenceStatus::Confirmed,
            options_href: format!("{root}/sessions/{}", s.session_id),
            history_href: format!("{root}/sessions/{}/history", s.session_id),
        })
        .collect();
    let header_actions = vec![HeaderAction {
        icon: "calendar".into(),
        label: tr.t("absence-office-title"),
        href: absences_root(&req.actor),
    }];
    let notice = query.get("notice").map(|k| tr.t(k));
    let page = DeskPage {
        layout,
        tr,
        shell,
        title,
        header_actions,
        tabs: daily_tabs(&req.actor, tr, "cover"),
        back_href: home_path(&req.actor),
        date_label: fmt.date(date),
        date_input: date.to_string(),
        desk_action: root,
        notice,
        items,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn render_options(
    req: &db::context::Request<'_>,
    auth: &Auth,
    opts: &CoverOptions,
    problem: Option<String>,
    status: StatusCode,
    headers: &HeaderMap,
) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let root = cover_root(&req.actor);
    let s = &opts.session;
    let decide_action = format!("{root}/sessions/{}", s.id);
    let absence_id = s.absence_id.map(|id| id.to_string()).unwrap_or_default();
    let expected_decision_id = opts.current_decision.as_ref().map(|d| d.id.to_string()).unwrap_or_default();
    let free: Vec<CandView> = opts.free.iter().map(|c| cand_view(c, tr)).collect();
    let override_list: Vec<CandView> = opts.override_list.iter().map(|c| cand_view(c, tr)).collect();
    let blocked: Vec<CandView> = opts.blocked.iter().map(|c| cand_view(c, tr)).collect();
    let time_label = format!("{}-{}", s.start_time.format("%H:%M"), s.end_time.format("%H:%M"));

    if headers.contains_key("hx-request") {
        let frag = OptionsFragment {
            tr,
            group_label: s.group_label.clone(),
            time_label,
            problem,
            decide_action,
            absence_id,
            expected_decision_id,
            date_input: s.session_date.to_string(),
            has_current: opts.current_decision.is_some(),
            free,
            override_list,
            blocked,
        };
        return Ok(private_no_store(render(status, &frag, headers)?));
    }

    let title = tr.t("cover-options-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let page = OptionsPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!("{root}?date={}", s.session_date),
        group_label: s.group_label.clone(),
        time_label,
        problem,
        decide_action,
        absence_id,
        expected_decision_id,
        date_input: s.session_date.to_string(),
        has_current: opts.current_decision.is_some(),
        free,
        override_list,
        blocked,
    };
    Ok(private_no_store(render(status, &page, headers)?))
}

async fn options(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let session_id = parse_session_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(opts) = cover::options(&req.tx, session_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    render_options(&req, &auth, &opts, None, StatusCode::OK, &headers).await
}

async fn decide(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = parse_session_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::DecideCover, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let tr = crate::page::translator_for_actor(&req.actor);
    let root = cover_root(&req.actor);
    let date_q = form.get("date").unwrap_or("").to_string();

    let absence_id = form.get("absence_id").and_then(|s| Uuid::parse_str(s.trim()).ok());
    let expected = form
        .get("expected_decision_id")
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let kind = form.get("kind").and_then(DecisionKind::parse);
    let sub_id = form
        .get("substitute_staff_id")
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| Uuid::parse_str(s.trim()).ok());
    let override_reason = form.get("override_reason").filter(|s| !s.trim().is_empty());
    let note = form.get("note").filter(|s| !s.trim().is_empty());
    let change_reason = form.get("change_reason").filter(|s| !s.trim().is_empty());
    let invite_email = form.get("invite_email").filter(|s| !s.trim().is_empty());
    let allow_announcements = form.get("allow_announcements").is_some_and(|v| !v.is_empty());

    let res = match (absence_id, kind) {
        (Some(absence_id), Some(kind)) => {
            let tok = Token::generate();
            cover::decide(
                &req,
                &DecideInput {
                    decision_id: uuid_v7((config.now_ms)()),
                    assignment_id: uuid_v7((config.now_ms)()),
                    outbox_id: uuid_v7((config.now_ms)()),
                    invitation_id: uuid_v7((config.now_ms)()),
                    membership_id: uuid_v7((config.now_ms)()),
                    grant_id: uuid_v7((config.now_ms)()),
                    token_hash: tok.hash(),
                    session_id,
                    absence_id,
                    expected_decision_id: expected,
                    kind,
                    substitute_staff_id: sub_id,
                    override_reason,
                    note,
                    change_reason,
                    invite_email,
                    allow_announcements,
                    now,
                },
            )
            .await
            .map_err(|r| match r {
                Refusal::CoverConflict(_) => (StatusCode::CONFLICT, tr.t("problem-cover-conflict")),
                Refusal::SessionHasMarks => (StatusCode::CONFLICT, tr.t("problem-session-has-marks")),
                Refusal::AbsenceStatusInvalid => (StatusCode::CONFLICT, tr.t("problem-absence-status-invalid")),
                Refusal::Invalid(CoverError::OverrideReasonRequired) => (StatusCode::UNPROCESSABLE_ENTITY, tr.t("problem-override-reason-required")),
                Refusal::Invalid(CoverError::ReasonRequired | CoverError::NoteRequired) => (StatusCode::UNPROCESSABLE_ENTITY, tr.t("problem-reason-required")),
                Refusal::Invalid(CoverError::SubstituteUnavailable) => (StatusCode::UNPROCESSABLE_ENTITY, tr.t("problem-substitute-unavailable")),
                _ => (StatusCode::UNPROCESSABLE_ENTITY, tr.t("problem-validation-failed")),
            })
        }
        _ => Err((StatusCode::UNPROCESSABLE_ENTITY, tr.t("problem-validation-failed"))),
    };

    match res {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            let q = if date_q.is_empty() {
                "?notice=cover-decided-toast".to_string()
            } else {
                format!("?date={date_q}&notice=cover-decided-toast")
            };
            Ok(private_no_store(see_other(&format!("{root}{q}"))))
        }
        Err((status, msg)) => {
            let Some(opts) = cover::options(&req.tx, session_id).await.map_err(|e| auth.internal(e))? else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_options(&req, &auth, &opts, Some(msg), status, &headers).await
        }
    }
}

async fn history(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let session_id = parse_session_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("cover-history-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let tz = &req.actor.school.timezone;
    let items = cover::history(&req.tx, session_id).await.map_err(|e| auth.internal(e))?;
    let rows = items
        .iter()
        .map(|d| HistoryRow {
            kind_label: tr.t(&format!("desk-state-{}", d.kind.as_str())),
            substitute_name: d.substitute_name.clone().unwrap_or_default(),
            decided_by: d.decided_by_name.clone(),
            decided_at: format_school_datetime(d.decided_at, tz),
            change_reason: d.change_reason.clone().unwrap_or_default(),
            note: d.note.clone().unwrap_or_default(),
            end_cause: d.end_cause.map(|c| c.as_str().to_string()).unwrap_or_default(),
        })
        .collect();
    let page = HistoryPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: cover_root(&req.actor),
        rows,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}
