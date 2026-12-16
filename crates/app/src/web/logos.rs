//! School logos (feature 001 T055; FR-004): `GET /logos/{key}`.
//!
//! A logo is the school's public face: the invitation page (before anyone has signed in) and the
//! invitation email show it, so this route needs no session. It serves only keys that
//! [`crate::school::logo_key`] makes (a school id and a random part, so a key cannot be guessed from
//! another and names no other file), with the content type the extension says and `nosniff`. Every
//! logo carries its own `Content-Security-Policy` that forbids everything but inline styles and is
//! sandboxed: opened on its own, even an SVG can run nothing (the SVG is also validated against an
//! allow-list when uploaded, `domain::logo`). A key is never reused, so a logo is cached for a year
//! (`immutable`). The page's CSP allows these images (`img-src 'self'`); nothing here weakens it.

use axum::extract::Path;
use axum::http::header::{self, HeaderValue};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};

use crate::Config;
use crate::http::{Problem, ProblemCode};
use crate::school::parse_logo_key;
use crate::services::Services;
use crate::web::problem;

pub fn routes() -> Router<Config> {
    Router::new().route("/logos/{key}", get(logo))
}

/// The CSP of a served logo: no script, no network, no framing, a sandbox.
pub const LOGO_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

async fn logo(
    headers: HeaderMap,
    Path(key): Path<String>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let Some(kind) = parse_logo_key(&key) else {
        return Err(problem(ProblemCode::NotFound, &headers));
    };
    let stored = services
        .logos
        .get(&key)
        .await
        .map_err(|_| problem(ProblemCode::Internal, &headers))?
        .ok_or_else(|| problem(ProblemCode::NotFound, &headers))?;
    let mut response = (StatusCode::OK, stored.bytes).into_response();
    let h = response.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(kind.content_type()),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(LOGO_CSP),
    );
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline"),
    );
    Ok(response)
}
