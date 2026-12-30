//! Teacher register pages, no-JS form fallbacks and offline island sync/correction endpoints
//! (feature 004 US3 T098, T099, US7 T148; web-routes.md "Teacher and substitute").

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State, rejection::BytesRejection};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Duration, Utc};
use db::registers::{
    self, CorrectionBatchInput, CorrectionOpInput, MarkOpInput, MyRegisterView, Refusal, RegisterView, SubmitInput,
    SyncBatchInput,
};
use domain::attendance::{Mark, RegisterState, Scope, remaining_unmarked};
use i18n::Translator;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::api::registers::{
    correction_result_json, map_register_refusal, parse_correction_request, parse_sync_request,
    sync_result_json,
};
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::Auth;
use crate::data_view::{DataView, Filter, ListDef, ListState, Row};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, is_json_request, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::attendance_ui::{
    attendance_words, mark_label, now_utc, private_no_store, school_today,
};
use crate::web::students::common::{chrome, home_path};
use crate::web::{listing, render, see_other};

const REGISTER_SCOPE: &str = "x-mb-register-scope";
const OFFLINE_AT: &str = "x-mb-register-offline-at";
const OFFLINE_UNTIL: &str = "x-mb-register-offline-until";

pub(crate) fn register_scope(actor: &db::context::Actor) -> String {
    format!("{}:{}:{}", actor.account_id, actor.school_id, actor.membership_id)
}

fn check_queue_scope(headers: &HeaderMap, auth: &Auth, actor: &db::context::Actor) -> Result<(), Problem> {
    if headers.get(REGISTER_SCOPE).and_then(|value| value.to_str().ok())
        != Some(register_scope(actor).as_str())
    {
        let mut problem = auth.problem(ProblemCode::Forbidden);
        problem.translator = crate::page::translator_for_actor(actor);
        return Err(problem);
    }
    Ok(())
}

async fn recheck_replay(
    req: &db::context::Request<'_>,
    auth: &Auth,
    session_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), Problem> {
    // A receipt predates any change to the teacher's assignment. It is not a read grant.
    registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map(|_| ())
        .map_err(|refusal| map_register_refusal(refusal, auth))
}

fn cacheable_register(
    mut response: Response,
    scope: &str,
    checked_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
) -> Response {
    if expires_at > checked_at && let Ok(value) = HeaderValue::from_str(scope) {
        let headers = response.headers_mut();
        headers.insert(REGISTER_SCOPE, value);
        headers.insert(OFFLINE_AT, checked_at.timestamp_millis().into());
        headers.insert(OFFLINE_UNTIL, expires_at.timestamp_millis().into());
    }
    private_no_store(response)
}

/// The pupil and mark Spotlight opened the register with (044 FR-014): the row is marked and the mark
/// suggested, but nothing is saved until the person taps it.
#[derive(Default)]
pub(crate) struct Suggested {
    pub student_id: String,
    pub mark: &'static str,
    /// The announcement above the roster, empty for none.
    pub message: String,
}

/// Reads `?student=&mark=absent`; a pupil who is not on this roster is ignored.
pub(crate) fn suggested(query: &HashMap<String, String>, view: &RegisterView, tr: Translator) -> Suggested {
    let pupil = query.get("student").and_then(|s| Uuid::parse_str(s).ok()).and_then(|id| view.roster.iter().find(|e| e.student_id == id));
    let (Some(pupil), Some("absent")) = (pupil, query.get("mark").map(String::as_str)) else {
        return Suggested::default();
    };
    let name = i18n::Args::new().str("name", pupil.name.clone());
    let message = if pupil.mark.as_deref() == Some("absent") {
        tr.t_args("spotlight-register-already", &name)
    } else if view.status == RegisterState::Submitted {
        tr.t("spotlight-register-submitted")
    } else if view.can.write {
        format!("{} {}", tr.t_args("spotlight-register-suggest", &name), tr.t("spotlight-register-suggest-hint"))
    } else {
        String::new()
    };
    Suggested { student_id: pupil.student_id.to_string(), mark: "absent", message }
}

#[derive(Default)]
pub(crate) struct CorrectionFeedback {
    pub student_id: String,
    pub message: String,
    pub reason: String,
    pub replacement: String,
}

impl CorrectionFeedback {
    pub(crate) fn replacement_for(&self, student_id: &str) -> &str {
        if self.student_id == student_id { &self.replacement } else { "" }
    }
}

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/registers", get(list_mine))
        .route("/s/{slug}/{role}/registers/print", post(print_mine))
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/sync", post(sync_island))
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/mark-remaining", post(mark_remaining_nojs))
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/clear", post(clear_nojs))
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/corrections", post(corrections))
}

#[derive(Template)]
#[template(path = "attendance/teacher/my_registers.html")]
struct MyRegistersPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    list: DataView,
    /// Every register of the days ahead, kept for offline use whatever the view.
    offline: String,
}

struct PupilRow {
    student_id: String,
    name: String,
    mark: String,
    mark_label: String,
    corrected: bool,
    scanned: bool,
    /// What is said of the pupil beside the marks: in an activity (047), announced absent (059).
    flags: String,
    announced: bool,
    // 040 behaviour notes (FR-002): the row's «ملاحظة» button and this lesson's count.
    note_href: String,
    note_label: String,
    note_sent: bool,
}

#[derive(Template)]
#[template(path = "attendance/teacher/register.html")]
struct RegisterPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    back_href: String,
    session_id: String,
    sync_url: String,
    corr_url: String,
    submit_url: String,
    mark_remaining_url: String,
    clear_url: String,
    revision: i32,
    status: String,
    status_label: String,
    chip_class: &'static str,
    scope: String,
    scope_label: String,
    queue_scope: String,
    auth_session: Uuid,
    sync_text: String,
    sync_state: &'static str,
    notice: Option<String>,
    problem: Option<String>,
    correction: CorrectionFeedback,
    corrected_id: String,
    suggested: Suggested,
    undo_ids: String,
    can_write: bool,
    can_correct: bool,
    can_excuse: bool,
    roster: Vec<PupilRow>,
    /// 012 FR-028: the header band's over-title and chips, the progress card and the two sections.
    over: String,
    chips: Vec<(&'static str, String)>,
    progress: Progress,
    words: crate::ui::AttendanceWords,
    unmarked_title: String,
    marked_title: String,
    marked_hint: String,
    empty_text: String,
    group_href: String,
    /// 027: the class scanner of this register, empty unless the caller may scan it now.
    scan_href: String,
    /// The late context next to the scanner after the class ended (028 FR-027).
    scan_late: String,
    digits: String,
    /// 039 T056: an extra session she added: type, note, reason, history and «تعديل».
    extra: Option<crate::web::teacher::extra_sessions::Block>,
    /// 052 FR-002: the audio link and its label, while this teacher may use it.
    voice: Option<(String, String)>,
    /// Unsent past the correction window: the administration records it (FR-028).
    closed: bool,
    rendered_at: i64,
    conflict_names: String,
    /// 038 FR-052: «إلغاء الحصة» until the session starts, and why not after, in the header's menu.
    actions: crate::web::session_cancel::SessionActions,
}

/// The progress card of a register (data-model.md `RegisterView.progress`; FR-028).
pub(crate) struct Progress {
    pub(crate) marked: String,
    pub(crate) of_total: String,
    pub(crate) rest: String,
    pub(crate) rest_template: String,
    pub(crate) done_text: String,
    pub(crate) cells: Vec<String>,
    pub(crate) counts: Vec<crate::ui::Stat>,
    pub(crate) unmarked: usize,
    pub(crate) unmarked_text: String,
    pub(crate) marked_count: usize,
}

/// The place of a mark in the register's order: unmarked, absent, late, excused, present (FR-028).
fn mark_rank(mark: Option<&str>) -> u8 {
    match mark {
        None | Some("") => 0,
        Some("absent") => 1,
        Some("late") => 2,
        Some("excused") => 3,
        Some(_) => 4,
    }
}

/// The roster in the register's order, stable within each mark.
pub(crate) fn ordered<T>(mut rows: Vec<T>, mark: impl Fn(&T) -> Option<&str>) -> Vec<T> {
    rows.sort_by_key(|r| mark_rank(mark(r)));
    rows
}

/// The progress card: counts per state and one cell per pupil, present first then absent, late,
/// excused and unmarked (as the bar of the reference). `rest_template` keeps `{n}` for register.js.
fn progress(roster: &[PupilRow], words: &crate::ui::AttendanceWords, fmt: &SchoolFormat, tr: Translator) -> Progress {
    let marks: Vec<&str> = roster.iter().map(|p| p.mark.as_str()).collect();
    progress_of(&marks, words, fmt, tr)
}

/// The same card from the marks alone (the office register shares it).
pub(crate) fn progress_of(marks: &[&str], words: &crate::ui::AttendanceWords, fmt: &SchoolFormat, tr: Translator) -> Progress {
    let count = |k: &str| marks.iter().filter(|m| **m == k).count();
    let kinds = ["present", "absent", "late", "excused"];
    let marked: usize = kinds.iter().map(|k| count(k)).sum();
    let total = marks.len();
    let rest = total - marked;
    let n = |v: usize| fmt.digits(&v.to_string());
    let mut cells: Vec<String> = kinds.iter().flat_map(|k| std::iter::repeat_n(k.to_string(), count(k))).collect();
    cells.extend(std::iter::repeat_n(String::new(), rest));
    let word = |k: &str| match k {
        "present" => words.present.clone(),
        "absent" => words.absent.clone(),
        "late" => words.late.clone(),
        _ => words.excused.clone(),
    };
    Progress {
        marked: n(marked),
        of_total: tr.t_args("register-progress-of", &i18n::Args::new().str("total", n(total))),
        rest: if rest > 0 { tr.t_args("register-progress-rest", &i18n::Args::new().str("count", n(rest))) } else { tr.t("register-progress-done") },
        rest_template: tr.t_args("register-progress-rest", &i18n::Args::new().str("count", "{n}")),
        done_text: tr.t("register-progress-done"),
        cells,
        counts: kinds.iter().map(|k| crate::ui::Stat { kind: (*k).into(), label: word(k), value: n(count(k)) }).collect(),
        unmarked: rest,
        unmarked_text: n(rest),
        marked_count: marked,
    }
}

fn state_chip(s: RegisterState) -> &'static str {
    match s {
        RegisterState::Submitted => "att-chip--ok",
        RegisterState::InProgress => "att-chip--warn",
        RegisterState::Untouched => "",
    }
}

fn scope_label(tr: Translator, scope: Scope) -> String {
    match scope {
        Scope::Day => tr.t("register-scope-daily"),
        Scope::Session => tr.t("register-scope-session"),
    }
}

fn parse_session_id(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

const LIST: ListDef<'static> = ListDef { views: &["todo", "upcoming", "closed", "sent"], filters: &["group", "date"], aliases: &[] };

/// The teacher's own registers in their four views (FR-028), as the state narrows them.
fn register_list(req: &db::context::Request<'_>, tr: Translator, state: &ListState, items: &[registers::MyRegisterItem]) -> DataView {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let slug = &req.actor.school.slug;
    let base = school_path(slug, "/teacher/registers");
    let mut list = listing::empty_list(tr, "my-registers", tr.t("register-my-title"), base.clone(), state, tr.t("register-empty"));
    let mut groups: Vec<(String, String)> = items.iter().map(|i| (i.session.group_id.to_string(), i.session.group_label.clone())).collect();
    groups.sort_by(|a, b| a.1.cmp(&b.1));
    groups.dedup();
    let filter = |name: &str, label: &str, choices| Filter { name: name.into(), label: tr.t(label), choices, value: state.filter(name).to_string(), remove_href: state.without(&base, name), ..Filter::default() };
    list.filters = vec![filter("group", "ui-col-group", groups), Filter { date: true, ..filter("date", "ui-col-date", Vec::new()) }];
    list.filters.iter_mut().for_each(|f| f.write_day(&fmt));
    let day = chrono::NaiveDate::parse_from_str(state.filter("date"), "%Y-%m-%d").ok();
    let kept: Vec<_> = items
        .iter()
        .filter(|i| (state.filter("group").is_empty() || i.session.group_id.to_string() == state.filter("group")) && day.is_none_or(|d| i.session.session_date == d))
        .collect();
    let of = |key: &'static str, label: &str| (key, tr.t(label), kept.iter().filter(|i| i.view().as_str() == key).count());
    list.views = listing::views(
        state,
        &base,
        &fmt,
        &[of("todo", "register-view-todo"), of("upcoming", "register-view-upcoming"), of("closed", "register-view-closed"), of("sent", "register-view-sent")],
    );
    // The closed view's status is a sentence.
    let status_width = if state.view == "closed" { 40 } else { 26 };
    list.columns = vec![listing::column(tr, "group", "ui-col-group", 0), listing::column(tr, "status", "ui-col-status", status_width), listing::column(tr, "date", "ui-col-date", 20), listing::column(tr, "time", "ui-col-time", 16)];
    list.rows = kept
        .into_iter()
        .filter(|i| i.view().as_str() == state.view)
        .map(|i| {
            let (date, time) = (fmt.session_day(i.session.session_date), fmt.time_range(i.session.start_time, i.session.end_time));
            let closed = i.view() == MyRegisterView::Closed;
            let status = tr.t(if closed { "register-closed-note" } else { i.status.message_key() });
            let status = if i.cover { format!("{status} · {}", tr.t("cover-badge")) } else { status };
            Row {
                id: i.session.id.to_string(),
                name: i.session.group_label.clone(),
                href: school_path(slug, format_args!("/teacher/sessions/{}/register", i.session.id)),
                // One line on a phone: the closed sentence in short, and no time.
                second: if closed { format!("{date} · {}", tr.t("register-closed-short")) } else { format!("{date} · {time} · {status}") },
                cells: vec![Cell::plain(i.session.group_label.clone()), Cell::plain(status), Cell::plain(date), Cell::ltr_text(time)],
                testid: "my-register-row".into(),
                ..Row::default()
            }
        })
        .collect();
    list
}

async fn mine(req: &db::context::Request<'_>, auth: &Auth, now: DateTime<Utc>) -> Result<Vec<registers::MyRegisterItem>, Problem> {
    if req.actor.role != domain::Role::Teacher {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let today = school_today(&req.actor, now);
    registers::list_own(&req.tx, req.actor.person_id, today, now).await.map_err(|e| auth.internal(e))
}

async fn list_mine(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let raw = mine(&req, &auth, now).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = listing::paged(register_list(&req, tr, &state, &raw), &state, &SchoolFormat::new(&req.actor.school, tr));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = tr.t("register-my-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let slug = &req.actor.school.slug;
    // What may still be marked without a connection: today and later, and a past one still open.
    let today = school_today(&req.actor, now);
    let ahead: Vec<_> = raw.iter().filter(|i| i.session.session_date >= today || i.view() == MyRegisterView::Todo).collect();
    let offline = ahead.iter().map(|i| school_path(slug, format_args!("/teacher/sessions/{}/register", i.session.id))).collect::<Vec<_>>().join(" ");
    let page = MyRegistersPage { layout, tr, shell, title, no_actions: Vec::new(), back_href: home_path(&req.actor), list, offline };
    let response = render(StatusCode::OK, &page, &headers)?;
    // A cached index can otherwise continue to list a temporary cover after it is removed.
    Ok(if ahead.iter().any(|item| item.cover) {
        private_no_store(response)
    } else {
        cacheable_register(response, &register_scope(&req.actor), now, now + Duration::hours(72))
    })
}

async fn print_mine(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_registers(auth, &config, &db, &services, &Form::parse(&body)).await
}

/// The document of the caller's own registers, for the web and the API.
pub(crate) async fn print_registers(auth: Auth, config: &Config, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let raw = mine(&req, &auth, now_utc(config)).await?;
    let state = ListState::parse(LIST, form.pairs());
    let list = register_list(&req, crate::page::translator_for_actor(&req.actor), &state, &raw);
    listing::print_rows(req, &auth, services, list, &state, "my-registers", "register-my-title", form).await
}

#[allow(clippy::too_many_arguments)]
/// The register page of this caller's role, with the page it was opened from kept (027 FR-007).
pub(crate) fn register_path(auth: &Auth, actor: &db::context::Actor, session_id: Uuid, query: &str) -> String {
    let base = school_path(&actor.school.slug, format_args!("/{}/sessions/{session_id}/register{query}", actor.role.as_str()));
    match auth.return_to(&actor.school.slug) {
        Some(r) => crate::page::with_return(&base, &r.href),
        None => base,
    }
}

async fn render_register_page(
    req: &db::context::Request<'_>,
    auth: &Auth,
    config: &Config,
    view: &RegisterView,
    notice: Option<String>,
    problem: Option<String>,
    undo_ids: String,
    correction: Option<CorrectionFeedback>,
    corrected_id: String,
    suggested: Suggested,
    status: StatusCode,
    headers: &HeaderMap,
) -> Result<Response, Problem> {
    if req.actor.role.is_office() {
        return crate::web::office::attendance::registers::render_register_page(
            req, auth, view, notice, problem, undo_ids, correction, corrected_id, suggested, status, headers, false,
        )
        .await;
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let words = attendance_words(&tr, &view.labels);
    let slug = &req.actor.school.slug;
    let sid = view.session.id;
    let title = view.session.group_label.clone();
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let extra = crate::web::teacher::extra_sessions::block(req, sid, tr).await.map_err(|e| auth.internal(e))?;
    let session = db::session_cancel::view(req, sid).await.map_err(|e| auth.internal(e))?;
    let actions = session.map(|v| crate::web::session_cancel::actions(auth, req, tr, &v)).unwrap_or_default();
    // 040 behaviour notes (FR-002): one query for the lesson's counts.
    let notes = crate::web::behaviour::lesson_counts(req, sid).await;
    let note = |student: Uuid| -> (String, String, bool) {
        if !crate::web::behaviour::writer(&req.actor) {
            return (String::new(), String::new(), false);
        }
        let n = notes.get(&student).copied().unwrap_or(0);
        let label = if n > 0 { tr.t_args("behaviour-note-button-count", &i18n::Args::new().num("count", n)) } else { tr.t("behaviour-note-button") };
        (crate::web::behaviour::compose_href(&req.actor, &[student], Some(sid), Some(view.session.group_id), &auth.path), label, n > 0)
    };
    let voice = crate::web::voice_lessons::session_action(req, auth, config, tr, sid).await?;
    let roster: Vec<PupilRow> = view
        .roster
        .iter()
        .map(|e| {
            let (note_href, note_label, note_sent) = note(e.student_id);
            let m = e.mark.clone().unwrap_or_default();
            let ml = Mark::parse(&m)
                .map(|mk| mark_label(&tr, &view.labels, mk))
                .unwrap_or_else(|| words.unmarked.clone());
            PupilRow {
                student_id: e.student_id.to_string(),
                name: e.name.clone(),
                mark: m,
                mark_label: ml,
                corrected: e.corrected,
                scanned: e.source.as_deref().is_some_and(|source| source.starts_with("check_in_")),
                flags: crate::web::attendance_ui::roster_flags(tr, e),
                announced: e.announced,
                note_href,
                note_label,
                note_sent,
            }
        })
        .collect();
    let roster = ordered(roster, |p| Some(p.mark.as_str()));
    let progress = progress(&roster, &words, &fmt, tr);
    let mut chips = Vec::new();
    if let Some(room) = &view.session.room_name {
        chips.push(("school", room.clone()));
    }
    chips.push(("clock", fmt.time_range(view.session.start_time, view.session.end_time)));
    let (sync_state, sync_text) = match view.status {
        RegisterState::Untouched => ("idle", String::new()),
        RegisterState::InProgress => ("sent", tr.t("register-draft-received")),
        RegisterState::Submitted => ("submitted", view.submitted_at.map_or_else(
            || tr.t("register-submitted-toast"),
            |at| receipt_text(tr, &fmt, "register-final-received-at", at),
        )),
    };
    let page = RegisterPage {
        layout,
        tr,
        shell,
        title,
        back_href: school_path(slug, "/teacher/registers"),
        session_id: sid.to_string(),
        sync_url: school_path(slug, format_args!("/teacher/sessions/{sid}/register/sync")),
        corr_url: school_path(slug, format_args!("/teacher/sessions/{sid}/register/corrections")),
        submit_url: school_path(slug, format_args!("/teacher/sessions/{sid}/register")),
        mark_remaining_url: school_path(slug, format_args!("/teacher/sessions/{sid}/register/mark-remaining")),
        clear_url: school_path(slug, format_args!("/teacher/sessions/{sid}/register/clear")),
        revision: view.revision,
        status: view.status.as_str().to_string(),
        status_label: tr.t(if view.status == RegisterState::Untouched { "register-not-started" } else { view.status.message_key() }),
        chip_class: state_chip(view.status),
        scope: view.scope.as_str().to_string(),
        scope_label: scope_label(tr, view.scope),
        queue_scope: register_scope(&req.actor),
        auth_session: req.actor.session_id,
        sync_text,
        sync_state,
        notice,
        problem,
        correction: correction.unwrap_or_default(),
        corrected_id,
        suggested,
        undo_ids,
        can_write: view.can.write,
        can_correct: view.can.correct,
        can_excuse: view.can.excuse,
        roster,
        over: tr.t_args("register-over", &i18n::Args::new().str("date", fmt.session_day(view.session.session_date))),
        chips,
        progress,
        words,
        unmarked_title: tr.t("register-unmarked-title"),
        marked_title: tr.t("register-marked-title"),
        marked_hint: tr.t("register-marked-hint"),
        empty_text: tr.t("register-empty-roster"),
        group_href: school_path(slug, "/teacher/groups"),
        scan_href: if view.can_scan_cards { crate::web::office::scan::session_href(&req.actor, sid) } else { String::new() },
        scan_late: if view.can_scan_cards { crate::web::office::scan::late_note(&tr, &fmt, view.arrival_alert_until, view.server_time) } else { String::new() },
        digits: req.actor.school.digit_system.clone(),
        extra,
        voice,
        closed: view.status != RegisterState::Submitted && !view.can.write && view.server_time >= view.correction_window_ends_at,
        rendered_at: view.server_time.timestamp_millis(),
        conflict_names: conflict_template(tr),
        actions,
    };
    let response = render(status, &page, headers)?;
    Ok(if let Some(until) = view.offline_until.filter(|_| status.is_success()) {
        cacheable_register(response, &page.queue_scope, view.server_time, until)
    } else {
        private_no_store(response)
    })
}

/// `register-conflict-names` with `{names}` left for register.js.
pub(crate) fn conflict_template(tr: Translator) -> String {
    tr.t_args("register-conflict-names", &i18n::Args::new().str("names", "{names}"))
}

pub(crate) fn corrected_pupil(query: &HashMap<String, String>) -> String {
    query.get("corrected")
        .and_then(|id| Uuid::parse_str(id).ok())
        .map_or_else(String::new, |id| id.to_string())
}

pub(crate) async fn show(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let session_id = parse_session_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let tr = crate::page::translator_for_actor(&req.actor);
    let view = match registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now).await {
        Ok(view) => view,
        // 038 FR-052: a session to come or cancelled still has its page, for whoever teaches it.
        Err(r @ (registers::Refusal::SessionCancelled | registers::Refusal::SessionInFuture)) => {
            let session = db::session_cancel::view(&req, session_id).await.map_err(|e| auth.internal(e))?;
            if !session.is_some_and(|s| s.teaches) {
                return Err(map_register_refusal(r, &auth));
            }
            let cancelled = matches!(r, registers::Refusal::SessionCancelled);
            let notice = crate::web::session_cancel::notice(tr, &query).or_else(|| query.get("notice").map(|k| ("success", tr.t(k))));
            return crate::web::office::attendance::registers::render_unavailable(&req, &auth, session_id, cancelled, now, notice).await;
        }
        Err(r) => return Err(map_register_refusal(r, &auth)),
    };
    let notice = query.get("notice").map(|k| tr.t(k));
    let undo_ids = query.get("undo").cloned().unwrap_or_default();
    let suggested = suggested(&query, &view, tr);
    render_register_page(&req, &auth, &config, &view, notice, None, undo_ids, None, corrected_pupil(&query), suggested, StatusCode::OK, &headers).await
}

/// The mark the form showed for a pupil when it was rendered (FR-026).
fn shown_mark(form: &Form, student: Uuid) -> Option<Mark> {
    form.get(&format!("was_{student}")).and_then(Mark::parse)
}

/// The register again with the school's marks, naming the pupils whose change was refused (FR-026). What
/// was accepted is kept; nothing was submitted.
#[allow(clippy::too_many_arguments)]
async fn conflict_page(
    req: db::context::Request<'_>,
    auth: &Auth,
    config: &Config,
    session_id: Uuid,
    conflicts: &[registers::SyncConflict],
    undo_ids: String,
    now: DateTime<Utc>,
    headers: &HeaderMap,
) -> Result<Response, Problem> {
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, auth))?;
    let names: Vec<&str> = view.roster.iter().filter(|e| conflicts.iter().any(|c| c.student_id == e.student_id)).map(|e| e.name.as_str()).collect();
    let tr = crate::page::translator_for_actor(&req.actor);
    let message = tr.t_args("register-conflict-names", &i18n::Args::new().str("names", names.join("، ")));
    let page = render_register_page(&req, auth, config, &view, None, Some(message), undo_ids, None, String::new(), Suggested::default(), StatusCode::CONFLICT, headers).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(page)
}

pub(crate) async fn submit_nojs(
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
    let form = Form::parse(&body);
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;

    let mut ops = Vec::new();
    let mut student_ids = Vec::with_capacity(view.roster.len());
    for entry in &view.roster {
        student_ids.push(entry.student_id);
        let key = format!("mark_{}", entry.student_id);
        if let Some(val) = form.get(&key)
            && let Some(mk) = Mark::parse(val)
        {
            ops.push(MarkOpInput {
                op_id: uuid_v7((config.now_ms)()),
                student_id: entry.student_id,
                mark: Some(mk),
                from_mark: shown_mark(&form, entry.student_id),
                marked_at: now,
            });
        }
    }
    let do_submit = form.get("submit").is_some_and(|v| !v.is_empty());
    // 027 FR-012: "review and send" saves the marks as a draft and opens the review; only "confirm" submits.
    let to_review = form.get("review").is_some_and(|v| !v.is_empty());
    let batch = SyncBatchInput {
        session_id,
        batch_id: uuid_v7((config.now_ms)()),
        new_register_id: uuid_v7((config.now_ms)()),
        ops,
        submit: do_submit.then(|| SubmitInput {
            submitted_at: now,
            student_ids,
            late_reason: form.get("late_reason").map(str::to_string),
        }),
        now,
            sheet: None,
        };

    match registers::sync_batch(&req, &batch).await {
        Ok(done) if !done.conflicts.is_empty() => conflict_page(req, &auth, &config, session_id, &done.conflicts, String::new(), now, &headers).await,
        Ok(_) => {
            let tail = if to_review { "?review=1" } else { "?notice=register-submitted-toast" };
            let to = register_path(&auth, &req.actor, session_id, tail);
            req.commit().await.map_err(|e| auth.internal(e))?;
            let event = if do_submit {
                crate::obs::BizEvent::RegisterSubmitted
            } else {
                crate::obs::BizEvent::RegisterSynced
            };
            crate::obs::biz(event, Some(crate::obs::BizMode::Online), 1);
            Ok(private_no_store(see_other(&to)))
        }
        Err(Refusal::RosterIncomplete { missing, roster }) => {
            let tr = crate::page::translator_for_actor(&req.actor);
            let names: Vec<String> = roster
                .iter()
                .filter(|r| missing.contains(&r.student_id))
                .map(|r| r.name.clone())
                .collect();
            let msg = format!("{} ({})", tr.t("problem-roster-incomplete"), names.join("، "));
            let mut updated_view = view;
            updated_view.roster = roster;
            render_register_page(&req, &auth, &config, &updated_view, None, Some(msg), String::new(), None, String::new(), Suggested::default(), StatusCode::UNPROCESSABLE_ENTITY, &headers).await
        }
        Err(r) => Err(map_register_refusal(r, &auth)),
    }
}

async fn mark_remaining_nojs(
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
    let form = Form::parse(&body);
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;

    let mut current: BTreeMap<Uuid, Option<Mark>> = BTreeMap::new();
    let mut ops = Vec::new();
    let roster_ids: Vec<Uuid> = view.roster.iter().filter(|e| !e.announced).map(|e| e.student_id).collect();
    for entry in &view.roster {
        let key = format!("mark_{}", entry.student_id);
        let mk = form
            .get(&key)
            .and_then(Mark::parse)
            .or_else(|| entry.mark.as_deref().and_then(Mark::parse));
        current.insert(entry.student_id, mk);
        if let Some(m) = form.get(&key).and_then(Mark::parse) {
            ops.push(MarkOpInput {
                op_id: uuid_v7((config.now_ms)()),
                student_id: entry.student_id,
                mark: Some(m),
                from_mark: shown_mark(&form, entry.student_id),
                marked_at: now,
            });
        }
    }
    let to_mark = remaining_unmarked(&roster_ids, &current);
    for sid in &to_mark {
        ops.push(MarkOpInput {
            op_id: uuid_v7((config.now_ms)()),
            student_id: *sid,
            mark: Some(Mark::Present),
            from_mark: None,
            marked_at: now,
        });
    }
    let undo = |kept: &[registers::SyncConflict]| to_mark.iter().filter(|id| kept.iter().all(|c| c.student_id != **id)).map(Uuid::to_string).collect::<Vec<_>>().join(",");
    let to = register_path(&auth, &req.actor, session_id, &format!("?undo={}", undo(&[])));
    if !ops.is_empty() {
        let batch = SyncBatchInput {
            session_id,
            batch_id: uuid_v7((config.now_ms)()),
            new_register_id: uuid_v7((config.now_ms)()),
            ops,
            submit: None,
            now,
            sheet: None,
        };
        let done = registers::sync_batch(&req, &batch)
            .await
            .map_err(|r| map_register_refusal(r, &auth))?;
        if !done.conflicts.is_empty() {
            return conflict_page(req, &auth, &config, session_id, &done.conflicts, undo(&done.conflicts), now, &headers).await;
        }
        req.commit().await.map_err(|e| auth.internal(e))?;
    }
    Ok(private_no_store(see_other(&to)))
}

async fn clear_nojs(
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
    let form = Form::parse(&body);
    let ops: Vec<MarkOpInput> = form
        .get("student_ids")
        .unwrap_or("")
        .split(',')
        .filter_map(|s| Uuid::parse_str(s.trim()).ok())
        .map(|sid| MarkOpInput {
            op_id: uuid_v7((config.now_ms)()),
            student_id: sid,
            mark: None,
            // Undo clears only what "mark the rest" set, never a mark changed since.
            from_mark: Some(Mark::Present),
            marked_at: now,
        })
        .collect();
    let to = register_path(&auth, &req.actor, session_id, "");
    if !ops.is_empty() {
        let batch = SyncBatchInput {
            session_id,
            batch_id: uuid_v7((config.now_ms)()),
            new_register_id: uuid_v7((config.now_ms)()),
            ops,
            submit: None,
            now,
            sheet: None,
        };
        let done = registers::sync_batch(&req, &batch)
            .await
            .map_err(|r| map_register_refusal(r, &auth))?;
        if !done.conflicts.is_empty() {
            return conflict_page(req, &auth, &config, session_id, &done.conflicts, String::new(), now, &headers).await;
        }
        req.commit().await.map_err(|e| auth.internal(e))?;
    }
    Ok(private_no_store(see_other(&to)))
}

/// The island uses the API batch format and adds the school-formatted receipt text.
async fn sync_island(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, Problem> {
    let session_id = parse_session_id(&params, &auth)?;
    let body = body.map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    check_queue_scope(&headers, &auth, &req.actor)?;
    let input = object(&headers, &body)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let now = now_utc(&config);
    let batch = parse_sync_request(session_id, &input, &config, now, &auth)?;
    let res = registers::sync_batch(&req, &batch)
        .await
        .map_err(|r| {
            let mut problem = map_register_refusal(r, &auth);
            problem.translator = tr;
            problem
        })?;
    if res.replayed {
        recheck_replay(&req, &auth, session_id, now).await?;
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    let event = if res.register.status == "submitted" {
        crate::obs::BizEvent::RegisterSubmitted
    } else {
        crate::obs::BizEvent::RegisterSynced
    };
    crate::obs::biz(event, None, 1);
    let mut result = sync_result_json(&res);
    let key = if res.register.status == "submitted" { "register-final-received-at" } else { "register-draft-received-at" };
    result["receipt_text"] = receipt_text(tr, &fmt, key, res.received_at).into();
    Ok(reply(StatusCode::OK, &result))
}

fn receipt_text(tr: Translator, fmt: &SchoolFormat, key: &str, at: DateTime<Utc>) -> String {
    tr.t_args(key, &i18n::Args::new().str("time", fmt.time(at)))
}

/// The refusal text of a correction. The excuse one names the school's own marks (FR-029).
async fn correction_rejection_title(req: &db::context::Request<'_>, auth: &Auth, tr: Translator, reason: &str) -> Result<String, Problem> {
    if reason == "excuse_not_permitted" {
        let labels = db::attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?.settings.mark_labels;
        let word = |m| mark_label(&tr, &labels, m);
        return Ok(tr.t_args("register-excuse-refused", &i18n::Args::new().str("absent", word(Mark::Absent)).str("excused", word(Mark::Excused))));
    }
    Ok(tr.t(match reason {
        "mark_changed" => "problem-mark-changed",
        "correction_window_closed" => "problem-correction-window-closed",
        "forbidden" => "problem-forbidden",
        _ => "problem-validation-failed",
    }))
}

/// Corrections for teacher and office HTML forms and the JSON island.
async fn corrections(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, Problem> {
    let session_id = parse_session_id(&params, &auth)?;
    let body = body.map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let tr = crate::page::translator_for_actor(&req.actor);

    if is_json_request(&headers) {
        check_queue_scope(&headers, &auth, &req.actor)?;
        let input = object(&headers, &body)?;
        let batch = parse_correction_request(session_id, &input, now, &auth)?;
        if batch.corrections.iter().any(|op| op.from_mark == Some(op.to_mark)) {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.translator = tr;
            p.errors.insert("to_mark".into(), tr.t("register-correct-unchanged"));
            return Err(p);
        }
        let res = registers::correct_batch(&req, &batch)
            .await
            .map_err(|r| {
                let mut problem = map_register_refusal(r, &auth);
                problem.translator = tr;
                problem
            })?;
        if res.replayed {
            recheck_replay(&req, &auth, session_id, now).await?;
        }
        let mut result = correction_result_json(&res);
        for (i, rejected) in res.rejected.iter().enumerate() {
            result["rejected"][i]["title"] = correction_rejection_title(&req, &auth, tr, &rejected.reason).await?.into();
        }
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(reply(StatusCode::OK, &result));
    }

    let form = Form::parse(&body);
    let student_id = form
        .get("student_id")
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let from = form.get("from_mark").unwrap_or("");
    let from_mark = Mark::parse(from);
    let to_mark = form.get("to_mark").and_then(Mark::parse);
    let reason = form.get("reason").unwrap_or("").trim();
    let mut replacement = to_mark.map(|mark| mark.as_str()).unwrap_or_default();
    let mut status = StatusCode::UNPROCESSABLE_ENTITY;
    let message = if let Some(to_mark) = to_mark.filter(|mark| Some(*mark) != from_mark)
        && (from.is_empty() || from_mark.is_some())
        && (3..=280).contains(&reason.chars().count())
    {
        let batch = CorrectionBatchInput {
            session_id,
            batch_id: uuid_v7((config.now_ms)()),
            corrections: vec![CorrectionOpInput {
                op_id: uuid_v7((config.now_ms)()),
                student_id,
                from_mark,
                to_mark,
                reason: reason.into(),
                marked_at: now,
            }],
            now,
        };
        match registers::correct_batch(&req, &batch).await {
            Ok(result) if !result.applied.is_empty() => {
                let slug = &req.actor.school.slug;
                let role = req.actor.role.as_str();
                let row = if req.actor.role.is_office() { "pupil" } else { "teacher-pupil" };
                let location = school_path(slug, format_args!("/{role}/sessions/{session_id}/register?corrected={student_id}#{row}-{student_id}"));
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(private_no_store(see_other(&location)));
            }
            Ok(result) => {
                let code = result.rejected.first().map_or("", |op| op.reason.as_str());
                if code == "mark_changed" {
                    status = StatusCode::CONFLICT;
                    replacement = "";
                }
                correction_rejection_title(&req, &auth, tr, code).await?
            }
            Err(refusal) => {
                let p = map_register_refusal(refusal, &auth);
                if p.code == ProblemCode::Internal {
                    return Err(p);
                }
                status = p.code.status();
                tr.t(p.code.title_key())
            }
        }
    } else if to_mark.is_none() {
        tr.t("register-correct-choose")
    } else if from_mark == to_mark {
        replacement = "";
        tr.t("register-correct-unchanged")
    } else if !(3..=280).contains(&reason.chars().count()) {
        tr.t("problem-reason-required")
    } else {
        tr.t("problem-validation-failed")
    };
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    if !view.roster.iter().any(|pupil| pupil.student_id == student_id) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let correction = CorrectionFeedback {
        student_id: student_id.to_string(),
        message,
        reason: reason.chars().take(280).collect(),
        replacement: replacement.into(),
    };
    render_register_page(&req, &auth, &config, &view, None, None, String::new(), Some(correction), String::new(), Suggested::default(), status, &headers).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roster_lists_unmarked_then_absent_late_excused_and_present() {
        // 012 FR-028 (T030): unmarked first, then absences and lates before presents, stable inside.
        let marks = ["present", "", "late", "absent", "", "excused", "present", "absent"];
        let rows: Vec<(usize, &str)> = marks.iter().copied().enumerate().collect();
        let got: Vec<(usize, &str)> = ordered(rows, |r| Some(r.1));
        let order: Vec<&str> = got.iter().map(|r| r.1).collect();
        assert_eq!(order, ["", "", "absent", "absent", "late", "excused", "present", "present"]);
        assert_eq!(got[0].0, 1, "stable: the first unmarked keeps its place");
        assert_eq!(got[2].0, 3);
    }
}
