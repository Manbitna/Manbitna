//! The server-rendered pages of feature 001 (`contracts/web-routes.md`): sign-in, the invitation
//! landing, the role homes and school administration; feature 002 adds `students`, feature 003 the
//! `office` and `teacher` pages (the family schedule pages join 001's family module).
//!
//! Every handler here follows the same shape. A page that needs no session (`/sign-in`, `/i/{token}`)
//! talks to the database through the entry functions only. A page of a signed-in person extracts
//! [`crate::auth::Auth`], opens the request's transaction with `Auth::begin` (which answers 401 or
//! 403 before anything of the page is read), reads what it shows, commits, and renders. Pages work
//! without JavaScript; a request with `HX-Request` gets the fragment where the contract says so.

use askama::Template;
use axum::Router;
use axum::http::header::{self, HeaderValue};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};

use crate::Config;
use crate::http::{Problem, ProblemCode, Surface, translator_for};

pub mod account;
pub mod activities;
pub mod areas;
pub mod admin;
// 040 behaviour notes
pub mod behaviour;
pub mod attendance_ui;
pub mod auth;
pub mod connect;
pub mod context;
pub mod conversations;
pub(crate) mod directory_print;
pub(crate) mod listing;
pub mod family;
pub mod finance;
pub mod home;
pub mod search;
mod school_hub;
pub mod menu_counts;
pub mod inbox;
pub(crate) mod notification_center;
mod install;
pub mod invitations;
pub mod invite;
pub mod office;
pub mod progress;
pub mod ops;
pub mod ops_access;
pub mod support_entry;
pub mod logos;
pub mod students;
pub mod subject_week;
pub mod suggestions;
pub mod teacher;
pub mod privacy;
pub mod vitrine;
pub mod well_known;
pub mod voice_lessons;
// 038 guardian presence request
pub mod presence;
pub mod session_cancel;
// 059 announced absence
pub mod pupil_absences;

/// The routes of every page of feature 001.
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(vitrine::routes())
        .merge(connect::routes())
        .merge(auth::routes())
        .merge(context::routes())
        .merge(family::routes())
        .merge(account::routes())
        .merge(areas::routes())
        .merge(finance::routes())
        .merge(invite::routes())
        .merge(invitations::routes())
        .merge(ops::routes())
        .merge(ops_access::routes())
        .merge(support_entry::routes())
        .merge(logos::routes())
        .merge(crate::profile_photos::web_routes())
        .merge(install::routes())
        .merge(privacy::routes())
        .merge(well_known::routes())
        .merge(home::routes())
        .merge(search::routes())
        .merge(school_hub::routes())
        .merge(inbox::routes())
        .merge(menu_counts::routes())
        .merge(notification_center::routes())
        .merge(conversations::routes())
        .merge(admin::routes())
        .merge(students::routes())
        .merge(crate::columns::routes())
        .merge(office::routes())
        .merge(activities::routes())
        .merge(teacher::routes())
        .merge(subject_week::routes())
        .merge(suggestions::routes())
        .merge(progress::routes())
        // 038 guardian presence request
        .merge(presence::routes())
        .merge(session_cancel::routes())
        .merge(pupil_absences::routes())
        // 040 behaviour notes
        .merge(behaviour::routes())
        .merge(voice_lessons::routes())
}

/// A web error for a request that has no signed-in person: in the language of its
/// `Accept-Language`.
pub fn problem(code: ProblemCode, headers: &HeaderMap) -> Problem {
    Problem::new(code, Surface::Web, translator_for(headers))
}

/// Renders a page with a status. A template failure is a server error and says nothing of the cause.
pub fn render<T: Template>(status: StatusCode, page: &T, headers: &HeaderMap) -> Result<Response, Problem> {
    let html = page
        .render()
        .map_err(|_| problem(ProblemCode::Internal, headers))?;
    Ok((status, Html(html)).into_response())
}

/// A `303 See Other` (the answer to a form post).
pub fn see_other(to: &str) -> Response {
    let mut response = StatusCode::SEE_OTHER.into_response();
    if let Ok(v) = HeaderValue::from_str(to) {
        response.headers_mut().insert(header::LOCATION, v);
    }
    response
}

/// A `303 See Other` that also sets or clears the session cookie.
pub fn see_other_with_cookie(to: &str, cookie: &str) -> Response {
    let mut response = see_other(to);
    if let Ok(v) = HeaderValue::from_str(cookie) {
        response.headers_mut().append(header::SET_COOKIE, v);
    }
    response
}

/// Pages that carry a person's data are never cached by the browser or a shared cache: signing out
/// must not leave a readable page behind the back button.
pub fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The address of the client for the per-IP rate limit: Cloudflare's header, else the first
/// `X-Forwarded-For` entry, else a shared bucket. Only a limiter key, never stored.
pub fn client_key(headers: &HeaderMap) -> String {
    headers
        .get("cf-connecting-ip")
        .or_else(|| headers.get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Store browser/OS families only; versions and device identifiers are not needed to recognize a session.
pub fn device_label(headers: &HeaderMap) -> String {
    browser_label(headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or(""))
}

pub(crate) fn browser_label(ua: &str) -> String {
    let browser = [
        ("Edg", "Edge"), ("Firefox", "Firefox"), ("FxiOS", "Firefox"), ("Chrome", "Chrome"),
        ("CriOS", "Chrome"), ("Safari", "Safari"),
    ].into_iter().find(|(token, _)| ua.contains(token)).map(|(_, label)| label);
    let os = [
        ("Android", "Android"), ("iPhone", "iOS"), ("iPad", "iPadOS"),
        ("Mac", "macOS"), ("macOS", "macOS"), ("iOS", "iOS"), ("Windows", "Windows"), ("Linux", "Linux"),
    ].into_iter().find(|(token, _)| ua.contains(token)).map(|(_, label)| label);
    match (browser, os) {
        (Some(b), Some(o)) => format!("{b} · {o}"),
        (Some(b), None) => b.into(),
        (None, _) => "web".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_key_prefers_cloudflare_then_forwarded_for() {
        let mut h = HeaderMap::new();
        assert_eq!(client_key(&h), "unknown");
        h.insert("x-forwarded-for", HeaderValue::from_static("203.0.113.9, 10.0.0.1"));
        assert_eq!(client_key(&h), "203.0.113.9");
        h.insert("cf-connecting-ip", HeaderValue::from_static("198.51.100.7"));
        assert_eq!(client_key(&h), "198.51.100.7");
    }

    #[test]
    fn the_device_label_is_short_and_has_a_default() {
        let mut h = HeaderMap::new();
        assert_eq!(device_label(&h), "web");
        h.insert(header::USER_AGENT, HeaderValue::from_static("Mozilla/5.0 (X11; Linux x86_64) Chrome/130"));
        assert_eq!(device_label(&h), "Chrome · Linux");
        h.insert(header::USER_AGENT, HeaderValue::from_str(&"a".repeat(300)).unwrap());
        assert_eq!(device_label(&h), "web");
    }
}
