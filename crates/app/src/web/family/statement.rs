//! The money a guardian may see (006 T030, T031; FR-012, FR-013; US4). Row-level security decides the
//! rows: a payer reads the charges billed to them and of the children they pay, and their own
//! payments; a guardian who only has "can see charges" reads one child's charges and no payment.
//! A payment lists its receipt number, which opens the receipt (006 receipts milestone, FR-008): the
//! same row-level rule leaves a receipt to the payer of its payment alone.

use std::collections::HashMap;

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use db::tuition::{reads, receipts};
use domain::Role;
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, home_path, layout_for_actor, translator_for_actor};
use crate::render::{SchoolFormat, amount_text};
use crate::ui::{Cell, Column, Detail, HeaderAction, TableRow};
use crate::web::finance::charges::status_chip;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/statement", get(show))
        .route("/s/{slug}/{role}/statement/receipts/{id}", get(receipt))
}

fn show_amount(req: &Request<'_>, tr: Translator, minor: i64) -> String {
    amount_text(
        minor,
        req.actor
            .school
            .currency_minor_units
            .try_into()
            .unwrap_or(2),
        tr.digits,
        &req.actor.school.currency,
        &tr,
    )
}

fn columns(tr: Translator, keys: &[&str], numeric: &[usize]) -> Vec<Column> {
    keys.iter()
        .enumerate()
        .map(|(i, k)| Column {
            label: tr.t(k),
            numeric: numeric.contains(&i),
            ..Column::default()
        })
        .collect()
}

/// A charge row: what it is, its amounts and status, with the adjustments under the description.
fn charge_row(
    req: &Request<'_>,
    tr: Translator,
    c: &reads::Balance,
    first: Option<String>,
    adjustments: &[(Uuid, String, i64, chrono::DateTime<chrono::Utc>)],
) -> TableRow {
    let sub: Vec<String> = adjustments
        .iter()
        .filter(|(id, ..)| *id == c.charge_id)
        .map(|(_, kind, amount, _)| {
            format!(
                "{} {}",
                tr.t(&format!("tuition-adjustment-{kind}")),
                show_amount(req, tr, *amount)
            )
        })
        .collect();
    let mut cells = Vec::new();
    cells.extend(first.map(|t| Cell {
        text: t,
        ..Cell::default()
    }));
    cells.extend([
        Cell {
            text: c.description.clone(),
            sub: sub.join(" · "),
            ..Cell::default()
        },
        Cell {
            text: show_amount(req, tr, c.adjusted_amount),
            ltr: true,
            ..Cell::default()
        },
        Cell {
            text: show_amount(req, tr, c.paid_amount),
            ltr: true,
            ..Cell::default()
        },
        Cell {
            text: show_amount(req, tr, c.outstanding),
            ltr: true,
            ..Cell::default()
        },
        Cell {
            chip_kind: status_chip(&c.status).into(),
            chip_label: tr.t(&format!("tuition-status-{}", c.status)),
            ..Cell::default()
        },
    ]);
    TableRow {
        cells,
        testid: format!("charge-{}", c.charge_id),
        state: c.status.clone(),
        ..TableRow::default()
    }
}

/// The charges of one child as its guardian may read them, for the child page.
pub(crate) async fn child_charges(
    req: &Request<'_>,
    auth: &Auth,
    student: Uuid,
) -> Result<(Vec<Column>, Vec<TableRow>), Problem> {
    let tr = translator_for_actor(&req.actor);
    let list = reads::balances(
        &req.tx,
        req.actor.school.today,
        reads::BalanceFilter {
            student: Some(student),
            ..Default::default()
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let ids: Vec<Uuid> = list.iter().map(|c| c.charge_id).collect();
    let adjustments = reads::adjustments_for(&req.tx, &ids)
        .await
        .map_err(|e| auth.internal(e))?;
    let rows = list
        .iter()
        .map(|c| charge_row(req, tr, c, None, &adjustments))
        .collect();
    let cols = columns(
        tr,
        &[
            "tuition-description",
            "tuition-adjusted-amount",
            "tuition-paid-amount",
            "tuition-outstanding",
            "tuition-filter-status",
        ],
        &[1, 2, 3],
    );
    Ok((cols, rows))
}

#[derive(Template)]
#[template(path = "family/statement.html")]
#[allow(dead_code)]
struct Page {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    totals: Vec<Detail>,
    charge_columns: Vec<Column>,
    charges: Vec<TableRow>,
    payment_columns: Vec<Column>,
    payments: Vec<TableRow>,
}

async fn show(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = req.actor.school.today;
    let statement = crate::tuition::statement(&req)
        .await
        .map_err(|e| auth.internal(e))?;
    let crate::tuition::Statement {
        guardian,
        charges,
        payments,
    } = statement.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let account = reads::account(&req.tx, today, guardian)
        .await
        .map_err(|e| auth.internal(e))?
        .unwrap_or_default();
    let students: Vec<Uuid> = charges.iter().map(|c| c.student_id).collect();
    let names = reads::names(&req.tx, &students, &[])
        .await
        .map_err(|e| auth.internal(e))?;
    let ids: Vec<Uuid> = charges.iter().map(|c| c.charge_id).collect();
    let adjustments = reads::adjustments_for(&req.tx, &ids)
        .await
        .map_err(|e| auth.internal(e))?;
    // The balance is what they still owe on every child they pay, the credit what they hold unused.
    let outstanding: i64 = charges.iter().map(|c| c.outstanding).sum();
    let overdue: i64 = charges.iter().map(|c| c.overdue_amount).sum();
    let totals = [
        ("tuition-outstanding", outstanding),
        ("tuition-summary-overdue", overdue),
        ("tuition-credit", account.credit),
    ]
    .iter()
    .map(|(k, v)| Detail {
        label: tr.t(k),
        value: show_amount(&req, tr, *v),
        ltr: true,
    })
    .collect();
    let base = format!(
        "{}/statement",
        home_path(&req.actor.school.slug, req.actor.role).trim_end_matches('/')
    );
    let replaced_by: HashMap<Uuid, &reads::Payment> = payments
        .iter()
        .filter_map(|p| p.replaces_id.map(|r| (r, p)))
        .collect();
    let page = Page {
        layout: layout_for_actor(&req.actor, tr, tr.t("tuition-statement-title")),
        shell: Shell::new(
            &req.actor,
            tr,
            &db::context::my_memberships(&req.tx, &auth.token.hash())
                .await
                .map_err(|e| auth.internal(e))?,
            auth.school_host.as_ref(),
        )
        .at(&auth.path),
        tr,
        title: tr.t("tuition-statement-title"),
        actions: Vec::new(),
        back_href: home_path(&req.actor.school.slug, req.actor.role),
        back_label: tr.t("action-back"),
        totals,
        charge_columns: columns(
            tr,
            &[
                "tuition-student",
                "tuition-description",
                "tuition-adjusted-amount",
                "tuition-paid-amount",
                "tuition-outstanding",
                "tuition-filter-status",
            ],
            &[2, 3, 4],
        ),
        charges: charges
            .iter()
            .map(|c| {
                charge_row(
                    &req,
                    tr,
                    c,
                    Some(names.get(&c.student_id).cloned().unwrap_or_default()),
                    &adjustments,
                )
            })
            .collect(),
        payment_columns: columns(
            tr,
            &[
                "tuition-date",
                "tuition-kind",
                "tuition-method",
                "tuition-amount",
                "tuition-receipt-number",
            ],
            &[3],
        ),
        payments: payments
            .iter()
            .map(|p| {
                let mut kind = Cell {
                    text: tr.t(&format!("tuition-payment-kind-{}", p.kind)),
                    ..Cell::default()
                };
                if p.reversed_by_id.is_some() {
                    kind.chip_kind = "neutral".into();
                    kind.chip_label = tr.t("tuition-reversed");
                    if let Some(r) = replaced_by.get(&p.id) {
                        kind.sub = format!(
                            "{} {} · {}",
                            tr.t("tuition-replaced-by"),
                            show_amount(&req, tr, r.amount),
                            fmt.date(r.received_on)
                        );
                    }
                }
                let receipt_href = p
                    .receipt
                    .map(|(id, _)| format!("{base}/receipts/{id}"))
                    .unwrap_or_default();
                TableRow {
                    cells: vec![
                        Cell {
                            text: fmt.date(p.received_on),
                            href: receipt_href.clone(),
                            ..Cell::default()
                        },
                        kind,
                        Cell {
                            text: tr.t(&format!("tuition-method-{}", p.method)),
                            sub: p.reference.clone().unwrap_or_default(),
                            ..Cell::default()
                        },
                        Cell {
                            text: show_amount(&req, tr, p.amount),
                            ltr: true,
                            ..Cell::default()
                        },
                        match p.receipt {
                            Some((_, number)) => Cell {
                                text: arabic::digits::format_padded(number as u64, 4, tr.digits),
                                href: receipt_href,
                                ltr: true,
                                ..Cell::default()
                            },
                            None => Cell::default(),
                        },
                    ],
                    testid: format!("payment-{}", p.id),
                    state: if p.reversed_by_id.is_some() {
                        "reversed".into()
                    } else {
                        p.kind.clone()
                    },
                    ..TableRow::default()
                }
            })
            .collect(),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// One receipt, as a copy, for the payer of its payment (anyone else reads no row and gets a 404).
/// Opening it leaves an audit row.
async fn receipt(
    auth: Auth,
    Extension(db): Extension<Db>,
    axum::extract::Path((_, _, id)): axum::extract::Path<(String, String, Uuid)>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let found = receipts::receipt(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    receipts::audit_downloaded(&req, id, found.number)
        .await
        .map_err(|e| auth.internal(e))?;
    let back = format!(
        "{}/statement",
        home_path(&req.actor.school.slug, req.actor.role).trim_end_matches('/')
    );
    let response =
        crate::web::finance::receipts::respond(&auth, &req, id, back, None, None).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}
