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
use domain::{Action, Role};
use i18n::Translator;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::web::{no_store, render};

/// People listed per kind (research R10).
pub const PER_KIND: i64 = 5;
/// Shorter queries list nothing.
const MIN_CHARS: usize = 2;

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/search", get(search))
}

/// IDs and phone numbers keep their own direction inside Arabic text (contracts/ui-screens.md rule 4).
fn ltr(text: &str) -> String {
    format!("\u{2066}{text}\u{2069}")
}

/// Whether the role may search anything, so the rail shows the box (FR-014, FR-016).
pub fn offered(actor: &db::context::Actor) -> bool {
    (may(actor, Action::ListStudents) && actor.role != Role::Teacher)
        || may(actor, Action::SearchGuardians)
        || may(actor, Action::ViewStaffDirectory)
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
    let q = query.get("q").map(|s| s.trim().to_string()).unwrap_or_default();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    let tr = translator_for_actor(&actor);
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let enc = crate::forms::url_encode(&q);
    let mut groups = Vec::new();
    if q.chars().count() >= MIN_CHARS {
        if actor.role != Role::Teacher
            && let Some(page) = crate::students::directory(
                &req,
                &crate::students::DirectoryQuery { q: q.clone(), statuses: Vec::new(), attention: None, cursor: None, limit: Some(PER_KIND) },
            )
            .await
            .map_err(|e| auth.internal(e))?
        {
            groups.push(Group {
                kind: "students",
                title: tr.t("students-directory-title"),
                hits: page
                    .hits
                    .iter()
                    .take(PER_KIND as usize)
                    .map(|h| Hit {
                        name: display_name(h.name_ar.as_deref(), h.name_latin.as_deref()),
                        detail: ltr(&arabic::digits::localise_digits(&h.school_number, tr.digits)),
                        href: format!("{root}/students/{}", h.student_id),
                    })
                    .collect(),
                all_label: tr.t("search-all"),
                all_href: format!("{root}/students?q={enc}"),
            });
        }
        if let Some(page) = crate::students::guardian_directory(&req, &q, None, Some(PER_KIND)).await.map_err(|e| auth.internal(e))? {
            groups.push(Group {
                kind: "guardians",
                title: tr.t("search-guardians"),
                hits: page
                    .hits
                    .iter()
                    .take(PER_KIND as usize)
                    .map(|h| Hit {
                        name: display_name(h.name_ar.as_deref(), h.name_latin.as_deref()),
                        detail: h.number.as_ref().map(|n| ltr(&arabic::digits::localise_digits(&n.number_e164, tr.digits))).unwrap_or_default(),
                        href: format!("{root}/guardians/{}", h.guardian_id),
                    })
                    .collect(),
                all_label: tr.t("search-all"),
                all_href: format!("{root}/guardians?q={enc}"),
            });
        }
        if may(&actor, Action::ViewStaffDirectory) {
            for directory in db::staff::Directory::ALL {
                let today = actor.school.today;
                let rows = db::staff::directory::list(
                    &req.tx,
                    &db::staff::Query { q: Some(q.clone()), kind: None, active_on: None, directory: Some(directory), limit: PER_KIND, offset: 0 },
                    today,
                )
                .await
                .map_err(|e| auth.internal(e))?;
                groups.push(Group {
                    kind: directory.as_str(),
                    title: tr.t(crate::web::office::staff::directory_title(directory)),
                    hits: rows
                        .iter()
                        .map(|r| Hit {
                            name: display_name(r.name_ar.as_deref(), r.name_latin.as_deref()),
                            detail: r.title.clone().unwrap_or_else(|| tr.t(&format!("staff-kind-{}", r.kind))),
                            href: format!("{root}/office/staff/{}", r.id),
                        })
                        .collect(),
                    all_label: tr.t("search-all"),
                    all_href: format!("{}?q={enc}", crate::web::office::staff::directory_path(&actor, directory)),
            });
            }
        }
    }
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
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
        render(StatusCode::OK, &SearchResults { groups, hint, tr_none }, &HeaderMap::new())?
    } else {
        let mut shell = Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path);
        shell.search_q = q.clone();
        render(
            StatusCode::OK,
            &SearchPage { layout: layout_for_actor(&actor, tr, tr.t("search-title")), tr, shell, q, groups, hint, tr_none, no_actions: Vec::new() },
            &HeaderMap::new(),
        )?
    };
    Ok(no_store(response))
}
