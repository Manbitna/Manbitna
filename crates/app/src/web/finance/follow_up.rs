//! The follow-up (006 T026, FR-014, US5): who has not paid.
//!
//! - `GET …/finance/tuition`: the data view (046 T019): overdue (default), due this month, paid, all, with
//!   one line of totals. `by=student` still groups an old address by pupil.
//! - `GET …/finance/tuition/payers`: pick a payer by name, to record a payment.

use std::collections::HashMap;

use askama::Template;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::Datelike;
use db::tuition::{TuitionError, reads};
use domain::Action;
use i18n::Translator;

use super::charges::status_chip;
use super::{Frame, Money, base, frame, guard, may, month_value};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::data_view::{Action as RowAction, ListDef, ListState, Row, RowActions};
use crate::forms::Form;
use crate::queue::{self, Item, Spec};
use crate::ui::Cell;
use crate::web::directory_print::MAX_ROWS;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/finance/tuition", get(list))
        .route("/s/{slug}/{role}/finance/tuition/print", post(print))
        .route("/s/{slug}/{role}/finance/tuition/payers", get(pick_payer))
}

type Q = Query<HashMap<String, String>>;

/// The finance block of the office and finance officer homes (006 T028).
pub(crate) struct HomeBlock {
    pub href: String,
    pub overdue_href: String,
    pub overdue_line: String,
    pub overdue_count: i64,
}

pub(crate) async fn home_block(req: &db::context::Request<'_>, auth: &Auth) -> Result<HomeBlock, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let b = base(&req.actor);
    let summary = reads::summary(&req.tx, req.actor.school.today).await.map_err(|e| auth.internal(e))?;
    Ok(HomeBlock {
        overdue_line: format!("{}: {} · {}", tr.t("tuition-home-overdue"), fmt.digits(&summary.overdue_charges.to_string()), money.show(summary.overdue)),
        overdue_count: summary.overdue_charges,
        overdue_href: format!("{b}?status=overdue"),
        href: b,
    })
}

const SORTS: [&str; 3] = ["order", "student", "amount"];
pub(crate) const DEF: ListDef<'static> = ListDef {
    views: &["overdue", "month", "paid", "all"],
    filters: &["month", "group"],
    sorts: &SORTS,
    // 006's addresses filtered by status.
    aliases: &[("status", "overdue", "view", "overdue"), ("status", "due", "view", "month"), ("status", "paid", "view", "paid"), ("status", "*", "view", "all")],
};

pub(crate) fn spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "followup",
        base,
        title_key: "tuition-followup-title",
        views: vec![("overdue", tr.t("tuition-status-overdue")), ("month", tr.t("tuition-view-month")), ("paid", tr.t("tuition-status-paid")), ("all", tr.t("behaviour-filter-all"))],
        filters: vec![("month", tr.t("tuition-filter-month")), ("group", tr.t("tuition-filter-group"))],
        columns: vec![("student", tr.t("tuition-student"), 0), ("payer", tr.t("tuition-payer"), 22), ("due", tr.t("tuition-col-due"), 18), ("amount", tr.t("tuition-outstanding"), 16), ("status", tr.t("tuition-filter-status"), 12)],
        search_label: Some(tr.t("tuition-filter-search")),
        empty: tr.t("tuition-followup-empty"),
    }
}

/// One page of the view as list items, with everything counted and summed in SQL.
pub(crate) struct Loaded {
    pub items: Vec<Item>,
    pub page: reads::FollowViewPage,
    /// One item per filter choice, for the bar.
    pub choices: Vec<Item>,
    pub paged: queue::Paged,
}

/// The rows of `state`: `limit` of them from `offset`, cut to the selected `ids`.
pub(crate) async fn load(
    req: &db::context::Request<'_>,
    tr: Translator,
    state: &ListState,
    (by_student, programme): (bool, Option<uuid::Uuid>),
    ids: Option<Vec<uuid::Uuid>>,
    offset: i64,
    limit: usize,
) -> Result<Loaded, TuitionError> {
    let today = req.actor.school.today;
    // A filter value that cannot be read matches nothing.
    let month = Some(state.filter("month")).filter(|v| !v.is_empty()).map(|v| format!("{v}-01").parse().unwrap_or(chrono::NaiveDate::MIN));
    let group = Some(state.filter("group")).filter(|v| !v.is_empty()).map(|v| v.parse().unwrap_or(uuid::Uuid::nil()));
    let query = reads::FollowView {
        by_student,
        programme,
        view: state.view.clone(),
        search: arabic::normalise::normalise(&state.q),
        month,
        group,
        sort: state.sort.clone(),
        desc: state.desc,
        ids,
        offset,
        limit: limit as i64,
    };
    let page = reads::follow_view(&req.tx, today, &query).await?;
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let b = base(&req.actor);
    let can_record = may(&req.actor, Action::RecordTuition);
    let month_name = |d: chrono::NaiveDate| format!("{} {}", fmt.month_name(d.month()), fmt.digits(&d.year().to_string()));
    let choice = |filters| Item { filters, ..Item::default() };
    let choices = page
        .months
        .iter()
        .map(|m| choice(vec![("month", month_value(*m), month_name(*m))]))
        .chain(page.groups.iter().map(|(id, label)| choice(vec![("group", id.to_string(), label.clone())])))
        .collect();
    let items = page
        .rows
        .iter()
        .map(|r| {
            let due = r.next_due_on.map(|d| fmt.date(d)).unwrap_or_else(|| r.period_month.map(month_name).unwrap_or_default());
            let payer = format!("{b}/payers/{}", r.payer_guardian_id);
            let href = if by_student { payer.clone() } else { format!("{b}/charges/{}", r.key) };
            let pay = format!("{b}/payers/{}/payments/new", r.payer_guardian_id);
            let button = if r.outstanding > 0 && can_record {
                let pay = if by_student { pay } else { format!("{pay}?charge={}", r.key) };
                Some(RowAction::link("banknote", tr.t("tuition-pay-action"), pay))
            } else {
                r.receipt_id.map(|id| RowAction::link("printer", tr.t("receipt-print"), format!("{b}/receipts/{id}")))
            };
            Item {
                id: r.key,
                amount: r.outstanding,
                row: Row {
                    name: r.student.clone(),
                    href,
                    cells: vec![
                        Cell::plain(r.student.clone()),
                        Cell::plain(r.payer.clone()),
                        Cell::plain(due.clone()),
                        Cell::ltr_text(money.show(r.outstanding)),
                        Cell::chip(status_chip(&r.status), tr.t(&format!("tuition-status-{}", r.status))),
                    ],
                    // The amount and the date first: a long name is what a narrow row cuts.
                    second: format!("{} · {} · {}", money.show(r.outstanding), r.next_due_on.map(|d| fmt.day_month(d)).unwrap_or_else(|| due.clone()), r.payer),
                    actions: RowActions { button, items: vec![RowAction::link("wallet", tr.t("tuition-open-account"), payer)] },
                    ..Row::default()
                },
                ..Item::default()
            }
        })
        .collect();
    let counts = vec![("overdue", page.overdue_count), ("month", page.month_count), ("paid", page.paid_count), ("all", page.all)];
    let total = counts.iter().find(|c| c.0 == state.view).map_or(page.all, |c| c.1) as usize;
    let paged = queue::Paged { offset: usize::try_from(offset).unwrap_or(0).min(total), total, counts };
    Ok(Loaded { items, page, choices, paged })
}

/// The line of totals of what the state shows.
pub(crate) fn totals(tr: Translator, money: &Money<'_>, state: &ListState, page: &reads::FollowViewPage) -> Vec<(String, i64, String)> {
    let line = |key: &str, v: i64| (tr.t(key), v, money.show(v));
    if state.view == "paid" {
        vec![line("tuition-paid-amount", page.paid)]
    } else {
        vec![line("tuition-outstanding", page.outstanding), line("tuition-summary-overdue", page.overdue)]
    }
}

fn old_params<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> (bool, Option<uuid::Uuid>) {
    pairs.fold((false, None), |(by, programme), (k, v)| match k {
        "by" => (v == "student", programme),
        "programme" => (by, v.parse().ok()),
        _ => (by, programme),
    })
}

async fn list(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, Query(q): Query<Vec<(String, String)>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let (_, _, f) = frame(&req, &auth, "tuition-followup-title", "followup", None).await?;
    let tr = f.tr;
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let b = base(&req.actor);
    let pairs = || q.iter().map(|(k, v)| (k.as_str(), v.as_str()));
    let state = ListState::parse(DEF, pairs());
    let found = load(&req, tr, &state, old_params(pairs()), None, state.offset(), queue::PAGE).await.map_err(|e| auth.internal(e))?;
    let line = totals(tr, &money, &state, &found.page);
    let mut data = queue::view_of(tr, &fmt, &state, &spec(tr, b), &SORTS, found.items.iter().collect(), found.paged, &found.choices);
    data.totals = line.into_iter().map(|t| (t.0, t.2)).collect();
    let frame = queue::Frame { actions: f.actions, tabs: f.tabs, notice: f.notice, problem: f.problem, ..Default::default() };
    queue::respond(&req, &auth, &headers, data, "tuition-followup-title", frame).await
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: axum::body::Bytes) -> Result<Response, Problem> {
    print_list(auth, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(auth: Auth, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let pairs = || form.pairs().filter(|(k, _)| *k != "cursor");
    let state = ListState::parse(DEF, pairs());
    let ids = queue::selection(form);
    let selected = ids.is_some();
    let found = load(&req, tr, &state, old_params(pairs()), ids, 0, MAX_ROWS).await.map_err(|e| auth.internal(e))?;
    // Unselected rows are not counted by a view, so a cut list is one that fills the limit and has more.
    let truncated = found.items.len() == MAX_ROWS && (selected || found.paged.total > MAX_ROWS);
    let mut table = queue::table_of(tr, &fmt, &state, &spec(tr, String::new()), found.items.iter().collect(), truncated, selected, &found.choices);
    let sum = totals(tr, &money, &state, &found.page).remove(0);
    table.total = vec![sum.0, String::new(), String::new(), sum.2, String::new()];
    crate::web::directory_print::table(req, &auth, services, table).await
}

#[derive(Template)]
#[template(path = "finance/payers.html")]
#[allow(dead_code)]
struct PickPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    action: String,
    q: String,
    /// (name, account link)
    found: Vec<(String, String)>,
}

/// How many payers the picker lists before asking for a name.
const PICK_LIMIT: i64 = 30;

async fn pick_payer(auth: Auth, Extension(db): Extension<Db>, Query(q): Q) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let b = base(&req.actor);
    let (layout, shell, f) = frame(&req, &auth, "tuition-pick-payer", "", Some(b.clone())).await?;
    let query = q.get("q").map(|s| s.trim().to_string()).unwrap_or_default();
    let name = Some(arabic::normalise(&query)).filter(|n| !n.is_empty());
    let found = reads::payers(&req.tx, req.actor.school.today, name.as_deref(), PICK_LIMIT)
        .await
        .map_err(|e| auth.internal(e))?
        .into_iter()
        .map(|(id, name)| (name, format!("{b}/payers/{id}")))
        .collect();
    let tr = f.tr;
    let page = PickPage { layout, tr, shell, action: format!("{b}/payers"), q: query, found, f };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
