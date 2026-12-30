//! The money a guardian may see (006 T030, T031; FR-012, FR-013; US4). Row-level security decides the
//! rows: a payer reads the charges billed to them and of the children they pay, and their own
//! payments; a guardian who only has "can see charges" reads one child's charges and no payment.
//! A payment lists its receipt number, which opens the receipt (006 receipts milestone, FR-008): the
//! same row-level rule leaves a receipt to the payer of its payment alone.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::Datelike;
use db::context::Request;
use db::tuition::{reads, receipts};
use domain::Role;
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, DvColumn, Filter, ListDef, ListState};
use crate::forms::Form;
use crate::services::Services;
use crate::web::finance::payers::{Ledger, Links, ledger};
use crate::web::listing;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, home_path, layout_for_actor, translator_for_actor};
use crate::render::{SchoolFormat, amount_text};
use crate::ui::{Cell, Column, Detail, HeaderAction, TableRow};
use crate::web::finance::charges::status_chip;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/statement", get(show)).route("/s/{slug}/{role}/statement/print", post(print_web)).route("/s/{slug}/{role}/statement/receipts/{id}", get(receipt)).route("/s/{slug}/{role}/statement/receipts/{id}/pdf", get(receipt_pdf))
}

fn show_amount(req: &Request<'_>, tr: Translator, minor: i64) -> String {
    amount_text(minor, req.actor.school.currency_minor_units.try_into().unwrap_or(2), tr.digits, &req.actor.school.currency, &tr)
}

fn columns(tr: Translator, keys: &[&str], numeric: &[usize]) -> Vec<Column> {
    keys.iter().enumerate().map(|(i, k)| Column { label: tr.t(k), numeric: numeric.contains(&i), ..Column::default() }).collect()
}

/// A charge row: what it is, its amounts and status, with the adjustments under the description.
fn charge_row(req: &Request<'_>, tr: Translator, c: &reads::Balance, first: Option<String>, adjustments: &[(Uuid, String, i64, chrono::DateTime<chrono::Utc>)]) -> TableRow {
    let sub: Vec<String> = adjustments
        .iter()
        .filter(|(id, ..)| *id == c.charge_id)
        .map(|(_, kind, amount, _)| format!("{} {}", tr.t(&format!("tuition-adjustment-{kind}")), show_amount(req, tr, *amount)))
        .collect();
    let mut cells = Vec::new();
    cells.extend(first.map(|t| Cell { text: t, ..Cell::default() }));
    cells.extend([
        Cell { text: c.description.clone(), sub: sub.join(" · "), ..Cell::default() },
        Cell { text: show_amount(req, tr, c.adjusted_amount), ltr: true, ..Cell::default() },
        Cell { text: show_amount(req, tr, c.paid_amount), ltr: true, ..Cell::default() },
        Cell { text: show_amount(req, tr, c.outstanding), ltr: true, ..Cell::default() },
        Cell { chip_kind: status_chip(&c.status).into(), chip_label: tr.t(&format!("tuition-status-{}", c.status)), ..Cell::default() },
    ]);
    TableRow { cells, testid: format!("charge-{}", c.charge_id), state: c.status.clone(), ..TableRow::default() }
}

/// The charges of one child as its guardian may read them, for the child page.
pub(crate) async fn child_charges(req: &Request<'_>, auth: &Auth, student: Uuid) -> Result<(Vec<Column>, Vec<TableRow>), Problem> {
    let tr = translator_for_actor(&req.actor);
    let list = reads::balances(&req.tx, req.actor.school.today, reads::BalanceFilter { student: Some(student), ..Default::default() })
        .await
        .map_err(|e| auth.internal(e))?;
    let ids: Vec<Uuid> = list.iter().map(|c| c.charge_id).collect();
    let adjustments = reads::adjustments_for(&req.tx, &ids).await.map_err(|e| auth.internal(e))?;
    let rows = list.iter().map(|c| charge_row(req, tr, c, None, &adjustments)).collect();
    let cols = columns(tr, &["tuition-description", "tuition-adjusted-amount", "tuition-paid-amount", "tuition-outstanding", "tuition-filter-status"], &[1, 2, 3]);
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
    list: DataView,
}

const STATEMENT: ListDef<'static> = ListDef { views: &["outstanding", "paid", "all"], filters: &["child", "month"], aliases: &[] };

pub(crate) fn state<'p>(pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let mut state = ListState::parse(STATEMENT, pairs);
    if crate::web::finance::payers::month(state.filter("month")).is_none() {
        state.drop_filter("month");
    }
    if state.filter("child").parse::<Uuid>().is_err() {
        state.drop_filter("child");
    }
    state
}

fn in_view(view: &str, c: &reads::Balance) -> bool {
    match view {
        "outstanding" => domain::directory_views::owes(c.outstanding),
        "paid" => !domain::directory_views::owes(c.outstanding),
        _ => true,
    }
}

/// The statement as one data view (046), and the total lines of its document. It reads only what
/// `tuition::statement` gives this guardian, so another child's id matches no row.
async fn statement_list(req: &Request<'_>, auth: &Auth, found: crate::tuition::Statement, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, [Vec<String>; 2]), Problem> {
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let path = format!("{}/statement", home_path(&req.actor.school.slug, req.actor.role).trim_end_matches('/'));
    let crate::tuition::Statement { charges, mut payments, .. } = found;
    let students: Vec<Uuid> = charges.iter().map(|c| c.student_id).collect();
    let names = reads::names(&req.tx, &students, &[]).await.map_err(|e| auth.internal(e))?;
    let charge_ids: Vec<Uuid> = charges.iter().map(|c| c.charge_id).collect();
    let adjustments = reads::adjustments_for(&req.tx, &charge_ids).await.map_err(|e| auth.internal(e))?;

    let child: Option<Uuid> = state.filter("child").parse().ok();
    let month = crate::web::finance::payers::month(state.filter("month"));
    let narrowed: Vec<&reads::Balance> = charges
        .iter()
        .filter(|c| child.is_none_or(|id| c.student_id == id) && month.is_none_or(|m| c.period_month.is_some_and(|p| (p.year(), p.month()) == (m.year(), m.month()))))
        .collect();
    let counts: Vec<(&str, String, usize)> = [("outstanding", "dv-view-outstanding"), ("paid", "tuition-status-paid"), ("all", "dv-all")]
        .iter()
        .map(|(key, label)| (*key, tr.t(label), narrowed.iter().filter(|c| in_view(key, c)).count()))
        .collect();

    let mut list = listing::empty_list(tr, "statement", tr.t("tuition-statement-title"), path.clone(), state, tr.t("tuition-charges-empty"));
    list.views = listing::views(state, &path, &fmt, &counts);
    let mut children: Vec<(String, String)> = names.iter().filter(|(id, _)| students.contains(id)).map(|(id, name)| (id.to_string(), name.clone())).collect();
    children.sort_by(|a, b| a.1.cmp(&b.1));
    if children.len() > 1 {
        list.filters.push(Filter { name: "child".into(), label: tr.t("tuition-student"), choices: children, value: state.filter("child").to_string(), remove_href: state.without(&path, "child"), ..Filter::default() });
    }
    // A payment is the payer's, not one child's: a list of one child shows its charges alone.
    if child.is_some() {
        payments.clear();
    }
    let shown: Vec<Uuid> = charges.iter().filter(|c| child.is_none_or(|id| c.student_id == id) && in_view(&state.view, c)).map(|c| c.charge_id).collect();
    let links = Links { charges: None, receipts: format!("{path}/receipts/"), reverse: None };
    let adjusted: HashMap<String, String> = charge_ids
        .iter()
        .map(|charge| {
            let text = adjustments.iter().filter(|(id, ..)| id == charge).map(|(_, kind, amount, _)| format!("{} {}", tr.t(&format!("tuition-adjustment-{kind}")), show_amount(req, tr, *amount)));
            (charge.to_string(), text.collect::<Vec<_>>().join(" · "))
        })
        .collect();
    let (mut list, mut totals) = ledger(req, list, state, Ledger { billed: charges, payments, names, links }, ids, |c| shown.contains(&c.charge_id));
    if adjusted.values().any(|v| !v.is_empty()) {
        list.columns.push(DvColumn { optional: true, ..listing::column(tr, "adjustments", "tuition-adjustments", 20) });
        for row in &mut list.rows {
            row.cells.push(Cell::plain(adjusted.get(&row.id).cloned().unwrap_or_default()));
        }
        totals[0].push(String::new());
    }
    // Nor is a payment something still to pay.
    if child.is_some() || state.view == "outstanding" {
        list.more.clear();
    }
    Ok((list, totals))
}

/// The guardian of the request and their statement; anyone else is refused.
async fn found(req: &Request<'_>, auth: &Auth) -> Result<crate::tuition::Statement, Problem> {
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    crate::tuition::statement(req).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn show(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let statement = found(&req, &auth).await?;
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = state(q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    if listing::wants_list(&headers) {
        let (list, _) = statement_list(&req, &auth, statement, &state, None).await?;
        return listing::fragment(listing::paged(list, &state, &fmt), &headers);
    }
    let account = reads::account(&req.tx, req.actor.school.today, statement.guardian).await.map_err(|e| auth.internal(e))?.unwrap_or_default();
    // The balance is what they still owe on every child they pay, the credit what they hold unused.
    let outstanding: i64 = statement.charges.iter().map(|c| c.outstanding).sum();
    let overdue: i64 = statement.charges.iter().map(|c| c.overdue_amount).sum();
    let totals = [("tuition-outstanding", outstanding), ("tuition-summary-overdue", overdue), ("tuition-credit", account.credit)]
        .iter()
        .map(|(k, v)| Detail { label: tr.t(k), value: show_amount(&req, tr, *v), ltr: true })
        .collect();
    let (list, _) = statement_list(&req, &auth, statement, &state, None).await?;
    let page = Page {
        layout: layout_for_actor(&req.actor, tr, tr.t("tuition-statement-title")),
        shell: Shell::new(&req.actor, tr, &db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?, auth.school_host.as_ref()).at(&auth.path),
        tr,
        title: tr.t("tuition-statement-title"),
        actions: Vec::new(),
        back_href: home_path(&req.actor.school.slug, req.actor.role),
        back_label: tr.t("action-back"),
        totals,
        list: listing::paged(list, &state, &fmt),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn print_web(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_statement(auth, &db, &services, &Form::parse(&body)).await
}

/// The document of the statement, for the web form and the API.
pub(crate) async fn print_statement(auth: Auth, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let statement = found(&req, &auth).await?;
    let state = state(form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let tr = translator_for_actor(&req.actor);
    let sum = |f: fn(&reads::Balance) -> i64| statement.charges.iter().map(f).sum::<i64>();
    let acc = reads::Account {
        charged: sum(|c| c.adjusted_amount),
        paid: sum(|c| c.paid_amount),
        outstanding: sum(|c| c.outstanding),
        overdue: sum(|c| c.overdue_amount),
        credit: reads::account(&req.tx, req.actor.school.today, statement.guardian).await.map_err(|e| auth.internal(e))?.unwrap_or_default().credit,
    };
    let students: Vec<Uuid> = statement.charges.iter().map(|c| c.student_id).collect();
    let mut names = reads::names(&req.tx, &students, &[statement.guardian]).await.map_err(|e| auth.internal(e))?;
    let payer = names.remove(&statement.guardian).unwrap_or_default();
    let mut children: Vec<String> = names.into_values().filter(|n| !n.is_empty()).collect();
    children.sort();
    let about = crate::web::finance::payers::about(tr, &crate::web::finance::Money::of(&req.actor, tr), &payer, &children, &acc);
    let (list, [charges, payments]) = statement_list(&req, &auth, statement, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut table = listing::printed(&list, &state, &fmt, "statement", "tuition-statement-title", charges, ids.is_some());
    table.chips.splice(0..0, about);
    table.for_family = true;
    if let Some(part) = table.more.first_mut() {
        part.total = payments;
    }
    listing::print(req, &auth, services, form, table).await
}

/// Every receipt of the payment `id` belongs to, as copies, for its payer: one sheet per child (FR-012).
/// Anyone else reads no row and gets a 404. Each receipt read leaves an audit row.
async fn read_receipts(req: &Request<'_>, auth: &Auth, id: Uuid) -> Result<Vec<crate::tuition::receipt::ReceiptView>, Problem> {
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let mut views = Vec::new();
    for id in receipts::sibling_ids(&req.tx, id).await.map_err(|e| auth.internal(e))? {
        let found = receipts::receipt(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        receipts::audit_downloaded(req, id, found.number).await.map_err(|e| auth.internal(e))?;
        views.push(crate::tuition::receipt::view(&found, &req.actor.school, true));
    }
    if views.is_empty() { Err(auth.problem(ProblemCode::NotFound)) } else { Ok(views) }
}

async fn receipt(auth: Auth, Extension(db): Extension<Db>, axum::extract::Path((_, _, id)): axum::extract::Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let views = read_receipts(&req, &auth, id).await?;
    let back = format!("{}/statement", home_path(&req.actor.school.slug, req.actor.role).trim_end_matches('/'));
    let pdf_href = format!("{back}/receipts/{id}/pdf");
    let response = crate::web::finance::receipts::respond_many(&auth, &req, views, back, pdf_href, false).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}

/// The same receipts as a PDF (045), audited like the page.
async fn receipt_pdf(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, axum::extract::Path((_, _, id)): axum::extract::Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::pdf::mark(&req).await.map_err(|e| auth.internal(e))?;
    let views = read_receipts(&req, &auth, id).await?;
    crate::web::finance::receipts::document(&auth, req, &services, views, false).await
}
