use askama::Template;
use axum::{Extension, Router, body::Bytes, extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, response::Response, routing::{get, post}};
use db::notification_center as center;
use i18n::Translator;
use serde::Deserialize;
use uuid::Uuid;

use crate::{Config, auth::Auth, forms::Form, http::{Db, Problem, ProblemCode, uuid_v7}, layout::Layout, page::Shell, notification_center as view, render::SchoolFormat, ui::HeaderAction};
use super::{no_store, render, see_other, students::common::chrome};

const BASE: &str = "/s/{slug}/{role}/notifications";

pub fn routes() -> Router<Config> {
    Router::new()
        .route(BASE, get(show))
        .route(&format!("{BASE}/read-all"), post(read_all))
        .route(&format!("{BASE}/{{alertId}}/open"), post(open))
}

#[derive(Default, Deserialize)]
struct Selection {
    filter: Option<String>,
    cursor: Option<String>,
}

#[derive(Template)]
#[template(path = "notifications/index.html")]
struct Page {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    base: String,
    preferences: String,
    home: String,
    title: String,
    actions: Vec<HeaderAction>,
    filters: Vec<(String, &'static str, bool)>,
    filter: &'static str,
    rows: Vec<Row>,
    next: Option<String>,
    command: Uuid,
}

struct Row {
    id: Uuid,
    title: String,
    time: String,
    unread: bool,
    pending: bool,
    urgent: bool,
}

fn office(auth: &Auth, request: &db::context::Request<'_>) -> Result<(), Problem> {
    if request.actor.role.is_office() {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

async fn show(
    auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, Query(selection): Query<Selection>,
) -> Result<Response, Problem> {
    let filter = center::Filter::parse(selection.filter.as_deref().unwrap_or("all"))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let cursor = selection.cursor.as_deref().map(|value| {
        view::parse_cursor(filter, value).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
    }).transpose()?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    let title = crate::page::translator_for_actor(&request.actor).t("notification-center-title");
    let (tr, layout, shell) = chrome(&request, &auth, &title).await?;
    let format = SchoolFormat::new(&request.actor.school, tr);
    let entries = center::page(&request, filter, cursor).await.map_err(|e| auth.internal(e))?;
    let badge = center::badge(&request).await.map_err(|e| auth.internal(e))?;
    let base = view::base(&request.actor);
    let next = if entries.len() > 25 {
        Some(format!("{base}?filter={}&cursor={}", filter.code(), view::cursor(filter, entries[24].id)))
    } else {
        None
    };
    let page = Page {
        layout, shell: shell.with_notification_badge(badge), tr, title, actions: vec![],
        preferences: format!("{base}/preferences"),
        home: crate::page::home_path(&request.actor.school.slug, request.actor.role),
        filters: view::FILTERS.into_iter().map(|item| {
            (tr.t(view::label(item)), item.code(), item.code() == filter.code())
        }).collect(),
        base, filter: filter.code(), next, command: uuid_v7((cfg.now_ms)()),
        rows: entries.into_iter().take(25).map(|entry| Row {
            id: entry.id, title: tr.t(view::title(entry.kind)), time: format.datetime(entry.occurred_at),
            unread: entry.unread, pending: entry.pending,
            urgent: matches!(entry.kind, center::Kind::PresenceEscalation),
        }).collect(),
    };
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn open(
    auth: Auth, Extension(db): Extension<Db>, Path(params): Path<std::collections::HashMap<String, String>>, body: Bytes,
) -> Result<Response, Problem> {
    let id = params.get("alertId").and_then(|value| value.parse::<Uuid>().ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let key = Form::parse(&body).get("command").and_then(|value| value.parse().ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    let (entry, _) = center::read(&request, id, key, center::ReadOperation::Open).await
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
    let filter = center::Filter::parse(form.get("filter").unwrap_or("all"))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    center::read_all(&request, key).await.map_err(|e| crate::inbox::problem(&auth, e))?;
    let base = view::base(&request.actor);
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other(&format!("{base}?filter={}", filter.code()))))
}
