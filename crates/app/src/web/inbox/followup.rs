use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use domain::Role;
use i18n::Translator;
use uuid::Uuid;

use crate::forms::Form;
use crate::inbox::{delivery, problem};
use crate::jobs::EventsQueue;
use crate::web::{no_store, render, students::common::chrome};
use crate::{
    Config,
    auth::Auth,
    http::{Db, Problem, ProblemCode},
    layout::Layout,
    page::Shell,
    ui::HeaderAction,
};

use super::{BASE, PAGE_SIZE, base, command, path_id, revision};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{BASE}/notices/{{id}}/recipients"), get(status))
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
    next: Option<String>,
    rows: Vec<StatusRow>,
    reminder: Option<(Uuid, i32)>,
}

struct StatusRow {
    name: String,
    role: String,
    status: String,
}

async fn status(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let notice = path_id(&p, &auth)?;
    let cursor = q
        .get("cursor")
        .map(|v| Uuid::parse_str(v).map_err(|_| auth.problem(ProblemCode::ValidationFailed)))
        .transpose()?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let candidates = db::inbox::recipient_status(&req, notice, cursor, PAGE_SIZE + 1)
        .await
        .map_err(|e| problem(&auth, e))?;
    let current = db::inbox::get_notice(&req, notice)
        .await
        .map_err(|e| problem(&auth, e))?;
    let reminder = current
        .filter(|n| !n.archived && n.flags.request_acknowledgement)
        .map(|n| (crate::http::uuid_v7((cfg.now_ms)()), n.reference.sequence));
    let title = crate::page::translator_for_actor(&req.actor).t("inbox-recipient-status");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let rows = candidates
        .iter()
        .take(PAGE_SIZE as usize)
        .map(|p| StatusRow {
            name: p.label.clone(),
            role: Role::parse(&p.role).map_or_else(String::new, |role| tr.t(role.message_key())),
            status: tr.t(match p.state.as_str() {
                "acknowledged" => "inbox-acknowledged",
                "opened" => "inbox-opened",
                _ => "inbox-not-opened",
            }),
        })
        .collect();
    let back = format!("{}/notices/{notice}", base(&req.actor));
    let next = (candidates.len() > PAGE_SIZE as usize).then(|| {
        format!(
            "{back}/recipients?cursor={}",
            candidates[PAGE_SIZE as usize - 1].id
        )
    });
    let page = StatusPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        title,
        back,
        next,
        rows,
        reminder,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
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
    let path = format!("{}/notices/{notice}/recipients", base(&req.actor));
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    delivery::announce(queue.as_ref().map(|q| &q.0), school, reminder.intent_id).await;
    Ok(no_store(crate::web::see_other(&path)))
}
