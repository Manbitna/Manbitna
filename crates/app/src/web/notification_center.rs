use askama::Template;
use axum::{Extension, Router, body::Bytes, extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}, routing::{get, post}};
use db::notification_center as center;
use i18n::Translator;
use uuid::Uuid;

use crate::{Config, auth::Auth, data_view::{DataView, ListDef, ListState, Row}, forms::Form, http::{Db, Problem, ProblemCode, uuid_v7}, layout::Layout, page::Shell, notification_center as view, render::SchoolFormat, services::Services, ui::{Cell, HeaderAction}};
use super::{listing, no_store, render, see_other, students::common::chrome};

const BASE: &str = "/s/{slug}/{role}/notifications";
const LIST: ListDef<'static> = ListDef {
    views: &["all", "unread", "needs_follow_up"],
    filters: &[],
    sorts: &[],
    aliases: &[("filter", "unread", "view", "unread"), ("filter", "needs_follow_up", "view", "needs_follow_up")],
};

pub fn routes() -> Router<Config> {
    Router::new()
        .route(BASE, get(show))
        .route(&format!("{BASE}/print"), post(print))
        .route(&format!("{BASE}/read-all"), post(read_all))
        .route(&format!("{BASE}/{{alertId}}/open"), get(open))
}

#[derive(Template)]
#[template(path = "notifications/index.html")]
struct Page {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    base: String,
    home: String,
    title: String,
    actions: Vec<HeaderAction>,
    list: DataView,
    command: Uuid,
}

fn office(auth: &Auth, request: &db::context::Request<'_>) -> Result<(), Problem> {
    if request.actor.role.is_office() {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

/// The alerts of the state's view, with the counts of the three views.
async fn listing_of(req: &db::context::Request<'_>, tr: Translator, state: &ListState) -> db::Result<DataView> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = view::base(&req.actor);
    let entries = center::entries(req, center::Filter::All, None, super::directory_print::MAX_ROWS as i64 + 1).await?;
    let in_view = |entry: &center::Entry, key: &str| match key {
        "unread" => entry.unread,
        "needs_follow_up" => entry.pending,
        _ => true,
    };
    let mut list = listing::empty_list(tr, "notifications", tr.t("notification-center-title"), base.clone(), state, tr.t("notification-center-empty"));
    let views = view::FILTERS.map(|f| (f.code(), tr.t(view::label(f)), entries.iter().filter(|e| in_view(e, f.code())).count()));
    list.views = listing::views(state, &base, &fmt, &views);
    list.columns = vec![listing::column(tr, "name", "ui-col-name", 0), listing::column(tr, "status", "ui-col-status", 30), listing::column(tr, "when", "records-when", 22)];
    list.rows = entries
        .iter()
        .filter(|e| in_view(e, &state.view))
        .map(|e| {
            let title = tr.t(view::title(e.kind));
            let when = fmt.datetime(e.occurred_at);
            let status = [(e.unread, "notification-center-unread"), (e.pending, "notification-center-follow-up"), (matches!(e.kind, center::Kind::PresenceEscalation), "notification-center-urgent")]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, key)| tr.t(key))
                .collect::<Vec<_>>()
                .join(" · ");
            Row {
                id: e.id.to_string(),
                name: title.clone(),
                href: format!("{base}/{}/open", e.id),
                second: if status.is_empty() { when.clone() } else { format!("{when} · {status}") },
                cells: vec![Cell::plain(title), Cell::plain(listing::dash(status)), Cell::plain(when)],
                data_state: if e.unread { "unread".into() } else { String::new() },
                ..Row::default()
            }
        })
        .collect();
    Ok(list)
}

pub(crate) async fn show(
    auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, Query(query): Query<Vec<(String, String)>>, headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    let tr = crate::page::translator_for_actor(&request.actor);
    let state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = listing_of(&request, tr, &state).await.map_err(|e| auth.internal(e))?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&request.actor.school, tr));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = tr.t("notification-center-title");
    let (tr, layout, shell) = chrome(&request, &auth, &title).await?;
    let badge = center::badge(&request).await.map_err(|e| auth.internal(e))?;
    let base = view::base(&request.actor);
    let page = Page {
        layout, shell: shell.with_notification_badge(badge), tr, title, list,
        actions: vec![HeaderAction { icon: "settings".into(), label: tr.t("inbox-alert-preferences"), href: format!("{base}/preferences") }],
        home: crate::page::home_path(&request.actor.school.slug, request.actor.role),
        base, command: uuid_v7((cfg.now_ms)()),
    };
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &db, &services, &Form::parse(&body)).await
}

/// The document of a posted view and selection, for the web and the API.
pub(crate) async fn print_list(auth: Auth, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let state = ListState::parse(LIST, form.pairs());
    let list = listing_of(&req, crate::page::translator_for_actor(&req.actor), &state).await.map_err(|e| auth.internal(e))?;
    listing::print_rows(req, &auth, services, list, &state, "notifications", "notification-center-title", form).await
}

/// Follows an alert and records its first read. The browser prefetches links on hover: that is
/// not a read, so it gets no answer to keep.
async fn open(
    auth: Auth, Extension(db): Extension<Db>, Path(params): Path<std::collections::HashMap<String, String>>, headers: HeaderMap,
) -> Result<Response, Problem> {
    if headers.get("sec-purpose").and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains("prefetch")) {
        return Ok(no_store(StatusCode::SERVICE_UNAVAILABLE.into_response()));
    }
    let id = params.get("alertId").and_then(|value| value.parse::<Uuid>().ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    let (entry, _) = center::read(&request, id, id, center::ReadOperation::Open).await
        .map_err(|e| crate::inbox::problem(&auth, e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let destination = view::web_destination(&request.actor, &entry);
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other(&destination)))
}

async fn read_all(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let key = form.get("command").and_then(|value| value.parse().ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    center::read_all(&request, key).await.map_err(|e| crate::inbox::problem(&auth, e))?;
    let base = view::base(&request.actor);
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other(&base)))
}
