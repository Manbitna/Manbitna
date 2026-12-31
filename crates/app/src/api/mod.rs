//! JSON API for the Android app (`/api/v1/m/{membershipId}/…`, contracts/openapi.yaml of each
//! feature). Each feature owns a submodule and a `routes()`; [`routes`] merges them for
//! [`crate::router`].
//! - [`auth`], [`context`] and [`admin`]: sign-in, the context and home, and people and
//!   invitation administration of feature 001 (T043 to T045).
//! - [`students`]: the student and family records of feature 002.
//! - [`calendar`], [`staff`], [`groups`], [`timetable`], [`changes`] and [`schedule`]: staff, groups
//!   and the weekly timetable of feature 003.
//! - [`registers`], [`absences`], [`cover`] and [`attendance`]: teacher absence, cover and student
//!   attendance of feature 004.
//!
//! Errors are RFC 9457 problem details (`crate::http::Problem` with `Surface::Api`); the titles are
//! localised from `Accept-Language`, and `code` is the stable part.

use axum::Router;
use axum::http::StatusCode;
use axum::http::header::{self, HeaderValue};
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::Config;
use crate::http::{Problem, ProblemCode, Surface, translator_for};

pub mod absences;
pub mod activities;
pub mod admin;
pub mod attendance;
pub mod auth;
pub mod calendar;
pub mod check_in;
pub mod paper;
pub mod changes;
pub mod context;
pub mod conversations;
// 039 exceptional session
pub mod extra_sessions;
pub mod cover;
pub mod family;
pub mod groups;
pub mod home;
mod menu_counts;
pub mod inbox;
mod notification_center;
pub mod inventory;
mod lists;
pub mod suggestions;
pub mod registers;
pub mod schedule;
pub mod staff;
pub mod students;
pub mod timetable;
pub mod timetable_changes;
pub mod tuition;
// 038 guardian presence request
pub mod presence;
pub mod session_cancel;
// 040 behaviour notes
pub mod behaviour;
// 059 announced absence
pub mod pupil_absences;
// 053 operator access
pub mod operator;

/// The API routes of every feature.
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(auth::routes())
        .merge(operator::routes())
        .merge(activities::routes())
        .merge(context::routes())
        .merge(lists::routes())
        .merge(family::routes())
        .merge(crate::profile_photos::api_routes())
        .merge(admin::routes())
        .merge(students::routes())
        .merge(calendar::routes())
        .merge(staff::routes())
        .merge(groups::routes())
        .merge(home::routes())
        .merge(menu_counts::routes())
        .merge(inbox::routes())
        .merge(notification_center::routes())
        .merge(conversations::routes())
        .merge(inventory::routes())
        .merge(suggestions::routes())
        .merge(timetable::routes())
        .merge(timetable_changes::routes())
        .merge(changes::routes())
        .merge(schedule::routes())
        .merge(registers::routes())
        .merge(check_in::routes())
        .merge(paper::routes())
        .merge(absences::routes())
        .merge(cover::routes())
        .merge(attendance::routes())
        .merge(tuition::routes())
        // 039 exceptional session
        .merge(extra_sessions::routes())
        // 038 guardian presence request
        .merge(presence::routes())
        .merge(session_cancel::routes())
        // 040 behaviour notes
        .merge(behaviour::routes())
        // 059 announced absence
        .merge(pupil_absences::routes())
}

/// A JSON answer.
pub fn reply(status: StatusCode, body: &Value) -> Response {
    let mut response = (status, body.to_string()).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// An API error for a request with no signed-in person yet, in the language of its headers.
pub fn problem(code: ProblemCode, headers: &axum::http::HeaderMap) -> Problem {
    Problem::new(code, Surface::Api, translator_for(headers))
}

/// A `validation_failed` problem with a message per field.
pub fn validation(headers: &axum::http::HeaderMap, errors: &[(&str, String)]) -> Problem {
    let mut p = problem(ProblemCode::ValidationFailed, headers);
    for (field, text) in errors {
        p.errors.insert((*field).to_string(), text.clone());
    }
    p
}

/// Reads a JSON body; anything unreadable is `validation_failed` (422), never a 500.
pub fn read_json<T: DeserializeOwned>(headers: &axum::http::HeaderMap, body: &[u8]) -> Result<T, Problem> {
    serde_json::from_slice(body).map_err(|_| problem(ProblemCode::ValidationFailed, headers))
}

/// The palette object of openapi `Palette`, resolved for both modes. An unknown id falls back to ink.
pub fn palette_json(id: &str) -> Value {
    let p = design::PALETTES.iter().find(|p| p.id == id).unwrap_or(&design::INK);
    let colours = |c: &design::Colours| {
        json!({
            "main": c.main, "main_pressed": c.main_pressed, "main_tint": c.main_tint,
            "main_text": c.main_text, "second": c.second, "second_ui": c.second_ui,
        })
    };
    json!({
        "id": p.id, "name_ar": p.name_ar, "name_en": p.name_en,
        "status": if p.offered { "offered" } else { "retired" },
        "light": colours(&p.light), "dark": colours(&p.dark),
    })
}

/// `logo_url` for a stored logo key: the school's logo route (feature 001 US2 serves it).
pub fn logo_url(key: Option<&str>) -> Value {
    key.map_or(Value::Null, |k| json!(format!("/logos/{k}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_palette_has_both_modes_and_unknown_ids_fall_back_to_ink() {
        let p = palette_json("sidr");
        assert_eq!(p["id"], "sidr");
        assert_eq!(p["status"], "offered");
        assert!(p["light"]["main"].as_str().unwrap().starts_with('#'));
        assert!(p["dark"]["second_ui"].is_string());
        assert_eq!(palette_json("nope")["id"], "ink");
    }
}

/// openapi `ListPrint` (046): the state of a list and the selection, every field optional.
#[derive(Debug, Default, serde::Deserialize)]
pub struct ListPrint {
    pub view: Option<String>,
    pub q: Option<String>,
    pub sort: Option<String>,
    pub title: Option<String>,
    /// The columns the screen shows (056 FR-016).
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub filters: std::collections::HashMap<String, String>,
    #[serde(default)]
    pub ids: Vec<uuid::Uuid>,
    #[serde(default)]
    pub all: bool,
}

impl ListPrint {
    /// The same fields as the web's print form. A filter a list does not know is dropped by the list.
    pub(crate) fn form(self) -> crate::forms::Form {
        let mut out = form_urlencoded::Serializer::new(String::new());
        for (name, value) in [("view", self.view), ("q", self.q), ("sort", self.sort), ("title", self.title)] {
            if let Some(value) = value {
                out.append_pair(name, &value);
            }
        }
        if !self.columns.is_empty() {
            out.append_pair("columns", &self.columns.join(","));
        }
        for (name, value) in self.filters.iter().filter(|(name, _)| !matches!(name.as_str(), "id" | "all" | "view" | "q" | "sort")) {
            out.append_pair(name, value);
        }
        for id in &self.ids {
            out.append_pair("id", &id.to_string());
        }
        if self.all {
            out.append_pair("all", "1");
        }
        crate::forms::Form::parse(out.finish().as_bytes())
    }
}
