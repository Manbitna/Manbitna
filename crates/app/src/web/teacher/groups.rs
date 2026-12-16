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
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::groups::GroupQuery;
use domain::{Action, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::groups::{self, LoadError};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Detail as Fact, HeaderAction};
use crate::web::students::common::{allow, chrome};
use crate::web::subject_week::{LinkSet, may_view};
use crate::web::{no_store, render};
use db::timetable::reads::{self, Filter, Subject};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/groups", get(list))
        .route("/s/{slug}/{role}/groups/{id}", get(one))
}

fn teacher_only(auth: &Auth, params: &HashMap<String, String>) -> Result<(), Problem> {
    if params.get("role").and_then(|r| Role::parse(r)) == Some(Role::Teacher) {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::NotFound))
    }
}

pub struct GroupRowView {
    pub label: String,
    pub href: String,
    pub detail: String,
    pub count: String,
}

#[derive(Template)]
#[template(path = "schedule/teacher_groups.html")]
#[allow(dead_code)]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    rows: Vec<GroupRowView>,
}

async fn list(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let actor = &req.actor;
    let tr_title = crate::page::translator_for_actor(actor).t("groups-teacher-title");
    let (tr, layout, shell) = chrome(&req, &auth, &tr_title).await?;
    let listed = groups::list(
        &req,
        GroupQuery {
            term_id: None,
            academic_year_id: None,
            programme_id: None,
            q: None,
            include_archived: false,
            taught_by_person: None,
            limit: groups::PAGE_SIZE,
            offset: 0,
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let base = school_path(
        &actor.school.slug,
        format_args!("/{}/groups", actor.role.as_str()),
    );
    let rows = listed
        .iter()
        .map(|(g, _)| GroupRowView {
            label: g.label.clone(),
            href: format!("{base}/{}", g.id),
            detail: format!("{} · {}", g.programme_name, g.period_label()),
            count: tr.t_args(
                "groups-count-plain",
                &Args::new().num("count", g.student_count),
            ),
        })
        .collect();
    let page = ListPage {
        layout,
        tr,
        shell,
        title: tr.t("groups-teacher-title"),
        no_actions: Vec::new(),
        back_href: String::new(),
        rows,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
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
    names: Vec<RosterName>,
    roster_href: String,
    grid: crate::ui::WeekGrid,
}

struct RosterName {
    name: String,
    href: String,
    progress_href: String,
}

async fn one(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let id = params
        .get("id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = &req.actor;
    // Today's roster, and only while an assignment covers today. A group the teacher does not teach today
    // and an unknown one both answer 403 (003; 019 FR-012 holds: the two answers are the same).
    let detail = groups::load(&req, id, None).await.map_err(|e| match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    })?;
    let today = db::timetable::today(&req)
        .await
        .map_err(|e| auth.internal(e))?;
    // 019 research R6: the group's whole week, after the policy (a teacher of the group today).
    let subject = Subject::Group(id);
    let links = LinkSet::load(&req, today)
        .await
        .map_err(|e| auth.internal(e))?;
    if !may_view(actor, subject, &links) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let (tr, layout, shell) = chrome(&req, &auth, &detail.group.label).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let g = &detail.group;
    let base = school_path(&actor.school.slug, format_args!("/teacher/groups/{id}"));
    let window = crate::web::teacher::schedule::window(
        actor,
        tr,
        today,
        query.get("week").map(String::as_str),
        &base,
    );
    let filter = Filter {
        group_id: Some(id),
        ..Filter::default()
    };
    let sessions = reads::office_sessions(&req.tx, window.from, window.to, &filter)
        .await
        .map_err(|e| auth.internal(e))?;
    let calendar = reads::week_calendar(
        &req,
        reads::CalendarViewer::Subject(subject),
        window.from,
        window.to,
        None,
    )
    .await
    .map_err(|e| auth.internal(e))?;
    // A cell opens its register only for the teacher of record; teacher and room names stay plain.
    let grid = crate::schedule::week_grid(
        &sessions,
        &calendar,
        window.from,
        today,
        query.get("day").map(String::as_str),
        &base,
        tr,
        &fmt,
        |s| links.cell(subject, s, window.from, &base),
    );
    let page = OnePage {
        layout,
        tr,
        shell,
        title: g.label.clone(),
        no_actions: Vec::new(),
        back_href: school_path(
            &actor.school.slug,
            format_args!("/{}/groups", actor.role.as_str()),
        ),
        facts: vec![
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
        ],
        count: tr.t_args(
            "groups-roster-count",
            &Args::new()
                .num("count", detail.roster.len() as i64)
                .str("date", fmt.date(detail.on)),
        ),
        // Each pupil's week, on the shared student route (019 US3).
        names: detail
            .roster
            .iter()
            .map(|r| RosterName {
                name: r.name.clone(),
                href: school_path(
                    &actor.school.slug,
                    format_args!("/teacher/students/{}/timetable", r.student_id),
                ),
                progress_href: crate::web::progress::href(
                    &actor.school.slug,
                    actor.role,
                    r.student_id,
                ),
            })
            .collect(),
        roster_href: format!("{base}/progress"),
        grid,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
