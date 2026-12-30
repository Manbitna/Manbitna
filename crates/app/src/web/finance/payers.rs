//! A payer's account and the desk (006 T020, T021, T023; US2, US3; FR-006, FR-007, FR-010).
//!
//! - `GET payers/{guardianId}`: the children, the charges billed to the payer with their status, the
//!   payments (a reversed one marked, with its replacement), the unapplied credit and totals.
//! - `GET/POST payers/{guardianId}/payments/new`: a payment with one allocation line per open charge
//!   the payer may pay (billed to them, or of a child they are a current payer of). The amount fills
//!   them as it is typed, oldest due first and `?charge=` before the others; the "fill" button does it
//!   without scripts. What is left becomes credit, confirmed when an open charge could take it.
//!   `request` is the id of the payment to be: the same form records once (FR-018).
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
use axum::extract::{Path, Query, State};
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
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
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

/// Spreads `amount` over open charges `(id, owed)` in their order, `first` before the others.
fn spread(open: &[(Uuid, i64)], amount: i64, first: Option<Uuid>) -> HashMap<Uuid, i64> {
    let mut left = amount;
    let (head, rest): (Vec<_>, Vec<_>) = open.iter().copied().partition(|(id, _)| Some(*id) == first);
    head.into_iter()
        .chain(rest)
        .map(|(id, owed)| {
            let part = left.min(owed).max(0);
            left -= part;
            (id, part)
        })
        .collect()
}

/// The open charges the payer may pay, oldest due first, and their total. `fill` spreads an amount over
/// them, `first` before the others; a value already typed in `typed` wins.
async fn lines(req: &Request<'_>, auth: &Auth, payer: Uuid, fill: i64, first: Option<Uuid>, typed: &Form) -> Result<(Vec<Line>, i64), Problem> {
    let tr = translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let open = reads::payable(&req.tx, req.actor.school.today, payer).await.map_err(|e| auth.internal(e))?;
    let students: Vec<Uuid> = open.iter().map(|b| b.student_id).collect();
    let names = reads::names(&req.tx, &students, &[]).await.map_err(|e| auth.internal(e))?;
    let filled = spread(&open.iter().map(|b| (b.charge_id, b.outstanding)).collect::<Vec<_>>(), fill, first);
    let list = open
        .iter()
        .map(|b| {
            let name = format!("alloc_{}", b.charge_id);
            let auto = filled.get(&b.charge_id).copied().unwrap_or(0);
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
        .collect();
    Ok((list, open.iter().map(|b| b.outstanding).sum()))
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

const ACCOUNT: ListDef<'static> = ListDef { views: &[], filters: &["month"], aliases: &[] };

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
    let signs: HashMap<Uuid, i64> = payments.iter().map(|p| (p.id, reads::signed(p, &payments))).collect();
    let signed = |p: &reads::Payment| signs.get(&p.id).copied().unwrap_or(p.amount);

    billed.retain(|c| keep(c) && chosen_month.is_none_or(|m| c.period_month.map(first_of) == Some(m)) && listing::chosen(ids, c.charge_id));
    payments.retain(|p| chosen_month.is_none_or(|m| first_of(p.received_on) == m) && listing::chosen(ids, p.id));
    let outstanding: i64 = billed.iter().map(|c| c.outstanding).sum();
    let received: i64 = payments.iter().map(signed).sum();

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
        listing::column(tr, "student", "tuition-student", 26),
        DvColumn { optional: true, ..listing::numeric(listing::column(tr, "amount", "tuition-adjusted-amount", 16)) },
        DvColumn { trail: true, ..listing::numeric(listing::column(tr, "outstanding", "tuition-outstanding", 16)) },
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
        listing::column(tr, "date", "tuition-date", 18),
        listing::column(tr, "kind", "tuition-kind", 18),
        DvColumn { optional: true, ..listing::column(tr, "method", "tuition-method", 16) },
        DvColumn { trail: true, ..listing::numeric(listing::column(tr, "paid", "tuition-amount", 18)) },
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
            let receipt_href = p.receipt.map(|(id, _)| format!("{}{id}?all=1", links.receipts)).unwrap_or_default();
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
                    Cell::ltr_text(money.show(signed(p))),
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
    list.totals = vec![(tr.t("tuition-outstanding"), money.show(outstanding)), (tr.t("tuition-received-net"), money.show(received))];
    let totals = [
        vec![tr.t("dv-total"), String::new(), String::new(), money.show(outstanding), String::new()],
        vec![tr.t("dv-total"), String::new(), String::new(), money.show(received), String::new(), String::new()],
    ];
    (list, totals)
}

async fn print_account(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path((_, _, payer)): Ids, body: Bytes) -> Result<Response, Problem> {
    print_payer(auth, &db, &services, payer, &Form::parse(&body)).await
}

/// Whose account a printed statement is, its children and its totals, first under the title (FR-012).
pub(crate) fn about(tr: Translator, money: &Money<'_>, payer: &str, children: &[String], acc: &reads::Account) -> Vec<String> {
    let mut out = vec![format!("{}: {payer}", tr.t("tuition-payer"))];
    if !children.is_empty() {
        out.push(format!("{}: {}", tr.t("tuition-children"), children.join("، ")));
    }
    out.extend(
        [("tuition-summary-charged", acc.charged), ("tuition-paid-amount", acc.paid), ("tuition-outstanding", acc.outstanding), ("tuition-credit", acc.credit)]
            .map(|(key, amount)| format!("{}: \u{2066}{}\u{2069}", tr.t(key), money.show(amount))),
    );
    out
}

/// The payer's name and their children's: those they pay for now and those behind their charges.
async fn family(req: &Request<'_>, auth: &Auth, payer: Uuid) -> Result<(String, Vec<String>), Problem> {
    let today = req.actor.school.today;
    let mut students = reads::payer_students(&req.tx, payer, today).await.map_err(|e| auth.internal(e))?;
    let billed = reads::balances(&req.tx, today, reads::BalanceFilter { payer: Some(payer), ..Default::default() }).await.map_err(|e| auth.internal(e))?;
    students.extend(billed.iter().map(|c| c.student_id));
    students.sort();
    students.dedup();
    let mut names = reads::names(&req.tx, &students, &[payer]).await.map_err(|e| auth.internal(e))?;
    let name = names.remove(&payer).unwrap_or_default();
    let mut children: Vec<String> = names.into_values().filter(|n| !n.is_empty()).collect();
    children.sort();
    Ok((name, children))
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
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let (name, children) = family(&req, &auth, payer).await?;
    let acc = reads::account(&req.tx, req.actor.school.today, payer).await.map_err(|e| auth.internal(e))?.unwrap_or_default();
    let mut table = listing::printed(&list, &state, &fmt, "payer_account", "tuition-payer-title", charges, ids.is_some());
    table.chips.splice(0..0, about(tr, &Money::of(&req.actor, tr), &name, &children, &acc));
    table.for_family = true;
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
    let (name, children) = family(req, auth, payer).await?;
    f.title = name;
    f.actions.extend(crate::web::conversations::Writer::load(req).await.map_err(|e| auth.internal(e))?.header(payer, db::conversations::direct::Audience::Guardian));
    let can_record = may(&req.actor, Action::RecordTuition);
    let open_lines = if can_record && acc.credit > 0 { lines(req, auth, payer, 0, None, typed).await?.0 } else { Vec::new() };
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
        new_receipt_href: new_receipt.map(|id| format!("{b}/receipts/{id}?all=1")).unwrap_or_default(),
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
        Some("repeated") => Some("tuition-payment-repeated"),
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
    /// What every open charge adds up to, shown and as the amount field takes it.
    open_total: String,
    pay_all: String,
    /// The box that keeps a remainder as credit is on the form.
    ask_credit: bool,
    errors: HashMap<&'static str, String>,
}

const PAYMENT_FIELDS: [&str; 7] = ["received_on", "method", "reference", "amount", "replaces", "request", "charge"];
const UNALLOCATED: &str = "tuition-unallocated-confirm";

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
    let (lines, open) = if fill { lines(req, auth, payer, amount, v["charge"].parse().ok(), &Form::default()).await? } else { lines(req, auth, payer, 0, None, typed).await? };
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
        open_total: money.show(open),
        pay_all: money.input(open),
        ask_credit: errors.0.get("allocations") == Some(&UNALLOCATED) || (!errors.is_empty() && typed.text("keep_credit") == "1"),
        v,
        lines,
        errors: errors_text(tr, &errors),
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// The account of the payer of `request` when it is already a payment: a used form leads there.
async fn already(req: &Request<'_>, auth: &Auth, request: Option<Uuid>) -> Result<Option<Response>, Problem> {
    let Some(request) = request else { return Ok(None) };
    let found = reads::payment(&req.tx, request).await.map_err(|e| auth.internal(e))?;
    Ok(found.map(|p| see_other(&format!("{}/payers/{}?notice=repeated", base(&req.actor), p.payer_guardian_id))))
}

async fn payment_form(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, payer)): Ids, Query(mut q): Q) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    known_payer(&req, &auth, payer).await?;
    let query = |q: &HashMap<String, String>| q.iter().map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v))).collect::<Vec<_>>().join("&");
    // The id is in the address, so Back asks for the same form again (FR-018).
    let Some(request) = q.get("request").and_then(|r| r.parse::<Uuid>().ok()) else {
        q.insert("request".into(), uuid_v7((config.now_ms)()).to_string());
        return Ok(see_other(&format!("{}/payers/{payer}/payments/new?{}", base(&req.actor), query(&q))));
    };
    if let Some(used) = already(&req, &auth, Some(request)).await? {
        return Ok(used);
    }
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
    // From a fee row: its amount, unless another was typed.
    if let Some(charge_id) = q.get("charge").and_then(|c| c.parse::<Uuid>().ok())
        && !q.contains_key("amount")
        && let Some(c) = reads::balances(&req.tx, req.actor.school.today, reads::BalanceFilter { charge: Some(charge_id), ..Default::default() })
            .await
            .map_err(|e| auth.internal(e))?
            .into_iter()
            .find(|c| c.outstanding > 0)
    {
        q.insert("amount".into(), Money::of(&req.actor, translator_for_actor(&req.actor)).input(c.outstanding));
    }
    // `manual`: a line was changed by hand, so only what is left is computed again.
    let fill = !q.contains_key("manual");
    respond_payment(&req, &auth, payer, &Form::parse(query(&q).as_bytes()), fill, FieldErrors::default(), StatusCode::OK).await
}

async fn record(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<crate::jobs::EventsQueue>>,
    Path((_, _, payer)): Ids,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    known_payer(&req, &auth, payer).await?;
    let form = Form::parse(&body);
    let request_id = form.optional("request").and_then(|r| r.parse().ok());
    // Before the checks below: a repeat finds its charges paid and would be asked about a remainder.
    if let Some(used) = already(&req, &auth, request_id).await? {
        return Ok(used);
    }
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
    // Money kept as credit while an open charge could take it is confirmed first (FR-007).
    let allocated: i64 = allocations.iter().map(|a| a.amount).sum();
    if form.text("keep_credit") != "1" && amount > allocated {
        let open: i64 = reads::payable(&req.tx, req.actor.school.today, payer).await.map_err(|e| auth.internal(e))?.iter().map(|b| b.outstanding).sum();
        if open > allocated {
            errors.put("allocations", UNALLOCATED);
            return respond_payment(&req, &auth, payer, &form, allocations.is_empty(), errors, StatusCode::UNPROCESSABLE_ENTITY).await;
        }
    }
    let payment = NewPayment { payer_id: payer, received_on, method: &method, reference: reference.as_deref(), amount, allocations, replaces_id, request_id };
    match writes::record_payment(&req, &payment).await {
        Ok(id) => {
            let intent = db::inbox::dispatch::feature_intent_for_source(&req, "payments", id)
                .await
                .map_err(|e| auth.internal(e))?;
            let school = req.actor.school_id;
            let receipt_id = receipts::for_payment(&req.tx, id).await.map_err(|e| auth.internal(e))?.map(|(r, _)| r);
            let to = match (form.optional("after").as_deref(), receipt_id) {
                (Some("receipt"), Some(r)) => format!("{}/receipts/{r}?all=1", base(&req.actor)),
                _ => {
                    let q = receipt_id.map(|r| format!("&receipt={r}")).unwrap_or_default();
                    format!("{}/payers/{payer}?notice=payment{q}", base(&req.actor))
                }
            };
            req.commit().await.map_err(|e| auth.internal(e))?;
            crate::obs::biz(crate::obs::BizEvent::PaymentRecorded, Some(crate::obs::BizMode::Payment), 1);
            if receipt_id.is_some() {
                crate::obs::biz(crate::obs::BizEvent::ReceiptIssued, None, 1);
            }
            crate::inbox::delivery::announce(queue.as_ref().map(|q| &q.0), school, intent).await;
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
            crate::obs::biz(crate::obs::BizEvent::PaymentReversed, Some(crate::obs::BizMode::Reversal), 1);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_fills_the_chosen_charge_then_the_oldest() {
        let [a, b, c] = [1, 2, 3].map(Uuid::from_u128);
        let open = [(a, 500), (b, 300), (c, 200)];
        let of = |amount, first| {
            let m = spread(&open, amount, first);
            [m[&a], m[&b], m[&c]]
        };
        assert_eq!(of(600, None), [500, 100, 0]);
        assert_eq!(of(400, Some(c)), [200, 0, 200]);
        assert_eq!(of(5000, None), [500, 300, 200], "never more than is owed");
        assert_eq!(of(0, Some(b)), [0, 0, 0]);
    }
}
