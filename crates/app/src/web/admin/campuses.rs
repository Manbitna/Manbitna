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

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, may, translator_for_actor};
use crate::data_view::{Action as RowAction, DataView, ListDef, ListState, Row, RowActions};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction, Tab};
use crate::web::listing;
use crate::web::admin::settings::admin_tabs;
use crate::web::{no_store, render, see_other};
use axum::extract::State;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin/campuses";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/{{campus_id}}/archive"), post(archive))
        .route(&format!("{base}/print"), post(print))
}

const DEF: ListDef<'static> = ListDef { views: &[], filters: &[], sorts: &["default", "name"], aliases: &[] };

pub struct CampusView {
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
    list: DataView,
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
    school_path(&actor.school.slug, format_args!("/{}/admin/campuses", actor.role.as_str()))
}

fn allow(auth: &Auth, actor: &Actor) -> Result<(), Problem> {
    if may(actor, Action::ManageCampuses) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// The campuses as one data view (046): every one of the state, or of the selection, with the
/// archive dialogs of those still in use.
async fn campus_list(req: &Request<'_>, auth: &Auth, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, Vec<CampusView>), Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let b = base(actor);
    let mut campuses = list_campuses(&req.tx).await.map_err(|e| auth.internal(e))?;
    campuses.retain(|c| listing::chosen(ids, c.id));
    if state.sort == "name" {
        campuses.sort_by_key(|c| arabic::normalise(&c.name));
        if state.desc {
            campuses.reverse();
        }
    }
    let mut list = listing::empty_list(tr, "campuses", tr.t("campuses-title"), b.clone(), state, tr.t("campuses-empty"));
    let mut status = listing::column(tr, "status", "ui-col-status", 20);
    status.trail = true;
    list.columns = vec![listing::sortable(listing::column(tr, "name", "campus-name-label", 40), state, &b), status];
    let mut dialogs = Vec::new();
    for c in campuses {
        let archived = c.archived_at.is_some();
        let dialog_id = format!("archive-{}", c.id);
        let mut items = Vec::new();
        if !archived {
            items.push(RowAction { danger: true, ..RowAction::link("circle-minus", tr.t("action-archive"), format!("#{dialog_id}")) });
            dialogs.push(CampusView {
                archive_action: format!("{b}/{}/archive", c.id),
                dialog_id,
                confirm_title: tr.t_args("campus-archive-confirm", &Args::new().str("name", c.name.clone())),
            });
        }
        let chip = if archived { Cell::chip("neutral", tr.t("campus-archived-badge")) } else { Cell::chip("present", tr.t("calendar-room-in-use")) };
        list.rows.push(Row {
            id: c.id.to_string(),
            name: c.name.clone(),
            cells: vec![Cell::plain(c.name), chip],
            actions: RowActions { button: None, items },
            testid: "campus".into(),
            data_state: if archived { "archived" } else { "active" }.into(),
            ..Row::default()
        });
    }
    list.total = list.rows.len() as i64;
    list.counted(&SchoolFormat::new(&actor.school, tr));
    Ok((list, dialogs))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    document(req, &auth, &services, &Form::parse(&body)).await
}

/// The campuses on paper; the API's print calls it too.
pub(crate) async fn document(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    allow(auth, &req.actor)?;
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, _) = campus_list(&req, auth, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "campuses", "campuses-title", Vec::new(), ids.is_some());
    listing::print(req, auth, services, table).await
}

async fn respond(req: &Request<'_>, auth: &Auth, view: View, state: &ListState, status: StatusCode) -> Result<Response, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    let (list, campuses) = campus_list(req, auth, state, None).await?;
    let b = base(actor);
    let page = CampusesPage {
        layout: layout_for_actor(actor, tr, tr.t("campuses-title")),
        tr,
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("campuses-title"),
        no_actions: vec![HeaderAction { href: "#new-campus".into(), icon: "plus".into(), label: tr.t("campus-add") }],
        tabs_label: tr.t("admin-title"),
        tabs: admin_tabs(actor, tr, "campuses"),
        notice: view.notice.map(|k| tr.t(k)),
        problem: view.archive_error.map(|key| tr.t(key)).or_else(|| (!view.name_error.is_empty()).then(|| tr.t("problem-validation-failed"))),
        close_label: tr.t("action-close"),
        campuses,
        list: listing::paged(list, state, &SchoolFormat::new(&actor.school, tr)),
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
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    respond(&req, &auth, View { notice, ..View::default() }, &state, StatusCode::OK).await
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
    let refuse = |key: &str| View { name_value: typed.clone(), name_error: tr.t(key), ..View::default() };
    let name = match campus_name(&typed) {
        Ok(name) => name,
        Err(key) => return respond(&req, &auth, refuse(key), &ListState::parse(DEF, []), StatusCode::UNPROCESSABLE_ENTITY).await,
    };
    match add_campus(&req, uuid_v7((config.now_ms)()), &name).await {
        Ok(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}?notice=campus-added", base(&actor))))
        }
        Err(CampusError::NameTaken) => {
            respond(&req, &auth, refuse("campus-name-taken"), &ListState::parse(DEF, []), StatusCode::UNPROCESSABLE_ENTITY).await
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
            Ok(see_other(&format!("{}?notice=campus-archived", base(&actor))))
        }
        Err(CampusError::NotFound | CampusError::NameTaken) => Err(auth.problem(ProblemCode::NotFound)),
        Err(CampusError::InvalidReason(key)) => respond(&req, &auth, View { archive_error: Some(key), ..View::default() }, &ListState::parse(DEF, []), StatusCode::UNPROCESSABLE_ENTITY).await,
        Err(CampusError::Db(e)) => Err(auth.internal(e)),
    }
}
