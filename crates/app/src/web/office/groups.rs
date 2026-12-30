//! Groups, rosters, teaching assignments and memberships, web (feature 003 US3, T059;
//! contracts/web-routes.md "Groups and rosters"; FR-008 to FR-010).
//!
//! `GET …/office/groups` lists the groups with the roster size against the capacity and, for the office,
//! a form that creates one (programme, academic year, label, capacity and optional dates). `…/groups/{id}` is the group page: the
//! teachers with their dates, the roster **as of a chosen date** (the same route with `HX-Request` and
//! `?on=` is the htmx fragment, so changing the date swaps only the roster), the membership history, and
//! the forms that change, archive, assign and end a teacher, add a student and end a membership. Adding a
//! student to a full group comes back with a warning banner and a required reason; sending it again
//! overrides. `…/enrolments/transfer` moves a student to another group from a date and says what stays in
//! the old one. `…/students/{studentId}/groups` is a student's group history. Everything works without
//! JavaScript; a refused form is shown again with its message next to the field.
//!
//! The office (director, administrator) manages; the teacher's own pages are `crate::web::teacher::groups`.
//! Both surfaces call `crate::groups`, which the JSON API calls too. No page of this module shows a phone
//! number: a roster is names only.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::groups::{EnrolmentRow, GroupQuery, GroupRow};
use domain::calendar::inclusive_end;
use domain::groups::CapacityExceeded;
use domain::students::StudentStatus;
use domain::Action;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::{Auth, Target};
use crate::data_view::{Fragment, Action as DvAction, DataView, ListDef, ListState, Row, RowActions};
use crate::services::Services;
use crate::web::listing;
use crate::calendar::Refused;
use crate::forms::Form;
use crate::groups::{self, AssignForm, EndForm, EnrolForm, Failed, GroupForm, GroupUpdateForm, LoadError, TransferForm};
use crate::http::{Db, Lease, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::render::SchoolFormat;
use crate::ui::{Cell, Detail as Fact, HeaderAction};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::office::staff::{FormView, Typed};
use crate::web::students::common::{GroupField, allow, chrome, date_cfg, record_path};
use crate::web::students::directory;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{o}/groups"), get(list).post(create))
        .route(&format!("{o}/groups/print"), post(print))
        .route(&format!("{o}/groups/{{id}}"), get(detail).post(update))
        .route(&format!("{o}/groups/{{id}}/print"), post(roster_print))
        .route(&format!("{o}/groups/{{id}}/archive"), post(archive))
        .route(&format!("{o}/groups/{{id}}/teachers"), post(assign))
        .route(&format!("{o}/groups/{{id}}/enrolments"), post(add))
        .route(&format!("{o}/teaching-assignments/{{id}}/end"), post(end_assignment))
        .route(&format!("{o}/enrolments/transfer"), get(transfer_form).post(transfer))
        .route(&format!("{o}/enrolments/{{id}}/end"), post(end_enrolment))
        .route(&format!("{o}/students/{{studentId}}/groups"), get(student_groups))
}

// ---------------------------------------------------------------------------------------------
// Paths and small helpers

fn office_root(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office", actor.role.as_str()))
}

pub(crate) fn groups_path(actor: &Actor) -> String {
    format!("{}/groups", office_root(actor))
}

/// The group's progress roster (029), on the route teachers and the office share.
fn progress_href(actor: &Actor, id: Uuid) -> String {
    school_path(&actor.school.slug, format_args!("/{}/groups/{id}/progress", actor.role.as_str()))
}

fn group_path(actor: &Actor, id: Uuid) -> String {
    format!("{}/{id}", groups_path(actor))
}

fn base_of(auth: &Auth) -> String {
    match &auth.target {
        Target::Role { slug, role } => school_path(slug, format_args!("/{}/office", role.as_str())),
        Target::Membership(_) => String::new(),
    }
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
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    }
}

fn count_text(tr: Translator, count: i64, capacity: Option<i32>) -> String {
    match capacity {
        Some(c) => tr.t_args("groups-count-of", &Args::new().num("count", count).num("capacity", i64::from(c))),
        None => tr.t_args("groups-count-plain", &Args::new().num("count", count)),
    }
}

fn dates_text(tr: Translator, fmt: &SchoolFormat, key_open: &str, key_range: &str, name: &str, from: NaiveDate, to: Option<NaiveDate>) -> String {
    let args = Args::new().str("name", name.to_string()).str("from", fmt.date(from));
    match to {
        None => tr.t_args(key_open, &args),
        Some(end) => tr.t_args(key_range, &args.str("to", fmt.date(inclusive_end(end)))),
    }
}

/// Group facts: programme, term, capacity and the roster size today.
fn facts(tr: Translator, fmt: &SchoolFormat, g: &GroupRow) -> Vec<Fact> {
    let none = tr.t("groups-capacity-none");
    vec![
        Fact { label: tr.t("groups-fact-programme"), value: g.programme_name.clone(), ltr: false },
        Fact { label: tr.t("groups-field-year"), value: g.period_label(), ltr: false },
        Fact {
            label: tr.t("groups-fact-capacity"),
            value: g.capacity.map_or(none, |c| fmt.digits(&c.to_string())),
            ltr: false,
        },
        Fact { label: tr.t("groups-fact-today"), value: count_text(tr, g.student_count, g.capacity), ltr: false },
    ]
}

// ---------------------------------------------------------------------------------------------
// The list

#[derive(Template)]
#[template(path = "office/groups.html")]
struct ListPage {
    /// 012 FR-031: the summary numbers above the list.
    stats: Vec<crate::ui::Stat>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    notice: Option<String>,
    problem: Option<String>,
    list: DataView,
    /// The page without a query: where a closed sheet returns.
    search_action: String,
    manage: bool,
    create: FormView,
    create_years: Vec<Choice>,
    create_programmes: Vec<Choice>,
    missing: Option<crate::setup::Missing>,
    create_open: bool,
    /// 027 FR-006: reached from the rail's "group week" without a group, so it asks which one.
    pick_week: Option<String>,
}

// The list on the data view (046).

const FILTERS: [&str; 3] = ["programme", "year", "term"];
/// shortcut: every group the caller may see is read and split here (two views, counts); page in SQL
/// when a school passes this.
const EVERY: i64 = 1000;

pub(crate) fn list_state<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> ListState {
    ListState::parse(
        ListDef { views: &["active", "archived"], filters: &FILTERS, aliases: &[("archived", "1", "view", "archived")] },
        pairs,
    )
}

/// The groups of the state, and both views' counts. A teacher gets their own groups.
pub(crate) async fn records(req: &Request<'_>, state: &ListState, both: bool) -> db::Result<(Vec<(GroupRow, Vec<db::groups::TeacherRef>)>, [i64; 2])> {
    let id = |name: &str| Uuid::parse_str(state.filter(name)).ok();
    let mut rows = groups::list(
        req,
        GroupQuery {
            term_id: id("term"),
            academic_year_id: id("year"),
            programme_id: id("programme"),
            q: Some(state.q.clone()).filter(|q| !q.is_empty()),
            include_archived: groups::office(&req.actor),
            taught_by_person: None,
            limit: EVERY,
            offset: 0,
        },
    )
    .await?;
    let archived = rows.iter().filter(|(g, _)| g.archived).count() as i64;
    let counts = [rows.len() as i64 - archived, archived];
    rows.retain(|(g, _)| both || g.archived == (state.view == "archived"));
    if state.desc {
        rows.reverse();
    }
    Ok((rows, counts))
}

async fn listing(req: &Request<'_>, auth: &Auth, tr: Translator, state: &ListState) -> Result<listing::Listing, Problem> {
    let actor = &req.actor;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let (groups, counts) = records(req, state, false).await.map_err(db_problem(auth))?;
    let rows = groups
        .iter()
        .map(|(g, teachers)| {
            let href = group_path(actor, g.id);
            let teachers = teachers.iter().map(|t| t.name.clone()).collect::<Vec<_>>().join("، ");
            let size = match g.capacity {
                Some(c) => fmt.digits(&format!("{}/{c}", g.student_count)),
                None => fmt.digits(&g.student_count.to_string()),
            };
            let status = if g.archived {
                Cell::chip("neutral", tr.t("groups-archived-chip"))
            } else if g.capacity.is_some_and(|c| g.student_count >= i64::from(c)) {
                Cell::chip("late", tr.t("groups-full-chip"))
            } else {
                Cell::plain("–")
            };
            let mut items = vec![
                DvAction::link("calendar", tr.t("staff-action-timetable"), format!("{href}/timetable")),
                DvAction::link("users", tr.t("groups-roster-title"), format!("{href}#roster")),
            ];
            if may(actor, Action::ManageGroups) && !g.archived {
                items.push(DvAction { danger: true, ..DvAction::link("circle-minus", tr.t("groups-action-archive"), format!("{href}#manage-group")) });
            }
            Row {
                id: g.id.to_string(),
                name: g.label.clone(),
                href,
                second: [g.programme_name.as_str(), teachers.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                cells: vec![
                    Cell::plain(g.label.clone()),
                    Cell::plain(g.programme_name.clone()),
                    Cell::plain(g.period_label()),
                    Cell::plain(if teachers.is_empty() { "–".to_string() } else { teachers }),
                    Cell::plain(size),
                    status,
                ],
                actions: RowActions { button: None, items },
                day: None,
                selected: false,
                ..Default::default()
            }
        })
        .collect();
    let mut views = vec![("active", tr.t("groups-view-active"), counts[0])];
    if groups::office(actor) {
        views.push(("archived", tr.t("groups-archived-chip"), counts[1]));
    }
    let pairs = |choices: Vec<Choice>| choices.into_iter().map(|c| (c.value, c.label)).collect();
    let years = db::calendar::years::list(&req.tx).await.map_err(db_problem(auth))?;
    let filters = vec![
        listing::filter("programme", tr.t("groups-filter-programme"), pairs(programme_choices(req, auth, tr, false).await?)),
        listing::filter("year", tr.t("groups-field-year"), years.iter().map(|y| (y.id.to_string(), y.label.clone())).collect()),
    ];
    let mut programme = listing::column(tr, "programme", "ui-col-programme", 12);
    programme.optional = true;
    let mut year = listing::column(tr, "year", "groups-field-year", 18);
    year.optional = true;
    let mut size = listing::column(tr, "capacity", "ui-col-capacity", 14);
    size.column.numeric = true;
    let mut status = listing::column(tr, "status", "ui-col-status", 12);
    status.trail = true;
    Ok(listing::Listing {
        id: "groups",
        title_key: "groups-title",
        base: groups_path(actor),
        search: Some(tr.t("groups-search-label")),
        views,
        filters,
        columns: vec![listing::column(tr, "name", "ui-col-group", 0), programme, year, listing::column(tr, "teacher", "ui-col-teacher", 14), size, status],
        rows,
        paged: None,
        empty: tr.t("sched-empty-groups"),
        bulk: Vec::new(),
    })
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewGroups);
    print_groups(req, &auth, &services, &Form::parse(&body)).await
}

/// The web's and the API's print of the list.
pub(crate) async fn print_groups(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = list_state(listing::posted(form));
    let list = listing(&req, auth, tr, &state).await?;
    listing::print_listing(list, req, auth, services, tr, &state, form).await
}

async fn programme_choices(req: &Request<'_>, auth: &Auth, tr: Translator, with_all: bool) -> Result<Vec<Choice>, Problem> {
    let programmes = db::calendar::programmes::list(&req.tx, false).await.map_err(db_problem(auth))?;
    let mut out = if with_all { vec![Choice::new("", tr.t("groups-filter-all-programmes"))] } else { Vec::new() };
    out.extend(programmes.iter().map(|p| Choice::new(p.id.to_string(), p.name.clone())));
    Ok(out)
}

/// A first, empty option that says "choose", so a select left alone is refused as required.
fn with_prompt(tr: Translator, mut choices: Vec<Choice>) -> Vec<Choice> {
    choices.insert(0, Choice::new("", tr.t("groups-choose")));
    choices
}

/// What a refused request brings back to a page.
#[derive(Default)]
struct View {
    picker_open: bool,
    notice: Option<String>,
    problem: Option<String>,
    typed: Option<Typed>,
    /// An add that went over the capacity: the banner and the reason field are shown.
    over: Option<CapacityExceeded>,
}

fn notice_text(tr: Translator, query: &HashMap<String, String>) -> Option<String> {
    let key = match query.get("notice").map(String::as_str)? {
        "created" => "groups-notice-created",
        "saved" => "groups-notice-saved",
        "archived" => "groups-notice-archived",
        "assigned" => "groups-notice-assigned",
        "assignment-ended" => "groups-notice-assignment-ended",
        "added" => return Some(added_text(tr, query)),
        "enrolment-ended" => "groups-notice-enrolment-ended",
        "transferred" => "groups-notice-transferred",
        _ => return None,
    };
    Some(tr.t(key))
}

/// «أُضيف 5 إلى المجموعة»، with how many were in it already.
fn added_text(tr: Translator, query: &HashMap<String, String>) -> String {
    let count = |name: &str| query.get(name).and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
    placed_text(tr, count("added"), count("already"), None)
}

/// What a bulk add did, for the notice of the page it returns to.
pub(crate) fn placed_text(tr: Translator, added: i64, already: i64, group: Option<&str>) -> String {
    let mut text = match group {
        Some(group) => tr.t_args("students-grouped-count", &Args::new().num("count", added).str("group", group.to_string())),
        None => tr.t_args("groups-notice-added-count", &Args::new().num("count", added)),
    };
    if already > 0 {
        text = format!("{text} {}", tr.t_args("groups-notice-already", &Args::new().num("count", already)));
    }
    text
}

async fn build_list(req: &Request<'_>, auth: &Auth, query: &HashMap<String, String>, view: &View) -> Result<ListPage, Problem> {
    let actor = &req.actor;
    let tr_title = crate::page::translator_for_actor(actor).t("groups-title");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let state = list_state(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let academic_years = db::calendar::years::list(&req.tx).await.map_err(db_problem(auth))?;
    let year_options = || academic_years.iter().map(|y| Choice::new(y.id.to_string(), y.label.clone()));
    let default_year = academic_years.iter().find(|y| y.id.to_string() == state.filter("year"))
        .or_else(|| academic_years.iter().find(|y| y.starts_on <= actor.school.today && actor.school.today < y.ends_on))
        .map_or_else(String::new, |y| y.id.to_string());
    let manage = may(actor, Action::ManageGroups);
    let create = FormView::new(
        "create",
        groups_path(actor),
        &[("programme_id", String::new()), ("academic_year_id", default_year), ("active_from", String::new()), ("active_until", String::new()), ("label", String::new()), ("capacity", String::new())],
    )
    .overlay(view.typed.as_ref());
    let programmes = programme_choices(req, auth, tr, false).await?;
    // 008 FR-012: in the order they are created.
    let missing = if academic_years.is_empty() {
        Some(crate::setup::missing(actor, tr, crate::setup::Needs::Year))
    } else {
        programmes.is_empty().then(|| crate::setup::missing(actor, tr, crate::setup::Needs::Programme))
    };
    let create_open = view.typed.as_ref().is_some_and(|t| t.key == "create");
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let c = db::summaries::groups(&req.tx, actor.school.today).await.map_err(|e| auth.internal(e))?;
    let n = |v: i64| fmt.digits(&v.to_string());
    let stats = crate::ui::stats(tr, &[("groups-stat-open", n(c[0]), ""), ("groups-stat-seats", fmt.digits(&format!("{}/{}", c[1], c[2])), ""), ("groups-stat-full", n(c[3]), "late")]);
    let list = listing(req, auth, tr, &state).await?;
    Ok(ListPage {
        stats,
        layout,
        tr,
        shell,
        title: tr.t("groups-title"),
        no_actions: if manage { vec![HeaderAction { href: "#new-group".into(), icon: "plus".into(), label: tr.t("groups-add") }] } else { Vec::new() },
        notice: view.notice.clone(),
        problem: view.problem.clone(),
        list: listing::view_of(list, tr, &fmt, &state),
        search_action: groups_path(actor),
        manage,
        create,
        create_years: with_prompt(tr, year_options().collect()),
        create_programmes: with_prompt(tr, programmes),
        missing,
        create_open,
        pick_week: query.get("pick").filter(|p| *p == "week").map(|_| tr.t("groups-pick-week")),
    })
}

async fn list(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewGroups);
    let tr = crate::page::translator_for_actor(&req.actor);
    let view = View { notice: notice_text(tr, &query), ..View::default() };
    let page = build_list(&req, &auth, &query, &view).await?;
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(StatusCode::OK, &crate::data_view::Fragment { v: page.list }, &headers)?));
    }
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn create(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = Form::parse(&body).scoped("create_");
    let input = GroupForm {
        programme_id: form.text("programme_id"),
        term_id: form.text("term_id"),
        academic_year_id: form.text("academic_year_id"),
        active_from: form.text("active_from"),
        active_until: form.text("active_until"),
        label: form.text("label"),
        capacity: form.text("capacity"),
    };
    let id = uuid_v7((config.now_ms)());
    match groups::create_group(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "created")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, failed, Back::List, Typed { key: "create".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// One group

pub struct TeacherLink {
    pub text: String,
    pub href: Option<String>,
}

pub struct TeacherView {
    pub write: Option<(String, String)>,
    pub text: String,
    pub href: Option<String>,
    pub open: bool,
    pub end: Option<FormView>,
}

pub struct HistoryView {
    pub student: String,
    pub text: String,
    pub period: String,
    pub reason: String,
    pub transfer_note: bool,
    pub override_reason: String,
    pub end: Option<FormView>,
    pub transfer_href: String,
}

#[derive(Template)]
#[template(path = "office/group.html")]
#[allow(dead_code)]
struct GroupPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    subtitle: String,
    current_teacher: Option<TeacherLink>,
    timetable_href: String,
    progress_href: String,
    weekly_days: String,
    capacity_summary: String,
    notice: Option<String>,
    problem: Option<String>,
    facts: Vec<Fact>,
    manage: bool,
    manage_enrolments: bool,
    add_open: bool,
    archived: bool,
    date_cfg: DateCfg,
    change: FormView,
    archive: FormView,
    teachers: Vec<TeacherView>,
    assign: FormView,
    staff_choices: Vec<Choice>,
    group_label: String,
    roster: DataView,
    /// The membership whose end sheet is open (`?end=`, or a refused one): the student and the form.
    ending: Option<HistoryView>,
    add: FormView,
    picker_action: String,
    pq: String,
    /// The pupils ticked so far, then the results of the search.
    student_choices: Vec<PupilChoice>,
    more_note: String,
    /// The places left, and the reason field from the start when there is none.
    places: String,
    full: bool,
    over: Option<String>,
}

/// One checkbox of the add sheet. A pupil already in the group cannot be ticked.
pub struct PupilChoice {
    pub id: Uuid,
    pub label: String,
    pub checked: bool,
    pub member: bool,
}

// The roster on the data view (046): who is in on the chosen day, who joins later and who has left.

pub(crate) fn roster_state<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> ListState {
    ListState::parse(ListDef { views: &["current", "upcoming", "ended"], filters: &["on", "group"], aliases: &[] }, pairs)
}

/// The rows of the state's view. `d` is loaded for the state's date. The office reads each pupil as
/// the students list shows them (046 FR-032); anyone else reads names only (003 FR-021). `print`
/// names every current guardian, as the list's print does.
async fn roster_listing(req: &Request<'_>, tr: Translator, fmt: &SchoolFormat, d: &groups::Detail, state: &ListState, print: bool) -> db::Result<listing::Listing> {
    let actor = &req.actor;
    let group = d.group.id;
    let manage = may(actor, Action::ManageEnrolments);
    let office = groups::office(actor);
    let ids: Vec<Uuid> = if office { d.roster.iter().map(|r| r.student_id).chain(d.history.iter().map(|e| e.student_id)).collect::<BTreeSet<_>>().into_iter().collect() } else { Vec::new() };
    let hits = directory::hits_of(req, &ids).await?;
    let guardians = if print && office { db::relationships::family::guardian_names(&req.tx, &ids, actor.school.today).await? } else { HashMap::new() };
    let may_open_guardian = may(actor, Action::SearchGuardians);
    // Batch the guardian-to-person lookup so the roster never invites the student by mistake.
    let guardian_ids: Vec<Uuid> = if office && !print && may(actor, Action::ManageInvitations) {
        hits.values().filter_map(|hit| hit.primary.as_ref().map(|g| g.guardian_id)).collect()
    } else {
        Vec::new()
    };
    let guardian_people: HashMap<Uuid, Uuid> = if guardian_ids.is_empty() {
        HashMap::new()
    } else {
        req.tx.query_typed(
            "SELECT id, person_id FROM public.guardians WHERE school_id = (SELECT app.current_school_id()) AND id = ANY($1)",
            &[(&guardian_ids, db::tokio_postgres::types::Type::UUID_ARRAY)],
        ).await?.iter().map(|r| (r.get(0), r.get(1))).collect()
    };
    let person_ids: Vec<Uuid> = guardian_people.values().copied().collect();
    let accounts = crate::web::invite::accounts(req, &person_ids).await?;
    let writer = crate::web::conversations::Writer::load(req).await?;
    let needle = arabic::normalise(&state.q);
    let current = |e: &&EnrolmentRow| e.starts_on <= d.on && e.ends_on.is_none_or(|end| end > d.on);
    let upcoming: Vec<&EnrolmentRow> = d.history.iter().filter(|e| e.starts_on > d.on).collect();
    let ended: Vec<&EnrolmentRow> = d.history.iter().filter(|e| e.ends_on.is_some_and(|end| end <= d.on)).collect();
    let row = |id: Uuid, student: Uuid, name: &str, membership: Option<&EnrolmentRow>| {
        let view = membership.map(|e| history_view(tr, fmt, actor, e, d.today, manage, None));
        let mut items = Vec::new();
        if let Some(h) = view.as_ref().filter(|h| h.end.is_some()) {
            items.push(DvAction::link("arrow-right", tr.t("groups-transfer"), h.transfer_href.clone()));
            let end = format!("{}?end={}", group_path(actor, group), membership.map(|e| e.id).unwrap_or_default());
            items.push(DvAction { danger: true, ..DvAction::link("circle-minus", tr.t("groups-membership-end"), end) });
        }
        // The page's guardians: the menu of a pupil's row writes to the one shown in it.
        if let Some(id) = hits.get(&student).and_then(|hit| directory::guardian_cell(tr, hit).1)
            && let Some(action) = writer.row(id, db::conversations::direct::Audience::Guardian)
        {
            items.push(DvAction { label: tr.t("conversations-write-guardian"), ..action });
        }
        let invite = hits.get(&student).and_then(|hit| hit.primary.as_ref())
            .and_then(|guardian| guardian_people.get(&guardian.guardian_id))
            .map(|person| crate::web::invite::offer(actor, tr, accounts.get(person), *person, Some(domain::Role::Guardian), &group_path(actor, group)))
            .unwrap_or_default();
        let mut cells = vec![Cell::plain(name.to_string())];
        let mut second = Vec::new();
        if let Some(hit) = hits.get(&student) {
            let pupil = directory::row_of(hit, tr, actor, false);
            let born = fmt.date(hit.date_of_birth);
            let (guardian_detail, guardian_id) = directory::guardian_cell(tr, hit);
            let primary = hit.primary.as_ref();
            let mut guardian = primary
                .map(|g| crate::page::display_name(g.name_ar.as_deref(), g.name_latin.as_deref()))
                .unwrap_or_else(|| "–".to_string());
            let relationship = primary.and_then(|g| g.relationship).map(|r| {
                let gender = if hit.sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male };
                tr.t_args(r.message_key(), &Args::new().gender(gender))
            }).unwrap_or_else(|| "–".to_string());
            second.push(born.clone());
            if guardian_id.is_some() {
                second.push(guardian_detail);
            }
            if print {
                guardian = guardians.get(&student).map(|n| n.join("، ")).unwrap_or_default();
            }
            let href = guardian_id.filter(|_| may_open_guardian).map(|id| school_path(&actor.school.slug, format_args!("/{}/guardians/{id}", actor.role.as_str()))).unwrap_or_default();
            let kind = if hit.status == StudentStatus::Enrolled { "present" } else { pupil.chip_kind };
            cells.extend([Cell::plain(born), Cell::link(guardian, href)]);
            if !print {
                cells.push(Cell::plain(relationship));
            }
            cells.extend([Cell::ltr_text(pupil.number), Cell::chip(kind, pupil.status)]);
            if !accounts.is_empty() {
                cells.push(invite.cell());
            }
        }
        items.extend(invite.items);
        Row {
            id: id.to_string(),
            name: name.to_string(),
            href: if office { record_path(actor, student) } else { String::new() },
            second: second.join(" · "),
            cells,
            actions: RowActions { button: invite.button, items },
            day: None,
            selected: false,
            ..Default::default()
        }
    };
    let found = |name: &str| needle.is_empty() || arabic::normalise(name).contains(&needle);
    let memberships = |of: &[&EnrolmentRow]| -> Vec<Row> { of.iter().filter(|e| found(&e.student_name)).map(|e| row(e.id, e.student_id, &e.student_name, Some(e))).collect() };
    let rows = match state.view.as_str() {
        "upcoming" => memberships(&upcoming),
        "ended" => memberships(&ended),
        _ => d
            .roster
            .iter()
            .filter(|r| found(&r.name))
            .map(|r| row(r.student_id, r.student_id, &r.name, d.history.iter().filter(current).find(|e| e.student_id == r.student_id)))
            .collect(),
    };
    let mut views = vec![("current", tr.t("groups-roster-view-current"), d.roster.len() as i64)];
    // Memberships are the office's: a teacher's detail holds none.
    if !upcoming.is_empty() {
        views.push(("upcoming", tr.t("groups-roster-view-upcoming"), upcoming.len() as i64));
    }
    if groups::office(actor) {
        views.push(("ended", tr.t("groups-roster-view-ended"), ended.len() as i64));
    }
    let mut on = listing::filter("on", tr.t("groups-roster-on"), Vec::new());
    on.date = true;
    let mut columns = vec![listing::column(tr, "name", "ui-col-name", 26)];
    if office {
        let mut number = listing::column(tr, "number", "ui-col-id", 14);
        number.optional = true;
        let mut status = listing::column(tr, "status", "ui-col-status", 14);
        status.trail = true;
        columns.extend([
            listing::column(tr, "born", "students-detail-dob", 16),
            listing::column(tr, "guardian", if print { "inbox-guardians" } else { "students-col-guardian" }, 25),
        ]);
        if !print {
            columns.push(listing::column(tr, "relationship", "guardians-field-relationship", 15));
        }
        columns.extend([number, status]);
        if !accounts.is_empty() {
            columns.push(listing::column(tr, "account", "invite-account-column", 16));
        }
    }
    Ok(listing::Listing {
        id: "roster",
        title_key: "groups-roster-title",
        base: group_path(actor, group),
        search: Some(tr.t("groups-roster-search")),
        views,
        filters: vec![on],
        columns,
        rows,
        paged: None,
        empty: tr.t("sched-empty-roster"),
        bulk: Vec::new(),
    })
}

/// The web's and the API's print of a roster: the group is named on the paper.
pub(crate) async fn print_roster(req: Request<'_>, auth: &Auth, services: &Services, id: Uuid, form: &Form) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let asked = roster_state(listing::posted(form));
    let on = domain::calendar::parse_date(asked.filter("on")).ok();
    let d = groups::load(&req, id, on).await.map_err(|e| load_problem(e, auth))?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let label = d.group.label.clone();
    let state = roster_state(listing::posted(form).filter(|(k, _)| *k != "group").chain([("group", label.as_str())]));
    let mut list = roster_listing(&req, tr, &fmt, &d, &state, true).await.map_err(|e| auth.internal(e))?;
    list.filters.push(listing::filter("group", tr.t("ui-col-group"), vec![(label.clone(), label.clone())]));
    listing::print_listing(list, req, auth, services, tr, &state, form).await
}

async fn roster_print(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ViewGroups);
    print_roster(req, &auth, &services, id, &Form::parse(&body)).await
}

async fn build_group(req: &Request<'_>, auth: &Auth, id: Uuid, pq: &str, state: ListState, end: Option<Uuid>, view: &View) -> Result<GroupPage, Problem> {
    let actor = &req.actor;
    let on = domain::calendar::parse_date(state.filter("on")).ok();
    let d = groups::load(req, id, on).await.map_err(|e| load_problem(e, auth))?;
    let (tr, layout, shell) = chrome(req, auth, &d.group.label).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let manage = may(actor, Action::ManageGroups);
    let typed = view.typed.as_ref();
    let base = office_root(actor);
    let me = group_path(actor, id);
    let g = &d.group;

    let change = FormView::new(
        "change",
        me.clone(),
        &[("label", g.label.clone()), ("capacity", g.capacity.map(|c| c.to_string()).unwrap_or_default())],
    )
    .overlay(typed);
    let archive = FormView::new("archive", format!("{me}/archive"), &[("reason", String::new())]).overlay(typed);

    let writer = crate::web::conversations::Writer::load(req).await.map_err(|e| auth.internal(e))?;
    let teachers: Vec<TeacherView> = d
        .teachers
        .iter()
        .map(|a| {
            let open = a.ends_on.is_none_or(|e| e > d.today);
            let prefix = format!("tend-{}", a.id);
            TeacherView {
                write: writer.link(a.staff_id, db::conversations::direct::Audience::Staff),
                text: dates_text(tr, &fmt, "groups-assignment-open", "groups-assignment-range", &a.staff_name, a.starts_on, a.ends_on),
                href: may(actor, Action::ViewStaffDirectory).then(|| super::staff::profile_path(actor, a.staff_id)),
                open,
                end: (manage && open).then(|| {
                    FormView::new(&prefix, format!("{base}/teaching-assignments/{}/end", a.id), &[("effective_on", String::new()), ("reason", String::new())])
                        .overlay(typed)
                }),
            }
        })
        .collect();

    let today_text = d.today.to_string();
    let assign = FormView::new("assign", format!("{me}/teachers"), &[("staff_id", String::new()), ("starts_on", today_text.clone())]).overlay(typed);
    let staff = db::staff::directory::list(
        &req.tx,
        &db::staff::Query { q: None, kind: None, directory: None, active_on: Some(d.today), limit: 200, offset: 0 },
        d.today,
    )
    .await
    .map_err(db_problem(auth))?;
    let mut staff_choices = vec![Choice::new("", tr.t("groups-choose"))];
    staff_choices.extend(crate::staff::choices(&staff, tr));

    let manage_enrolments = may(actor, Action::ManageEnrolments);
    let end = typed.and_then(|t| t.key.strip_prefix("mend-")).and_then(|k| Uuid::parse_str(k).ok()).or(end);
    let ending = d
        .history
        .iter()
        .find(|e| Some(e.id) == end)
        .map(|e| history_view(tr, &fmt, actor, e, d.today, manage_enrolments, typed))
        .filter(|h| h.end.is_some());
    let roster = listing::view_of(roster_listing(req, tr, &fmt, &d, &state, false).await.map_err(|e| auth.internal(e))?, tr, &fmt, &state);

    // The student picker: a plain GET search, results as the options of the select.
    let add = FormView::new(
        "add",
        format!("{me}/enrolments"),
        &[("starts_on", today_text), ("capacity_override_reason", String::new())],
    )
    .overlay(typed);
    let found = if manage_enrolments && !g.archived && !pq.trim().is_empty() {
        db::search::students(
            &req.tx,
            &db::search::StudentSearch {
                q: pq,
                statuses: &[],
                attention: None,
                cursor: None,
                limit: 31,
                today: d.today,
                scope: db::search::Scope::School,
                through_guardians: false,
            },
        )
        .await
        .map_err(db_problem(auth))?
        .items
    } else {
        Vec::new()
    };
    let more = found.len() > 30;
    // The pupils ticked before a new search or a refusal stay ticked, whatever the search finds.
    let ticked: Vec<Uuid> = view.typed.as_ref().filter(|t| t.key == "add").map(|t| posted_pupils(&t.form)).unwrap_or_default();
    let member = |id: Uuid| d.history.iter().any(|e| e.student_id == id && e.ends_on.is_none_or(|end| end > d.today));
    let hits = directory::hits_of(req, &ticked).await.map_err(db_problem(auth))?;
    let choice = |s: &db::search::StudentHit, checked: bool| PupilChoice {
        id: s.student_id,
        label: format!("{} · {}", crate::page::display_name(s.name_ar.as_deref(), s.name_latin.as_deref()), fmt.digits(&s.school_number)),
        checked,
        member: member(s.student_id),
    };
    let mut student_choices: Vec<PupilChoice> = ticked.iter().filter_map(|id| hits.get(id)).map(|s| choice(s, true)).collect();
    student_choices.extend(found.iter().take(30).filter(|s| !ticked.contains(&s.student_id)).map(|s| choice(s, false)));
    let over = view.over.map(|c| {
        tr.t_args("groups-capacity-warning", &Args::new().num("count", c.count).num("capacity", i64::from(c.capacity)))
    });

    let weekly_days = {
        let sessions = db::timetable::reads::office_sessions(&req.tx, d.today, d.today + chrono::Duration::days(13), &db::timetable::reads::Filter { group_id: Some(id), ..Default::default() })
            .await
            .map_err(|e| auth.internal(e))?;
        let mut days: Vec<i16> = sessions.iter().filter(|v| !v.is_holiday()).map(|v| chrono::Datelike::weekday(&v.date).number_from_monday() as i16).collect();
        days.sort_unstable();
        days.dedup();
        if days.is_empty() { tr.t("groups-days-none") } else { days.iter().map(|n| tr.t(&format!("weekday-{n}"))).collect::<Vec<_>>().join("، ") }
    };
    Ok(GroupPage {
        layout,
        tr,
        shell,
        title: g.label.clone(),
        no_actions: {
            let mut a = vec![HeaderAction { href: groups_path(actor), icon: "users".into(), label: tr.t("groups-choose-other") }];
            if crate::web::inbox::composer(actor) && !g.archived {
                a.push(crate::web::inbox::class_notice(actor, tr, g.id));
            }
            if manage_enrolments && !g.archived {
                a.push(HeaderAction { href: "#add-pupil".into(), icon: "plus".into(), label: tr.t("groups-add-student-title") });
            }
            a
        },
        subtitle: format!("{} · {}", g.programme_name, g.period_label()),
        current_teacher: teachers.iter().find(|t| t.open).map(|t| TeacherLink { text: t.text.clone(), href: t.href.clone() }),
        timetable_href: format!("{}/{}/timetable", groups_path(actor), g.id),
        progress_href: progress_href(actor, g.id),
        weekly_days,
        capacity_summary: g.capacity.map_or_else(|| tr.t("groups-capacity-none"), |c| fmt.digits(&c.to_string())),
        notice: view.notice.clone(),
        problem: view.problem.clone(),
        facts: facts(tr, &fmt, g),
        manage,
        manage_enrolments,
        add_open: typed.is_some_and(|t| t.key == "add") || view.picker_open || !pq.is_empty(),
        archived: g.archived,
        date_cfg: date_cfg(actor, tr),
        change,
        archive,
        teachers,
        assign,
        staff_choices,
        group_label: g.label.clone(),
        roster,
        ending,
        add,
        picker_action: group_path(actor, id),
        pq: pq.to_string(),
        student_choices,
        more_note: if more { tr.t("person-pick-more") } else { String::new() },
        places: count_text(tr, g.student_count, g.capacity),
        full: groups::is_full(g),
        over,
    })
}

fn history_view(tr: Translator, fmt: &SchoolFormat, actor: &Actor, e: &EnrolmentRow, today: NaiveDate, manage: bool, typed: Option<&Typed>) -> HistoryView {
    let open = e.ends_on.is_none_or(|end| end > today);
    let prefix = format!("mend-{}", e.id);
    HistoryView {
        student: e.student_name.clone(),
        text: dates_text(tr, fmt, "groups-membership-open", "groups-membership-range", &e.student_name, e.starts_on, e.ends_on),
        period: dates_text(tr, fmt, "staff-dates-open", "staff-dates-range", "", e.starts_on, e.ends_on),
        reason: e.ended_reason.clone().filter(|_| e.ends_on.is_some()).unwrap_or_default(),
        transfer_note: e.transferred_from_id.is_some(),
        override_reason: e.capacity_override_reason.clone().unwrap_or_default(),
        end: (manage && open).then(|| {
            FormView::new(
                &prefix,
                format!("{}/enrolments/{}/end", office_root(actor), e.id),
                &[("effective_on", String::new()), ("reason", String::new())],
            )
            .overlay(typed)
        }),
        transfer_href: if manage && open {
            format!("{}/enrolments/transfer?student={}&from={}", office_root(actor), e.student_id, e.group_id)
        } else {
            String::new()
        },
    }
}

/// The pupils ticked in the add sheet; `student_id` is the field of the earlier single select.
fn posted_pupils(form: &Form) -> Vec<Uuid> {
    let mut ids: Vec<Uuid> = form.all("student_ids").into_iter().chain(form.all("student_id")).filter_map(|id| Uuid::parse_str(id).ok()).collect();
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(*id));
    ids
}

async fn detail(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    uri: axum::http::Uri,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ViewGroups);
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = roster_state(query.iter().map(|(k, v)| (k.as_str(), v.as_str())).filter(|(k, _)| *k != "group"));
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") && !query.contains_key("pq") {
        // The list alone, for its search, views and date.
        let on = domain::calendar::parse_date(state.filter("on")).ok();
        let d = groups::load(&req, id, on).await.map_err(|e| load_problem(e, &auth))?;
        let fmt = SchoolFormat::new(&req.actor.school, tr);
        let v = listing::view_of(roster_listing(&req, tr, &fmt, &d, &state, false).await.map_err(|e| auth.internal(e))?, tr, &fmt, &state);
        return Ok(no_store(render(StatusCode::OK, &Fragment { v }, &headers)?));
    }
    let view = View {
        picker_open: query.contains_key("pq"),
        // The search of the add sheet carries what was ticked and typed so far.
        typed: query.keys().any(|k| k.starts_with("add_")).then(|| Typed { key: "add".into(), form: Form::parse(uri.query().unwrap_or_default().as_bytes()).scoped("add_"), errors: BTreeMap::new() }),
        notice: notice_text(tr, &query), ..View::default()
    };
    let pq = query.get("pq").cloned().unwrap_or_default();
    let end = query.get("end").and_then(|e| Uuid::parse_str(e).ok());
    let page = build_group(&req, &auth, id, &pq, state, end, &view).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Writing

/// Where a refused form is shown again.
enum Back {
    List,
    Group { id: Uuid, on: Option<NaiveDate> },
    Transfer { student: Uuid, from: Uuid },
}

/// Shows the page again with what was refused and the message next to the field.
async fn refuse(auth: &Auth, conn: &mut Lease, failed: Failed, back: Back, mut typed: Typed) -> Result<Response, Problem> {
    let mut over = None;
    let (status, errors, banner): (StatusCode, BTreeMap<&'static str, &'static str>, Option<&'static str>) = match failed {
        Failed::Refused(Refused::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Failed::Refused(Refused::Internal(cause)) => return Err(auth.internal(cause)),
        Failed::Refused(Refused::Invalid(errors)) => (StatusCode::UNPROCESSABLE_ENTITY, errors, None),
        Failed::Refused(Refused::Code { code, field }) => {
            let mut errors = BTreeMap::new();
            if let Some(field) = field {
                errors.insert(field, code.title_key());
            }
            (code.status(), errors, field.is_none().then(|| code.title_key()))
        }
        Failed::CapacityExceeded(c) => {
            over = Some(c);
            (ProblemCode::CapacityExceeded.status(), BTreeMap::new(), None)
        }
    };
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    typed.errors = errors.iter().map(|(field, key)| ((*field).to_string(), tr.t(key))).collect();
    if over.is_some() && typed.key.starts_with("transfer-") {
        typed.errors.insert("capacity_override_reason".into(), tr.t("problem-capacity-exceeded"));
    }
    // A field the page has no place for ("group_id": the group is archived) is said in the banner.
    let page_level = typed.errors.get("group_id").cloned();
    let problem = Some(page_level.unwrap_or_else(|| tr.t(banner.unwrap_or(if over.is_some() { "problem-capacity-exceeded" } else { "problem-validation-failed" }))));
    let response = match back {
        Back::List => {
            let view = View { problem, typed: Some(typed), ..View::default() };
            let page = build_list(&req, auth, &auth.filters, &view).await?;
            render(status, &page, &HeaderMap::new())?
        }
        Back::Group { id, on } => {
            let pq = typed.form.text("pq");
            let view = View { problem, typed: Some(typed), over, ..View::default() };
            let on = on.map(|d| d.to_string());
            let pairs = auth.filters.iter().map(|(k, v)| (k.as_str(), v.as_str())).filter(|(k, _)| *k != "group" && *k != "on");
            let state = roster_state(pairs.chain(on.as_deref().map(|d| ("on", d))));
            let page = build_group(&req, auth, id, &pq, state, None, &view).await?;
            render(status, &page, &HeaderMap::new())?
        }
        Back::Transfer { student, from } => {
            let view = View { problem, typed: Some(typed), over, ..View::default() };
            let page = build_transfer(&req, auth, student, from, &view).await?;
            render(status, &page, &HeaderMap::new())?
        }
    };
    Ok(no_store(response))
}

fn back_to(auth: &Auth, id: Uuid, notice: &str) -> String {
    format!("{}/groups/{id}?notice={notice}", base_of(auth))
}

async fn update(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = Form::parse(&body).scoped("change_");
    let input = GroupUpdateForm { label: Some(form.text("label")), capacity: Some(form.text("capacity")) };
    match groups::update_group(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "saved")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, failed, Back::Group { id, on: None }, Typed { key: "change".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

async fn archive(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = Form::parse(&body).scoped("archive_");
    match groups::archive_group(&req, id, &form.text("reason")).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "archived")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, failed, Back::Group { id, on: None }, Typed { key: "archive".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

async fn assign(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = Form::parse(&body).scoped("assign_");
    let input = AssignForm { staff_id: form.text("staff_id"), starts_on: form.text("starts_on") };
    match groups::assign_teacher(&req, uuid_v7((config.now_ms)()), id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "assigned")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, failed, Back::Group { id, on: None }, Typed { key: "assign".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

/// The group an assignment or a membership belongs to, for the page a refusal is shown on.
async fn group_of(req: &Request<'_>, table: &str, id: Uuid) -> Option<Uuid> {
    let sql = format!("SELECT group_id FROM {table} WHERE id = $1");
    let rows = req.tx.query_typed(&sql, &[(&id, db::tokio_postgres::types::Type::UUID)]).await.ok()?;
    rows.first().and_then(|r| r.try_get::<_, Uuid>(0).ok())
}

async fn end_assignment(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let group = group_of(&req, "teaching_assignments", id).await.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let key = format!("tend-{id}");
    let form = Form::parse(&body).scoped(&format!("{key}_"));
    let input = EndForm { effective_on: form.text("effective_on"), reason: form.text("reason") };
    match groups::end_assignment(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, group, "assignment-ended")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, failed, Back::Group { id: group, on: None }, Typed { key, form, errors: BTreeMap::new() }).await
        }
    }
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let form = Form::parse(&body).scoped("add_");
    let pupils = posted_pupils(&form);
    // One date rule for the sheet: it always posts one, and an empty field is an error, not today.
    let starts_on = if form.text("starts_on").is_empty() { "-".to_string() } else { form.text("starts_on") };
    match groups::add_students(&req, (config.now_ms)(), id, &pupils, &starts_on, &form.text("capacity_override_reason")).await {
        Ok(placed) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}&added={}&already={}&on={}", back_to(&auth, id, "added"), placed.added.len(), placed.already.len(), form.text("starts_on"))))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, failed, Back::Group { id, on: None }, Typed { key: "add".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

async fn end_enrolment(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let group = group_of(&req, "group_enrolments", id).await.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let key = format!("mend-{id}");
    let form = Form::parse(&body).scoped(&format!("{key}_"));
    let input = EndForm { effective_on: form.text("effective_on"), reason: form.text("reason") };
    if Form::parse(&body).get("confirmed").is_none() {
        if let (Ok(date), false) = (domain::calendar::parse_date(&input.effective_on), input.reason.trim().is_empty()) {
            let d = groups::load(&req, group, None).await.map_err(|e| load_problem(e, &auth))?;
            if let Some(e) = d.history.iter().find(|e| e.id == id) {
                let tr = crate::page::translator_for_actor(&req.actor);
                let fmt = SchoolFormat::new(&req.actor.school, tr);
                let rows = vec![
                    (tr.t("groups-review-pupil"), e.student_name.clone()),
                    (tr.t("groups-review-group"), d.group.label.clone()),
                    (tr.t("groups-end-from"), fmt.date(date)),
                    (tr.t("field-reason-required"), input.reason.clone()),
                ];
                let effect = tr.t_args("groups-review-end-effect", &Args::new().str("group", d.group.label.clone()).str("date", fmt.date(date)));
                return review(&auth, &req, "groups-membership-end", rows, effect, format!("{}/enrolments/{id}/end", office_root(&req.actor)), &Form::parse(&body), group_path(&req.actor, group), "groups-review-confirm-end", "danger").await;
            }
            return Err(auth.problem(ProblemCode::NotFound));
        }
    }
    match groups::end_enrolment(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, group, "enrolment-ended")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, failed, Back::Group { id: group, on: None }, Typed { key, form, errors: BTreeMap::new() }).await
        }
    }
}

#[derive(Template)]
#[template(path = "office/enrolment_review.html")]
struct ReviewPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    rows: Vec<(String, String)>,
    effect: String,
    action: String,
    fields: Vec<(String, String)>,
    back_href: String,
    confirm_label: String,
    variant: &'static str,
}

/// The review before a transfer or an ended membership is written: the pupil, the group or groups, the effective
/// date and what changes. Nothing is written here; "confirm" posts the same fields again with `confirmed=1`.
#[allow(clippy::too_many_arguments)]
async fn review(auth: &Auth, req: &Request<'_>, title_key: &str, rows: Vec<(String, String)>, effect: String, action: String, raw: &Form, back_href: String, confirm_key: &str, variant: &'static str) -> Result<Response, Problem> {
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t(title_key)).await?;
    let page = ReviewPage {
        layout,
        tr,
        shell,
        title: tr.t(title_key),
        no_actions: Vec::new(),
        rows,
        effect,
        action,
        fields: raw.pairs().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        back_href,
        confirm_label: tr.t(confirm_key),
        variant,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Transfer

#[derive(Template)]
#[template(path = "office/enrolment_transfer.html")]
#[allow(dead_code)]
struct TransferPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    date_cfg: DateCfg,
    student_name: String,
    from_label: String,
    stays: String,
    form: FormView,
    gf: GroupField,
    over: Option<String>,
}

async fn build_transfer(req: &Request<'_>, auth: &Auth, student: Uuid, from: Uuid, view: &View) -> Result<TransferPage, Problem> {
    let actor = &req.actor;
    let today = db::groups::today(req).await.map_err(db_problem(auth))?;
    let record = db::students::get(&req.tx, student).await.map_err(db_problem(auth))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let source = db::groups::get(&req.tx, from, today).await.map_err(db_problem(auth))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let name = crate::page::display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    let tr_title = crate::page::translator_for_actor(actor).t("groups-transfer-title");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let candidates = db::groups::list(
        &req.tx,
        &GroupQuery { term_id: None, academic_year_id: None, programme_id: None, q: None, include_archived: false, taught_by_person: None, limit: 500, offset: 0 },
        today,
    )
    .await
    .map_err(db_problem(auth))?;
    let form = FormView::new(
        "",
        format!("{}/enrolments/transfer", office_root(actor)),
        &[
            ("student_id", student.to_string()),
            ("from_group_id", from.to_string()),
            ("to_group_id", String::new()),
            ("effective_on", today.to_string()),
            ("reason", String::new()),
            ("capacity_override_reason", String::new()),
        ],
    )
    .overlay(view.typed.as_ref());
    let over = view.over.map(|c| tr.t_args("groups-capacity-warning", &Args::new().num("count", c.count).num("capacity", i64::from(c.capacity))));
    // Each choice shows its places, and a full one asks for the reason on this first step (002 FR-024).
    let targets: Vec<GroupRow> = candidates.into_iter().filter(|g| g.id != from).collect();
    let pick = groups::GroupPick { group_id: form.v("to_group_id"), capacity_override_reason: form.v("capacity_override_reason") };
    let mut gf = GroupField::new(tr, &targets, &pick, &Default::default()).required(tr);
    gf.name = "to_group_id";
    gf.label = tr.t("groups-transfer-to");
    gf.error = form.e("to_group_id");
    gf.reason_error = form.e("capacity_override_reason");
    Ok(
        TransferPage {
        layout,
        tr,
        shell,
        title: tr.t("groups-transfer-title"),
        no_actions: Vec::new(),
        back_href: group_path(actor, from),
        problem: view.problem.clone(),
        date_cfg: date_cfg(actor, tr),
        student_name: name,
        from_label: source.label.clone(),
        stays: tr.t_args("groups-transfer-stays", &Args::new().str("group", source.label.clone())),
        form,
        gf,
        over,
    }
    )
}

async fn transfer_form(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let parse = |key: &str| query.get(key).and_then(|v| Uuid::parse_str(v).ok());
    // Without a student the form has nothing to move: send the office to the groups, where a transfer starts.
    let (Some(student), Some(from)) = (parse("student"), parse("from")) else {
        return Ok(see_other(&groups_path(&req.actor)));
    };
    let page = build_transfer(&req, &auth, student, from, &View::default()).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn transfer(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let raw = Form::parse(&body);
    let form = raw;
    let input = TransferForm {
        student_id: form.text("student_id"),
        from_group_id: form.text("from_group_id"),
        to_group_id: form.text("to_group_id"),
        effective_on: form.text("effective_on"),
        reason: form.text("reason"),
        capacity_override_reason: form.text("capacity_override_reason"),
    };
    let (Ok(student), Ok(from)) = (Uuid::parse_str(&input.student_id), Uuid::parse_str(&input.from_group_id)) else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    // The review comes first when what was typed is complete; an incomplete form falls through to its field errors.
    if Form::parse(&body).get("confirmed").is_none() {
        if let (Ok(to), Ok(date), false) = (Uuid::parse_str(&input.to_group_id), domain::calendar::parse_date(&input.effective_on), input.reason.trim().is_empty()) {
            let today = db::groups::today(&req).await.map_err(db_problem(&auth))?;
            let record = db::students::get(&req.tx, student).await.map_err(db_problem(&auth))?;
            let (source, target) = (db::groups::get(&req.tx, from, today).await.map_err(db_problem(&auth))?, db::groups::get(&req.tx, to, today).await.map_err(db_problem(&auth))?);
            if let (Some(record), Some(source), Some(target)) = (record, source, target) {
                // A full group is said before the review, not after it.
                if input.capacity_override_reason.trim().is_empty()
                    && let Some(capacity) = target.capacity
                {
                    let count = db::groups::roster_count(&req.tx, to, date).await.map_err(db_problem(&auth))?;
                    if count >= i64::from(capacity) {
                        req.rollback().await.map_err(|e| auth.internal(e))?;
                        let full = Failed::CapacityExceeded(CapacityExceeded { capacity, count });
                        return refuse(&auth, &mut conn, full, Back::Transfer { student, from }, Typed { key: String::new(), form, errors: BTreeMap::new() }).await;
                    }
                }
                let tr = crate::page::translator_for_actor(&req.actor);
                let fmt = SchoolFormat::new(&req.actor.school, tr);
                let name = crate::page::display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
                let rows = vec![
                    (tr.t("groups-review-pupil"), name),
                    (tr.t("groups-transfer-from"), source.label.clone()),
                    (tr.t("groups-transfer-to"), target.label.clone()),
                    (tr.t("groups-transfer-date"), fmt.date(date)),
                    (tr.t("field-reason-required"), input.reason.clone()),
                ];
                let effect = tr.t_args("groups-review-transfer-effect", &Args::new().str("from", source.label.clone()).str("to", target.label.clone()).str("date", fmt.date(date)));
                let back = group_path(&req.actor, from);
                return review(&auth, &req, "groups-transfer-title", rows, effect, format!("{}/enrolments/transfer", office_root(&req.actor)), &Form::parse(&body), back, "groups-review-confirm-transfer", "primary").await;
            }
            // A complete form never reaches the write without its review.
            return Err(auth.problem(ProblemCode::NotFound));
        }
    }
    match groups::transfer(&req, uuid_v7((config.now_ms)()), &input).await {
        Ok(enrolment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}&on={}", back_to(&auth, enrolment.group_id, "transferred"), enrolment.starts_on)))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let (back, key) = (Back::Transfer { student, from }, String::new());
            refuse(&auth, &mut conn, failed, back, Typed { key, form, errors: BTreeMap::new() }).await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// A student's groups

pub struct StudentGroupRow {
    pub group: String,
    pub group_href: String,
    pub programme: String,
    pub text: String,
    pub reason: String,
    pub transfer_note: bool,
    pub transfer_href: String,
}

#[derive(Template)]
#[template(path = "office/student_groups.html")]
#[allow(dead_code)]
struct StudentGroupsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    rows: Vec<StudentGroupRow>,
}

async fn student_groups(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = id_of(&params, "studentId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewGroups);
    let actor = &req.actor;
    let (name, history) = groups::student_history(&req, id).await.map_err(|e| load_problem(e, &auth))?;
    let today = db::groups::today(&req).await.map_err(db_problem(&auth))?;
    let tr_title = crate::page::translator_for_actor(actor).t_args("groups-student-title", &Args::new().str("name", name.clone()));
    let (tr, layout, shell) = chrome(&req, &auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let manage = may(actor, Action::ManageEnrolments);
    let rows = history
        .iter()
        .map(|e| StudentGroupRow {
            group: e.group_label.clone(),
            group_href: group_path(actor, e.group_id),
            programme: e.programme_name.clone(),
            text: dates_text(tr, &fmt, "groups-membership-open", "groups-membership-range", &e.group_label, e.starts_on, e.ends_on),
            reason: e.ended_reason.clone().filter(|_| e.ends_on.is_some()).unwrap_or_default(),
            transfer_note: e.transferred_from_id.is_some(),
            transfer_href: if manage && e.ends_on.is_none_or(|end| end > today) {
                format!("{}/enrolments/transfer?student={}&from={}", office_root(actor), e.student_id, e.group_id)
            } else {
                String::new()
            },
        })
        .collect();
    let page = StudentGroupsPage { layout, tr, shell, title: tr_title, no_actions: Vec::new(), back_href: record_path(actor, id), rows };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
