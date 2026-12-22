//! The School page of a phone (033 US7, FR-022): people search, shortcuts, then the role's pages in
//! sections. The same content as the apps' School tab; the side navigation serves wider windows.
//! It reads no school data beyond what the shell reads.

use askama::Template;
use axum::extract::Extension;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use i18n::Translator;

use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::nav;
use crate::page::Shell;
use crate::web::students::common::chrome;
use crate::web::{no_store, render};
use crate::Config;

pub(super) fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/school", get(show))
}

/// One page of the list. `key` is the label as the filter compares it.
struct Row {
    label: String,
    key: String,
    href: String,
    icon: &'static str,
    badge: u32,
}

#[derive(Template)]
#[template(path = "school/hub.html")]
#[allow(dead_code)]
struct SchoolPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    favourites: Vec<Row>,
    sections: Vec<(String, Vec<Row>)>,
    no_actions: Vec<crate::ui::HeaderAction>,
}

async fn show(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    if !nav::HUB.contains(&actor.role) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let title = crate::page::translator_for_actor(&actor).t("nav-school");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let row = |e: &nav::Entry| {
        let label = tr.t(e.label);
        Row { key: arabic::normalise(&label), label, href: e.href.clone(), icon: e.icon, badge: e.badge }
    };
    let sections = shell.school_sections(&actor);
    let favourites = nav::favourite_ids(actor.role)
        .iter()
        .filter_map(|id| {
            if *id == "search" {
                let label = tr.t("search-label");
                return (!shell.search_href.is_empty())
                    .then(|| Row { key: String::new(), label, href: shell.search_href.clone(), icon: "search", badge: 0 });
            }
            sections.iter().flat_map(|(_, rows)| rows).find(|e| e.id == *id).map(&row)
        })
        .collect();
    let sections = sections.iter().map(|(title, rows)| (title.clone(), rows.iter().map(&row).collect())).collect();
    let page = SchoolPage { layout, tr, shell, favourites, sections, no_actions: Vec::new() };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
