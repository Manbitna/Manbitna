//! Family and student released attendance pages (feature 004 US5 T128; web-routes.md "Families and students"):
//! - `GET /s/{slug}/guardian/child/{studentId}/attendance` (403 unless linked today)
//! - `GET /s/{slug}/student/attendance` (own released attendance only)

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::{Duration, NaiveDate};
use db::registers;
use domain::{Action, Resource, Role};
use i18n::Translator;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{allow_action, mark_label, now_utc, private_no_store, school_today};
use crate::web::students::common::{chrome, home_path};
use crate::web::render;

/// The routes of the family's attendance pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/child/{studentId}/attendance", get(child_attendance))
        .route("/s/{slug}/{role}/attendance", get(my_attendance))
}

struct FamilyRow {
    group_label: String,
    date_label: String,
    time_label: String,
    mark_label: String,
    mark: String,
    corrected: bool,
}

#[derive(Template)]
#[template(path = "attendance/family/attendance.html")]
struct FamilyAttendancePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    student_name: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    entries: Vec<FamilyRow>,
}

async fn render_family(
    req: &db::context::Request<'_>,
    auth: &Auth,
    student_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
    back_href: String,
    headers: &HeaderMap,
) -> Result<Response, Problem> {
    let Some(view) = registers::family_attendance(&req.tx, student_id, from, to)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("family-attendance-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let entries = view
        .entries
        .iter()
        .map(|e| FamilyRow {
            group_label: e.group_label.clone(),
            date_label: fmt.date(e.register_date),
            time_label: match (e.start_time, e.end_time) {
                (Some(s), Some(en)) => fmt.digits(&format!("{}-{}", s.format("%H:%M"), en.format("%H:%M"))),
                _ => String::new(),
            },
            mark_label: mark_label(&tr, &view.labels, e.mark),
            mark: e.mark.as_str().to_string(),
            corrected: e.corrected,
        })
        .collect();
    let page = FamilyAttendancePage {
        layout,
        tr,
        shell,
        title,
        student_name: view.student_name,
        no_actions: Vec::new(),
        back_href,
        entries,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, headers)?))
}

async fn child_attendance(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let student_id = params
        .get("studentId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if req.actor.role != Role::Guardian
        || !allow_action(&req, Action::ViewChildAttendance, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let from = query.get("from").and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).unwrap_or_else(|| today - Duration::days(30));
    let to = query.get("to").and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).filter(|t| *t > from).unwrap_or_else(|| today + Duration::days(1));
    let back = school_path(&req.actor.school.slug, format_args!("/guardian/child/{student_id}"));
    render_family(&req, &auth, student_id, from, to, back, &headers).await
}

async fn my_attendance(
    auth: Auth,
    State(config): State<Config>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    // 033 FR-021: the phone bar's «الحضور» has no child in its address; a guardian starts at the first.
    if req.actor.role == Role::Guardian {
        let children = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
        let Some(child) = children.first() else {
            return Err(auth.problem(ProblemCode::Forbidden));
        };
        let root = home_path(&req.actor);
        return Ok(crate::web::see_other(&format!("{root}child/{}/attendance", child.student_id)));
    }
    if req.actor.role != Role::Student {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(student_id) = registers::student_id_for_person(&req.tx, req.actor.person_id)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let from = query.get("from").and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).unwrap_or_else(|| today - Duration::days(30));
    let to = query.get("to").and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).filter(|t| *t > from).unwrap_or_else(|| today + Duration::days(1));
    let back = home_path(&req.actor);
    render_family(&req, &auth, student_id, from, to, back, &headers).await
}
