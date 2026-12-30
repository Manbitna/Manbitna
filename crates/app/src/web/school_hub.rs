//! The office's «المدرسة» on a phone (051 FR-018): the school search, then what the bar has no room for. The
//! same list as the apps' School tab; wider windows have the menu. It reads no school data beyond the shell's.

use askama::Template;
use axum::Router;
use axum::extract::Extension;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use domain::Role;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, home_path};
use crate::places;
use crate::web::students::common::chrome;
use crate::web::{no_store, render};

pub(super) fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/school", get(show))
}

struct Row {
    id: &'static str,
    label: String,
    line: String,
    href: String,
    icon: &'static str,
}

#[derive(Template)]
#[template(path = "school/hub.html")]
#[allow(dead_code)]
struct SchoolPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    rows: Vec<Row>,
    counts_src: String,
    no_actions: Vec<crate::ui::HeaderAction>,
}

async fn show(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    // A teacher and a finance officer have everything in their bar.
    if matches!(actor.role, Role::Teacher | Role::FinanceOfficer) {
        return Ok(Redirect::to(&home_path(&actor.school.slug, actor.role)).into_response());
    }
    if !actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let title = crate::page::translator_for_actor(&actor).t("nav-school");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let rows = places::school(&crate::page::member(&actor), &actor.school.slug, places::Facts { paper: actor.paper_teachers, ..Default::default() })
        .into_iter()
        .map(|(e, line)| Row { id: e.id, label: tr.t(e.label), line: tr.t(line), href: e.href, icon: e.icon })
        .collect();
    let counts_src = format!("{}menu/counts", home_path(&actor.school.slug, actor.role));
    let page = SchoolPage { layout, tr, shell, rows, counts_src, no_actions: Vec::new() };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
