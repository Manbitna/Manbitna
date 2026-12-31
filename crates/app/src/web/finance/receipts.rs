//! A receipt on the finance desk (006 receipts milestone; FR-008, FR-009, FR-011; research R16, R17).
//!
//! - `GET receipts/{id}`: the receipt on screen as a copy. Records nothing.
//! - `POST receipts/{id}/print`: records the desk print and answers its PDF (045): the guardian's
//!   sheet with the school's copy under it. The first print of a receipt issued with its payment is
//!   the original; every other is a copy. Nothing is recorded when no PDF could be built.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::tuition::receipts::{self, PrintKind};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::{base, guard};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::pdf;
use crate::page::{Shell, layout_for_actor, translator_for_actor};
use crate::services::Services;
use crate::tuition::receipt::{ReceiptView, SheetView, view};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    let p = "/s/{slug}/{role}/finance/tuition";
    Router::new()
        .route(&format!("{p}/receipts/{{id}}"), get(show))
        .route(&format!("{p}/receipts/{{id}}/print"), post(print))
}

type Ids = Path<(String, String, Uuid)>;

#[derive(Template)]
#[template(path = "finance/receipt.html")]
struct Page {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    views: Vec<ReceiptView>,
    /// The desk's print form posts here; a payer's link fetches this address.
    print_href: String,
    print_posts: bool,
    back_href: String,
}

#[derive(Template)]
#[template(path = "print/receipt.html")]
struct Document<'a> {
    head: pdf::Head,
    receipt_css: &'static str,
    title: String,
    pages: Vec<DocumentPage<'a>>,
}

struct DocumentPage<'a> {
    v: &'a ReceiptView,
    sheet: &'a SheetView,
    /// One mark per half of the page; the guardian's sheet has none.
    copies: Vec<String>,
}

/// The receipt page of `views`, for the desk and for the payer.
pub(crate) async fn respond_many(auth: &Auth, req: &db::context::Request<'_>, views: Vec<ReceiptView>, back_href: String, print_href: String, print_posts: bool) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let title = views.first().map(|v| v.title.clone()).unwrap_or_default();
    let page = Page {
        layout: layout_for_actor(&req.actor, tr, title),
        shell: Shell::new(&req.actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        tr,
        views,
        print_href,
        print_posts,
        back_href,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The receipts as a PDF; the caller wrote its records after [`pdf::mark`] and commits after this.
pub(crate) async fn document(auth: &Auth, req: db::context::Request<'_>, services: &Services, views: Vec<ReceiptView>, school_copy: bool) -> Result<Response, Problem> {
    let mut head = pdf::head(&req, services).await;
    // The logo as issued, like every other identity of the receipt.
    let key = views.first().and_then(|v| v.logo_url.strip_prefix("/logos/"));
    head.logo = pdf::logo_data(services, req.actor.school_id, key).await;
    let tr = translator_for_actor(&req.actor);
    let pages = views
        .iter()
        .flat_map(|v| v.sheets.iter().map(move |sheet| (v, sheet)))
        .map(|(v, sheet)| {
            let mut copies = vec![String::new()];
            if school_copy {
                copies.push(tr.t("pdf-receipt-school-copy"));
            }
            DocumentPage { v, sheet, copies }
        })
        .collect();
    let title = views.first().map(|v| v.title.clone()).unwrap_or_default();
    let html = Document { head, receipt_css: pdf::RECEIPT_CSS, title, pages }.render().map_err(|e| auth.internal(e))?;
    let bytes = match pdf::render(&req, services, &html).await {
        Ok(bytes) => bytes,
        Err(error) => {
            pdf::undo(&req).await.map_err(|e| auth.internal(e))?;
            return Err(pdf::refuse(auth, req, error).await);
        }
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(pdf::file(bytes, "receipt"))
}

/// The payer account the receipt belongs to, for the back link.
async fn account_href(req: &db::context::Request<'_>, auth: &Auth, id: Uuid) -> Result<String, Problem> {
    let payer: Option<Uuid> = req
        .tx
        .query_typed("SELECT p.payer_guardian_id FROM receipts r JOIN payments p ON p.id = r.payment_id WHERE r.id = $1", &[(&id, db::tokio_postgres::types::Type::UUID)])
        .await
        .map_err(|e| auth.internal(e))?
        .first()
        .map(|r| r.get(0));
    let b = base(&req.actor);
    Ok(payer.map_or_else(|| b.clone(), |p| format!("{b}/payers/{p}")))
}

async fn show(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Ids, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewReceipt)?;
    let back = account_href(&req, &auth, id).await?;
    let all = q.get("all").is_some_and(|v| v == "1");
    let action = if all {
        format!("{}/receipts/{id}/print?all=1", base(&req.actor))
    } else {
        format!("{}/receipts/{id}/print", base(&req.actor))
    };
    if all {
        let ids = receipts::sibling_ids(&req.tx, id).await.map_err(|e| auth.internal(e))?;
        if ids.is_empty() {
            return Err(auth.problem(ProblemCode::NotFound));
        }
        let mut views = Vec::with_capacity(ids.len());
        for rid in ids {
            if let Some(r) = receipts::receipt(&req.tx, rid).await.map_err(|e| auth.internal(e))? {
                views.push(view(&r, &req.actor.school, true));
            }
        }
        if views.is_empty() {
            return Err(auth.problem(ProblemCode::NotFound));
        }
        return respond_many(&auth, &req, views, back, action, true).await;
    }
    let receipt = receipts::receipt(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let views = vec![view(&receipt, &req.actor.school, true)];
    respond_many(&auth, &req, views, back, action, true).await
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use db::context::SchoolContext;
    use db::tuition::receipts::{Receipt, ReceiptLine};
    use serde_json::json;

    use super::*;

    fn test_head() -> pdf::Head {
        let p = &design::PALETTES[0];
        pdf::Head {
            lang: "ar",
            dir: "rtl",
            start: "right",
            end: "left",
            school: "مدرسة السدر".into(),
            contact: String::new(),
            logo: String::new(),
            main: p.light.main,
            second: p.light.second,
            second_ui: p.light.second_ui,
            fonts: "",
            running_school: "مدرسة السدر".into(),
            footer: String::new(),
            page_word: "صفحة".into(),
            digits: "decimal",
        }
    }

    fn test_school() -> SchoolContext {
        SchoolContext {
            slug: "sidr".into(),
            status: "active".into(),
            name_ar: "مدرسة السدر".into(),
            name_latin: None,
            timezone: "Africa/Algiers".into(),
            today: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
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

    fn test_receipt(lines: Vec<ReceiptLine>, reference: Option<&str>, amount: i64) -> Receipt {
        Receipt {
            id: Uuid::nil(),
            payment_id: Uuid::nil(),
            number: 4,
            payer_name: "كريم بن علي".into(),
            credit_amount: if lines.is_empty() { amount } else { 0 },
            backfilled: false,
            issued_at: chrono::Utc::now(),
            identity: json!({
                "name_ar": "مدرسة السدر",
                "address": "حي الأمل، الجزائر",
                "digit_system": "latn",
                "month_names": "maghreb",
                "currency": "DZD",
                "currency_minor_units": 2,
                "language": "ar",
                "legal_identifiers": []
            }),
            received_on: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            method: "cash".into(),
            reference: reference.map(str::to_string),
            amount,
            reversed_on: None,
            replacement_number: None,
            lines,
        }
    }

    #[test]
    fn pdf_uses_unified_layout_for_monthly_tuition_and_two_up_copy() {
        let r = test_receipt(
            vec![ReceiptLine {
                student_name: "أمين بن علي".into(),
                group_name: Some("البراعم 2".into()),
                description: "رسوم شهر ديسمبر".into(),
                kind: "tuition".into(),
                period_month: NaiveDate::from_ymd_opt(2026, 12, 1),
                amount: 50_000,
            }],
            None,
            50_000,
        );
        let v = view(&r, &test_school(), false);
        let html = Document {
            head: test_head(),
            receipt_css: pdf::RECEIPT_CSS,
            title: v.title.clone(),
            pages: vec![DocumentPage { v: &v, sheet: &v.sheets[0], copies: vec![String::new(), "نسخة للمدرسة".into()] }],
        }
        .render()
        .unwrap();

        assert_eq!(html.matches("<article class=\"rc\">").count(), 2);
        assert!(html.contains("نسخة للمدرسة"));
        assert!(html.contains("✂"));
        assert!(html.contains("receipt-pay"));
        assert!(html.contains("receipt-words-pay"));
        assert!(html.contains("receipt-foot-info"));
        assert!(html.contains("receipt-diamond"));
        assert!(html.contains("صدر عن منبتنا"));
        assert!(html.contains("حقوق التمدرس لشهر"));
        assert!(html.contains("ديسمبر 2026"));
        assert!(html.contains("خمسمائة دينار جزائري"));
        assert!(!html.contains("فقط لا غير"));
        assert!(!html.contains("height:124mm"));
        assert!(!html.contains("margin-top:auto"));
        assert!(!html.contains("نقدًا ·"));
    }

    #[test]
    fn pdf_credit_receipt_labels_unapplied_credit_and_separates_reference() {
        let r = test_receipt(Vec::new(), Some("شهر ديسمبر"), 50_000);
        let v = view(&r, &test_school(), false);
        let html = Document {
            head: test_head(),
            receipt_css: pdf::RECEIPT_CSS,
            title: v.title.clone(),
            pages: vec![DocumentPage { v: &v, sheet: &v.sheets[0], copies: vec![String::new()] }],
        }
        .render()
        .unwrap();

        assert_eq!(html.matches("<article class=\"rc\">").count(), 1);
        assert!(html.contains("البيان"));
        assert!(html.contains("رصيد غير مخصّص"));
        assert!(html.contains("data-testid=\"receipt-reference\""));
        assert!(html.contains("المرجع"));
        assert!(html.contains("شهر ديسمبر"));
        assert!(!html.contains("نقدًا ·"));
        assert!(!html.contains("فقط لا غير"));
    }
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path((_, _, id)): Ids, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let all = q.get("all").is_some_and(|v| v == "1");
    let ids = if all {
        let s = receipts::sibling_ids(&req.tx, id).await.map_err(|e| auth.internal(e))?;
        if s.is_empty() { return Err(auth.problem(ProblemCode::NotFound)); }
        s
    } else {
        vec![id]
    };
    pdf::mark(&req).await.map_err(|e| auth.internal(e))?;
    let mut views = Vec::with_capacity(ids.len());
    for rid in ids {
        let kind = receipts::print(&req, rid).await.map_err(|e| match e {
            db::tuition::TuitionError::NotFound => auth.problem(ProblemCode::NotFound),
            db::tuition::TuitionError::Forbidden => auth.problem(ProblemCode::Forbidden),
            other => auth.internal(other),
        })?;
        let r = receipts::receipt(&req.tx, rid).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        views.push(view(&r, &req.actor.school, kind != PrintKind::Original));
    }
    document(&auth, req, &services, views, true).await
}
