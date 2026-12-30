use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use domain::Role;
use domain::directory_views::opened;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::data_view::{DataView, DvColumn, ListDef, ListState, Row};
use crate::forms::Form;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::Cell;
use crate::web::listing;
use crate::inbox::{delivery, problem};
use crate::jobs::EventsQueue;
use crate::web::{no_store, render, students::common::chrome};
use crate::{
    Config,
    auth::Auth,
    http::{Db, Problem},
    layout::Layout,
    page::Shell,
    ui::HeaderAction,
};

use super::{ALL, BASE, base, command, path_id, revision};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{BASE}/notices/{{id}}/recipients"), get(status))
        .route(&format!("{BASE}/notices/{{id}}/recipients/print"), post(print_web))
        .route(&format!("{BASE}/notices/{{id}}/reminders"), post(remind))
}

#[derive(Template)]
#[template(path = "inbox/status.html")]
struct StatusPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    title: String,
    back: String,
    list: DataView,
    reminder: Option<(Uuid, i32)>,
    remind_label: String,
    /// How many the reminder just reached.
    reminded: Option<String>,
}

/// By the recipient's name or a pupil's.
pub(crate) fn finds(p: &db::inbox::RecipientStatus, q: &str) -> bool {
    let needle = arabic::normalise(q.trim());
    std::iter::once(&p.label).chain(&p.pupils).any(|name| arabic::normalise(name).contains(&needle))
}

const RECIPIENTS: ListDef<'static> = ListDef { views: &["unopened", "opened", "all"], filters: &[], aliases: &[] };

/// Who a notice reached, as one data view, with every row of the view or of the selection.
async fn recipient_list(req: &Request<'_>, auth: &Auth, notice: Uuid, state: &ListState, ids: Option<&[Uuid]>) -> Result<DataView, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut people = db::inbox::recipient_status(req, notice, None, ALL).await.map_err(|e| problem(auth, e))?;
    let read = people.iter().filter(|p| opened(&p.state)).count();
    let counts = [("unopened", "inbox-not-opened", people.len() - read), ("opened", "inbox-opened", read), ("all", "dv-all", people.len())]
        .map(|(key, label, count)| (key, tr.t(label), count));
    let path = format!("{}/notices/{notice}/recipients", base(&req.actor));
    let mut list = listing::empty_list(tr, "recipients", tr.t("inbox-recipient-status"), path.clone(), state, tr.t("inbox-no-recipients"));
    list.views = listing::views(state, &path, &fmt, &counts);
    people.retain(|p| (state.view == "all" || opened(&p.state) == (state.view == "opened")) && listing::chosen(ids, p.id) && finds(p, &state.q));
    list.search = Some((tr.t("inbox-search-recipients"), state.q.clone()));
    list.columns = vec![
        listing::column(tr, "person", "records-person", 30),
        listing::column(tr, "pupils", "inbox-col-pupil", 32),
        DvColumn { trail: true, ..listing::column(tr, "status", "ui-col-status", 18) },
        DvColumn { optional: true, ..listing::column(tr, "relationship", "records-relationship", 18) },
    ];
    list.rows = people
        .iter()
        .map(|p| {
            let status = tr.t(match p.state.as_str() {
                "acknowledged" => "inbox-acknowledged",
                "opened" => "inbox-opened",
                _ => "inbox-not-opened",
            });
            let role = Role::parse(&p.role).map_or_else(String::new, |role| tr.t(role.message_key()));
            Row {
                id: p.id.to_string(),
                name: p.label.clone(),
                second: if p.pupils.is_empty() { role.clone() } else { format!("{role} · {}", p.pupils.join("، ")) },
                cells: vec![Cell::plain(p.label.clone()), Cell::plain(p.pupils.join("، ")), Cell::chip("neutral", status), Cell::plain(role)],
                testid: format!("recipient-{}", p.id),
                data_state: p.state.clone(),
                ..Row::default()
            }
        })
        .collect();
    Ok(list)
}

async fn status(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let notice = path_id(&p, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let state = ListState::parse(RECIPIENTS, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = recipient_list(&req, &auth, notice, &state, None).await?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let current = db::inbox::get_notice(&req, notice)
        .await
        .map_err(|e| problem(&auth, e))?;
    let asks = current.as_ref().is_some_and(|n| n.flags.request_acknowledgement);
    let reminder = current
        .filter(|n| !n.archived)
        .map(|n| (crate::http::uuid_v7((cfg.now_ms)()), n.reference.sequence));
    let title = crate::page::translator_for_actor(&req.actor).t("inbox-recipient-status");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let page = StatusPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        title,
        back: format!("{}/notices/{notice}", base(&req.actor)),
        list,
        reminder,
        remind_label: tr.t(if asks { "inbox-remind" } else { "inbox-remind-unopened" }),
        reminded: q.get("reminded").and_then(|v| v.parse::<i64>().ok()).map(|n| tr.t_args("inbox-reminder-sent", &Args::new().num("count", n))),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn print_web(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path(p): Path<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let notice = path_id(&p, &auth)?;
    print_recipients(auth, &db, &services, notice, &Form::parse(&body)).await
}

/// The document of a notice's recipients, for the web form and the API.
pub(crate) async fn print_recipients(auth: Auth, db: &Db, services: &Services, notice: Uuid, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let state = ListState::parse(RECIPIENTS, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let list = recipient_list(&req, &auth, notice, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "notice_recipients", "inbox-recipient-status", Vec::new(), ids.is_some());
    listing::print(req, &auth, services, form, table).await
}

async fn remind(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let notice = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let reminder = db::inbox::remind(
        &req,
        notice,
        revision(&form, &auth)?,
        command(&form, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let path = format!("{}/notices/{notice}/recipients?reminded={}", base(&req.actor), reminder.target_count);
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    delivery::announce(queue.as_ref().map(|q| &q.0), school, reminder.intent_id).await;
    Ok(no_store(crate::web::see_other(&path)))
}
