//! The card scanners of the web (027 FR-014–FR-023; contracts/web-routes.md view 11).
//!
//! Two pages share one script and one result fragment: the **entrance** scanner at `office/scan`, which
//! resolves the register from the card alone, and the **class** scanner at `sessions/{id}/scan`, which
//! scans into one register and never switches. Both post the card text found by the camera in the page
//! (`static/js/scan.js`) and receive a fragment; the rules are the ones of the JSON API (`db::check_in`).
//! A scan needs the connection and is never queued (FR-018). Every request re-checks the operator.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::check_in::{self as scans, Entrance, Place, Refusal, Scan};
use db::context::Actor;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::api::absences::now_utc;
use crate::api::registers::map_register_refusal;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::{EventsQueue, enqueue_events};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::HeaderAction;
use crate::web::office::sessions::id_of;
use crate::web::students::common::{chrome, home_path};
use crate::web::{no_store, render};
use crate::Config;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/office/scan", get(entrance_page).post(entrance_scan))
        .route("/s/{slug}/{role}/office/scan/recent", get(entrance_recent))
        .route("/s/{slug}/{role}/sessions/{sessionId}/scan", get(session_page).post(session_scan))
        .route("/s/{slug}/{role}/sessions/{sessionId}/scan/recent", get(session_recent))
}

/// Whether to offer the entrance scanner at all (FR-014): staff with entrance authority. The pages that
/// show the action (home, today) call this; the route re-checks on every request.
pub fn entrance_capable(actor: &Actor) -> bool {
    scans::operator_of(actor).authorised()
}

/// The address of the entrance scanner for `actor`.
pub fn entrance_href(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office/scan", actor.role.as_str()))
}

/// The header action that opens the entrance scanner, when the actor may use it.
pub fn entrance_action(actor: &Actor, tr: Translator) -> Option<HeaderAction> {
    entrance_capable(actor).then(|| HeaderAction { icon: "camera".into(), label: tr.t("nav-scan"), href: entrance_href(actor) })
}

/// The address of the class scanner of a session.
pub fn session_href(actor: &Actor, session_id: Uuid) -> String {
    school_path(&actor.school.slug, format_args!("/{}/sessions/{session_id}/scan", actor.role.as_str()))
}

#[derive(Template)]
#[template(path = "office/scan.html")]
#[allow(dead_code)]
struct ScanPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    subtitle: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    /// The scanner's own endpoints.
    post_href: String,
    recent_href: String,
    /// Sheet photo reading endpoints (063): populated only when the actor holds `ManagePaper`.
    can_read_sheets: bool,
    sheet_resolve_href: String,
    sheets_base_href: String,
    photo_i18n: String,
    /// Why the camera cannot start (class scanner outside its window); empty when it can.
    blocked: String,
    /// The late context of a scan after the class ended (028 FR-027); empty inside the window.
    late: String,
    manual_href: String,
    manual_label: String,
    recent: RecentView,
}

#[derive(Template)]
#[template(path = "office/scan_result.html")]
struct ResultFragment {
    outcome: String,
    tone: &'static str,
    is_final: bool,
    stop: bool,
    title: String,
    name: String,
    detail: String,
    choices: Vec<ChoiceView>,
    dismiss: String,
    /// The line that tells the operator the next card may be shown.
    ready: String,
    choose_title: String,
    choose_body: String,
}

struct ChoiceView {
    session_id: String,
    group: String,
    teacher: String,
    times: String,
    room: String,
}

#[derive(Template)]
#[template(path = "office/scan_recent.html")]
struct RecentFragment {
    recent: RecentView,
}

pub(super) struct RecentView {
    pub(super) title: String,
    /// The class scanner's progress line; empty at the entrance.
    pub(super) progress: String,
    /// Whether the progress line travels with the list fragment (htmx out-of-band swap).
    pub(super) oob: bool,
    pub(super) count_text: String,
    pub(super) empty: String,
    pub(super) open_label: String,
    pub(super) items: Vec<RecentRow>,
}

pub(super) struct RecentRow {
    pub(super) name: String,
    pub(super) group: String,
    pub(super) operator: String,
    pub(super) time: String,
    pub(super) href: String,
}

async fn recent_view(
    req: &db::context::Request<'_>,
    scope: scans::RecentScope,
    now: chrono::DateTime<chrono::Utc>,
    tr: Translator,
    fmt: &SchoolFormat,
) -> Result<Option<RecentView>, db::Error> {
    let scope_session = match &scope { scans::RecentScope::Register(id) => Some(*id), scans::RecentScope::Entrance => None };
    let Some(recent) = scans::recent(req, scope, 20, now).await? else { return Ok(None) };
    let actor = &req.actor;
    let (class, progress) = match scope_session {
        Some(id) => {
            let (marked, total) = scans::session_progress(req, id).await?;
            let args = Args::new().str("marked", fmt.digits(&marked.to_string())).str("total", fmt.digits(&total.to_string()));
            (true, tr.t_args("scan-class-progress", &args))
        }
        None => (false, String::new()),
    };
    Ok(Some(RecentView {
        title: tr.t(if class { "scan-recent-title-class" } else { "scan-recent-title" }),
        progress,
        oob: false,
        count_text: tr.t_args("scan-recent-count", &Args::new().str("count", fmt.digits(&recent.count.to_string()))),
        empty: tr.t("scan-recent-empty"),
        open_label: tr.t("scan-recent-open"),
        items: recent
            .items
            .iter()
            .map(|i| RecentRow {
                name: i.student_name.clone(),
                group: i.group.clone(),
                operator: i.operator.clone(),
                time: fmt.time(i.at),
                href: i.session_id.map(|id| school_path(&actor.school.slug, format_args!("/{}/sessions/{id}/register", actor.role.as_str()))).unwrap_or_default(),
            })
            .collect(),
    }))
}

/// The entrance's recent cards, for a page that draws them itself; a page with none still has its title.
pub(super) async fn entrance_now(req: &db::context::Request<'_>, now: chrono::DateTime<chrono::Utc>, tr: Translator, fmt: &SchoolFormat) -> Result<RecentView, db::Error> {
    Ok(recent_view(req, scans::RecentScope::Entrance, now, tr, fmt).await?.unwrap_or_else(|| RecentView {
        title: tr.t("scan-recent-title"),
        progress: String::new(),
        oob: false,
        count_text: String::new(),
        empty: tr.t("scan-recent-empty"),
        open_label: String::new(),
        items: Vec::new(),
    }))
}

/// 404 for anyone who may not scan: students, guardians and staff without authority. The same answer as a
/// page that does not exist (FR-016).
fn entrance_only(auth: &Auth, actor: &Actor) -> Result<(), Problem> {
    if scans::operator_of(actor).authorised() { Ok(()) } else { Err(auth.problem(ProblemCode::NotFound)) }
}

async fn entrance_page(auth: Auth, Extension(db): Extension<Db>, State(config): State<Config>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    entrance_only(&auth, &req.actor)?;
    let actor = &req.actor;
    let internal = |e: db::Error| auth.internal(e);
    let title = crate::page::translator_for_actor(actor).t("scan-entrance-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let now = now_utc(&config);
    let recent = entrance_now(&req, now, tr, &fmt).await.map_err(internal)?;
    let root = school_path(&actor.school.slug, format_args!("/{}/office/scan", actor.role.as_str()));
    let can_read_sheets = crate::web::attendance_ui::allow_action(&req, domain::Action::ManagePaper, &domain::Resource::School(actor.school_id), actor.school.today).await;
    let sheets_base = if can_read_sheets { crate::paper::web::base(&req) } else { String::new() };
    let sheet_resolve_href = if can_read_sheets { format!("{sheets_base}/resolve") } else { String::new() };
    let photo_i18n = if can_read_sheets { crate::paper::web::photo_i18n_json(tr) } else { String::new() };
    let page = ScanPage {
        layout, tr, shell,
        title: tr.t("scan-entrance-title"),
        subtitle: format!("{} · {} · {}", fmt.date(fmt.local_date(now)), fmt.time(now), tr.t("scan-entrance-auto")),
        no_actions: Vec::new(),
        back_href: home_path(actor),
        post_href: root.clone(),
        recent_href: format!("{root}/recent"),
        can_read_sheets,
        sheet_resolve_href,
        sheets_base_href: sheets_base,
        photo_i18n,
        blocked: String::new(),
        late: String::new(),
        manual_href: String::new(),
        manual_label: String::new(),
        recent,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn entrance_recent(auth: Auth, Extension(db): Extension<Db>, State(config): State<Config>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    entrance_only(&auth, &req.actor)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let recent = recent_view(&req, scans::RecentScope::Entrance, now_utc(&config), tr, &fmt)
        .await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok(no_store(render(StatusCode::OK, &RecentFragment { recent: RecentView { oob: true, ..recent } }, &HeaderMap::new())?))
}

fn card_text(form: &Form, auth: &Auth) -> Result<String, Problem> {
    form.get("code").filter(|c| !c.is_empty() && c.len() <= 256).map(str::to_string)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
}

fn form_id(form: &Form, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    form.get(key).and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
}

async fn entrance_scan(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    entrance_only(&auth, &req.actor)?;
    let form = Form::parse(&body);
    let code_text = card_text(&form, &auth)?;
    let chosen = match form.get("session_id").filter(|v| !v.is_empty()) {
        None => None,
        Some(_) => Some(form_id(&form, "session_id", &auth)?),
    };
    let school = req.actor.school_id;
    let secret = &services.settings.check_in_secret;
    let now_ms = (config.now_ms)();
    let receipt = scans::entrance(&req, &Entrance {
        scan_id: form_id(&form, "scan_id", &auth)?,
        code_text: &code_text,
        chosen,
        student: crate::check_in::card_student(secret, school, &code_text),
        available: !secret.is_empty(),
        now: now_utc(&config),
        register_id: uuid_v7(now_ms),
        mark_id: uuid_v7(now_ms),
        attempt_id: uuid_v7(now_ms),
        outbox_id: uuid_v7(now_ms),
    }).await.map_err(|r| match r {
        Refusal::ScanIdReused => auth.problem(ProblemCode::ScanIdReused),
        Refusal::Register(r) => map_register_refusal(r, &auth),
    })?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let fragment = result_fragment(tr, &fmt, &receipt.outcome, receipt.student_name.as_deref(), receipt.target.as_ref(), &receipt.choices, false);
    req.commit().await.map_err(|e| auth.internal(e))?;
    if let (Some(Extension(queue)), Some(id)) = (queue, receipt.outbox_id) {
        let _ = enqueue_events(&db, queue.as_ref(), school, &[id], now_ms).await;
    }
    Ok(no_store(render(StatusCode::OK, &fragment, &HeaderMap::new())?))
}

fn result_fragment(
    tr: Translator,
    fmt: &SchoolFormat,
    outcome: &str,
    name: Option<&str>,
    target: Option<&Place>,
    choices: &[Place],
    class_scanner: bool,
) -> ResultFragment {
    let (key, tone, is_final) = match outcome {
        "accepted" => ("scan-result-accepted", "ok", true),
        "already_recorded" | "already_taken" => ("scan-result-recorded", "warn", true),
        "choose" => ("scan-result-choose", "warn", false),
        "stale_choice" => ("scan-result-stale", "warn", false),
        "not_on_roster" => ("scan-result-not-on-roster", "err", true),
        "no_session" => ("scan-result-no-session", "err", true),
        "closed" | "expired" => ("scan-result-closed", "err", true),
        "disabled" => ("scan-result-disabled", "err", true),
        "not_authorised" => ("scan-result-not-authorised", "err", true),
        _ => ("scan-result-invalid", "err", true),
    };
    let detail = target
        .map(|t| [Some(t.group.clone()), t.room.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · "))
        .unwrap_or_default();
    let _ = class_scanner;
    ResultFragment {
        outcome: outcome.to_string(),
        tone,
        is_final,
        stop: outcome == "not_authorised",
        title: tr.t(key),
        name: name.unwrap_or_default().to_string(),
        detail,
        choices: choices
            .iter()
            .map(|c| ChoiceView {
                session_id: c.session_id.to_string(),
                group: c.group.clone(),
                teacher: c.teacher.clone().unwrap_or_default(),
                times: fmt.range_of(&fmt.time(c.starts_at), &fmt.time(c.ends_at)),
                room: c.room.clone().unwrap_or_default(),
            })
            .collect(),
        dismiss: tr.t("scan-choice-dismiss"),
        ready: if outcome == "accepted" { tr.t("scan-next-ready") } else { String::new() },
        choose_title: tr.t("scan-result-choose"),
        choose_body: tr.t("scan-choose-body"),
    }
}

// ---------------------------------------------------------------------------------------------
// The class scanner

/// What a scan after the class ended means (028 FR-027): said before capture, and past the leeway that no
/// arrival alert goes out. Empty inside the window. Delivery is never promised.
pub(crate) fn late_note(tr: &Translator, fmt: &SchoolFormat, alert_until: chrono::DateTime<chrono::Utc>, now: chrono::DateTime<chrono::Utc>) -> String {
    let closes_at = alert_until - domain::attendance::check_in::ARRIVAL_ALERT_LEEWAY;
    if now < closes_at {
        return String::new();
    }
    let key = if now > alert_until { "scan-late-no-alert" } else { "scan-late" };
    tr.t_args(key, &Args::new().str("time", fmt.time(closes_at)))
}

async fn session_page(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = id_of(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = &req.actor;
    let internal = |e: db::Error| auth.internal(e);
    let now = now_utc(&config);
    let scan = scans::session_scan(&req, session_id, now).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let title = crate::page::translator_for_actor(actor).t("scan-class-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let recent = recent_view(&req, scans::RecentScope::Register(session_id), now, tr, &fmt).await.map_err(internal)?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let register = school_path(&actor.school.slug, format_args!("/{}/sessions/{session_id}/register", actor.role.as_str()));
    let when = |at| Args::new().str("time", fmt.time(at));
    let blocked = if scan.cancelled {
        tr.t("scan-class-cancelled")
    } else if scan.submitted {
        tr.t("scan-class-submitted")
    } else if scan.open {
        String::new()
    } else if now < scan.opens_at {
        tr.t_args("scan-class-not-open", &when(scan.opens_at))
    } else {
        tr.t_args("scan-class-closed", &when(scan.closes_at))
    };
    let late = if blocked.is_empty() { late_note(&tr, &fmt, scan.arrival_alert_until, now) } else { String::new() };
    let root = school_path(&actor.school.slug, format_args!("/{}/sessions/{session_id}/scan", actor.role.as_str()));
    let room = scan.place.room.clone().filter(|r| !r.is_empty());
    let page = ScanPage {
        layout, tr, shell,
        title: format!("{} {}", tr.t("scan-class-title"), scan.place.group),
        subtitle: [Some(fmt.session_day(scan.session_date)), Some(fmt.range_of(&fmt.time(scan.place.starts_at), &fmt.time(scan.place.ends_at))), room]
            .into_iter().flatten().collect::<Vec<_>>().join(" · "),
        no_actions: Vec::new(),
        back_href: register.clone(),
        post_href: root.clone(),
        recent_href: format!("{root}/recent"),
        can_read_sheets: false,
        sheet_resolve_href: String::new(),
        sheets_base_href: String::new(),
        photo_i18n: String::new(),
        manual_href: if blocked.is_empty() { String::new() } else { register },
        manual_label: tr.t("scan-manual-fallback"),
        blocked,
        late,
        recent,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn session_recent(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = id_of(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let recent = recent_view(&req, scans::RecentScope::Register(session_id), now_utc(&config), tr, &fmt)
        .await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok(no_store(render(StatusCode::OK, &RecentFragment { recent: RecentView { oob: true, ..recent } }, &HeaderMap::new())?))
}

async fn session_scan(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = id_of(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() && req.actor.role != domain::Role::Teacher {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let form = Form::parse(&body);
    let code_text = card_text(&form, &auth)?;
    let school = req.actor.school_id;
    let secret = &services.settings.check_in_secret;
    let now_ms = (config.now_ms)();
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let scan = Scan {
        scan_id: form_id(&form, "scan_id", &auth)?,
        session_id,
        code_text: &code_text,
        student: crate::check_in::card_student(secret, school, &code_text),
        available: !secret.is_empty(),
        now: now_utc(&config),
        register_id: uuid_v7(now_ms),
        mark_id: uuid_v7(now_ms),
        attempt_id: uuid_v7(now_ms),
        outbox_id: uuid_v7(now_ms),
    };
    let receipt = match scans::scan(&req, &scan).await {
        Ok(receipt) => receipt,
        Err(Refusal::ScanIdReused) => return Err(auth.problem(ProblemCode::ScanIdReused)),
        // The operator lost the register (cover ended, not their class): stop the camera, show it.
        Err(Refusal::Register(db::registers::Refusal::Forbidden | db::registers::Refusal::CoverAccessEnded | db::registers::Refusal::NotFound)) => {
            let fragment = result_fragment(tr, &fmt, "not_authorised", None, None, &[], true);
            return Ok(no_store(render(StatusCode::OK, &fragment, &HeaderMap::new())?));
        }
        Err(Refusal::Register(r)) => return Err(map_register_refusal(r, &auth)),
    };
    let fragment = result_fragment(tr, &fmt, &receipt.outcome, receipt.student_name.as_deref(), None, &[], true);
    req.commit().await.map_err(|e| auth.internal(e))?;
    if let (Some(Extension(queue)), Some(id)) = (queue, receipt.outbox_id) {
        let _ = enqueue_events(&db, queue.as_ref(), school, &[id], now_ms).await;
    }
    Ok(no_store(render(StatusCode::OK, &fragment, &HeaderMap::new())?))
}
