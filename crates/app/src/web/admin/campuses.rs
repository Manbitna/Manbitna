//! Campuses, web (feature 001 T055; FR-002; web-routes.md "School administration").
//!
//! `GET …/admin/campuses` lists the school's campuses, active first; `POST …/admin/campuses` adds
//! one; `POST …/admin/campuses/{id}/archive` archives one. A campus is a place of the same school,
//! so it never opens a separate workspace and never sees another school's campuses. Director, or
//! administrator with `manage_roles` (`Action::ManageCampuses`); the database refuses anyone else
//! too (migration 0011). Adding and archiving are audited. The same rules run for the Android app
//! through `crate::api::admin::settings`.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::settings::{CampusError, add_campus, archive_campus, list_campuses};
use domain::Action;
use domain::settings::campus_name;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, may, translator_for_actor};
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab};
use crate::web::admin::settings::admin_tabs;
use crate::web::{no_store, render, see_other};
use axum::extract::State;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin/campuses";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/{{campus_id}}/archive"), post(archive))
}

pub struct CampusView {
    pub name: String,
    pub archived: bool,
    pub archive_action: String,
    pub dialog_id: String,
    pub confirm_title: String,
}

#[derive(Template)]
#[template(path = "admin/campuses.html")]
#[allow(dead_code)]
struct CampusesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    tabs_label: String,
    tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    close_label: String,
    campuses: Vec<CampusView>,
    empty_text: String,
    archived_label: String,
    archive_label: String,
    add_title: String,
    add_action: String,
    name_label: String,
    name_value: String,
    name_error: String,
    add_label: String,
}

#[derive(Default)]
struct View {
    notice: Option<&'static str>,
    name_value: String,
    name_error: String,
    archive_error: Option<&'static str>,
}

fn base(actor: &Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/admin/campuses", actor.role.as_str()),
    )
}

fn allow(auth: &Auth, actor: &Actor) -> Result<(), Problem> {
    if may(actor, Action::ManageCampuses) {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

async fn respond(
    req: &Request<'_>,
    auth: &Auth,
    view: View,
    status: StatusCode,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    let campuses = list_campuses(&req.tx).await.map_err(|e| auth.internal(e))?;
    let b = base(actor);
    let page = CampusesPage {
        layout: layout_for_actor(actor, tr, tr.t("campuses-title")),
        tr,
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("campuses-title"),
        no_actions: vec![HeaderAction {
            href: "#new-campus".into(),
            icon: "plus".into(),
            label: tr.t("campus-add"),
        }],
        tabs_label: tr.t("admin-title"),
        tabs: admin_tabs(actor, tr, "campuses"),
        notice: view.notice.map(|k| tr.t(k)),
        problem: view
            .archive_error
            .map(|key| tr.t(key))
            .or_else(|| (!view.name_error.is_empty()).then(|| tr.t("problem-validation-failed"))),
        close_label: tr.t("action-close"),
        empty_text: tr.t("campuses-empty"),
        campuses: campuses
            .iter()
            .map(|c| CampusView {
                name: c.name.clone(),
                archived: c.archived_at.is_some(),
                archive_action: format!("{b}/{}/archive", c.id),
                dialog_id: format!("archive-{}", c.id),
                confirm_title: tr.t_args(
                    "campus-archive-confirm",
                    &Args::new().str("name", c.name.clone()),
                ),
            })
            .collect(),
        archived_label: tr.t("campus-archived-badge"),
        archive_label: tr.t("action-archive"),
        add_title: tr.t("campus-add"),
        add_action: b,
        name_label: tr.t("campus-name-label"),
        name_value: view.name_value,
        name_error: view.name_error,
        add_label: tr.t("action-add"),
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let notice = match query.get("notice").map(String::as_str) {
        Some("campus-added") => Some("campus-added"),
        Some("campus-archived") => Some("campus-archived"),
        _ => None,
    };
    respond(
        &req,
        &auth,
        View {
            notice,
            ..View::default()
        },
        StatusCode::OK,
    )
    .await
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let tr = translator_for_actor(&req.actor);
    let typed = Form::parse(&body).text("name");
    let refuse = |key: &str| View {
        name_value: typed.clone(),
        name_error: tr.t(key),
        ..View::default()
    };
    let name = match campus_name(&typed) {
        Ok(name) => name,
        Err(key) => {
            return respond(&req, &auth, refuse(key), StatusCode::UNPROCESSABLE_ENTITY).await;
        }
    };
    match add_campus(&req, uuid_v7((config.now_ms)()), &name).await {
        Ok(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}?notice=campus-added", base(&actor))))
        }
        Err(CampusError::NameTaken) => {
            respond(
                &req,
                &auth,
                refuse("campus-name-taken"),
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await
        }
        Err(CampusError::NotFound) => Err(auth.problem(ProblemCode::NotFound)),
        Err(CampusError::InvalidReason(key)) => Err(auth.internal(key)),
        Err(CampusError::Db(e)) => Err(auth.internal(e)),
    }
}

async fn archive(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let id = params
        .get("campus_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    match archive_campus(&req, id, &Form::parse(&body).text("reason")).await {
        Ok(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!(
                "{}?notice=campus-archived",
                base(&actor)
            )))
        }
        Err(CampusError::NotFound | CampusError::NameTaken) => {
            Err(auth.problem(ProblemCode::NotFound))
        }
        Err(CampusError::InvalidReason(key)) => {
            respond(
                &req,
                &auth,
                View {
                    archive_error: Some(key),
                    ..View::default()
                },
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await
        }
        Err(CampusError::Db(e)) => Err(auth.internal(e)),
    }
}
