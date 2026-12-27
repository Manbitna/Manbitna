//! Operator accesses as the school sees them (feature 053; FR-003, FR-004; web-routes.md "School
//! administration").
//!
//! - `GET …/admin/support`: who from Manbitna had the school open (operator, reason, level, from,
//!   until), with a button that ends an open access. Director, or administrator with `manage_roles`.
//! - `POST …/admin/support/{id}/end`: ends it at once; the operator's next request is refused.
//!
//! Only operators open an access: the school grants nothing.

use std::collections::HashMap;

use arabic::digits::localise_digits;
use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDateTime;
use db::context::{Actor, Request};
use db::operator_access::{self, Level};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, may, translator_for_actor};
use crate::data_view::{Action as RowAction, DataView, DvColumn, ListDef, ListState, Row, RowActions};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::listing;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin/support";
    Router::new()
        .route(base, get(list))
        .route(&format!("{base}/{{access_id}}/end"), post(end))
        .route(&format!("{base}/print"), post(print))
}

const DEF: ListDef<'static> = ListDef { views: &[], filters: &[], sorts: &["default", "name", "date"], aliases: &[] };

#[derive(Template)]
#[template(path = "admin/support.html")]
struct SupportPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    notice: Option<String>,
    close_label: String,
    intro: String,
    /// `(dialog id, post address)` of each open access.
    open: Vec<(String, String)>,
    list: DataView,
    audit_href: String,
    audit_label: String,
    page_href: String,
}

fn support_path(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/admin/support", actor.role.as_str()))
}

fn local_text(at: NaiveDateTime, tr: Translator) -> String {
    localise_digits(&at.format("%Y-%m-%d %H:%M").to_string(), tr.digits)
}

/// The accesses as one data view (046): those of the state or of the selection, and the open ones'
/// end dialogs.
async fn support_list(req: &Request<'_>, auth: &Auth, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, Vec<(String, String)>), Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let mut rows = operator_access::of_school(&req.tx).await.map_err(|e| auth.internal(e))?;
    rows.retain(|a| listing::chosen(ids, a.id));
    match state.sort.as_str() {
        "name" => rows.sort_by_key(|a| arabic::normalise(&a.reason)),
        "date" => rows.sort_by_key(|a| a.opened_at),
        _ => {}
    }
    if state.desc {
        rows.reverse();
    }
    let path = support_path(actor);
    let mut list = listing::empty_list(tr, "support-grants", tr.t("support-title"), path.clone(), state, tr.t("support-empty"));
    let mut status = listing::column(tr, "status", "ui-col-status", 14);
    status.trail = true;
    list.columns = vec![
        listing::sortable(listing::column(tr, "name", "support-purpose-label", 26), state, &path),
        DvColumn { optional: true, ..listing::column(tr, "operator", "support-operator-label", 20) },
        DvColumn { optional: true, ..listing::column(tr, "level", "email-operator-level", 14) },
        DvColumn { optional: true, ..listing::column(tr, "as", "support-col-impersonated", 20) },
        listing::sortable(listing::column(tr, "date", "support-col-from", 16), state, &path),
        listing::column(tr, "until", "support-col-until", 16),
        status,
    ];
    let mut open = Vec::new();
    for a in &rows {
        let from = local_text(a.opened_at, tr);
        let to = a.ended_at.map(|t| local_text(t, tr)).unwrap_or_default();
        let level = tr.t(match a.level {
            Level::Read => "support-level-read",
            Level::Act => "support-level-act",
        });
        let (chip, key) = if a.ended_at.is_none() { ("late", "support-status-active") } else { ("neutral", "support-status-ended") };
        let mut items = Vec::new();
        if a.ended_at.is_none() && may(actor, Action::ManageSupportGrants) {
            let dialog = format!("end-access-{}", a.id);
            items.push(RowAction { danger: true, ..RowAction::link("circle-minus", tr.t("support-end"), format!("#{dialog}")) });
            open.push((dialog, format!("{path}/{}/end", a.id)));
        }
        list.rows.push(Row {
            id: a.id.to_string(),
            name: a.reason.clone(),
            second: format!("{} · {from}", a.operator_email),
            cells: vec![
                Cell::plain(a.reason.clone()),
                Cell::ltr_text(a.operator_email.clone()),
                Cell::plain(level),
                Cell::plain(a.impersonated.clone().unwrap_or_default()),
                Cell::ltr_text(from),
                Cell::ltr_text(to),
                Cell::chip(chip, tr.t(key)),
            ],
            actions: RowActions { button: None, items },
            testid: "support-access".into(),
            data_state: chip.into(),
            ..Row::default()
        });
    }
    list.total = list.rows.len() as i64;
    list.counted(&fmt);
    Ok((list, open))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    document(req, &auth, &services, &Form::parse(&body)).await
}

/// The accesses on paper; the API's print calls it too.
pub(crate) async fn document(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, _) = support_list(&req, auth, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "support_grants", "support-title", Vec::new(), ids.is_some());
    listing::print(req, auth, services, form, table).await
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = &req.actor;
    if !may(actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(actor);
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (list, open) = support_list(&req, &auth, &state, None).await?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&actor.school, tr));
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let page = SupportPage {
        layout: layout_for_actor(actor, tr, tr.t("support-title")),
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("support-title"),
        no_actions: Vec::new(),
        notice: query.get("notice").filter(|n| *n == "ended").map(|_| tr.t("support-access-ended")),
        close_label: tr.t("action-close"),
        intro: tr.t("support-intro"),
        open,
        list,
        audit_href: school_path(&actor.school.slug, format_args!("/{}/admin/audit?action=support.request", actor.role.as_str())),
        audit_label: tr.t("support-audit-link"),
        page_href: support_path(actor),
        tr,
    };
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

async fn end(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(params): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = params
        .get("access_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    // Only an access of this school: the list is the school's own.
    if !operator_access::of_school(&req.tx).await.map_err(|e| auth.internal(e))?.iter().any(|a| a.id == id) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    operator_access::end(&req.tx, id, None).await.map_err(|e| auth.internal(e))?;
    let actor = req.actor.clone();
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::operator_notices::send_soon(db, &services, actor.school_id, (config.now_ms)()).await;
    Ok(see_other(&format!("{}?notice=ended", support_path(&actor))))
}
