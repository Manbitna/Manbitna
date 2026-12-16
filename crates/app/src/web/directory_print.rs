//! Audited, bounded print batches for school office directories (018 FR-004–FR-006).

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use db::audit::{AuditEvent, audit};
use db::context::Request;
use i18n::Translator;
use serde_json::{Value, json};

use crate::auth::Auth;
use crate::http::Problem;
use crate::layout::Layout;
use crate::page::{Shell, translator_for_actor};
use crate::web::{no_store, render};

pub(crate) const BATCH_SIZE: i64 = db::search::MAX_PAGE_SIZE;

#[derive(Template)]
#[template(path = "directory_print.html")]
struct Document {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    title: String,
    school: String,
    back_href: String,
    action: String,
    filters: Vec<(&'static str, String)>,
    next: Option<String>,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    cards: Option<Vec<Card>>,
}

pub(crate) struct Card {
    name: String,
    number: String,
    birth_date: String,
    image: String,
    photo: Option<String>,
    female: bool,
}

impl Card {
    pub fn new(
        name: String,
        number: String,
        birth_date: String,
        code: &str,
        photo: Option<String>,
        female: bool,
    ) -> Result<Self, qrcodegen::DataTooLong> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use std::fmt::Write as _;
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
        Ok(Self {
            name,
            number,
            birth_date,
            image,
            photo,
            female,
        })
    }
}

pub(crate) struct Batch {
    pub kind: &'static str,
    pub title_key: &'static str,
    pub directory: String,
    pub filters: Vec<(&'static str, String)>,
    pub next: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub cards: Option<Vec<Card>>,
}

pub(crate) async fn prepare(
    req: Request<'_>,
    auth: &Auth,
    batch: Batch,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let title = tr.t(batch.title_key);
    let (_, layout, shell) = crate::web::students::common::chrome(&req, auth, &title).await?;
    let filters = batch
        .filters
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{key}={}", crate::forms::url_encode(value)))
        .collect::<Vec<_>>()
        .join("&");
    let back_href = if filters.is_empty() {
        batch.directory.clone()
    } else {
        format!("{}?{filters}", batch.directory)
    };
    let count = batch.cards.as_ref().map_or(batch.rows.len(), Vec::len);
    let action = if batch.cards.is_some() {
        "print-cards"
    } else {
        "print"
    };
    let event = AuditEvent::new("directory.printed", "school", actor.school_id)
        .change("directory", Value::Null, json!(batch.kind))
        .change("rows", Value::Null, json!(count));
    let doc = Document {
        layout,
        shell,
        tr,
        title,
        school: crate::page::display_name(
            Some(&actor.school.name_ar),
            actor.school.name_latin.as_deref(),
        ),
        back_href,
        action: format!("{}/{action}", batch.directory),
        filters: batch.filters,
        next: batch.next,
        columns: batch.columns,
        rows: batch.rows,
        cards: batch.cards,
    };
    let response = render(StatusCode::OK, &doc, &HeaderMap::new())?;
    audit(&req.tx, &req, req.request_id, &event)
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(response))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use db::context::{Actor, SchoolContext};
    use domain::{Permission, Role};
    use uuid::Uuid;
    fn school() -> SchoolContext {
        SchoolContext {
            slug: "x".into(),
            status: "active".into(),
            name_ar: "مدرسة".into(),
            name_latin: None,
            timezone: "Africa/Algiers".into(),
            today: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            currency: "DZD".into(),
            currency_minor_units: 2,
            weekend_days: vec![5, 6],
            digit_system: "latn".into(),
            month_names: "maghreb".into(),
            calendar_display: "gregorian".into(),
            default_language: "ar".into(),
            enabled_languages: vec!["ar".into()],
            attendance_mode: "daily".into(),
            phone_region: "DZ".into(),
            palette_id: "sidr".into(),
            typeface: "readex_pro".into(),
            logo_object_key: None,
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        }
    }

    fn actor(role: Role) -> Actor {
        Actor {
            session_id: Uuid::nil(),
            account_id: Uuid::nil(),
            membership_id: Uuid::nil(),
            person_id: Uuid::nil(),
            school_id: Uuid::nil(),
            role,
            permissions: Vec::<Permission>::new(),
            person_name_ar: None,
            person_name_latin: None,
            account_email: String::new(),
            preferred_language: None,
            appearance: "system".into(),
            form_of_address: None,
            school: school(),
        }
    }

    #[test]
    fn preview_preserves_shell_brand_and_continuation() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);

        for logo in [None, Some("school-logo".to_string())] {
            let mut a = actor(Role::Director);
            a.school.logo_object_key = logo.clone();
            let document = Document {
                layout: Layout::arabic("المعلمون", String::new(), tr.t("skip-to-content")),
                shell: Shell::new(&a, tr, &[], None),
                tr,
                title: tr.t("teachers-directory-title"),
                school: "مدرسة السدر".into(),
                cards: None,
                back_href: "/staff".into(),
                action: "/staff/print".into(),
                filters: vec![("q", "أمينة".into())],
                next: Some("100".into()),
                columns: vec![tr.t("ui-col-name")],
                rows: vec![vec!["أمينة بوزيد".into()]],
            };
            let html = document.render().unwrap();
            assert!(html.contains("dir=\"rtl\""));
            assert!(html.contains("app-rail"));
            assert!(html.contains("مدرسة السدر"));
            assert!(html.contains("<td><bdi>أمينة بوزيد</bdi></td>"));
            assert!(html.contains("name=\"q\" value=\"أمينة\""));
            assert!(html.contains("name=\"cursor\" value=\"100\""));
            if logo.is_some() {
                assert!(html.contains("/logos/school-logo"));
            } else {
                assert!(html.contains("data-kind=\"school\""));
            }
        }
    }

    #[test]
    fn student_cards_use_sidr_for_boys_and_rumman_for_girls() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        let mut a = actor(Role::Director);
        a.school.palette_id = "nour".into();
        let document = Document {
            layout: Layout::arabic("البطاقات", String::new(), tr.t("skip-to-content")),
            shell: Shell::new(&a, tr, &[], None),
            tr,
            title: tr.t("attendance-cards-print"),
            school: "مدرسة النور".into(),
            cards: Some(vec![
                Card::new(
                    "عمر".into(),
                    "S-1".into(),
                    "2015-01-01".into(),
                    "code-1",
                    None,
                    false,
                )
                .unwrap(),
                Card::new(
                    "مريم".into(),
                    "S-2".into(),
                    "2015-02-02".into(),
                    "code-2",
                    None,
                    true,
                )
                .unwrap(),
            ]),
            back_href: "/students".into(),
            action: "/students/print-cards".into(),
            filters: vec![],
            next: None,
            columns: vec![],
            rows: vec![],
        };
        let html = document.render().unwrap();
        assert!(!html.contains("card-design"));
        assert!(html.contains("<article class=\"student-card\" data-pal=\"sidr\">"));
        assert!(html.contains("<article class=\"student-card\" data-pal=\"rumman\">"));
    }
}
