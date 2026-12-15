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
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::{base, guard};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, translator_for_actor};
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

/// The receipt page for whoever the database lets read `id`: `back_href` and `print_action` are the
/// caller's. The guardian's page reuses it (row-level security leaves a payer only their own).
pub(crate) async fn respond(auth: &Auth, req: &db::context::Request<'_>, id: Uuid, back_href: String, print_action: Option<String>, kind: Option<PrintKind>) -> Result<Response, Problem> {
    let receipt = receipts::receipt(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let tr = translator_for_actor(&req.actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let v = view(&receipt, &req.actor.school, kind != Some(PrintKind::Original));
    let page = Page {
        layout: layout_for_actor(&req.actor, tr, v.title.clone()),
        shell: Shell::new(&req.actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        tr,
        v,
        print_action,
        back_href,
        auto_print: kind.is_some(),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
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

async fn show(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Ids) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewReceipt)?;
    let back = account_href(&req, &auth, id).await?;
    let action = format!("{}/receipts/{id}/print", base(&req.actor));
    respond(&auth, &req, id, back, Some(action), None).await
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
    let back = account_href(&req, &auth, id).await?;
    let response = respond(&auth, &req, id, back, None, Some(kind)).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}
