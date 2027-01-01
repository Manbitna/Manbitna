//! The weekly timetable, web (feature 003 US4 T085; contracts/web-routes.md "Timetable"; FR-011 to FR-014).
//!
//! `GET …/office/timetables/regular` lists the versions (the current regular timetable, the draft, the special ones,
//! the history) and creates a draft, blank or cloned, regular or special. `…/timetables/{id}` is the **editor**:
//! a seven-day table with an ordinary-link phone day switcher and a sheet with the slot form. The island
//! `static/js/timetable-grid.js` adds drag-and-resize editing on a wide screen. A clash answers on the
//! form, naming what is booked; a teacher with no assignment offers "assign this teacher and continue". The
//! preview (`…/publish`) says who is affected; publishing shows the generation progress, which is polled every 5
//! seconds until the last 14-day window is done (`…/publications/{id}`).
//!
//! Drafts are the office's: a teacher, a student and a guardian get the 403 page on every route here. Every
//! write calls `crate::timetable`, which the JSON API calls too. No page shows a phone number or a pay field.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::timetable::preview::Plan;
use db::timetable::publish::PublicationRow;
use db::timetable::slots::{PreviewSlot, SlotRow};
use db::timetable::versions::TimetableRow;
use crate::data_view::{Action as RowAction, DataView, DvColumn, ListDef, ListState, Part, Row, RowActions};
use crate::services::Services;
use crate::timetable::governing;
use crate::web::listing;
use domain::Action;
use domain::calendar::{exclusive_end, inclusive_end};
use domain::timetable::{Blocking, BlockingCode, ChangeKind, Clash, WarningCode};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::{Auth, Target};
use crate::calendar::Refused;
use crate::forms::{Form, url_encode};
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::TimetableQueue;
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::render::SchoolFormat;
use crate::timetable::{self as service, CreateForm, Editor, Failed, LoadError, PublishForm, SlotChangeForm, SlotForm, UpdateForm};
use crate::schedule::{AxisInput, AxisMode, WeekAxis, WeekLesson, week_axis};
use crate::timetable_changes::{Subject, governing_regular};
use crate::ui::{Cell, Detail as Fact, HeaderAction};
use axum::response::IntoResponse;
use chrono::{Datelike, NaiveDate, NaiveTime};
use db::timetable::slots::HourChange;
use db::timetable_changes::facts;
use db::tokio_postgres::types::Type;
use crate::ui_forms::{Choice, DateCfg, keep_current};
use crate::web::office::staff::{FormView, Typed};
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{no_store, render, see_other};

#[cfg(test)]
mod classification_tests {
    use super::*;
    use chrono::NaiveDate;
    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, day).unwrap()
    }
    fn version(id: u128, kind: &str, status: &str, from: u32, to: Option<u32>) -> TimetableRow {
        TimetableRow {
            id: Uuid::from_u128(id),
            kind: kind.into(),
            status: status.into(),
            label: id.to_string(),
            effective_from: date(from),
            effective_to: to.map(date),
            based_on_id: None,
            replaces_id: None,
            publication_id: None,
            published_at: None,
            closed_reason: None,
            slot_count: 0,
        }
    }
    #[test]
    fn predecessor_stays_in_force_until_the_replacement_starts() {
        let rows = vec![version(1, "regular", "superseded", 1, Some(15)), version(2, "regular", "published", 15, None)];
        assert_eq!(governing(&rows, date(14)).map(|v| v.id), Some(Uuid::from_u128(1)));
        assert_eq!(governing(&rows, date(15)).map(|v| v.id), Some(Uuid::from_u128(2)));
        assert_eq!(classify(&rows[1], None, date(14)), VersionState::Scheduled);
    }
    #[test]
    fn special_precedes_regular_and_ends_on_its_exclusive_boundary() {
        let rows = vec![version(1, "regular", "published", 1, None), version(2, "special", "published", 5, Some(10))];
        assert_eq!(governing(&rows, date(9)).unwrap().id, Uuid::from_u128(2));
        assert_eq!(governing(&rows, date(10)).unwrap().id, Uuid::from_u128(1));
        assert_eq!(classify(&rows[1], None, date(10)), VersionState::Past);
    }
    #[test]
    fn discarded_drafts_are_not_preparing_or_in_force() {
        let rows = vec![version(1, "regular", "discarded", 1, None), version(2, "special", "draft", 5, Some(10))];
        assert!(governing(&rows, date(6)).is_none());
        assert_eq!(classify(&rows[0], None, date(6)), VersionState::Hidden);
        assert_eq!(classify(&rows[1], None, date(6)), VersionState::Preparing);
    }
}

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{o}/timetables"), post(create))
        // 066: «الجدول» is the week (timetable_week.rs); the list of timetables it replaced.
        .route(&format!("{o}/timetables/regular"), get(list))
        // «النسخ والمسوّدات» (051 FR-007): the versions, apart from the week.
        .route(&format!("{o}/timetables/versions"), get(list_versions))
        .route(&format!("{o}/timetables/print"), post(print_now))
        .route(&format!("{o}/timetables/past/print"), post(print_past))
        .route(&format!("{o}/timetables/{{id}}"), get(editor).post(update))
        .route(&format!("{o}/timetables/{{id}}/move"), post(move_slot))
        .route(&format!("{o}/timetables/{{id}}/hours"), post(change_hours))
        .route(&format!("{o}/timetables/{{id}}/slots/{{key}}/reset"), post(reset_line))
        .route(&format!("{o}/timetables/{{id}}/slots/{{key}}/blocks"), get(blocks))
        .route(&format!("{o}/timetables/{{id}}/slots"), post(add_slot))
        .route(&format!("{o}/timetable-slots/{{slotId}}"), post(change_slot))
        .route(&format!("{o}/timetable-slots/{{slotId}}/remove"), post(remove_slot))
        .route(&format!("{o}/timetables/{{id}}/discard"), post(discard))
        .route(&format!("{o}/timetables/{{id}}/publish"), get(preview).post(publish))
        .route(&format!("{o}/timetables/{{id}}/withdraw"), post(withdraw))
        .route(&format!("{o}/publications"), get(publications))
        .route(&format!("{o}/publications/print"), post(print_publications))
        .route(&format!("{o}/publications/{{id}}"), get(publication))
}

// ---------------------------------------------------------------------------------------------
// Paths and helpers

fn office_root(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office", actor.role.as_str()))
}

fn base_of(auth: &Auth) -> String {
    match &auth.target {
        Target::Role { slug, role } => school_path(slug, format_args!("/{}/office", role.as_str())),
        Target::Membership(_) => String::new(),
    }
}

fn list_path(actor: &Actor) -> String {
    format!("{}/timetables", office_root(actor))
}

fn regular_path(actor: &Actor) -> String {
    format!("{}/regular", list_path(actor))
}

fn tt_path(actor: &Actor, id: Uuid) -> String {
    format!("{}/{id}", list_path(actor))
}

fn id_of(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params.get(key).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, $action)?;
    };
}

fn db_problem(auth: &Auth) -> impl Fn(db::Error) -> Problem + '_ {
    move |e| auth.internal(e)
}

fn load_problem(e: LoadError, auth: &Auth) -> Problem {
    match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Db(e) => auth.internal(e),
    }
}

fn is_fragment(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request")
}

pub(crate) use crate::schedule::span;

fn dates_text(tr: Translator, fmt: &SchoolFormat, t: &TimetableRow) -> String {
    match t.effective_to {
        None => tr.t_args("timetable-dates-open", &Args::new().str("from", fmt.date(t.effective_from))),
        Some(to) => tr.t_args("timetable-dates-range", &Args::new().str("from", fmt.date(t.effective_from)).str("to", fmt.date(inclusive_end(to)))),
    }
}

fn kind_text(tr: Translator, kind: &str) -> String {
    tr.t(&format!("timetable-kind-{kind}"))
}

fn status_chip(tr: Translator, status: &str) -> (&'static str, String) {
    let kind = match status {
        "published" => "present",
        "draft" => "late",
        _ => "neutral",
    };
    (kind, tr.t(&format!("timetable-status-{status}")))
}

fn notice_text(tr: Translator, query: &HashMap<String, String>) -> Option<String> {
    let key = match query.get("notice").map(String::as_str)? {
        "created" => "timetable-notice-created",
        "saved" => "timetable-notice-saved",
        "discarded" => "timetable-notice-discarded",
        "slot-added" => "timetable-notice-slot-added",
        "slot-saved" => "timetable-notice-slot-saved",
        "slot-removed" => "timetable-notice-slot-removed",
        "published" => "timetable-notice-published",
        "withdrawn" => "timetable-notice-withdrawn",
        "changes-published" => "changes-notice-published",
        _ => return None,
    };
    Some(tr.t(key))
}

/// What a refused request brings back to a page.
#[derive(Default)]
struct View {
    /// The versions page rather than the week.
    versions: bool,
    /// The overview cell whose simultaneous sessions are listed (`weekday-row`).
    pick: Option<String>,
    notice: Option<String>,
    problem: Option<String>,
    typed: Option<Typed>,
    /// What a refused slot clashes with, one line each.
    clashes: Vec<String>,
    /// A teacher with no assignment: offer "assign this teacher and continue".
    offer_assign: bool,
    /// A slot to change, or the sheet to open for a refused add.
    sheet_open: bool,
    /// «إعداد جدول» opened from an empty week (`?prepare=1`).
    prepare: bool,
}

/// The weekday's name and a time, for a line about a slot.
pub(crate) fn day_name(tr: Translator, weekday: i16) -> String {
    tr.t(&format!("weekday-{weekday}"))
}

fn clash_line(tr: Translator, fmt: &SchoolFormat, c: &Clash) -> String {
    tr.t_args(&format!("timetable-clash-{}", c.resource.as_str()), &Args::new().str("name", c.resource_name.clone()).str("group", c.group_label.clone()).str("day", day_name(tr, c.weekday)).str("time", span(fmt, c.start, c.end)))
}

fn blocking_line(tr: Translator, fmt: &SchoolFormat, b: &Blocking) -> String {
    if let Some(c) = &b.clash {
        return clash_line(tr, fmt, c);
    }
    let code = match b.code {
        BlockingCode::TeacherNotAssigned => "teacher_not_assigned",
        BlockingCode::TeacherInactive => "teacher_inactive",
        BlockingCode::SlotClash => "slot_clash",
    };
    tr.t_args(&format!("timetable-blocking-{code}"), &Args::new().str("teacher", b.teacher_name.clone().unwrap_or_default()).str("group", b.group_label.clone()).str("day", day_name(tr, b.weekday)).str("time", span(fmt, b.start, b.end)))
}

// ---------------------------------------------------------------------------------------------
// The list

const DEF: ListDef = ListDef { views: &[], filters: &[], aliases: &[] };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VersionState {
    InForce,
    Preparing,
    Scheduled,
    Period,
    Past,
    Hidden,
}

fn classify(t: &TimetableRow, current: Option<Uuid>, today: chrono::NaiveDate) -> VersionState {
    if t.status == "discarded" {
        return VersionState::Hidden;
    }
    if t.status == "draft" {
        return VersionState::Preparing;
    }
    if current == Some(t.id) {
        return VersionState::InForce;
    }
    if matches!(t.status.as_str(), "published" | "superseded") && t.effective_from > today {
        return VersionState::Scheduled;
    }
    if matches!(t.status.as_str(), "published" | "superseded") && t.effective_to.is_none_or(|to| today < to) {
        return VersionState::Period;
    }
    VersionState::Past
}

/// The versions as two lists: what is in force, being prepared or to come, and the folded past.
struct Versions {
    now: DataView,
    past: DataView,
}

/// The source a draft was copied from, or why it has none.
fn source_text(tr: Translator, rows: &[TimetableRow], t: &TimetableRow) -> String {
    match t.based_on_id {
        Some(id) => rows.iter().find(|r| r.id == id).map(|r| tr.t_args("tt-source-copy", &Args::new().str("name", r.label.clone()))).unwrap_or_else(|| tr.t("tt-source-unknown")),
        None => tr.t("tt-source-blank"),
    }
}

/// `slots` are the lessons of the shown week, which hold every one of the version in force.
#[allow(clippy::too_many_arguments)]
async fn versions(req: &Request<'_>, tr: Translator, fmt: &SchoolFormat, actor: &Actor, rows: &[TimetableRow], slots: &[PreviewSlot], today: chrono::NaiveDate, ids: Option<&[Uuid]>) -> Result<Versions, db::Error> {
    let years = db::calendar::years::list(&req.tx).await?;
    let current = governing(rows, today).map(|s| s.id);
    let can_publish = may(actor, Action::PublishTimetable);
    let base = regular_path(actor);
    let state = ListState::parse(DEF, std::iter::empty());
    let mut now = listing::empty_list(tr, "timetables", tr.t("timetable-title"), base.clone(), &state, tr.t("tt-no-current"));
    now.heading = tr.t("tt-in-force");
    let name = || listing::column(tr, "name", "ui-col-name", 26);
    let dates = || listing::column(tr, "dates", "ui-col-date", 30);
    let kind = || DvColumn { optional: true, ..listing::column(tr, "kind", "timetable-field-kind", 14) };
    let status = || DvColumn { trail: true, ..listing::column(tr, "status", "ui-col-status", 12) };
    now.columns = vec![name(), dates(), DvColumn { optional: true, ..listing::column(tr, "sessions", "records-session", 40) }];
    let mut past = listing::empty_list(tr, "timetables-past", tr.t("tt-past"), base.clone(), &state, tr.t("sched-empty-history"));
    now.print = format!("{}/print", list_path(actor));
    past.print = format!("{}/past/print", list_path(actor));
    past.columns = vec![name(), dates(), kind(), status()];
    let (mut drafts, mut periods): (Vec<Row>, Vec<(chrono::NaiveDate, Row)>) = (Vec::new(), Vec::new());
    for t in rows.iter().filter(|t| listing::chosen(ids, t.id)) {
        let when = dates_text(tr, fmt, t);
        let href = tt_path(actor, t.id);
        let preview = (t.status == "draft" && can_publish).then(|| RowAction::link("eye", tr.t("tt-preview"), format!("{href}/publish")));
        let row = |cells: Vec<Cell>, state: &str| Row {
            id: t.id.to_string(),
            name: t.label.clone(),
            href: href.clone(),
            second: when.clone(),
            cells,
            actions: RowActions { button: preview.clone(), items: Vec::new() },
            testid: "tt-row".into(),
            data_state: state.into(),
            ..Row::default()
        };
        let named = || vec![Cell::plain(t.label.clone()), Cell::plain(when.clone())];
        let count = || tr.t_args("timetable-slot-count", &Args::new().num("count", t.slot_count));
        let (chip_kind, chip_label) = status_chip(tr, &t.status);
        let period = |scheduled: bool| {
            let chip = if scheduled { Cell::chip("neutral", tr.t("tt-scheduled")) } else { Cell::chip(chip_kind, chip_label.clone()) };
            let mut cells = named();
            cells.extend([Cell::plain(kind_text(tr, &t.kind)), chip]);
            row(cells, "period")
        };
        match classify(t, current, today) {
            VersionState::InForce => {
                let groups = slots.iter().filter(|s| s.slot.timetable_id == t.id).map(|s| s.slot.group_id).collect::<std::collections::BTreeSet<_>>().len();
                let sessions = tr.t_args("tt-weekly-count", &Args::new().num("count", t.slot_count));
                let groups = tr.t_args("tt-group-count", &Args::new().num("count", groups as i64));
                let mut cells = named();
                cells.push(Cell::plain(tr.t_args("tt-stats", &Args::new().str("sessions", sessions).str("groups", groups))));
                now.rows.push(row(cells, "current"));
                if t.kind == "special" {
                    periods.push((t.effective_from, period(false)));
                }
            }
            VersionState::Preparing => {
                let mut cells = named();
                cells.extend([Cell::plain(kind_text(tr, &t.kind)), Cell::plain(source_text(tr, rows, t)), Cell::plain(count())]);
                drafts.push(row(cells, "draft"));
                if t.kind == "special" {
                    periods.push((t.effective_from, period(false)));
                }
            }
            VersionState::Scheduled | VersionState::Period => periods.push((t.effective_from, period(t.effective_from > today))),
            VersionState::Hidden => {}
            VersionState::Past => {
                let mut cells = named();
                cells.extend([Cell::plain(kind_text(tr, &t.kind)), Cell::chip(chip_kind, chip_label.clone())]);
                past.rows.push(row(cells, "past"));
            }
        }
    }
    periods.sort_by_key(|(date, _)| *date);
    let mut last = String::new();
    let periods = periods
        .into_iter()
        .map(|(date, mut row)| {
            let label = years.iter().find(|y| y.starts_on <= date && date < y.ends_on).map(|y| y.label.clone()).unwrap_or_else(|| fmt.date(date));
            if label != last {
                row.day = Some((label.clone(), String::new()));
                last = label;
            }
            // A special period being prepared is in both tables: one checkbox value, two rows.
            row
        })
        .collect();
    now.more = vec![
        Part {
            heading: tr.t("tt-preparing"),
            columns: vec![name(), dates(), kind(), DvColumn { optional: true, ..listing::column(tr, "source", "timetable-field-source", 26) }, listing::column(tr, "sessions", "records-session", 14)],
            rows: drafts,
            empty: tr.t("tt-no-draft"),
        },
        Part { heading: tr.t("tt-periods"), columns: vec![name(), dates(), kind(), status()], rows: periods, empty: tr.t("tt-no-periods") },
    ];
    Ok(Versions { now: listing::paged(now, &state, fmt), past: listing::paged(past, &state, fmt) })
}

/// The versions on paper. The web prints the list or the folded past; the API, whose apps show one
/// list, prints both (`past` is `None`).
pub(crate) async fn document(req: Request<'_>, auth: &Auth, services: &Services, past: Option<bool>, form: &Form) -> Result<Response, Problem> {
    allow(auth, &req.actor, Action::ViewDraftTimetable)?;
    let ids = listing::selection(form);
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::timetable::today(&req).await.map_err(db_problem(auth))?;
    let rows = db::timetable::versions::list(&req.tx, None, None).await.map_err(db_problem(auth))?;
    let slots = week_slots(&req, actor, &rows, today).await.map_err(db_problem(auth))?.1;
    let lists = versions(&req, tr, &fmt, actor, &rows, &slots, today, ids.as_deref()).await.map_err(db_problem(auth))?;
    let list = match past {
        Some(true) => lists.past,
        Some(false) => lists.now,
        None => {
            let mut all = lists.now;
            all.more.push(Part { heading: tr.t("tt-past"), columns: lists.past.columns, rows: lists.past.rows, empty: String::new() });
            all
        }
    };
    let table = listing::printed(&list, &ListState::parse(DEF, std::iter::empty()), &fmt, "timetables", "timetable-title", Vec::new(), ids.is_some());
    listing::print(req, auth, services, form, table).await
}

async fn week_slots(req: &Request<'_>, actor: &Actor, rows: &[TimetableRow], today: chrono::NaiveDate) -> Result<((chrono::NaiveDate, chrono::NaiveDate), Vec<PreviewSlot>), db::Error> {
    let week = crate::schedule::week_window(None, today, domain::calendar::week_start(&actor.school.weekend_days));
    let ids = crate::timetable::week_versions(rows, None, week.0);
    Ok((week, db::timetable::slots::list_many(&req.tx, &ids).await?))
}

async fn print_now(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    document(req, &auth, &services, Some(false), &Form::parse(&body)).await
}

async fn print_past(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    document(req, &auth, &services, Some(true), &Form::parse(&body)).await
}

#[derive(Template)]
#[template(path = "office/timetables.html")]
#[allow(dead_code)]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    date_cfg: DateCfg,
    list: DataView,
    past: DataView,
    manage: bool,
    can_edit_regular: bool,
    create: FormView,
    kinds: Vec<Choice>,
    sources: Vec<Choice>,
    publications_href: String,
    regular_href: String,
    axis: WeekAxis,
    pick: String,
    picks: Vec<(String, Vec<Choice>)>,
    regular_summary: String,
    has_regular: bool,
    preview_action: String,
    add_href: String,
    return_to: String,
    digits: &'static str,
    create_open: bool,
    no_source: bool,
    regular_draft: bool,
    can_publish: bool,
    regular_draft_href: String,
    /// The versions and the form that prepares one, instead of the week.
    versions_page: bool,
    drafts_href: String,
}

fn parse_subject(raw: Option<&str>) -> (Subject, String) {
    let raw = raw.unwrap_or("school");
    let (kind, id) = raw.split_once(':').unwrap_or((raw, ""));
    match (kind, Uuid::parse_str(id)) {
        ("group", Ok(id)) => (Subject::Group(id), format!("group:{id}")),
        ("teacher", Ok(id)) => (Subject::Teacher(id), format!("teacher:{id}")),
        ("room", Ok(id)) => (Subject::Room(id), format!("room:{id}")),
        _ => (Subject::School, "school".into()),
    }
}

fn slot_matches(subject: Subject, s: &SlotRow) -> bool {
    match subject {
        Subject::School => true,
        Subject::Group(id) => s.group_id == id,
        Subject::Teacher(id) => s.teacher_id == Some(id),
        Subject::Room(id) => s.room_id == Some(id),
    }
}

struct RegularView {
    axis: WeekAxis,
    pick: String,
    picks: Vec<(String, Vec<Choice>)>,
    summary: String,
    has_regular: bool,
    return_to: String,
    add_href: String,
}

async fn build_regular(req: &Request<'_>, auth: &Auth, tr: Translator, fmt: &SchoolFormat, actor: &Actor, today: NaiveDate, query: &HashMap<String, String>, can_edit: bool) -> Result<RegularView, Problem> {
    let week_start = domain::calendar::week_start(&actor.school.weekend_days);
    let from = facts::week_of(today, week_start);
    let ctx = facts::context(req, from, &[]).await.map_err(db_problem(auth))?;
    let (subject, pick) = parse_subject(query.get("subject").map(String::as_str));
    let mode = AxisMode::parse(query.get("view").map(String::as_str));
    let cluster = query.get("cluster").map(String::as_str);
    let open = query.get("day").map(String::as_str);
    let tt = governing_regular(&ctx, today);
    let all_slots = match tt {
        Some(tt) => db::timetable::slots::list(&req.tx, tt.id, today.max(tt.from)).await.map_err(db_problem(auth))?,
        None => Vec::new(),
    };
    let mut matched: HashMap<Uuid, Uuid> = HashMap::new();
    if let Some(tt) = tt {
        let keys: Vec<Uuid> = all_slots.iter().map(|s| s.slot_key).collect();
        if !keys.is_empty() {
            let rows = req
                .tx
                .query_typed(
                    "SELECT DISTINCT ON (s.slot_key) s.slot_key, s.id \
                       FROM sessions s \
                       JOIN timetable_slots sl ON sl.school_id = s.school_id AND sl.id = s.timetable_slot_id \
                      WHERE s.school_id = (SELECT app.current_school_id()) \
                        AND sl.timetable_id = $1 \
                        AND s.slot_key = ANY ($2) \
                        AND s.session_date >= $3 \
                        AND s.status IN ('scheduled', 'changed') \
                      ORDER BY s.slot_key, (cardinality(s.overridden) > 0), s.session_date, s.id",
                    &[(&tt.id, Type::UUID), (&keys, Type::UUID_ARRAY), (&today, Type::DATE)],
                )
                .await
                .map_err(|e| auth.internal(e))?;
            for r in rows {
                let key: Uuid = r.try_get(0).map_err(|e| auth.internal(e))?;
                let sid: Uuid = r.try_get(1).map_err(|e| auth.internal(e))?;
                matched.insert(key, sid);
            }
        }
    }
    let shown: Vec<&SlotRow> = all_slots.iter().filter(|s| slot_matches(subject, s)).collect();
    let group_count = shown.iter().map(|s| s.group_id).collect::<std::collections::BTreeSet<_>>().len() as i64;
    let summary = tr.t_args(
        "wg-recurring-summary",
        &Args::new()
            .str("sessions", tr.t_args("tt-overview-count", &Args::new().num("count", shown.len() as i64)))
            .str("groups", tr.t_args("tt-group-count", &Args::new().num("count", group_count))),
    );
    let root = office_root(actor);
    let here = regular_path(actor);
    let return_to = match (pick == "school", mode) {
        (true, AxisMode::Overview) => here.clone(),
        (false, AxisMode::Overview) => format!("{here}?subject={}", url_encode(&pick)),
        (true, AxisMode::Focus) => format!("{here}?view=focus"),
        (false, AxisMode::Focus) => format!("{here}?subject={}&view=focus", url_encode(&pick)),
    };
    let encoded_return = url_encode(&return_to);
    let lessons: Vec<WeekLesson> = shown
        .iter()
        .map(|s| {
            let session_id = matched.get(&s.slot_key).copied();
            let fallback_href = format!("{root}/timetables/{}?day={}&slot={}#slot-sheet", s.timetable_id, s.weekday, s.id);
            let (href, movable) = match (can_edit, session_id) {
                (true, Some(sid)) => (
                    format!("{root}/timetable-lessons/{sid}?regular=1&return_to={encoded_return}"),
                    format!("{root}/timetable-lessons/{sid}/blocks?week={from}"),
                ),
                _ => (fallback_href, String::new()),
            };
            WeekLesson {
                id: session_id.unwrap_or(s.id).to_string(),
                date: ctx.day_in(from, s.weekday),
                start: s.start_time,
                end: s.end_time,
                group: s.group_label.clone(),
                teacher: s.teacher_name.clone().unwrap_or_default(),
                room: s.room_name.clone().unwrap_or_default(),
                mark: String::new(),
                cancelled: false,
                extra: false,
                highlighted: false,
                href,
                movable,
            }
        })
        .collect();
    let mut hours: Vec<(NaiveTime, NaiveTime)> = all_slots.iter().map(|s| (s.start_time, s.end_time)).collect();
    hours.sort();
    hours.dedup();
    let calendar: Vec<_> = (0..7)
        .map(|n| from + chrono::Days::new(n))
        .map(|date| {
            let rest = actor.school.weekend_days.contains(&(date.weekday().number_from_monday() as i16));
            db::timetable::reads::CalendarDay { date, rest, ..Default::default() }
        })
        .collect();
    let now = (from - chrono::Days::new(1)).and_time(NaiveTime::MIN);
    let base = if pick == "school" { here.clone() } else { format!("{here}?subject={}", url_encode(&pick)) };
    let axis = week_axis(
        AxisInput {
            from,
            now,
            open,
            mode,
            recurring: true,
            cluster,
            unavailable: &[],
            read_only: !can_edit,
            base: &base,
            calendar: &calendar,
            hours: &hours,
            lessons: &lessons,
            places: &[],
        },
        tr,
        fmt,
    );
    let mut groups: Vec<(&String, Uuid)> = ctx.groups.iter().map(|(id, g)| (&g.name, *id)).collect();
    groups.sort();
    let picks = vec![
        (tr.t("groups-title"), groups.into_iter().map(|(n, id)| Choice::new(format!("group:{id}"), n.clone())).collect()),
        (tr.t("teachers-directory-title"), ctx.staff.iter().filter(|s| s.teaching).map(|s| Choice::new(format!("teacher:{}", s.id), s.name.clone())).collect()),
        (tr.t("calendar-tab-rooms"), ctx.rooms.iter().map(|r| Choice::new(format!("room:{}", r.id), r.name.clone())).collect()),
    ];
    let add_href = format!("{root}/timetable-lessons/new?regular=1&return_to={encoded_return}&subject={}", url_encode(&pick));
    Ok(RegularView { axis, pick, picks, summary, has_regular: tt.is_some(), return_to, add_href })
}

async fn build_list(req: &Request<'_>, auth: &Auth, query: &HashMap<String, String>, view: &View) -> Result<ListPage, Problem> {
    let actor = &req.actor;
    // A refused «إعداد جدول» comes back to the page that holds its sheet.
    let versions_page = view.versions || view.typed.is_some();
    let title = crate::page::translator_for_actor(actor).t(if versions_page { "place-versions" } else { "timetable-title" });
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let shell = if versions_page { shell.within("changes") } else { shell };
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::timetable::today(req).await.map_err(db_problem(auth))?;
    let can_edit_regular = may(actor, Action::ManageSessionChanges);
    let regular_href = regular_path(actor);
    let (lists, regular, source, regular_draft, kinds, sources, regular_draft_href) = if versions_page {
        let rows = db::timetable::versions::list(&req.tx, None, None).await.map_err(db_problem(auth))?;
        let source = governing(&rows, today);
        let (_, slots) = week_slots(req, actor, &rows, today).await.map_err(db_problem(auth))?;
        let regular_draft = rows.iter().any(|t| t.kind == "regular" && t.status == "draft");
        let lists = versions(req, tr, &fmt, actor, &rows, &slots, today, None).await.map_err(db_problem(auth))?;
        let kinds = vec![Choice::new("regular", kind_text(tr, "regular")), Choice::new("special", kind_text(tr, "special"))];
        let mut sources = Vec::new();
        if let Some(s) = source {
            sources.push(Choice::new(s.id.to_string(), tr.t_args("tt-source-current", &Args::new().str("name", s.label.clone()))));
        }
        sources.push(Choice::new("", tr.t("tt-source-blank")));
        sources.extend(rows.iter().filter(|t| t.status != "discarded" && source.is_none_or(|s| s.id != t.id)).map(|t| Choice::new(t.id.to_string(), format!("{} · {}", t.label, dates_text(tr, &fmt, t)))));
        let draft_href = rows.iter().find(|t| t.status == "draft" && t.kind == "regular").map(|t| tt_path(actor, t.id)).unwrap_or_default();
        let regular = RegularView { axis: WeekAxis::default(), pick: "school".into(), picks: Vec::new(), summary: String::new(), has_regular: false, return_to: regular_href.clone(), add_href: String::new() };
        (lists, regular, source.map(|s| s.id), regular_draft, kinds, sources, draft_href)
    } else {
        let regular = build_regular(req, auth, tr, &fmt, actor, today, query, can_edit_regular).await?;
        let state = ListState::parse(DEF, std::iter::empty());
        let blank = |id| listing::empty_list(tr, id, String::new(), regular_href.clone(), &state, String::new());
        let empty = Versions { now: blank("timetables"), past: blank("timetables-past") };
        (empty, regular, None, false, Vec::new(), Vec::new(), String::new())
    };
    let create = FormView::new(
        "create",
        list_path(actor),
        &[
            ("kind", if regular_draft { "special" } else { "regular" }.to_string()),
            ("label", String::new()),
            ("effective_from", String::new()),
            ("effective_to", String::new()),
            ("clone_from_id", source.map(|id| id.to_string()).unwrap_or_default()),
        ],
    )
    .overlay(view.typed.as_ref());
    Ok(ListPage {
        layout,
        tr,
        shell,
        title,
        no_actions: if may(actor, Action::ManageTimetable) && versions_page { vec![HeaderAction { icon: "plus".into(), label: tr.t("tt-prepare"), href: "#prepare-sheet".into() }] } else { Vec::new() },
        back_href: String::new(),
        notice: view.notice.clone(),
        problem: view.problem.clone(),
        date_cfg: date_cfg(actor, tr),
        list: lists.now,
        past: lists.past,
        manage: may(actor, Action::ManageTimetable),
        can_edit_regular,
        create,
        kinds,
        sources,
        publications_href: format!("{}/publications", office_root(actor)),
        regular_href,
        axis: regular.axis,
        pick: regular.pick,
        picks: regular.picks,
        regular_summary: regular.summary,
        has_regular: regular.has_regular,
        preview_action: format!("{}/timetable-changes/preview", office_root(actor)),
        add_href: regular.add_href,
        return_to: regular.return_to,
        digits: if actor.school.digit_system == "arab" { "arab" } else { "latn" },
        versions_page,
        drafts_href: format!("{}/changes", office_root(actor)),
        create_open: view.typed.is_some() || view.prepare,
        no_source: source.is_none(),
        regular_draft,
        can_publish: may(actor, Action::PublishTimetable),
        regular_draft_href,
    })
}

async fn list_versions(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let tr = crate::page::translator_for_actor(&req.actor);
    let view = View { versions: true, prepare: query.contains_key("prepare"), notice: notice_text(tr, &query), ..View::default() };
    let page = build_list(&req, &auth, &query, &view).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let tr = crate::page::translator_for_actor(&req.actor);
    let view = View { notice: notice_text(tr, &query), pick: query.get("pick").cloned(), ..View::default() };
    let page = build_list(&req, &auth, &query, &view).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The refusals of this module, as the status, the field messages and a banner.
struct Shown {
    code: ProblemCode,
    status: StatusCode,
    errors: BTreeMap<String, String>,
    banner: String,
    clashes: Vec<String>,
    offer_assign: bool,
}

fn show(failed: Failed, tr: Translator, fmt: &SchoolFormat, auth: &Auth) -> Result<Shown, Problem> {
    let mut shown = Shown { code: ProblemCode::ValidationFailed, status: StatusCode::UNPROCESSABLE_ENTITY, errors: BTreeMap::new(), banner: String::new(), clashes: Vec::new(), offer_assign: false };
    match failed {
        Failed::HoursOverlap(a, b) => {
            shown.banner = tr.t_args("tt-hours-overlap", &Args::new().str("first", span(fmt, a.0, a.1)).str("second", span(fmt, b.0, b.1)));
        }
        Failed::Refused(Refused::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Failed::Refused(Refused::Internal(cause)) => return Err(auth.internal(cause)),
        Failed::Refused(Refused::Invalid(errors)) => {
            shown.banner = tr.t("problem-validation-failed");
            shown.errors = errors.iter().map(|(f, k)| ((*f).to_string(), tr.t(k))).collect();
        }
        Failed::Refused(Refused::Code { code, field }) => {
            shown.code = code;
            shown.status = code.status();
            shown.banner = tr.t(code.title_key());
            shown.offer_assign = code == ProblemCode::TeacherNotAssigned;
            if let Some(field) = field {
                shown.errors.insert(field.to_string(), tr.t(code.title_key()));
            }
        }
        Failed::Clash(rows) => {
            shown.code = ProblemCode::SlotClash;
            shown.status = ProblemCode::SlotClash.status();
            shown.banner = tr.t(ProblemCode::SlotClash.title_key());
            shown.clashes = rows.iter().map(|c| clash_line(tr, fmt, c)).collect();
        }
        Failed::Blocked(items) => {
            shown.code = ProblemCode::PublicationBlocked;
            shown.status = ProblemCode::PublicationBlocked.status();
            shown.banner = tr.t(ProblemCode::PublicationBlocked.title_key());
            shown.clashes = items.iter().map(|b| blocking_line(tr, fmt, b)).collect();
        }
        Failed::Orphans(n) => {
            shown.code = ProblemCode::PublicationBlocked;
            shown.status = ProblemCode::PublicationBlocked.status();
            shown.banner = tr.t_args("timetable-error-confirm-one-offs", &Args::new().num("count", n));
        }
    }
    Ok(shown)
}

async fn create(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let form = Form::parse(&body).scoped("create_");
    // The form asks for the last covered day of a special timetable; the database stores the day after.
    let last = form.text("effective_to");
    let to = match domain::calendar::parse_date(&last) {
        Ok(day) => exclusive_end(day).to_string(),
        Err(_) => last.clone(),
    };
    // Without a name, the dates name it (FR-037).
    let mut label = form.text("label");
    if label.trim().is_empty()
        && let Ok(from) = domain::calendar::parse_date(&form.text("effective_from"))
    {
        let tr = crate::page::translator_for_actor(&req.actor);
        let fmt = SchoolFormat::new(&req.actor.school, tr);
        label = match domain::calendar::parse_date(&last) {
            Ok(day) => tr.t_args("timetable-dates-range", &Args::new().str("from", fmt.date(from)).str("to", fmt.date(day))),
            Err(_) => tr.t_args("timetable-dates-open", &Args::new().str("from", fmt.date(from))),
        };
    }
    let input = CreateForm { kind: form.text("kind"), label, effective_from: form.text("effective_from"), effective_to: to, clone_from_id: form.text("clone_from_id") };
    let id = uuid_v7((config.now_ms)());
    match service::create(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/{id}?notice=created", base_of(&auth))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            let tr = crate::page::translator_for_actor(&req.actor);
            let fmt = SchoolFormat::new(&req.actor.school, tr);
            let shown = show(failed, tr, &fmt, &auth)?;
            let typed = Typed { key: "create".into(), form, errors: shown.errors };
            let view = View { problem: Some(shown.banner), typed: Some(typed), ..View::default() };
            let page = build_list(&req, &auth, &HashMap::new(), &view).await?;
            Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The editor

/// A warning and the lessons it is about, each a link to its slot in the editor (003 FR-028). Never a pupil's name.
pub struct WarningView {
    pub text: String,
    pub lessons: Vec<(String, String)>,
}

/// `me` is the draft's own page; a published version, whose slots open this week's session, names them without a link.
fn warning_views(tr: Translator, fmt: &SchoolFormat, me: Option<&str>, slots: &[SlotRow], check: &db::timetable::check::Check) -> Vec<WarningView> {
    check
        .warnings
        .iter()
        .map(|w| WarningView {
            text: crate::api::timetable::warning_text(w, tr),
            lessons: slots
                .iter()
                .filter(|s| w.slot_ids.contains(&s.id))
                .map(|s| {
                    let mut line = format!("{} · {} {}", s.group_label, day_name(tr, s.weekday), span(fmt, s.start_time, s.end_time));
                    if let Some(teacher) = &s.teacher_name {
                        line.push_str(" · ");
                        line.push_str(teacher);
                    }
                    (line, me.map(|me| format!("{me}?day={}&slot={}#slot-sheet", s.weekday, s.id)).unwrap_or_default())
                })
                .collect(),
        })
        .collect()
}

/// The short word a warning puts on a slot (never colour alone).
fn mark_word(tr: Translator, code: WarningCode) -> String {
    tr.t(&format!("timetable-mark-{}", code.as_str()))
}

fn slot_marks(tr: Translator, editor: &Editor, slot: Uuid) -> Vec<String> {
    editor.check.warnings.iter().filter(|w| w.slot_ids.contains(&slot)).map(|w| mark_word(tr, w.code)).collect()
}

fn slot_sub(s: &SlotRow) -> String {
    [s.teacher_name.clone(), s.room_name.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// 038 FR-051: choosing the date to cancel, for a slot of a published timetable only.
fn slot_cancel(actor: &Actor, editor: &Editor, slot: Uuid, here: &str) -> String {
    if editor.row.status == "published" && may(actor, Action::ManageSessionChanges) {
        crate::page::with_return(&format!("{}/slots/{slot}/cancel", tt_path(actor, editor.row.id)), here)
    } else {
        String::new()
    }
}

/// The version as a week to scale (066 FR-038, 067 FR-021): a prepared one takes the same gestures as the week;
/// a published one is only read. The days shown are the first week it holds from today.
#[allow(clippy::too_many_arguments)]
fn axis_of(tr: Translator, fmt: &SchoolFormat, actor: &Actor, editor: &Editor, asked_day: Option<&str>, mode: AxisMode, cluster: Option<&str>, subject: Subject, pick: &str, live: &HashMap<Uuid, Uuid>) -> (NaiveDate, WeekAxis) {
    let me = tt_path(actor, editor.row.id);
    let can_edit = editor.row.status == "draft" && may(actor, Action::ManageTimetable);
    let week_start = domain::calendar::week_start(&actor.school.weekend_days);
    let first = editor.row.effective_from.max(editor.today);
    let from = facts::week_of(first, week_start);
    let day_of = |weekday: i16| from + chrono::Days::new((weekday - week_start).rem_euclid(7) as u64);
    let lessons: Vec<WeekLesson> = editor
        .slots
        .iter()
        .filter(|s| slot_matches(subject, s))
        .map(|s| WeekLesson {
            id: s.id.to_string(),
            date: day_of(s.weekday),
            start: s.start_time,
            end: s.end_time,
            group: s.group_label.clone(),
            teacher: s.teacher_name.clone().unwrap_or_default(),
            room: s.room_name.clone().unwrap_or_default(),
            mark: slot_marks(tr, editor, s.id).join(" · "),
            cancelled: false,
            extra: false,
            highlighted: false,
            // A lesson of this week opens its register; anything else its own details.
            href: match live.get(&s.id) {
                Some(session) => crate::page::with_return(&school_path(&actor.school.slug, format_args!("/{}/sessions/{session}/register", actor.role.as_str())), &format!("{me}?day={}", s.weekday)),
                None => format!("{me}?day={}&slot={}#slot-sheet", s.weekday, s.id),
            },
            movable: if can_edit { format!("{me}/slots/{}/blocks", s.id) } else { String::new() },
        })
        .collect();
    let hours: Vec<_> = editor.slots.iter().map(|s| (s.start_time, s.end_time)).collect();
    let base = if pick == "school" { me.clone() } else { format!("{me}?subject={}", url_encode(pick)) };
    // Nothing of a weekly pattern is past, so the clock is before the week.
    let now = (from - chrono::Days::new(1)).and_time(NaiveTime::MIN);
    let open = asked_day.map(String::from).or_else(|| (!live.is_empty()).then(|| editor.today.weekday().number_from_monday().to_string()));
    // A weekly pattern has no holidays, but its rest days say why they are empty (FR-003).
    let calendar: Vec<_> = (0..7)
        .map(|n| from + chrono::Days::new(n))
        .map(|date| {
            let rest = actor.school.weekend_days.contains(&(date.weekday().number_from_monday() as i16));
            db::timetable::reads::CalendarDay { date, rest, ..Default::default() }
        })
        .collect();
    let axis = week_axis(
        AxisInput {
            from,
            now,
            open: open.as_deref(),
            mode,
            recurring: true,
            cluster,
            unavailable: &[],
            read_only: !can_edit,
            base: &base,
            calendar: &calendar,
            hours: &hours,
            lessons: &lessons,
            places: &[],
        },
        tr,
        fmt,
    );
    (from, axis)
}

pub struct SlotSheet {
    pub form: FormView,
    pub editing: bool,
    pub title: String,
    pub open: bool,
    pub groups: Vec<Choice>,
    /// 008 FR-012: shown in place of the form while the school has no group.
    pub missing: Option<crate::setup::Missing>,
    pub days: Vec<Choice>,
    pub teachers: Vec<Choice>,
    pub rooms: Vec<Choice>,
    pub revision: String,
    pub clashes: Vec<String>,
    pub offer_assign: bool,
    pub remove_action: String,
    pub readonly: bool,
    pub facts: Vec<Fact>,
    pub cancel_href: String,
    pub close_href: String,
}

#[derive(Template)]
#[template(path = "office/timetable_prepared.html")]
#[allow(dead_code)]
struct EditorPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    facts: Vec<Fact>,
    chip_kind: &'static str,
    chip_label: String,
    is_draft: bool,
    is_published: bool,
    manage: bool,
    publish: bool,
    blocking: Vec<String>,
    warnings: Vec<WarningView>,
    axis: WeekAxis,
    me_href: String,
    pick: String,
    picks: Vec<(String, Vec<Choice>)>,
    add_href: String,
    /// The move a drag sends, on a prepared timetable.
    move_action: String,
    digits: &'static str,
    /// What differs from the timetable it was copied from (FR-038).
    changed: String,
    hours_href: String,
    hours_post: String,
    back_to_week: String,
    hours: Option<Vec<(String, String, String)>>,
    sheet: Option<SlotSheet>,
    change: FormView,
    date_cfg: DateCfg,
    discard_action: String,
    withdraw_action: String,
    publish_href: String,
    history_href: String,
    /// The weekly changes made to it from the week (066 FR-020), each with who and when.
    weekly_changes: Vec<(String, String)>,
}

fn choice_groups(tr: Translator, editor: &Editor) -> Vec<Choice> {
    let mut out = vec![Choice::new("", tr.t("timetable-choose"))];
    out.extend(editor.groups.iter().map(|g| Choice::new(g.id.to_string(), format!("{} · {}", g.label, g.programme_name))));
    out
}

fn choice_teachers(tr: Translator, editor: &Editor, slot: Option<&SlotRow>) -> Vec<Choice> {
    let mut out = vec![Choice::new("", tr.t("timetable-none"))];
    out.extend(crate::staff::choices(&editor.teachers, tr));
    if let Some(s) = slot {
        keep_current(&mut out, s.teacher_id, || tr.t_args("choice-teacher-left", &Args::new().str("name", s.teacher_name.clone().unwrap_or_default())));
    }
    out
}

fn choice_rooms(tr: Translator, editor: &Editor, slot: Option<&SlotRow>) -> Vec<Choice> {
    let mut out = vec![Choice::new("", tr.t("timetable-none"))];
    out.extend(editor.rooms.iter().map(|r| Choice::new(r.id.to_string(), r.name.clone())));
    if let Some(s) = slot {
        keep_current(&mut out, s.room_id, || tr.t_args("choice-room-archived", &Args::new().str("name", s.room_name.clone().unwrap_or_default())));
    }
    out
}

fn choice_days(tr: Translator, editor: &Editor) -> Vec<Choice> {
    let mut choices = vec![Choice::new("", tr.t("timetable-choose"))];
    choices.extend(editor.week_order.iter().map(|d| Choice::new(d.to_string(), day_name(tr, *d))));
    choices
}

/// This week's session of each slot of a published timetable; a draft never links to a register.
async fn live_sessions(req: &Request<'_>, editor: &Editor) -> db::Result<HashMap<Uuid, Uuid>> {
    if editor.row.status != "published" {
        return Ok(HashMap::new());
    }
    let school = &req.actor.school;
    let (from, to) = crate::schedule::week_window(None, school.today, domain::calendar::week_start(&school.weekend_days));
    let slots: Vec<Uuid> = editor.slots.iter().map(|s| s.id).collect();
    db::timetable::reads::slot_sessions(&req.tx, from, to, &slots).await
}

async fn build_editor(req: &Request<'_>, auth: &Auth, id: Uuid, query: &HashMap<String, String>, view: &View) -> Result<EditorPage, Problem> {
    let actor = &req.actor;
    let editor = service::load_editor(req, id).await.map_err(|e| load_problem(e, auth))?;
    let (tr, layout, shell) = chrome(req, auth, &editor.row.label).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let me = tt_path(actor, id);
    let is_draft = editor.row.status == "draft";
    let manage = may(actor, Action::ManageTimetable);

    // A time drawn on the week names its date.
    let drawn = query.get("date").and_then(|d| domain::calendar::parse_date(d).ok()).map(|d| facts::weekday(d));
    let day_asked = query.get("day").and_then(|d| d.parse::<i16>().ok()).filter(|d| (1..=7).contains(d)).or(drawn);
    let typed = view.typed.as_ref();
    let typed_day = typed.filter(|t| t.key == "slot").and_then(|t| t.form.text("weekday").parse::<i16>().ok()).filter(|d| editor.week_order.contains(d));
    let weekday = day_asked.or(typed_day).unwrap_or_else(|| {
        use chrono::Datelike;
        actor.school.today.weekday().number_from_monday() as i16
    });

    // A slot to change: `?slot=`, or the one a refused change was for.
    let slot_id = query.get("slot").and_then(|s| Uuid::parse_str(s).ok());
    let slot = slot_id.and_then(|sid| editor.slots.iter().find(|s| s.id == sid)).cloned();

    // A time drawn or pressed on the week; a single press takes the lesson hour there.
    let time = |name: &str| query.get(name).and_then(|v| NaiveTime::parse_from_str(v, "%H:%M").ok());
    let pressed = time("start").map(|s| match (time("end"), editor.slots.iter().find(|x| x.start_time <= s && s < x.end_time)) {
        (Some(e), _) => (s, e),
        (None, Some(x)) => (x.start_time, x.end_time),
        (None, None) => (s, s + chrono::TimeDelta::hours(1)),
    });
    let (start, end) = pressed.map_or_else(|| ("08:00".to_string(), "09:00".to_string()), |(s, e)| (domain::timetable::format_time(s), domain::timetable::format_time(e)));
    let live = live_sessions(req, &editor).await.map_err(db_problem(auth))?;

    let sheet = ((is_draft && manage) || slot.is_some()).then(|| {
        let editing = slot.is_some();
        let (action, defaults): (String, Vec<(&str, String)>) = match &slot {
            Some(s) => (
                format!("{}/timetable-slots/{}", office_root(actor), s.id),
                vec![
                    ("group_id", s.group_id.to_string()),
                    ("weekday", s.weekday.to_string()),
                    ("start_time", domain::timetable::format_time(s.start_time)),
                    ("end_time", domain::timetable::format_time(s.end_time)),
                    ("teacher_id", s.teacher_id.map(|t| t.to_string()).unwrap_or_default()),
                    ("room_id", s.room_id.map(|r| r.to_string()).unwrap_or_default()),
                    ("revision", s.revision.to_string()),
                ],
            ),
            None => (
                format!("{me}/slots"),
                vec![
                    ("group_id", query.get("group").cloned().unwrap_or_default()),
                    ("weekday", if editor.week_order.contains(&weekday) { weekday.to_string() } else { String::new() }),
                    ("start_time", start.clone()),
                    ("end_time", end.clone()),
                    ("teacher_id", query.get("teacher").cloned().unwrap_or_default()),
                    ("room_id", String::new()),
                    ("revision", String::new()),
                ],
            ),
        };
        let form = FormView::new("slot", action, &defaults).overlay(typed);
        let revision = form.v("revision");
        SlotSheet {
            form,
            editing,
            title: tr.t(if !is_draft || !manage { "wg-session-details" } else if editing { "timetable-slot-change" } else { "timetable-slot-add" }),
            open: view.sheet_open || query.get("new").is_some_and(|v| v == "1") || editing,
            groups: choice_groups(tr, &editor),
            missing: editor.groups.is_empty().then(|| crate::setup::missing(actor, tr, crate::setup::Needs::Group)),
            days: choice_days(tr, &editor),
            teachers: choice_teachers(tr, &editor, slot.as_ref()),
            rooms: choice_rooms(tr, &editor, slot.as_ref()),
            revision,
            clashes: view.clashes.clone(),
            offer_assign: view.offer_assign,
            remove_action: slot.as_ref().map(|s| format!("{}/timetable-slots/{}/remove", office_root(actor), s.id)).unwrap_or_default(),
            readonly: !is_draft || !manage,
            close_href: format!("{me}?day={weekday}"),
            cancel_href: slot.as_ref().map(|s| slot_cancel(actor, &editor, s.id, &format!("{me}?day={weekday}"))).unwrap_or_default(),
            facts: slot
                .as_ref()
                .map(|s| {
                    vec![
                        Fact { label: tr.t("timetable-field-group"), value: s.group_label.clone(), ltr: false },
                        Fact { label: tr.t("timetable-field-day"), value: day_name(tr, s.weekday), ltr: false },
                        Fact { label: tr.t("wg-time-axis"), value: span(&fmt, s.start_time, s.end_time), ltr: true },
                        Fact {
                            label: tr.t("timetable-field-teacher"),
                            value: s.teacher_name.clone().unwrap_or_else(|| tr.t("schedule-no-teacher")),
                            ltr: false,
                        },
                        Fact { label: tr.t("timetable-field-room"), value: s.room_name.clone().unwrap_or_else(|| tr.t("schedule-no-room")), ltr: false },
                    ]
                })
                .unwrap_or_default(),
        }
    });

    let facts = vec![
        Fact { label: tr.t("timetable-fact-kind"), value: kind_text(tr, &editor.row.kind), ltr: false },
        Fact { label: tr.t("timetable-fact-dates"), value: dates_text(tr, &fmt, &editor.row), ltr: false },
        Fact { label: tr.t("timetable-fact-slots"), value: fmt.digits(&editor.row.slot_count.to_string()), ltr: false },
    ];
    let (chip_kind, chip_label) = status_chip(tr, &editor.row.status);
    let blocking = editor.check.blocking.iter().map(|b| blocking_line(tr, &fmt, b)).collect();
    let warnings = warning_views(tr, &fmt, is_draft.then_some(me.as_str()), &editor.slots, &editor.check);
    let change = FormView::new(
        "change",
        me.clone(),
        &[("label", editor.row.label.clone()), ("effective_from", editor.row.effective_from.to_string()), ("effective_to", editor.row.effective_to.map(|d| inclusive_end(d).to_string()).unwrap_or_default())],
    )
    .overlay(typed);
    let asked_day = query.get("day").map(String::as_str);
    let (subject, pick) = parse_subject(query.get("subject").map(String::as_str));
    let mode = AxisMode::parse(query.get("view").map(String::as_str));
    let cluster = query.get("cluster").map(String::as_str);
    let (_, axis) = axis_of(tr, &fmt, actor, &editor, asked_day, mode, cluster, subject, &pick, &live);
    let mut group_choices: Vec<Choice> = editor.groups.iter().map(|g| Choice::new(format!("group:{}", g.id), g.label.clone())).collect();
    group_choices.sort_by(|a, b| a.label.cmp(&b.label));
    let mut teacher_choices: Vec<Choice> = editor.teachers.iter().filter(|t| t.teaching).map(|t| Choice::new(format!("teacher:{}", t.id), t.name())).collect();
    teacher_choices.sort_by(|a, b| a.label.cmp(&b.label));
    let mut room_choices: Vec<Choice> = editor.rooms.iter().map(|r| Choice::new(format!("room:{}", r.id), r.name.clone())).collect();
    room_choices.sort_by(|a, b| a.label.cmp(&b.label));
    let picks = vec![
        (tr.t("groups-title"), group_choices),
        (tr.t("teachers-directory-title"), teacher_choices),
        (tr.t("calendar-tab-rooms"), room_choices),
    ];
    let changed = if is_draft {
        let count = db::timetable::preview::draft_changes(&req.tx, &editor.row).await.map_err(db_problem(auth))?.len();
        match count {
            0 => tr.t("tt-changed-none"),
            n => tr.t_args("tt-changed", &Args::new().num("count", n as i64)),
        }
    } else {
        String::new()
    };
    let hours = (is_draft && manage && query.contains_key("hours")).then(|| {
        let mut all: Vec<_> = editor.slots.iter().map(|s| (s.start_time, s.end_time)).collect();
        all.sort();
        all.dedup();
        let hm = domain::timetable::format_time;
        all.into_iter().map(|(a, b)| (format!("{}|{}", hm(a), hm(b)), hm(a), hm(b))).collect()
    });
    let weekly_changes = db::timetable_changes::list::of_timetable(req, id, 20)
        .await
        .map_err(|e| auth.internal(e))?
        .iter()
        .map(|c| (crate::timetable_changes::sentence(tr, &fmt, c), format!("{} · {}", c.by_name, fmt.datetime(c.at))))
        .collect();
    Ok(EditorPage {
        weekly_changes,
        layout,
        tr,
        shell,
        title: editor.row.label.clone(),
        no_actions: Vec::new(),
        back_href: regular_path(actor),
        notice: view.notice.clone(),
        problem: view.problem.clone(),
        facts,
        chip_kind,
        chip_label,
        is_draft,
        is_published: editor.row.status == "published",
        manage,
        publish: may(actor, Action::PublishTimetable),
        blocking,
        warnings,
        axis,
        me_href: me.clone(),
        pick,
        picks,
        add_href: format!("{me}?new=1"),
        move_action: format!("{me}/move"),
        digits: if actor.school.digit_system == "arab" { "arab" } else { "latn" },
        changed,
        hours_href: format!("{me}?hours=1"),
        hours_post: format!("{me}/hours"),
        back_to_week: me.clone(),
        hours,
        sheet,
        change,
        date_cfg: date_cfg(actor, tr),
        discard_action: format!("{me}/discard"),
        withdraw_action: format!("{me}/withdraw"),
        publish_href: format!("{me}/publish"),
        history_href: format!("{}/publications", office_root(actor)),
    })
}

async fn editor(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let tr = crate::page::translator_for_actor(&req.actor);
    let view = View { notice: notice_text(tr, &query), ..View::default() };
    let page = build_editor(&req, &auth, id, &query, &view).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The editor again with what was refused, in the place the form is.
async fn refuse_slot(auth: &Auth, conn: &mut crate::http::Lease, id: Uuid, failed: Failed, form: Form, weekday: Option<i16>) -> Result<Response, Problem> {
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let shown = show(failed, tr, &fmt, auth)?;
    let typed = Typed { key: "slot".into(), form, errors: shown.errors };
    let view = View { problem: Some(shown.banner), typed: Some(typed), clashes: shown.clashes, offer_assign: shown.offer_assign, sheet_open: true, ..View::default() };
    let mut query = HashMap::new();
    if let Some(d) = weekday {
        query.insert("day".to_string(), d.to_string());
    }
    let page = build_editor(&req, auth, id, &query, &view).await?;
    Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
}

async fn add_slot(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let form = Form::parse(&body).scoped("slot_");
    let input = SlotForm {
        group_id: form.text("group_id"),
        weekday: form.text("weekday"),
        start_time: form.text("start_time"),
        end_time: form.text("end_time"),
        teacher_id: form.text("teacher_id"),
        room_id: form.text("room_id"),
        assign_first: form.get("assign_first").is_some(),
    };
    match service::add_slot(&req, (config.now_ms)(), id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/{id}?day={}&notice=slot-added", base_of(&auth), input.weekday)))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let weekday = input.weekday.parse().ok();
            refuse_slot(&auth, &mut conn, id, failed, form, weekday).await
        }
    }
}

/// The timetable a slot belongs to, for the page a refusal is shown on.
async fn timetable_of(req: &Request<'_>, slot: Uuid) -> Option<Uuid> {
    let rows = req.tx.query_typed("SELECT timetable_id FROM timetable_slots WHERE id = $1", &[(&slot, db::tokio_postgres::types::Type::UUID)]).await.ok()?;
    rows.first().and_then(|r| r.try_get::<_, Uuid>(0).ok())
}

/// The toast header of an island gesture: `{"toast":{"message":"…"}}`.
pub(crate) fn toast(message: &str) -> HeaderValue {
    toast_header(serde_json::json!({ "message": message }))
}

pub(crate) fn error_toast(message: &str, code: &'static str, request_id: Uuid) -> HeaderValue {
    toast_header(serde_json::json!({ "message": message, "errorCode": code, "requestId": request_id }))
}

fn toast_header(detail: serde_json::Value) -> HeaderValue {
    // A header is bytes read as Latin-1 by the browser: every non-ASCII character goes out as a \u escape, which
    // JSON.parse turns back into the Arabic text.
    let json = serde_json::json!({ "toast": detail }).to_string();
    let mut ascii = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            ascii.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                ascii.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    HeaderValue::from_str(&ascii).unwrap_or_else(|_| HeaderValue::from_static("{}"))
}

async fn change_slot(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let slot = id_of(&params, "slotId", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let timetable = timetable_of(&req, slot).await.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let raw = Form::parse(&body);
    // The sheet posts `slot_`-prefixed fields; a caller may post plain ones.
    let form = if raw.get("slot_revision").is_some() { raw.scoped("slot_") } else { raw.clone() };
    let some = |name: &str| form.get(name).map(|v| v.trim().to_string());
    let input = SlotChangeForm { revision: form.text("revision"), group_id: some("group_id"), weekday: some("weekday"), start_time: some("start_time"), end_time: some("end_time"), teacher_id: some("teacher_id"), room_id: some("room_id") };
    match service::change_slot(&req, (config.now_ms)(), slot, &input).await {
        Ok(saved) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            let day = saved.slot.weekday;
            Ok(see_other(&format!("{}/timetables/{timetable}?day={day}&notice=slot-saved", base_of(&auth))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let weekday = input.weekday.as_deref().and_then(|d| d.parse().ok());
            refuse_change(&auth, &mut conn, timetable, slot, failed, form, weekday).await
        }
    }
}

/// The editor for a refused change of a slot: the sheet open on that slot, with the message.
async fn refuse_change(auth: &Auth, conn: &mut crate::http::Lease, timetable: Uuid, slot: Uuid, failed: Failed, form: Form, weekday: Option<i16>) -> Result<Response, Problem> {
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let shown = show(failed, tr, &fmt, auth)?;
    let typed = Typed { key: "slot".into(), form, errors: shown.errors };
    let view = View { problem: Some(shown.banner), typed: Some(typed), clashes: shown.clashes, offer_assign: false, sheet_open: true, ..View::default() };
    let mut query = HashMap::new();
    query.insert("slot".to_string(), slot.to_string());
    if let Some(d) = weekday {
        query.insert("day".to_string(), d.to_string());
    }
    let page = build_editor(&req, auth, timetable, &query, &view).await?;
    Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
}

/// A lesson of a prepared timetable dragged or moved with the keys: saved at once, nobody is told (FR-038).
async fn move_slot(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let form = Form::parse(&body);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let slot = Uuid::parse_str(&form.text("sessionId")).map_err(|_| invalid())?;
    let place = form.text("place");
    let mut parts = place.split('|');
    let (date, start, end) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let weekday = facts::weekday(domain::calendar::parse_date(date).map_err(|_| invalid())?);
    let row = db::timetable::slots::get(&req.tx, slot).await.map_err(db_problem(&auth))?.filter(|s| s.timetable_id == id).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let input = SlotChangeForm {
        revision: row.revision.to_string(),
        group_id: None,
        weekday: Some(weekday.to_string()),
        start_time: Some(start.to_string()),
        end_time: Some(end.to_string()),
        teacher_id: None,
        room_id: None,
    };
    match service::change_slot(&req, (config.now_ms)(), slot, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/{id}?day={weekday}&notice=slot-saved", base_of(&auth))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse_page(&auth, &mut conn, id, failed).await
        }
    }
}

/// The prepared week again, with why something was refused.
async fn refuse_page(auth: &Auth, conn: &mut crate::http::Lease, id: Uuid, failed: Failed) -> Result<Response, Problem> {
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let shown = show(failed, tr, &fmt, auth)?;
    let problem = if shown.clashes.is_empty() { shown.banner } else { format!("{} {}", shown.banner, shown.clashes.join(" ")) };
    let view = View { problem: Some(problem), ..View::default() };
    let page = build_editor(&req, auth, id, &HashMap::new(), &view).await?;
    Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
}

/// Where a dragged lesson of a prepared timetable cannot go: the lessons of its group, teacher or room.
async fn blocks(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    let slot = id_of(&params, "key", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let editor = service::load_editor(&req, id).await.map_err(|e| load_problem(e, &auth))?;
    let moved = editor.slots.iter().find(|s| s.id == slot).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let none = HashMap::new();
    let (from, _) = axis_of(tr, &fmt, &req.actor, &editor, None, AxisMode::Overview, None, Subject::School, "school", &none);
    let week_start = domain::calendar::week_start(&req.actor.school.weekend_days);
    let blocks: Vec<_> = editor
        .slots
        .iter()
        .filter(|s| s.id != slot)
        .map(|s| {
            let taken = s.group_id == moved.group_id || (s.teacher_id.is_some() && s.teacher_id == moved.teacher_id) || (s.room_id.is_some() && s.room_id == moved.room_id);
            serde_json::json!({
                "date": (from + chrono::Days::new((s.weekday - week_start).rem_euclid(7) as u64)).to_string(),
                "start": domain::timetable::format_time(s.start_time),
                "end": domain::timetable::format_time(s.end_time),
                "sessionId": s.id,
                "severity": if taken { "block" } else { "ok" },
                "text": if taken { tr.t_args("tt-taken-by", &Args::new().str("who", s.group_label.clone())) } else { String::new() },
            })
        })
        .collect();
    Ok(no_store(axum::Json(serde_json::json!({ "blocks": blocks })).into_response()))
}

/// The lesson hours of a prepared timetable, changed once (FR-039).
async fn change_hours(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let form = Form::parse(&body);
    let (mut was, mut starts, mut ends) = (Vec::new(), Vec::new(), Vec::new());
    for (name, value) in form.pairs() {
        match name {
            "was" => was.push(value.to_string()),
            "start" => starts.push(value.to_string()),
            "end" => ends.push(value.to_string()),
            _ => {}
        }
    }
    let time = |v: &str| NaiveTime::parse_from_str(v, "%H:%M").map_err(|_| auth.problem(ProblemCode::ValidationFailed));
    let mut hours = Vec::new();
    for ((old, start), end) in was.iter().zip(&starts).zip(&ends) {
        let (a, b) = old.split_once('|').unwrap_or_default();
        hours.push(HourChange { was: (time(a)?, time(b)?), now: (time(start)?, time(end)?) });
    }
    match service::change_hours(&req, id, &hours).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/{id}?notice=saved", base_of(&auth))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse_page(&auth, &mut conn, id, failed).await
        }
    }
}

/// Undoes one line of the review (FR-040).
async fn reset_line(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    let key = id_of(&params, "key", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let row = db::timetable::versions::get(&req.tx, id).await.map_err(db_problem(&auth))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let changes = db::timetable::preview::draft_changes(&req.tx, &row).await.map_err(db_problem(&auth))?;
    let line = changes.into_iter().find(|c| c.slot_key == key).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    match db::timetable::slots::reset(&req, id, key, line.before.as_ref(), uuid_v7((config.now_ms)())).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/{id}/publish", base_of(&auth))))
        }
        Err(refused) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse_page(&auth, &mut conn, id, Failed::from(refused)).await
        }
    }
}

async fn remove_slot(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let slot = id_of(&params, "slotId", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let timetable = timetable_of(&req, slot).await.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let form = Form::parse(&body);
    match service::remove_slot(&req, slot, &form.text("revision")).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/{timetable}?notice=slot-removed", base_of(&auth))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            let tr = crate::page::translator_for_actor(&req.actor);
            let fmt = SchoolFormat::new(&req.actor.school, tr);
            let shown = show(failed, tr, &fmt, &auth)?;
            let view = View { problem: Some(shown.banner), ..View::default() };
            let page = build_editor(&req, &auth, timetable, &auth.filters, &view).await?;
            Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
        }
    }
}

async fn update(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let form = Form::parse(&body).scoped("change_");
    let last = form.text("effective_to");
    let to = match domain::calendar::parse_date(&last) {
        Ok(day) => Some(exclusive_end(day).to_string()),
        Err(_) => Some(last.clone()),
    };
    let input = UpdateForm { label: Some(form.text("label")), effective_from: Some(form.text("effective_from")), effective_to: to };
    match service::update(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/{id}?notice=saved", base_of(&auth))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            let tr = crate::page::translator_for_actor(&req.actor);
            let fmt = SchoolFormat::new(&req.actor.school, tr);
            let shown = show(failed, tr, &fmt, &auth)?;
            let typed = Typed { key: "change".into(), form, errors: shown.errors };
            let view = View { problem: Some(shown.banner), typed: Some(typed), ..View::default() };
            let page = build_editor(&req, &auth, id, &auth.filters, &view).await?;
            Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
        }
    }
}

async fn discard(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let form = Form::parse(&body);
    match service::discard(&req, id, Some(&form.text("reason")).filter(|r| !r.is_empty()).map(String::as_str)).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}/timetables/regular?notice=discarded", base_of(&auth))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            let tr = crate::page::translator_for_actor(&req.actor);
            let fmt = SchoolFormat::new(&req.actor.school, tr);
            let shown = show(failed, tr, &fmt, &auth)?;
            let view = View { problem: Some(shown.banner), ..View::default() };
            let page = build_editor(&req, &auth, id, &auth.filters, &view).await?;
            Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The preview, the publish and the withdrawal

pub struct ChangeView {
    pub kind_chip: &'static str,
    pub kind_label: String,
    pub group: String,
    pub before: String,
    pub after: String,
    /// Puts this line back.
    pub undo_action: String,
}

#[derive(Template)]
#[template(path = "office/publish_preview.html")]
#[allow(dead_code)]
struct PreviewPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    facts: Vec<Fact>,
    changes: Vec<ChangeView>,
    teachers: Vec<String>,
    groups: Vec<String>,
    sessions: Vec<Fact>,
    blocking: Vec<String>,
    warnings: Vec<WarningView>,
    one_offs: String,
    needs_confirm: bool,
    replaces_id: String,
    publish_action: String,
    can_publish: bool,
}

fn slot_text(tr: Translator, fmt: &SchoolFormat, s: &SlotRow) -> String {
    let mut text = format!("{} {}", day_name(tr, s.weekday), span(fmt, s.start_time, s.end_time));
    let sub = slot_sub(s);
    if !sub.is_empty() {
        text.push_str(" · ");
        text.push_str(&sub);
    }
    text
}

async fn build_preview(req: &Request<'_>, auth: &Auth, id: Uuid, plan: &Plan, problem: Option<String>) -> Result<PreviewPage, Problem> {
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("timetable-preview-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let n = |v: i64| fmt.digits(&v.to_string());
    let t = &plan.timetable;
    let facts = vec![
        Fact { label: tr.t("timetable-fact-kind"), value: format!("{} · {}", kind_text(tr, &t.kind), t.label), ltr: false },
        Fact { label: tr.t("timetable-fact-dates"), value: dates_text(tr, &fmt, t), ltr: false },
        Fact { label: tr.t("timetable-preview-replaces"), value: plan.replaces.as_ref().map_or_else(|| tr.t("timetable-preview-replaces-none"), |r| format!("{} · {}", r.label, dates_text(tr, &fmt, r))), ltr: false },
        Fact { label: tr.t("timetable-preview-students"), value: n(plan.students), ltr: false },
        Fact { label: tr.t("timetable-preview-guardians"), value: n(plan.guardians), ltr: false },
    ];
    let changes = plan
        .changes
        .iter()
        .map(|c| ChangeView {
            kind_chip: match c.kind {
                ChangeKind::Added => "present",
                ChangeKind::Removed => "absent",
                ChangeKind::Changed => "late",
            },
            kind_label: tr.t(&format!("timetable-change-{}", c.kind.as_str())),
            group: c.group_label.clone(),
            before: c.before.as_ref().map(|s| slot_text(tr, &fmt, s)).unwrap_or_default(),
            after: c.after.as_ref().map(|s| slot_text(tr, &fmt, s)).unwrap_or_default(),
            undo_action: if may(actor, Action::ManageTimetable) { format!("{}/slots/{}/reset", tt_path(actor, id), c.slot_key) } else { String::new() },
        })
        .collect();
    let d = &plan.dry;
    let sessions = vec![
        Fact { label: tr.t("timetable-preview-create"), value: n(d.counts.created), ltr: false },
        Fact { label: tr.t("timetable-preview-update"), value: n(d.counts.updated), ltr: false },
        Fact { label: tr.t("timetable-preview-withdraw"), value: n(d.counts.withdrawn), ltr: false },
        Fact { label: tr.t("timetable-preview-cancel"), value: n(d.counts.cancelled), ltr: false },
    ];
    let one_offs = if d.kept_one_offs > 0 || d.orphaned_one_offs > 0 { tr.t_args("timetable-preview-one-offs", &Args::new().str("kept", n(d.kept_one_offs)).str("orphaned", n(d.orphaned_one_offs))) } else { String::new() };
    let me = tt_path(actor, id);
    Ok(PreviewPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: me.clone(),
        problem,
        facts,
        changes,
        teachers: plan.teachers.iter().map(|x| x.name.clone()).collect(),
        groups: plan.groups.iter().map(|x| x.name.clone()).collect(),
        sessions,
        blocking: plan.check.blocking.iter().map(|b| blocking_line(tr, &fmt, b)).collect(),
        warnings: warning_views(tr, &fmt, Some(&me), &plan.slots, &plan.check),
        one_offs,
        needs_confirm: d.orphaned_one_offs > 0,
        replaces_id: plan.replaces.as_ref().map(|r| r.id.to_string()).unwrap_or_default(),
        publish_action: format!("{me}/publish"),
        can_publish: plan.check.blocking.is_empty() && may(actor, Action::PublishTimetable),
    })
}

async fn preview(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::PublishTimetable);
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    // Computed through app.desired_sessions in a savepoint that is rolled back: nothing is written.
    match service::preview(&req, id, &PublishForm::default()).await {
        Ok(plan) => {
            let page = build_preview(&req, &auth, id, &plan, None).await?;
            Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let shown = show(failed, tr, &fmt, &auth)?;
            // The editor says why (the draft is not a draft, an overlap, a past first day).
            let req = auth.begin(&mut conn).await?;
            let view = View { problem: Some(shown.banner), ..View::default() };
            let page = build_editor(&req, &auth, id, &auth.filters, &view).await?;
            Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
        }
    }
}

async fn publish(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(queue): Extension<TimetableQueue>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::PublishTimetable);
    let form = Form::parse(&body);
    let input = PublishForm { replaces_id: form.get("replaces_id").map(|v| v.trim().to_string()), confirm_withdrawn_one_offs: form.get("confirm_withdrawn_one_offs").is_some() };
    let publication_id = uuid_v7((config.now_ms)());
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    match service::publish(req, queue.as_ref(), publication_id, id, &input).await {
        Ok(done) => Ok(see_other(&format!("{}/publications/{}?notice=published", base_of(&auth), done.publication.id))),
        Err(failed) => {
            let shown = show(failed, tr, &fmt, &auth)?;
            // The preview again, recomputed, with the refusal on top: what was blocked, or what changed since.
            let req = auth.begin(&mut conn).await?;
            let problem = Some(if shown.clashes.is_empty() { shown.banner.clone() } else { format!("{} {}", shown.banner, shown.clashes.join(" ")) });
            let plan = service::preview(&req, id, &PublishForm::default()).await;
            match plan {
                Ok(plan) => {
                    let page = build_preview(&req, &auth, id, &plan, problem).await?;
                    Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
                }
                Err(_) => {
                    req.rollback().await.map_err(|e| auth.internal(e))?;
                    let req = auth.begin(&mut conn).await?;
                    let view = View { problem, ..View::default() };
                    let page = build_editor(&req, &auth, id, &auth.filters, &view).await?;
                    Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
                }
            }
        }
    }
}

async fn withdraw(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(queue): Extension<TimetableQueue>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::PublishTimetable);
    let form = Form::parse(&body);
    let publication_id = uuid_v7((config.now_ms)());
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    match service::withdraw(req, queue.as_ref(), publication_id, id, &form.text("reason")).await {
        Ok(done) => Ok(see_other(&format!("{}/publications/{}?notice=withdrawn", base_of(&auth), done.publication.id))),
        Err(failed) => {
            let shown = show(failed, tr, &fmt, &auth)?;
            let req = auth.begin(&mut conn).await?;
            let mut banner = shown.banner;
            if let Some(reason) = shown.errors.get("reason") {
                banner = reason.clone();
            }
            let view = View { problem: Some(banner), ..View::default() };
            let page = build_editor(&req, &auth, id, &auth.filters, &view).await?;
            Ok(no_store(render(shown.status, &page, &HeaderMap::new())?))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Publications and the generation progress

pub struct PublicationView {
    pub id: String,
    pub href: String,
    pub title: String,
    pub who: String,
    pub dates: String,
    pub counts: Vec<Fact>,
    pub done: bool,
    pub progress: String,
    pub poll_href: String,
}

fn publication_view(tr: Translator, fmt: &SchoolFormat, actor: &Actor, p: &PublicationRow) -> PublicationView {
    let n = |v: i64| fmt.digits(&v.to_string());
    let done = p.done();
    PublicationView {
        id: p.id.to_string(),
        href: format!("{}/publications/{}", office_root(actor), p.id),
        title: p.timetable_label.clone().unwrap_or_else(|| tr.t("publication-changes")),
        who: tr.t_args("publication-by", &Args::new().str("name", p.published_by_name.clone()).str("when", fmt.datetime(p.published_at))),
        dates: tr.t_args("timetable-dates-range", &Args::new().str("from", fmt.date(p.affected_from)).str("to", fmt.date(inclusive_end(p.affected_to)))),
        counts: vec![
            Fact { label: tr.t("timetable-preview-teachers"), value: n(p.count("teachers")), ltr: false },
            Fact { label: tr.t("timetable-preview-groups"), value: n(p.count("groups")), ltr: false },
            Fact { label: tr.t("timetable-preview-students"), value: n(p.count("students")), ltr: false },
            Fact { label: tr.t("timetable-preview-guardians"), value: n(p.count("guardians")), ltr: false },
            Fact { label: tr.t("timetable-preview-create"), value: n(p.sessions("created")), ltr: false },
            Fact { label: tr.t("timetable-preview-update"), value: n(p.sessions("updated")), ltr: false },
            Fact { label: tr.t("timetable-preview-withdraw"), value: n(p.sessions("withdrawn")), ltr: false },
            Fact { label: tr.t("timetable-preview-cancel"), value: n(p.sessions("cancelled")), ltr: false },
        ],
        done,
        progress: match (done, p.materialised_until) {
            (true, _) => tr.t("publication-progress-done"),
            (false, Some(until)) => tr.t_args("publication-progress-until", &Args::new().str("date", fmt.date(until))),
            (false, None) => tr.t("publication-progress-pending"),
        },
        poll_href: format!("{}/publications/{}", office_root(actor), p.id),
    }
}

#[derive(Template)]
#[template(path = "office/publications.html")]
#[allow(dead_code)]
struct PublicationsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    detail: PublicationView,
}

/// The progress banner alone: polled every 5 seconds until generation is done, then it stops polling.
#[derive(Template)]
#[template(path = "office/_progress.html")]
#[allow(dead_code)]
struct ProgressFragment {
    tr: Translator,
    p: PublicationView,
}

/// Every publication the document can hold, newest first.
async fn publication_list(req: &Request<'_>, state: &ListState) -> db::Result<DataView> {
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let rows = db::timetable::publish::list_publications(&req.tx, crate::web::directory_print::MAX_ROWS as i64 + 1, 0).await?;
    let mut list = listing::empty_list(tr, "publications", tr.t("publication-title"), format!("{}/publications", office_root(actor)), state, tr.t("publication-empty"));
    list.columns = vec![
        listing::column(tr, "name", "ui-col-name", 0),
        listing::column(tr, "when", "records-when", 18),
        listing::column(tr, "by", "audit-col-who", 18),
        listing::column(tr, "period", "ui-col-period", 24),
        listing::column(tr, "status", "ui-col-status", 18),
    ];
    list.rows = rows
        .iter()
        .map(|p| {
            let view = publication_view(tr, &fmt, actor, p);
            let when = fmt.datetime(p.published_at);
            Row {
                id: view.id,
                name: view.title.clone(),
                href: view.href.clone(),
                second: format!("{when} · {}", p.published_by_name),
                cells: vec![Cell::plain(view.title), Cell::plain(when), Cell::plain(p.published_by_name.clone()), Cell::plain(view.dates), Cell::plain(view.progress)],
                testid: "publication-row".into(),
                ..Row::default()
            }
        })
        .collect();
    Ok(list)
}

async fn publications(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<Vec<(String, String)>>, headers: HeaderMap) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let state = ListState::parse(listing::PLAIN, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = publication_list(&req, &state).await.map_err(db_problem(&auth))?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = list.label.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    listing::page(&listing::ListPage { layout, tr, shell, title, actions: Vec::new(), back_href: regular_path(&req.actor), notice: None, list }, &headers)
}

async fn print_publications(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    publications_document(req, &auth, &services, &Form::parse(&body)).await
}

/// The document of the publications, for the web and the API; the caller has checked the action.
pub(crate) async fn publications_document(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    let state = ListState::parse(listing::PLAIN, form.pairs());
    let list = publication_list(&req, &state).await.map_err(db_problem(auth))?;
    listing::print_rows(req, auth, services, list, &state, "publications", "publication-title", form).await
}

async fn publication(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, headers: HeaderMap, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let row = db::timetable::publish::get_publication(&req.tx, id).await.map_err(db_problem(&auth))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let view = publication_view(tr, &fmt, actor, &row);
    if is_fragment(&headers) {
        return Ok(no_store(render(StatusCode::OK, &ProgressFragment { tr, p: view }, &HeaderMap::new())?));
    }
    let title = tr.t("publication-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let page = PublicationsPage { layout, tr, shell, title, no_actions: Vec::new(), back_href: format!("{}/publications", office_root(actor)), notice: notice_text(tr, &query), detail: view };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
