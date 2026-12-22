//! Spotlight on the web (042; it replaces the 012 global search page). `GET /s/{slug}/{role}/search`
//! is a page that works without JavaScript; with the `x-fragment` header it answers the results alone,
//! which `static/js/spotlight.js` shows in the palette. Matching, ranking and access are
//! [`crate::spotlight`]'s.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Action;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::forms::url_encode;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, may, translator_for_actor};
use crate::school_host::school_path;
use crate::spotlight::{Params, Row};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/search", get(search))
}

pub struct Item {
    pub row: Row,
    /// Heading drawn above the row, empty for none.
    pub heading: String,
    pub href: String,
    /// The record's tasks, empty when there are none to browse.
    pub browse: String,
}

pub struct Link {
    pub label: String,
    pub href: String,
}

pub struct Results {
    pub items: Vec<Item>,
    /// «عرض الكل», empty when nothing is collapsed.
    pub all_href: String,
    pub count_label: String,
    pub empty: bool,
    pub suggestion: Option<Link>,
    /// The full directories with the same query.
    pub directories: Vec<Link>,
    /// Where «رجوع» goes, empty on the first step.
    pub back_href: String,
}

#[derive(Template)]
#[template(path = "search/page.html")]
struct SearchPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    q: String,
    r: Results,
    no_actions: Vec<crate::ui::HeaderAction>,
}

#[derive(Template)]
#[template(path = "search/_results.html")]
struct SearchResults {
    tr: Translator,
    r: Results,
}

async fn search(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let params = Params::read(&query);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    let tr = translator_for_actor(&actor);
    let answer = crate::spotlight::run(&req, &params, crate::web::attendance_ui::now_utc(&config)).await.map_err(|e| auth.internal(e))?;

    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let base = format!("{root}/search");
    let q = params.q.clone();
    let collapsed = !params.all && params.task.is_none() && params.record.is_none() && answer.total > answer.rows.len();
    let count = answer.rows.len();
    let items = answer
        .rows
        .into_iter()
        .enumerate()
        .map(|(n, row)| {
            let heading = match n {
                0 if row.best => tr.t("spotlight-best"),
                0 if q.is_empty() && params.task.is_none() && params.record.is_none() => tr.t("spotlight-suggested"),
                1 if !q.is_empty() && params.task.is_none() && params.record.is_none() => tr.t("spotlight-more"),
                _ => String::new(),
            };
            let href = match (&row.target, row.task) {
                (Some(t), _) => t.web_path.clone(),
                (None, Some(task)) => format!("{base}?task={task}"),
                (None, None) => base.clone(),
            };
            let browse = row.record.as_ref().map(|r| format!("{base}?record={r}")).unwrap_or_default();
            Item { row, heading, href, browse }
        })
        .collect();
    let directories = if q.is_empty() {
        Vec::new()
    } else {
        [
            (may(&actor, Action::ListStudents) && actor.role != domain::Role::Teacher, "students-directory-title", "students"),
            (may(&actor, Action::SearchGuardians), "search-guardians", "guardians"),
            (may(&actor, Action::ViewStaffDirectory), "teachers-directory-title", "office/staff"),
        ]
        .into_iter()
        .filter(|(allowed, _, _)| *allowed)
        .map(|(_, label, path)| Link { label: tr.t(label), href: format!("{root}/{path}?q={}", url_encode(&q)) })
        .collect()
    };
    let r = Results {
        items,
        all_href: if collapsed { format!("{base}?all=true&q={}", url_encode(&q)) } else { String::new() },
        count_label: format!("{} {}", tr.t("spotlight-count"), arabic::digits::localise_digits(&count.to_string(), tr.digits)),
        empty: count == 0,
        suggestion: answer.suggestion.map(|s| Link { href: format!("{base}?q={}", url_encode(&s)), label: s }),
        directories,
        back_href: if params.task.is_some() || params.record.is_some() { base.clone() } else { String::new() },
    };

    let response = if headers.contains_key("x-fragment") {
        req.commit().await.map_err(|e| auth.internal(e))?;
        render(StatusCode::OK, &SearchResults { tr, r }, &HeaderMap::new())?
    } else {
        let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        let shell = Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path);
        render(
            StatusCode::OK,
            &SearchPage { layout: layout_for_actor(&actor, tr, tr.t("spotlight-title")), tr, shell, q, r, no_actions: Vec::new() },
            &HeaderMap::new(),
        )?
    };
    Ok(no_store(response))
}
