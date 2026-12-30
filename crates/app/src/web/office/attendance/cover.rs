//! Cover desk, options and history web pages (feature 004 US2 T074; web-routes.md "Office").
//! Served under `/s/{slug}/{role}/cover` (director, administrator, and teacher for the coordinator).
//!
//! The options of a session are a page of their own, opened by a normal link from the desk or from an
//! absence (015 FR-027), so the person lands where the choice is instead of below a long list. Cancelling
//! opens the direction's one confirmation (038 FR-047); a coordinator outside the direction cannot cancel.
//! A decision returns to the absence it was opened from, else to the desk's decided view (FR-041).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::cover::{self, CandidateRow, CoverOptions, DecideInput, Refusal};
use domain::absence::{AbsenceStatus, DeskState};
use domain::cover::{CoverError, DecisionKind};
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::{Auth, Token};
use crate::data_view::{Action as DvAction, DataView, ListDef, ListState, Row as DvRow, RowActions, ViewTab};
use crate::queue::{self, Frame, Item, Spec};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, with_notice, with_return};
use crate::render::SchoolFormat;
use crate::ui::{Cell, HeaderAction};
use crate::web::attendance_ui::{
    allow_action, now_utc, private_no_store, school_today,
};
use crate::web::students::common::chrome;
use crate::web::{listing, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/cover", get(desk))
        .route("/s/{slug}/{role}/cover/print", post(desk_print))
        .route("/s/{slug}/{role}/cover/sessions/{sessionId}", get(options).post(decide))
        .route("/s/{slug}/{role}/cover/sessions/{sessionId}/history", get(history))
        .route("/s/{slug}/{role}/cover/sessions/{sessionId}/history/print", post(history_print))
}

struct CandView {
    staff_id: String,
    name: String,
    has_account: bool,
    flags_label: String,
    reasons_label: String,
}

/// What a refused form is shown again with.
#[derive(Default)]
struct Typed {
    substitute: String,
    change_reason: String,
    override_reason: String,
    note: String,
    invite_email: String,
    announcements: bool,
}

impl Typed {
    fn of(form: &Form) -> Self {
        Self {
            substitute: form.text("substitute_staff_id"),
            change_reason: form.text("change_reason"),
            override_reason: form.text("override_reason"),
            note: form.text("note"),
            invite_email: form.text("invite_email"),
            announcements: form.get("allow_announcements").is_some_and(|v| !v.is_empty()),
        }
    }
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
    /// «إشعار أولياء أمور المجموعة», once a substitute is chosen; empty otherwise.
    families_href: String,
    problem: Option<String>,
    /// Confirms the absence and returns here; empty once it is confirmed (FR-042).
    confirm_action: String,
    decide_action: String,
    absence_id: String,
    expected_decision_id: String,
    date_input: String,
    /// The label of the required reason; empty when none is needed (FR-011).
    reason_label: String,
    /// The direction's confirmation (038 FR-047); empty for a coordinator outside the direction.
    cancel_href: String,
    typed: Typed,
    override_open: bool,
    others_open: bool,
    free: Vec<CandView>,
    /// Free employees who do not teach, folded away (FR-006).
    others: Vec<CandView>,
    override_list: Vec<CandView>,
    blocked: Vec<CandView>,
}

/// The day of the desk a notice about a reported absence opens (005 FR-028): nothing for any other notice, and
/// nothing for a reader who may not open the desk.
pub(crate) async fn notice_day(req: &db::context::Request<'_>, notice: Uuid, now: chrono::DateTime<chrono::Utc>) -> db::Result<Option<NaiveDate>> {
    if !matches!(req.actor.role, Role::Director | Role::Administrator | Role::Teacher) {
        return Ok(None);
    }
    let Some(day) = db::inbox::attendance::reported_absence_day(req, notice).await? else {
        return Ok(None);
    };
    let may = allow_action(req, Action::CoverDesk, &Resource::School(req.actor.school_id), school_today(&req.actor, now)).await;
    Ok(may.then_some(day))
}

pub(crate) fn cover_root(actor: &db::context::Actor) -> String {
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

const DESK_SORTS: [&str; 3] = ["order", "group", "teacher"];
pub(crate) const DESK: ListDef<'static> = ListDef { views: &["todecide", "decided"], filters: &["date", "teacher"], aliases: &[] };

pub(crate) fn desk_spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "cover",
        base,
        title_key: "cover-desk-title",
        views: vec![("todecide", tr.t("cover-view-to-decide")), ("decided", tr.t("cover-view-decided"))],
        filters: vec![("date", tr.t("ui-col-date")), ("teacher", tr.t("ui-col-teacher"))],
        columns: vec![("group", tr.t("ui-col-group"), 18), ("status", tr.t("ui-col-status"), 16), ("teacher", tr.t("ui-col-teacher"), 0), ("time", tr.t("ui-col-time"), 14)],
        search_label: Some(tr.t("cover-search")),
        empty: tr.t("cover-desk-empty"),
    }
}

/// The sessions of one day that an absence hits, as rows of the desk.
pub(crate) async fn desk_load(req: &db::context::Request<'_>, tr: Translator, state: &ListState, today: NaiveDate) -> db::Result<(Vec<Item>, Vec<db::absences::AffectedSession>)> {
    let date = NaiveDate::parse_from_str(state.filter("date"), "%Y-%m-%d").unwrap_or(today);
    let raw = cover::desk(&req.tx, date).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let items = raw.iter().map(|s| session_item(s, tr, &fmt, &req.actor, date, s.absence_status == AbsenceStatus::Confirmed)).collect();
    Ok((items, raw))
}

/// The notice composer addressed to the guardians of a covered group, for the direction (004 FR-010): a substitute is
/// announced only by hand.
fn families_href(actor: &db::context::Actor, group: Uuid) -> Option<String> {
    actor.role.is_office().then(|| format!("{}/compose?groups={group}&recipients=guardians", crate::web::inbox::base(actor)))
}

/// A session that an absence hits: undecided ones wait in «to decide».
pub(crate) fn session_item(s: &db::absences::AffectedSession, tr: Translator, fmt: &SchoolFormat, actor: &db::context::Actor, date: NaiveDate, can_decide: bool) -> Item {
    let root = cover_root(actor);
    let decided = s.decision.is_some();
    let state_label = tr.t(&format!("desk-state-{}", s.state.as_str()));
    let kind = match s.state {
        DeskState::Assigned => "present",
        DeskState::Uncovered => "absent",
        DeskState::Pending | DeskState::PendingConfirmation => "late",
        DeskState::Cancelled => "neutral",
    };
    let time = fmt.time_range(s.start_time, s.end_time);
    let teacher = match s.decision.as_ref().and_then(|d| d.substitute_name.as_deref()) {
        Some(name) => format!("{} · {name}", s.absent_staff_name),
        None => s.absent_staff_name.clone(),
    };
    let options = format!("{root}/sessions/{}", s.session_id);
    Item {
        cut: false,
        id: s.session_id,
        views: vec![if decided { "decided" } else { "todecide" }],
        filters: vec![("date", date.to_string(), fmt.session_day(date)), ("teacher", s.absent_staff_id.to_string(), s.absent_staff_name.clone())],
        search: format!("{} {teacher}", s.group_label),
        sort: vec![("group", s.group_label.clone()), ("teacher", s.absent_staff_name.clone())],
        amount: 0,
        row: DvRow {
            name: s.group_label.clone(),
            href: options.clone(),
            cells: vec![Cell::plain(s.group_label.clone()), Cell::chip(kind, state_label), Cell::plain(teacher.clone()), Cell::ltr_text(time.clone())],
            second: format!("{teacher} · {time}"),
            actions: RowActions {
                button: can_decide.then(|| DvAction::link("users", tr.t("absence-action-decide"), options.clone())),
                items: std::iter::once(DvAction::link("clock", tr.t("cover-action-history"), format!("{options}/history")))
                    .chain(families_href(actor, s.group_id).filter(|_| s.state == DeskState::Assigned).map(|href| DvAction::link("file-text", tr.t("cover-notify-families"), href)))
                    .collect(),
            },
            ..DvRow::default()
        },
    }
}

async fn desk(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = ListState::parse(DESK, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (items, _) = desk_load(&req, tr, &state, today).await.map_err(|e| auth.internal(e))?;
    let mut list = queue::data_view(tr, &fmt, &state, &desk_spec(tr, cover_root(&req.actor)), &items);
    // The absences are the other half of the tab (051 FR-011): their own list, one click away.
    list.views.push(ViewTab { label: tr.t("place-cover-absences"), href: absences_root(&req.actor), ..ViewTab::default() });
    let date = NaiveDate::parse_from_str(state.filter("date"), "%Y-%m-%d").unwrap_or(today);
    let frame = Frame {
        actions: vec![HeaderAction { icon: "plus".into(), label: tr.t("absence-record"), href: with_return(&format!("{}/new", absences_root(&req.actor)), &cover_root(&req.actor)) }],
        sub: fmt.session_day(date),
        notice: query.iter().find(|(k, _)| k == "notice").map(|(_, v)| tr.t(v)),
        ..Frame::default()
    };
    queue::respond(&req, &auth, &headers, list, "cover-desk-title", frame).await
}

async fn desk_print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_desk(auth, &config, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_desk(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(DESK, form.pairs().filter(|(k, _)| *k != "cursor"));
    let (items, _) = desk_load(&req, tr, &state, today).await.map_err(|e| auth.internal(e))?;
    queue::print(req, &auth, services, form, &state, &desk_spec(tr, String::new()), &items).await
}

/// Where the back arrow returns to without a `ret`: the desk on the session's date, at the session's own row.
fn desk_href(root: &str, s: &db::cover::SessionInfo) -> String {
    format!("{root}?date={}#desk-{}", s.session_date, s.id)
}

fn time_label(fmt: &SchoolFormat, s: &db::cover::SessionInfo) -> String {
    fmt.time_range(s.start_time, s.end_time)
}

/// The one confirmation of a cancellation, coming back to `ret` or to the desk's decided view.
fn cancel_href(req: &db::context::Request<'_>, root: &str, ret: Option<&str>, session: Uuid, date: &str) -> String {
    let desk = format!("{root}?view=decided&date={date}");
    with_return(&crate::session_cancel::cancel_href(&req.actor, session), ret.unwrap_or(&desk))
}

/// What is decided now, in the desk's own words ("Covered · Name"); empty when nothing is.
fn current_line(opts: &CoverOptions, tr: Translator) -> String {
    let Some(d) = &opts.current_decision else {
        return String::new();
    };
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
    typed: Typed,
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
    let ret = auth.return_to(&req.actor.school.slug).map(|r| r.href);
    let own = format!("{root}/sessions/{}", s.id);
    let own = ret.as_deref().map_or_else(|| own.clone(), |r| with_return(&own, r));
    let cancel_href = if req.actor.role.is_office() {
        cancel_href(req, &root, ret.as_deref(), s.id, &s.session_date.to_string())
    } else {
        String::new()
    };
    let page = OptionsPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: ret.unwrap_or_else(|| desk_href(&root, s)),
        group_label: s.group_label.clone(),
        time_label: time_label(&fmt, s),
        date_label: fmt.session_day(s.session_date),
        current_line: current_line(opts, tr),
        families_href: opts.current_decision.as_ref().filter(|d| d.kind == DecisionKind::Assigned).and_then(|_| families_href(&req.actor, s.group_id)).unwrap_or_default(),
        problem,
        confirm_action: match (s.absence_id, s.absence_status) {
            (Some(id), Some(AbsenceStatus::Reported)) => with_return(&format!("{}/{id}/confirm", absences_root(&req.actor)), &own),
            _ => String::new(),
        },
        decide_action: own,
        absence_id: s.absence_id.map(|id| id.to_string()).unwrap_or_default(),
        expected_decision_id: opts.current_decision.as_ref().map(|d| d.id.to_string()).unwrap_or_default(),
        date_input: s.session_date.to_string(),
        reason_label: match (&opts.current_decision, opts.change_reason_required()) {
            (Some(_), _) => tr.t("cover-options-change-reason"),
            (None, true) => tr.t("cover-options-late-reason"),
            _ => String::new(),
        },
        cancel_href,
        override_open: opts.override_list.iter().any(|c| c.staff_id.to_string() == typed.substitute),
        others_open: opts.free.iter().any(|c| !c.teaching && c.staff_id.to_string() == typed.substitute),
        free: opts.free.iter().filter(|c| c.teaching).map(|c| cand_view(c, tr)).collect(),
        typed,
        others: opts.free.iter().filter(|c| !c.teaching).map(|c| cand_view(c, tr)).collect(),
        override_list: opts.override_list.iter().map(|c| cand_view(c, tr)).collect(),
        blocked: opts.blocked.iter().map(|c| cand_view(c, tr)).collect(),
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
    let Some(opts) = cover::options(&req.tx, session_id, now_utc(&config)).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    render_options(&req, &auth, &opts, Typed::default(), None, StatusCode::OK, &headers).await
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

    // Cancelling is the direction's one confirmation (038 FR-047, FR-048): nothing is written here.
    let back = auth.return_to(&req.actor.school.slug).map(|r| r.href);
    if kind == Some(DecisionKind::Cancelled) {
        if !req.actor.role.is_office() {
            return Err(auth.problem(ProblemCode::SessionCancelForbidden));
        }
        return Ok(private_no_store(see_other(&cancel_href(&req, &root, back.as_deref(), session_id, &date_q))));
    }

    let res = match (absence_id, kind) {
        (Some(absence_id), Some(kind)) => {
            let tok = Token::generate();
            cover::decide_at_desk(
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
            let to = match back {
                Some(href) => with_notice(&href, "cover-decided-toast"),
                // Back at the row that was decided, in the view that holds it now.
                None => format!("{root}?view=decided&date={date_q}&notice=cover-decided-toast#desk-{session_id}"),
            };
            Ok(private_no_store(see_other(&to)))
        }
        Err((status, msg)) => {
            let Some(opts) = cover::options(&req.tx, session_id, now).await.map_err(|e| auth.internal(e))? else {
                return Err(auth.problem(ProblemCode::NotFound));
            };
            render_options(&req, &auth, &opts, Typed::of(&form), Some(msg), status, &headers).await
        }
    }
}

/// Every decision of a session, newest first.
async fn history_list(req: &db::context::Request<'_>, session_id: Uuid, state: &ListState) -> db::Result<DataView> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = format!("{}/sessions/{session_id}/history", cover_root(&req.actor));
    let mut list = listing::empty_list(tr, "cover-history", tr.t("cover-history-title"), base, state, tr.t("cover-history-empty"));
    list.columns = vec![
        listing::column(tr, "decision", "records-decision", 22),
        listing::column(tr, "when", "records-when", 18),
        listing::column(tr, "substitute", "records-substitute", 18),
        listing::column(tr, "by", "audit-col-who", 18),
        listing::column(tr, "reason", "records-reason", 0),
    ];
    list.rows = cover::history(&req.tx, session_id)
        .await?
        .iter()
        .map(|d| {
            let kind = tr.t(&format!("desk-state-{}", d.kind.as_str()));
            let when = fmt.datetime(d.decided_at);
            let end = d.end_cause.map(|c| tr.t(&format!("records-cover-end-{}", c.as_str())));
            let why = [end, d.change_reason.clone(), d.note.clone()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            DvRow {
                id: d.id.to_string(),
                name: kind.clone(),
                second: format!("{when} · {}", d.decided_by_name),
                cells: vec![
                    Cell::plain(kind),
                    Cell::plain(when),
                    Cell::plain(listing::dash(d.substitute_name.clone().unwrap_or_default())),
                    Cell::plain(d.decided_by_name.clone()),
                    Cell::plain(listing::dash(why)),
                ],
                testid: "cover-history-row".into(),
                ..DvRow::default()
            }
        })
        .collect();
    Ok(list)
}

pub(crate) async fn history(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let session_id = parse_session_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(listing::PLAIN, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = history_list(&req, session_id, &state).await.map_err(|e| auth.internal(e))?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = list.label.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    listing::page(&listing::ListPage { layout, tr, shell, title, actions: Vec::new(), back_href: cover_root(&req.actor), notice: None, list }, &headers)
}

async fn history_print(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    print_history(auth, &config, &db, &services, &params, &Form::parse(&body)).await
}

/// The document of a session's decisions, for the web and the API.
pub(crate) async fn print_history(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, params: &HashMap<String, String>, form: &Form) -> Result<Response, Problem> {
    let session_id = parse_session_id(params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(listing::PLAIN, form.pairs());
    let list = history_list(&req, session_id, &state).await.map_err(|e| auth.internal(e))?;
    listing::print_rows(req, &auth, services, list, &state, "cover-history", "cover-history-title", form).await
}
