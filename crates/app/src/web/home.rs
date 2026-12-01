//! Role homes (feature 001 T045, T046; FR-012, FR-013; web-routes.md "Role homes").
//!
//! `GET /s/{slug}/{role}/` shows the sections of the person's active role, each with its Arabic
//! empty state until features 002 to 007 fill it. The request starts with `app.begin_request`: a
//! person who does not hold that role in that school gets the 403 page and nothing of the home is
//! read (quickstart V3). The student and guardian homes are US3 and are built by `web::family`.

use askama::Template;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Role;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::homes::{SectionDef, areas, sections};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, translator_for_actor};
use crate::ui::HeaderAction;
use crate::web::students::directory::{Row, row_of};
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

/// A sensitive area the person's grants open (feature 001 T077): a link, and its empty state.
pub struct AreaView {
    pub id: &'static str,
    pub title: String,
    pub empty: String,
    pub href: String,
    pub open_label: String,
}

fn area_views(actor: &db::context::Actor, tr: Translator) -> Vec<AreaView> {
    areas(actor.role, &actor.permissions)
        .into_iter()
        .map(|a| AreaView {
            id: a.id,
            title: tr.t(a.title_key),
            empty: tr.t(a.empty_key),
            href: format!("/s/{}/{}/{}", actor.school.slug, actor.role.as_str(), a.path),
            open_label: tr.t("action-open"),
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
            areas: Vec<AreaView>,
            no_access: String,
            /// The enrolment queue of an office home (feature 002 T061): empty for any other role.
            queue: Vec<Row>,
            /// Where the queue's heading goes (the directory); empty when there is none.
            queue_href: String,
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
    // The family homes ask the relationship policy for their data (feature 001 T060).
    match request.actor.role {
        Role::Guardian => return crate::web::family::guardian_home(&auth, request).await,
        Role::Student => return crate::web::family::student_home(&auth, request).await,
        _ => {}
    }
    let actor = request.actor.clone();
    let memberships = db::context::my_memberships(&request.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    // The enrolment queue (feature 002 T061): applicants and students needing attention, at most 20.
    let queued = crate::students::enrolment_queue(&request).await.map_err(|e| auth.internal(e))?;
    request.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let queue: Vec<Row> = queued.iter().map(|h| row_of(h, tr, &actor, true)).collect();
    let queue_href = if queued.is_empty() { String::new() } else { format!("/s/{}/{}/students", actor.school.slug, actor.role.as_str()) };
    let headers = axum::http::HeaderMap::new();
    let shell = Shell::new(&actor, tr, &memberships).at(&auth.path);
    let layout = layout_for_actor(&actor, tr, tr.t("home-title"));
    let sections = section_views(&sections(actor.role, &actor.permissions), tr);
    let title = tr.t("home-title");
    let areas = area_views(&actor, tr);
    let no_access = tr.t("home-no-access");
    let mut actions = Vec::new();
    if crate::page::may(&actor, domain::Action::ListStudents) {
        actions.push(HeaderAction {
            icon: "users".into(),
            label: tr.t("students-directory-title"),
            href: format!("/s/{}/{}/students", actor.school.slug, actor.role.as_str()),
        });
    }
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
            &DirectorHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        Role::Administrator => render(
            StatusCode::OK,
            &AdministratorHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        Role::Teacher => render(
            StatusCode::OK,
            &TeacherHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        Role::FinanceOfficer => render(
            StatusCode::OK,
            &FinanceHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        // Answered above by `web::family`.
        Role::Student | Role::Guardian => Err(auth.problem(ProblemCode::Internal)),
    }?;
    Ok(no_store(response))
}
