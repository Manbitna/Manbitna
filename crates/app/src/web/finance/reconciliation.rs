//! Cash and transfers (006 T027, FR-015): per method, the net total of a range and the rows behind it.
//! Refunds and reversed payments count negative, each on its own date.

use std::collections::HashMap;

use askama::Template;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::tuition::reads;
use domain::Action;
use i18n::Translator;

use super::{Frame, Money, base, frame, guard};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::{Cell, Column, TableRow};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/finance/tuition/reconciliation", get(show))
}

#[derive(Template)]
#[template(path = "finance/reconciliation.html")]
#[allow(dead_code)]
struct Page {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    action: String,
    from: String,
    to: String,
    cash_label: String,
    cash_total: String,
    cash_columns: Vec<Column>,
    cash_rows: Vec<TableRow>,
    transfer_label: String,
    transfer_total: String,
    transfer_columns: Vec<Column>,
    transfer_rows: Vec<TableRow>,
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let today = req.actor.school.today;
    let date = |k: &str| {
        q.get(k)
            .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
    };
    let from = date("from").unwrap_or(today);
    let to = date("to").unwrap_or(from.max(today));
    let b = base(&req.actor);
    let (layout, shell, f) = frame(
        &req,
        &auth,
        "tuition-reconciliation-title",
        "reconciliation",
        None,
    )
    .await?;
    let tr = f.tr;
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let totals = reads::reconciliation(&req.tx, from, to)
        .await
        .map_err(|e| auth.internal(e))?;
    // Both methods are always shown, so an empty day reads as zero and not as a missing section.
    let block = |m: &str| {
        let found = totals.iter().find(|t| t.method == m);
        let rows: Vec<TableRow> = found
            .map(|t| t.payments.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|p| {
                let receipt_href = p
                    .receipt
                    .map(|(id, _)| format!("{b}/receipts/{id}"))
                    .unwrap_or_default();
                let receipt = match p.receipt {
                    Some((_, number)) => Cell {
                        text: arabic::digits::format_padded(number as u64, 4, tr.digits),
                        href: receipt_href.clone(),
                        ltr: true,
                        ..Cell::default()
                    },
                    None => Cell::default(),
                };
                TableRow {
                    cells: vec![
                        Cell {
                            text: fmt.date(p.received_on),
                            href: receipt_href,
                            ..Cell::default()
                        },
                        Cell {
                            text: p.payer.clone(),
                            href: format!("{b}/payers/{}", p.payer_guardian_id),
                            ..Cell::default()
                        },
                        Cell {
                            text: tr.t(&format!("tuition-payment-kind-{}", p.kind)),
                            sub: p.reference.clone().unwrap_or_default(),
                            ..Cell::default()
                        },
                        Cell {
                            text: money.show(p.amount),
                            ltr: true,
                            ..Cell::default()
                        },
                        receipt,
                    ],
                    testid: format!("recon-{}", p.id),
                    state: p.kind.clone(),
                    ..TableRow::default()
                }
            })
            .collect();
        (
            tr.t(&format!("tuition-method-{m}")),
            money.show(found.map_or(0, |t| t.total)),
            rows,
        )
    };
    let columns = || -> Vec<Column> {
        [
            "tuition-date",
            "tuition-payer",
            "tuition-kind",
            "tuition-amount",
            "tuition-receipt-number",
        ]
        .iter()
        .enumerate()
        .map(|(i, k)| Column {
            label: tr.t(k),
            numeric: i == 3,
            ..Column::default()
        })
        .collect()
    };
    let (cash_label, cash_total, cash_rows) = block("cash");
    let (transfer_label, transfer_total, transfer_rows) = block("transfer");
    let page = Page {
        layout,
        tr,
        shell,
        action: format!("{b}/reconciliation"),
        from: from.to_string(),
        to: to.to_string(),
        cash_label,
        cash_total,
        cash_columns: columns(),
        cash_rows,
        transfer_label,
        transfer_total,
        transfer_columns: columns(),
        transfer_rows,
        f,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
