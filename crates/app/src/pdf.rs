//! Printable documents as PDFs (feature 045): the renderer port, the letterhead every document
//! shares, and the answer. The HTML is self-contained (fonts and images inline), so the renderer
//! loads nothing and runs no script.

use std::sync::OnceLock;

use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use db::context::Request;

use crate::auth::Auth;
use crate::http::{BoxFuture, Problem, ProblemCode};
use crate::page::display_name;
use crate::render::SchoolFormat;
use crate::services::Services;

#[derive(Debug)]
pub enum PdfError {
    /// Out of allowance or rate limited: the person tries again.
    Busy,
    Failed(String),
}

pub struct Rendered {
    pub bytes: Vec<u8>,
    pub browser_ms: u32,
}

pub trait PdfRenderer: Send + Sync {
    fn render<'a>(&'a self, html: &'a str) -> BoxFuture<'a, Result<Rendered, PdfError>>;
}

/// The tests' renderer: the HTML behind a PDF marker, so they can read what would be printed.
#[derive(Default)]
pub struct FakePdf;

impl PdfRenderer for FakePdf {
    fn render<'a>(&'a self, html: &'a str) -> BoxFuture<'a, Result<Rendered, PdfError>> {
        Box::pin(async move { Ok(Rendered { bytes: format!("%PDF-fake\n{html}").into_bytes(), browser_ms: 5 }) })
    }
}

/// Shared receipt stylesheet embedded directly into the receipt PDF document.
pub(crate) const RECEIPT_CSS: &str = include_str!("../../../static/css/receipt.css");

/// The product's fonts as CSS, built once per isolate.
pub(crate) fn fonts() -> &'static str {
    static FONTS: OnceLock<String> = OnceLock::new();
    FONTS.get_or_init(|| {
        let face = |family: &str, weight: &str, bytes: &[u8]| {
            format!("@font-face{{font-family:'{family}';font-weight:{weight};src:url(data:font/woff2;base64,{})}}", STANDARD.encode(bytes))
        };
        [
            face("Noto Kufi Arabic", "400 700", include_bytes!("../../../static/fonts/noto-kufi-arabic.woff2")),
            face("IBM Plex Sans Arabic", "400", include_bytes!("../../../static/fonts/plex-arabic-400.woff2")),
            face("IBM Plex Sans Arabic", "600 700", include_bytes!("../../../static/fonts/plex-arabic-600.woff2")),
        ]
        .concat()
    })
}

/// A value inside a CSS string: everything that could close the string or the style element is
/// written as a CSS escape.
pub fn css_string(value: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c == '"' || c == '\\' || c == '<' || c == '>' || c == '&' || c.is_control() {
            let _ = write!(out, "\\{:x} ", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
}

/// What every document's `print/base.html` needs.
pub struct Head {
    pub lang: &'static str,
    pub dir: &'static str,
    /// The physical side where a line starts and ends: page margin boxes have no logical names.
    pub start: &'static str,
    pub end: &'static str,
    pub school: String,
    pub contact: String,
    /// `data:` URI of the school's logo; empty draws the school mark.
    pub logo: String,
    pub main: &'static str,
    pub second: &'static str,
    pub second_ui: &'static str,
    pub fonts: &'static str,
    /// Already escaped for a CSS string.
    pub running_school: String,
    pub footer: String,
    pub page_word: String,
    /// The `counter()` style of the school's digits.
    pub digits: &'static str,
}

/// Who printed and when, as a CSS string, in the words of `key`.
pub fn footer(actor: &db::context::Actor, tr: i18n::Translator, key: &str) -> String {
    let person = display_name(actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
    css_string(&tr.t_args(key, &i18n::Args::new().str("name", &person).str("at", &SchoolFormat::new(&actor.school, tr).datetime(chrono::Utc::now()))))
}

/// The school's letterhead and the footer naming who printed and when.
pub async fn head(req: &Request<'_>, services: &Services) -> Head {
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let school = display_name(Some(&actor.school.name_ar), actor.school.name_latin.as_deref());
    let palette = design::palette(&actor.school.palette_id).unwrap_or(&design::PALETTES[0]);
    let contact = [actor.school.contact_address.as_deref(), actor.school.contact_phone.as_deref()]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    Head {
        lang: tr.lang.code(),
        dir: tr.lang.dir(),
        start: if tr.lang.dir() == "rtl" { "right" } else { "left" },
        end: if tr.lang.dir() == "rtl" { "left" } else { "right" },
        logo: logo_data(services, actor.school_id, actor.school.logo_object_key.as_deref()).await,
        running_school: css_string(&school),
        school,
        contact,
        main: palette.light.main,
        second: palette.light.second,
        second_ui: palette.light.second_ui,
        fonts: fonts(),
        footer: footer(actor, tr, "pdf-footer"),
        page_word: css_string(&tr.t("pdf-page")),
        digits: if matches!(fmt.digits, arabic::digits::DigitSystem::Latn) { "decimal" } else { "arabic-indic" },
    }
}

/// The logo as a `data:` URI; a missing or foreign key leaves it out.
pub async fn logo_data(services: &Services, school: uuid::Uuid, key: Option<&str>) -> String {
    let Some(key) = key.filter(|k| k.starts_with(&format!("{school}-"))) else { return String::new() };
    let Some(kind) = crate::school::parse_logo_key(key) else { return String::new() };
    match services.logos.get(key).await {
        Ok(Some(object)) => format!("data:{};base64,{}", kind.content_type(), STANDARD.encode(object.bytes)),
        _ => String::new(),
    }
}

/// Call before writing anything that records a print: a refused render rolls back to here.
pub async fn mark(req: &Request<'_>) -> Result<(), db::tokio_postgres::Error> {
    req.tx.batch_execute("SAVEPOINT printing").await
}

/// Renders and counts the browser time in the request's transaction. The caller then audits and
/// commits, so a document is recorded only when it exists (FR-007).
pub async fn render(req: &Request<'_>, services: &Services, html: &str) -> Result<Vec<u8>, PdfError> {
    let done = services.pdf.render(html).await?;
    db::usage::record_pdf_usage(&req.tx, i64::from(done.browser_ms), false)
        .await
        .map_err(|e| PdfError::Failed(e.to_string()))?;
    crate::obs::biz(crate::obs::BizEvent::PdfPrinted, None, 1);
    Ok(done.bytes)
}

/// The refusal of a document that could not be built. A busy renderer is counted and committed:
/// a caller that wrote before rendering calls [`mark`] first and [`undo`] before this.
pub async fn refuse(auth: &Auth, req: Request<'_>, error: PdfError) -> Problem {
    match error {
        PdfError::Failed(cause) => auth.internal(cause),
        PdfError::Busy => {
            if let Err(e) = db::usage::record_pdf_usage(&req.tx, 0, true).await {
                return auth.internal(e);
            }
            if let Err(e) = req.commit().await {
                return auth.internal(e);
            }
            let mut problem = auth.problem(ProblemCode::RateLimited).with_page_body("pdf-busy");
            problem.retry_after = Some(10);
            problem
        }
    }
}

pub async fn undo(req: &Request<'_>) -> Result<(), db::tokio_postgres::Error> {
    req.tx.batch_execute("ROLLBACK TO SAVEPOINT printing").await
}

/// The PDF itself: shown in the browser's viewer, never stored (FR-005).
pub fn file(bytes: Vec<u8>, name: &str) -> Response {
    let disposition = HeaderValue::from_str(&format!("inline; filename=\"{name}.pdf\"")).unwrap_or(HeaderValue::from_static("inline"));
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/pdf")),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    )
        .into_response()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_leave_its_css_string() {
        let escaped = css_string("a\"b\\c</style>\n");
        assert!(!escaped.contains('"') && !escaped.contains('<') && !escaped.contains('\n'));
        assert_eq!(css_string("أمين"), "أمين");
    }
}
