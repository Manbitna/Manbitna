//! The public privacy policy (feature 035). One Manbitna policy on every host, no session.
//! Language: `?lang=`, then `Accept-Language`, then Arabic (FR-002).

use std::collections::HashMap;

use arabic::DigitSystem;
use askama::Template;
use axum::Router;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use axum::routing::get;
use i18n::{Lang, Translator};

use crate::Config;
use crate::http::{Problem, accept_language};
use crate::layout::Layout;
use crate::page::layout_public;
use crate::web::render;

/// FR-005: the sections in order, and the list items of each in version 1 (paragraphs are `p1`).
const SECTIONS: [(u8, u8); 13] = [(1, 0), (2, 9), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 0), (12, 0), (13, 0)];
/// The sentences version 2 rewrote or added; every other one is version 1's, which is never edited
/// (FR-013).
const V2: [&str; 4] = ["s2-li10", "s4-p1", "s6-p1", "s7-p1"];
/// Version 3 rewrote one sentence; the rest reads as version 2.
const V3: [&str; 1] = ["s2-li8"];
/// Version 4 adds the screen recording of web errors to that sentence.
const V4: [&str; 1] = ["s2-li8"];
/// Version 5 (053): support can open a school without being asked.
const V5: [&str; 1] = ["s4-p1"];
/// Version 6 names the cookies of display choices (012 FR-023) and the reason of a reported absence (059 FR-013).
const V6: [&str; 2] = ["s2-li3", "s11-p1"];

pub fn routes() -> Router<Config> {
    Router::new().route("/privacy", get(page))
}

pub struct Section {
    pub title: String,
    pub text: String,
    pub items: Vec<String>,
}

pub struct LangLink {
    pub href: String,
    pub label: String,
    pub current: bool,
}

#[derive(Template)]
#[template(path = "pages/privacy.html")]
struct PrivacyPage {
    layout: Layout,
    tr: Translator,
    /// Empty for a version that does not exist.
    version: String,
    note: String,
    /// The other versions' addresses and labels.
    others: Vec<(String, String)>,
    sections: Vec<Section>,
    languages: Vec<LangLink>,
}

async fn page(Query(query): Query<HashMap<String, String>>, headers: HeaderMap) -> Result<Response, Problem> {
    let lang = query
        .get("lang")
        .and_then(|l| Lang::parse(l))
        .unwrap_or_else(|| accept_language(headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok())));
    let tr = Translator::new(lang, DigitSystem::Latn);
    // FR-011: the newest version by default; version 1 stays readable.
    let asked = query.get("version").map(String::as_str);
    let (status, version, note) = match asked {
        None | Some("6") => (StatusCode::OK, Some(6), tr.t("privacy-v6-changes")),
        Some("5") => (StatusCode::OK, Some(5), tr.t("privacy-v5-ended")),
        Some("4") => (StatusCode::OK, Some(4), tr.t("privacy-v4-ended")),
        Some("3") => (StatusCode::OK, Some(3), tr.t("privacy-v3-ended")),
        Some("2") => (StatusCode::OK, Some(2), tr.t("privacy-v2-ended")),
        Some("1") => (StatusCode::OK, Some(1), tr.t("privacy-v1-ended")),
        Some(_) => (StatusCode::NOT_FOUND, None, tr.t("privacy-unknown")),
    };
    let text = |key: String| match version {
        Some(6) if V6.contains(&key.as_str()) => tr.t(&format!("privacy-v6-{key}")),
        Some(5..) if V5.contains(&key.as_str()) => tr.t(&format!("privacy-v5-{key}")),
        Some(4..) if V4.contains(&key.as_str()) => tr.t(&format!("privacy-v4-{key}")),
        Some(3..) if V3.contains(&key.as_str()) => tr.t(&format!("privacy-v3-{key}")),
        Some(2..) if V2.contains(&key.as_str()) => tr.t(&format!("privacy-v2-{key}")),
        _ => tr.t(&format!("privacy-{key}")),
    };
    let sections = version.map_or_else(Vec::new, |version| {
        SECTIONS
            .iter()
            .map(|&(n, items)| {
                // Version 2 adds the technical logs to what is collected.
                let items = if version >= 2 && n == 2 { items + 1 } else { items };
                Section {
                    title: text(format!("s{n}-title")),
                    text: text(format!("s{n}-p1")),
                    items: (1..=items).map(|i| text(format!("s{n}-li{i}"))).collect(),
                }
            })
            .collect()
    });
    let suffix = match version {
        Some(v @ (1..=5)) => format!("&version={v}"),
        _ => String::new(),
    };
    let languages = Lang::ALL
        .into_iter()
        .map(|l| LangLink {
            href: format!("/privacy?lang={}{suffix}", l.code()),
            label: tr.t(&format!("language-{}", l.code())),
            current: l == lang,
        })
        .collect();
    let mut others = Vec::new();
    if version != Some(6) {
        others.push((format!("/privacy?lang={}", lang.code()), tr.t("privacy-current-link")));
    }
    for (v, label) in [(5, "privacy-v5-link"), (4, "privacy-v4-link"), (3, "privacy-v3-link"), (2, "privacy-v2-link"), (1, "privacy-v1-link")] {
        if version.is_some_and(|shown| shown > v) {
            others.push((format!("/privacy?lang={}&version={v}", lang.code()), tr.t(label)));
        }
    }
    let version = version.map_or_else(String::new, |v| {
        tr.t(match v {
            6 => "privacy-v6-version",
            5 => "privacy-v5-version",
            4 => "privacy-v4-version",
            3 => "privacy-v3-version",
            2 => "privacy-v2-version",
            _ => "privacy-version",
        })
    });
    let page = PrivacyPage { layout: layout_public(tr.clone(), tr.t("privacy-title")), tr, version, note, others, sections, languages };
    render(status, &page, &headers)
}
