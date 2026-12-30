//! Cash and transfers (006 T027, FR-015): per method, the net total of a range and the rows behind it.
//! Refunds and reversed payments count negative, each on its own date. The range's received, refunded,
//! reversed and net figures are above the footer and in the document, to check against the drawer.

use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Request;
use db::tuition::reads;
use domain::Action;
use uuid::Uuid;

use super::{Frame, Money, base, frame, guard};
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, DvColumn, Filter, ListDef, ListState, Part, Row, ViewTab};
use crate::forms::Form;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, translator_for_actor};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::Cell;
use crate::web::{listing, no_store, render};

pub fn routes() -> Router<Config> {
    let p = "/s/{slug}/{role}/finance/tuition/reconciliation";
    Router::new().route(p, get(show)).route(&format!("{p}/print"), post(print))
}

const LIST: ListDef<'static> = ListDef { views: &[], filters: &["from", "to"], aliases: &[] };

#[derive(Template)]
#[template(path = "finance/reconciliation.html")]
struct Page {
    layout: Layout,
    shell: Shell,
    f: Frame,
    list: DataView,
}

/// Both methods of a range under one bar, so an empty day reads as zero and not as a missing table,
/// with the total line of each document.
async fn listing_of(req: &Request<'_>, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, [Vec<String>; 2]), db::tuition::TuitionError> {
    let tr = translator_for_actor(&req.actor);
    let today = req.actor.school.today;
    let date = |k: &str| NaiveDate::parse_from_str(state.filter(k), "%Y-%m-%d").ok();
    let from = date("from").unwrap_or(today);
    let to = date("to").unwrap_or(from.max(today));
    let b = base(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let found = reads::reconciliation(&req.tx, from, to).await?;
    let action = format!("{b}/reconciliation");
    let mut list = listing::empty_list(tr, "reconciliation", tr.t("tuition-reconciliation-title"), action.clone(), state, tr.t("tuition-payments-empty"));
    list.filters = [("from", "tuition-from", from), ("to", "tuition-to", to)]
        .map(|(name, label, day)| Filter { name: name.into(), label: tr.t(label), date: true, value: day.to_string(), remove_href: state.without(&action, name), ..Filter::default() })
        .into();
    list.filters.iter_mut().for_each(|f| f.write_day(&fmt));
    // «اليوم» and «هذا الشهر»: shortcuts to a range, without a count.
    let first = chrono::Datelike::with_day(&today, 1).unwrap_or(today);
    list.views = [("tuition-range-today", today), ("tuition-range-month", first)]
        .map(|(key, start)| ViewTab { label: tr.t(key), href: format!("{action}?from={start}&to={today}"), selected: (from, to) == (start, today), ..ViewTab::default() })
        .into();
    // Signs come from the query. A reversed refund is money back in, so it lowers what was refunded.
    let chosen: Vec<_> = found.iter().flat_map(|t| &t.payments).filter(|p| listing::chosen(ids, p.id)).collect();
    let sum = |kind: &str| chosen.iter().filter(|p| p.kind == kind).map(|p| p.amount).sum::<i64>();
    list.totals = [
        ("tuition-received-net", sum("payment")),
        ("tuition-refunded-total", sum("refund")),
        ("tuition-reversed-total", sum("reversal")),
        ("tuition-net-total", chosen.iter().map(|p| p.amount).sum()),
    ]
    .map(|(key, amount)| (tr.t(key), money.show(amount)))
    .into();
    let block = |method: &str| {
        let payments: Vec<_> = found.iter().filter(|t| t.method == method).flat_map(|t| &t.payments).filter(|p| listing::chosen(ids, p.id)).collect();
        let total = money.show(payments.iter().map(|p| p.amount).sum());
        let rows = payments
            .iter()
            .map(|p| {
                let day = fmt.date(p.received_on);
                let receipt_href = p.receipt.map(|(id, _)| format!("{b}/receipts/{id}")).unwrap_or_default();
                let number = p.receipt.map(|(_, n)| arabic::digits::format_padded(n as u64, 4, tr.digits)).unwrap_or_default();
                let kind = [tr.t(&format!("tuition-payment-kind-{}", p.kind)), p.reference.clone().unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                Row {
                    id: p.id.to_string(),
                    name: day.clone(),
                    second: [kind.clone(), number.clone(), p.payer.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                    cells: vec![Cell::plain(day), Cell::link(p.payer.clone(), format!("{b}/payers/{}", p.payer_guardian_id)), Cell::plain(kind), Cell::ltr_text(money.show(p.amount)), Cell::link(number, receipt_href.clone())],
                    href: receipt_href,
                    testid: format!("recon-{}", p.id),
                    data_state: p.kind.clone(),
                    ..Row::default()
                }
            })
            .collect::<Vec<_>>();
        (format!("{}: {total}", tr.t(&format!("tuition-method-{method}"))), rows, vec![tr.t("dv-total"), String::new(), String::new(), total, String::new()])
    };
    let columns = || {
        vec![
            listing::column(tr, "date", "tuition-date", 18),
            listing::column(tr, "payer", "tuition-payer", 0),
            listing::column(tr, "kind", "tuition-kind", 22),
            DvColumn { trail: true, ..listing::numeric(listing::column(tr, "amount", "tuition-amount", 16)) },
            listing::column(tr, "receipt", "tuition-receipt-number", 14),
        ]
    };
    let (heading, rows, cash) = block("cash");
    (list.heading, list.rows, list.columns) = (heading, rows, columns());
    let (heading, rows, transfer) = block("transfer");
    list.more = vec![Part { heading, columns: columns(), rows, empty: tr.t("tuition-payments-empty") }];
    Ok((list, [cash, transfer]))
}

async fn show(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<Vec<(String, String)>>, headers: HeaderMap) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (list, _) = listing_of(&req, &state, None).await.map_err(|e| auth.internal(e))?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let (layout, shell, f) = frame(&req, &auth, "tuition-reconciliation-title", "reconciliation", None).await?;
    Ok(no_store(render(StatusCode::OK, &Page { layout, shell, f, list }, &headers)?))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    print_range(req, &auth, &services, &Form::parse(&body)).await
}

/// The document of a posted range and selection, for the web and the API.
pub(crate) async fn print_range(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    guard(auth, &req.actor, Action::ViewTuition)?;
    let state = ListState::parse(LIST, form.pairs());
    let ids = listing::selection(form);
    let (list, [cash, transfer]) = listing_of(&req, &state, ids.as_deref()).await.map_err(|e| auth.internal(e))?;
    let fmt = SchoolFormat::new(&req.actor.school, list.tr);
    let mut table = listing::printed(&list, &state, &fmt, "reconciliation", "tuition-reconciliation-title", cash, ids.is_some());
    if let Some(part) = table.more.first_mut() {
        part.total = transfer;
    }
    table.chips.extend(list.totals.iter().map(|(label, amount)| format!("{label}: \u{2066}{amount}\u{2069}")));
    listing::print(req, auth, services, form, table).await
}
