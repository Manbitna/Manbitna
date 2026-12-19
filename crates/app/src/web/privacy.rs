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

/// FR-005: the sections in order, and the list items of each (paragraphs are `p1`).
const SECTIONS: [(u8, u8); 13] = [(1, 0), (2, 9), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 0), (12, 0), (13, 0)];

pub fn routes() -> Router<Config> {
    Router::new().route("/privacy", get(page))
}

pub struct Section {
    pub title: String,
    pub text: String,
    pub items: Vec<String>,
}

pub struct LangLink {
    pub href: &'static str,
    pub label: String,
    pub current: bool,
}

#[derive(Template)]
#[template(path = "pages/privacy.html")]
struct PrivacyPage {
    layout: Layout,
    tr: Translator,
    sections: Vec<Section>,
    languages: Vec<LangLink>,
}

async fn page(Query(query): Query<HashMap<String, String>>, headers: HeaderMap) -> Result<Response, Problem> {
    let lang = query
        .get("lang")
        .and_then(|l| Lang::parse(l))
        .unwrap_or_else(|| accept_language(headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok())));
    let tr = Translator::new(lang, DigitSystem::Latn);
    let sections = SECTIONS
        .iter()
        .map(|&(n, items)| Section {
            title: tr.t(&format!("privacy-s{n}-title")),
            text: tr.t(&format!("privacy-s{n}-p1")),
            items: (1..=items).map(|i| tr.t(&format!("privacy-s{n}-li{i}"))).collect(),
        })
        .collect();
    let languages = Lang::ALL
        .into_iter()
        .map(|l| LangLink {
            href: match l {
                Lang::Ar => "/privacy?lang=ar",
                Lang::Fr => "/privacy?lang=fr",
                Lang::En => "/privacy?lang=en",
            },
            label: tr.t(&format!("language-{}", l.code())),
            current: l == lang,
        })
        .collect();
    let page = PrivacyPage { layout: layout_public(tr.clone(), tr.t("privacy-title")), tr, sections, languages };
    render(StatusCode::OK, &page, &headers)
}
