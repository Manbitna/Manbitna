//! The follow-up (006 T026, FR-014, US5): who has not paid.
//!
//! - `GET …/finance/tuition`: the data view (046 T019): overdue (default), due this month, paid, all, with
//!   one line of totals. `by=family` gives one row per payer with their months and, for a holder of the
//!   contact permission, their number; `by=student` still groups an old address by pupil. A row leads to
//!   the conversation with a draft to edit: nothing is sent from here (FR-014).

use axum::extract::Query;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::conversations::direct::Audience;
use db::tuition::{TuitionError, reads};
use domain::Action;
use i18n::Translator;

use super::charges::status_chip;
use super::{Money, base, frame, guard, may, month_text, month_value};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::render::SchoolFormat;
use crate::data_view::{Action as RowAction, ListDef, ListState, Row, RowActions};
use crate::forms::Form;
use crate::queue::{self, Item, Spec};
use crate::ui::{Cell, Stat};
use crate::web::directory_print::MAX_ROWS;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/finance/tuition", get(list))
        .route("/s/{slug}/{role}/finance/tuition/print", post(print))
}

/// The finance block of the office and finance officer homes (006 T028).
pub(crate) struct HomeBlock {
    pub href: String,
    pub overdue_href: String,
    pub overdue_line: String,
    pub overdue_count: i64,
    /// The finance officer's whole home (012 FR-025); `None` on an office home.
    pub finance: Option<FinanceHome>,
}

pub(crate) struct FinanceHome {
    pub figures: Vec<Stat>,
    /// Today's receipts: the method and its net total.
    pub today: Vec<(String, String)>,
    pub recent: Vec<RecentPayment>,
}

pub(crate) struct RecentPayment {
    pub payer: String,
    pub detail: String,
    pub amount: String,
    pub href: String,
}

/// How many payments the finance home lists.
pub(crate) const RECENT: i64 = 5;

pub(crate) async fn home_block(req: &db::context::Request<'_>, auth: &Auth) -> Result<HomeBlock, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let b = base(&req.actor);
    let summary = reads::summary(&req.tx, req.actor.school.today).await.map_err(|e| auth.internal(e))?;
    let amount = |minor: i64| format!("\u{2066}{}\u{2069}", money.show(minor));
    let finance = if req.actor.role == domain::Role::FinanceOfficer {
        let paid = reads::home_payments(&req.tx, req.actor.school.today, RECENT).await.map_err(|e| auth.internal(e))?;
        let figure = |key: &str, minor: i64| Stat { value: amount(minor), label: tr.t(key), kind: String::new() };
        Some(FinanceHome {
            figures: vec![figure("tuition-outstanding", summary.outstanding), figure("tuition-home-overdue", summary.overdue), figure("home-fees-collected-month", summary.collected_month)],
            today: paid.today.iter().map(|(method, total)| (tr.t(&format!("tuition-method-{method}")), amount(*total))).collect(),
            recent: paid
                .recent
                .into_iter()
                .map(|p| RecentPayment {
                    detail: format!("{} · {}", fmt.date(p.received_on), tr.t(&format!("tuition-payment-kind-{}", p.kind))),
                    amount: amount(if p.kind == "refund" { -p.amount } else { p.amount }),
                    href: format!("{b}/payers/{}", p.payer_guardian_id),
                    payer: p.payer,
                })
                .collect(),
        })
    } else {
        None
    };
    Ok(HomeBlock {
        finance,
        overdue_line: format!("{}: {} · {}", tr.t("tuition-home-overdue"), fmt.digits(&summary.overdue_charges.to_string()), money.show(summary.overdue)),
        overdue_count: summary.overdue_charges,
        overdue_href: format!("{b}?status=overdue"),
        href: b,
    })
}

const SORTS: [&str; 3] = ["order", "student", "amount"];
pub(crate) const DEF: ListDef<'static> = ListDef {
    views: &["overdue", "month", "paid", "all"],
    filters: &["month", "group", "by"],
    // 006's addresses filtered by status.
    aliases: &[("status", "overdue", "view", "overdue"), ("status", "due", "view", "month"), ("status", "paid", "view", "paid"), ("status", "*", "view", "all")],
};

pub(crate) fn spec(tr: Translator, base: String, state: &ListState, contact: bool) -> Spec {
    let family = state.filter("by") == "family";
    let amount = match state.view.as_str() {
        "paid" => "tuition-paid-amount",
        "overdue" if family => "tuition-summary-overdue",
        _ => "tuition-outstanding",
    };
    let columns = if family {
        let mut columns = vec![("payer", tr.t("tuition-payer"), 18), ("student", tr.t("tuition-children"), 0), ("months", tr.t("tuition-months"), 18), ("amount", tr.t(amount), 14), ("status", tr.t("tuition-filter-status"), 12)];
        if contact {
            // Narrower, so that the number and the children both fit.
            for (at, width) in [(0, 16), (2, 12), (4, 10)] {
                columns[at].2 = width;
            }
            columns.insert(3, ("phone", tr.t("guardians-col-number"), 14));
        }
        columns
    } else {
        vec![("student", tr.t("tuition-student"), 0), ("payer", tr.t("tuition-payer"), 18), ("due", tr.t("tuition-col-due"), 14), ("amount", tr.t(amount), 14), ("status", tr.t("tuition-filter-status"), 12)]
    };
    Spec {
        id: "followup",
        base,
        title_key: "tuition-followup-title",
        views: vec![("overdue", tr.t("tuition-status-overdue")), ("month", tr.t("tuition-view-month")), ("paid", tr.t("tuition-status-paid")), ("all", tr.t("behaviour-filter-all"))],
        filters: vec![("month", tr.t("tuition-filter-month")), ("group", tr.t("tuition-filter-group")), ("by", tr.t("tuition-view"))],
        columns,
        search_label: Some(tr.t("tuition-filter-search")),
        empty: tr.t("tuition-followup-empty"),
    }
}

/// How the payers of a page may be reached: a number only with `contact_visibility`, a conversation only
/// with a payer who has joined and whom the caller may write to.
pub(crate) struct Contacts {
    phones: std::collections::HashMap<uuid::Uuid, String>,
    writer: crate::web::conversations::Writer,
}

impl Contacts {
    pub(crate) async fn load(req: &db::context::Request<'_>, payers: &[uuid::Uuid]) -> Result<Self, TuitionError> {
        Ok(Self { phones: reads::phones(&req.tx, req.actor.school.today, payers).await?, writer: crate::web::conversations::Writer::load(req).await? })
    }

    pub(crate) fn phone(&self, payer: uuid::Uuid) -> Option<&String> {
        self.phones.get(&payer)
    }

    /// «مراسلة وليّ الأمر» with `draft` in the field, and «اتصال».
    pub(crate) fn actions(&self, tr: Translator, payer: uuid::Uuid, draft: &str) -> Vec<RowAction> {
        let write = self.writer.draft_href(payer, Audience::Guardian, draft).map(|href| RowAction::link("message-circle", tr.t("tuition-write-payer"), href));
        let call = self.phone(payer).map(|n| RowAction::link("phone", tr.t("call-action"), format!("tel:{n}")));
        write.into_iter().chain(call).collect()
    }

    /// The same for the apps: keys left out when the caller may not have them.
    pub(crate) fn json(&self, row: &mut serde_json::Value, payer: uuid::Uuid, draft: &str) {
        if let Some(n) = self.phone(payer) {
            row["payerPhone"] = n.as_str().into();
        }
        if let Some(person) = self.writer.person(payer, Audience::Guardian) {
            row["payerPersonId"] = person.to_string().into();
            if !draft.is_empty() {
                row["reminder"] = draft.into();
            }
        }
    }

    /// The conversation with the school's director, with `draft` in the field.
    pub(crate) async fn director(&self, req: &db::context::Request<'_>, draft: &str) -> db::Result<Option<String>> {
        let rows = req
            .tx
            .query_typed("SELECT person_id FROM memberships WHERE role = 'director' AND status = 'active' ORDER BY starts_on, id", &[])
            .await?;
        Ok(rows.iter().find_map(|r| self.writer.draft_href(r.get(0), Audience::Staff, draft)))
    }
}

/// The draft that reminds a payer of `overdue` minor units for `months`; empty when nothing is overdue.
pub(crate) fn reminder(tr: Translator, money: &Money<'_>, overdue: i64, months: Vec<String>) -> String {
    if overdue <= 0 {
        return String::new();
    }
    tr.t_args("tuition-reminder-draft", &i18n::Args::new().str("amount", money.show(overdue)).str("months", months.join("، ")))
}

/// What a row reminds of: its overdue months, by name.
pub(crate) fn row_reminder(tr: Translator, money: &Money<'_>, fmt: &SchoolFormat, r: &reads::FollowRow) -> String {
    let mut months: Vec<String> = r.late_months.iter().map(|m| month_text(fmt, *m)).collect();
    months.extend(r.late_other.iter().cloned());
    if months.is_empty() {
        months.push(r.period_month.map_or_else(|| r.description.clone(), |m| month_text(fmt, m)));
    }
    reminder(tr, money, r.overdue_amount, months)
}

/// One page of the view as list items, with everything counted and summed in SQL.
pub(crate) struct Loaded {
    pub items: Vec<Item>,
    pub page: reads::FollowViewPage,
    /// One item per filter choice, for the bar.
    pub choices: Vec<Item>,
    pub paged: queue::Paged,
    pub contacts: Contacts,
}

/// The rows of `state`: `limit` of them from `offset`, cut to the selected `ids`.
pub(crate) async fn load(
    req: &db::context::Request<'_>,
    tr: Translator,
    state: &ListState,
    programme: Option<uuid::Uuid>,
    ids: Option<Vec<uuid::Uuid>>,
    offset: i64,
    limit: usize,
) -> Result<Loaded, TuitionError> {
    let today = req.actor.school.today;
    // A filter value that cannot be read matches nothing.
    let month = Some(state.filter("month")).filter(|v| !v.is_empty()).map(|v| format!("{v}-01").parse().unwrap_or(chrono::NaiveDate::MIN));
    let group = Some(state.filter("group")).filter(|v| !v.is_empty()).map(|v| v.parse().unwrap_or(uuid::Uuid::nil()));
    let (by_student, by_family) = (state.filter("by") == "student", state.filter("by") == "family");
    let query = reads::FollowView {
        by_student,
        by_family,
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
    let contact = req.actor.has_permission(domain::Permission::ContactVisibility);
    let contacts = Contacts::load(req, &page.rows.iter().map(|r| r.payer_guardian_id).collect::<Vec<_>>()).await?;
    let month_name = |d: chrono::NaiveDate| month_text(&fmt, d);
    let choice = |filters| Item { filters, ..Item::default() };
    let choices = page
        .months
        .iter()
        .map(|m| choice(vec![("month", month_value(*m), month_name(*m))]))
        .chain(page.groups.iter().map(|(id, label)| choice(vec![("group", id.to_string(), label.clone())])))
        .chain([choice(vec![("by", "family".into(), tr.t("tuition-view-family"))])])
        .chain(by_student.then(|| choice(vec![("by", "student".into(), tr.t("tuition-view-student"))])))
        .collect();
    let items = page
        .rows
        .iter()
        .map(|r| {
            let due = r.next_due_on.map(|d| fmt.date(d)).unwrap_or_else(|| r.period_month.map(month_name).unwrap_or_default());
            let payer = format!("{b}/payers/{}", r.payer_guardian_id);
            let grouped = by_student || by_family;
            let href = if grouped { payer.clone() } else { format!("{b}/charges/{}", r.key) };
            let amount = shown_amount(state, r);
            // A pupil's row does not know its overdue months: the conversation opens without a draft.
            let draft = if by_student { String::new() } else { row_reminder(tr, &money, &fmt, r) };
            let pay = format!("{b}/payers/{}/payments/new", r.payer_guardian_id);
            let button = if r.outstanding > 0 && can_record {
                let pay = if grouped { pay } else { format!("{pay}?charge={}", r.key) };
                Some(RowAction::link("banknote", tr.t("tuition-pay-action"), pay))
            } else {
                r.receipt_id.map(|id| RowAction::link("printer", tr.t("receipt-print"), format!("{b}/receipts/{id}?all=1")))
            };
            let mut cells = if by_family {
                let months = r.months.iter().map(|m| month_name(*m)).collect::<Vec<_>>().join("، ");
                vec![Cell::plain(r.payer.clone()), Cell::plain(r.student.clone()), Cell::plain(months)]
            } else {
                vec![Cell::plain(r.student.clone()), Cell::plain(r.payer.clone()), Cell::plain(due.clone())]
            };
            if by_family && contact {
                let phone = contacts.phone(r.payer_guardian_id).map(|n| arabic::digits::localise_digits(&domain::phone::display(n, &req.actor.school.phone_region), tr.digits));
                cells.push(phone.map_or_else(|| Cell::plain("–"), Cell::ltr_text));
            }
            cells.extend([Cell::ltr_text(money.show(amount)), Cell::chip(status_chip(&r.status), tr.t(&format!("tuition-status-{}", r.status)))]);
            let mut actions = vec![RowAction::link("wallet", tr.t("tuition-open-account"), payer)];
            actions.extend(contacts.actions(tr, r.payer_guardian_id, &draft));
            Item {
                id: r.key,
                amount,
                row: Row {
                    name: if by_family { r.payer.clone() } else { r.student.clone() },
                    href,
                    // The amount and the date first: a long name is what a narrow row cuts.
                    second: if by_family {
                        format!("{} · {}", money.show(amount), r.student)
                    } else {
                        format!("{} · {due} · {}", money.show(amount), r.payer)
                    },
                    cells,
                    actions: RowActions { button, items: actions },
                    ..Row::default()
                },
                ..Item::default()
            }
        })
        .collect();
    let counts = vec![("overdue", page.overdue_count), ("month", page.month_count), ("paid", page.paid_count), ("all", page.all)];
    let total = counts.iter().find(|c| c.0 == state.view).map_or(page.all, |c| c.1) as usize;
    let paged = queue::Paged { offset: usize::try_from(offset).unwrap_or(0).min(total), total, counts };
    Ok(Loaded { items, page, choices, paged, contacts })
}

/// The amount a row shows: what was paid on a paid row, a family's overdue total in the overdue view,
/// else what is owed.
fn shown_amount(state: &ListState, r: &reads::FollowRow) -> i64 {
    match state.view.as_str() {
        "paid" => r.paid_amount,
        "overdue" if state.filter("by") == "family" => r.overdue_amount,
        _ => r.outstanding,
    }
}

/// The line of totals of what the state shows.
pub(crate) fn totals(tr: Translator, money: &Money<'_>, state: &ListState, page: &reads::FollowViewPage) -> Vec<(String, i64, String)> {
    let line = |key: &str, v: i64| (tr.t(key), v, money.show(v));
    if state.view == "paid" {
        vec![line("tuition-paid-amount", page.paid)]
    } else if state.view == "overdue" && state.filter("by") == "family" {
        // The column's own sum first: it is the total line of the document.
        vec![line("tuition-summary-overdue", page.overdue), line("tuition-outstanding", page.outstanding)]
    } else {
        vec![line("tuition-outstanding", page.outstanding), line("tuition-summary-overdue", page.overdue)]
    }
}

/// `programme` of 006's addresses.
fn old_programme<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Option<uuid::Uuid> {
    pairs.filter(|(k, _)| *k == "programme").last().and_then(|(_, v)| v.parse().ok())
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
    // A chosen heading sorts the whole list, not the page the query cut.
    let sorting = !state.sort.is_empty();
    let (from, size) = if sorting { (0, crate::web::directory_print::MAX_ROWS) } else { (state.offset(), queue::PAGE) };
    let mut found = load(&req, tr, &state, old_programme(pairs()), None, from, size).await.map_err(|e| auth.internal(e))?;
    let line = totals(tr, &money, &state, &found.page);
    let spec = spec(tr, b, &state, req.actor.has_permission(domain::Permission::ContactVisibility));
    let mut page: Vec<&queue::Item> = found.items.iter().collect();
    if sorting {
        queue::sorted(&fmt, &state, &spec, &mut page);
        found.paged.offset = usize::try_from(state.offset()).unwrap_or(0).min(page.len());
        page = page.into_iter().skip(found.paged.offset).take(queue::PAGE).collect();
    }
    let held = found.items.len();
    let mut data = queue::view_of(tr, &fmt, &state, &spec, page, found.paged, &found.choices);
    if sorting && held >= crate::web::directory_print::MAX_ROWS {
        data.cut_at(held, &fmt);
    }
    data.totals = line.into_iter().map(|t| (t.0, t.2)).collect();
    let frame = queue::Frame { actions: f.actions, notice: f.notice, problem: f.problem, ..Default::default() };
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
    let found = load(&req, tr, &state, old_programme(pairs()), ids, 0, MAX_ROWS).await.map_err(|e| auth.internal(e))?;
    // Unselected rows are not counted by a view, so a cut list is one that fills the limit and has more.
    let truncated = found.items.len() == MAX_ROWS && (selected || found.paged.total > MAX_ROWS);
    let spec = spec(tr, String::new(), &state, req.actor.has_permission(domain::Permission::ContactVisibility));
    let mut rows: Vec<&queue::Item> = found.items.iter().collect();
    queue::sorted(&fmt, &state, &spec, &mut rows);
    let mut table = queue::table_of(tr, &fmt, &state, &spec, rows, truncated, selected, &found.choices);
    let sum = totals(tr, &money, &state, &found.page).remove(0);
    let at = spec.columns.iter().position(|c| c.0 == "amount").unwrap_or_default();
    table.total = spec.columns.iter().enumerate().map(|(i, _)| if i == 0 { sum.0.clone() } else if i == at { sum.2.clone() } else { String::new() }).collect();
    // Amounts and phone numbers stay on one line.
    table.numeric = spec.columns.iter().enumerate().filter(|(_, c)| matches!(c.0, "amount" | "phone")).map(|(i, _)| i).collect();
    table.title = crate::web::directory_print::typed_title(form);
    crate::web::directory_print::table(req, &auth, services, table).await
}

