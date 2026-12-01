//! API context and home (feature 001 T045; openapi `/m/{membershipId}/context` and `/home`).
//!
//! Both start with `app.begin_request` for the membership in the URL: the session must belong to
//! that membership's account, and the membership must be active, or the answer is 403 and nothing
//! is read.

use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use serde_json::{Value, json};

use crate::Config;
use crate::api::{reply, logo_url, palette_json};
use crate::auth::Auth;
use crate::homes::sections;
use crate::http::{Db, Problem};
use crate::page::{display_name, home_path};
use crate::services::Services;
use db::context::Actor;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/m/{membershipId}/context", get(context))
        .route("/api/v1/m/{membershipId}/home", get(home))
}

/// openapi `Context` of a membership.
pub fn context_json(actor: &Actor, origin: &str) -> Value {
    let s = &actor.school;
    json!({
        "membership_id": actor.membership_id,
        "role": actor.role.as_str(),
        "person_name": display_name(actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref()),
        "school": {
            "school_id": actor.school_id,
            "slug": s.slug,
            "name_ar": s.name_ar,
            "name_latin": s.name_latin,
            "logo_url": logo_url(s.logo_object_key.as_deref()),
            "palette": palette_json(&s.palette_id),
            "typeface": s.typeface,
        },
        "settings": {
            "timezone": s.timezone,
            "currency": s.currency,
            "digit_system": s.digit_system,
            "month_names": s.month_names,
            "calendar_display": s.calendar_display,
            "weekend_days": s.weekend_days,
            "language": actor.preferred_language.clone().unwrap_or_else(|| s.default_language.clone()),
            "phone_region": s.phone_region,
        },
        "permissions": actor.permissions.iter().map(|p| p.as_str()).collect::<Vec<_>>(),
        "office_web_url": format!("{}{}", origin.trim_end_matches('/'), home_path(&s.slug, actor.role)),
    })
}

/// openapi `Home` of a membership: every section present, empty, with its empty-state key.
pub fn home_json(actor: &Actor) -> Value {
    json!({
        "role": actor.role.as_str(),
        "sections": sections(actor.role, &actor.permissions)
            .iter()
            .map(|s| json!({ "id": s.id, "items": [], "empty_state": { "key": s.empty_key } }))
            .collect::<Vec<_>>(),
    })
}

async fn context(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let body = context_json(&request.actor, &services.settings.app_origin);
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn home(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let body = home_json(&request.actor);
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}
