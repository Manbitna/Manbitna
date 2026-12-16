//! The teacher's own staff record, web (feature 003 US2, T044; web-routes.md "Teacher pages";
//! FR-004, FR-021): `GET /s/{slug}/teacher/me` shows the signed-in teacher's own stint, assignments,
//! weekly availability and, since it is their own, their phone number. A teacher never reads a
//! colleague's record or number, and never the directory: those are 403 pages of the office routes.
//!
//! The route carries `{role}` like every web route (the context of the request is the role in the
//! path); only `teacher` is served here, any other role is a 404.

use askama::Template;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Action;
use domain::Role;
use i18n::Translator;
use std::collections::HashMap;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::staff::{self, LoadError};
use crate::ui::{Detail as Fact, HeaderAction};
use crate::web::office::staff::{
    AssignmentView, ContactView, assignment_views, contact_view, facts, window_lines,
};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/me", get(me))
}

#[derive(Template)]
#[template(path = "schedule/teacher_me.html")]
#[allow(dead_code)]
struct MePage {
    photo: Option<String>,
    photo_name: String,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    facts: Vec<Fact>,
    assignments: Vec<AssignmentView>,
    window_lines: Vec<String>,
    contact: Option<ContactView>,
}

async fn me(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    // Only the teacher's own context has "my record"; the office reads the directory instead.
    if params.get("role").and_then(|r| Role::parse(r)) != Some(Role::Teacher) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let actor = &req.actor;
    let detail = staff::load_own(&req).await.map_err(|e| match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    })?;
    let tr_title = crate::page::translator_for_actor(actor).t("staff-me-title");
    let (tr, layout, shell) = chrome(&req, &auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let order = domain::calendar::week_order(&actor.school.weekend_days, &[1, 2, 3, 4, 5, 6, 7]);
    let page = MePage {
        photo: crate::profile_photos::photo_url(
            &req,
            crate::profile_photos::Subject::Staff(detail.row.id),
            detail.row.person_id,
        )
        .await
        .map_err(|e| auth.internal(e))?,
        photo_name: detail.row.name(),
        layout,
        tr,
        shell,
        title: tr.t("staff-me-title"),
        no_actions: Vec::new(),
        back_href: String::new(),
        facts: facts(tr, &fmt, &detail.row),
        assignments: assignment_views(tr, &fmt, &detail),
        window_lines: window_lines(tr, &fmt, &detail.availability, &order),
        contact: contact_view(&detail, actor),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
