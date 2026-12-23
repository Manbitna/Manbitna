//! School settings, logo and campuses, API (feature 001 T056; openapi `/branding/catalog` and
//! `/m/{membershipId}/admin/settings`, `/settings/logo`, `/campuses`; FR-002 to FR-004, FR-025).
//!
//! The same rules and the same audit trail as the web pages: both call `domain::settings`,
//! `db::settings` and `crate::school`. The access policy is `Action::ManageSettings` and
//! `Action::ManageCampuses` (director, or administrator with `manage_roles`); the database
//! refuses anyone else too.
//!
//! - `GET /branding/catalog`: the palettes a school can choose from. It is the product's own catalog
//!   (feature 009), the same for every school, so it needs no session. `typefaces` stays in the
//!   reply for installed apps and is empty: the typeface is no longer a choice (012 research R13).
//! - `GET`/`PATCH /m/{membershipId}/admin/settings`: `PATCH` changes only the fields sent; a
//!   refusal is `validation_failed` (422) with a message per field in the person's language.
//! - `PUT /m/{membershipId}/admin/settings/logo`: the raw image as the body with its content type.
//!   413 over 512 KB, 422 for a file that is not a PNG, SVG or WebP (or an SVG that is not plain,
//!   `domain::logo`). `DELETE` on the same path removes the logo.
//! - `GET`/`POST /m/{membershipId}/admin/campuses` and `POST …/campuses/{campusId}/archive`.

use std::collections::HashMap;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use db::context::{Actor, SchoolContext};
use db::settings::{Campus, CampusError, add_campus, archive_campus, list_campuses, settings_of};
use domain::Action;
use domain::logo::MAX_LOGO_BYTES;
use domain::settings::{SettingsUpdate, apply, campus_name};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{logo_url, palette_json, read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::page::{may, translator_for_actor};
use crate::school::{self, LogoRefusal};
use crate::services::Services;

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/admin";
    Router::new()
        .route("/api/v1/branding/catalog", get(catalog))
        .route(&format!("{base}/settings"), get(show).patch(patch))
        .route(&format!("{base}/settings/logo"), put(upload_logo).delete(delete_logo))
        .route(&format!("{base}/campuses/print"), post(print_campuses))
        .route(&format!("{base}/campuses"), get(campuses).post(add))
        .route(&format!("{base}/campuses/{{campusId}}/archive"), post(archive))
}

fn allow(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// openapi `SchoolIdentity`.
pub fn identity_json(school_id: Uuid, s: &SchoolContext) -> Value {
    json!({
        "school_id": school_id,
        "slug": s.slug,
        "name_ar": s.name_ar,
        "name_latin": s.name_latin,
        "logo_url": logo_url(s.logo_object_key.as_deref()),
        "palette": palette_json(&s.palette_id),
        "typeface": s.typeface,
    })
}

/// openapi `SchoolSettings`: the identity, the display settings and the rest of the settings.
pub fn settings_json(school_id: Uuid, s: &SchoolContext) -> Value {
    let mut out = identity_json(school_id, s);
    let more = json!({
        "timezone": s.timezone,
        "currency": s.currency,
        "currency_minor_units": s.currency_minor_units,
        "digit_system": s.digit_system,
        "month_names": s.month_names,
        "calendar_display": s.calendar_display,
        "weekend_days": s.weekend_days,
        "language": s.default_language,
        "default_language": s.default_language,
        "phone_region": s.phone_region,
        "attendance_mode": s.attendance_mode,
        "enabled_languages": s.enabled_languages,
        "contact_phone": s.contact_phone,
        "contact_email": s.contact_email,
        "contact_address": s.contact_address,
    });
    if let (Some(out), Value::Object(more)) = (out.as_object_mut(), more) {
        out.extend(more);
    }
    out
}

/// openapi `Campus`.
pub fn campus_json(c: &Campus) -> Value {
    json!({ "campus_id": c.id, "name": c.name, "archived_at": c.archived_at.map(|t| t.to_rfc3339()) })
}

async fn catalog() -> Response {
    let palettes: Vec<Value> = design::PALETTES.iter().filter(|p| p.offered).map(|p| palette_json(p.id)).collect();
    reply(StatusCode::OK, &json!({ "palettes": palettes, "typefaces": [] }))
}

async fn show(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSettings)?;
    let body = settings_json(req.actor.school_id, &req.actor.school);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// A field that may be absent (leave it), `null` (clear it) or a value.
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// openapi `SettingsUpdate` (and `default_language`, see the doc problems of this task).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    name_ar: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    name_latin: Option<Option<String>>,
    palette_id: Option<String>,
    /// Still accepted from installed apps and ignored (012 research R13).
    #[allow(dead_code)]
    typeface: Option<String>,
    timezone: Option<String>,
    currency: Option<String>,
    weekend_days: Option<Vec<i16>>,
    digit_system: Option<String>,
    month_names: Option<String>,
    calendar_display: Option<String>,
    attendance_mode: Option<String>,
    phone_region: Option<String>,
    default_language: Option<String>,
    enabled_languages: Option<Vec<String>>,
    #[serde(default, deserialize_with = "nullable")]
    contact_phone: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    contact_email: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    contact_address: Option<Option<String>>,
}

impl From<Patch> for SettingsUpdate {
    fn from(p: Patch) -> SettingsUpdate {
        SettingsUpdate {
            name_ar: p.name_ar,
            name_latin: p.name_latin,
            timezone: p.timezone,
            currency: p.currency,
            weekend_days: p.weekend_days,
            digit_system: p.digit_system,
            month_names: p.month_names,
            calendar_display: p.calendar_display,
            default_language: p.default_language,
            enabled_languages: p.enabled_languages,
            attendance_mode: p.attendance_mode,
            phone_region: p.phone_region,
            palette_id: p.palette_id,
            contact_phone: p.contact_phone,
            contact_email: p.contact_email,
            contact_address: p.contact_address,
        }
    }
}

async fn patch(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSettings)?;
    let tr = translator_for_actor(&req.actor);
    let update: SettingsUpdate = read_json::<Patch>(&headers, &body)?.into();
    let new = match apply(&settings_of(&req.actor.school), &update) {
        Ok(new) => new,
        Err(refused) => {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.translator = tr;
            for (field, key) in refused {
                p.errors.insert(field.to_string(), tr.t(key));
            }
            return Err(p);
        }
    };
    db::settings::update(&req, &new).await.map_err(|e| auth.internal(e))?;
    let now = db::settings::current(&req.tx).await.map_err(|e| auth.internal(e))?;
    let body = settings_json(req.actor.school_id, &now);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

fn too_large(auth: &Auth, tr: i18n::Translator) -> Problem {
    let mut p = auth.problem(ProblemCode::FileTooLarge);
    p.translator = tr;
    p.size = Some(tr.t("logo-size-label"));
    p
}

fn invalid_logo(auth: &Auth, tr: i18n::Translator, key: &str) -> Problem {
    let mut p = auth.problem(ProblemCode::ValidationFailed);
    p.translator = tr;
    p.errors.insert("logo".into(), tr.t(key));
    p
}

async fn upload_logo(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSettings)?;
    let tr = translator_for_actor(&req.actor);
    let bytes = axum::body::to_bytes(body, MAX_LOGO_BYTES).await.map_err(|_| too_large(&auth, tr))?;
    let declared = headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok());
    let change = match school::replace_logo(&req, &*services.logos, bytes.to_vec(), declared).await {
        Ok(change) => change,
        Err(LogoRefusal::TooLarge) => return Err(too_large(&auth, tr)),
        Err(other) => {
            return Err(match other.message_key() {
                Some(key) => invalid_logo(&auth, tr, key),
                None => auth.internal(format!("{other:?}")),
            });
        }
    };
    finish(req, &auth, &services, change).await
}

async fn delete_logo(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSettings)?;
    let change = school::remove_logo(&req).await.map_err(|e| auth.internal(format!("{e:?}")))?;
    finish(req, &auth, &services, change).await
}

/// Commits, tidies the object store and answers with the identity as it now is.
async fn finish(
    req: db::context::Request<'_>,
    auth: &Auth,
    services: &Services,
    change: school::LogoChange,
) -> Result<Response, Problem> {
    let now = match db::settings::current(&req.tx).await {
        Ok(now) => now,
        Err(e) => {
            change.rolled_back(&*services.logos).await;
            return Err(auth.internal(e));
        }
    };
    let body = identity_json(req.actor.school_id, &now);
    match req.commit().await {
        Ok(()) => {
            change.committed(&*services.logos).await;
            Ok(reply(StatusCode::OK, &body))
        }
        Err(e) => {
            change.rolled_back(&*services.logos).await;
            Err(auth.internal(e))
        }
    }
}

async fn campuses(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageCampuses)?;
    let list = list_campuses(&req.tx).await.map_err(|e| auth.internal(e))?;
    let body = Value::Array(list.iter().map(campus_json).collect());
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampusCreate {
    name: String,
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageCampuses)?;
    let tr = translator_for_actor(&req.actor);
    let input: CampusCreate = read_json(&headers, &body)?;
    let refused = |key: &str| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.translator = tr;
        p.errors.insert("name".into(), tr.t(key));
        p
    };
    let name = campus_name(&input.name).map_err(refused)?;
    match add_campus(&req, uuid_v7((config.now_ms)()), &name).await {
        Ok(campus) => {
            let body = campus_json(&campus);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &body))
        }
        Err(CampusError::NameTaken) => Err(refused("campus-name-taken")),
        Err(CampusError::InvalidReason(key)) => Err(auth.internal(key)),
        Err(CampusError::NotFound) => Err(auth.problem(ProblemCode::NotFound)),
        Err(CampusError::Db(e)) => Err(auth.internal(e)),
    }
}

async fn archive(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageCampuses)?;
    let id = params
        .get("campusId")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    #[derive(Deserialize)]
    struct Archive { reason: String }
    let archive: Archive = read_json(&headers, &body)?;
    match archive_campus(&req, id, &archive.reason).await {
        Ok(campus) => {
            let body = campus_json(&campus);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        Err(CampusError::NotFound | CampusError::NameTaken) => Err(auth.problem(ProblemCode::NotFound)),
        Err(CampusError::InvalidReason(key)) => {
            let mut problem = auth.problem(ProblemCode::ValidationFailed);
            problem.translator = translator_for_actor(&req.actor);
            problem.errors.insert("reason".into(), problem.translator.t(key));
            Err(problem)
        }
        Err(CampusError::Db(e)) => Err(auth.internal(e)),
    }
}

async fn print_campuses(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::admin::campuses::document(req, &auth, &services, &form).await
}
