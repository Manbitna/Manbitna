//! A receipt on the finance desk (006 receipts milestone; FR-008, FR-009, FR-011; research R16, R17).
//!
//! - `GET receipts/{id}`: the receipt on screen as a copy. Records nothing.
//! - `POST receipts/{id}/print`: records the desk print and answers the document with `auto-print`.
//!   The first print of a receipt issued with its payment is the original; every other is a copy.
//!   The answer is the page itself and not a redirect, so a reload cannot silently print again.

use askama::Template;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::tuition::receipts::{self, PrintKind};
use db::tuition::reads;
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::{base, frame, guard};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::tuition::receipt::{ReceiptView, view};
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
    v: ReceiptView,
    /// The desk's print form; `None` when the page is already the answer to a print.
    print_action: Option<String>,
    back_href: String,
    auto_print: bool,
}

async fn respond(auth: &Auth, req: &db::context::Request<'_>, id: Uuid, kind: Option<PrintKind>) -> Result<Response, Problem> {
    let receipt = receipts::receipt(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let payer = reads::payment(&req.tx, receipt.payment_id).await.map_err(|e| auth.internal(e))?.map(|p| p.payer_guardian_id);
    let b = base(&req.actor);
    let back_href = payer.map_or_else(|| b.clone(), |p| format!("{b}/payers/{p}"));
    let (layout, shell, f) = frame(req, auth, "tuition-receipt-number", "", None).await?;
    let copy = kind != Some(PrintKind::Original);
    let page = Page {
        layout,
        shell,
        tr: f.tr,
        v: view(&receipt, &req.actor.school, copy),
        print_action: kind.is_none().then(|| format!("{b}/receipts/{id}/print")),
        back_href,
        auto_print: kind.is_some(),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn show(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Ids) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewReceipt)?;
    respond(&auth, &req, id, None).await
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Ids) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let kind = receipts::print(&req, id).await.map_err(|e| match e {
        db::tuition::TuitionError::NotFound => auth.problem(ProblemCode::NotFound),
        db::tuition::TuitionError::Forbidden => auth.problem(ProblemCode::Forbidden),
        other => auth.internal(other),
    })?;
    let response = respond(&auth, &req, id, Some(kind)).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}
