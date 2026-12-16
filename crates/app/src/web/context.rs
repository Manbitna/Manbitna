//! The context chooser (feature 001 T066; US4, FR-013, FR-014; web-routes.md "Signed-in, any
//! context"; components #16 and #17).
//!
//! `GET /choose` lists the account's usable memberships as "school · role · person", limited to
//! the requested school when opened on a school host.
//! Choosing one is following its link: the context is the URL (`/s/{slug}/{role}/`), and each
//! request re-checks the membership at `app.begin_request`, so nothing of the context a person left
//! stays behind. The same list is the header's switcher (`crate::page::Shell`), which opens in one
//! tap and switches in a second (SC-004).
//!
//! A person with exactly one usable membership is sent straight to its home, which is also where a
//! person whose role was ended lands when one role remains (US5 scenario 1). A person with none sees
//! the Arabic "no active role" message and can sign out.

use askama::Template;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::my_memberships;
use domain::Role;
use i18n::Translator;

use crate::Config;
use crate::account::{Session, layout_for_account, translator_for_account};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{display_name, home_path};
use crate::ui::Membership;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new().route("/choose", get(choose))
}

#[derive(Template)]
#[template(path = "context/choose.html")]
#[allow(dead_code)]
struct ChoosePage {
    layout: Layout,
    tr: Translator,
    title: String,
    intro: String,
    empty: String,
    memberships: Vec<Membership>,
    account_label: String,
    account_href: String,
    signout_label: String,
    signout_href: String,
    endorsement: String,
}

async fn choose(session: Session, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let hash = session.token.hash();
    let Some(account) = db::account::my_account(&*conn, &hash)
        .await
        .map_err(|e| session.internal(e))?
    else {
        return Err(session.problem(ProblemCode::Unauthenticated));
    };
    let mut memberships = my_memberships(&*conn, &hash)
        .await
        .map_err(|e| session.internal(e))?;
    drop(conn);
    if let Some(host) = &session.school_host {
        memberships.retain(|m| host.includes(m));
        if memberships.is_empty() {
            return Err(session.problem(ProblemCode::Forbidden));
        }
    }

    let tr = translator_for_account(account.preferred_language.as_deref(), session.translator);
    let usable: Vec<_> = memberships
        .iter()
        .filter_map(|m| {
            let role = m.role.as_deref().and_then(Role::parse)?;
            let slug = m.school_slug.as_deref()?;
            Some(Membership {
                school: m.school_name_ar.clone().unwrap_or_default(),
                role: tr.t(role.message_key()),
                person: display_name(m.person_name_ar.as_deref(), m.person_name_latin.as_deref()),
                href: home_path(slug, role),
                current: false,
            })
        })
        .collect();
    // A platform operator has no school: the console is their home (feature 001 T080).
    if usable.is_empty() && crate::web::ops::is_operator(&db, &hash).await {
        return Ok(no_store(see_other("/ops/")));
    }
    if let [only] = usable.as_slice() {
        return Ok(no_store(see_other(&only.href)));
    }
    let page = ChoosePage {
        layout: layout_for_account(&account.appearance, tr, tr.t("choose-title")),
        title: tr.t("choose-title"),
        intro: tr.t("choose-intro"),
        empty: tr.t("choose-empty"),
        memberships: usable,
        account_label: tr.t("nav-account"),
        account_href: "/account".to_string(),
        signout_label: tr.t("action-sign-out"),
        signout_href: "/account/sign-out".to_string(),
        endorsement: tr.t("provider-endorsement"),
        tr,
    };
    Ok(no_store(render(
        StatusCode::OK,
        &page,
        &axum::http::HeaderMap::new(),
    )?))
}
