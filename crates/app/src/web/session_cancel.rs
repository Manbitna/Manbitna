//! Cancelling a session from anywhere, on the web (038 FR-047 to FR-062; contracts/web-routes.md): the one
//! confirmation every entry point opens, restoring, calling the guardians afterwards, and the choice of a
//! date for a weekly slot. The rules and the writes are `crate::session_cancel`; a refusal comes back on the
//! same page with what was chosen.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::session_cancel::View;
use domain::session_cancel::{self as rules, Facts, Reason};
use domain::{Action, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, translator_for_actor, with_notice, with_return};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::session_cancel::{self as sc, Failure, Input};
use crate::ui::HeaderAction;
use crate::ui_forms::Choice;
use crate::web::presence::{CoverOption, cover_option};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let s = "/s/{slug}/{role}/sessions/{sessionId}";
    Router::new()
        .route(&format!("{s}/cancel"), get(show).post(confirm))
        .route(&format!("{s}/restore"), post(restore))
        .route(&format!("{s}/call-guardians"), get(show_call).post(send_call))
        .route("/s/{slug}/{role}/office/timetables/{id}/slots/{slot}/cancel", get(slot_dates))
}

type Queue = Option<Extension<crate::jobs::EventsQueue>>;

fn id_of(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params.get(name).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn session_href(req: &Request<'_>, id: Uuid) -> String {
    school_path(&req.actor.school.slug, format_args!("/{}/sessions/{id}/register", req.actor.role.as_str()))
}

#[derive(Template)]
#[template(path = "schedule/cancel_confirm.html")]
struct ConfirmPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    what: String,
    teacher: String,
    /// The form is shown: the action is possible now.
    open: bool,
    session_href: String,
    lead: String,
    action: String,
    /// Calling the guardians of a session already cancelled.
    calling: bool,
    cancellation_id: String,
    revision: String,
    reason_label: String,
    reason_error: String,
    reasons: Vec<Choice>,
    reason: &'static str,
    reason_text: String,
    call: Option<CoverOption>,
    call_ticked: bool,
    waiting_place: String,
    notice: Option<String>,
    notify_ticked: bool,
    guardians: String,
    note: String,
    note_kind: &'static str,
    submit: String,
}

/// What a refused form is shown again with.
struct Again<'a> {
    form: &'a Form,
    problem: String,
    reason_error: String,
}

/// 403 for anyone the action is never for: nothing of the session is read back to them.
fn concerned(auth: &Auth, req: &Request<'_>, f: Facts) -> Result<(), Problem> {
    if req.actor.role.is_office() || (req.actor.role == Role::Teacher && rules::may_cancel(f) != Err(rules::Refusal::Forbidden)) {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::SessionCancelForbidden))
    }
}

async fn build(req: &Request<'_>, auth: &Auth, id: Uuid, calling: bool, now_ms: u64, again: Option<Again<'_>>) -> Result<ConfirmPage, Problem> {
    let p = sc::preview(req, translator_for_actor(&req.actor), id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    concerned(auth, req, p.view.facts)?;
    let title_key = if calling { "session-cancel-call" } else { "session-cancel-action" };
    let (tr, layout, shell) = chrome(req, auth, &translator_for_actor(&req.actor).t(title_key)).await?;
    let ret = auth.return_to(&req.actor.school.slug);
    let shell = match &ret {
        Some(r) => shell.at(&r.nav_path),
        None => shell,
    };
    let here = session_href(req, id);
    let back_href = ret.map_or_else(|| here.clone(), |r| r.href);
    let f = p.view.facts;
    let required = !f.extra;
    let form = again.as_ref().map(|a| a.form);
    let chosen = match form {
        Some(f) => Reason::parse(&f.text("reason")),
        None => p.view.suggested(),
    };
    let open = if calling { p.can_call_after && p.pupils.is_some() } else { p.refusal.is_none() };
    let problem = again.as_ref().map(|a| a.problem.clone()).filter(|m| !m.is_empty()).or_else(|| match (calling, p.refusal) {
        (true, _) => (!open).then(|| tr.t("session-cancel-call-closed")),
        (false, r) => r.map(|r| tr.t(r.key())),
    });
    let why = if calling { sc::call_reason(&p.view) } else { chosen.map_or(domain::presence::Reason::SessionCancelled, Reason::presence) };
    let call = p.pupils.as_deref().map(|pupils| cover_option(tr, pupils, why));
    let nobody = call.as_ref().is_some_and(|c| !c.included);
    let call = call.filter(|c| c.included || calling);
    let (note, note_kind) = if calling || !open {
        (if calling && open && nobody { tr.t("session-cancel-call-none") } else { String::new() }, "info")
    } else if p.offer.alert_office {
        (tr.t("session-cancel-office-alert"), "warning")
    } else if f.ended {
        (tr.t("session-cancel-ended-note"), "info")
    } else if f.extra {
        (tr.t("session-cancel-extra-note"), "info")
    } else if !f.office {
        (tr.t("session-cancel-office-told"), "info")
    } else if nobody {
        // Said, so the direction does not look for the option (FR-012, FR-053).
        (tr.t("session-cancel-call-none"), "info")
    } else {
        (String::new(), "info")
    };
    let field = |name: &str| form.map(|f| f.text(name)).unwrap_or_default();
    let action =
        school_path(&req.actor.school.slug, format_args!("/{}/sessions/{id}/{}", req.actor.role.as_str(), if calling { "call-guardians" } else { "cancel" }));
    Ok(ConfirmPage {
        layout,
        tr,
        shell,
        title: tr.t(title_key),
        no_actions: Vec::new(),
        problem,
        what: p.label,
        teacher: p.view.teacher_name.clone().unwrap_or_default(),
        open,
        session_href: if back_href == here { here } else { with_return(&here, &back_href) },
        lead: tr.t(if calling { "session-cancel-call-lead" } else { "session-cancel-lead" }),
        action: with_return(&action, &back_href),
        back_href,
        calling,
        // The id is chosen when the page opens and kept through a refusal: two confirms write once (FR-061).
        cancellation_id: form.and_then(|f| Uuid::parse_str(&f.text("cancellation_id")).ok()).unwrap_or_else(|| uuid_v7(now_ms)).to_string(),
        revision: p.view.revision.clone(),
        reason_label: tr.t(if required { "session-cancel-why" } else { "session-cancel-why-optional" }),
        reason_error: again.map(|a| a.reason_error).unwrap_or_default(),
        reasons: Reason::ALL.into_iter().map(|r| Choice::new(r.code(), tr.t(r.key()))).collect(),
        reason: chosen.map_or("", Reason::code),
        reason_text: field("reason_text"),
        call,
        call_ticked: form.map_or(p.offer.call_ticked, |f| f.get("ask_guardians").is_some()),
        waiting_place: field("waiting_place"),
        notice: p.notice,
        notify_ticked: form.is_none_or(|f| f.get("notify").is_some()),
        guardians: tr.t_args("session-cancel-notify-count", &Args::new().num("count", p.view.guardians)),
        note,
        note_kind,
        submit: tr.t(if calling { "session-cancel-call-send" } else { "session-cancel-confirm" }),
    })
}

/// 200 for a page that offers the action, else the status of why it does not.
fn status_of(page: &ConfirmPage) -> StatusCode {
    if page.open { StatusCode::OK } else { StatusCode::CONFLICT }
}

async fn show(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    form_page(auth, config, params, db, false).await
}

async fn show_call(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    form_page(auth, config, params, db, true).await
}

async fn form_page(auth: Auth, config: Config, params: HashMap<String, String>, db: Db, calling: bool) -> Result<Response, Problem> {
    let id = id_of(&auth, &params, "sessionId")?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if calling && !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::SessionCancelCallForbidden));
    }
    let page = build(&req, &auth, id, calling, (config.now_ms)(), None).await?;
    Ok(no_store(render(status_of(&page), &page, &HeaderMap::new())?))
}

async fn confirm(
    auth: Auth,
    State(config): State<Config>,
    queue: Queue,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&auth, &params, "sessionId")?;
    let form = Form::parse(&body);
    let now_ms = (config.now_ms)();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let view = db::session_cancel::view(&req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    // A second tap on a session already cancelled is answered by the write itself (FR-061).
    concerned(&auth, &req, view.facts)?;
    let reason = match rules::reason(!view.facts.extra, form.get("reason"), form.get("reason_text")) {
        Ok(r) => r,
        Err(key) => {
            let page = build(&req, &auth, id, false, now_ms, Some(Again { form: &form, problem: String::new(), reason_error: tr.t(key) })).await?;
            return Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?));
        }
    };
    let place = form.optional("waiting_place");
    let input = Input {
        id: Uuid::parse_str(&form.text("cancellation_id")).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        revision: form.get("revision").unwrap_or_default(),
        channel: crate::extra_sessions::channel(&auth.path, headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok())),
        reason,
        notify_families: form.get("notify").is_some(),
        call_guardians: form.get("ask_guardians").is_some(),
        waiting_place: place.as_deref(),
        now_ms,
    };
    match sc::cancel(&req, id, input).await {
        Ok(sent) => {
            let to = sent.group.as_ref().map_or_else(|| landing(&req, &auth, id, "session-cancel-done"), |g| tracking(&req, g.group_id));
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            sc::announce(&db, queue.as_ref().map(|q| &q.0), school, sent, now_ms).await;
            Ok(see_other(&to))
        }
        Err(e) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            again(&auth, &mut conn, id, false, now_ms, &form, e).await
        }
    }
}

/// The guardians' answers, once they were called.
fn tracking(req: &Request<'_>, group: Uuid) -> String {
    school_path(&req.actor.school.slug, format_args!("/{}/presence/groups/{group}", req.actor.role.as_str()))
}

/// The session's own page, which says what happened and offers what comes next; its back link keeps the
/// list it was opened from, filters included.
fn landing(req: &Request<'_>, auth: &Auth, id: Uuid, notice: &str) -> String {
    let to = format!("{}?notice={notice}", session_href(req, id));
    match auth.return_to(&req.actor.school.slug) {
        // Started from the cover desk or an absence: back there (004 FR-041).
        // And from the week, where a lesson is cancelled once (064 FR-013).
        Some(r) if ["/cover", "/absences/"].iter().any(|p| r.nav_path.contains(p)) || r.nav_path.ends_with("/office/timetables") => with_notice(&r.href, notice),
        Some(r) => with_return(&to, &r.href),
        None => to,
    }
}

/// The refused form, read again from the database, with the reason of the refusal.
async fn again(auth: &Auth, conn: &mut crate::http::Lease, id: Uuid, calling: bool, now_ms: u64, form: &Form, failure: Failure) -> Result<Response, Problem> {
    let code = failure.code().map_err(|e| auth.internal(e))?;
    if matches!(code, ProblemCode::NotFound | ProblemCode::SessionCancelForbidden | ProblemCode::SessionCancelCallForbidden) {
        return Err(auth.problem(code));
    }
    let req = auth.begin(conn).await?;
    let problem = translator_for_actor(&req.actor).t(code.title_key());
    let page = build(&req, auth, id, calling, now_ms, Some(Again { form, problem, reason_error: String::new() })).await?;
    Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
}

async fn send_call(
    auth: Auth,
    State(config): State<Config>,
    queue: Queue,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&auth, &params, "sessionId")?;
    let form = Form::parse(&body);
    let now_ms = (config.now_ms)();
    let place = form.optional("waiting_place");
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    match sc::call_guardians(&req, id, place.as_deref(), now_ms).await {
        Ok(sent) => {
            let to = sent.group.as_ref().map_or_else(|| landing(&req, &auth, id, "session-cancel-call-none"), |g| tracking(&req, g.group_id));
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            sc::announce(&db, queue.as_ref().map(|q| &q.0), school, sent, now_ms).await;
            Ok(see_other(&to))
        }
        Err(e) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            again(&auth, &mut conn, id, true, now_ms, &form, e).await
        }
    }
}

async fn restore(
    auth: Auth,
    State(config): State<Config>,
    queue: Queue,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let id = id_of(&auth, &params, "sessionId")?;
    let now_ms = (config.now_ms)();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let channel = crate::extra_sessions::channel(&auth.path, headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()));
    match sc::restore(&req, id, channel).await {
        Ok(sent) => {
            let to = landing(&req, &auth, id, "session-restore-done");
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            sc::announce(&db, queue.as_ref().map(|q| &q.0), school, sent, now_ms).await;
            Ok(see_other(&to))
        }
        // The session's page shows the state it is in now, and why it was not restored.
        Err(Failure::Cancel(db::session_cancel::Refusal::Clash)) => Ok(see_other(&landing(&req, &auth, id, "session-restore-clash"))),
        Err(e) => match e.code().map_err(|e| auth.internal(e))? {
            ProblemCode::SessionStarted | ProblemCode::SessionNotEditable => Ok(see_other(&landing(&req, &auth, id, "session-cancel-refused-closed"))),
            code => Err(auth.problem(code)),
        },
    }
}

/// The notices a write of this module returns with, and how they look; anything else is not ours.
pub(crate) fn notice(tr: Translator, query: &HashMap<String, String>) -> Option<(&'static str, String)> {
    let key = query.get("notice")?.as_str();
    let kind = match key {
        "session-cancel-done" | "session-restore-done" => "success",
        "session-restore-clash" | "session-cancel-refused-closed" => "error",
        "session-cancel-call-none" => "info",
        _ => return None,
    };
    Some((kind, tr.t(key)))
}

/// What a session's own page offers (FR-052, FR-057, FR-059) and why it offers no cancellation.
#[derive(Clone, Debug, Default)]
pub struct SessionActions {
    pub cancel_href: String,
    pub call_href: String,
    pub restore_action: String,
    /// «تسجيل غياب المعلّم», after a cancellation for the teacher's absence with none recorded (FR-050).
    pub absence_href: String,
    /// The group request still open although the session takes place again (FR-059).
    pub request_href: String,
    /// The answers of the guardians called for a session that is still cancelled.
    pub answers_href: String,
    pub why_not: String,
}

pub(crate) fn actions(auth: &Auth, req: &Request<'_>, tr: Translator, v: &View) -> SessionActions {
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let base = format!("{root}/sessions/{}", v.session_id);
    let back = auth.return_to(&req.actor.school.slug).map(|r| r.href).unwrap_or_default();
    let refusal = rules::may_cancel(v.facts).err();
    let office = req.actor.role.is_office();
    let for_absence = v.last.as_ref().is_some_and(|l| l.reason == Some(Reason::TeacherAbsence)) && v.absence_id.is_none();
    SessionActions {
        cancel_href: if refusal.is_none() { with_return(&format!("{base}/cancel"), &back) } else { String::new() },
        call_href: if rules::may_call_after(v.facts) { with_return(&format!("{base}/call-guardians"), &back) } else { String::new() },
        restore_action: if rules::may_restore(v.facts) { with_return(&format!("{base}/restore"), &back) } else { String::new() },
        absence_href: match v.teacher_id {
            Some(t) if office && for_absence => {
                format!("{root}/absences/new?staff={t}&date={}", v.date)
            }
            _ => String::new(),
        },
        request_href: match v.open_group {
            Some(g) if office && !v.facts.cancelled => tracking(req, g),
            _ => String::new(),
        },
        answers_href: match v.open_group {
            Some(g) if office && v.facts.cancelled => tracking(req, g),
            _ => String::new(),
        },
        // A cancelled session's page says so already; a colleague's session offers a teacher nothing.
        why_not: match refusal {
            Some(rules::Refusal::HasMarks | rules::Refusal::Started) => refusal.map(|r| tr.t(r.key())).unwrap_or_default(),
            _ => String::new(),
        },
    }
}

#[derive(Template)]
#[template(path = "schedule/cancel_slot.html")]
struct SlotPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    what: String,
    action: String,
    dates: Vec<Choice>,
    first: String,
}

async fn slot_dates(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let (timetable, slot) = (id_of(&auth, &params, "id")?, id_of(&auth, &params, "slot")?);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSessionChanges)?;
    let slug = &req.actor.school.slug;
    let root = school_path(slug, format_args!("/{}/office/timetables/{timetable}", req.actor.role.as_str()));
    let back_href = auth.return_to(slug).map_or_else(|| root.clone(), |r| r.href);
    if let Some(session) = query.get("session").and_then(|s| Uuid::parse_str(s).ok()) {
        return Ok(see_other(&with_return(&sc::cancel_href(&req.actor, session), &back_href)));
    }
    // A draft timetable offers no cancellation (FR-051).
    let coming =
        db::session_cancel::coming_of_slot(&req, timetable, slot).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let title = translator_for_actor(&req.actor).t("session-cancel-slot-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let page = SlotPage {
        layout,
        tr,
        shell: shell.at(&root),
        what: coming.first().map(|c| c.group_label.clone()).unwrap_or_else(|| title.clone()),
        title,
        no_actions: Vec::new(),
        back_href,
        action: format!("{root}/slots/{slot}/cancel"),
        first: coming.first().map(|c| c.session_id.to_string()).unwrap_or_default(),
        dates: coming.iter().map(|c| Choice::new(c.session_id.to_string(), sc::label(&fmt, &c.group_label, c.date, c.start, c.end))).collect(),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
