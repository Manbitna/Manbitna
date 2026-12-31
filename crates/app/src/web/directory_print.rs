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
use crate::render::SchoolFormat;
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
    numeric: Vec<usize>,
    days: Vec<(usize, String)>,
    rows: Vec<Vec<String>>,
    total: Vec<String>,
    heading: String,
    more: Vec<Part>,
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
    filters: Vec<(String, String)>,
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

/// A further table of the same document, under its own heading.
#[derive(Default)]
pub(crate) struct Part {
    pub heading: String,
    pub columns: Vec<String>,
    pub numeric: Vec<usize>,
    pub rows: Vec<Vec<String>>,
    pub total: Vec<String>,
}

/// A list as a document (018, 046 FR-023, FR-024).
#[derive(Default)]
pub(crate) struct Table {
    pub kind: &'static str,
    pub title_key: &'static str,
    /// The heading typed for this document (056 FR-019); empty for the list's own.
    pub title: String,
    /// View, filters, search, order and count, under the title ([`crate::data_view::ListState::chips`]).
    pub chips: Vec<String>,
    pub columns: Vec<String>,
    /// The indexes of the columns of numbers and amounts: lined up on the right.
    pub numeric: Vec<usize>,
    /// `(row index, day)`: a heading above that row.
    pub days: Vec<(usize, String)>,
    pub rows: Vec<Vec<String>>,
    /// The total line of a money list, one cell per column; empty for none.
    pub total: Vec<String>,
    /// The heading of the first table, when `more` has others.
    pub heading: String,
    pub more: Vec<Part>,
    /// The names of the filters in use, for the audit entry. Never their values or the search.
    pub filters: Vec<String>,
    /// Whether these are the selected rows only.
    pub selected: bool,
    pub truncated: bool,
    /// Handed to a family: the footer says who printed it, not that it is internal (045 FR-002).
    pub for_family: bool,
}

/// The heading a print asks for (056 FR-019): trimmed, at most 120 characters. Never audited.
pub(crate) fn typed_title(form: &crate::forms::Form) -> String {
    form.text("title").chars().take(120).collect()
}

/// What the audit entry of a print says (046 FR-027).
struct Printed {
    kind: &'static str,
    filters: Vec<String>,
    selected: bool,
    rows: usize,
}

async fn finish(req: Request<'_>, auth: &Auth, services: &Services, html: String, printed: Printed, file: &str) -> Result<Response, Problem> {
    let bytes = match pdf::render(&req, services, &html).await {
        Ok(bytes) => bytes,
        Err(error) => return Err(pdf::refuse(auth, req, error).await),
    };
    let event = AuditEvent::new("directory.printed", "school", req.actor.school_id)
        .change("directory", Value::Null, json!(printed.kind))
        .change("filters", Value::Null, json!(printed.filters))
        .change("selected", Value::Null, json!(printed.selected))
        .change("rows", Value::Null, json!(printed.rows));
    audit(&req.tx, &req, req.request_id, &event).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(pdf::file(bytes, file))
}

/// The product's own mark in place of a school's letterhead, for the operator console (046 FR-028).
pub(crate) fn operator_head(mut head: Head) -> Head {
    head.school = "منبتنا · Manbitna".to_string();
    head.running_school = head.school.clone();
    head.contact.clear();
    head.logo.clear();
    head
}

/// A table document outside any school (the operator console, the account page): the product's mark,
/// its default palette and its name in the footer.
pub(crate) fn product_document(tr: i18n::Translator, fmt: &SchoolFormat, table: Table) -> askama::Result<String> {
    let rtl = tr.lang.dir() == "rtl";
    let palette = &design::PALETTES[0];
    let footer = tr.t_args("pdf-footer", &i18n::Args::new().str("name", "Manbitna").str("at", fmt.datetime(chrono::Utc::now())));
    let head = operator_head(Head {
        lang: tr.lang.code(),
        dir: tr.lang.dir(),
        start: if rtl { "right" } else { "left" },
        end: if rtl { "left" } else { "right" },
        school: String::new(),
        contact: String::new(),
        logo: String::new(),
        main: palette.light.main,
        second: palette.light.second,
        second_ui: palette.light.second_ui,
        fonts: pdf::fonts(),
        running_school: String::new(),
        footer: pdf::css_string(&footer),
        page_word: pdf::css_string(&tr.t("pdf-page")),
        digits: if matches!(fmt.digits, arabic::digits::DigitSystem::Latn) { "decimal" } else { "arabic-indic" },
    });
    document(head, tr, |n| fmt.digits(n), table)
}

/// The HTML of a table document under `head`.
pub(crate) fn document(head: Head, tr: i18n::Translator, digits: impl Fn(&str) -> String, table: Table) -> askama::Result<String> {
    let note = if table.truncated {
        tr.t_args("pdf-truncated", &i18n::Args::new().str("count", digits(&table.rows.len().to_string())))
    } else {
        String::new()
    };
    TableDoc {
        head,
        title: if table.title.is_empty() { tr.t(table.title_key) } else { table.title },
        chips: table.chips,
        columns: table.columns,
        numeric: table.numeric,
        days: table.days,
        rows: table.rows,
        total: table.total,
        heading: table.heading,
        more: table.more,
        empty: tr.t("directory-print-empty"),
        note,
    }
    .render()
}

pub(crate) async fn table(req: Request<'_>, auth: &Auth, services: &Services, mut table: Table) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    let printed = Printed { kind: table.kind, filters: std::mem::take(&mut table.filters), selected: table.selected, rows: table.rows.len() + table.more.iter().map(|p| p.rows.len()).sum::<usize>() };
    let mut head = pdf::head(&req, services).await;
    if table.for_family {
        head.footer = pdf::footer(&req.actor, tr, "pdf-footer-family");
    }
    let html = document(head, tr, |n| fmt.digits(n), table).map_err(|e| auth.internal(e))?;
    let file = printed.kind;
    finish(req, auth, services, html, printed, file).await
}

pub(crate) async fn cards(req: Request<'_>, auth: &Auth, services: &Services, cards: Vec<Card>, selected: bool) -> Result<Response, Problem> {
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
    let printed = Printed { kind: "student_cards", filters: Vec::new(), selected, rows: count };
    finish(req, auth, services, html, printed, "student-cards").await
}

/// The page offering one PDF per batch of `total` cards. Nothing is built, so nothing is recorded.
/// `filters` are the fields each batch posts again.
pub(crate) async fn batches(req: Request<'_>, auth: &Auth, directory: &str, back_href: &str, filters: Vec<(String, String)>, total: usize) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    let title = tr.t("attendance-cards-print");
    let (_, layout, shell) = crate::web::students::common::chrome(&req, auth, &title).await?;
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
        back_href: back_href.to_string(),
        filters,
        batches,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
