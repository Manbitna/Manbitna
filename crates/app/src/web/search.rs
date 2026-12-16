//! Global search (012 FR-016, research R10; T039): `GET /s/{slug}/{role}/search?q=` composes the
//! three searches that already exist, each only when the role holds its permission, so it never
//! returns anyone the viewer could not already find:
//!
//! - students (`ListStudents`, through `crate::students::directory`: a teacher's reach, a finance
//!   officer without guardians, numbers only with `contact_visibility`);
//! - guardians (`SearchGuardians`, through `crate::students::guardian_directory`; numbers likewise);
//! - staff (`ViewStaffDirectory`, by name only; the directory never reads a number).
//!
//! Each kind lists at most [`PER_KIND`] people and links to its full directory. An htmx request
//! (`HX-Request`) gets the results alone, to swap under the box.

use askama::Template;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, display_name, layout_for_actor, translator_for_actor};
use crate::school_host::school_path;
use crate::search::{Detail, Kind};
use crate::web::{no_store, render};

pub use crate::search::{MIN_CHARS, PER_KIND, offered};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/search", get(search))
}

/// IDs and phone numbers keep their own direction inside Arabic text (contracts/ui-screens.md rule 4).
fn ltr(text: &str) -> String {
    format!("\u{2066}{text}\u{2069}")
}

pub struct Hit {
    pub name: String,
    pub detail: String,
    pub href: String,
}

pub struct Group {
    pub kind: &'static str,
    pub title: String,
    pub hits: Vec<Hit>,
    pub all_label: String,
    pub all_href: String,
}

#[derive(Template)]
#[template(path = "search/page.html")]
struct SearchPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    q: String,
    groups: Vec<Group>,
    hint: String,
    tr_none: String,
    no_actions: Vec<crate::ui::HeaderAction>,
}

#[derive(Template)]
#[template(path = "search/_results.html")]
struct SearchResults {
    groups: Vec<Group>,
    hint: String,
    tr_none: String,
}

async fn search(
    auth: Auth,
    State(_config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<std::collections::HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let q = query
        .get("q")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    let tr = translator_for_actor(&actor);
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let enc = crate::forms::url_encode(&q);
    let groups: Vec<Group> = crate::search::run(&req, &q)
        .await
        .map_err(|e| auth.internal(e))?
        .into_iter()
        .map(|g| {
            let (title, all_href) = match g.kind {
                Kind::Students => (
                    tr.t("students-directory-title"),
                    format!("{root}/students?q={enc}"),
                ),
                Kind::Guardians => (
                    tr.t("search-guardians"),
                    format!("{root}/guardians?q={enc}"),
                ),
                Kind::Staff(d) => (
                    tr.t(crate::web::office::staff::directory_title(d)),
                    format!(
                        "{}?q={enc}",
                        crate::web::office::staff::directory_path(&actor, d)
                    ),
                ),
            };
            let hits = g
                .hits
                .iter()
                .map(|h| Hit {
                    name: display_name(h.name_ar.as_deref(), h.name_latin.as_deref()),
                    detail: match &h.detail {
                        Detail::SchoolNumber(n) => {
                            ltr(&arabic::digits::localise_digits(n, tr.digits))
                        }
                        Detail::Phone(n) => n
                            .as_ref()
                            .map(|n| ltr(&arabic::digits::localise_digits(n, tr.digits)))
                            .unwrap_or_default(),
                        Detail::Title(title, kind) => title
                            .clone()
                            .unwrap_or_else(|| tr.t(&format!("staff-kind-{kind}"))),
                    },
                    href: match g.kind {
                        Kind::Students => format!("{root}/students/{}", h.id),
                        Kind::Guardians => format!("{root}/guardians/{}", h.id),
                        Kind::Staff(_) => format!("{root}/office/staff/{}", h.id),
                    },
                })
                .collect();
            Group {
                kind: g.kind.as_str(),
                title,
                hits,
                all_label: tr.t("search-all"),
                all_href,
            }
        })
        .collect();
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let hint = if q.chars().count() < MIN_CHARS {
        tr.t("search-hint")
    } else if groups.iter().all(|g| g.hits.is_empty()) {
        tr.t("search-none")
    } else {
        String::new()
    };
    let tr_none = tr.t("search-none-kind");
    let response = if headers.get("hx-request").is_some() {
        render(
            StatusCode::OK,
            &SearchResults {
                groups,
                hint,
                tr_none,
            },
            &HeaderMap::new(),
        )?
    } else {
        let mut shell =
            Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path);
        shell.search_q = q.clone();
        render(
            StatusCode::OK,
            &SearchPage {
                layout: layout_for_actor(&actor, tr, tr.t("search-title")),
                tr,
                shell,
                q,
                groups,
                hint,
                tr_none,
                no_actions: Vec::new(),
            },
            &HeaderMap::new(),
        )?
    };
    Ok(no_store(response))
}
