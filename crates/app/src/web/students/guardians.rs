//! The guardian search page, web (feature 002 T059; US2, FR-009; web-routes.md "Guardians").
//!
//! `GET /s/{slug}/{role}/guardians?q=&cursor=` for the director and the administrator: guardians by
//! name and, with `contact_visibility`, by the last digits of their number. Each row shows the
//! number of children and, with the same grant, the number (in a left-to-right isolate, through
//! `app.reveal_contact_number`); without the grant the markup holds no number at all. A teacher, a
//! finance officer, a guardian or a student gets the 403 page.

use std::collections::HashMap;

use askama::Template;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::search::{Cursor, GuardianHit};
use i18n::{Args, Translator};
use uuid::Uuid;

use super::common::{chrome, home_path};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::students::{GuardianPage, guardian_directory};
use crate::ui::HeaderAction;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/guardians", get(index))
}

/// One guardian row.
pub struct GuardianRow {
    pub id: Uuid,
    pub name: String,
    /// "طالبان", "طالب واحد": the number of current links.
    pub children: String,
    pub verified: bool,
    pub verified_label: String,
    /// The number in national form and the school's digit style; empty without `contact_visibility`.
    pub number: String,
    pub number_verified_label: String,
}

#[derive(Template)]
#[template(path = "students/guardians_index.html")]
#[allow(dead_code)]
struct IndexPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    q: String,
    search_label: String,
    rows: Vec<GuardianRow>,
    next_href: Option<String>,
    empty_text: String,
    empty_detail: String,
}

#[derive(Template)]
#[template(path = "students/_guardian_rows.html")]
struct RowsFragment {
    tr: Translator,
    rows: Vec<GuardianRow>,
    next_href: Option<String>,
    empty_text: String,
    empty_detail: String,
}

fn row_of(hit: &GuardianHit, tr: Translator, region: &str, contact: bool) -> GuardianRow {
    let (number, number_verified_label) = match (&hit.number, contact) {
        (Some(n), true) => (
            arabic::digits::localise_digits(&domain::phone::display(&n.number_e164, region), tr.digits),
            tr.t(if n.verified_at.is_some() { "verified-chip-verified" } else { "verified-chip-unverified" }),
        ),
        _ => (String::new(), String::new()),
    };
    GuardianRow {
        id: hit.guardian_id,
        name: display_name(hit.name_ar.as_deref(), hit.name_latin.as_deref()),
        children: tr.t_args("guardians-children-count", &Args::new().num("count", hit.children)),
        verified: hit.identity_verified,
        verified_label: tr.t(if hit.identity_verified { "guardians-identity-verified" } else { "guardians-identity-unverified" }),
        number,
        number_verified_label,
    }
}

async fn index(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let q = query.get("q").map(|q| q.trim().to_string()).unwrap_or_default();
    let cursor = query.get("cursor").and_then(|c| Cursor::decode(c));
    let Some(GuardianPage { hits, next, contact }) = guardian_directory(&req, &q, cursor.as_ref(), None).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let actor = req.actor.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &crate::page::translator_for_actor(&actor).t("guardians-directory-title")).await?;
    let region = actor.school.phone_region.clone();
    let rows: Vec<GuardianRow> = hits.iter().map(|h| row_of(h, tr, &region, contact)).collect();
    let action = format!("/s/{}/{}/guardians", actor.school.slug, actor.role.as_str());
    let next_href = next.map(|n| format!("{action}?q={}&cursor={}", crate::forms::url_encode(&q), n.encode()));
    let (empty_text, empty_detail) = if q.is_empty() {
        (tr.t("guardians-directory-empty"), String::new())
    } else {
        (tr.t_args("students-empty-query", &Args::new().str("q", q.clone())), tr.t("students-empty-hint"))
    };
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        let fragment = RowsFragment { tr, rows, next_href, empty_text, empty_detail };
        return Ok(no_store(render(StatusCode::OK, &fragment, &headers)?));
    }
    let page = IndexPage {
        layout,
        tr,
        shell,
        title: tr.t("guardians-directory-title"),
        actions: Vec::new(),
        back_href: home_path(&actor),
        action,
        q,
        search_label: tr.t(if contact { "guardians-directory-search-label-contact" } else { "guardians-directory-search-label" }),
        rows,
        next_href,
        empty_text,
        empty_detail,
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}
