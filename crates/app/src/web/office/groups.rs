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

use std::collections::{BTreeMap, HashMap};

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
use domain::Action;
use domain::calendar::inclusive_end;
use domain::groups::CapacityExceeded;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::{Auth, Target};
use crate::calendar::Refused;
use crate::forms::Form;
use crate::groups::{
    self, AssignForm, EndForm, EnrolForm, Failed, GroupForm, GroupUpdateForm, LoadError,
    TransferForm,
};
use crate::http::{Db, Lease, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Cell, Column, Detail as Fact, HeaderAction, TableRow};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::office::staff::{FormView, Typed};
use crate::web::students::common::{allow, chrome, date_cfg, record_path};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{o}/groups"), get(list).post(create))
        .route(&format!("{o}/groups/{{id}}"), get(detail).post(update))
        .route(&format!("{o}/groups/{{id}}/archive"), post(archive))
        .route(&format!("{o}/groups/{{id}}/teachers"), post(assign))
        .route(&format!("{o}/groups/{{id}}/enrolments"), post(add))
        .route(
            &format!("{o}/teaching-assignments/{{id}}/end"),
            post(end_assignment),
        )
        .route(
            &format!("{o}/enrolments/transfer"),
            get(transfer_form).post(transfer),
        )
        .route(&format!("{o}/enrolments/{{id}}/end"), post(end_enrolment))
        .route(
            &format!("{o}/students/{{studentId}}/groups"),
            get(student_groups),
        )
}

// ---------------------------------------------------------------------------------------------
// Paths and small helpers

fn office_root(actor: &Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/office", actor.role.as_str()),
    )
}

fn groups_path(actor: &Actor) -> String {
    format!("{}/groups", office_root(actor))
}

/// The group's progress roster (029), on the route teachers and the office share.
fn progress_href(actor: &Actor, id: Uuid) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/groups/{id}/progress", actor.role.as_str()),
    )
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
    params
        .get(key)
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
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
        Some(c) => tr.t_args(
            "groups-count-of",
            &Args::new()
                .num("count", count)
                .num("capacity", i64::from(c)),
        ),
        None => tr.t_args("groups-count-plain", &Args::new().num("count", count)),
    }
}

fn dates_text(
    tr: Translator,
    fmt: &SchoolFormat,
    key_open: &str,
    key_range: &str,
    name: &str,
    from: NaiveDate,
    to: Option<NaiveDate>,
) -> String {
    let args = Args::new()
        .str("name", name.to_string())
        .str("from", fmt.date(from));
    match to {
        None => tr.t_args(key_open, &args),
        Some(end) => tr.t_args(key_range, &args.str("to", fmt.date(inclusive_end(end)))),
    }
}

/// Group facts: programme, term, capacity and the roster size today.
fn facts(tr: Translator, fmt: &SchoolFormat, g: &GroupRow) -> Vec<Fact> {
    let none = tr.t("groups-capacity-none");
    vec![
        Fact {
            label: tr.t("groups-fact-programme"),
            value: g.programme_name.clone(),
            ltr: false,
        },
        Fact {
            label: tr.t("groups-field-year"),
            value: g.period_label(),
            ltr: false,
        },
        Fact {
            label: tr.t("groups-fact-capacity"),
            value: g.capacity.map_or(none, |c| fmt.digits(&c.to_string())),
            ltr: false,
        },
        Fact {
            label: tr.t("groups-fact-today"),
            value: count_text(tr, g.student_count, g.capacity),
            ltr: false,
        },
    ]
}

// ---------------------------------------------------------------------------------------------
// The list

pub struct GroupRowView {
    pub label: String,
    pub href: String,
    pub programme: String,
    pub period: String,
    pub count: String,
    pub teachers: String,
    pub chip_kind: &'static str,
    pub chip_label: String,
}

fn row_view(
    tr: Translator,
    actor: &Actor,
    g: &GroupRow,
    teachers: &[db::groups::TeacherRef],
) -> GroupRowView {
    let (chip_kind, chip_label) = if g.archived {
        ("neutral", tr.t("groups-archived-chip"))
    } else if g.capacity.is_some_and(|c| g.student_count >= i64::from(c)) {
        ("late", tr.t("groups-full-chip"))
    } else {
        ("", String::new())
    };
    GroupRowView {
        label: g.label.clone(),
        href: group_path(actor, g.id),
        programme: g.programme_name.clone(),
        period: g.period_label(),
        count: count_text(tr, g.student_count, g.capacity),
        teachers: teachers
            .iter()
            .map(|t| t.name.clone())
            .collect::<Vec<_>>()
            .join("، "),
        chip_kind,
        chip_label,
    }
}

/// The list as the data table (009 #31, 012 FR-031); the phone list comes from the same rows.
fn table(tr: Translator, rows: Vec<GroupRowView>) -> (Vec<Column>, Vec<TableRow>) {
    let column = |key: &str| Column {
        label: tr.t(key),
        ..Column::default()
    };
    let columns = [
        "ui-col-group",
        "ui-col-programme",
        "groups-field-year",
        "ui-col-teacher",
        "ui-col-capacity",
        "ui-col-status",
    ]
    .map(column)
    .to_vec();
    let empty = || Cell::plain(tr.t("ui-empty-cell"));
    let rows = rows
        .into_iter()
        .map(|g| TableRow {
            cells: vec![
                Cell::link(g.label, g.href),
                Cell::plain(g.programme),
                Cell::plain(g.period),
                if g.teachers.is_empty() {
                    empty()
                } else {
                    Cell::plain(g.teachers)
                },
                Cell::plain(g.count),
                if g.chip_kind.is_empty() {
                    empty()
                } else {
                    Cell::chip(g.chip_kind, g.chip_label)
                },
            ],
            testid: "group-row".into(),
            ..TableRow::default()
        })
        .collect();
    (columns, rows)
}

#[derive(Template)]
#[template(path = "office/groups.html")]
#[allow(dead_code)]
struct ListPage {
    /// 012 FR-031: the summary numbers above the list.
    stats: Vec<crate::ui::Stat>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    search_action: String,
    q: String,
    year: String,
    programme: String,
    years: Vec<Choice>,
    programmes: Vec<Choice>,
    include_archived: bool,
    columns: Vec<Column>,
    table: Vec<TableRow>,
    manage: bool,
    create: FormView,
    create_years: Vec<Choice>,
    create_programmes: Vec<Choice>,
    create_open: bool,
    /// 027 FR-006: reached from the rail's "group week" without a group, so it asks which one.
    pick_week: Option<String>,
}

async fn programme_choices(
    req: &Request<'_>,
    auth: &Auth,
    tr: Translator,
    with_all: bool,
) -> Result<Vec<Choice>, Problem> {
    let programmes = db::calendar::programmes::list(&req.tx, false)
        .await
        .map_err(db_problem(auth))?;
    let mut out = if with_all {
        vec![Choice::new("", tr.t("groups-filter-all-programmes"))]
    } else {
        Vec::new()
    };
    out.extend(
        programmes
            .iter()
            .map(|p| Choice::new(p.id.to_string(), p.name.clone())),
    );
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
        "added" => "groups-notice-added",
        "enrolment-ended" => "groups-notice-enrolment-ended",
        "transferred" => "groups-notice-transferred",
        _ => return None,
    };
    Some(tr.t(key))
}

async fn build_list(
    req: &Request<'_>,
    auth: &Auth,
    query: &HashMap<String, String>,
    view: &View,
) -> Result<ListPage, Problem> {
    let actor = &req.actor;
    let tr_title = crate::page::translator_for_actor(actor).t("groups-title");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let q = query
        .get("q")
        .map(|q| q.trim().to_string())
        .unwrap_or_default();
    let year = query
        .get("year")
        .filter(|t| Uuid::parse_str(t).is_ok())
        .cloned()
        .unwrap_or_default();
    let programme = query
        .get("programme")
        .filter(|t| Uuid::parse_str(t).is_ok())
        .cloned()
        .unwrap_or_default();
    let include_archived = query.get("archived").is_some_and(|v| v == "1");
    let listed = groups::list(
        req,
        GroupQuery {
            term_id: query.get("term").and_then(|id| Uuid::parse_str(id).ok()),
            academic_year_id: Uuid::parse_str(&year).ok(),
            programme_id: Uuid::parse_str(&programme).ok(),
            q: Some(q.clone()).filter(|q| !q.is_empty()),
            include_archived,
            taught_by_person: None,
            limit: groups::PAGE_SIZE,
            offset: 0,
        },
    )
    .await
    .map_err(db_problem(auth))?;
    let (columns, table) = table(
        tr,
        listed
            .iter()
            .map(|(g, t)| row_view(tr, actor, g, t))
            .collect(),
    );
    let academic_years = db::calendar::years::list(&req.tx)
        .await
        .map_err(db_problem(auth))?;
    let year_options = || {
        academic_years
            .iter()
            .map(|y| Choice::new(y.id.to_string(), y.label.clone()))
    };
    let years = std::iter::once(Choice::new("", tr.t("groups-filter-all-years")))
        .chain(year_options())
        .collect();
    let default_year = academic_years
        .iter()
        .find(|y| y.id.to_string() == year)
        .or_else(|| {
            academic_years
                .iter()
                .find(|y| y.starts_on <= actor.school.today && actor.school.today < y.ends_on)
        })
        .map_or_else(String::new, |y| y.id.to_string());
    let manage = may(actor, Action::ManageGroups);
    let create = FormView::new(
        "create",
        groups_path(actor),
        &[
            ("programme_id", String::new()),
            ("academic_year_id", default_year),
            ("active_from", String::new()),
            ("active_until", String::new()),
            ("label", String::new()),
            ("capacity", String::new()),
        ],
    )
    .overlay(view.typed.as_ref());
    let create_open = view.typed.as_ref().is_some_and(|t| t.key == "create");
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let c = db::summaries::groups(&req.tx, actor.school.today)
        .await
        .map_err(|e| auth.internal(e))?;
    let n = |v: i64| fmt.digits(&v.to_string());
    let stats = crate::ui::stats(
        tr,
        &[
            ("groups-stat-open", n(c[0]), ""),
            (
                "groups-stat-seats",
                fmt.digits(&format!("{}/{}", c[1], c[2])),
                "",
            ),
            ("groups-stat-full", n(c[3]), "late"),
        ],
    );
    Ok(ListPage {
        stats,
        layout,
        tr,
        shell,
        title: tr.t("groups-title"),
        no_actions: if manage {
            vec![HeaderAction {
                href: "#new-group".into(),
                icon: "plus".into(),
                label: tr.t("groups-add"),
            }]
        } else {
            Vec::new()
        },
        back_href: String::new(),
        notice: view.notice.clone(),
        problem: view.problem.clone(),
        search_action: groups_path(actor),
        q,
        year,
        programme,
        years,
        programmes: programme_choices(req, auth, tr, true).await?,
        include_archived,
        columns,
        table,
        manage,
        create,
        create_years: with_prompt(tr, year_options().collect()),
        create_programmes: with_prompt(tr, programme_choices(req, auth, tr, false).await?),
        create_open,
        pick_week: query
            .get("pick")
            .filter(|p| *p == "week")
            .map(|_| tr.t("groups-pick-week")),
    })
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewGroups);
    let tr = crate::page::translator_for_actor(&req.actor);
    let view = View {
        notice: notice_text(tr, &query),
        ..View::default()
    };
    let page = build_list(&req, &auth, &query, &view).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn create(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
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
            drop(req);
            refuse(
                &auth,
                &mut conn,
                failed,
                Back::List,
                Typed {
                    key: "create".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// One group

/// The roster block, also served alone as the htmx fragment of the date field.
pub struct RosterView {
    pub group_href: String,
    pub group_label: String,
    pub transfer_stays: String,
    pub on_text: String,
    pub count: String,
    pub rows: Vec<RosterRowView>,
}

pub struct RosterRowView {
    pub name: String,
    /// Where the transfer form for this student opens (office only).
    pub transfer_href: String,
    pub student_href: Option<String>,
    pub membership: Option<HistoryView>,
}

#[derive(Template)]
#[template(path = "office/groups/_roster.html")]
#[allow(dead_code)]
struct RosterFragment {
    tr: Translator,
    roster: RosterView,
    manage: bool,
    date_cfg: DateCfg,
    to_groups: Vec<Choice>,
}

pub struct TeacherLink {
    pub text: String,
    pub href: Option<String>,
}

pub struct TeacherView {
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
    pub transfer: Option<FormView>,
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
    total: String,
    q: String,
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
    roster_action: String,
    on: String,
    roster: RosterView,
    add: FormView,
    picker_action: String,
    pq: String,
    student_choices: Vec<Choice>,
    more_note: String,
    over: Option<String>,
    history: Vec<HistoryView>,
    history_open: bool,
    to_groups: Vec<Choice>,
}

/// A membership already represented by the chosen-date roster is not listed again in history.
fn roster_only(e: &EnrolmentRow, d: &groups::Detail) -> bool {
    e.starts_on <= d.on
        && e.ends_on.is_none_or(|end| end > d.on)
        && d.roster.iter().any(|r| r.student_id == e.student_id)
}

fn roster_view(
    tr: Translator,
    fmt: &SchoolFormat,
    actor: &Actor,
    group: Uuid,
    d: &groups::Detail,
    typed: Option<&Typed>,
    q: &str,
) -> RosterView {
    let needle = q.trim().to_lowercase();
    let base = office_root(actor);
    let manage = may(actor, Action::ManageEnrolments);
    RosterView {
        group_href: group_path(actor, group),
        group_label: d.group.label.clone(),
        transfer_stays: tr.t_args(
            "groups-transfer-stays",
            &Args::new().str("group", d.group.label.clone()),
        ),
        on_text: fmt.date(d.on),
        count: tr.t_args(
            "groups-roster-count",
            &Args::new()
                .num("count", d.roster.len() as i64)
                .str("date", fmt.date(d.on)),
        ),
        rows: d
            .roster
            .iter()
            .filter(|r| needle.is_empty() || r.name.to_lowercase().contains(&needle))
            .map(|r| RosterRowView {
                name: r.name.clone(),
                transfer_href: format!(
                    "{base}/enrolments/transfer?student={}&from={group}",
                    r.student_id
                ),
                student_href: groups::office(actor).then(|| record_path(actor, r.student_id)),
                membership: d
                    .history
                    .iter()
                    .find(|e| e.student_id == r.student_id && roster_only(e, d))
                    .map(|e| history_view(tr, fmt, actor, e, d.today, manage, typed)),
            })
            .collect(),
    }
}

async fn build_group(
    req: &Request<'_>,
    auth: &Auth,
    id: Uuid,
    on: Option<NaiveDate>,
    pq: &str,
    q: &str,
    view: &View,
) -> Result<GroupPage, Problem> {
    let actor = &req.actor;
    let d = groups::load(req, id, on)
        .await
        .map_err(|e| load_problem(e, auth))?;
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
        &[
            ("label", g.label.clone()),
            (
                "capacity",
                g.capacity.map(|c| c.to_string()).unwrap_or_default(),
            ),
        ],
    )
    .overlay(typed);
    let archive = FormView::new(
        "archive",
        format!("{me}/archive"),
        &[("reason", String::new())],
    )
    .overlay(typed);

    let teachers: Vec<TeacherView> = d
        .teachers
        .iter()
        .map(|a| {
            let open = a.ends_on.is_none_or(|e| e > d.today);
            let prefix = format!("tend-{}", a.id);
            TeacherView {
                text: dates_text(
                    tr,
                    &fmt,
                    "groups-assignment-open",
                    "groups-assignment-range",
                    &a.staff_name,
                    a.starts_on,
                    a.ends_on,
                ),
                href: may(actor, Action::ViewStaffDirectory)
                    .then(|| super::staff::profile_path(actor, a.staff_id)),
                open,
                end: (manage && open).then(|| {
                    FormView::new(
                        &prefix,
                        format!("{base}/teaching-assignments/{}/end", a.id),
                        &[("effective_on", String::new()), ("reason", String::new())],
                    )
                    .overlay(typed)
                }),
            }
        })
        .collect();

    let today_text = d.today.to_string();
    let assign = FormView::new(
        "assign",
        format!("{me}/teachers"),
        &[
            ("staff_id", String::new()),
            ("starts_on", today_text.clone()),
        ],
    )
    .overlay(typed);
    let staff = db::staff::directory::list(
        &req.tx,
        &db::staff::Query {
            q: None,
            kind: None,
            directory: None,
            active_on: Some(d.today),
            limit: 200,
            offset: 0,
        },
        d.today,
    )
    .await
    .map_err(db_problem(auth))?;
    let mut staff_choices = vec![Choice::new("", tr.t("groups-choose"))];
    staff_choices.extend(
        staff
            .iter()
            .map(|s| Choice::new(s.id.to_string(), s.name())),
    );

    let manage_enrolments = may(actor, Action::ManageEnrolments);
    let history: Vec<HistoryView> = d
        .history
        .iter()
        .filter(|e| !roster_only(e, &d))
        .map(|e| history_view(tr, &fmt, actor, e, d.today, manage_enrolments, typed))
        .collect();
    let history_open = d.on != d.today || !history.is_empty();

    // The student picker: a plain GET search, results as the options of the select.
    let add = FormView::new(
        "add",
        format!("{me}/enrolments"),
        &[
            ("student_id", String::new()),
            ("starts_on", today_text),
            ("capacity_override_reason", String::new()),
        ],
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
    let mut student_choices = vec![Choice::new("", tr.t("groups-choose"))];
    student_choices.extend(found.iter().take(30).map(|s| {
        Choice::new(
            s.student_id.to_string(),
            format!(
                "{} · {}",
                crate::page::display_name(s.name_ar.as_deref(), s.name_latin.as_deref()),
                fmt.digits(&s.school_number)
            ),
        )
    }));
    // A student chosen before a refusal stays an option, so the retry keeps them.
    if let Some(chosen) = typed
        .filter(|t| t.key == "add")
        .map(|t| t.form.text("student_id"))
        .filter(|s| !s.is_empty())
        && !student_choices.iter().any(|c| c.value == chosen)
        && let Ok(chosen_id) = Uuid::parse_str(&chosen)
        && let Ok(Some(rec)) = db::students::get(&req.tx, chosen_id).await
    {
        student_choices.push(Choice::new(
            chosen,
            crate::page::display_name(rec.name_ar.as_deref(), rec.name_latin.as_deref()),
        ));
    }
    let over = view.over.map(|c| {
        tr.t_args(
            "groups-capacity-warning",
            &Args::new()
                .num("count", c.count)
                .num("capacity", i64::from(c.capacity)),
        )
    });

    let weekly_days = {
        let sessions = db::timetable::reads::office_sessions(
            &req.tx,
            d.today,
            d.today + chrono::Duration::days(13),
            &db::timetable::reads::Filter {
                group_id: Some(id),
                ..Default::default()
            },
        )
        .await
        .map_err(|e| auth.internal(e))?;
        let mut days: Vec<i16> = sessions
            .iter()
            .filter(|v| !v.is_holiday())
            .map(|v| chrono::Datelike::weekday(&v.date).number_from_monday() as i16)
            .collect();
        days.sort_unstable();
        days.dedup();
        if days.is_empty() {
            tr.t("groups-days-none")
        } else {
            days.iter()
                .map(|n| tr.t(&format!("weekday-{n}")))
                .collect::<Vec<_>>()
                .join("، ")
        }
    };
    Ok(GroupPage {
        layout,
        tr,
        shell,
        title: g.label.clone(),
        no_actions: {
            let mut a = vec![HeaderAction {
                href: groups_path(actor),
                icon: "users".into(),
                label: tr.t("groups-choose-other"),
            }];
            if manage_enrolments && !g.archived {
                a.push(HeaderAction {
                    href: "#add-pupil".into(),
                    icon: "plus".into(),
                    label: tr.t("groups-add-student-title"),
                });
            }
            a
        },
        subtitle: format!("{} · {}", g.programme_name, g.period_label()),
        current_teacher: teachers.iter().find(|t| t.open).map(|t| TeacherLink {
            text: t.text.clone(),
            href: t.href.clone(),
        }),
        timetable_href: format!("{}/{}/timetable", groups_path(actor), g.id),
        progress_href: progress_href(actor, g.id),
        weekly_days,
        total: fmt.digits(&d.roster.len().to_string()),
        q: q.to_string(),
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
        roster_action: me,
        on: d.on.to_string(),
        roster: roster_view(tr, &fmt, actor, id, &d, typed, q),
        add,
        picker_action: group_path(actor, id),
        pq: pq.to_string(),
        student_choices,
        more_note: if more {
            tr.t("person-pick-more")
        } else {
            String::new()
        },
        over,
        history,
        history_open,
        to_groups: if manage_enrolments {
            transfer_choices(req, auth, tr, id, d.today).await?
        } else {
            Vec::new()
        },
    })
}

fn history_view(
    tr: Translator,
    fmt: &SchoolFormat,
    actor: &Actor,
    e: &EnrolmentRow,
    today: NaiveDate,
    manage: bool,
    typed: Option<&Typed>,
) -> HistoryView {
    let open = e.ends_on.is_none_or(|end| end > today);
    let prefix = format!("mend-{}", e.id);
    HistoryView {
        student: e.student_name.clone(),
        text: dates_text(
            tr,
            fmt,
            "groups-membership-open",
            "groups-membership-range",
            &e.student_name,
            e.starts_on,
            e.ends_on,
        ),
        period: dates_text(
            tr,
            fmt,
            "staff-dates-open",
            "staff-dates-range",
            "",
            e.starts_on,
            e.ends_on,
        ),
        reason: e
            .ended_reason
            .clone()
            .filter(|_| e.ends_on.is_some())
            .unwrap_or_default(),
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
            format!(
                "{}/enrolments/transfer?student={}&from={}",
                office_root(actor),
                e.student_id,
                e.group_id
            )
        } else {
            String::new()
        },
        transfer: (manage && open).then(|| {
            FormView::new(
                &format!("transfer-{}", e.id),
                format!("{}/enrolments/transfer", office_root(actor)),
                &[
                    ("enrolment_id", e.id.to_string()),
                    ("student_id", e.student_id.to_string()),
                    ("from_group_id", e.group_id.to_string()),
                    ("to_group_id", String::new()),
                    ("effective_on", today.to_string()),
                    ("reason", String::new()),
                    ("capacity_override_reason", String::new()),
                ],
            )
            .overlay(typed)
        }),
    }
}

async fn detail(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ViewGroups);
    let tr = crate::page::translator_for_actor(&req.actor);
    let on = query
        .get("on")
        .and_then(|d| domain::calendar::parse_date(d).ok());
    if headers.contains_key("hx-request") && !query.contains_key("pq") {
        // The roster alone, for the date asked.
        let d = groups::load(&req, id, on)
            .await
            .map_err(|e| load_problem(e, &auth))?;
        let fmt = SchoolFormat::new(&req.actor.school, tr);
        let page = RosterFragment {
            tr,
            roster: roster_view(
                tr,
                &fmt,
                &req.actor,
                id,
                &d,
                None,
                query.get("q").map_or("", String::as_str),
            ),
            manage: may(&req.actor, Action::ManageEnrolments),
            date_cfg: date_cfg(&req.actor, tr),
            to_groups: if may(&req.actor, Action::ManageEnrolments) {
                transfer_choices(&req, &auth, tr, id, d.today).await?
            } else {
                Vec::new()
            },
        };
        return Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?));
    }
    let view = View {
        picker_open: query.contains_key("pq"),
        typed: query.contains_key("add_starts_on").then(|| Typed {
            key: "add".into(),
            form: Form::parse(
                query
                    .iter()
                    .map(|(k, v)| {
                        format!(
                            "{}={}",
                            crate::forms::url_encode(k),
                            crate::forms::url_encode(v)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("&")
                    .as_bytes(),
            )
            .scoped("add_"),
            errors: BTreeMap::new(),
        }),
        notice: notice_text(tr, &query),
        ..View::default()
    };
    let pq = query.get("pq").cloned().unwrap_or_default();
    let page = build_group(
        &req,
        &auth,
        id,
        on,
        &pq,
        query.get("q").map_or("", String::as_str),
        &view,
    )
    .await?;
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
async fn refuse(
    auth: &Auth,
    conn: &mut Lease,
    failed: Failed,
    back: Back,
    mut typed: Typed,
) -> Result<Response, Problem> {
    let mut over = None;
    let (status, errors, banner): (
        StatusCode,
        BTreeMap<&'static str, &'static str>,
        Option<&'static str>,
    ) = match failed {
        Failed::Refused(Refused::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Failed::Refused(Refused::Internal(cause)) => return Err(auth.internal(cause)),
        Failed::Refused(Refused::Invalid(errors)) => {
            (StatusCode::UNPROCESSABLE_ENTITY, errors, None)
        }
        Failed::Refused(Refused::Code { code, field }) => {
            let mut errors = BTreeMap::new();
            if let Some(field) = field {
                errors.insert(field, code.title_key());
            }
            (
                code.status(),
                errors,
                field.is_none().then(|| code.title_key()),
            )
        }
        Failed::CapacityExceeded(c) => {
            over = Some(c);
            (
                ProblemCode::CapacityExceeded.status(),
                BTreeMap::new(),
                None,
            )
        }
    };
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    typed.errors = errors
        .iter()
        .map(|(field, key)| ((*field).to_string(), tr.t(key)))
        .collect();
    if over.is_some() && typed.key.starts_with("transfer-") {
        typed.errors.insert(
            "capacity_override_reason".into(),
            tr.t("problem-capacity-exceeded"),
        );
    }
    // A field the page has no place for ("group_id": the group is archived) is said in the banner.
    let page_level = typed.errors.get("group_id").cloned();
    let problem = Some(page_level.unwrap_or_else(|| {
        tr.t(banner.unwrap_or(if over.is_some() {
            "problem-capacity-exceeded"
        } else {
            "problem-validation-failed"
        }))
    }));
    let response = match back {
        Back::List => {
            let view = View {
                problem,
                typed: Some(typed),
                ..View::default()
            };
            let page = build_list(&req, auth, &HashMap::new(), &view).await?;
            render(status, &page, &HeaderMap::new())?
        }
        Back::Group { id, on } => {
            let pq = typed.form.text("pq");
            let view = View {
                problem,
                typed: Some(typed),
                over,
                ..View::default()
            };
            let page = build_group(&req, auth, id, on, &pq, "", &view).await?;
            render(status, &page, &HeaderMap::new())?
        }
        Back::Transfer { student, from } => {
            let view = View {
                problem,
                typed: Some(typed),
                over,
                ..View::default()
            };
            let page = build_transfer(&req, auth, student, from, &view).await?;
            render(status, &page, &HeaderMap::new())?
        }
    };
    Ok(no_store(response))
}

fn back_to(auth: &Auth, id: Uuid, notice: &str) -> String {
    format!("{}/groups/{id}?notice={notice}", base_of(auth))
}

async fn update(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = Form::parse(&body).scoped("change_");
    let input = GroupUpdateForm {
        label: Some(form.text("label")),
        capacity: Some(form.text("capacity")),
    };
    match groups::update_group(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "saved")))
        }
        Err(failed) => {
            drop(req);
            refuse(
                &auth,
                &mut conn,
                failed,
                Back::Group { id, on: None },
                Typed {
                    key: "change".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
        }
    }
}

async fn archive(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = Form::parse(&body).scoped("archive_");
    match groups::archive_group(&req, id, &form.text("reason")).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "archived")))
        }
        Err(failed) => {
            drop(req);
            refuse(
                &auth,
                &mut conn,
                failed,
                Back::Group { id, on: None },
                Typed {
                    key: "archive".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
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
    let input = AssignForm {
        staff_id: form.text("staff_id"),
        starts_on: form.text("starts_on"),
    };
    match groups::assign_teacher(&req, uuid_v7((config.now_ms)()), id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "assigned")))
        }
        Err(failed) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(
                &auth,
                &mut conn,
                failed,
                Back::Group { id, on: None },
                Typed {
                    key: "assign".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
        }
    }
}

/// The group an assignment or a membership belongs to, for the page a refusal is shown on.
async fn group_of(req: &Request<'_>, table: &str, id: Uuid) -> Option<Uuid> {
    let sql = format!("SELECT group_id FROM {table} WHERE id = $1");
    let rows = req
        .tx
        .query_typed(&sql, &[(&id, db::tokio_postgres::types::Type::UUID)])
        .await
        .ok()?;
    rows.first().and_then(|r| r.try_get::<_, Uuid>(0).ok())
}

async fn end_assignment(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let group = group_of(&req, "teaching_assignments", id)
        .await
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let key = format!("tend-{id}");
    let form = Form::parse(&body).scoped(&format!("{key}_"));
    let input = EndForm {
        effective_on: form.text("effective_on"),
        reason: form.text("reason"),
    };
    match groups::end_assignment(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, group, "assignment-ended")))
        }
        Err(failed) => {
            drop(req);
            refuse(
                &auth,
                &mut conn,
                failed,
                Back::Group {
                    id: group,
                    on: None,
                },
                Typed {
                    key,
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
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
    let input = EnrolForm {
        student_id: form.text("student_id"),
        starts_on: form.text("starts_on"),
        capacity_override_reason: form.text("capacity_override_reason"),
    };
    match groups::add_student(&req, uuid_v7((config.now_ms)()), id, &input).await {
        Ok(enrolment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!(
                "{}&on={}",
                back_to(&auth, id, "added"),
                enrolment.starts_on
            )))
        }
        Err(failed) => {
            drop(req);
            refuse(
                &auth,
                &mut conn,
                failed,
                Back::Group { id, on: None },
                Typed {
                    key: "add".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
        }
    }
}

async fn end_enrolment(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let group = group_of(&req, "group_enrolments", id)
        .await
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let key = format!("mend-{id}");
    let form = Form::parse(&body).scoped(&format!("{key}_"));
    let input = EndForm {
        effective_on: form.text("effective_on"),
        reason: form.text("reason"),
    };
    if Form::parse(&body).get("confirmed").is_none() {
        if let (Ok(date), false) = (
            domain::calendar::parse_date(&input.effective_on),
            input.reason.trim().is_empty(),
        ) {
            let d = groups::load(&req, group, None)
                .await
                .map_err(|e| load_problem(e, &auth))?;
            if let Some(e) = d.history.iter().find(|e| e.id == id) {
                let tr = crate::page::translator_for_actor(&req.actor);
                let fmt = SchoolFormat::new(&req.actor.school, tr);
                let rows = vec![
                    (tr.t("groups-review-pupil"), e.student_name.clone()),
                    (tr.t("groups-review-group"), d.group.label.clone()),
                    (tr.t("groups-end-from"), fmt.date(date)),
                    (tr.t("field-reason-required"), input.reason.clone()),
                ];
                let effect = tr.t_args(
                    "groups-review-end-effect",
                    &Args::new()
                        .str("group", d.group.label.clone())
                        .str("date", fmt.date(date)),
                );
                return review(
                    &auth,
                    &req,
                    "groups-membership-end",
                    rows,
                    effect,
                    format!("{}/enrolments/{id}/end", office_root(&req.actor)),
                    &Form::parse(&body),
                    group_path(&req.actor, group),
                    "groups-review-confirm-end",
                    "danger",
                )
                .await;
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
            drop(req);
            refuse(
                &auth,
                &mut conn,
                failed,
                Back::Group {
                    id: group,
                    on: None,
                },
                Typed {
                    key,
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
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
async fn review(
    auth: &Auth,
    req: &Request<'_>,
    title_key: &str,
    rows: Vec<(String, String)>,
    effect: String,
    action: String,
    raw: &Form,
    back_href: String,
    confirm_key: &str,
    variant: &'static str,
) -> Result<Response, Problem> {
    let (tr, layout, shell) = chrome(
        req,
        auth,
        &crate::page::translator_for_actor(&req.actor).t(title_key),
    )
    .await?;
    let page = ReviewPage {
        layout,
        tr,
        shell,
        title: tr.t(title_key),
        no_actions: Vec::new(),
        rows,
        effect,
        action,
        fields: raw
            .pairs()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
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
    to_groups: Vec<Choice>,
    over: Option<String>,
}

async fn build_transfer(
    req: &Request<'_>,
    auth: &Auth,
    student: Uuid,
    from: Uuid,
    view: &View,
) -> Result<TransferPage, Problem> {
    let actor = &req.actor;
    let today = db::groups::today(req).await.map_err(db_problem(auth))?;
    let record = db::students::get(&req.tx, student)
        .await
        .map_err(db_problem(auth))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let source = db::groups::get(&req.tx, from, today)
        .await
        .map_err(db_problem(auth))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let name = crate::page::display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    let tr_title = crate::page::translator_for_actor(actor).t("groups-transfer-title");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let candidates = db::groups::list(
        &req.tx,
        &GroupQuery {
            term_id: None,
            academic_year_id: None,
            programme_id: None,
            q: None,
            include_archived: false,
            taught_by_person: None,
            limit: 500,
            offset: 0,
        },
        today,
    )
    .await
    .map_err(db_problem(auth))?;
    let mut to_groups = vec![Choice::new("", tr.t("groups-choose"))];
    to_groups.extend(candidates.iter().filter(|g| g.id != from).map(|g| {
        Choice::new(
            g.id.to_string(),
            format!("{} · {} · {}", g.label, g.programme_name, g.period_label()),
        )
    }));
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
    let over = view.over.map(|c| {
        tr.t_args(
            "groups-capacity-warning",
            &Args::new()
                .num("count", c.count)
                .num("capacity", i64::from(c.capacity)),
        )
    });
    Ok(TransferPage {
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
        stays: tr.t_args(
            "groups-transfer-stays",
            &Args::new().str("group", source.label.clone()),
        ),
        form,
        to_groups,
        over,
    })
}

async fn transfer_choices(
    req: &Request<'_>,
    auth: &Auth,
    tr: Translator,
    from: Uuid,
    today: NaiveDate,
) -> Result<Vec<Choice>, Problem> {
    let candidates = db::groups::list(
        &req.tx,
        &GroupQuery {
            limit: 500,
            ..GroupQuery::default()
        },
        today,
    )
    .await
    .map_err(db_problem(auth))?;
    let mut choices = vec![Choice::new("", tr.t("groups-choose"))];
    choices.extend(candidates.iter().filter(|g| g.id != from).map(|g| {
        Choice::new(
            g.id.to_string(),
            format!("{} · {} · {}", g.label, g.programme_name, g.period_label()),
        )
    }));
    Ok(choices)
}

async fn transfer_form(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let parse = |key: &str| query.get(key).and_then(|v| Uuid::parse_str(v).ok());
    // Without a student the form has nothing to move: send the office to the groups, where a transfer starts.
    let (Some(student), Some(from)) = (parse("student"), parse("from")) else {
        return Ok(see_other(&groups_path(&req.actor)));
    };
    let page = build_transfer(&req, &auth, student, from, &View::default()).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn transfer(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let raw = Form::parse(&body);
    let sheet_row = Uuid::parse_str(&raw.text("sheet_enrolment")).ok();
    let form = match sheet_row {
        Some(id) => raw.scoped(&format!("transfer-{id}_")),
        None => raw,
    };
    let input = TransferForm {
        student_id: form.text("student_id"),
        from_group_id: form.text("from_group_id"),
        to_group_id: form.text("to_group_id"),
        effective_on: form.text("effective_on"),
        reason: form.text("reason"),
        capacity_override_reason: form.text("capacity_override_reason"),
    };
    let (Ok(student), Ok(from)) = (
        Uuid::parse_str(&input.student_id),
        Uuid::parse_str(&input.from_group_id),
    ) else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    // The review comes first when what was typed is complete; an incomplete form falls through to its field errors.
    if Form::parse(&body).get("confirmed").is_none() {
        if let (Ok(to), Ok(date), false) = (
            Uuid::parse_str(&input.to_group_id),
            domain::calendar::parse_date(&input.effective_on),
            input.reason.trim().is_empty(),
        ) {
            let today = db::groups::today(&req).await.map_err(db_problem(&auth))?;
            let record = db::students::get(&req.tx, student)
                .await
                .map_err(db_problem(&auth))?;
            let (source, target) = (
                db::groups::get(&req.tx, from, today)
                    .await
                    .map_err(db_problem(&auth))?,
                db::groups::get(&req.tx, to, today)
                    .await
                    .map_err(db_problem(&auth))?,
            );
            if let (Some(record), Some(source), Some(target)) = (record, source, target) {
                let tr = crate::page::translator_for_actor(&req.actor);
                let fmt = SchoolFormat::new(&req.actor.school, tr);
                let name = crate::page::display_name(
                    record.name_ar.as_deref(),
                    record.name_latin.as_deref(),
                );
                let rows = vec![
                    (tr.t("groups-review-pupil"), name),
                    (tr.t("groups-transfer-from"), source.label.clone()),
                    (tr.t("groups-transfer-to"), target.label.clone()),
                    (tr.t("groups-transfer-date"), fmt.date(date)),
                    (tr.t("field-reason-required"), input.reason.clone()),
                ];
                let effect = tr.t_args(
                    "groups-review-transfer-effect",
                    &Args::new()
                        .str("from", source.label.clone())
                        .str("to", target.label.clone())
                        .str("date", fmt.date(date)),
                );
                let back = group_path(&req.actor, from);
                return review(
                    &auth,
                    &req,
                    "groups-transfer-title",
                    rows,
                    effect,
                    format!("{}/enrolments/transfer", office_root(&req.actor)),
                    &Form::parse(&body),
                    back,
                    "groups-review-confirm-transfer",
                    "primary",
                )
                .await;
            }
            // A complete form never reaches the write without its review.
            return Err(auth.problem(ProblemCode::NotFound));
        }
    }
    match groups::transfer(&req, uuid_v7((config.now_ms)()), &input).await {
        Ok(enrolment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!(
                "{}&on={}",
                back_to(&auth, enrolment.group_id, "transferred"),
                enrolment.starts_on
            )))
        }
        Err(failed) => {
            drop(req);
            let (back, key) = if let Some(row) = sheet_row {
                (
                    Back::Group { id: from, on: None },
                    format!("transfer-{row}"),
                )
            } else {
                (Back::Transfer { student, from }, String::new())
            };
            refuse(
                &auth,
                &mut conn,
                failed,
                back,
                Typed {
                    key,
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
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

async fn student_groups(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = id_of(&params, "studentId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewGroups);
    let actor = &req.actor;
    let (name, history) = groups::student_history(&req, id)
        .await
        .map_err(|e| load_problem(e, &auth))?;
    let today = db::groups::today(&req).await.map_err(db_problem(&auth))?;
    let tr_title = crate::page::translator_for_actor(actor).t_args(
        "groups-student-title",
        &Args::new().str("name", name.clone()),
    );
    let (tr, layout, shell) = chrome(&req, &auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let manage = may(actor, Action::ManageEnrolments);
    let rows = history
        .iter()
        .map(|e| StudentGroupRow {
            group: e.group_label.clone(),
            group_href: group_path(actor, e.group_id),
            programme: e.programme_name.clone(),
            text: dates_text(
                tr,
                &fmt,
                "groups-membership-open",
                "groups-membership-range",
                &e.group_label,
                e.starts_on,
                e.ends_on,
            ),
            reason: e
                .ended_reason
                .clone()
                .filter(|_| e.ends_on.is_some())
                .unwrap_or_default(),
            transfer_note: e.transferred_from_id.is_some(),
            transfer_href: if manage && e.ends_on.is_none_or(|end| end > today) {
                format!(
                    "{}/enrolments/transfer?student={}&from={}",
                    office_root(actor),
                    e.student_id,
                    e.group_id
                )
            } else {
                String::new()
            },
        })
        .collect();
    let page = StudentGroupsPage {
        layout,
        tr,
        shell,
        title: tr_title,
        no_actions: Vec::new(),
        back_href: record_path(actor, id),
        rows,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
