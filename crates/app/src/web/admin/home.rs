//! `GET /s/{slug}/{role}/admin`: «إدارة المدرسة» (050 FR-008), the pages that are set up once and visited when
//! needed, in four groups. It reads no school data beyond what the shell reads; every row checks itself when it
//! opens.

use askama::Template;
use axum::Router;
use axum::extract::Extension;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, home_path, member};
use crate::places;
use crate::web::students::common::chrome;
use crate::web::{no_store, render};

pub(super) fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/admin", get(show))
}

struct Link {
    label: String,
    hint: String,
    href: String,
    icon: &'static str,
}

#[derive(Template)]
#[template(path = "admin/home.html")]
struct AdminHome {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<crate::ui::HeaderAction>,
    groups: Vec<(String, Vec<Link>)>,
}

async fn show(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    let rows: Vec<_> = places::rows(&member(&actor)).collect();
    if rows.is_empty() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let title = crate::page::translator_for_actor(&actor).t("nav-administration");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let root = home_path(&actor.school.slug, actor.role);
    let mut groups: Vec<(String, Vec<Link>)> = Vec::new();
    let mut last = "";
    for r in rows {
        if r.group != last {
            groups.push((tr.t(r.group), Vec::new()));
            last = r.group;
        }
        let hint = if r.hint.is_empty() { String::new() } else { tr.t(r.hint) };
        groups.last_mut().expect("pushed above").1.push(Link { label: tr.t(r.tab.label), hint, href: format!("{root}{}", r.tab.path), icon: r.icon });
    }
    let page = AdminHome { layout, tr, shell, title, no_actions: Vec::new(), groups };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
