//! A payer's account and the desk (006 T020, T021, T023; US2, US3; FR-006, FR-007, FR-010).
//!
//! - `GET payers/{guardianId}`: the children, the charges billed to the payer with their status, the
//!   payments (a reversed one marked, with its replacement), the unapplied credit and totals.
//! - `GET/POST payers/{guardianId}/payments/new`: a payment with one allocation line per open charge
//!   the payer may pay (billed to them, or of a child they are a current payer of). The "fill" button
//!   reloads the form with the amount spread oldest due first; what is left becomes credit.
//!   `?replaces=` corrects a reversed payment (`payments.replaces_id`, data-model.md).
//! - `POST payers/{guardianId}/allocations`: allocates credit, from the payer's payments that still
//!   have some, oldest first.
//! - `GET/POST payments/{id}/reverse`: a reversal with a required reason (`payments.reason`), then
//!   optionally the payment form pre-filled from the original.
//! - `GET/POST payers/{guardianId}/refunds/new`: money paid back from credit, with a reason.
//!
//! Each payment lists its receipt number, linking to the receipt (`receipts.rs`); after a payment is
//! recorded the account offers to print the new receipt.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Datelike, NaiveDate};
use db::context::Request;
use db::tuition::writes::{Allocation, NewPayment};
use db::tuition::{TuitionError, reads, receipts, writes};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::charges::status_chip;
use super::{Frame, Money, base, frame, guard};
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action as RowAction, DataView, DvColumn, Filter, ListDef, ListState, Part, Row, RowActions};
use crate::services::Services;
use crate::web::listing;
use crate::forms::{Form, url_encode};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, may, translator_for_actor};
use crate::render::SchoolFormat;
use crate::tuition::{self, FieldErrors};
use crate::ui::{Cell, Detail};
use crate::ui_forms::Choice;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let p = "/s/{slug}/{role}/finance/tuition";
    Router::new()
        .route(&format!("{p}/payers/{{id}}"), get(account))
        .route(&format!("{p}/payers/{{id}}/print"), post(print_account))
        .route(&format!("{p}/payers/{{id}}/payments/new"), get(payment_form).post(record))
        .route(&format!("{p}/payers/{{id}}/allocations"), post(allocate_credit))
        .route(&format!("{p}/payers/{{id}}/refunds/new"), get(refund_form).post(refund))
        .route(&format!("{p}/payments/{{id}}/reverse"), get(reverse_form).post(reverse))
}

type Ids = Path<(String, String, Uuid)>;
type Q = Query<HashMap<String, String>>;

const METHODS: [&str; 2] = ["cash", "transfer"];

fn errors_text(tr: Translator, errors: &FieldErrors) -> HashMap<&'static str, String> {
    errors.0.iter().map(|(k, v)| (*k, tr.t(v))).collect()
}

fn methods(tr: Translator) -> Vec<Choice> {
    METHODS.iter().map(|m| Choice::new(*m, tr.t(&format!("tuition-method-{m}")))).collect()
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

fn minor(req: &Request<'_>) -> u8 {
    Money::of(&req.actor, translator_for_actor(&req.actor)).minor_units
}

/// The payer must be a guardian of this school, as the caller sees it.
async fn known_payer(req: &Request<'_>, auth: &Auth, payer: Uuid) -> Result<(), Problem> {
    if reads::guardian_exists(&req.tx, payer).await.map_err(|e| auth.internal(e))? { Ok(()) } else { Err(auth.problem(ProblemCode::NotFound)) }
}

/// One open charge on a form: its field name, label, what is owed and the value typed.
pub(crate) struct Line {
    pub name: String,
    pub label: String,
    pub owed: String,
    pub value: String,
}

/// The open charges the payer may pay, oldest due first. `fill` spreads an amount over them; a value
/// already typed in `typed` wins.
async fn lines(req: &Request<'_>, auth: &Auth, payer: Uuid, fill: i64, typed: &Form) -> Result<Vec<Line>, Problem> {
    let tr = translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let open = reads::payable(&req.tx, req.actor.school.today, payer).await.map_err(|e| auth.internal(e))?;
    let students: Vec<Uuid> = open.iter().map(|b| b.student_id).collect();
    let names = reads::names(&req.tx, &students, &[]).await.map_err(|e| auth.internal(e))?;
    let mut left = fill;
    Ok(open
        .iter()
        .map(|b| {
            let name = format!("alloc_{}", b.charge_id);
            let auto = left.min(b.outstanding).max(0);
            left -= auto;
            let value = match typed.get(&name) {
                Some(v) => v.trim().to_string(),
                None if auto > 0 => money.input(auto),
                None => String::new(),
            };
            let mut label = format!("{} · {}", names.get(&b.student_id).cloned().unwrap_or_default(), b.description);
            if b.payer_guardian_id != payer {
                label.push_str(&format!(" · {}", tr.t("tuition-billed-to-other")));
            }
            let due = b.next_due_on.map(|d| format!(" · {}", fmt.date(d))).unwrap_or_default();
            Line { name, label, owed: format!("{}{due}", money.show(b.outstanding)), value }
        })
        .collect())
}

/// The allocation lines typed on a form, in minor units; an empty or zero line is skipped.
fn typed_allocations(form: &Form, minor: u8, errors: &mut FieldErrors) -> Vec<Allocation> {
    let mut list = Vec::new();
    for (k, v) in form.pairs() {
        let Some(id) = k.strip_prefix("alloc_").and_then(|id| id.parse::<Uuid>().ok()) else { continue };
        let v = v.trim();
        if v.is_empty() || v == "0" {
            continue;
        }
        match domain::money::parse(v, minor) {
            Ok(amount) => list.push(Allocation { charge_id: id, amount }),
            Err(_) => errors.put("allocations", "problem-amount-invalid"),
        }
    }
    list
}

// ---------------------------------------------------------------------------------------------
// The account

#[derive(Template)]
#[template(path = "finance/payer.html")]
#[allow(dead_code)]
struct AccountPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    totals: Vec<Detail>,
    children: Vec<String>,
    list: DataView,
    can_record: bool,
    pay_href: String,
    refund_href: String,
    has_credit: bool,
    allocate_action: String,
    open_lines: Vec<Line>,
    errors: HashMap<&'static str, String>,
    open: bool,
    /// The receipt just issued, for the "print receipt" button; empty otherwise.
    new_receipt_href: String,
}

const ACCOUNT: ListDef<'static> = ListDef { views: &[], filters: &["month"], sorts: &["default", "student", "amount", "outstanding", "date", "paid"], aliases: &[] };

/// The state of a payer account: a month that cannot be read is dropped.
pub(crate) fn account_state<'p>(pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let mut state = ListState::parse(ACCOUNT, pairs);
    if month(state.filter("month")).is_none() {
        state.drop_filter("month");
    }
    state
}

pub(crate) fn month(value: &str) -> Option<NaiveDate> {
    date(&format!("{value}-01"))
}

/// The charges billed to a payer and their payments under one bar (046), with every row of `state`
/// or of the selection, and the total lines of the document.
pub(crate) async fn account_list(req: &Request<'_>, auth: &Auth, payer: Uuid, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, [Vec<String>; 2]), Problem> {
    let tr = translator_for_actor(&req.actor);
    let b = base(&req.actor);
    let billed = reads::balances(&req.tx, req.actor.school.today, reads::BalanceFilter { payer: Some(payer), ..Default::default() }).await.map_err(|e| auth.internal(e))?;
    let payments = reads::payments_of(&req.tx, payer).await.map_err(|e| auth.internal(e))?;
    let students: Vec<Uuid> = billed.iter().map(|c| c.student_id).collect();
    let names = reads::names(&req.tx, &students, &[]).await.map_err(|e| auth.internal(e))?;
    let links = Links { charges: Some(format!("{b}/charges/")), receipts: format!("{b}/receipts/"), reverse: may(&req.actor, Action::RecordTuition).then(|| format!("{b}/payments/")) };
    let list = listing::empty_list(tr, "account", tr.t("tuition-charges"), format!("{b}/payers/{payer}"), state, tr.t("tuition-charges-empty"));
    Ok(ledger(req, list, state, Ledger { billed, payments, names, links }, ids, |_| true))
}

/// Where the rows of a ledger lead; a guardian has no charge page and reverses nothing.
pub(crate) struct Links {
    pub charges: Option<String>,
    pub receipts: String,
    pub reverse: Option<String>,
}

pub(crate) struct Ledger {
    pub billed: Vec<reads::Balance>,
    pub payments: Vec<reads::Payment>,
    pub names: HashMap<Uuid, String>,
    pub links: Links,
}

/// Fills `list` with the charges and the payments, by month; `keep` narrows the charges further.
pub(crate) fn ledger(req: &Request<'_>, mut list: DataView, state: &ListState, rows: Ledger, ids: Option<&[Uuid]>, keep: impl Fn(&reads::Balance) -> bool) -> (DataView, [Vec<String>; 2]) {
    let tr = list.tr;
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let path = list.action.clone();
    let Ledger { mut billed, mut payments, names, links } = rows;
    let name = |id: &Uuid| names.get(id).cloned().unwrap_or_default();
    let first_of = |d: NaiveDate| d.with_day(1).unwrap_or(d);
    let mut months: Vec<NaiveDate> = billed.iter().filter_map(|c| c.period_month).map(first_of).chain(payments.iter().map(|p| first_of(p.received_on))).collect();
    months.sort_by(|a, b| b.cmp(a));
    months.dedup();
    let chosen_month = month(state.filter("month"));
    let replaced: HashMap<Uuid, i64> = payments.iter().filter_map(|p| p.replaces_id.map(|r| (r, p.amount))).collect();
    let kinds: HashMap<Uuid, String> = payments.iter().map(|p| (p.id, p.kind.clone())).collect();

    billed.retain(|c| keep(c) && chosen_month.is_none_or(|m| c.period_month.map(first_of) == Some(m)) && listing::chosen(ids, c.charge_id));
    payments.retain(|p| chosen_month.is_none_or(|m| first_of(p.received_on) == m) && listing::chosen(ids, p.id));
    match state.sort.as_str() {
        "student" => billed.sort_by_key(|c| name(&c.student_id)),
        "amount" => billed.sort_by_key(|c| c.adjusted_amount),
        "outstanding" => billed.sort_by_key(|c| c.outstanding),
        "date" => payments.sort_by_key(|p| p.received_on),
        "paid" => payments.sort_by_key(|p| p.amount),
        _ => {}
    }
    if state.desc {
        if matches!(state.sort.as_str(), "date" | "paid") { payments.reverse() } else { billed.reverse() }
    }
    let outstanding: i64 = billed.iter().map(|c| c.outstanding).sum();
    // Money received, net of refunds and reversals (the rule of `app.tuition_payer_accounts`).
    let received: i64 = payments
        .iter()
        .map(|p| match (p.kind.as_str(), p.reverses_id.and_then(|o| kinds.get(&o)).map(String::as_str)) {
            ("payment", _) | ("reversal", Some("refund")) => p.amount,
            _ => -p.amount,
        })
        .sum();

    list.heading = tr.t("tuition-charges");
    if !months.is_empty() {
        list.filters.push(Filter {
            name: "month".into(),
            label: tr.t("tuition-filter-month"),
            choices: months.iter().map(|m| (super::month_value(*m), format!("{} {}", fmt.month_name(chrono::Datelike::month(m)), fmt.digits(&chrono::Datelike::year(m).to_string())))).collect(),
            value: state.filter("month").to_string(),
            remove_href: state.without(&path, "month"),
            ..Filter::default()
        });
    }
    list.columns = vec![
        listing::column(tr, "description", "tuition-description", 30),
        listing::sortable(listing::column(tr, "student", "tuition-student", 26), state, &path),
        DvColumn { optional: true, ..listing::numeric(listing::sortable(listing::column(tr, "amount", "tuition-adjusted-amount", 16), state, &path)) },
        DvColumn { trail: true, ..listing::numeric(listing::sortable(listing::column(tr, "outstanding", "tuition-outstanding", 16), state, &path)) },
        listing::column(tr, "status", "tuition-filter-status", 12),
    ];
    list.rows = billed
        .iter()
        .map(|c| {
            let href = links.charges.as_ref().map(|to| format!("{to}{}", c.charge_id)).unwrap_or_default();
            let status = tr.t(&format!("tuition-status-{}", c.status));
            Row {
                id: c.charge_id.to_string(),
                name: c.description.clone(),
                cells: vec![
                    Cell::plain(c.description.clone()),
                    Cell::plain(name(&c.student_id)),
                    Cell::ltr_text(money.show(c.adjusted_amount)),
                    Cell::ltr_text(money.show(c.outstanding)),
                    Cell::chip(status_chip(&c.status), status.clone()),
                ],
                second: format!("{} · {status}", name(&c.student_id)),
                actions: RowActions { button: None, items: links.charges.iter().map(|_| RowAction::link("file-text", tr.t("tuition-open-charge"), href.clone())).collect() },
                href,
                testid: format!("charge-{}", c.charge_id),
                data_state: c.status.clone(),
                ..Row::default()
            }
        })
        .collect();

    let columns = vec![
        listing::sortable(listing::column(tr, "date", "tuition-date", 18), state, &path),
        listing::column(tr, "kind", "tuition-kind", 18),
        DvColumn { optional: true, ..listing::column(tr, "method", "tuition-method", 16) },
        DvColumn { trail: true, ..listing::numeric(listing::sortable(listing::column(tr, "paid", "tuition-amount", 18), state, &path)) },
        DvColumn { optional: true, ..listing::numeric(listing::column(tr, "allocated", "tuition-allocated", 18)) },
        listing::column(tr, "receipt", "tuition-receipt-number", 12),
    ];
    let rows = payments
        .iter()
        .map(|p| {
            let mut kind = vec![tr.t(&format!("tuition-payment-kind-{}", p.kind))];
            if p.reversed_by_id.is_some() {
                kind.push(tr.t("tuition-reversed"));
            }
            if let Some(amount) = replaced.get(&p.id) {
                kind.push(format!("{} {}", tr.t("tuition-replaced-by"), money.show(*amount)));
            }
            kind.extend(p.reason.clone().filter(|r| !r.is_empty()));
            let mut method = vec![tr.t(&format!("tuition-method-{}", p.method))];
            method.extend(p.reference.clone().filter(|r| !r.is_empty()));
            let receipt_href = p.receipt.map(|(id, _)| format!("{}{id}", links.receipts)).unwrap_or_default();
            let number = p.receipt.map(|(_, n)| arabic::digits::format_padded(n as u64, 4, tr.digits)).unwrap_or_default();
            let mut items = Vec::new();
            if !receipt_href.is_empty() {
                items.push(RowAction::link("receipt", tr.t("tuition-receipt-number"), receipt_href.clone()));
            }
            if p.reversed_by_id.is_none()
                && p.kind != "reversal"
                && let Some(to) = &links.reverse
            {
                items.push(RowAction { danger: true, ..RowAction::link("undo-2", tr.t("tuition-reverse"), format!("{to}{}/reverse", p.id)) });
            }
            let day = fmt.date(p.received_on);
            Row {
                id: p.id.to_string(),
                name: day.clone(),
                second: kind.join(" · "),
                cells: vec![
                    Cell::plain(day),
                    Cell::plain(kind.join(" · ")),
                    Cell::plain(method.join(" · ")),
                    Cell::ltr_text(money.show(p.amount)),
                    Cell::ltr_text(money.show(p.allocated)),
                    Cell::link(number, receipt_href.clone()),
                ],
                href: receipt_href,
                actions: RowActions { button: None, items },
                testid: format!("payment-{}", p.id),
                data_state: if p.reversed_by_id.is_some() { "reversed".into() } else { p.kind.clone() },
                ..Row::default()
            }
        })
        .collect();
    list.more = vec![Part { heading: tr.t("tuition-payments"), columns, rows, empty: tr.t("tuition-payments-empty") }];
    list.totals = vec![(tr.t("tuition-outstanding"), money.show(outstanding)), (tr.t("tuition-paid-amount"), money.show(received))];
    let totals = [
        vec![tr.t("dv-total"), String::new(), String::new(), money.show(outstanding), String::new()],
        vec![tr.t("dv-total"), String::new(), String::new(), money.show(received), String::new(), String::new()],
    ];
    (list, totals)
}

async fn print_account(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path((_, _, payer)): Ids, body: Bytes) -> Result<Response, Problem> {
    print_payer(auth, &db, &services, payer, &Form::parse(&body)).await
}

/// The document of a payer account, for the web form and the API.
pub(crate) async fn print_payer(auth: Auth, db: &Db, services: &Services, payer: Uuid, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    known_payer(&req, &auth, payer).await?;
    let state = account_state(form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, [charges, payments]) = account_list(&req, &auth, payer, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor));
    let mut table = listing::printed(&list, &state, &fmt, "payer_account", "tuition-payer-title", charges, ids.is_some());
    if let Some(part) = table.more.first_mut() {
        part.total = payments;
    }
    listing::print(req, &auth, &services, form, table).await
}

#[allow(clippy::too_many_arguments)]
async fn respond_account(req: &Request<'_>, auth: &Auth, payer: Uuid, state: &ListState, notice: Option<&str>, new_receipt: Option<Uuid>, typed: &Form, errors: FieldErrors, status: StatusCode) -> Result<Response, Problem> {
    let b = base(&req.actor);
    let (layout, shell, mut f) = frame(req, auth, "tuition-payer-title", "", Some(b.clone())).await?;
    let tr = f.tr;
    f.notice = notice.map(|k| tr.t(k));
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let today = req.actor.school.today;
    let acc = reads::account(&req.tx, today, payer).await.map_err(|e| auth.internal(e))?.unwrap_or_default();
    let billed = reads::balances(&req.tx, today, reads::BalanceFilter { payer: Some(payer), ..Default::default() }).await.map_err(|e| auth.internal(e))?;
    let mut students = reads::payer_students(&req.tx, payer, today).await.map_err(|e| auth.internal(e))?;
    students.extend(billed.iter().map(|c| c.student_id));
    students.sort();
    students.dedup();
    let names = reads::names(&req.tx, &students, &[payer]).await.map_err(|e| auth.internal(e))?;
    let name = |id: &Uuid| names.get(id).cloned().unwrap_or_default();
    f.title = name(&payer);
    f.actions.extend(crate::web::conversations::Writer::load(req).await.map_err(|e| auth.internal(e))?.header(payer, db::conversations::direct::Audience::Guardian));
    let can_record = may(&req.actor, Action::RecordTuition);
    let open_lines = if can_record && acc.credit > 0 { lines(req, auth, payer, 0, typed).await? } else { Vec::new() };
    let mut children: Vec<String> = students.iter().map(name).filter(|n| !n.is_empty()).collect();
    children.sort();
    let (list, _) = account_list(req, auth, payer, state, None).await?;
    let page = AccountPage {
        layout,
        tr,
        shell,
        totals: [
            ("tuition-summary-charged", acc.charged),
            ("tuition-paid-amount", acc.paid),
            ("tuition-outstanding", acc.outstanding),
            ("tuition-summary-overdue", acc.overdue),
            ("tuition-credit", acc.credit),
        ]
        .iter()
        .map(|(k, v)| Detail { label: tr.t(k), value: money.show(*v), ltr: true })
        .collect(),
        children,
        list: listing::paged(list, state, &fmt),
        can_record,
        pay_href: format!("{b}/payers/{payer}/payments/new"),
        refund_href: format!("{b}/payers/{payer}/refunds/new"),
        has_credit: acc.credit > 0,
        allocate_action: format!("{b}/payers/{payer}/allocations"),
        open_lines,
        open: !errors.is_empty(),
        errors: errors_text(tr, &errors),
        new_receipt_href: new_receipt.map(|id| format!("{b}/receipts/{id}")).unwrap_or_default(),
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn account(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Path((_, _, payer)): Ids, Query(q): Q) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    known_payer(&req, &auth, payer).await?;
    let notice = match q.get("notice").map(String::as_str) {
        Some("payment") => Some("tuition-notice-payment"),
        Some("allocated") => Some("tuition-notice-allocated"),
        Some("reversed") => Some("tuition-notice-reversed"),
        Some("refund") => Some("tuition-notice-refund"),
        _ => None,
    };
    let new_receipt = q.get("receipt").and_then(|r| r.parse().ok());
    let state = account_state(q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    if listing::wants_list(&headers) {
        let (list, _) = account_list(&req, &auth, payer, &state, None).await?;
        return listing::fragment(listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor))), &headers);
    }
    respond_account(&req, &auth, payer, &state, notice, new_receipt, &Form::default(), FieldErrors::default(), StatusCode::OK).await
}

/// Spreads `wanted` over the payer's payments that still have credit, oldest first. The payer's
/// credit caps the total: a refund is taken from the pooled credit, not from one payment.
async fn allocate_from_credit(req: &Request<'_>, payer: Uuid, credit: i64, wanted: &[Allocation]) -> Result<(), TuitionError> {
    if wanted.iter().map(|a| a.amount).sum::<i64>() > credit {
        return Err(TuitionError::Rule("allocation_exceeds_payment".into()));
    }
    let mut sources: Vec<(Uuid, i64)> = reads::payments_of(&req.tx, payer)
        .await?
        .into_iter()
        .filter(|p| p.kind == "payment" && p.reversed_by_id.is_none() && p.amount > p.allocated)
        .map(|p| (p.id, p.amount - p.allocated))
        .rev()
        .collect();
    for want in wanted {
        let mut need = want.amount;
        for (payment, left) in sources.iter_mut().filter(|(_, l)| *l > 0) {
            let take = need.min(*left);
            writes::allocate(req, *payment, &[Allocation { charge_id: want.charge_id, amount: take }]).await?;
            *left -= take;
            need -= take;
            if need == 0 {
                break;
            }
        }
        if need > 0 {
            return Err(TuitionError::Rule("allocation_exceeds_payment".into()));
        }
    }
    Ok(())
}

async fn allocate_credit(auth: Auth, Extension(db): Extension<Db>, Path((_, _, payer)): Ids, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    known_payer(&req, &auth, payer).await?;
    let form = Form::parse(&body);
    let mut errors = FieldErrors::default();
    let wanted = typed_allocations(&form, minor(&req), &mut errors);
    if wanted.is_empty() && errors.is_empty() {
        errors.put("allocations", "tuition-error-allocation-empty");
    }
    if !errors.is_empty() {
        return respond_account(&req, &auth, payer, &account_state([]), None, None, &form, errors, StatusCode::UNPROCESSABLE_ENTITY).await;
    }
    let credit = reads::account(&req.tx, req.actor.school.today, payer).await.map_err(|e| auth.internal(e))?.unwrap_or_default().credit;
    match allocate_from_credit(&req, payer, credit, &wanted).await {
        Ok(()) => {
            let to = format!("{}/payers/{payer}?notice=allocated", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => {
            let Some((field, key)) = tuition::field_of(&e) else { return Err(auth.problem(tuition::problem(&e))) };
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            errors.put(if field == "form" { "allocations" } else { field }, key);
            respond_account(&req, &auth, payer, &account_state([]), None, None, &form, errors, StatusCode::UNPROCESSABLE_ENTITY).await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// A payment at the desk

#[derive(Template)]
#[template(path = "finance/payment_new.html")]
#[allow(dead_code)]
struct PaymentPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    action: String,
    methods: Vec<Choice>,
    v: HashMap<String, String>,
    lines: Vec<Line>,
    remainder: String,
    errors: HashMap<&'static str, String>,
}

const PAYMENT_FIELDS: [&str; 5] = ["received_on", "method", "reference", "amount", "replaces"];

async fn respond_payment(req: &Request<'_>, auth: &Auth, payer: Uuid, typed: &Form, fill: bool, errors: FieldErrors, status: StatusCode) -> Result<Response, Problem> {
    let b = base(&req.actor);
    let (layout, shell, mut f) = frame(req, auth, "tuition-record-payment", "", Some(format!("{b}/payers/{payer}"))).await?;
    let tr = f.tr;
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let money = Money::of(&req.actor, tr);
    let mut v: HashMap<String, String> = PAYMENT_FIELDS.iter().map(|k| ((*k).to_string(), typed.text(k))).collect();
    if v["received_on"].is_empty() {
        v.insert("received_on".into(), req.actor.school.today.to_string());
    }
    if v["method"].is_empty() {
        v.insert("method".into(), "cash".into());
    }
    let amount = domain::money::parse(&v["amount"], money.minor_units).unwrap_or(0);
    // "Fill" spreads the amount afresh; otherwise the lines keep what was typed.
    let lines = if fill { lines(req, auth, payer, amount, &Form::default()).await? } else { lines(req, auth, payer, 0, typed).await? };
    let allocated: i64 = lines.iter().filter_map(|l| domain::money::parse(&l.value, money.minor_units).ok()).sum();
    let names = reads::names(&req.tx, &[], &[payer]).await.map_err(|e| auth.internal(e))?;
    f.title = format!("{} · {}", tr.t("tuition-record-payment"), names.get(&payer).cloned().unwrap_or_default());
    let page = PaymentPage {
        layout,
        tr,
        shell,
        action: format!("{b}/payers/{payer}/payments/new"),
        methods: methods(tr),
        remainder: money.show((amount - allocated).max(0)),
        v,
        lines,
        errors: errors_text(tr, &errors),
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn payment_form(auth: Auth, Extension(db): Extension<Db>, Path((_, _, payer)): Ids, Query(q): Q) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    known_payer(&req, &auth, payer).await?;
    let mut q = q;
    // A replacement starts from the reversed original, read here rather than carried in the URL.
    if let Some(original) = q.get("replaces").and_then(|r| r.parse::<Uuid>().ok()) {
        let p = reads::payment(&req.tx, original).await.map_err(|e| auth.internal(e))?.filter(|p| p.payer_guardian_id == payer);
        let p = p.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        let money = Money::of(&req.actor, translator_for_actor(&req.actor));
        q.entry("received_on".into()).or_insert(p.received_on.to_string());
        q.entry("method".into()).or_insert(p.method.clone());
        q.entry("reference".into()).or_insert(p.reference.clone().unwrap_or_default());
        q.entry("amount".into()).or_insert(money.input(p.amount));
    }
    // Pre-fill a single charge when arriving from the follow-up table's Pay action.
    let mut prefilled_charge = false;
    if let Some(charge_id) = q.get("charge").and_then(|c| c.parse::<Uuid>().ok())
        && let Some(c) = reads::balances(&req.tx, req.actor.school.today, reads::BalanceFilter { charge: Some(charge_id), ..Default::default() })
            .await
            .map_err(|e| auth.internal(e))?
            .into_iter()
            .find(|c| c.outstanding > 0)
    {
        let amt = Money::of(&req.actor, translator_for_actor(&req.actor)).input(c.outstanding);
        q.entry("amount".into()).or_insert_with(|| amt.clone());
        q.entry(format!("alloc_{charge_id}")).or_insert(amt);
        prefilled_charge = true;
    }
    let body = q.iter().map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v))).collect::<Vec<_>>().join("&");
    let typed = Form::parse(body.as_bytes());
    respond_payment(&req, &auth, payer, &typed, !prefilled_charge, FieldErrors::default(), StatusCode::OK).await
}

async fn record(auth: Auth, Extension(db): Extension<Db>, Path((_, _, payer)): Ids, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    known_payer(&req, &auth, payer).await?;
    let form = Form::parse(&body);
    let minor = minor(&req);
    let mut errors = FieldErrors::default();
    let received_on = date(&form.text("received_on"));
    if received_on.is_none() {
        errors.put("received_on", "tuition-error-date");
    }
    let method = form.text("method");
    if !METHODS.contains(&method.as_str()) {
        errors.put("method", "problem-validation-failed");
    }
    let reference = form.optional("reference");
    if reference.as_ref().is_some_and(|r| r.chars().count() > 80) {
        errors.put("reference", "tuition-error-reference");
    }
    let amount = tuition::amount(&form.text("amount"), minor, "amount", &mut errors);
    let allocations = typed_allocations(&form, minor, &mut errors);
    let replaces_id = form.optional("replaces").and_then(|r| r.parse().ok());
    let (Some(received_on), Some(amount), true) = (received_on, amount, errors.is_empty()) else {
        return respond_payment(&req, &auth, payer, &form, false, errors, StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    let payment = NewPayment { payer_id: payer, received_on, method: &method, reference: reference.as_deref(), amount, allocations, replaces_id };
    match writes::record_payment(&req, &payment).await {
        Ok(id) => {
            let receipt_id = receipts::for_payment(&req.tx, id).await.map_err(|e| auth.internal(e))?.map(|(r, _)| r);
            let to = match (form.optional("after").as_deref(), receipt_id) {
                (Some("receipt"), Some(r)) => format!("{}/receipts/{r}?all=1", base(&req.actor)),
                _ => {
                    let q = receipt_id.map(|r| format!("&receipt={r}")).unwrap_or_default();
                    format!("{}/payers/{payer}?notice=payment{q}", base(&req.actor))
                }
            };
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => {
            let Some((field, key)) = tuition::field_of(&e) else { return Err(auth.problem(tuition::problem(&e))) };
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            errors.put(if field == "form" { "amount" } else { field }, key);
            respond_payment(&req, &auth, payer, &form, false, errors, StatusCode::UNPROCESSABLE_ENTITY).await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Reversal

#[derive(Template)]
#[template(path = "finance/reverse.html")]
#[allow(dead_code)]
struct ReversePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    action: String,
    facts: Vec<Detail>,
    can_replace: bool,
    reason: String,
    errors: HashMap<&'static str, String>,
}

async fn respond_reverse(req: &Request<'_>, auth: &Auth, id: Uuid, reason: &str, errors: FieldErrors, status: StatusCode) -> Result<Response, Problem> {
    let p = reads::payment(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    if p.kind == "reversal" || p.reversed_by_id.is_some() {
        return Err(auth.problem(ProblemCode::AlreadyReversed));
    }
    let b = base(&req.actor);
    let (layout, shell, mut f) = frame(req, auth, "tuition-reverse-title", "", Some(format!("{b}/payers/{}", p.payer_guardian_id))).await?;
    let tr = f.tr;
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let names = reads::names(&req.tx, &[], &[p.payer_guardian_id]).await.map_err(|e| auth.internal(e))?;
    let page = ReversePage {
        layout,
        tr,
        shell,
        action: format!("{b}/payments/{id}/reverse"),
        facts: vec![
            Detail { label: tr.t("tuition-payer"), value: names.get(&p.payer_guardian_id).cloned().unwrap_or_default(), ltr: false },
            Detail { label: tr.t("tuition-kind"), value: tr.t(&format!("tuition-payment-kind-{}", p.kind)), ltr: false },
            Detail { label: tr.t("tuition-date"), value: fmt.date(p.received_on), ltr: false },
            Detail { label: tr.t("tuition-method"), value: tr.t(&format!("tuition-method-{}", p.method)), ltr: false },
            Detail { label: tr.t("tuition-amount"), value: money.show(p.amount), ltr: true },
        ],
        can_replace: p.kind == "payment",
        reason: reason.to_string(),
        errors: errors_text(tr, &errors),
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn reverse_form(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Ids) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    respond_reverse(&req, &auth, id, "", FieldErrors::default(), StatusCode::OK).await
}

async fn reverse(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Ids, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let form = Form::parse(&body);
    let reason = form.text("reason");
    let mut errors = FieldErrors::default();
    if reason.chars().count() < 3 {
        errors.put("reason", "problem-reason-required");
        return respond_reverse(&req, &auth, id, &reason, errors, StatusCode::UNPROCESSABLE_ENTITY).await;
    }
    let p = reads::payment(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    match writes::reverse_payment(&req, id, &reason).await {
        Ok(_) => {
            let b = base(&req.actor);
            // "Reverse and record the right payment": the payment form, filled from the original.
            let to = if form.get("then") == Some("replace") && p.kind == "payment" {
                format!("{b}/payers/{}/payments/new?replaces={id}", p.payer_guardian_id)
            } else {
                format!("{b}/payers/{}?notice=reversed", p.payer_guardian_id)
            };
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => {
            let Some((field, key)) = tuition::field_of(&e) else { return Err(auth.problem(tuition::problem(&e))) };
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            errors.put(if field == "form" { "reason" } else { field }, key);
            respond_reverse(&req, &auth, id, &reason, errors, StatusCode::UNPROCESSABLE_ENTITY).await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Refund from credit

#[derive(Template)]
#[template(path = "finance/refund_new.html")]
#[allow(dead_code)]
struct RefundPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    action: String,
    credit_text: String,
    methods: Vec<Choice>,
    v: HashMap<String, String>,
    errors: HashMap<&'static str, String>,
}

async fn respond_refund(req: &Request<'_>, auth: &Auth, payer: Uuid, v: HashMap<String, String>, errors: FieldErrors, status: StatusCode) -> Result<Response, Problem> {
    let b = base(&req.actor);
    let (layout, shell, mut f) = frame(req, auth, "tuition-refund-title", "", Some(format!("{b}/payers/{payer}"))).await?;
    let tr = f.tr;
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let money = Money::of(&req.actor, tr);
    let credit = reads::account(&req.tx, req.actor.school.today, payer).await.map_err(|e| auth.internal(e))?.unwrap_or_default().credit;
    let page = RefundPage {
        layout,
        tr,
        shell,
        action: format!("{b}/payers/{payer}/refunds/new"),
        credit_text: format!("{}: {}", tr.t("tuition-credit"), money.show(credit)),
        methods: methods(tr),
        v,
        errors: errors_text(tr, &errors),
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn refund_form(auth: Auth, Extension(db): Extension<Db>, Path((_, _, payer)): Ids) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    known_payer(&req, &auth, payer).await?;
    let mut v = HashMap::new();
    v.insert("received_on".to_string(), req.actor.school.today.to_string());
    v.insert("method".to_string(), "cash".to_string());
    respond_refund(&req, &auth, payer, v, FieldErrors::default(), StatusCode::OK).await
}

async fn refund(auth: Auth, Extension(db): Extension<Db>, Path((_, _, payer)): Ids, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    known_payer(&req, &auth, payer).await?;
    let form = Form::parse(&body);
    let v: HashMap<String, String> = ["received_on", "method", "amount", "reason"].iter().map(|k| ((*k).to_string(), form.text(k))).collect();
    let mut errors = FieldErrors::default();
    let on = date(&v["received_on"]);
    if on.is_none() {
        errors.put("received_on", "tuition-error-date");
    }
    if !METHODS.contains(&v["method"].as_str()) {
        errors.put("method", "problem-validation-failed");
    }
    let amount = tuition::amount(&v["amount"], minor(&req), "amount", &mut errors);
    if v["reason"].chars().count() < 3 {
        errors.put("reason", "problem-reason-required");
    }
    let (Some(on), Some(amount), true) = (on, amount, errors.is_empty()) else {
        return respond_refund(&req, &auth, payer, v, errors, StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    match writes::refund(&req, payer, amount, &v["method"], &v["reason"], on).await {
        Ok(_) => {
            let to = format!("{}/payers/{payer}?notice=refund", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => {
            let Some((field, key)) = tuition::field_of(&e) else { return Err(auth.problem(tuition::problem(&e))) };
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            errors.put(if field == "form" { "amount" } else { field }, key);
            respond_refund(&req, &auth, payer, v, errors, StatusCode::UNPROCESSABLE_ENTITY).await
        }
    }
}
