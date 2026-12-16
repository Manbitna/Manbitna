//! The follow-up (006 T026, FR-014, US5): who has not paid.
//!
//! - `GET …/finance/tuition`: the school's three figures, the filter (default `overdue`) and the table,
//!   50 rows a page, grouped by student with `by=student`.
//! - `GET …/finance/tuition/payers`: pick a payer by name, to record a payment.

use std::collections::HashMap;

use askama::Template;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::tuition::reads;
use domain::Action;
use i18n::Translator;

use super::charges::status_chip;
use super::{Frame, Money, base, frame, guard, may, month_value};
use crate::Config;
use crate::auth::Auth;
use crate::forms::url_encode;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::tuition::{Filter, STATUSES};
use crate::tuition::{encode_after, parse_after};
use crate::ui::{Cell, Column, Stat, TableRow};
use crate::ui_forms::Choice;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/finance/tuition", get(list))
        .route("/s/{slug}/{role}/finance/tuition/payers", get(pick_payer))
}

type Q = Query<HashMap<String, String>>;

/// The three figures, as the follow-up and the home show them.
pub(crate) fn stats(s: &reads::Summary, money: &Money<'_>, tr: Translator) -> Vec<Stat> {
    [
        ("tuition-outstanding", s.outstanding, ""),
        ("tuition-summary-overdue", s.overdue, "absent"),
        ("tuition-summary-collected", s.collected_month, "present"),
    ]
    .iter()
    .map(|(k, v, kind)| Stat {
        value: money.show(*v),
        label: tr.t(k),
        kind: (*kind).into(),
    })
    .collect()
}

/// The finance block of the office and finance officer homes (006 T028).
pub(crate) struct HomeBlock {
    pub href: String,
    pub overdue_href: String,
    pub overdue_line: String,
    pub overdue_count: i64,
}

pub(crate) async fn home_block(
    req: &db::context::Request<'_>,
    auth: &Auth,
) -> Result<HomeBlock, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let b = base(&req.actor);
    let summary = reads::summary(&req.tx, req.actor.school.today)
        .await
        .map_err(|e| auth.internal(e))?;
    Ok(HomeBlock {
        overdue_line: format!(
            "{}: {} · {}",
            tr.t("tuition-home-overdue"),
            fmt.digits(&summary.overdue_charges.to_string()),
            money.show(summary.overdue)
        ),
        overdue_count: summary.overdue_charges,
        overdue_href: format!("{b}?status=overdue"),
        href: b,
    })
}

#[derive(Template)]
#[template(path = "finance/follow_up.html")]
#[allow(dead_code)]
struct Page {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    stats: Vec<Stat>,
    action: String,
    statuses: Vec<Choice>,
    groups: Vec<Choice>,
    programmes: Vec<Choice>,
    views: Vec<Choice>,
    status: String,
    month: String,
    group: String,
    programme: String,
    q: String,
    by: String,
    found: String,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
    next_href: String,
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(q): Q) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let filter = Filter::parse(q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let status = if filter.all {
        None
    } else {
        Some(filter.status.clone().unwrap_or_else(|| "overdue".into()))
    };
    let today = req.actor.school.today;
    let (layout, shell, f) = frame(&req, &auth, "tuition-followup-title", "followup", None).await?;
    let tr = f.tr;
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let b = base(&req.actor);
    let summary = reads::summary(&req.tx, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let targets = reads::schedule_targets(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let name = filter
        .q
        .as_deref()
        .map(arabic::normalise)
        .filter(|n| !n.is_empty());
    let page = reads::follow_up(
        &req.tx,
        today,
        &reads::FollowUpFilter {
            status: status.clone(),
            month: filter.month,
            group: filter.group,
            programme: filter.programme,
            name,
            by_student: filter.by_student,
            payer: None,
            after: q.get("after").and_then(|a| parse_after(a)),
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;

    let status_value = status.clone().unwrap_or_else(|| "all".into());
    let month = filter.month.map(month_value).unwrap_or_default();
    let (group, programme) = (
        filter.group.map(|g| g.to_string()).unwrap_or_default(),
        filter.programme.map(|g| g.to_string()).unwrap_or_default(),
    );
    let by = if filter.by_student {
        "student"
    } else {
        "charge"
    };
    let query = filter.q.clone().unwrap_or_default();
    let next_href = page.next.map_or_else(String::new, |a| {
        let pairs = [
            ("status", status_value.as_str()),
            ("month", &month),
            ("group", &group),
            ("programme", &programme),
            ("q", &query),
            ("by", by),
            ("after", &encode_after(a)),
        ];
        let qs: Vec<String> = pairs
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| format!("{k}={}", url_encode(v)))
            .collect();
        format!("{b}?{}", qs.join("&"))
    });

    let any = |targets: &[reads::Target], is_group: bool, key: &str| -> Vec<Choice> {
        std::iter::once(Choice::new("", tr.t(key)))
            .chain(
                targets
                    .iter()
                    .filter(|t| t.is_group == is_group)
                    .map(|t| Choice::new(t.id.to_string(), t.name.clone())),
            )
            .collect()
    };
    let mut statuses = vec![Choice::new("all", tr.t("tuition-filter-any"))];
    statuses.extend(
        STATUSES
            .iter()
            .map(|s| Choice::new(*s, tr.t(&format!("tuition-status-{s}")))),
    );
    let first = if filter.by_student {
        "tuition-charges"
    } else {
        "tuition-filter-month"
    };
    let can_record = may(&req.actor, Action::RecordTuition);
    let mut columns: Vec<Column> = [
        "tuition-student",
        "tuition-filter-group",
        "tuition-payer",
        first,
        "tuition-adjusted-amount",
        "tuition-paid-amount",
        "tuition-summary-overdue",
        "tuition-filter-status",
    ]
    .iter()
    .enumerate()
    .map(|(i, k)| Column {
        label: tr.t(k),
        numeric: (4..=6).contains(&i),
        ..Column::default()
    })
    .collect();
    columns.push(Column::default());
    let rows = page
        .rows
        .iter()
        .map(|r| {
            let period = if filter.by_student {
                fmt.digits(&r.charges.to_string())
            } else {
                r.period_month
                    .map(|m| {
                        format!(
                            "{} {}",
                            fmt.month_name(chrono::Datelike::month(&m)),
                            fmt.digits(&chrono::Datelike::year(&m).to_string())
                        )
                    })
                    .unwrap_or_default()
            };
            let href = if filter.by_student {
                String::new()
            } else {
                format!("{b}/charges/{}", r.key)
            };
            let action = if r.outstanding > 0 && can_record {
                let pay = if filter.by_student {
                    format!("{b}/payers/{}/payments/new", r.payer_guardian_id)
                } else {
                    format!(
                        "{b}/payers/{}/payments/new?charge={}",
                        r.payer_guardian_id, r.key
                    )
                };
                Cell {
                    text: tr.t("tuition-pay-action"),
                    href: pay,
                    ..Cell::default()
                }
            } else if let Some(receipt_id) = r.receipt_id {
                Cell {
                    text: tr.t("receipt-print"),
                    href: format!("{b}/receipts/{receipt_id}"),
                    ..Cell::default()
                }
            } else {
                Cell::default()
            };
            TableRow {
                cells: vec![
                    Cell {
                        text: r.student.clone(),
                        href,
                        ..Cell::default()
                    },
                    Cell {
                        text: r.group.clone(),
                        ..Cell::default()
                    },
                    Cell {
                        text: r.payer.clone(),
                        href: format!("{b}/payers/{}", r.payer_guardian_id),
                        ..Cell::default()
                    },
                    Cell {
                        text: period,
                        sub: r.next_due_on.map(|d| fmt.date(d)).unwrap_or_default(),
                        ..Cell::default()
                    },
                    Cell {
                        text: money.show(r.adjusted_amount),
                        ltr: true,
                        ..Cell::default()
                    },
                    Cell {
                        text: money.show(r.paid_amount),
                        ltr: true,
                        ..Cell::default()
                    },
                    Cell {
                        text: money.show(r.overdue_amount),
                        ltr: true,
                        ..Cell::default()
                    },
                    Cell {
                        chip_kind: status_chip(&r.status).into(),
                        chip_label: tr.t(&format!("tuition-status-{}", r.status)),
                        ..Cell::default()
                    },
                    action,
                ],
                testid: format!("due-{}", r.key),
                state: r.status.clone(),
                ..TableRow::default()
            }
        })
        .collect();
    let found = format!(
        "{}: {} · {} {} · {} {}",
        tr.t("tuition-found"),
        fmt.digits(&page.total.to_string()),
        tr.t("tuition-outstanding"),
        money.show(page.outstanding),
        tr.t("tuition-summary-overdue"),
        money.show(page.overdue)
    );
    let html = Page {
        layout,
        tr,
        shell,
        stats: stats(&summary, &money, tr),
        action: b.clone(),
        statuses,
        groups: any(&targets, true, "tuition-filter-any"),
        programmes: any(&targets, false, "tuition-filter-any"),
        views: vec![
            Choice::new("charge", tr.t("tuition-view-charge")),
            Choice::new("student", tr.t("tuition-view-student")),
        ],
        status: status_value,
        month,
        group,
        programme,
        q: query,
        by: by.to_string(),
        found,
        columns,
        rows,
        next_href,
        f,
    };
    Ok(no_store(render(StatusCode::OK, &html, &HeaderMap::new())?))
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

async fn pick_payer(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Q,
) -> Result<Response, Problem> {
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
    let page = PickPage {
        layout,
        tr,
        shell,
        action: format!("{b}/payers"),
        q: query,
        found,
        f,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
