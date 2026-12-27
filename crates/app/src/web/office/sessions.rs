//! The sessions of a period and the dialogs that draft a one-off change (feature 003 US5 T100;
//! contracts/web-routes.md "One-off changes"; FR-014, FR-015).
//!
//! `GET …/office/sessions` lists a day or a week with the status chips, the filters and a "تعديل" link on each
//! session that can still change. `…/sessions/{id}/change` is the change dialog as a page (it works without
//! JavaScript): room, time, teacher, cancel or restore, with a required reason. `…/sessions/new` drafts an extra
//! one-off session. A change is only a **draft**: it touches no session until it is published from the
//! drafts-to-publish page (`changes.rs`). Every page here is the office's; a teacher, a student and a guardian
//! get the 403 page.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::timetable::reads::{Filter, SessionView};
use domain::Action;
use domain::calendar::{exclusive_end, parse_date};
use i18n::Translator;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::calendar::Refused;
use crate::changes::{self, ChangeForm};
use crate::data_view::{DataView, Fragment, ListDef, ListState, ViewTab};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::queue::{self, Item};
use crate::render::SchoolFormat;
use crate::schedule::{self, Row};
use crate::timetable::Failed;
use crate::ui::HeaderAction;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::office::session_list;
use crate::web::office::staff::FormView;
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{no_store, render, see_other};

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, $action)?;
    };
}
pub(crate) use begin;

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{o}/sessions"), get(list))
        .route(&format!("{o}/sessions/print"), axum::routing::post(print))
        .route(&format!("{o}/sessions/week"), get(week))
        // 039 exceptional session: the add page takes the type, the note, the optional reason and the live check.
        .route(&format!("{o}/sessions/new"), get(super::extra_sessions::new_form).post(super::extra_sessions::create))
        .route(&format!("{o}/sessions/{{id}}"), get(detail))
        .route(&format!("{o}/sessions/{{id}}/change"), get(change_form))
        .route(&format!("{o}/sessions/{{id}}/changes"), axum::routing::post(draft_change))
        .route(&format!("{o}/sessions/{{id}}/apply"), axum::routing::post(apply))
}

#[derive(Template)]
#[template(path = "office/sessions_week.html")]
#[allow(dead_code)]
struct SessionsWeekPage {
    layout: Layout, tr: Translator, shell: Shell, title: String,
    no_actions: Vec<HeaderAction>, back_href: String, grid: crate::ui::WeekGrid,
}

async fn week(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("sessions-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
    let root = office_root(actor);
    let base = format!("{root}/sessions/week");
    let w = crate::web::teacher::schedule::window(actor, tr, today, query.get("week").map(String::as_str), &base);
    let views = db::timetable::reads::office_sessions(&req.tx, w.from, w.to, &Filter::default()).await.map_err(|e| auth.internal(e))?;
    let calendar = db::timetable::reads::week_calendar(&req, db::timetable::reads::CalendarViewer::Office, w.from, w.to, None).await.map_err(|e| auth.internal(e))?;
    let grid = schedule::week_grid_with_holidays(&views, &calendar, w.from, today, query.get("day").map(String::as_str), &base, tr, &fmt, |v| crate::page::with_return(&school_path(&actor.school.slug, format_args!("/{}/sessions/{}/register", actor.role.as_str(), v.id)), &format!("{base}?week={}", w.from)).into(), true);
    let page = SessionsWeekPage { layout, tr, shell, title, no_actions: Vec::new(), back_href: format!("{root}/sessions"), grid };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

#[derive(Template)]
#[template(path = "office/session_detail.html")]
#[allow(dead_code)]
struct SessionDetailPage {
    layout: Layout, tr: Translator, shell: Shell, title: String, no_actions: Vec<HeaderAction>,
    back_href: String, date: String, row: Row, group_href: String, teacher_href: String, room_href: String,
    /// 039 T056: the extra session's type, note, reason and history.
    extra: Option<crate::web::teacher::extra_sessions::Block>,
}

async fn detail(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let id = id_of(&params, "id", &auth)?;
    let view = db::timetable::reads::office_session(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("wg-session-details");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let root = office_root(actor);
    let date = fmt.date(view.date);
    let group_href = format!("{root}/groups/{}/timetable?week={}", view.group_id, view.date);
    let teacher_href = view.teacher_id.map_or_else(String::new, |id| format!("{root}/staff/{id}/timetable?week={}", view.date));
    let room_href = view.room_id.map_or_else(String::new, |id| format!("{root}/rooms/{id}?week={}", view.date));
    let row = schedule::row(&view, tr, &fmt, &format!("{root}/sessions/{id}/change"));
    let extra = if view.extra { crate::web::teacher::extra_sessions::block(&req, id, tr).await.map_err(|e| auth.internal(e))? } else { None };
    let page = SessionDetailPage { layout, tr, shell, title, no_actions: Vec::new(), back_href: format!("{root}/sessions/week?week={}", view.date), date, row, group_href, teacher_href, room_href, extra };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Helpers shared with the other office pages of this story

pub(crate) fn office_root(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office", actor.role.as_str()))
}

pub(crate) fn id_of(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params.get(key).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// A refusal as the status, the messages next to fields and a banner.
pub(crate) struct Shown {
    pub status: StatusCode,
    pub errors: BTreeMap<String, String>,
    pub banner: String,
}

pub(crate) fn shown(failed: Failed, tr: Translator, auth: &Auth) -> Result<Shown, Problem> {
    let mut s = Shown { status: StatusCode::UNPROCESSABLE_ENTITY, errors: BTreeMap::new(), banner: String::new() };
    match failed {
        Failed::Refused(Refused::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Failed::Refused(Refused::Internal(cause)) => return Err(auth.internal(cause)),
        Failed::Refused(Refused::Invalid(errors)) => {
            s.banner = tr.t("problem-validation-failed");
            s.errors = errors.iter().map(|(f, k)| ((*f).to_string(), tr.t(k))).collect();
        }
        Failed::Refused(Refused::Code { code, field }) => {
            s.status = code.status();
            s.banner = tr.t(code.title_key());
            if let Some(field) = field {
                s.errors.insert(field.to_string(), tr.t(code.title_key()));
            }
        }
        Failed::Clash(_) => {
            s.status = ProblemCode::SlotClash.status();
            s.banner = tr.t(ProblemCode::SlotClash.title_key());
        }
        Failed::Blocked(_) | Failed::Orphans(_) => {
            s.status = ProblemCode::PublicationBlocked.status();
            s.banner = tr.t(ProblemCode::PublicationBlocked.title_key());
        }
    }
    Ok(s)
}

/// A blank first option, then one per value.
fn with_blank(label: String, rest: Vec<Choice>) -> Vec<Choice> {
    let mut all = vec![Choice::new("", label)];
    all.extend(rest);
    all
}

struct Choices {
    groups: Vec<Choice>,
    teachers: Vec<Choice>,
    rooms: Vec<Choice>,
}

async fn load_choices(req: &Request<'_>, today: NaiveDate, on: NaiveDate, blank: [String; 3]) -> db::Result<Choices> {
    let groups = db::groups::list(&req.tx, &db::groups::GroupQuery { limit: 300, ..Default::default() }, today).await?;
    let teachers = db::staff::directory::list(
        &req.tx,
        &db::staff::Query { q: None, kind: None, directory: None, active_on: Some(on.max(today)), limit: 300, offset: 0 },
        today,
    )
    .await?;
    let rooms = db::calendar::rooms::list(&req.tx, None, false).await?;
    let [bg, bt, br] = blank;
    Ok(Choices {
        groups: with_blank(bg, groups.iter().filter(|g| !g.archived).map(|g| Choice::new(g.id.to_string(), format!("{} · {}", g.label, g.period_label()))).collect()),
        teachers: with_blank(bt, teachers.iter().map(|t| Choice::new(t.id.to_string(), t.name())).collect()),
        rooms: with_blank(br, rooms.iter().map(|r| Choice::new(r.id.to_string(), r.name.clone())).collect()),
    })
}

// ---------------------------------------------------------------------------------------------
// The list

#[derive(Template)]
#[template(path = "office/today.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    date_label: String,
    /// The entrances of today, when the list shows today: `None` hides them, empty means no scanner.
    recent_href: Option<String>,
    notice: Option<String>,
    banners: Vec<String>,
    list: DataView,
}

const SORTS: [&str; 3] = ["time", "group", "teacher"];
const DEF: ListDef<'static> = ListDef {
    views: &["all", "late", "noteacher", "cancelled"],
    filters: &["from", "from_to", "group", "teacher", "room", "status"],
    // 027's address asked for cancelled sessions with a status; it is the view now.
    aliases: &[("status", "cancelled", "view", "cancelled")],
};
const STATUSES: [&str; 4] = ["scheduled", "changed", "cancelled", "taught"];

/// The list's state. The day list of 003 named its one day `date`; its links keep working (051 FR-021).
fn state_of<'p>(pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    ListState::parse(DEF, pairs.into_iter().map(|(k, v)| (if k == "date" { "from" } else { k }, v)))
}

/// What the list shows besides its rows.
struct Days {
    choices: Vec<Item>,
    banners: Vec<String>,
    from: NaiveDate,
    today: NaiveDate,
    /// The list shows `from` alone.
    single: bool,
}

/// The sessions of the state's days (today alone until the office asks for more, at most 31) as list
/// items, one item per filter choice for the bar, and the days' holiday banners.
async fn items(
    req: &Request<'_>,
    config: &Config,
    tr: Translator,
    state: &ListState,
) -> db::Result<(Vec<Item>, Days)> {
    let actor = &req.actor;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::timetable::today(req).await?;
    let from = parse_date(state.filter("from")).ok().unwrap_or(today);
    let to = parse_date(state.filter("from_to"))
        .ok()
        .map(exclusive_end)
        .filter(|to| *to > from)
        .unwrap_or(from + chrono::Duration::days(1))
        .min(from + chrono::Duration::days(31));
    let id = |name: &str| Uuid::parse_str(state.filter(name)).ok();
    let filter = Filter {
        group_id: id("group"),
        teacher_id: id("teacher"),
        room_id: id("room"),
        status: Some(state.filter("status"))
            .filter(|s| STATUSES.contains(s))
            .map(str::to_string),
    };
    let views = db::timetable::reads::office_sessions(&req.tx, from, to, &filter).await?;
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let now = crate::web::attendance_ui::now_utc(config);
    let registers =
        schedule::RegisterIndex::new(&db::registers::day_states(&req.tx, from, to, now).await?);
    let here = state.href(&format!("{root}/office/today"));
    let single = to == from + chrono::Duration::days(1);
    // A cancelled session offers its guardians' replies (038 FR-022): read for one day.
    let replies = match single {
        true => crate::web::presence::today(req, tr, from).await?.map(|p| p.by_session).unwrap_or_default(),
        false => HashMap::default(),
    };
    let links = session_list::Links {
        root: &root,
        here: &here,
    };
    let now_local = fmt.local(now);
    let items = views
        .iter()
        .filter(|v| !v.is_holiday())
        .map(|v| session_list::item(v, tr, &fmt, &links, registers.of(v), now_local, replies.get(&v.id)))
        .collect();
    let banners = schedule::days(&views, from, to, today, tr, &fmt, |_: &SessionView| {
        String::new()
    })
    .into_iter()
    .filter_map(|d| d.banner.map(|b| format!("{} · {b}", d.label)))
    .collect();
    let choices = load_choices(
        req,
        today,
        from,
        [String::new(), String::new(), String::new()],
    )
    .await?;
    let choice = |name: &'static str, list: Vec<Choice>| {
        list.into_iter()
            .filter(|c| !c.value.is_empty())
            .map(move |c| Item {
                filters: vec![(name, c.value, c.label)],
                ..Item::default()
            })
    };
    let choices = choice("group", choices.groups)
        .chain(choice("teacher", choices.teachers))
        .chain(choice("room", choices.rooms))
        .chain(STATUSES.iter().map(|s| Item {
            filters: vec![(
                "status",
                s.to_string(),
                tr.t(&format!("session-status-{s}")),
            )],
            ..Item::default()
        }))
        .collect();
    Ok((items, Days { choices, banners, from, today, single }))
}

/// The filters the SQL applied are not applied a second time over the rows.
fn data_view(
    tr: Translator,
    fmt: &SchoolFormat,
    state: &ListState,
    base: String,
    items: &[Item],
    choices: &[Item],
) -> DataView {
    let spec = session_list::day_spec(tr, base);
    let mut all = queue::kept(state, items);
    queue::sorted(fmt, state, &spec, &mut all);
    let offset = usize::try_from(state.offset()).unwrap_or(0).min(all.len());
    let page = all.iter().skip(offset).take(queue::PAGE).copied().collect();
    let paged = queue::Paged {
        offset,
        total: all.len(),
        counts: queue::counts(state, items, &spec.views),
    };
    queue::view_of(tr, fmt, state, &spec, page, paged, choices)
}

/// «اليوم»: the day's sessions, or up to 31 days of them (051 FR-009). Served at `office/today` and at
/// `office/sessions`, the address of the session search it absorbed.
pub(super) async fn list(
    auth: Auth,
    headers: HeaderMap,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let state = state_of(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (items, days) = items(&req, &config, tr, &state).await.map_err(internal)?;
    let root = office_root(actor);
    let mut list = data_view(tr, &fmt, &state, format!("{root}/today"), &items, &days.choices);
    // The extra sessions are a list of their own under the same tab (051 R3).
    list.views.push(ViewTab { label: tr.t("ops-tab-extra-sessions"), href: format!("{root}/extra-sessions"), ..ViewTab::default() });
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(
            StatusCode::OK,
            &Fragment { v: list },
            &headers,
        )?));
    }
    let title = tr.t("place-today");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let scanner = super::scan::entrance_action(actor, tr);
    let recent_href = (days.single && days.from == days.today).then(|| match scanner {
        Some(_) => format!("{}/recent", super::scan::entrance_href(actor)),
        None => String::new(),
    });
    let page = ListPage {
        layout,
        tr,
        shell,
        title,
        // The entrance scanner (027 US3, FR-014) comes first.
        actions: scanner
            .into_iter()
            .chain([
                HeaderAction { icon: "plus".into(), label: tr.t("changes-new-session"), href: format!("{root}/sessions/new") },
                HeaderAction { icon: "calendar-days".into(), label: tr.t("sessions-week-view"), href: format!("{root}/sessions/week") },
            ])
            .collect(),
        date_label: if days.single { fmt.date(days.from) } else { String::new() },
        recent_href,
        notice: query
            .iter()
            .find(|(k, _)| k == "notice")
            .and_then(|(_, n)| notice_text(tr, n)),
        banners: days.banners,
        list,
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

pub(super) async fn print(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let form = Form::parse(&body);
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = state_of(form.pairs());
    let (items, days) = items(&req, &config, tr, &state)
        .await
        .map_err(|e| auth.internal(e))?;
    let spec = session_list::day_spec(tr, String::new());
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let ids = queue::selection(&form);
    let mut rows = queue::chosen(&state, &items, ids.as_deref());
    queue::sorted(&fmt, &state, &session_list::day_spec(tr, String::new()), &mut rows);
    let truncated = rows.len() > crate::web::directory_print::MAX_ROWS;
    rows.truncate(crate::web::directory_print::MAX_ROWS);
    let mut table = queue::table_of(
        tr,
        &fmt,
        &state,
        &spec,
        rows,
        truncated,
        ids.is_some(),
        &days.choices,
    );
    table.title = crate::web::directory_print::typed_title(&form);
    crate::web::directory_print::table(req, &auth, &services, table).await
}

fn notice_text(tr: Translator, key: &str) -> Option<String> {
    match key {
        "drafted" => Some(tr.t("changes-notice-drafted")),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// The change dialog

#[derive(Template)]
#[template(path = "office/session_change_dialog.html")]
#[allow(dead_code)]
struct DialogPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    session: Option<Row>,
    session_label: String,
    no_kinds: bool,
    /// 038 FR-047: the one confirmation, in place of a cancel option here.
    cancel_href: String,
    adding: bool,
    form_title: String,
    form: FormView,
    date_cfg: DateCfg,
    kinds: Vec<Choice>,
    groups: Vec<Choice>,
    teachers: Vec<Choice>,
    rooms: Vec<Choice>,
    /// What the page showed when it opened: a write against another state is refused (FR-009).
    seen: String,
    can_apply: bool,
    /// Where "save as a draft" posts, to be published with other changes in one go.
    draft_action: String,
}

/// The kinds a session can be given now: the three field changes, while it has not started. Cancelling and
/// restoring are on the session's page, with what families are told (038 FR-047, FR-059).
fn kinds_for(state: &db::sessions::SessionState, tr: Translator) -> Vec<Choice> {
    let pick = |k: &str| Choice::new(k, tr.t(&format!("changes-kind-{k}")));
    if state.editable() && state.not_started { vec![pick("room"), pick("time"), pick("teacher")] } else { Vec::new() }
}

#[allow(clippy::too_many_arguments)]
async fn build_dialog(
    req: &Request<'_>,
    auth: &Auth,
    session_id: Option<Uuid>,
    typed: Option<(&Form, BTreeMap<String, String>)>,
    problem: Option<String>,
) -> Result<DialogPage, Problem> {
    let actor = &req.actor;
    let tr0 = crate::page::translator_for_actor(actor);
    let adding = session_id.is_none();
    let title = tr0.t(if adding { "changes-new-title" } else { "changes-change-title" });
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let today = db::timetable::today(req).await.map_err(internal)?;
    let root = office_root(actor);
    let (view, state) = match session_id {
        Some(id) => {
            let view = db::timetable::reads::office_session(&req.tx, id).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            let state = db::sessions::state(&req.tx, id, false).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            (Some(view), Some(state))
        }
        None => (None, None),
    };
    let on = view.as_ref().map_or(today, |v| v.date);
    let choices = load_choices(req, today, on, [tr.t("changes-choose-group"), tr.t("changes-no-teacher"), tr.t("changes-no-room")]).await.map_err(internal)?;
    let kinds = state.as_ref().map(|s| kinds_for(s, tr)).unwrap_or_default();
    let defaults: Vec<(&str, String)> = vec![
        ("kind", kinds.first().map(|k| k.value.clone()).unwrap_or_else(|| "add".into())),
        ("room_id", view.as_ref().and_then(|v| v.room_id).map(|r| r.to_string()).unwrap_or_default()),
        ("start_time", view.as_ref().map(|v| domain::timetable::format_time(v.start)).unwrap_or_default()),
        ("end_time", view.as_ref().map(|v| domain::timetable::format_time(v.end)).unwrap_or_default()),
        ("teacher_id", view.as_ref().and_then(|v| v.teacher_id).map(|r| r.to_string()).unwrap_or_default()),
        ("group_id", String::new()),
        ("session_date", String::new()),
        ("reason", String::new()),
    ];
    let can_apply = session_id.is_some() && crate::page::may(actor, Action::PublishChanges);
    let action = match session_id {
        Some(id) if can_apply => format!("{root}/sessions/{id}/apply"),
        Some(id) => format!("{root}/sessions/{id}/changes"),
        None => format!("{root}/sessions/new"),
    };
    let mut form = FormView::new("", action, &defaults);
    if let Some((typed_form, errors)) = typed {
        form = FormView::new(
            "",
            form.action.clone(),
            &defaults.iter().map(|(k, _)| (*k, typed_form.text(k))).collect::<Vec<_>>(),
        );
        form.errors = errors;
    }
    let row = view.as_ref().map(|v| schedule::row(v, tr, &fmt, ""));
    Ok(DialogPage {
        layout,
        tr,
        shell,
        title: title.clone(),
        no_actions: Vec::new(),
        back_href: session_id.map_or_else(|| format!("{root}/sessions"), |id| school_path(&actor.school.slug, format_args!("/{}/sessions/{id}/register", actor.role.as_str()))),
        problem,
        draft_action: session_id.map(|id| format!("{root}/sessions/{id}/changes")).unwrap_or_default(),
        seen: view.as_ref().map(seen_of).unwrap_or_default(),
        can_apply,
        session_label: view.as_ref().map(|v| format!("{} · {}", fmt.date(v.date), v.group_label)).unwrap_or_default(),
        session: row,
        no_kinds: !adding && kinds.is_empty(),
        cancel_href: match (session_id, &state) {
            (Some(id), Some(s)) if s.editable() => crate::session_cancel::cancel_href(actor, id),
            _ => String::new(),
        },
        adding,
        form_title: tr.t(if adding { "changes-new-title" } else { "changes-form-title" }),
        form,
        date_cfg: date_cfg(actor, tr),
        kinds,
        groups: choices.groups,
        teachers: choices.teachers,
        rooms: choices.rooms,
    })
}

/// The state of a session as the dialog saw it: another change or a cancellation in between makes the page stale.
fn seen_of(v: &SessionView) -> String {
    format!("{}|{:?}|{:?}|{}|{}", v.status, v.room_id, v.teacher_id, v.start, v.end)
}

/// Drafts and publishes one change in one transaction (FR-009): the clash, availability and authority checks of
/// the publication run now, and a refusal keeps nothing. A page opened before another change is refused.
async fn apply(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<crate::jobs::TimetableQueue>,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = id_of(&params, "id", &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSessionChanges)?;
    allow(&auth, &req.actor, Action::PublishChanges)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let now = (config.now_ms)();
    let done_to = crate::web::teacher::attendance::registers::register_path(&auth, &req.actor, session_id, "?notice=session-changed-notice");
    let view = db::timetable::reads::office_session(&req.tx, session_id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let refused = if seen_of(&view) != form.text("seen") {
        req.rollback().await.map_err(|e| auth.internal(e))?;
        Some((StatusCode::CONFLICT, BTreeMap::new(), tr.t("session-stale")))
    } else {
        let id = uuid_v7(now);
        let input = change_form_of(&form, &form.text("kind"), session_id.to_string());
        match changes::draft(&req, id, &input).await {
            Err(failed) => {
                req.rollback().await.map_err(|e| auth.internal(e))?;
                let s = shown(failed, tr, &auth)?;
                Some((s.status, s.errors, s.banner))
            }
            Ok(_) => {
                let set = changes::SetForm { session_change_ids: vec![id.to_string()], calendar_exception_ids: Vec::new() };
                match changes::publish(req, queue.as_ref(), uuid_v7(now + 1), &set).await {
                    Ok(_) => return Ok(see_other(&done_to)),
                    Err(failed) => {
                        let s = shown(failed, tr, &auth)?;
                        let req = auth.begin(&mut conn).await?;
                        let page = build_dialog(&req, &auth, Some(session_id), Some((&form, s.errors)), Some(s.banner)).await?;
                        return Ok(no_store(render(s.status, &page, &HeaderMap::new())?));
                    }
                }
            }
        }
    };
    let (status, errors, banner) = refused.expect("only a refusal reaches here");
    let req = auth.begin(&mut conn).await?;
    let page = build_dialog(&req, &auth, Some(session_id), Some((&form, errors)), Some(banner)).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn change_form(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let page = build_dialog(&req, &auth, Some(id), None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

fn change_form_of(form: &Form, kind: &str, session_id: String) -> ChangeForm {
    ChangeForm {
        kind: kind.to_string(),
        session_id,
        reason: form.text("reason"),
        room_id: form.get("room_id").map(|v| v.trim().to_string()),
        start_time: form.text("start_time"),
        end_time: form.text("end_time"),
        teacher_id: form.get("teacher_id").map(|v| v.trim().to_string()),
        group_id: form.text("group_id"),
        session_date: form.text("session_date"),
    }
}

/// Drafts the change in its own request; a refusal comes back on the dialog with the messages next to the fields.
async fn submit(auth: Auth, db: Db, session_id: Option<Uuid>, id: Uuid, input: ChangeForm, form: Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSessionChanges)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let root = office_root(&req.actor);
    match changes::draft(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{root}/changes?notice=drafted")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let s = shown(failed, tr, &auth)?;
            let req = auth.begin(&mut conn).await?;
            let page = build_dialog(&req, &auth, session_id, Some((&form, s.errors)), Some(s.banner)).await?;
            Ok(no_store(render(s.status, &page, &HeaderMap::new())?))
        }
    }
}

async fn draft_change(
    auth: Auth,
    axum::extract::State(config): axum::extract::State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = id_of(&params, "id", &auth)?;
    let form = Form::parse(&body);
    let input = change_form_of(&form, &form.text("kind"), session_id.to_string());
    submit(auth, db, Some(session_id), uuid_v7((config.now_ms)()), input, form).await
}
