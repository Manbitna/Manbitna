//! Cover desk, options and history web pages (feature 004 US2 T074; web-routes.md "Office").
//! Served under `/s/{slug}/{role}/cover` (director, administrator, and teacher for the coordinator).
//!
//! The options of a session are a page of their own, opened by a normal link from the desk or from an
//! absence (015 FR-027), so the person lands where the choice is instead of below a long list. A
//! cancellation is a second, explicit step that names the class and the time; nothing is written
//! until it is confirmed.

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
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::{Auth, Token};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{
    allow_action, now_utc, private_no_store, school_today,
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

/// One session's cover options, a page of its own; `cover_options.html` is its body.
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
    date_label: String,
    /// What is decided now ("Covered · Name"); empty when nothing is.
    current_line: String,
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

/// The explicit second step of a cancellation: it names the class and the time, and carries the
/// first step's fields forward.
#[derive(Template)]
#[template(path = "attendance/office/cover_cancel_confirm.html")]
struct CancelConfirmPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    what: String,
    problem: Option<String>,
    decide_action: String,
    absence_id: String,
    expected_decision_id: String,
    date_input: String,
    has_current: bool,
    change_reason: String,
    note: String,
    /// 038 FR-009 to FR-012: the group request option, for request handlers only.
    presence: Option<crate::web::presence::CoverOption>,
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
    school_path(&actor.school.slug, format_args!("/{}/cover", actor.role.as_str()))
}

fn absences_root(actor: &db::context::Actor) -> String {
    if actor.role == Role::Teacher {
        school_path(&actor.school.slug, "/teacher/cover/absences")
    } else {
        school_path(&actor.school.slug, format_args!("/{}/absences", actor.role.as_str()))
    }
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
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "cover"),
        back_href: home_path(&req.actor),
        date_label: fmt.date(date),
        date_input: date.to_string(),
        desk_action: root,
        notice,
        items,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

/// Where the back arrow and a finished decision return to: the desk on the session's date, at the
/// session's own row.
fn desk_href(root: &str, s: &db::cover::SessionInfo) -> String {
    format!("{root}?date={}#desk-{}", s.session_date, s.id)
}

fn time_label(fmt: &SchoolFormat, s: &db::cover::SessionInfo) -> String {
    fmt.digits(&format!("{}-{}", s.start_time.format("%H:%M"), s.end_time.format("%H:%M")))
}

/// What is decided now, in the desk's own words ("Covered · Name"); empty when nothing is.
fn current_line(opts: &CoverOptions, tr: Translator) -> String {
    let Some(d) = &opts.current_decision else { return String::new() };
    let state = tr.t(&format!("desk-state-{}", d.kind.as_str()));
    let line = match d.substitute_name.as_deref().filter(|n| !n.trim().is_empty()) {
        Some(name) => format!("{state} · {name}"),
        None => state,
    };
    tr.t_args("cover-options-current", &Args::new().str("status", line))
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
    let title = tr.t("cover-options-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let page = OptionsPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: desk_href(&root, s),
        group_label: s.group_label.clone(),
        time_label: time_label(&fmt, s),
        date_label: fmt.date(s.session_date),
        current_line: current_line(opts, tr),
        problem,
        decide_action: format!("{root}/sessions/{}", s.id),
        absence_id: s.absence_id.map(|id| id.to_string()).unwrap_or_default(),
        expected_decision_id: opts.current_decision.as_ref().map(|d| d.id.to_string()).unwrap_or_default(),
        date_input: s.session_date.to_string(),
        has_current: opts.current_decision.is_some(),
        free: opts.free.iter().map(|c| cand_view(c, tr)).collect(),
        override_list: opts.override_list.iter().map(|c| cand_view(c, tr)).collect(),
        blocked: opts.blocked.iter().map(|c| cand_view(c, tr)).collect(),
    };
    Ok(private_no_store(render(status, &page, headers)?))
}

/// The page that asks once more before a session is cancelled. It writes nothing.
#[allow(clippy::too_many_arguments)]
async fn render_cancel_confirmation(
    req: &db::context::Request<'_>,
    auth: &Auth,
    opts: &CoverOptions,
    change_reason: &str,
    note: &str,
    problem: Option<String>,
    status: StatusCode,
    headers: &HeaderMap,
) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let root = cover_root(&req.actor);
    let s = &opts.session;
    let title = tr.t("cover-cancel-confirm-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let what = tr.t_args(
        "cover-cancel-confirm-what",
        &Args::new().str("group", &s.group_label).str("date", fmt.date(s.session_date)).str("time", time_label(&fmt, s)),
    );
    let page = CancelConfirmPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!("{root}/sessions/{}", s.id),
        what,
        problem,
        decide_action: format!("{root}/sessions/{}", s.id),
        absence_id: s.absence_id.map(|id| id.to_string()).unwrap_or_default(),
        expected_decision_id: opts.current_decision.as_ref().map(|d| d.id.to_string()).unwrap_or_default(),
        date_input: s.session_date.to_string(),
        has_current: opts.current_decision.is_some(),
        change_reason: change_reason.to_string(),
        note: note.to_string(),
        presence: crate::web::presence::cover_option(req, tr, s.id).await.map_err(|e| auth.internal(e))?,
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
    queue: Option<Extension<crate::jobs::EventsQueue>>,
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

    // A cancellation is deliberate (015 FR-027): the button that asks for it only asks. It is done by
    // the second step, which names the class and the time and carries these fields forward.
    let cancelling = kind == Some(DecisionKind::Cancelled) && absence_id.is_some();
    if cancelling && form.get("confirm_cancel") != Some("1") {
        let Some(opts) = cover::options(&req.tx, session_id).await.map_err(|e| auth.internal(e))? else {
            return Err(auth.problem(ProblemCode::NotFound));
        };
        return render_cancel_confirmation(
            &req,
            &auth,
            &opts,
            change_reason.unwrap_or_default(),
            note.unwrap_or_default(),
            None,
            StatusCode::OK,
            &headers,
        )
        .await;
    }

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

    // 038 FR-009 to FR-011: the group request, in the cancellation's own transaction; unticked, or for
    // someone who is not a request handler, nothing is sent and 004 is unchanged.
    let mut presence_sent = None;
    if res.is_ok() && cancelling && form.get("ask_guardians").is_some() && domain::presence::is_request_handler(req.actor.role) {
        let school_tr = crate::presence::school_translator(&req.actor);
        let place = form.optional("waiting_place");
        let body = format!(
            "{}\n{}",
            crate::presence::notice_body(school_tr, true, None),
            crate::presence::group_message(school_tr, place.as_deref())
        );
        let sent = db::presence::group_send(&req, session_id, place.as_deref(), &body, uuid_v7((config.now_ms)()))
            .await
            .map_err(|e| crate::api::presence::problem(&auth, e))?;
        let delay = db::presence::escalation_minutes(&req.tx).await.map_err(|e| auth.internal(e))?;
        presence_sent = sent.map(|g| (g, delay));
    }
    let school = req.actor.school_id;
    match res {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            if let Some((g, delay)) = presence_sent {
                crate::presence::after_send(queue.as_ref().map(|q| &q.0), school, g.intents, &g.requests, delay).await;
            }
            let q = if date_q.is_empty() {
                "?notice=cover-decided-toast".to_string()
            } else {
                format!("?date={date_q}&notice=cover-decided-toast")
            };
            // Back at the row that was decided, not at the top of a long list.
            Ok(private_no_store(see_other(&format!("{root}{q}#desk-{session_id}"))))
        }
        Err((status, msg)) => {
            let Some(opts) = cover::options(&req.tx, session_id).await.map_err(|e| auth.internal(e))? else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            // A refused cancellation stays on its confirmation so the missing reason can be added;
            // a conflict shows the options again, with the decision somebody else took.
            if cancelling && status == StatusCode::UNPROCESSABLE_ENTITY {
                return render_cancel_confirmation(
                    &req,
                    &auth,
                    &opts,
                    change_reason.unwrap_or_default(),
                    note.unwrap_or_default(),
                    Some(msg),
                    status,
                    &headers,
                )
                .await;
            }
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
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let items = cover::history(&req.tx, session_id).await.map_err(|e| auth.internal(e))?;
    let rows = items
        .iter()
        .map(|d| HistoryRow {
            kind_label: tr.t(&format!("desk-state-{}", d.kind.as_str())),
            substitute_name: d.substitute_name.clone().unwrap_or_default(),
            decided_by: d.decided_by_name.clone(),
            decided_at: fmt.datetime(d.decided_at),
            change_reason: d.change_reason.clone().unwrap_or_default(),
            note: d.note.clone().unwrap_or_default(),
            end_cause: d.end_cause.map(|c| tr.t(&format!("records-cover-end-{}", c.as_str()))).unwrap_or_default(),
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
