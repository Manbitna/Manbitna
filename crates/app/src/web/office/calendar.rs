//! The calendar and structure of the school, web (feature 003 US1, T029; contracts/web-routes.md
//! "Calendar and structure"; FR-001 to FR-003).
//!
//! `GET …/office/calendar` shows four tabs: academic years with their terms, holidays and closures
//! (drafts marked مسودة), programmes with their teaching days, and rooms. Every form posts to its
//! own route and answers with a redirect back to the tab and a notice, or, when it is refused, the
//! page again with the message next to the field. Forms work without JavaScript.
//!
//! The office (director, administrator) manages; a teacher reads. A holiday or closure is only
//! drafted, changed and discarded here: publishing it, and withdrawing a published one, are the
//! one-off changes story's (US5). The same rules run for the Android app through
//! `crate::api::calendar`; both call `crate::calendar`.
//!
//! Several forms of one kind share a page, so each form's fields carry the form's key as a prefix
//! (`year-new_label`, `term-<id>_starts_on`) and the handler reads them back with `Form::scoped`.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::calendar::{CalendarException, Programme, Room};
use db::context::{Actor, Request};
use domain::Action;
use domain::calendar::{exclusive_end, inclusive_end, week_order};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::{Auth, Target};
use crate::calendar::{self, ExceptionForm, ProgrammeForm, RangeInput, Refused, RoomForm};
use crate::forms::Form;
use crate::http::{Db, Lease, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::render::SchoolFormat;
use crate::data_view::{Action as RowAction, DataView, DvColumn, ListDef, ListState, Row, RowActions};
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::listing;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let office = "/s/{slug}/{role}/office";
    let cal = format!("{office}/calendar");
    Router::new()
        .route(&cal, get(show))
        .route(&format!("{cal}/years"), post(create_year))
        .route(&format!("{cal}/years/{{id}}"), post(update_year))
        .route(&format!("{cal}/years/{{id}}/terms"), post(create_term))
        .route(&format!("{cal}/years/{{id}}/terms/{{term_id}}"), post(update_term))
        .route(&format!("{cal}/exceptions"), post(draft_exception))
        .route(&format!("{cal}/exceptions/{{id}}"), post(update_exception))
        .route(&format!("{cal}/exceptions/{{id}}/discard"), post(discard_exception))
        .route(&format!("{cal}/exceptions/{{id}}/withdraw"), post(withdraw_exception))
        .route(&format!("{office}/programmes"), post(create_programme))
        .route(&format!("{office}/programmes/{{id}}"), post(update_programme))
        .route(&format!("{office}/rooms"), post(create_room))
        .route(&format!("{office}/rooms/{{id}}"), get(crate::web::subject_week::room_week).post(update_room))
        .route(&format!("{office}/rooms/{{id}}/archive"), post(archive_room))
        .route(&format!("{cal}/print/{{tab}}"), post(print))
}

// ---------------------------------------------------------------------------------------------
// Views

/// One form of the page: where it posts, the values it shows and the messages next to its fields.
/// Its fields are named `{prefix}_{field}`.
#[derive(Clone, Debug, Default)]
pub struct FormState {
    pub prefix: String,
    pub action: String,
    values: BTreeMap<String, String>,
    errors: BTreeMap<String, String>,
    /// A form that was refused is shown open.
    pub open: bool,
}

impl FormState {
    fn new(prefix: impl Into<String>, action: String, defaults: &[(&str, String)]) -> FormState {
        FormState {
            prefix: prefix.into(),
            action,
            values: defaults.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect(),
            ..FormState::default()
        }
    }

    /// The name (and id) of the field `field` of this form.
    pub fn name(&self, field: &str) -> String {
        format!("{}_{field}", self.prefix)
    }

    /// The id of the sheet that holds this form.
    pub fn sheet(&self) -> String {
        format!("edit-{}", self.prefix)
    }

    /// The value shown in `field`.
    pub fn v(&self, field: &str) -> String {
        self.values.get(field).cloned().unwrap_or_default()
    }

    /// The message next to `field`, or empty.
    pub fn e(&self, field: &str) -> String {
        self.errors.get(field).cloned().unwrap_or_default()
    }

    /// Whether `value` is one of the comma-separated values of `field` (a group of checkboxes).
    pub fn has(&self, field: &str, value: &str) -> bool {
        self.values.get(field).is_some_and(|v| v.split(',').any(|x| x == value))
    }

    /// Whether `field` holds a value that is not empty (a single checkbox).
    pub fn on(&self, field: &str) -> bool {
        self.values.get(field).is_some_and(|v| !v.is_empty())
    }

    /// What the person typed over the saved values, when this is the form that was refused.
    fn overlay(mut self, view: &View) -> FormState {
        if view.target != self.prefix {
            return self;
        }
        let Some(form) = &view.form else { return self };
        let keys: Vec<String> = self.values.keys().cloned().collect();
        for key in keys {
            let value = match key.as_str() {
                "days" => form.all("days").join(","),
                "enabled" => if form.get("enabled").is_some() { "1".to_string() } else { String::new() },
                _ => form.text(&key),
            };
            self.values.insert(key, value);
        }
        self.errors = view.errors.clone();
        self.open = true;
        self
    }
}

pub struct TermView {
    pub edit: FormState,
}

pub struct YearView {
    pub edit: FormState,
    pub terms: Vec<TermView>,
    pub add_term: FormState,
    pub current: bool,
}

pub struct ExceptionView {
    /// A published exception can be withdrawn with a reason (US5).
    pub withdrawable: bool,
    pub withdraw_id: String,
    pub withdraw_action: String,
    pub edit: Option<FormState>,
    pub discard_id: String,
    pub discard_action: String,
}

pub struct ProgrammeView {
    pub edit: FormState,
}

pub struct RoomView {
    pub edit: Option<FormState>,
    pub archive_id: String,
    pub archive_action: String,
    /// What archiving leaves: how many future sessions keep the room, and their list (003 FR-027).
    pub archive_body: String,
    pub sessions_href: String,
}

/// A day of the programme form's checkboxes.
pub struct DayOption {
    pub value: String,
    pub label: String,
}

#[derive(Template)]
#[template(path = "office/calendar.html")]
#[allow(dead_code)]
struct CalendarPage {
    sheet_close_href: String,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    list: DataView,
    notice: Option<String>,
    /// «معاينة ونشر» of the holiday just saved; empty otherwise.
    publish_href: String,
    problem: Option<String>,
    tab: &'static str,
    manage: bool,
    date_cfg: DateCfg,
    years: Vec<YearView>,
    new_year: FormState,
    exceptions: Vec<ExceptionView>,
    new_exception: FormState,
    kinds: Vec<Choice>,
    programme_choices: Vec<Choice>,
    programmes: Vec<ProgrammeView>,
    new_programme: FormState,
    day_options: Vec<DayOption>,
    rooms: Vec<RoomView>,
    new_room: FormState,
    campus_choices: Vec<Choice>,
    has_campuses: bool,
}

/// What a request brings to the page besides the saved rows.
#[derive(Default)]
struct View {
    tab: &'static str,
    notice: Option<&'static str>,
    problem: Option<String>,
    /// The key of the form that was refused, and what it held.
    target: String,
    form: Option<Form>,
    errors: BTreeMap<String, String>,
    /// The draft holiday the page was saved with (`?saved=`).
    saved: Option<Uuid>,
}

const TABS: [(&str, &str); 4] = [
    ("years", "calendar-tab-years"),
    ("exceptions", "calendar-tab-exceptions"),
    ("programmes", "calendar-tab-programmes"),
    ("rooms", "calendar-tab-rooms"),
];

fn tab_of(value: Option<&str>) -> &'static str {
    TABS.iter().map(|(id, _)| *id).find(|id| Some(*id) == value).unwrap_or("years")
}

fn notice_key(value: &str) -> Option<&'static str> {
    [
        "year-added",
        "year-saved",
        "term-added",
        "term-saved",
        "exception-drafted",
        "exception-saved",
        "exception-discarded",
        "programme-added",
        "programme-saved",
        "room-added",
        "room-saved",
        "room-archived",
    ]
    .into_iter()
    .find(|k| *k == value)
}

fn office(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office", actor.role.as_str()))
}

fn range_text(tr: Translator, fmt: &SchoolFormat, from: chrono::NaiveDate, ends_on: chrono::NaiveDate) -> String {
    tr.t_args(
        "calendar-range",
        &Args::new().str("from", fmt.date(from)).str("to", fmt.date(inclusive_end(ends_on))),
    )
}

/// The weekdays of the school from its first teaching day, every one of them (the checkboxes).
fn week_days(actor: &Actor) -> Vec<i16> {
    week_order(&actor.school.weekend_days, &[1, 2, 3, 4, 5, 6, 7])
}

const DEF: ListDef<'static> = ListDef { views: &[], filters: &[], aliases: &[] };

/// One tab's data view (046), with the rows of the state or of the selection, and what its sheets
/// hold.
struct Tabbed {
    list: DataView,
    years: Vec<YearView>,
    exceptions: Vec<ExceptionView>,
    programmes: Vec<ProgrammeView>,
    rooms: Vec<RoomView>,
}

fn kind_of(tab: &str) -> (&'static str, &'static str) {
    match tab {
        "exceptions" => ("calendar_exceptions", "calendar-tab-exceptions"),
        "programmes" => ("programmes", "calendar-tab-programmes"),
        "rooms" => ("rooms", "calendar-tab-rooms"),
        _ => ("academic_years", "calendar-tab-years"),
    }
}

fn trail(mut column: DvColumn) -> DvColumn {
    column.trail = true;
    column
}

#[allow(clippy::too_many_lines)]
async fn tabbed(req: &Request<'_>, auth: &Auth, view: &View, state: &ListState, ids: Option<&[Uuid]>) -> Result<Tabbed, Problem> {
    let actor = &req.actor;
    let internal = |e: db::Error| auth.internal(e);
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let manage = may(actor, Action::ManageCalendar);
    let b = office(actor);
    let cal = format!("{b}/calendar");
    let base = format!("{cal}?tab={}", view.tab);
    let empty = tr.t(match view.tab {
        "exceptions" => "sched-empty-exceptions",
        "programmes" => "sched-empty-programmes",
        "rooms" => "sched-empty-rooms",
        _ => "sched-empty-years",
    });
    let mut list = listing::empty_list(tr, "calendar", tr.t(kind_of(view.tab).1), base.clone(), state, empty);
    list.print = format!("{cal}/print/{}", view.tab);
    let tx = &req.tx;
    let today = db::calendar::today(req).await.map_err(internal)?;
    let state_of = |from: chrono::NaiveDate, to: chrono::NaiveDate| if today < from { "upcoming" } else if today >= to { "past" } else { "current" };
    let mut out = Tabbed { list: list.clone(), years: Vec::new(), exceptions: Vec::new(), programmes: Vec::new(), rooms: Vec::new() };
    match view.tab {
        "exceptions" => {
            let programmes = db::calendar::programmes::list(tx, true).await.map_err(internal)?;
            // Drafts are the office's: anyone else reads the published holidays and closures only.
            let shown = if may(actor, Action::ViewDraftTimetable) { None } else { Some("published") };
            let mut found = db::calendar::exceptions::list(tx, shown, None, None).await.map_err(internal)?;
            found.retain(|e| listing::chosen(ids, e.id));
            list.columns = vec![
                listing::column(tr, "name", "ui-col-name", 24),
                DvColumn { optional: true, ..listing::column(tr, "kind", "calendar-exception-kind", 14) },
                DvColumn { optional: true, ..listing::column(tr, "programme", "calendar-exception-programme", 18) },
                listing::column(tr, "date", "calendar-first-day", 16),
                listing::column(tr, "end", "calendar-last-day", 16),
                trail(listing::column(tr, "status", "ui-col-status", 12)),
            ];
            for e in &found {
                let v = exception_view(e, view, &cal, manage);
                let programme = match e.programme_id {
                    None => tr.t("calendar-all-programmes"),
                    Some(id) => programmes.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default(),
                };
                let (start, end) = (fmt.date(e.starts_on), fmt.date(inclusive_end(e.ends_on)));
                let kind = tr.t(&format!("calendar-kind-{}", e.kind));
                let chip = if e.status == "published" { "present" } else { "neutral" };
                let mut items = Vec::new();
                let mut href = String::new();
                if let Some(edit) = &v.edit {
                    href = format!("#{}", edit.sheet());
                    if may(actor, Action::PublishChanges) {
                        items.push(RowAction::link("check", tr.t("changes-preview-action"), publish_href(&b, e.id)));
                    }
                    items.push(RowAction::link("pencil", tr.t("action-edit"), href.clone()));
                    items.push(RowAction { danger: true, ..RowAction::link("trash-2", tr.t("calendar-exception-discard"), format!("#{}", v.discard_id)) });
                }
                if v.withdrawable {
                    items.push(RowAction { danger: true, ..RowAction::link("circle-minus", tr.t("changes-exception-withdraw"), format!("#{}", v.withdraw_id)) });
                }
                list.rows.push(Row {
                    id: e.id.to_string(),
                    name: e.label.clone(),
                    href,
                    second: format!("{start} – {end} · {kind}"),
                    cells: vec![
                        Cell::plain(e.label.clone()),
                        Cell::plain(kind),
                        Cell::plain(programme),
                        Cell::plain(start),
                        Cell::plain(end),
                        Cell::chip(chip, tr.t(&format!("calendar-status-{}", e.status))),
                    ],
                    actions: RowActions { button: None, items },
                    testid: "exception".into(),
                    data_state: if e.status == "draft" { "draft" } else { "published" }.into(),
                    ..Row::default()
                });
                out.exceptions.push(v);
            }
        }
        "programmes" => {
            let mut found = db::calendar::programmes::list(tx, true).await.map_err(internal)?;
            found.retain(|p| listing::chosen(ids, p.id));
            list.columns = vec![
                listing::column(tr, "name", "ui-col-name", 30),
                listing::column(tr, "days", "calendar-programme-days", 40),
                trail(listing::column(tr, "status", "ui-col-status", 16)),
            ];
            for p in &found {
                let v = programme_view(p, view, &b);
                let taught = p.effective_days(&actor.school.weekend_days);
                let mut days = week_days(actor).into_iter().filter(|d| taught.contains(d)).map(|d| tr.t(&format!("weekday-{d}"))).collect::<Vec<_>>().join("، ");
                if p.teaching_days.is_none() {
                    days = format!("{days} · {}", tr.t("calendar-programme-default"));
                }
                let chip = if p.enabled {
                    Cell::chip("present", tr.t("calendar-programme-enabled"))
                } else {
                    Cell::chip("neutral", tr.t("calendar-programme-disabled"))
                };
                let href = if manage { format!("#{}", v.edit.sheet()) } else { String::new() };
                let items = if manage { vec![RowAction::link("pencil", tr.t("action-edit"), href.clone())] } else { Vec::new() };
                list.rows.push(Row {
                    id: p.id.to_string(),
                    name: p.name.clone(),
                    href,
                    second: days.clone(),
                    cells: vec![Cell::plain(p.name.clone()), Cell::plain(days), chip],
                    actions: RowActions { button: None, items },
                    testid: "programme".into(),
                    data_state: if p.enabled { "enabled" } else { "disabled" }.into(),
                    ..Row::default()
                });
                out.programmes.push(v);
            }
        }
        "rooms" => {
            let campuses = db::settings::list_campuses(tx).await.map_err(internal)?;
            let mut found = db::calendar::rooms::list(tx, None, true).await.map_err(internal)?;
            found.retain(|r| listing::chosen(ids, r.id));
            let future = db::calendar::rooms::future_sessions(tx).await.map_err(internal)?;
            list.columns = vec![
                listing::column(tr, "name", "ui-col-name", 34),
                listing::column(tr, "campus", "calendar-room-campus", 30),
                trail(listing::column(tr, "status", "ui-col-status", 16)),
            ];
            // 019 FR-001: a room's page is its week, for whoever may read every session.
            let weeks = may(actor, Action::ViewSchedule);
            for r in &found {
                let campus = r.campus_id.and_then(|id| campuses.iter().find(|c| c.id == id)).map(|c| c.name.clone()).unwrap_or_default();
                let v = room_view(r, view, &b, manage, tr, actor.school.today, future.get(&r.id).copied().unwrap_or_default());
                let week = format!("{b}/rooms/{}", r.id);
                let mut items = Vec::new();
                if let Some(edit) = &v.edit {
                    items.push(RowAction::link("pencil", tr.t("action-edit"), format!("#{}", edit.sheet())));
                }
                if weeks {
                    items.push(RowAction::link("calendar-days", tr.t("subject-timetable-action"), week.clone()));
                }
                if v.edit.is_some() {
                    items.push(RowAction { danger: true, ..RowAction::link("circle-minus", tr.t("action-archive"), format!("#{}", v.archive_id)) });
                }
                let status = if r.archived {
                    Cell::chip("neutral", tr.t("calendar-room-archived"))
                } else {
                    Cell::chip("present", tr.t("calendar-room-in-use"))
                };
                list.rows.push(Row {
                    id: r.id.to_string(),
                    name: r.name.clone(),
                    href: v.edit.as_ref().map_or_else(|| if weeks { week.clone() } else { String::new() }, |e| format!("#{}", e.sheet())),
                    second: campus.clone(),
                    cells: vec![Cell::plain(r.name.clone()), Cell::plain(campus), status],
                    actions: RowActions { button: None, items },
                    testid: "room".into(),
                    data_state: if r.archived { "archived" } else { "active" }.into(),
                    ..Row::default()
                });
                out.rooms.push(v);
            }
        }
        _ => {
            let years = db::calendar::years::list(tx).await.map_err(internal)?;
            let terms = db::calendar::terms::list(tx).await.map_err(internal)?;
            let column = |key: &str, label: &str, width: u8| listing::column(tr, key, label, width);
            list.columns = vec![
                column("name", "ui-col-name", 34),
                column("start", "calendar-first-day", 22),
                column("end", "calendar-last-day", 22),
                trail(column("status", "ui-col-status", 16)),
            ];
            for y in &years {
                let key = format!("year-{}", y.id);
                let range = |from: chrono::NaiveDate, ends_on: chrono::NaiveDate| {
                    [("label", String::new()), ("starts_on", from.to_string()), ("ends_on", inclusive_end(ends_on).to_string())]
                };
                let mut defaults = range(y.starts_on, y.ends_on);
                defaults[0].1 = y.label.clone();
                let edit = FormState::new(&key, format!("{cal}/years/{}", y.id), &defaults).overlay(view);
                let add_term = FormState::new(
                    format!("term-new-{}", y.id),
                    format!("{cal}/years/{}/terms", y.id),
                    &[("label", String::new()), ("starts_on", String::new()), ("ends_on", String::new())],
                )
                .overlay(view);
                // The year's own row and its terms sit under the year's heading.
                let mut heading = Some((y.label.clone(), range_text(tr, &fmt, y.starts_on, y.ends_on)));
                let mut row = |id: Uuid, label: &str, from: chrono::NaiveDate, ends_on: chrono::NaiveDate, items: Vec<RowAction>, testid: &str| {
                    if !listing::chosen(ids, id) {
                        return;
                    }
                    let state = state_of(from, ends_on);
                    let (start, end) = (fmt.date(from), fmt.date(inclusive_end(ends_on)));
                    let chip = if state == "current" { "present" } else { "neutral" };
                    list.rows.push(Row {
                        id: id.to_string(),
                        name: label.to_string(),
                        href: items.first().map(|a| a.href.clone()).unwrap_or_default(),
                        second: format!("{start} – {end}"),
                        day: heading.take(),
                        cells: vec![Cell::plain(label), Cell::plain(start), Cell::plain(end), Cell::chip(chip, tr.t(&format!("calendar-state-{state}")))],
                        actions: RowActions { button: None, items },
                        testid: testid.to_string(),
                        data_state: state.to_string(),
                        ..Row::default()
                    });
                };
                let items = if manage {
                    vec![
                        RowAction::link("pencil", tr.t("calendar-year-edit"), format!("#{}", edit.sheet())),
                        RowAction::link("plus", tr.t("calendar-term-add"), format!("#{}", add_term.sheet())),
                    ]
                } else {
                    Vec::new()
                };
                row(y.id, &y.label, y.starts_on, y.ends_on, items, "year");
                let mut own = Vec::new();
                for t in terms.iter().filter(|t| t.academic_year_id == y.id) {
                    let mut defaults = range(t.starts_on, t.ends_on);
                    defaults[0].1 = t.label.clone();
                    let edit = FormState::new(format!("term-{}", t.id), format!("{cal}/years/{}/terms/{}", y.id, t.id), &defaults).overlay(view);
                    let items = if manage { vec![RowAction::link("pencil", tr.t("action-edit"), format!("#{}", edit.sheet()))] } else { Vec::new() };
                    row(t.id, &t.label, t.starts_on, t.ends_on, items, "term");
                    own.push(TermView { edit });
                }
                out.years.push(YearView { current: state_of(y.starts_on, y.ends_on) == "current", edit, terms: own, add_term });
            }
        }
    }
    list.total = list.rows.len() as i64;
    list.counted(&fmt);
    out.list = list;
    Ok(out)
}

#[allow(clippy::too_many_lines)]
async fn build(req: &Request<'_>, auth: &Auth, view: &View, state: &ListState) -> Result<CalendarPage, Problem> {
    let actor = &req.actor;
    let internal = |e: db::Error| auth.internal(e);
    let tr_title = crate::page::translator_for_actor(actor).t("calendar-title");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let shell = if view.tab == "exceptions" { shell.within("closures") } else { shell };
    let manage = may(actor, Action::ManageCalendar);
    let b = office(actor);
    let cal = format!("{b}/calendar");

    let tx = &req.tx;
    let programmes = db::calendar::programmes::list(tx, true).await.map_err(internal)?;
    let new_year = FormState::new(
        "year-new",
        format!("{cal}/years"),
        &[("label", String::new()), ("starts_on", String::new()), ("ends_on", String::new())],
    )
    .overlay(view);
    let new_exception = FormState::new(
        "exception-new",
        format!("{cal}/exceptions"),
        &[
            ("kind", "holiday".to_string()),
            ("label", String::new()),
            ("starts_on", String::new()),
            ("ends_on", String::new()),
            ("programme_id", String::new()),
        ],
    )
    .overlay(view);
    let kinds = db::calendar::exceptions::KINDS
        .iter()
        .map(|k| Choice::new(*k, tr.t(&format!("calendar-kind-{k}"))))
        .collect();
    let mut programme_choices = vec![Choice::new("", tr.t("calendar-all-programmes"))];
    programme_choices.extend(programmes.iter().filter(|p| p.enabled).map(|p| Choice::new(p.id.to_string(), p.name.clone())));
    let new_programme = FormState::new(
        "programme-new",
        format!("{b}/programmes"),
        &[("name", String::new()), ("days", String::new())],
    )
    .overlay(view);
    let day_options = week_days(actor)
        .into_iter()
        .map(|d| DayOption { value: d.to_string(), label: tr.t(&format!("weekday-{d}")) })
        .collect();

    let campuses = db::settings::list_campuses(tx).await.map_err(internal)?;
    let active_campuses: Vec<_> = campuses.iter().filter(|c| c.archived_at.is_none()).collect();
    let new_room = FormState::new("room-new", format!("{b}/rooms"), &[("name", String::new()), ("campus_id", match active_campuses.as_slice() { [only] => only.id.to_string(), _ => String::new() })]).overlay(view);
    // A school with campuses says which one the room is on (003 FR-027).
    let mut campus_choices = vec![Choice::new("", tr.t("action-choose"))];
    campus_choices.extend(active_campuses.iter().map(|c| Choice::new(c.id.to_string(), c.name.clone())));

    let tabbed = tabbed(req, auth, view, state, None).await?;
    let list = listing::paged(tabbed.list, state, &SchoolFormat::new(&actor.school, tr));
    Ok(CalendarPage {
        sheet_close_href: format!("{cal}?tab={}", view.tab),
        layout,
        tr,
        shell,
        title: tr.t(&format!("calendar-tab-{}", view.tab)),
        no_actions: if manage {
            // The header names the tab: a term on the years tab (of the current year), a holiday on closures, a programme, a room.
            let (id, key) = match view.tab {
                "years" => match tabbed.years.iter().find(|y| y.current).or(tabbed.years.first()) {
                    Some(y) => (y.add_term.sheet(), "calendar-term-add"),
                    None => ("new-year".to_string(), "calendar-year-add"),
                },
                "exceptions" => ("new-exception".to_string(), "calendar-exception-add"),
                "programmes" => ("new-programme".to_string(), "calendar-programme-add"),
                _ => ("new-room".to_string(), "calendar-room-add"),
            };
            vec![HeaderAction { href: format!("#{id}"), icon: "plus".into(), label: tr.t(key) }]
        } else { Vec::new() },
        back_href: String::new(),
        list,
        notice: view.notice.map(|k| tr.t(&format!("calendar-notice-{k}"))),
        publish_href: view.saved.filter(|_| may(actor, Action::PublishChanges)).map(|id| publish_href(&b, id)).unwrap_or_default(),
        problem: view.problem.clone(),
        tab: view.tab,
        manage,
        date_cfg: date_cfg(actor, tr),
        years: tabbed.years,
        new_year,
        exceptions: tabbed.exceptions,
        new_exception,
        kinds,
        programme_choices,
        programmes: tabbed.programmes,
        new_programme,
        day_options,
        rooms: tabbed.rooms,
        new_room,
        has_campuses: !active_campuses.is_empty(),
        campus_choices,
    })
}

/// The preview of publishing one drafted holiday.
fn publish_href(office: &str, exception: Uuid) -> String {
    format!("{office}/changes/preview?calendar_exception_ids={exception}")
}

fn exception_view(e: &CalendarException, view: &View, cal: &str, manage: bool) -> ExceptionView {
    let edit = (e.status == "draft" && manage).then(|| {
        FormState::new(
            format!("exception-{}", e.id),
            format!("{cal}/exceptions/{}", e.id),
            &[
                ("kind", e.kind.clone()),
                ("label", e.label.clone()),
                ("starts_on", e.starts_on.to_string()),
                ("ends_on", inclusive_end(e.ends_on).to_string()),
                ("programme_id", e.programme_id.map(|p| p.to_string()).unwrap_or_default()),
            ],
        )
        .overlay(view)
    });
    ExceptionView {
        withdrawable: e.status == "published" && manage,
        withdraw_id: format!("withdraw-{}", e.id),
        withdraw_action: format!("{cal}/exceptions/{}/withdraw", e.id),
        edit,
        discard_id: format!("discard-{}", e.id),
        discard_action: format!("{cal}/exceptions/{}/discard", e.id),
    }
}

fn programme_view(p: &Programme, view: &View, b: &str) -> ProgrammeView {
    let ticked = p.teaching_days.as_ref().map(|d| d.iter().map(i16::to_string).collect::<Vec<_>>().join(",")).unwrap_or_default();
    ProgrammeView {
        edit: FormState::new(
            format!("programme-{}", p.id),
            format!("{b}/programmes/{}", p.id),
            &[("name", p.name.clone()), ("days", ticked), ("enabled", if p.enabled { "1".to_string() } else { String::new() })],
        )
        .overlay(view),
    }
}

fn room_view(r: &Room, view: &View, b: &str, manage: bool, tr: Translator, today: chrono::NaiveDate, future: i64) -> RoomView {
    RoomView {
        edit: (manage && !r.archived).then(|| {
            FormState::new(
                format!("room-{}", r.id),
                format!("{b}/rooms/{}", r.id),
                &[("name", r.name.clone()), ("campus_id", r.campus_id.map(|c| c.to_string()).unwrap_or_default())],
            )
            .overlay(view)
        }),
        archive_id: format!("archive-room-{}", r.id),
        archive_action: format!("{b}/rooms/{}/archive", r.id),
        archive_body: if future > 0 { tr.t_args("calendar-room-archive-used", &Args::new().num("count", future)) } else { tr.t("calendar-room-archive-body") },
        // The search shows at most 31 days (027 FR-005).
        sessions_href: if future > 0 { format!("{b}/today?room={}&from={today}&from_to={}", r.id, today + chrono::Duration::days(30)) } else { String::new() },
    }
}

// ---------------------------------------------------------------------------------------------
// Printing

async fn print(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let tab = params.get("tab").map(String::as_str).filter(|t| TABS.iter().any(|(id, _)| id == t)).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    document(req, &auth, &services, tab_of(Some(tab)), &Form::parse(&body)).await
}

/// One tab of the calendar on paper; the API's print of the same lists calls it too.
pub(crate) async fn document(req: Request<'_>, auth: &Auth, services: &Services, tab: &'static str, form: &Form) -> Result<Response, Problem> {
    allow(auth, &req.actor, Action::ViewCalendar)?;
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let view = View { tab, ..View::default() };
    let list = tabbed(&req, auth, &view, &state, ids.as_deref()).await?.list;
    let fmt = SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor));
    let (kind, title) = kind_of(tab);
    let table = listing::printed(&list, &state, &fmt, kind, title, Vec::new(), ids.is_some());
    listing::print(req, auth, services, form, table).await
}

// ---------------------------------------------------------------------------------------------
// Reading

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewCalendar)?;
    let view = View {
        tab: tab_of(query.get("tab").map(String::as_str)),
        notice: query.get("notice").and_then(|n| notice_key(n)),
        saved: query.get("saved").and_then(|id| Uuid::parse_str(id).ok()),
        ..View::default()
    };
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let page = build(&req, &auth, &view, &state).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Writing

/// What a write handler needs to answer: where to go back to, and what the refused form held.
struct Spec {
    tab: &'static str,
    /// The key of the form (its field-name prefix).
    key: String,
    notice: &'static str,
    form: Form,
    /// The form has no field of its own to show a message on (the discard dialog): the banner says it.
    banner_only: bool,
    /// The draft holiday just saved, published from the banner.
    saved: Option<Uuid>,
}

fn spec(tab: &'static str, key: impl Into<String>, notice: &'static str, form: &Form) -> Spec {
    let key = key.into();
    Spec { tab, form: form.scoped(&format!("{key}_")), key, notice, banner_only: false, saved: None }
}

/// Commits a request whose write succeeded; a refused write is rolled back (dropping the request),
/// so a constraint violation does not leave the page's own reads in an aborted transaction.
async fn settle<T>(auth: &Auth, req: Request<'_>, result: calendar::Result<T>) -> Result<Result<(), Refused>, Problem> {
    match result {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(Ok(()))
        }
        Err(refused) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            Ok(Err(refused))
        }
    }
}

fn url_after(auth: &Auth, tab: &str, notice: &str) -> String {
    match &auth.target {
        Target::Role { slug, role } => school_path(slug, format_args!("/{}/office/calendar?tab={tab}&notice={notice}", role.as_str())),
        Target::Membership(_) => String::new(),
    }
}

/// Redirects after a write, or shows the page again with what was refused.
async fn respond(auth: &Auth, conn: &mut Lease, outcome: Result<(), Refused>, spec: Spec) -> Result<Response, Problem> {
    let refused = match outcome {
        Ok(()) => {
            let mut to = url_after(auth, spec.tab, spec.notice);
            // A saved holiday is published from its banner (003 FR-014).
            if let Some(id) = spec.saved {
                to.push_str(&format!("&saved={id}"));
            }
            return Ok(see_other(&to));
        }
        Err(r) => r,
    };
    let (status, errors, banner): (StatusCode, BTreeMap<&'static str, &'static str>, Option<&'static str>) = match refused {
        Refused::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        Refused::Internal(cause) => return Err(auth.internal(cause)),
        Refused::Invalid(errors) => (StatusCode::UNPROCESSABLE_ENTITY, errors, None),
        Refused::Code { code, field } => {
            let mut errors = BTreeMap::new();
            if let Some(field) = field {
                errors.insert(field, code.title_key());
            }
            (code.status(), errors, field.is_none().then(|| code.title_key()))
        }
    };
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let first = errors.values().next().copied();
    let view = View {
        tab: spec.tab,
        problem: Some(match (banner, first, spec.banner_only) {
            (Some(key), _, _) => tr.t(key),
            (None, Some(key), true) => tr.t(key),
            _ => tr.t("problem-validation-failed"),
        }),
        target: spec.key.clone(),
        form: Some(spec.form),
        errors: errors.iter().map(|(field, key)| ((*field).to_string(), tr.t(key))).collect(),
        ..View::default()
    };
    let page = build(&req, auth, &view, &ListState::parse(DEF, [])).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

fn range_of(form: &Form) -> RangeInput {
    // The page asks for the last covered day; the rules take the exclusive end.
    let last = form.text("ends_on");
    let ends_on = domain::calendar::parse_date(&last).map_or(last, |d| exclusive_end(d).to_string());
    RangeInput { label: form.text("label"), starts_on: form.text("starts_on"), ends_on }
}

fn programme_of(form: &Form, creating: bool) -> ProgrammeForm {
    let days = form.all("days");
    ProgrammeForm {
        name: form.text("name"),
        // A day ticked that is not a weekday number is refused by the rules; none ticked is the default.
        teaching_days: if days.is_empty() {
            None
        } else {
            Some(days.iter().filter_map(|d| d.trim().parse::<i16>().ok().or(Some(0))).collect())
        },
        enabled: if creating { None } else { Some(form.get("enabled").is_some()) },
    }
}

fn id_of(params: &HashMap<String, String>, name: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params.get(name).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, $action)?;
    };
}

async fn create_year(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec("years", "year-new", "year-added", &Form::parse(&body));
    let result = calendar::create_year(&req, uuid_v7((config.now_ms)()), &range_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_year(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec("years", format!("year-{id}"), "year-saved", &Form::parse(&body));
    let result = calendar::update_year(&req, id, &range_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn create_term(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let year_id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec("years", format!("term-new-{year_id}"), "term-added", &Form::parse(&body));
    let result = calendar::create_term(&req, uuid_v7((config.now_ms)()), year_id, &range_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_term(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let term_id = id_of(&params, "term_id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec("years", format!("term-{term_id}"), "term-saved", &Form::parse(&body));
    let result = calendar::update_term(&req, term_id, &range_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

fn exception_of(form: &Form) -> ExceptionForm {
    ExceptionForm { kind: form.text("kind"), range: range_of(form), programme_id: form.text("programme_id") }
}

async fn draft_exception(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let id = uuid_v7((config.now_ms)());
    let s = Spec { saved: Some(id), ..spec("exceptions", "exception-new", "exception-drafted", &Form::parse(&body)) };
    let result = calendar::draft_exception(&req, id, &exception_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_exception(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let s = Spec { saved: Some(id), ..spec("exceptions", format!("exception-{id}"), "exception-saved", &Form::parse(&body)) };
    let result = calendar::update_exception(&req, id, &exception_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn discard_exception(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let form = Form::parse(&body);
    let s = Spec { tab: "exceptions", key: format!("discard-{id}"), notice: "exception-discarded", form: form.clone(), banner_only: true, saved: None };
    let result = calendar::discard_exception(&req, id, &form.text("reason")).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

/// Withdraws a published holiday or closure with a reason (US5, FR-014): the sessions it cancelled return.
async fn withdraw_exception(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<crate::jobs::TimetableQueue>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::PublishChanges);
    let form = Form::parse(&body);
    let s = Spec { tab: "exceptions", key: format!("withdraw-{id}"), notice: "exception-withdrawn", form: form.clone(), banner_only: true, saved: None };
    match crate::changes::withdraw_exception(req, queue.as_ref(), uuid_v7((config.now_ms)()), id, &form.text("reason")).await {
        Ok(done) => Ok(see_other(&format!("{}/publications/{}?notice=changes-published", office_of(&auth), done.publication.id))),
        Err(failed) => {
            let refused = match failed {
                crate::timetable::Failed::Refused(r) => r,
                _ => Refused::Internal("an exception withdrawal cannot clash".into()),
            };
            respond(&auth, &mut conn, Err(refused), s).await
        }
    }
}

fn office_of(auth: &Auth) -> String {
    match &auth.target {
        Target::Role { slug, role } => school_path(slug, format_args!("/{}/office", role.as_str())),
        Target::Membership(_) => String::new(),
    }
}

async fn create_programme(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageProgrammes);
    let s = spec("programmes", "programme-new", "programme-added", &Form::parse(&body));
    let result = calendar::create_programme(&req, uuid_v7((config.now_ms)()), &programme_of(&s.form, true)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_programme(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageProgrammes);
    let s = spec("programmes", format!("programme-{id}"), "programme-saved", &Form::parse(&body));
    let result = calendar::update_programme(&req, id, &programme_of(&s.form, false)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

fn room_of(form: &Form) -> RoomForm {
    RoomForm { name: form.text("name"), campus_id: form.text("campus_id") }
}

async fn create_room(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageRooms);
    let s = spec("rooms", "room-new", "room-added", &Form::parse(&body));
    let result = calendar::create_room(&req, uuid_v7((config.now_ms)()), &room_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_room(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageRooms);
    let s = spec("rooms", format!("room-{id}"), "room-saved", &Form::parse(&body));
    let result = calendar::update_room(&req, id, &room_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn archive_room(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageRooms);
    let s = Spec { tab: "rooms", key: format!("room-{id}"), notice: "room-archived", form: Form::default(), banner_only: true, saved: None };
    let result = calendar::archive_room(&req, id).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_state_names_its_fields_by_prefix_and_shows_typed_values_after_a_refusal() {
        let state = FormState::new("year-new", "/x".into(), &[("label", String::new()), ("days", String::new())]);
        assert_eq!(state.name("label"), "year-new_label");
        assert_eq!(state.v("label"), "");
        assert!(!state.open);

        let typed = Form::parse(b"label=2026&days=1&days=6").scoped("");
        let view = View {
            target: "year-new".into(),
            form: Some(typed),
            errors: BTreeMap::from([("label".to_string(), "taken".to_string())]),
            ..View::default()
        };
        let refused = state.clone().overlay(&view);
        assert!(refused.open);
        assert_eq!(refused.v("label"), "2026");
        assert_eq!(refused.e("label"), "taken");
        assert!(refused.has("days", "6") && refused.has("days", "1") && !refused.has("days", "3"));

        // Another form of the page is untouched.
        let other = FormState::new("year-7", "/y".into(), &[("label", "saved".into())]).overlay(&view);
        assert!(!other.open);
        assert_eq!(other.v("label"), "saved");
        assert_eq!(other.e("label"), "");
    }

    #[test]
    fn the_last_day_typed_becomes_the_exclusive_end() {
        let form = Form::parse(b"label=x&starts_on=2027-03-10&ends_on=2027-03-14");
        let range = range_of(&form);
        assert_eq!(range.ends_on, "2027-03-15");
        // Something that is not a date goes through as typed, for the rules to refuse.
        assert_eq!(range_of(&Form::parse(b"ends_on=soon")).ends_on, "soon");
        assert_eq!(range_of(&Form::parse(b"ends_on=")).ends_on, "");
    }

    #[test]
    fn a_programme_with_no_day_ticked_uses_the_school_default() {
        assert_eq!(programme_of(&Form::parse(b"name=x"), true).teaching_days, None);
        assert_eq!(programme_of(&Form::parse(b"name=x&days=6&days=1"), true).teaching_days, Some(vec![6, 1]));
        assert_eq!(programme_of(&Form::parse(b"name=x&days=nope"), true).teaching_days, Some(vec![0]));
        assert_eq!(programme_of(&Form::parse(b"name=x"), false).enabled, Some(false));
        assert_eq!(programme_of(&Form::parse(b"name=x&enabled=1"), false).enabled, Some(true));
        assert_eq!(programme_of(&Form::parse(b"name=x"), true).enabled, None);
    }

    #[test]
    fn unknown_tabs_and_notices_fall_back() {
        assert_eq!(tab_of(Some("rooms")), "rooms");
        assert_eq!(tab_of(Some("../etc")), "years");
        assert_eq!(tab_of(None), "years");
        assert_eq!(notice_key("room-added"), Some("room-added"));
        assert_eq!(notice_key("<script>"), None);
    }
}
