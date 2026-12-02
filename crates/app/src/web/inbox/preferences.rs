use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::inbox::{
    Refusal,
    dispatch::{self, Device},
};
use i18n::Translator;
use uuid::Uuid;

use super::{BASE, base, command};
use crate::inbox::{delivery, problem};
use crate::web::{no_store, render, see_other, students::common::chrome};
use crate::{
    Config,
    auth::Auth,
    forms::Form,
    http::{Db, Problem, ProblemCode, uuid_v7},
    layout::Layout,
    page::Shell,
    ui::{HeaderAction, Tab},
};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{BASE}/preferences"), get(show))
        .route(&format!("{BASE}/preferences/email"), post(email))
        .route(&format!("{BASE}/preferences/push"), post(register))
        .route(&format!("{BASE}/preferences/push/{{id}}"), post(revoke))
}

#[derive(Template)]
#[template(path = "inbox/preferences.html")]
struct PreferencesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    back: String,
    command: Uuid,
    email_enabled: bool,
    demo: bool,
    registrations: Vec<Uuid>,
    public_key: Option<String>,
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    key: Option<Extension<delivery::WebPushPublicKey>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let preferences = dispatch::preferences(&req)
        .await
        .map_err(|e| auth.internal(e))?;
    let title = crate::page::translator_for_actor(&req.actor).t("inbox-alert-preferences");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let page = PreferencesPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        tabs: super::tabs(&req.actor, tr, "preferences"),
        back: base(&req.actor),
        command: uuid_v7((cfg.now_ms)()),
        email_enabled: preferences.email_enabled,
        demo: cfg!(feature = "demo"),
        registrations: preferences.registrations,
        public_key: key.map(|Extension(key)| key.0),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn email(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let enabled = match form.get("enabled") {
        Some("true") => true,
        Some("false") => false,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    dispatch::set_email(&req, enabled, command(&form, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    return_after(req, &auth).await
}

async fn register(
    auth: Auth,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let device = if cfg!(feature = "demo") {
        if form.get("kind") != Some("demo") {
            return Err(problem(&auth, Refusal::Invalid));
        }
        Device::Demo
    } else {
        let endpoint = form.get("endpoint").unwrap_or_default();
        let p256dh = form.get("p256dh").unwrap_or_default();
        let key = form.get("auth").unwrap_or_default();
        if !delivery::valid_web_push(endpoint, p256dh, key) {
            return Err(problem(&auth, Refusal::Invalid));
        }
        Device::WebPush {
            endpoint,
            p256dh,
            auth: key,
        }
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    dispatch::register(&req, device, command(&form, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    return_after(req, &auth).await
}

async fn revoke(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    dispatch::revoke(&req, super::path_id(&p, &auth)?, command(&form, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    return_after(req, &auth).await
}

async fn return_after(req: db::context::Request<'_>, auth: &Auth) -> Result<Response, Problem> {
    let page = format!("{}/preferences", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other(&page)))
}
