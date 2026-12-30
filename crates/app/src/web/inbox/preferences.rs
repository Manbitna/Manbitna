use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use db::inbox::{
    Refusal,
    dispatch::{self, Device},
};
use domain::notifications::Category;
use i18n::{Args, Translator};
use uuid::Uuid;

use super::{BASE, base, command};
use crate::api::inbox::email_available;
use crate::inbox::{delivery, problem};
use crate::web::{no_store, render, see_other, students::common::chrome};
use crate::{
    Config,
    auth::Auth,
    forms::Form,
    http::{Db, Problem, ProblemCode, uuid_v7},
    layout::Layout,
    page::Shell,
    ui::HeaderAction,
};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{BASE}/preferences"), get(show))
        .route("/s/{slug}/{role}/notifications/preferences", get(show))
        .route(&format!("{BASE}/preferences/category"), post(category))
        .route(&format!("{BASE}/preferences/push"), post(register))
        .route(&format!("{BASE}/preferences/push/status"), get(push_status).post(clear_lost_push))
        .route(&format!("{BASE}/preferences/push/{{id}}"), post(revoke))
}

#[derive(Template)]
#[template(path = "inbox/preferences.html")]
struct PreferencesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    back: String,
    command: Uuid,
    email_available: bool,
    email_note: String,
    demo: bool,
    registrations: Vec<Uuid>,
    public_key: Option<String>,
    categories: Vec<CategoryView>,
}

struct CategoryView {
    code: &'static str,
    label: String,
    mandatory: bool,
    enabled: bool,
    email: bool,
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    key: Option<Extension<delivery::WebPushPublicKey>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let registrations = dispatch::web_registrations(&req)
        .await
        .map_err(|e| auth.internal(e))?;
    let saved = db::notifications::preferences(&req)
        .await
        .map_err(|e| problem(&auth, e))?;
    let email = db::notifications::email_preferences(&req)
        .await
        .map_err(|e| problem(&auth, e))?;
    let email_available = email_available(&req.actor);
    let address = req.actor.account_email.clone();
    let title = crate::page::translator_for_actor(&req.actor).t("inbox-alert-preferences");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let voice_offered = crate::web::voice_lessons::offered(&cfg, req.actor.school_id).await;
    let page = PreferencesPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        back: base(&req.actor),
        command: uuid_v7((cfg.now_ms)()),
        email_available,
        email_note: if !email_available {
            tr.t("notification-email-unavailable")
        } else if address.is_empty() {
            String::new()
        } else {
            tr.t_args("notification-email-address", &Args::new().str("email", format!("\u{2068}{address}\u{2069}")))
        },
        demo: cfg!(feature = "demo"),
        registrations,
        categories: Category::ALL.into_iter()
            .filter(|value| crate::web::voice_lessons::notification_available(*value, req.actor.role, voice_offered))
            .map(|value| CategoryView {
                code: value.code(),
                label: tr.t(value.label_key()),
                mandatory: value.mandatory(),
                enabled: value.enabled(saved.iter().find(|(kind, _)| *kind == value).map(|(_, enabled)| *enabled)),
                email: email.contains(&(value, true)),
            })
            .collect(),
        public_key: key.map(|Extension(key)| key.0),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn push_status(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    key: Option<Extension<delivery::WebPushPublicKey>>,
) -> Result<Response, Problem> {
    use axum::response::IntoResponse;
    let Some(Extension(key)) = key.filter(|_| !cfg!(feature = "demo")) else {
        return Ok(no_store(Json(serde_json::json!({ "publicKey": null })).into_response()));
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let registered = !dispatch::web_registrations(&req)
        .await
        .map_err(|e| auth.internal(e))?
        .is_empty();
    let membership = req.actor.membership_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(Json(serde_json::json!({
        "membership": membership,
        "publicKey": key.0,
        "registered": registered,
        "command": uuid_v7((cfg.now_ms)()),
    })).into_response()))
}

async fn clear_lost_push(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    use axum::response::IntoResponse;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let form = Form::parse(&body);
    if form.get("membership").and_then(|value| value.parse::<Uuid>().ok()) != Some(req.actor.membership_id) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    dispatch::revoke_current_web_registrations(&req).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}

async fn category(auth: Auth, State(cfg): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let email = match form.get("channel") {
        Some("push") => false,
        Some("email") => true,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let category = form.get("category").and_then(Category::parse).filter(|value| email || !value.mandatory())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let enabled = match form.get("enabled") {
        Some("true") => true,
        Some("false") => false,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !crate::web::voice_lessons::notification_available(category, req.actor.role, crate::web::voice_lessons::offered(&cfg, req.actor.school_id).await) || (email && enabled && !email_available(&req.actor)) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    if email {
        db::notifications::set_email_preference(&req, category, enabled).await
    } else {
        db::notifications::set_preference(&req, category, enabled).await
    }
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
    if let Some(value) = form.get("membership") {
        if value.parse::<Uuid>().ok() != Some(req.actor.membership_id) {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
    }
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
