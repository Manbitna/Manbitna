//! Role homes (feature 001 T045, T046; FR-012, FR-013; web-routes.md "Role homes").
//!
//! `GET /s/{slug}/{role}/` shows the sections of the person's active role, each with its Arabic
//! empty state until features 002 to 007 fill it. The request starts with `app.begin_request`: a
//! person who does not hold that role in that school gets the 403 page and nothing of the home is
//! read (quickstart V3). Student and guardian homes belong to US3 and answer 404 until then.

use askama::Template;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Role;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::homes::{SectionDef, sections};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, translator_for_actor};
use crate::ui::HeaderAction;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/", get(home))
        .route("/s/{slug}/{role}", get(with_slash))
}

async fn with_slash(axum::extract::Path((slug, role)): axum::extract::Path<(String, String)>) -> Response {
    see_other(&format!("/s/{slug}/{role}/"))
}

/// One section, ready to show.
pub struct Section {
    pub id: &'static str,
    pub title: String,
    pub empty: String,
    pub icon: &'static str,
}

fn icon_of(id: &str) -> &'static str {
    match id {
        "todays_groups" | "children" => "users",
        "uncovered_sessions" => "triangle-alert",
        "missing_registers" | "registers_due" => "clipboard-check",
        "notices" => "bell",
        "balances" | "open_pay_records" => "wallet",
        "enrolment_queue" => "user-plus",
        "timetable" => "calendar",
        "cover_desk" => "refresh-cw",
        "office_inbox" => "inbox",
        "next_session" => "clock",
        "due_instalments" => "banknote",
        "receipts" => "receipt",
        _ => "book-open",
    }
}

/// The sections of a home with their words.
pub fn section_views(defs: &[SectionDef], tr: Translator) -> Vec<Section> {
    defs.iter()
        .map(|d| Section {
            id: d.id,
            title: tr.t(d.title_key),
            empty: tr.t(d.empty_key),
            icon: icon_of(d.id),
        })
        .collect()
}

macro_rules! home_page {
    ($name:ident, $path:literal) => {
        #[derive(Template)]
        #[template(path = $path)]
        #[allow(dead_code)]
        struct $name {
            layout: Layout,
            tr: Translator,
            shell: Shell,
            title: String,
            actions: Vec<HeaderAction>,
            sections: Vec<Section>,
            no_access: String,
        }
    };
}
home_page!(DirectorHome, "homes/director.html");
home_page!(AdministratorHome, "homes/administrator.html");
home_page!(TeacherHome, "homes/teacher.html");
home_page!(FinanceHome, "homes/finance_officer.html");

async fn home(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let actor = request.actor.clone();
    let memberships = db::context::my_memberships(&request.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    request.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let headers = axum::http::HeaderMap::new();
    let shell = Shell::new(&actor, tr, &memberships);
    let layout = layout_for_actor(&actor, tr, tr.t("home-title"));
    let sections = section_views(&sections(actor.role, &actor.permissions), tr);
    let title = tr.t("home-title");
    let no_access = tr.t("home-no-access");
    let mut actions = Vec::new();
    if !shell.admin_href.is_empty() {
        actions.push(HeaderAction {
            icon: "settings".into(),
            label: shell.admin_label.clone(),
            href: shell.admin_href.clone(),
        });
    }
    if !shell.settings_href.is_empty() {
        actions.push(HeaderAction {
            icon: "school".into(),
            label: tr.t("settings-title"),
            href: shell.settings_href.clone(),
        });
    }
    let response = match actor.role {
        Role::Director => render(
            StatusCode::OK,
            &DirectorHome { layout, tr, shell, title, actions, sections, no_access },
            &headers,
        ),
        Role::Administrator => render(
            StatusCode::OK,
            &AdministratorHome { layout, tr, shell, title, actions, sections, no_access },
            &headers,
        ),
        Role::Teacher => render(
            StatusCode::OK,
            &TeacherHome { layout, tr, shell, title, actions, sections, no_access },
            &headers,
        ),
        Role::FinanceOfficer => render(
            StatusCode::OK,
            &FinanceHome { layout, tr, shell, title, actions, sections, no_access },
            &headers,
        ),
        // The student and guardian homes are US3 (T060).
        Role::Student | Role::Guardian => Err(auth.problem(ProblemCode::NotFound)),
    }?;
    Ok(no_store(response))
}
