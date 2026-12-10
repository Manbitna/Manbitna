//! One subject's week: a group, a teacher, a room or a student (feature 019; FR-001 to FR-008, FR-012;
//! contracts/timetable-views.md "Web routes"; data-model.md "Subject week", "Link set").
//!
//! The routes are added per story; each one resolves its subject and calls [`published`]. The access
//! check and the existence check answer alike: an unknown id and an id outside the viewer's reach are
//! both the not-found page (FR-012), so a refusal says nothing about what exists.

use std::collections::{HashMap, HashSet};

use askama::Template;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use db::timetable::reads::{self, CalendarViewer, Filter, Reach, SessionView, Subject};
use domain::{Action, Decision, RelationshipCheck, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, member};
use crate::render::SchoolFormat;
use crate::schedule::{self, CellLinks, Name, SubjectLinks};
use crate::school_host::school_path;
use crate::ui::{HeaderAction, WeekGrid};
use crate::web::students::common::chrome;
use crate::web::teacher::schedule::window;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    let office = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{office}/groups/{{id}}/timetable"), get(group_week))
        .route(&format!("{office}/staff/{{id}}/timetable"), get(teacher_week))
        // `student_id`, like the record's own routes: one path segment keeps one parameter name.
        .route("/s/{slug}/{role}/students/{student_id}/timetable", get(student_week))
}

/// The subject's id from the path; a malformed id is the same not found as an unknown one.
fn subject_id(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("id").and_then(|id| Uuid::parse_str(id).ok()).ok_or_else(|| not_found(auth))
}

/// `/s/{slug}/{role}` of the request, from its path.
fn role_root(params: &HashMap<String, String>) -> String {
    school_path(params.get("slug").map_or("", String::as_str), format_args!("/{}", params.get("role").map_or("", String::as_str)))
}

async fn group_week(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, Subject::Group(id), Route::Office, query, format!("{root}/office/groups/{id}/timetable"), format!("{root}/office/groups/{id}")).await
}

async fn teacher_week(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, Subject::Teacher(id), Route::Office, query, format!("{root}/office/staff/{id}/timetable"), format!("{root}/office/staff/{id}")).await
}

async fn student_week(auth: Auth, Path(mut params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    if let Some(id) = params.remove("student_id") {
        params.insert("id".into(), id);
    }
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, Subject::Student(id), Route::Any, query, format!("{root}/students/{id}/timetable"), format!("{root}/students/{id}")).await
}

/// The room page is the room's week (research R5); its route is the calendar's `rooms/{id}`.
pub async fn room_week(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, Subject::Room(id), Route::Office, query, format!("{root}/office/rooms/{id}"), format!("{root}/office/calendar?tab=rooms")).await
}

#[derive(Template)]
#[template(path = "schedule/subject_week.html")]
#[allow(dead_code)]
pub struct SubjectWeekPage {
    pub layout: Layout,
    pub tr: Translator,
    pub shell: Shell,
    pub title: String,
    pub no_actions: Vec<HeaderAction>,
    pub back_href: String,
    /// The subject is no longer active today: archived group or room, ended stint, not enrolled.
    pub inactive: bool,
    pub empty: bool,
    pub grid: WeekGrid,
}

/// The same answer for an unknown subject and a refused one (FR-012).
pub fn not_found(auth: &Auth) -> Problem {
    auth.problem(ProblemCode::NotFound)
}

/// Whether the policy lets the actor open the subject's week today, with no query of its own (plan.md
/// "Performance Goals"): the office any subject; a teacher a group in their link set (the same rule as
/// `relationships::teacher::reaches_group`); a child's or a pupil's week passes here when the role may
/// have it and the student read re-checks the relationship in SQL (`family_week`). Nobody else.
pub fn may_view(actor: &db::context::Actor, subject: Subject, links: &LinkSet) -> bool {
    let school_id = actor.school_id;
    let (action, resource) = match subject {
        Subject::Group(group_id) => (Action::ViewGroupSchedule, Resource::Group { school_id, group_id }),
        Subject::Student(student_id) => (Action::ViewChildSchedule, Resource::Student { school_id, student_id }),
        Subject::Teacher(_) | Subject::Room(_) => (Action::ViewSchedule, Resource::School(school_id)),
    };
    match domain::can(&domain::Actor::Member(member(actor)), action, &resource) {
        Decision::Allow => true,
        Decision::Defer(RelationshipCheck::TeacherReachesGroup { group_id, .. }) => links.taught.contains(&group_id),
        Decision::Defer(
            RelationshipCheck::TeacherReachesStudent { .. } | RelationshipCheck::GuardianCanViewChild { .. } | RelationshipCheck::StudentOwnsRecord { .. },
        ) => matches!(subject, Subject::Student(_)),
        _ => false,
    }
}

/// How the student read checks the viewer's reach (`family_week`), by role.
fn reach_of(role: Role) -> Option<Reach> {
    match role {
        Role::Director | Role::Administrator => Some(Reach::Office),
        Role::Teacher => Some(Reach::Teacher),
        Role::Guardian => Some(Reach::Guardian),
        Role::Student => Some(Reach::Student),
        Role::FinanceOfficer => None,
    }
}

/// What the viewer may open from the cells, computed once per page (data-model.md "Link set"): the office
/// every group, teacher and room and the change page of an editable session; a teacher the groups they
/// teach today and the registers of their own sessions; families nothing.
pub struct LinkSet {
    root: String,
    office: bool,
    taught: HashSet<Uuid>,
    own_staff: HashSet<Uuid>,
}

impl LinkSet {
    pub async fn load(req: &Request<'_>, today: chrono::NaiveDate) -> db::Result<Self> {
        let actor = &req.actor;
        let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
        let office = matches!(actor.role, Role::Director | Role::Administrator);
        let (taught, own_staff) = if actor.role == Role::Teacher {
            let (groups, staff) = reads::teacher_links(&req.tx, actor.person_id, today).await?;
            (groups.into_iter().collect(), staff.into_iter().collect())
        } else {
            Default::default()
        };
        Ok(Self { root, office, taught, own_staff })
    }

    fn group(&self, id: Uuid, week: chrono::NaiveDate) -> Name {
        if self.office {
            Name::Link(format!("{}/office/groups/{id}/timetable?week={week}", self.root))
        } else if self.taught.contains(&id) {
            Name::Link(format!("{}/groups/{id}?week={week}", self.root))
        } else {
            Name::Plain
        }
    }

    fn office_link(&self, path: std::fmt::Arguments<'_>, week: chrono::NaiveDate) -> Name {
        if self.office { Name::Link(format!("{}/office/{path}?week={week}", self.root)) } else { Name::Plain }
    }

    /// The links of one cell on `subject`'s week starting `week`: each subject link opens the same week
    /// (FR-002), and the subject's own kind is not repeated (FR-008).
    pub fn cell(&self, subject: Subject, v: &SessionView, week: chrono::NaiveDate) -> CellLinks {
        let mut links = SubjectLinks {
            group: self.group(v.group_id, week),
            teacher: v.teacher_id.map_or(Name::Plain, |id| self.office_link(format_args!("staff/{id}/timetable"), week)),
            room: v.room_id.map_or(Name::Plain, |id| self.office_link(format_args!("rooms/{id}"), week)),
        };
        match subject {
            Subject::Group(_) => links.group = Name::Hidden,
            Subject::Teacher(_) => links.teacher = Name::Hidden,
            Subject::Room(_) => links.room = Name::Hidden,
            Subject::Student(_) => {}
        }
        let primary = if self.office && v.editable {
            format!("{}/office/sessions/{}/change", self.root, v.id)
        } else if v.teacher_id.is_some_and(|id| self.own_staff.contains(&id)) {
            format!("{}/sessions/{}/register", self.root, v.id)
        } else {
            String::new()
        };
        CellLinks { primary, subjects: Some(links), overlap: false }
    }
}

/// Who a route serves: `Office` routes live under `/office` and serve the director and the
/// administrator only (contracts "Web routes"); `Any` leaves the answer to the policy.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Office,
    Any,
}

/// The published week of `subject` (`base` is the page's own path, for the week links): refused and
/// unknown alike as not found, then the subject's sessions, its calendar and the cells' links.
pub async fn published(auth: Auth, db: Db, subject: Subject, route: Route, query: HashMap<String, String>, base: String, back_href: String) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (today, heading) = reads::subject_heading(&req.tx, subject, &req.actor.school.timezone).await.map_err(|e| auth.internal(e))?;
    let Some(heading) = heading else { return Err(not_found(&auth)) };
    let links = LinkSet::load(&req, today).await.map_err(|e| auth.internal(e))?;
    let is_office = matches!(req.actor.role, Role::Director | Role::Administrator);
    if (route == Route::Office && !is_office) || !may_view(&req.actor, subject, &links) {
        return Err(not_found(&auth));
    }
    let actor = &req.actor;
    let name = display_name(heading.name_ar.as_deref(), heading.name_latin.as_deref());
    let kind = match subject {
        Subject::Group(_) => "group",
        Subject::Teacher(_) => "teacher",
        Subject::Room(_) => "room",
        Subject::Student(_) => "student",
    };
    let title = crate::page::translator_for_actor(actor).t_args(&format!("subject-week-title-{kind}"), &Args::new().str("name", name));
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let w = window(actor, tr, today, query.get("week").map(String::as_str), &base);
    let views = match subject {
        Subject::Student(student) => {
            let Some(reach) = reach_of(actor.role) else { return Err(not_found(&auth)) };
            let week = reads::family_week(&req.tx, actor.person_id, reach, student, today, w.from, w.to).await.map_err(|e| auth.internal(e))?;
            // The read re-checks reach: no reach is the same not-found answer as an unknown student.
            let Some(week) = week else { return Err(not_found(&auth)) };
            week.sessions
        }
        Subject::Group(id) => office(&req, &auth, w.from, w.to, Filter { group_id: Some(id), ..Filter::default() }).await?,
        Subject::Teacher(id) => office(&req, &auth, w.from, w.to, Filter { teacher_id: Some(id), ..Filter::default() }).await?,
        Subject::Room(id) => office(&req, &auth, w.from, w.to, Filter { room_id: Some(id), ..Filter::default() }).await?,
    };
    let calendar = reads::week_calendar(&req, CalendarViewer::Subject(subject), w.from, w.to, None).await.map_err(|e| auth.internal(e))?;
    // Holiday rows never become cells: week_grid drops them and the calendar shades their day.
    let empty = !views.iter().any(|v| !v.is_holiday());
    // A student's two groups can meet at once (US1 scenario 3); a group, teacher or room clash is the
    // timetable editor's to show.
    let overlapping = if matches!(subject, Subject::Student(_)) { schedule::overlaps(&views) } else { HashSet::new() };
    let grid = schedule::week_grid(&views, &calendar, w.from, w.today, query.get("day").map(String::as_str), &base, tr, &fmt, |v| CellLinks {
        overlap: overlapping.contains(&v.id),
        ..links.cell(subject, v, w.from)
    });
    let page = SubjectWeekPage { layout, tr, shell, title, no_actions: Vec::new(), back_href, inactive: !heading.active, empty, grid };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn office(req: &Request<'_>, auth: &Auth, from: chrono::NaiveDate, to: chrono::NaiveDate, filter: Filter) -> Result<Vec<SessionView>, Problem> {
    reads::office_sessions(&req.tx, from, to, &filter).await.map_err(|e| auth.internal(e))
}
