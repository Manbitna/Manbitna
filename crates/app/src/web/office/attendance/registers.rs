//! Office read-only register view (with correction dialog & history) and pupil attendance page
//! (with separate contact attempts section) (feature 004 US4 T116, US6 T141; web-routes.md).

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::{Duration, NaiveDate};
use db::{contact, registers};
use chrono::{DateTime, Utc};
use crate::ui::Cell;
use crate::data_view::{Action, DataView, Fragment, ListDef, ListState, Row, RowActions};
use crate::forms::Form;
use crate::services::Services;
use crate::web::listing;
use db::context::Actor;
use domain::attendance::{Mark, RegisterState, Scope};
use i18n::Translator;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::api::registers::map_register_refusal;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{
    attendance_words, mark_label, now_utc, private_no_store, school_today,
};
use crate::web::students::common::{chrome, home_path};
use crate::web::teacher::attendance::registers::{CorrectionFeedback, Progress, Suggested, corrected_pupil, register_scope, suggested};
use crate::web::render;

pub fn routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/sessions/{sessionId}/register",
            get(show_register_dispatch).post(submit_register_dispatch),
        )
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/print", axum::routing::post(print))
        .route("/s/{slug}/{role}/students/{studentId}/attendance", get(show_pupil))
}

async fn show_register_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if params.get("role").map(String::as_str) == Some("teacher") {
        crate::web::teacher::attendance::registers::show(auth, State(config), Path(params), Query(query), Extension(db), headers).await
    } else {
        show_register(auth, State(config), Path(params), Query(query), Extension(db), headers).await
    }
}

async fn submit_register_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    // The write is authorised by the register itself (the office or the teacher of record), whatever the role path.
    crate::web::teacher::attendance::registers::submit_nojs(auth, State(config), Path(params), Extension(db), headers, body).await
}

struct OfficePupilRow {
    student_id: String,
    name: String,
    mark: String,
    mark_label: String,
    corrected: bool,
    recorded_at: String,
    correction_reason: String,
    /// How the mark was recorded: by hand, or by card with the operator and the time (027 FR-013).
    origin: String,
    announced: bool,
    pupil_href: String,
    profile_href: String,
    // 040 behaviour notes (FR-002): the director's «ملاحظة» button and this lesson's count.
    note_href: String,
    note_label: String,
    note_sent: bool,
}

struct HistRow {
    student_name: String,
    profile_href: String,
    from_label: String,
    from_mark: String,
    to_label: String,
    to_mark: String,
    corrected_by: String,
    corrected_at: String,
    reason: String,
}

/// A pupil who is not marked present, named on the review step.
struct Exception {
    name: String,
    mark: String,
    label: String,
}

#[derive(Template)]
#[template(path = "attendance/office/register_office.html")]
struct OfficeRegisterPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    sub: String,
    date_label: String,
    time_label: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    notice: Option<String>,
    problem: Option<String>,
    scope_label: String,
    status_label: String,
    status: String,
    teacher_name: String,
    teacher_href: Option<String>,
    room_name: String,
    pupil_count: String,
    submitted_by: String,
    submitted_at: String,
    sheet_source: String,
    counts: Vec<MarkCount>,
    /// `cancelled`, `writable`, `review`, `submitted` or `readonly` (screens.md view 10).
    state: &'static str,
    cancel_text: String,
    /// What a published change replaced: the usual room, hour or teacher.
    changed: String,
    is_submitted: bool,
    session_id: Uuid,
    revision: i32,
    scope: String,
    digits: String,
    queue_scope: String,
    auth_session: Uuid,
    sync_url: String,
    corr_url: String,
    submit_url: String,
    review_url: String,
    mark_remaining_url: String,
    clear_url: String,
    undo_ids: String,
    /// The class scanner: enabled when `scan_href` is set, shown disabled with `scan_note` when the window is closed.
    scan_href: String,
    scan_note: String,
    /// The late context next to an open scanner after the class ended (028 FR-027).
    scan_late: String,
    change_href: String,
    /// 038: cancel, call the guardians, restore.
    actions: crate::web::session_cancel::SessionActions,
    words: crate::ui::AttendanceWords,
    can_excuse: bool,
    rendered_at: i64,
    conflict_names: String,
    correction: CorrectionFeedback,
    corrected_id: String,
    suggested: Suggested,
    progress: Progress,
    exceptions: Vec<Exception>,
    unmarked_note: String,
    roster: Vec<OfficePupilRow>,
    /// The sent or read-only register on the data view (046); `None` while it is being filled.
    list: Option<DataView>,
    history: Vec<HistRow>,
}

struct MarkCount {
    kind: &'static str,
    label: String,
    value: usize,
    formatted: String,
}

struct PupilEntryRow {
    group_label: String,
    date_label: String,
    mark_label: String,
    mark: String,
    corrected: bool,
    corrections: Vec<String>,
}

struct PupilContactRow {
    outcome_label: String,
    started_by: String,
    started_at: String,
    note: String,
}

#[derive(Template)]
#[template(path = "attendance/office/session_state.html")]
struct SessionStatePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    sub: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    cancelled: bool,
    notice: Option<(&'static str, String)>,
    cancel_text: String,
    /// What a published change replaced: the usual room, hour or teacher.
    changed: String,
    teacher_name: String,
    room_name: String,
    scan_note: String,
    change_href: String,
    actions: crate::web::session_cancel::SessionActions,
}

/// The page of a cancelled or not yet open session: the same facts as the register, no attendance actions
/// (feature 027 FR-008). A teacher of the session reads it too, with what they may do (038 FR-052).
pub(crate) async fn render_unavailable(
    req: &db::context::Request<'_>,
    auth: &Auth,
    session_id: Uuid,
    cancelled: bool,
    now: chrono::DateTime<chrono::Utc>,
    notice: Option<(&'static str, String)>,
) -> Result<Response, Problem> {
    let internal = |e: db::Error| auth.internal(e);
    let v = db::timetable::reads::office_session(&req.tx, session_id).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let state = db::session_cancel::view(req, session_id).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let office = req.actor.role.is_office();
    let scan = db::check_in::session_scan(req, session_id, now).await.map_err(internal)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let slug = &req.actor.school.slug;
    let root = school_path(slug, format_args!("/{}", req.actor.role.as_str()));
    let changed = if cancelled { String::new() } else { crate::schedule::row(&v, tr, &fmt, "").notes.join(" · ") };
    let title = tr.t_args("session-title", &i18n::Args::new().str("group", v.group_label.clone()));
    let sub = format!("{}\u{3000}\u{2022}\u{3000}{}", fmt.session_day(v.date), fmt.time_range(v.start, v.end));
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let ret = auth.return_to(slug);
    let shell = match &ret {
        Some(r) => shell.at(&r.nav_path),
        None => shell,
    };
    let back_href = match &ret {
        Some(r) => format!("{}#row-{session_id}", r.href),
        None if office => format!("{root}/registers/outstanding"),
        None => format!("{root}/schedule"),
    };
    let reason = match v.cancel_reason.as_deref() {
        Some("holiday" | "closure") => v.holiday_label.clone().unwrap_or_default(),
        Some(r) => tr.t(&format!("session-cancel-reason-{r}")),
        None => String::new(),
    };
    // The reason is for the direction and the session's own teacher (038 FR-050).
    let note = v.cancel_note.clone().filter(|_| office || state.facts.own);
    let cancel_text = [reason, note.unwrap_or_default()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    let scan_note =
        scan.filter(|_| !cancelled).map(|sc| tr.t_args("session-scan-opens", &i18n::Args::new().str("time", fmt.time(sc.opens_at)))).unwrap_or_default();
    let change_base = format!("{root}/office/sessions/{session_id}/change");
    let change_href = if office && state.facts.editable {
        match auth.return_to(slug) {
            Some(r) => crate::page::with_return(&change_base, &r.href),
            None => change_base,
        }
    } else {
        String::new()
    };
    let page = SessionStatePage {
        layout,
        tr,
        shell,
        title,
        sub,
        no_actions: Vec::new(),
        back_href,
        back_label: tr.t(ret.as_ref().map_or("action-back", |r| r.label_key)),
        cancelled,
        notice,
        cancel_text,
        changed,
        teacher_name: v.teacher_name.unwrap_or_else(|| tr.t("session-no-teacher")),
        room_name: v.room_name.unwrap_or_else(|| tr.t("session-no-room")),
        scan_note,
        change_href,
        actions: crate::web::session_cancel::actions(auth, req, tr, &state),
    };
    Ok(crate::web::no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

#[derive(Template)]
#[template(path = "attendance/office/pupil_attendance.html")]
struct PupilAttendancePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    student_name: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    entries: Vec<PupilEntryRow>,
    attempts: Vec<PupilContactRow>,
}

async fn show_register(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let session_id = params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(&config);
    let view = match registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now).await {
        Ok(view) => view,
        // A cancelled or not yet open session still has its page: facts, reason and the way to manage it.
        Err(r @ (registers::Refusal::SessionCancelled | registers::Refusal::SessionInFuture)) => {
            let cancelled = matches!(r, registers::Refusal::SessionCancelled);
            let tr = crate::page::translator_for_actor(&req.actor);
            let notice = crate::web::session_cancel::notice(tr, &query).or_else(|| query.get("notice").map(|k| ("success", tr.t(k))));
            let page = render_unavailable(&req, &auth, session_id, cancelled, now, notice).await?;
            if cancelled {
                // 038 FR-058: the direction has seen the cancellation; its card leaves.
                db::session_cancel::mark_seen(&req, session_id).await.map_err(|e| auth.internal(e))?;
                req.commit().await.map_err(|e| auth.internal(e))?;
            }
            return Ok(page);
        }
        Err(r) => return Err(map_register_refusal(r, &auth)),
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    // The ids "mark the rest" just marked, so "undo" can clear exactly those (027 FR-011).
    let undo_ids: String = query.get("undo").map(|u| u.chars().filter(|c| c.is_ascii_hexdigit() || matches!(c, '-' | ',')).collect()).unwrap_or_default();
    let review = query.get("review").is_some_and(|v| v == "1");
    render_register_page(
        &req, &auth, &view, query.get("notice").map(|k| tr.t(k)), None, undo_ids, None,
        corrected_pupil(&query), suggested(&query, &view, tr), StatusCode::OK, &headers, review,
    ).await
}

// The office view of a register on the data view (046): everyone, the absent, the late.

pub(crate) fn list_state<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> ListState {
    ListState::parse(ListDef { views: &["all", "absent", "late"], filters: &[], aliases: &[] }, pairs)
}

fn register_listing(tr: Translator, actor: &Actor, view: &registers::RegisterView, roster: &[OfficePupilRow], state: &ListState) -> listing::Listing {
    let session = view.session.id;
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let submitted = view.status == RegisterState::Submitted;
    let needle = arabic::normalise(&state.q);
    let rows = roster
        .iter()
        .filter(|p| (state.view == "all" || p.mark == state.view) && (needle.is_empty() || arabic::normalise(&p.name).contains(&needle)))
        .map(|p| {
            let corrected = if p.corrected { tr.t("register-corrected-flag") } else { String::new() };
            let note = [corrected.as_str(), p.correction_reason.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            let origin = if p.origin.is_empty() { "–".to_string() } else { p.origin.clone() };
            Row {
                id: p.student_id.clone(),
                name: p.name.clone(),
                href: p.profile_href.clone(),
                second: [p.mark_label.as_str(), note.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                cells: vec![
                    Cell::plain(p.name.clone()),
                    Cell::chip(&p.mark, p.mark_label.clone()),
                    Cell::plain(p.recorded_at.clone()),
                    Cell::plain(origin),
                    Cell::plain(if note.is_empty() { "–".to_string() } else { note }),
                ],
                actions: RowActions {
                    button: submitted.then(|| Action::link("pencil", tr.t("register-correct-action"), format!("#correct-{}", p.student_id))),
                    items: vec![Action::link("clipboard-check", tr.t("pupil-attendance-title"), p.pupil_href.clone())],
                },
                day: None,
                selected: false,
                ..Default::default()
            }
        })
        .collect();
    let count = |mark: &str| roster.iter().filter(|p| p.mark == mark).count() as i64;
    let views = vec![
        ("all", tr.t("register-view-all"), roster.len() as i64),
        ("absent", tr.t("register-view-absent"), count("absent")),
        ("late", tr.t("register-view-late"), count("late")),
    ];
    let mut origin = listing::column(tr, "origin", "register-origin-title", 12);
    origin.optional = true;
    let mut note = listing::column(tr, "note", "records-correction-note", 18);
    note.optional = true;
    listing::Listing {
        id: "register",
        title_key: "session-roster-title",
        base: format!("{root}/sessions/{session}/register"),
        search: Some(tr.t("groups-roster-search")),
        views,
        filters: Vec::new(),
        columns: vec![
            listing::column(tr, "name", "records-pupil", 20),
            listing::column(tr, "status", "ui-col-status", 12),
            listing::column(tr, "recorded", "records-recorded-at", 12),
            origin,
            note,
        ],
        rows,
        paged: None,
        empty: tr.t("records-no-pupils"),
        bulk: Vec::new(),
    }
}

/// The session's register as the office reads it, row by row in the register's own order.
async fn office_rows(
    req: &db::context::Request<'_>,
    auth: &Auth,
    view: &registers::RegisterView,
    hist: &[registers::CorrectionHistoryItem],
) -> Result<Vec<OfficePupilRow>, Problem> {
    let session_id = view.session.id;
    let origins = db::check_in::register_origins(req, session_id).await.map_err(|e| auth.internal(e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let words = attendance_words(&tr, &view.labels);
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let latest: HashMap<_, _> = hist.iter().map(|c| (c.student_id, c.reason.as_str())).collect();
    // 040 behaviour notes (FR-002): directors only (the office register's other readers write no notes).
    let director = req.actor.role == domain::Role::Director;
    let notes = if director { crate::web::behaviour::lesson_counts(req, session_id).await } else { HashMap::new() };
    let roster: Vec<OfficePupilRow> = view
        .roster
        .iter()
        .map(|e| {
            let n = notes.get(&e.student_id).copied().unwrap_or(0);
            let m = e.mark.clone().unwrap_or_else(|| "unmarked".into());
            let ml = Mark::parse(&m).map(|mk| mark_label(&tr, &view.labels, mk)).unwrap_or_else(|| words.unmarked.clone());
            let scanned = e.source.as_deref().is_some_and(|source| source.starts_with("check_in_"));
            let origin = match (scanned, origins.get(&e.student_id)) {
                (true, Some(o)) => format!(
                    "{} \u{b7} {} \u{b7} {}",
                    tr.t(if o.context == "entrance" { "register-origin-entrance" } else { "register-origin-session" }),
                    o.operator,
                    fmt.time(o.at)
                ),
                (true, None) => tr.t("register-origin-session"),
                (false, _) if e.marked_at.is_some() => tr.t("register-origin-manual"),
                _ => String::new(),
            };
            // 047 FR-025, 059 FR-007: said on the row's second line; the mark stays the office's to give.
            let origin = [crate::web::attendance_ui::roster_flags(tr, e), origin].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
            OfficePupilRow {
                student_id: e.student_id.to_string(),
                name: e.name.clone(),
                mark: m,
                mark_label: ml,
                corrected: e.corrected,
                recorded_at: e.marked_at.map(|at| fmt.time(at)).unwrap_or_else(|| tr.t("records-time-unrecorded")),
                correction_reason: latest.get(&e.student_id).copied().unwrap_or_default().to_string(),
                origin,
                announced: e.announced,
                pupil_href: format!("{root}/students/{}/attendance", e.student_id),
                profile_href: crate::web::students::common::record_path(&req.actor, e.student_id),
                note_href: if director { crate::web::behaviour::compose_href(&req.actor, &[e.student_id], Some(session_id), Some(view.session.group_id), &auth.path) } else { String::new() },
                note_label: if n > 0 { tr.t_args("behaviour-note-button-count", &i18n::Args::new().num("count", n)) } else { tr.t("behaviour-note-button") },
                note_sent: n > 0,
            }
        })
        .collect();
    Ok(roster)
}

/// The office's session page and register (screens.md view 10): one page whose task follows the state of the
/// session, the register and the scan window.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn render_register_page(
    req: &db::context::Request<'_>,
    auth: &Auth,
    view: &registers::RegisterView,
    notice: Option<String>,
    problem: Option<String>,
    undo_ids: String,
    correction: Option<CorrectionFeedback>,
    corrected_id: String,
    suggested: Suggested,
    status: StatusCode,
    headers: &HeaderMap,
    review: bool,
) -> Result<Response, Problem> {
    let session_id = view.session.id;
    let hist = registers::history(&req.tx, session_id).await.map_err(|e| auth.internal(e))?;
    let session_state = db::session_cancel::view(req, session_id).await.map_err(|e| auth.internal(e))?;
    let scan = db::check_in::session_scan(req, session_id, view.server_time).await.map_err(|e| auth.internal(e))?;

    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let words = attendance_words(&tr, &view.labels);
    let slug = &req.actor.school.slug;
    let root = school_path(slug, format_args!("/{}", req.actor.role.as_str()));
    let scope_lbl = tr.t(if view.scope == Scope::Day { "register-scope-daily" } else { "register-scope-session" });
    let dated = db::timetable::reads::office_session(&req.tx, session_id).await.map_err(|e| auth.internal(e))?.filter(|v| v.status != "cancelled");
    let changed = dated.map(|v| crate::schedule::row(&v, tr, &fmt, "").notes.join(" · ")).unwrap_or_default();
    let title = tr.t_args("session-title", &i18n::Args::new().str("group", view.session.group_label.clone()));
    let time_range = fmt.time_range(view.session.start_time, view.session.end_time);
    let date_label = fmt.session_day(view.session.session_date);
    // The range is isolated left to right, so it reads 13:30–14:30 inside right-to-left text.
    let sub = format!("{date_label}\u{3000}\u{2022}\u{3000}{time_range}");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    // Where the page was opened from (027 FR-007): the back link names it and brings the same row into view;
    // its entry stays selected in the navigation, and without one the page falls back to the late list.
    let ret = auth.return_to(slug);
    let shell = match &ret {
        Some(r) => shell.at(&r.nav_path),
        None => shell,
    };
    let back_href = match &ret {
        Some(r) => format!("{}#row-{session_id}", r.href),
        None => format!("{root}/registers/outstanding"),
    };
    let back_label = tr.t(ret.as_ref().map_or("action-back", |r| r.label_key));
    let mut counts: Vec<MarkCount> = ["present", "absent", "late", "excused", "unmarked"]
        .into_iter()
        .map(|kind| MarkCount {
            kind,
            label: Mark::parse(kind).map(|m| mark_label(&tr, &view.labels, m)).unwrap_or_else(|| words.unmarked.clone()),
            value: 0,
            formatted: String::new(),
        })
        .collect();

    let roster = office_rows(req, auth, view, &hist).await?;
    for row in &roster {
        if let Some(count) = counts.iter_mut().find(|c| c.kind == row.mark) {
            count.value += 1;
        }
    }
    for count in &mut counts {
        count.formatted = fmt.digits(&count.value.to_string());
    }
    // The register's own order while it is being filled: unmarked first, then absences and lates.
    let roster = if view.can.write { crate::web::teacher::attendance::registers::ordered(roster, |p| Some(if p.mark == "unmarked" { "" } else { p.mark.as_str() })) } else { roster };
    let marks: Vec<&str> = roster.iter().map(|p| if p.mark == "unmarked" { "" } else { p.mark.as_str() }).collect();
    let progress = crate::web::teacher::attendance::registers::progress_of(&marks, &words, &fmt, tr);
    let exceptions: Vec<Exception> = roster
        .iter()
        .filter(|p| p.mark != "present")
        .map(|p| Exception { name: p.name.clone(), mark: p.mark.clone(), label: p.mark_label.clone() })
        .collect();
    let unmarked = roster.iter().filter(|p| p.mark == "unmarked").count();
    let unmarked_note = if unmarked > 0 { tr.t_args("register-review-unmarked", &i18n::Args::new().str("count", fmt.digits(&unmarked.to_string()))) } else { String::new() };

    let history = hist
        .iter()
        .map(|c| HistRow {
            student_name: c.student_name.clone(),
            profile_href: crate::web::students::common::record_path(&req.actor, c.student_id),
            from_label: c.from_mark.as_deref().and_then(Mark::parse).map(|mk| mark_label(&tr, &view.labels, mk)).unwrap_or_else(|| words.unmarked.clone()),
            from_mark: c.from_mark.clone().unwrap_or_else(|| "unmarked".into()),
            to_label: Mark::parse(&c.to_mark).map(|mk| mark_label(&tr, &view.labels, mk)).unwrap_or_else(|| c.to_mark.clone()),
            to_mark: c.to_mark.clone(),
            corrected_by: c.corrected_by.clone(),
            corrected_at: fmt.datetime(c.corrected_at),
            reason: c.reason.clone(),
        })
        .collect();

    let cancelled = view.session.status == "cancelled";
    let is_submitted = view.status == RegisterState::Submitted;
    let state = if cancelled {
        "cancelled"
    } else if is_submitted {
        "submitted"
    } else if view.can.write && review {
        "review"
    } else if view.can.write {
        "writable"
    } else {
        "readonly"
    };
    let cancel_text = session_state
        .as_ref()
        .and_then(|s| s.cancel_reason.as_deref())
        .map(|r| tr.t(&format!("session-cancel-reason-{r}")))
        .unwrap_or_default();
    // The class scanner: enabled in its window, or the same place with the reason when the window is closed
    // for someone who may scan (never the entrance mode from here; screens.md view 10).
    let scan_late = if view.can_scan_cards {
        crate::web::office::scan::late_note(&tr, &fmt, view.arrival_alert_until, view.server_time)
    } else {
        String::new()
    };
    let (scan_href, scan_note) = if view.can_scan_cards {
        (crate::web::office::scan::session_href(&req.actor, session_id), String::new())
    } else if let Some(sc) = scan.filter(|sc| !sc.open && !sc.cancelled && !sc.submitted) {
        let (key, at) = if view.server_time < sc.opens_at { ("session-scan-opens", sc.opens_at) } else { ("session-scan-closed", sc.closes_at) };
        (String::new(), tr.t_args(key, &i18n::Args::new().str("time", fmt.time(at))))
    } else {
        (String::new(), String::new())
    };
    let here = auth.return_to(slug).map(|r| r.href);
    let change_base = format!("{root}/office/sessions/{session_id}/change");
    let actions = session_state.as_ref().map(|v| crate::web::session_cancel::actions(auth, req, tr, v)).unwrap_or_default();
    let change_href = if session_state.as_ref().is_some_and(|s| s.facts.editable) {
        match &here {
            Some(h) => crate::page::with_return(&change_base, h),
            None => change_base,
        }
    } else {
        String::new()
    };

    let list = matches!(state, "submitted" | "readonly").then(|| {
        let listed = list_state(auth.filters.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        listing::view_of(register_listing(tr, &req.actor, view, &roster, &listed), tr, &fmt, &listed)
    });
    let fragment = headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request");
    let list = match list {
        Some(v) if fragment => return Ok(private_no_store(render(status, &Fragment { v }, headers)?)),
        other => other,
    };

    let submitted_by = view.submitted_by_name.clone().unwrap_or_else(|| tr.t("records-submitter-unknown"));
    let sheet_source = if is_submitted {
        match view.sheet_source {
            Some(src) => {
                let args = i18n::Args::new()
                    .str("number", fmt.digits(&format!("{:04}", src.number)))
                    .str("name", submitted_by.clone());
                tr.t_args(if src.from_photo { "paper-source-photo" } else { "paper-source-manual" }, &args)
            }
            None => String::new(),
        }
    } else {
        String::new()
    };
    let page = OfficeRegisterPage {
        layout,
        tr,
        shell,
        title,
        sub,
        date_label,
        time_label: time_range,
        no_actions: Vec::new(),
        back_href,
        back_label,
        notice,
        problem,
        scope_label: scope_lbl,
        status_label: tr.t(match view.status {
            RegisterState::Untouched => "records-not-started",
            RegisterState::InProgress => "records-in-progress",
            RegisterState::Submitted => "records-sent",
        }),
        status: view.status.as_str().to_string(),
        teacher_name: view.teacher_of_record_name.clone(),
        teacher_href: view.teacher_of_record_id.map(|id| crate::web::office::staff::profile_path(&req.actor, id)),
        room_name: view.session.room_name.clone().unwrap_or_else(|| tr.t("ui-empty-cell")),
        pupil_count: fmt.digits(&view.roster.len().to_string()),
        submitted_by,
        submitted_at: view.submitted_at.map(|at| fmt.datetime(at)).unwrap_or_else(|| tr.t("records-time-unrecorded")),
        sheet_source,
        counts,
        state,
        cancel_text,
        changed,
        is_submitted,
        session_id,
        revision: view.revision,
        scope: view.scope.as_str().to_string(),
        digits: req.actor.school.digit_system.clone(),
        queue_scope: register_scope(&req.actor),
        auth_session: req.actor.session_id,
        sync_url: format!("{root}/sessions/{session_id}/register/sync"),
        corr_url: format!("{root}/sessions/{session_id}/register/corrections"),
        submit_url: crate::web::teacher::attendance::registers::register_path(auth, &req.actor, session_id, ""),
        review_url: crate::web::teacher::attendance::registers::register_path(auth, &req.actor, session_id, "?review=1"),
        mark_remaining_url: crate::web::teacher::attendance::registers::register_path(auth, &req.actor, session_id, "/mark-remaining"),
        clear_url: crate::web::teacher::attendance::registers::register_path(auth, &req.actor, session_id, "/clear"),
        undo_ids,
        scan_href,
        scan_note,
        scan_late,
        change_href,
        actions,
        words,
        can_excuse: view.can.excuse,
        rendered_at: view.server_time.timestamp_millis(),
        conflict_names: crate::web::teacher::attendance::registers::conflict_template(tr),
        correction: correction.unwrap_or_default(),
        corrected_id,
        suggested,
        progress,
        exceptions,
        unmarked_note,
        roster,
        list,
        history,
    };
    Ok(private_no_store(render(status, &page, headers)?))
}

async fn print(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    let session_id = params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    print_register(req, &auth, &services, session_id, now_utc(&config), &Form::parse(&body)).await
}

/// The web's and the API's print of a register: the session is named on the paper.
pub(crate) async fn print_register(
    req: db::context::Request<'_>,
    auth: &Auth,
    services: &Services,
    session_id: Uuid,
    now: DateTime<Utc>,
    form: &Form,
) -> Result<Response, Problem> {
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, auth))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let hist = registers::history(&req.tx, session_id).await.map_err(|e| auth.internal(e))?;
    let roster = office_rows(&req, auth, &view, &hist).await?;
    let state = list_state(listing::posted(form));
    let mut listing = register_listing(tr, &req.actor, &view, &roster, &state);
    let title = format!("{} · {}", view.session.group_label, fmt.session_day(view.session.session_date));
    listing.views.iter_mut().for_each(|v| v.1 = format!("{title} · {}", v.1));
    listing::print_listing(listing, req, auth, services, tr, &state, form).await
}

async fn show_pupil(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let student_id = params
        .get("studentId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = school_today(&req.actor, now_utc(&config));
    let from = query
        .get("from")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| today - Duration::days(30));
    let to = query
        .get("to")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .filter(|t| *t > from)
        .unwrap_or_else(|| today + Duration::days(1));

    let Some(view) = registers::student_attendance(&req.tx, student_id, from, to)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let stored = db::attendance_settings::get(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let raw_attempts = contact::list_attempts_for_student(&req.tx, student_id)
        .await
        .map_err(|e| auth.internal(e))?;

    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("pupil-attendance-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);

    let entries = view
        .entries
        .iter()
        .map(|e| PupilEntryRow {
            group_label: e.session.group_label.clone(),
            date_label: fmt.session_day(e.register_date),
            mark_label: Mark::parse(&e.mark)
                .map(|mk| mark_label(&tr, &stored.settings.mark_labels, mk))
                .unwrap_or_else(|| e.mark.clone()),
            mark: e.mark.clone(),
            corrected: e.corrected,
            corrections: e
                .corrections
                .iter()
                .map(|c| {
                    format!(
                        "{} · {} ({})",
                        c.corrected_by,
                        c.reason,
                        fmt.datetime(c.corrected_at)
                    )
                })
                .collect(),
        })
        .collect();

    let attempts = raw_attempts
        .iter()
        .map(|a| PupilContactRow {
            outcome_label: a
                .outcome
                .as_deref()
                .map(|o| tr.t(&format!("contact-outcome-{o}")))
                .unwrap_or_else(|| tr.t("contact-called")),
            started_by: a.started_by.clone(),
            started_at: fmt.datetime(a.started_at),
            note: a.note.clone().unwrap_or_default(),
        })
        .collect();

    let page = PupilAttendancePage {
        layout,
        tr,
        shell,
        title,
        student_name: view.student_name,
        // 059 FR-005: the family's announced absences, and recording one for it.
        no_actions: if req.actor.role.is_office() {
            let href = crate::page::with_return(&crate::web::pupil_absences::path(&req.actor, student_id), &auth.path);
            vec![HeaderAction { icon: "calendar".into(), label: tr.t("absence-notice-title"), href }]
        } else {
            Vec::new()
        },
        back_href: home_path(&req.actor),
        entries,
        attempts,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}
