//! API context and home (feature 001 T045; openapi `/m/{membershipId}/context` and `/home`).
//!
//! Both start with `app.begin_request` for the membership in the URL: the session must belong to
//! that membership's account, and the membership must be active, or the answer is 403 and nothing
//! is read.
//!
//! `GET /me` (feature 001 T067) lists the account and its usable memberships across schools (the
//! context switcher, backed by `app.my_memberships`); `PATCH /me` (T072; feature 009 T073) changes
//! the person's own language and appearance with the rules of the web form
//! (`crate::account::Preferences`). Neither names a membership: the bearer token is the proof.

use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::account::{Account, PreferencesError};
use db::context::MembershipChoice;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use crate::Config;
use crate::account::{Preferences, Session};
use crate::api::auth::membership_summary;
use crate::api::{logo_url, palette_json, read_json, reply};
use crate::auth::Auth;
use crate::homes::sections;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::display_name;
use crate::services::Services;
use db::context::Actor;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/me", get(me).patch(update_me))
        .route("/api/v1/m/{membershipId}/context", get(context))
        .route("/api/v1/m/{membershipId}/home", get(home))
}

/// openapi `Context` of a membership.
fn context_json(actor: &Actor, origin: &crate::school_host::WebOrigin) -> Value {
    let s = &actor.school;
    let mut body = json!({
        "membership_id": actor.membership_id,
        "role": actor.role.as_str(),
        "person_name": display_name(actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref()),
        // 012 FR-019, research R18: `f` or `m`, left out until set (masculine wording).
        "person": match &actor.form_of_address {
            Some(f) => json!({ "form_of_address": f }),
            None => json!({}),
        },
        "school": {
            "school_id": actor.school_id,
            "slug": s.slug,
            "name_ar": s.name_ar,
            "name_latin": s.name_latin,
            "logo_url": logo_url(s.logo_object_key.as_deref()),
            "contact_phone": s.contact_phone,
            "palette": palette_json(&s.palette_id),
            "typeface": s.typeface,
        },
        "settings": {
            "timezone": s.timezone,
            "currency": s.currency,
            "currency_minor_units": s.currency_minor_units,
            "digit_system": s.digit_system,
            "month_names": s.month_names,
            "calendar_display": s.calendar_display,
            "weekend_days": s.weekend_days,
            "language": actor.preferred_language.clone().unwrap_or_else(|| s.default_language.clone()),
            "phone_region": s.phone_region,
        },
        "permissions": actor.permissions.iter().map(|p| p.as_str()).collect::<Vec<_>>(),
        "office_web_url": origin.school_home_url(&s.slug, actor.role),
    });
    // 053: an operator is behind this session; the apps wear the support bar from this.
    if let Some(o) = actor.operator {
        body["support"] = json!({
            "access_id": o.access_id,
            "level": o.level.as_str(),
            "opened_at": o.since.format("%Y-%m-%dT%H:%M:%S").to_string(),
            "impersonating": o.impersonating,
        });
    }
    body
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
    // A guardian's `children` section lists the linked children (feature 001 T061).
    let body = crate::api::family::home_json(&request).await.map_err(|e| auth.internal(e))?;
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// openapi `Me`: the account and its usable memberships across schools.
pub fn me_json(account: &Account, memberships: &[MembershipChoice]) -> Value {
    json!({
        "account_id": account.account_id,
        "email": account.email,
        "preferred_language": account.preferred_language,
        "appearance": account.appearance,
        "memberships": memberships.iter().filter_map(membership_summary).collect::<Vec<_>>(),
    })
}

async fn me(session: Session, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let hash = session.token.hash();
    let Some(account) = db::account::my_account(&*conn, &hash).await.map_err(|e| session.internal(e))? else {
        return Err(session.problem(ProblemCode::Unauthenticated));
    };
    let memberships = db::context::my_memberships(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    Ok(reply(StatusCode::OK, &me_json(&account, &memberships)))
}

/// A field that is present, even as `null`, is `Some`; an absent one stays `None`.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Option<String>>, D::Error> {
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

/// openapi `PreferencesUpdate`: only the fields sent are changed; a `null` language returns to the
/// school's default.
#[derive(Deserialize, Default)]
struct PreferencesBody {
    #[serde(default, deserialize_with = "present")]
    preferred_language: Option<Option<String>>,
    #[serde(default)]
    appearance: Option<String>,
}

async fn update_me(
    session: Session,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request: PreferencesBody = read_json(&headers, &body)?;
    let preferences = Preferences { language: request.preferred_language, appearance: request.appearance };
    let refuse = |fields: &[(&str, &str)]| {
        let mut problem = session.problem(ProblemCode::ValidationFailed);
        for (field, key) in fields {
            problem.errors.insert((*field).to_string(), session.translator.t(key));
        }
        problem
    };
    if let Err(errors) = preferences.validate() {
        return Err(refuse(&errors));
    }
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let hash = session.token.hash();
    let updated = match db::account::update_preferences(&*conn, &hash, &preferences.to_update()).await {
        Ok(Some(account)) => account,
        Ok(None) => return Err(session.problem(ProblemCode::Unauthenticated)),
        Err(PreferencesError::Language) => {
            return Err(refuse(&[("preferred_language", "validation-language-unavailable")]));
        }
        Err(PreferencesError::Appearance) => {
            return Err(refuse(&[("appearance", "validation-appearance-invalid")]));
        }
        Err(PreferencesError::Db(e)) => return Err(session.internal(e)),
    };
    let memberships = db::context::my_memberships(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    Ok(reply(StatusCode::OK, &me_json(&updated, &memberships)))
}
