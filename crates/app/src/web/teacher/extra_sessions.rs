//! The exceptional extra session, the teacher's web pages (feature 039 T026, T027, T054, T056;
//! contracts/web-routes.md "Teacher"; FR-001, FR-004, FR-006, FR-011 to FR-015, FR-025 to FR-027, FR-035).
//!
//! `GET /s/{slug}/teacher/extra-sessions/new?group=&date=` is the add form: the group list is the groups
//! assigned to her on the chosen date, and a `group` from her group page is prefilled and locked. The
//! availability check sits under the room field and is re-run by htmx (`POST …/check`, `change delay:300ms`),
//! redacted for a teacher (no room holder, only her own pupils). `POST …/extra-sessions` saves: the database
//! re-runs the check, a block comes back on its field with every value kept, and a saved session returns to
//! «جدولي» with the banner «أُضيفت الحصة، وأُبلغت الإدارة.». `…/{id}/edit`, `POST …/{id}` and `…/{id}/cancel`
//! change or cancel a session she added, before it starts (the database decides).
//!
//! The form, the check fragment and the history block are shared with the direction's pages
//! (`crate::web::office::extra_sessions`). Every write is `db::extra_sessions::*`; nothing here logs a
//! reason, a note or a name.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{NaiveDate, NaiveTime};
use db::context::Request;
use db::extra_sessions::check::Input;
use db::extra_sessions::{Refusal, add, edit, list, types};
use domain::extra_sessions::Channel;
use domain::extra_sessions::check::Viewer;
use domain::{Action, Role};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::extra_sessions::{self as xs, CheckLine, HistoryLine};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, may, translator_for_actor};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::HeaderAction;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let t = "/s/{slug}/{role}/extra-sessions";
    Router::new()
        .route(t, post(save))
        .route(&format!("{t}/new"), get(new_form))
        .route(&format!("{t}/check"), post(check))
        .route(&format!("{t}/{{id}}/edit"), get(edit_form))
        .route(&format!("{t}/{{id}}"), post(save_edit))
        .route(&format!("{t}/{{id}}/cancel"), post(cancel))
}

fn teacher_only(auth: &Auth, params: &HashMap<String, String>) -> Result<(), Problem> {
    if params.get("role").and_then(|r| Role::parse(r)) == Some(Role::Teacher) { Ok(()) } else { Err(auth.problem(ProblemCode::NotFound)) }
}

fn id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

// ---------------------------------------------------------------------------------------------
// The form and the check fragment, shared with the direction's pages

/// Which form is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A teacher's add; `locked` when she came from a group page.
    TeacherNew { locked: bool },
    TeacherEdit(Uuid),
    /// The direction's add on 003's `sessions/new` page.
    OfficeNew,
    OfficeEdit(Uuid),
}

impl Mode {
    pub(crate) fn office(self) -> bool {
        matches!(self, Mode::OfficeNew | Mode::OfficeEdit(_))
    }

    pub(crate) fn editing(self) -> Option<Uuid> {
        match self {
            Mode::TeacherEdit(id) | Mode::OfficeEdit(id) => Some(id),
            _ => None,
        }
    }
}

/// What was typed, as text: the form's own field names.
pub(crate) fn typed_of(f: &Form) -> xs::Form {
    xs::Form {
        group_id: f.text("group_id"),
        date: f.text("date"),
        start: f.text("start"),
        end: f.text("end"),
        teacher_id: f.text("teacher_id"),
        room_id: f.text("room_id"),
        type_id: f.text("type_id"),
        note: f.text("note"),
        reason: f.text("reason"),
        draft: f.text("draft") == "1",
    }
}

/// The values of the form and the messages next to its fields.
#[derive(Clone, Debug, Default)]
pub struct Values {
    values: BTreeMap<&'static str, String>,
    errors: BTreeMap<String, String>,
}

impl Values {
    fn of(typed: &xs::Form, errors: BTreeMap<String, String>) -> Values {
        let values = BTreeMap::from([
            ("group_id", typed.group_id.clone()),
            ("date", typed.date.clone()),
            ("start", typed.start.clone()),
            ("end", typed.end.clone()),
            ("type_id", typed.type_id.clone()),
            ("note", typed.note.clone()),
            ("reason", typed.reason.clone()),
        ]);
        Values { values, errors }
    }

    pub fn v(&self, field: &str) -> String {
        self.values.get(field).cloned().unwrap_or_default()
    }

    pub fn e(&self, field: &str) -> String {
        self.errors.get(field).cloned().unwrap_or_default()
    }
}

/// The part of the form the check re-renders: the teacher picker (direction only), the room, the check
/// lines and the free-room chips. One block, so a chip can set the room and re-run the check in one swap.
#[derive(Clone, Debug, Default)]
pub struct Where {
    pub action: String,
    pub office: bool,
    pub rooms: Vec<Choice>,
    pub room_value: String,
    pub room_error: String,
    /// Grouped free first, the others with why (FR-014), once a date and a time are known.
    pub grouped: bool,
    pub teachers_free: Vec<Choice>,
    pub teachers_busy: Vec<Choice>,
    pub teacher_value: String,
    pub teacher_error: String,
    pub no_teacher: String,
    pub ran: bool,
    pub blocked: bool,
    pub lines: Vec<CheckLine>,
    pub free_rooms: Vec<(String, String)>,
}

fn uuid(text: &str) -> Option<Uuid> {
    Uuid::parse_str(text.trim()).ok()
}

/// What the check needs, when the form holds it.
fn check_input(typed: &xs::Form, ignore: Option<Uuid>) -> Option<Input> {
    let group_id = uuid(&typed.group_id)?;
    let date = NaiveDate::parse_from_str(typed.date.trim(), "%Y-%m-%d").ok()?;
    let (start, end): (NaiveTime, NaiveTime) = (xs::time(&typed.start)?, xs::time(&typed.end)?);
    (start < end).then_some(Input { group_id, date, start, end, teacher_id: uuid(&typed.teacher_id), room_id: uuid(&typed.room_id), ignore })
}

/// Builds the check block for the actor: the rooms, the check (redacted for a teacher) and, for the
/// direction, the teacher picker. `ignore` is the session itself when it is edited.
pub(crate) async fn where_view(req: &Request<'_>, tr: Translator, action: String, typed: &xs::Form, ignore: Option<Uuid>, errors: &BTreeMap<String, String>) -> db::Result<Where> {
    let office = req.actor.role.is_office();
    let rooms = db::calendar::rooms::list(&req.tx, None, false).await?;
    let mut w = Where {
        action,
        office,
        rooms: std::iter::once(Choice::new("", tr.t("extra-room-none"))).chain(rooms.iter().map(|r| Choice::new(r.id.to_string(), r.name.clone()))).collect(),
        room_value: typed.room_id.trim().to_string(),
        room_error: errors.get("room_id").cloned().unwrap_or_default(),
        teacher_value: typed.teacher_id.trim().to_string(),
        teacher_error: errors.get("teacher_id").cloned().unwrap_or_default(),
        no_teacher: tr.t("changes-no-teacher"),
        ..Where::default()
    };
    let input = check_input(typed, ignore);
    if let Some(input) = input {
        let viewer = if office { Viewer::Office } else { Viewer::Teacher };
        match add::check_for(req, input).await {
            Ok(checked) => {
                let cv = xs::check_view(&checked, viewer, tr);
                w.ran = true;
                w.blocked = cv.blocked;
                w.free_rooms = cv.free_rooms.iter().map(|(id, name)| (id.to_string(), name.clone())).collect();
                w.lines = cv.lines;
            }
            Err(Refusal::Db(e)) => return Err(e),
            Err(Refusal::NotReachable) => {
                w.ran = true;
                w.blocked = true;
                w.lines = vec![CheckLine { kind: "not_reachable", severity: "block", field: "group", text: tr.t("extra-error-not-reachable"), pupils: Vec::new() }];
            }
            Err(_) => {}
        }
    }
    if office {
        let day = input.map(|i| (i.date, i.start, i.end));
        let on = match day {
            Some((d, _, _)) => d,
            None => db::timetable::today(req).await?,
        };
        let (start, end) = day.map_or((NaiveTime::MIN, NaiveTime::MIN), |(_, s, e)| (s, e));
        let choices = db::extra_sessions::check::teacher_choices(&req.tx, on, start, end, ignore).await?;
        w.grouped = day.is_some();
        for t in choices {
            if !w.grouped || t.free {
                w.teachers_free.push(Choice::new(t.staff_id.to_string(), t.name));
            } else {
                let why = tr.t(if t.why_not == Some("busy") { "extra-teacher-why-busy" } else { "extra-teacher-why-availability" });
                w.teachers_busy.push(Choice::new(t.staff_id.to_string(), format!("{} · {why}", t.name)));
            }
        }
    }
    Ok(w)
}

/// The check block alone, the answer to the htmx check.
#[derive(Template)]
#[template(source = "{% import \"extra_sessions/_where.html\" as wh %}{% call wh::where_block(w) %}{% endcall %}", ext = "html")]
pub(crate) struct WhereFragment {
    pub tr: Translator,
    pub w: Where,
}

/// The add and edit form, for a teacher and for the direction.
#[derive(Template)]
#[template(path = "extra_sessions/form.html")]
#[allow(dead_code)]
pub(crate) struct FormPage {
    pub layout: Layout,
    pub tr: Translator,
    pub shell: Shell,
    pub title: String,
    pub lead: String,
    pub no_actions: Vec<HeaderAction>,
    pub back_href: String,
    pub problem: Option<String>,
    pub action: String,
    pub session_id: String,
    pub group_locked: bool,
    pub group_label: String,
    pub group_hint: String,
    pub groups: Vec<Choice>,
    pub types: Vec<Choice>,
    pub values: Values,
    pub date_cfg: DateCfg,
    pub w: Where,
    pub footer: String,
    pub submit_label: String,
    /// The direction's add: «تأكيد التغيير» (live) and «حفظ المسودّة» (draft).
    pub office_new: bool,
    pub can_apply: bool,
    pub cancel_action: String,
    /// An edit: the session's history (T056), the teacher's view of it until it starts.
    pub history: Vec<HistoryLine>,
}

/// The teacher's «جدولي».
pub(crate) fn schedule_path(actor: &db::context::Actor) -> String {
    school_path(&actor.school.slug, "/teacher/schedule")
}

fn office_root(actor: &db::context::Actor) -> String {
    crate::web::office::sessions::office_root(actor)
}

/// Builds the form page. `typed` is what to show; `errors` the messages next to the fields.
pub(crate) async fn form_page(req: &Request<'_>, auth: &Auth, mode: Mode, typed: &xs::Form, errors: BTreeMap<String, String>, problem: Option<String>) -> Result<FormPage, Problem> {
    let actor = &req.actor;
    let tr0 = translator_for_actor(actor);
    let title = tr0.t(if mode.editing().is_some() { "extra-edit-title" } else { "extra-add-action" });
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let internal = |e: db::Error| auth.internal(e);
    let today = db::timetable::today(req).await.map_err(internal)?;
    let on = NaiveDate::parse_from_str(typed.date.trim(), "%Y-%m-%d").unwrap_or(today);
    let teacher_base = school_path(&actor.school.slug, "/teacher/extra-sessions");
    let office_base = format!("{}/extra-sessions", office_root(actor));
    let base = if mode.office() { &office_base } else { &teacher_base };

    // The groups: a teacher's on the chosen date (FR-004), every open group for the direction.
    let query = db::groups::GroupQuery { taught_by_person: (!mode.office()).then_some(actor.person_id), limit: 300, ..Default::default() };
    let rows = db::groups::list(&req.tx, &query, if mode.office() { today } else { on }).await.map_err(internal)?;
    let mut groups = vec![Choice::new("", tr.t("changes-choose-group"))];
    groups.extend(rows.iter().filter(|g| !g.archived).map(|g| Choice::new(g.id.to_string(), if mode.office() { format!("{} · {}", g.label, g.period_label()) } else { g.label.clone() })));
    let group_locked = matches!(mode, Mode::TeacherNew { locked: true }) || mode.editing().is_some();
    let mut group_label = rows.iter().find(|g| g.id.to_string() == typed.group_id.trim()).map(|g| g.label.clone()).unwrap_or_default();
    if let Some(id) = mode.editing() {
        let row = list::get_for(req, id).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        group_label = row.group_label;
    } else if group_locked && group_label.is_empty() {
        // A group she does not teach on that date: nothing of it is shown (extra_group_not_reachable).
        return Err(auth.problem(ProblemCode::Forbidden));
    }

    // Active types; an edit keeps the session's own type even once it is hidden.
    let all = types::list(&req.tx, true).await.map_err(internal)?;
    let type_choices: Vec<Choice> = all.iter().filter(|t| t.active || t.id.to_string() == typed.type_id.trim()).map(|t| Choice::new(t.id.to_string(), xs::type_row_label(tr, t))).collect();
    let mut shown = typed.clone();
    if shown.type_id.trim().is_empty() {
        shown.type_id = type_choices.first().map(|c| c.value.clone()).unwrap_or_default();
    }

    let history = match mode.editing() {
        Some(id) => block(req, id, tr).await.map_err(internal)?.map(|b| b.history).unwrap_or_default(),
        None => Vec::new(),
    };
    let check_action = format!("{base}/check");
    let w = where_view(req, tr, check_action, &shown, mode.editing(), &errors).await.map_err(internal)?;
    let (action, back_href) = match mode {
        Mode::TeacherNew { .. } => (teacher_base.clone(), schedule_path(actor)),
        Mode::TeacherEdit(id) => (format!("{teacher_base}/{id}"), school_path(&actor.school.slug, format_args!("/teacher/sessions/{id}/register"))),
        Mode::OfficeNew => (format!("{}/sessions/new", office_root(actor)), office_base.clone()),
        Mode::OfficeEdit(id) => (format!("{office_base}/{id}"), office_base.clone()),
    };
    Ok(FormPage {
        layout,
        tr,
        shell,
        lead: tr.t("extra-form-lead"),
        no_actions: Vec::new(),
        back_href,
        problem,
        action,
        session_id: mode.editing().map(|id| id.to_string()).unwrap_or_default(),
        group_locked,
        group_label,
        group_hint: if mode.office() { String::new() } else { tr.t("extra-field-group-hint") },
        groups,
        types: type_choices,
        values: Values::of(&shown, errors),
        date_cfg: date_cfg(actor, tr),
        w,
        footer: tr.t(if mode.office() { "extra-form-footer-office" } else { "extra-form-footer-teacher" }),
        submit_label: tr.t(if mode.editing().is_some() { "extra-edit-submit" } else { "extra-submit" }),
        office_new: mode == Mode::OfficeNew,
        can_apply: mode == Mode::OfficeNew && may(actor, Action::PublishChanges),
        cancel_action: mode.editing().map(|id| format!("{base}/{id}/cancel")).unwrap_or_default(),
        history,
        title,
    })
}

/// A refusal as the page shows it: the status, the messages next to the fields and the banner.
pub(crate) struct Shown {
    pub status: StatusCode,
    pub errors: BTreeMap<String, String>,
    pub banner: String,
}

/// The form field of a refusal's field.
fn form_field(field: &str) -> &str {
    match field {
        "start_time" | "time" => "start",
        "end_time" => "end",
        "session_date" => "date",
        "room" => "room_id",
        "teacher" => "teacher_id",
        "group" => "group_id",
        other => other,
    }
}

/// Field errors of the form's own parse.
pub(crate) fn shown_fields(errors: xs::Errors, tr: Translator) -> Shown {
    Shown {
        status: StatusCode::UNPROCESSABLE_ENTITY,
        errors: errors.iter().map(|(f, k)| (form_field(f).to_string(), tr.t(k))).collect(),
        banner: tr.t("problem-validation-failed"),
    }
}

/// A db refusal on the page. 403 and 404 are the error pages (nothing revealed); a block stays on its
/// field (the room's and the teacher's are the check block right under them).
pub(crate) fn shown_refusal(r: Refusal, viewer: Viewer, tr: Translator, auth: &Auth) -> Result<Shown, Problem> {
    let f = xs::failure(r, viewer, tr).map_err(|e| auth.internal(e))?;
    match f.status {
        403 => return Err(auth.problem(ProblemCode::Forbidden)),
        404 => return Err(auth.problem(ProblemCode::NotFound)),
        _ => {}
    }
    let mut errors: BTreeMap<String, String> = f.fields.iter().map(|(k, key)| (form_field(k).to_string(), tr.t(key))).collect();
    if let Some(cv) = &f.check {
        for l in cv.lines.iter().filter(|l| l.severity == "block" && !matches!(l.field, "room" | "teacher")) {
            errors.entry(form_field(l.field).to_string()).or_insert_with(|| l.text.clone());
        }
    }
    Ok(Shown { status: StatusCode::from_u16(f.status).unwrap_or(StatusCode::CONFLICT), errors, banner: f.title })
}

/// What an edit form asks (`teacher`: the direction may change the teacher).
pub(crate) fn change_of(new: &db::extra_sessions::add::NewExtra, teacher: bool) -> edit::Change {
    edit::Change {
        date: Some(new.date),
        start: Some(new.start),
        end: Some(new.end),
        room_id: Some(new.room_id),
        teacher_id: if teacher { new.teacher_id } else { None },
        type_id: Some(new.type_id),
        note: Some(new.note.clone()),
        reason: new.reason.clone(),
    }
}

/// The form of an existing session, prefilled.
pub(crate) async fn typed_of_session(req: &Request<'_>, auth: &Auth, id: Uuid) -> Result<xs::Form, Problem> {
    let row = list::get_for(req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok(xs::Form {
        group_id: row.group_id.to_string(),
        date: row.date.to_string(),
        start: domain::timetable::format_time(row.start),
        end: domain::timetable::format_time(row.end),
        teacher_id: row.teacher_id.map(|t| t.to_string()).unwrap_or_default(),
        room_id: row.room_id.map(|t| t.to_string()).unwrap_or_default(),
        type_id: row.type_id.to_string(),
        note: row.note.unwrap_or_default(),
        reason: String::new(),
        draft: false,
    })
}

/// The problem banner of a session that can no longer change.
pub(crate) async fn not_editable(req: &Request<'_>, auth: &Auth, id: Uuid, tr: Translator) -> Result<Option<String>, Problem> {
    let row = list::get_for(req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let office = req.actor.role.is_office();
    Ok((!(row.open && (office || row.added_by == req.actor.membership_id))).then(|| tr.t("extra-error-not-editable")))
}

// ---------------------------------------------------------------------------------------------
// The history and the block of a dated session page (T056)

/// The extra-session facts of a dated session page: type, note, history and the actions the reader has.
pub struct Block {
    pub type_label: String,
    pub note: String,
    pub reason: String,
    pub history: Vec<HistoryLine>,
    pub edit_href: String,
    pub list_href: String,
}

/// The block of `session_id`, or `None` when it is no extra session the actor may read (a teacher reads
/// only the sessions she added, FR-036).
pub async fn block(req: &Request<'_>, session_id: Uuid, tr: Translator) -> db::Result<Option<Block>> {
    let Some(row) = list::get_for(req, session_id).await? else {
        return Ok(None);
    };
    let office = req.actor.role.is_office();
    let events = db::extra_sessions::events::history(&req.tx, session_id).await?;
    let fmt = &SchoolFormat::new(&req.actor.school, tr);
    let item = xs::item(row, tr, fmt, office, req.actor.membership_id);
    let (edit_href, list_href) = if office {
        let base = format!("{}/extra-sessions", office_root(&req.actor));
        (if item.editable { format!("{base}/{session_id}/edit") } else { String::new() }, format!("{base}/{session_id}"))
    } else {
        (if item.editable { school_path(&req.actor.school.slug, format_args!("/teacher/extra-sessions/{session_id}/edit")) } else { String::new() }, String::new())
    };
    Ok(Some(Block {
        type_label: item.type_label,
        note: item.row.note.clone().unwrap_or_default(),
        reason: item.row.reason.trim().to_string(),
        history: xs::history(events, tr, fmt),
        edit_href,
        list_href,
    }))
}

// ---------------------------------------------------------------------------------------------
// Handlers

async fn new_form(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let typed = xs::Form { group_id: query.get("group").cloned().unwrap_or_default(), date: query.get("date").cloned().unwrap_or_default(), ..xs::Form::default() };
    let mode = Mode::TeacherNew { locked: !typed.group_id.trim().is_empty() };
    let page = form_page(&req, &auth, mode, &typed, BTreeMap::new(), None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn check(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let f = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let tr = translator_for_actor(&req.actor);
    let action = school_path(&req.actor.school.slug, "/teacher/extra-sessions/check");
    let w = where_view(&req, tr, action, &typed_of(&f), uuid(&f.text("session_id")), &BTreeMap::new()).await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &WhereFragment { tr, w }, &HeaderMap::new())?))
}

async fn save(auth: Auth, State(config): State<Config>, queue: Queue, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let f = Form::parse(&body);
    let typed = typed_of(&f);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let tr = translator_for_actor(&req.actor);
    let refused = match xs::parse(&typed) {
        Err(errors) => shown_fields(errors, tr),
        Ok(new) => match add::add(&req, Channel::Web, &new).await {
            Ok(_) => {
                let to = format!("{}?week={}&notice=extra-added", schedule_path(&req.actor), new.date);
                let done = commit_for_announce(req, &auth).await?;
                drop(conn);
                announce_after(&db, &queue, done, (config.now_ms)()).await;
                return Ok(see_other(&to));
            }
            Err(r) => shown_refusal(r, Viewer::Teacher, tr, &auth)?,
        },
    };
    drop(req);
    let req = auth.begin(&mut conn).await?;
    let mode = Mode::TeacherNew { locked: f.text("locked") == "1" };
    let page = form_page(&req, &auth, mode, &typed, refused.errors, Some(refused.banner)).await?;
    Ok(no_store(render(refused.status, &page, &HeaderMap::new())?))
}

async fn edit_form(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let id = id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let typed = typed_of_session(&req, &auth, id).await?;
    let problem = not_editable(&req, &auth, id, translator_for_actor(&req.actor)).await?;
    let page = form_page(&req, &auth, Mode::TeacherEdit(id), &typed, BTreeMap::new(), problem).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn save_edit(auth: Auth, State(config): State<Config>, queue: Queue, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let id = id_of(&auth, &params)?;
    let f = Form::parse(&body);
    let typed = typed_of(&f);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let tr = translator_for_actor(&req.actor);
    let refused = match xs::parse(&typed) {
        Err(errors) => shown_fields(errors, tr),
        Ok(new) => match edit::edit(&req, Channel::Web, id, &change_of(&new, false)).await {
            Ok(()) => {
                let to = format!("{}?week={}&notice=extra-updated", schedule_path(&req.actor), new.date);
                let done = commit_for_announce(req, &auth).await?;
                drop(conn);
                announce_after(&db, &queue, done, (config.now_ms)()).await;
                return Ok(see_other(&to));
            }
            Err(r) => shown_refusal(r, Viewer::Teacher, tr, &auth)?,
        },
    };
    drop(req);
    let req = auth.begin(&mut conn).await?;
    let page = form_page(&req, &auth, Mode::TeacherEdit(id), &typed, refused.errors, Some(refused.banner)).await?;
    Ok(no_store(render(refused.status, &page, &HeaderMap::new())?))
}

async fn cancel(auth: Auth, State(config): State<Config>, queue: Queue, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let id = id_of(&auth, &params)?;
    let f = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let tr = translator_for_actor(&req.actor);
    let date = list::get_for(&req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?.date;
    let refused = match domain::extra_sessions::reason(Some(&f.text("reason"))) {
        Err(key) => Shown { status: StatusCode::UNPROCESSABLE_ENTITY, errors: BTreeMap::new(), banner: tr.t(key) },
        Ok(reason) => match edit::cancel(&req, Channel::Web, id, reason.as_deref()).await {
            Ok(()) => {
                let to = format!("{}?week={date}&notice=extra-cancelled", schedule_path(&req.actor));
                let done = commit_for_announce(req, &auth).await?;
                drop(conn);
                announce_after(&db, &queue, done, (config.now_ms)()).await;
                return Ok(see_other(&to));
            }
            Err(r) => shown_refusal(r, Viewer::Teacher, tr, &auth)?,
        },
    };
    drop(req);
    let req = auth.begin(&mut conn).await?;
    let typed = typed_of_session(&req, &auth, id).await?;
    let page = form_page(&req, &auth, Mode::TeacherEdit(id), &typed, refused.errors, Some(refused.banner)).await?;
    Ok(no_store(render(refused.status, &page, &HeaderMap::new())?))
}

/// The events queue, when the worker has one (the families' notice and the staff pushes).
pub(crate) type Queue = Option<Extension<crate::jobs::EventsQueue>>;

/// Commits a 039 write and returns what it queued (outbox rows, staff alerts). The caller drops its
/// connection, then calls [`announce_after`]: on Workers a second lease fails while the first is held.
pub(crate) async fn commit_for_announce(req: Request<'_>, auth: &Auth) -> Result<(uuid::Uuid, xs::Pending), Problem> {
    let school = req.actor.school_id;
    let pending = xs::pending(&req.tx).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok((school, pending))
}

/// Announces a committed 039 write (see [`commit_for_announce`]).
pub(crate) async fn announce_after(db: &Db, queue: &Queue, done: (uuid::Uuid, xs::Pending), now_ms: u64) {
    xs::announce(db, queue.as_ref().map(|q| &q.0), done.0, done.1, now_ms).await;
}

/// The banner of a notice a 039 write returns with (`?notice=`), for «جدولي» and the direction's list.
pub(crate) fn notice_text(tr: Translator, notice: Option<&String>) -> String {
    match notice.map(String::as_str) {
        Some("extra-added") => tr.t("extra-added-banner"),
        Some("extra-added-office") => tr.t("extra-added-banner-office"),
        Some("extra-draft") => tr.t("extra-draft-banner"),
        Some("extra-updated") => tr.t("extra-updated-banner"),
        Some("extra-cancelled") => tr.t("extra-cancelled-banner"),
        _ => String::new(),
    }
}

