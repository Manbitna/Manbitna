use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::inbox::{self, Change};
use i18n::Translator;
use uuid::Uuid;

use crate::inbox::{delivery, problem};
use crate::jobs::EventsQueue;
use crate::web::{no_store, render, see_other, students::common::chrome};
use crate::{
    Config,
    auth::Auth,
    forms::Form,
    http::{Db, Problem, ProblemCode, uuid_v7},
    layout::Layout,
    page::Shell,
    render::SchoolFormat,
    ui::HeaderAction,
};

use super::{BASE, PAGE_SIZE, base, command, path_id, revision};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{BASE}/notices/{{id}}/history"), get(history))
        .route(&format!("{BASE}/notices/{{id}}/corrections"), post(correct))
        .route(&format!("{BASE}/notices/{{id}}/archive"), post(archive))
}

#[derive(Template)]
#[template(path = "inbox/history.html")]
struct HistoryPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    title: String,
    action: String,
    command: Uuid,
    revision: i32,
    subject: String,
    body: String,
    can_correct: bool,
    can_archive: bool,
    items: Vec<Version>,
    next: Option<String>,
}

struct Version {
    label: String,
    body: Option<String>,
    when: String,
}

async fn history(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let notice = path_id(&p, &auth)?;
    let cursor = q
        .get("cursor")
        .map(|v| {
            v.parse::<i32>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
        })
        .transpose()?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let current = inbox::get_notice(&req, notice)
        .await
        .map_err(|e| problem(&auth, e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let all = inbox::history(&req, notice, cursor, PAGE_SIZE + 1)
        .await
        .map_err(|e| problem(&auth, e))?;
    let title = crate::page::translator_for_actor(&req.actor).t("inbox-history");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let items = all
        .iter()
        .take(PAGE_SIZE as usize)
        .map(|v| Version {
            label: tr.t(match v.kind.as_str() {
                "minor_correction" => "inbox-minor-correction",
                "significant_correction" => "inbox-significant-correction",
                "archived" => "inbox-archived",
                _ => "inbox-published",
            }),
            body: v.body.clone(),
            when: fmt.datetime(v.at),
        })
        .collect();
    let action = format!("{}/notices/{notice}", base(&req.actor));
    let next = (all.len() > PAGE_SIZE as usize).then(|| {
        format!(
            "{action}/history?cursor={}",
            all[PAGE_SIZE as usize - 1].sequence
        )
    });
    let page = HistoryPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        title,
        action,
        command: uuid_v7((cfg.now_ms)()),
        revision: current.reference.sequence,
        body: current.body,
        subject: current.title.unwrap_or_default(),
        can_correct: !current.archived && current.can_correct,
        can_archive: !current.archived && req.actor.role.is_office(),
        items,
        next,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn correct(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let change = Change::Correct {
        title: form.get("title"),
        body: form.get("body").unwrap_or_default(),
        significant: form.get("significant").is_some(),
        fresh_acknowledgement: form.get("fresh_acknowledgement").is_some(),
    };
    submit(auth, db, queue.map(|q| q.0), p, &form, change).await
}

async fn archive(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    submit(
        auth,
        db,
        queue.map(|q| q.0),
        p,
        &Form::parse(&body),
        Change::Archive,
    )
    .await
}

async fn submit(
    auth: Auth,
    db: Db,
    queue: Option<EventsQueue>,
    p: HashMap<String, String>,
    form: &Form,
    change: Change<'_>,
) -> Result<Response, Problem> {
    let notice = path_id(&p, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let updated = inbox::change_notice(
        &req,
        notice,
        revision(form, &auth)?,
        command(form, &auth)?,
        &form.text("reason"),
        change,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let path = format!("{}/notices/{notice}/history", base(&req.actor));
    let school = req.actor.school_id;
    let intent = inbox::dispatch::intent_for_revision(&req, notice, updated.sequence)
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    delivery::announce(queue.as_ref(), school, intent).await;
    Ok(no_store(see_other(&path)))
}
