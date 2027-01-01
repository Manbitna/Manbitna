//! The teacher's groups, web (feature 003 US3, T059; contracts/web-routes.md "Teacher pages"; FR-008,
//! FR-021): `GET /s/{slug}/teacher/groups` lists the groups the teacher is assigned to today, and
//! `…/groups/{id}` shows the roster of one of them as of today, **names only**.
//!
//! Reach is asked of the database on every request, at the date shown (`crate::groups::load`, through
//! `db::relationships::teacher`): a group the teacher does not teach is a 403 page with nothing of the
//! group, an ended assignment removes the roster the same day, and no number or guardian ever appears
//! here. The route carries `{role}` like every web route; only `teacher` is served, any other role is a
//! 404 (the office reads groups under `/office/groups`).

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::body::Bytes;
use db::context::Request;
use domain::directory_views::absent_twice;
use axum::{Extension, Router};
use db::groups::GroupQuery;
use domain::{Action, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::groups::{self, LoadError};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::{Detail as Fact, HeaderAction};
use crate::web::students::common::{allow, chrome};
use crate::web::subject_week::{LinkSet, may_view};
use db::timetable::reads::{self, Filter, Subject};
use crate::data_view::{Action as RowAction, Bulk, DataView, DvColumn, ListDef, ListState, Row, RowActions};
use crate::forms::Form;
use crate::services::Services;
use crate::ui::Cell;
use crate::web::listing;
use crate::web::progress::{Standing, class_standings};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/groups", get(list))
        .route("/s/{slug}/{role}/groups/print", post(print_groups))
        .route("/s/{slug}/{role}/groups/{id}", get(one))
        .route("/s/{slug}/{role}/groups/{id}/print", post(print_roster))
        .route("/s/{slug}/{role}/groups/{id}/behaviour-note", post(note))
}

fn teacher_only(auth: &Auth, params: &HashMap<String, String>) -> Result<(), Problem> {
    if params.get("role").and_then(|r| Role::parse(r)) == Some(Role::Teacher) { Ok(()) } else { Err(auth.problem(ProblemCode::NotFound)) }
}

pub(crate) const GROUPS: ListDef<'static> = ListDef { views: &[], filters: &[], aliases: &[] };
pub(crate) const ROSTER: ListDef<'static> = ListDef { views: &["all", "repetition", "absent"], filters: &["week", "day"], aliases: &[] };

#[derive(Template)]
#[template(path = "schedule/teacher_groups.html")]
#[allow(dead_code)]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    list: DataView,
}

fn found(name: &str, q: &str) -> bool {
    arabic::normalise(name).contains(&arabic::normalise(q))
}

/// The groups taught today as one data view: the rows of the state, or of the selection.
pub(crate) async fn group_list(req: &Request<'_>, auth: &Auth, state: &ListState, ids: Option<&[Uuid]>) -> Result<DataView, Problem> {
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let mut listed = groups::list(req, GroupQuery { term_id: None, academic_year_id: None, programme_id: None, q: None, include_archived: false, taught_by_person: None, limit: groups::PAGE_SIZE, offset: 0 }).await.map_err(|e| auth.internal(e))?;
    listed.retain(|(g, _)| listing::chosen(ids, g.id) && found(&g.label, &state.q));
    let base = school_path(&actor.school.slug, format_args!("/{}/groups", actor.role.as_str()));
    let mut list = listing::empty_list(tr, "my-groups", tr.t("groups-teacher-title"), base.clone(), state, tr.t("groups-teacher-empty"));
    list.search = Some((tr.t("groups-search-label"), state.q.clone()));
    list.columns = vec![
        listing::column(tr, "name", "ui-col-group", 30),
        DvColumn { optional: true, ..listing::column(tr, "programme", "groups-fact-programme", 30) },
        DvColumn { optional: true, ..listing::column(tr, "period", "groups-field-year", 24) },
        DvColumn { trail: true, ..listing::column(tr, "count", "groups-col-students", 14) },
    ];
    list.rows = listed
        .into_iter()
        .map(|(g, _)| {
            let href = format!("{base}/{}", g.id);
            let count = fmt.digits(&g.student_count.to_string());
            Row {
                id: g.id.to_string(),
                name: g.label.clone(),
                second: format!("{} · {}", g.programme_name, g.period_label()),
                cells: vec![Cell::plain(g.label.clone()), Cell::plain(g.programme_name.clone()), Cell::plain(g.period_label()), Cell::plain(count)],
                actions: RowActions {
                    button: None,
                    items: vec![
                        RowAction::link("calendar-days", tr.t("subject-timetable-action"), href.clone()),
                        RowAction::link("chart-bar", tr.t("progress-roster"), format!("{href}/progress")),
                    ],
                },
                href,
                testid: "teacher-group-row".into(),
                ..Row::default()
            }
        })
        .collect();
    Ok(list)
}

async fn list(auth: Auth, headers: HeaderMap, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let state = ListState::parse(GROUPS, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = group_list(&req, &auth, &state, None).await?;
    let actor = &req.actor;
    let list = listing::paged(list, &state, &SchoolFormat::new(&actor.school, crate::page::translator_for_actor(actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = list.label.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let page = ListPage { layout, tr, shell, title, no_actions: Vec::new(), list };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn print_groups(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    groups_document(req, &auth, &services, &Form::parse(&body)).await
}

/// The teacher's own groups on paper; the caller has checked the role.
pub(crate) async fn groups_document(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    allow(auth, &req.actor, Action::ViewOwnSchedule)?;
    let state = ListState::parse(GROUPS, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let list = group_list(&req, auth, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "my_groups", "groups-teacher-title", Vec::new(), ids.is_some());
    listing::print(req, auth, services, form, table).await
}

#[derive(Template)]
#[template(path = "schedule/teacher_group.html")]
#[allow(dead_code)]
struct OnePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    facts: Vec<Fact>,
    count: String,
    list: DataView,
    recitation_href: String,
    roster_href: String,
    nav: crate::ui::WeekNav,
    axis: crate::schedule::WeekAxis,
}

/// The group a teacher may read today. One the teacher does not teach today and an unknown one both
/// answer 403 (003; 019 FR-012).
async fn taught(req: &Request<'_>, auth: &Auth, id: Uuid) -> Result<groups::Detail, Problem> {
    groups::load(req, id, None).await.map_err(|e| match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    })
}

fn group_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// The class roster as one data view (046): names, this month's absences and results, never a number
/// or a guardian.
pub(crate) async fn roster_list(req: &Request<'_>, auth: &Auth, group: Uuid, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, Vec<(&'static str, usize)>), Problem> {
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let mut pupils = class_standings(req, tr, group).await.map_err(|e| auth.internal(e))?;
    let in_view = |view: &str, p: &Standing| match view {
        "repetition" => p.incomplete,
        "absent" => absent_twice(p.absences),
        _ => true,
    };
    let count = |view: &str| pupils.iter().filter(|p| in_view(view, p)).count();
    let counts = [("all", tr.t("dv-all"), count("all")), ("repetition", tr.t("progress-view-repetition"), count("repetition")), ("absent", tr.t("progress-filter-absent"), count("absent"))];
    let path = school_path(&actor.school.slug, format_args!("/teacher/groups/{group}"));
    let mut list = listing::empty_list(tr, "roster", tr.t("groups-roster-title"), path.clone(), state, tr.t("sched-empty-roster"));
    list.views = listing::views(state, &path, &fmt, &counts);
    let counts = counts.iter().map(|(key, _, n)| (*key, *n)).collect();
    let note = crate::web::behaviour::writer(actor);
    if note {
        list.bulk = vec![Bulk { icon: "message-circle".into(), label: tr.t("behaviour-note-action"), action: format!("{path}/behaviour-note"), same_tab: true }];
    }
    pupils.retain(|p| in_view(&state.view, p) && listing::chosen(ids, p.student) && found(&p.name, &state.q));
    list.search = Some((tr.t("groups-student-search"), state.q.clone()));
    list.columns = vec![
        listing::column(tr, "name", "ui-col-name", 30),
        DvColumn { optional: true, ..listing::column(tr, "absence", "progress-absence", 34) },
        DvColumn { optional: true, ..listing::column(tr, "memorization", "progress-memorization", 18) },
        DvColumn { optional: true, ..listing::column(tr, "repetition", "progress-repetition", 18) },
    ];
    list.rows = pupils
        .into_iter()
        .map(|p| {
            let [absence, mark, repetition] = p.results;
            // Each pupil's week, on the shared student route (019 US3).
            let week = school_path(&actor.school.slug, format_args!("/teacher/students/{}/timetable", p.student));
            let mut items = vec![
                RowAction::link("chart-bar", tr.t("progress-roster"), p.report),
                RowAction::link("calendar-days", tr.t("subject-timetable-action"), week.clone()),
            ];
            if note {
                items.push(RowAction::link("message-circle", tr.t("behaviour-note-action"), crate::web::behaviour::compose_href(actor, &[p.student], None, Some(group), &path)));
            }
            Row {
                id: p.student.to_string(),
                name: p.name.clone(),
                second: format!("{absence} · {mark}"),
                cells: vec![Cell::plain(p.name), Cell::plain(absence), Cell::plain(mark), Cell::plain(repetition)],
                actions: RowActions { button: None, items },
                href: week,
                testid: "roster-row".into(),
                ..Row::default()
            }
        })
        .collect();
    Ok((list, counts))
}

/// 040 FR-004: the ticked pupils open the compose page. Each id is checked against today's roster of a
/// group the teacher still teaches.
async fn note(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let id = group_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    taught(&req, &auth, id).await?;
    if !crate::web::behaviour::writer(&req.actor) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let state = ListState::parse(ROSTER, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(&form);
    let (list, _) = roster_list(&req, &auth, id, &state, ids.as_deref()).await?;
    let students: Vec<Uuid> = list.rows.iter().filter_map(|r| Uuid::parse_str(&r.id).ok()).collect();
    let back = school_path(&req.actor.school.slug, format_args!("/teacher/groups/{id}"));
    if students.is_empty() {
        return Ok(see_other(&back));
    }
    Ok(see_other(&crate::web::behaviour::compose_href(&req.actor, &students, None, Some(id), &back)))
}

async fn print_roster(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let id = group_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    roster_document(req, &auth, &services, id, &Form::parse(&body)).await
}

pub(crate) async fn roster_document(req: Request<'_>, auth: &Auth, services: &Services, id: Uuid, form: &Form) -> Result<Response, Problem> {
    let detail = taught(&req, auth, id).await?;
    let state = ListState::parse(ROSTER, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, _) = roster_list(&req, auth, id, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor));
    let mut table = listing::printed(&list, &state, &fmt, "class_roster", "groups-roster-title", Vec::new(), ids.is_some());
    table.chips.insert(0, detail.group.label.clone());
    listing::print(req, auth, services, form, table).await
}

async fn one(auth: Auth, State(config): State<Config>, headers: HeaderMap, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let id = group_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = &req.actor;
    // Today's roster, and only while an assignment covers today.
    let detail = taught(&req, &auth, id).await?;
    let state = ListState::parse(ROSTER, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (list, _) = roster_list(&req, &auth, id, &state, None).await?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&actor.school, crate::page::translator_for_actor(actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
    // 019 research R6: the group's whole week, after the policy (a teacher of the group today).
    let subject = Subject::Group(id);
    let links = LinkSet::load(&req, today).await.map_err(|e| auth.internal(e))?;
    if !may_view(actor, subject, &links) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let (tr, layout, shell) = chrome(&req, &auth, &detail.group.label).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let g = &detail.group;
    let base = school_path(&actor.school.slug, format_args!("/teacher/groups/{id}"));
    let window = crate::web::teacher::schedule::window(actor, tr, today, query.get("week").map(String::as_str), &base);
    let filter = Filter { group_id: Some(id), ..Filter::default() };
    let mut sessions = reads::office_sessions(&req.tx, window.from, window.to, &filter).await.map_err(|e| auth.internal(e))?;
    // 038 FR-050: the reason stays with the direction and the session's teacher, on the session's own page.
    sessions.iter_mut().for_each(|s| s.cancel_note = None);
    let calendar = reads::week_calendar(&req, reads::CalendarViewer::Subject(subject), window.from, window.to, None).await.map_err(|e| auth.internal(e))?;
    // A cell opens its register only for the teacher of record; teacher and room names stay plain.
    let lessons: Vec<crate::schedule::WeekLesson> = sessions
        .iter()
        .filter(|s| !s.is_holiday())
        .map(|s| {
            let href = links.cell(subject, s, window.from, &base).primary;
            crate::web::teacher::schedule::session_lesson(s, tr, &fmt, true, false, None, href)
        })
        .collect();
    let now = fmt.local(crate::web::attendance_ui::now_utc(&config));
    let axis = crate::schedule::week_axis(
        crate::schedule::AxisInput {
            from: window.from,
            now,
            open: query.get("day").map(String::as_str),
            mode: crate::schedule::AxisMode::parse(query.get("view").map(String::as_str)),
            recurring: false,
            cluster: query.get("cluster").map(String::as_str),
            unavailable: &[],
            read_only: true,
            base: &base,
            calendar: &calendar,
            hours: &[],
            lessons: &lessons,
            places: &[],
        },
        tr,
        &fmt,
    );
    let group_actions = vec![HeaderAction { icon: "plus".into(), label: tr.t("extra-add-action"), href: school_path(&actor.school.slug, format_args!("/teacher/extra-sessions/new?group={id}")) }, crate::web::inbox::class_notice(actor, tr, id)];
    let page = OnePage {
        layout,
        tr,
        shell,
        title: g.label.clone(),
        no_actions: group_actions,
        back_href: school_path(&actor.school.slug, format_args!("/{}/groups", actor.role.as_str())),
        facts: vec![Fact { label: tr.t("groups-fact-programme"), value: g.programme_name.clone(), ltr: false }, Fact { label: tr.t("groups-field-year"), value: g.period_label(), ltr: false }],
        count: tr.t_args("groups-roster-count", &Args::new().num("count", detail.roster.len() as i64).str("date", fmt.date(detail.on))),
        list,
        recitation_href: crate::web::progress::recitation_href(&actor.school.slug, id),
        roster_href: format!("{base}/progress"),
        nav: window.nav,
        axis,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
