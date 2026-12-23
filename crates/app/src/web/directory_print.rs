//! Office directories and student cards as PDFs (018 FR-004 to FR-006, 020, 045).

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use db::audit::{AuditEvent, audit};
use db::context::Request;
use serde_json::{Value, json};

use crate::auth::Auth;
use crate::http::Problem;
use crate::layout::Layout;
use crate::page::{Shell, translator_for_actor};
use crate::pdf::{self, Head};
use crate::services::Services;
use crate::web::{no_store, render};

/// The most rows of one directory PDF.
pub(crate) const MAX_ROWS: usize = 1000;
/// The most cards of one PDF: three A4 pages, and their photos within the Worker's 50 subrequests.
pub(crate) const CARD_BATCH: usize = 30;

#[derive(Template)]
#[template(path = "print/table.html")]
struct TableDoc {
    head: Head,
    title: String,
    chips: Vec<String>,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    empty: String,
    note: String,
}

#[derive(Template)]
#[template(path = "print/cards.html")]
struct CardsDoc {
    head: Head,
    title: String,
    label: String,
    birth_label: String,
    number_label: String,
    empty: String,
    cards: Vec<Card>,
}

#[derive(Template)]
#[template(path = "print/batches.html")]
struct BatchesPage {
    layout: Layout,
    shell: Shell,
    tr: i18n::Translator,
    title: String,
    action: String,
    back_href: String,
    filters: Vec<(&'static str, String)>,
    batches: Vec<(usize, String)>,
}

pub(crate) struct Card {
    name: String,
    number: String,
    birth_date: String,
    image: String,
    photo: Option<String>,
    main: &'static str,
    second: &'static str,
    initial: String,
}

impl Card {
    pub fn new(name: String, number: String, birth_date: String, code: &str, photo: Option<String>, female: bool) -> Result<Self, qrcodegen::DataTooLong> {
        use std::fmt::Write as _;
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let qr = crate::check_in::card_qr(code)?;
        let dimension = qr.size() + 8;
        let mut svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {dimension} {dimension}' shape-rendering='crispEdges'><rect width='100%' height='100%' fill='white'/><path d='"
        );
        for y in 0..qr.size() {
            for x in 0..qr.size() {
                if qr.get_module(x, y) {
                    let _ = write!(svg, "M{} {}h1v1h-1z", x + 4, y + 4);
                }
            }
        }
        svg.push_str("'/></svg>");
        let image = format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg));
        let palette = design::palette(if female { "rumman" } else { "sidr" }).unwrap_or(&design::PALETTES[0]);
        let initial = name.chars().next().map(String::from).unwrap_or_default();
        Ok(Self { name, number, birth_date, image, photo, main: palette.light.main, second: palette.light.second, initial })
    }
}

pub(crate) struct Table {
    pub kind: &'static str,
    pub title_key: &'static str,
    /// The search text in use, shown as a chip.
    pub filter: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}

async fn finish(req: Request<'_>, auth: &Auth, services: &Services, html: String, kind: &'static str, count: usize, file: &str) -> Result<Response, Problem> {
    let bytes = match pdf::render(&req, services, &html).await {
        Ok(bytes) => bytes,
        Err(error) => return Err(pdf::refuse(auth, req, error).await),
    };
    let event = AuditEvent::new("directory.printed", "school", req.actor.school_id)
        .change("directory", Value::Null, json!(kind))
        .change("rows", Value::Null, json!(count));
    audit(&req.tx, &req, req.request_id, &event).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(pdf::file(bytes, file))
}

pub(crate) async fn table(req: Request<'_>, auth: &Auth, services: &Services, table: Table) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    let chips = (!table.filter.trim().is_empty()).then(|| format!("{}: {}", tr.t("pdf-filtered"), table.filter.trim())).into_iter().collect();
    let count = table.rows.len();
    let note = if table.truncated {
        tr.t_args("pdf-truncated", &i18n::Args::new().str("count", fmt.digits(&count.to_string())))
    } else {
        String::new()
    };
    let doc = TableDoc {
        head: pdf::head(&req, services).await,
        title: tr.t(table.title_key),
        chips,
        columns: table.columns,
        rows: table.rows,
        empty: tr.t("directory-print-empty"),
        note,
    };
    let html = doc.render().map_err(|e| auth.internal(e))?;
    finish(req, auth, services, html, table.kind, count, table.kind).await
}

pub(crate) async fn cards(req: Request<'_>, auth: &Auth, services: &Services, cards: Vec<Card>) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let count = cards.len();
    let doc = CardsDoc {
        head: pdf::head(&req, services).await,
        title: tr.t("attendance-cards-print"),
        label: tr.t("attendance-card-label"),
        birth_label: tr.t("students-detail-dob"),
        number_label: tr.t("ui-col-id"),
        empty: tr.t("directory-print-empty"),
        cards,
    };
    let html = doc.render().map_err(|e| auth.internal(e))?;
    finish(req, auth, services, html, "student_cards", count, "student-cards").await
}

/// The page offering one PDF per batch of `total` cards. Nothing is built, so nothing is recorded.
pub(crate) async fn batches(req: Request<'_>, auth: &Auth, directory: &str, filters: Vec<(&'static str, String)>, total: usize) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    let title = tr.t("attendance-cards-print");
    let (_, layout, shell) = crate::web::students::common::chrome(&req, auth, &title).await?;
    let query = filters
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{key}={}", crate::forms::url_encode(value)))
        .collect::<Vec<_>>()
        .join("&");
    let batches = (0..total.div_ceil(CARD_BATCH))
        .map(|i| {
            let range = format!("{} - {}", i * CARD_BATCH + 1, ((i + 1) * CARD_BATCH).min(total));
            (i + 1, format!("{} {}", tr.t("pdf-cards-batch"), fmt.digits(&range)))
        })
        .collect();
    let page = BatchesPage {
        layout,
        shell,
        tr,
        title,
        action: format!("{directory}/print-cards"),
        back_href: if query.is_empty() { directory.to_string() } else { format!("{directory}?{query}") },
        filters,
        batches,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
