//! One charge (006 T015; FR-001, FR-002, FR-004, FR-005; web-routes.md).
//!
//! - `GET/POST …/charges/new`: find the student (002's search), then the form: payer (the student's
//!   current guardian links, payers first), kind, description, month, amount, due date or up to four
//!   instalments that must add up (data-model.md `charge_instalments.amount`), and the source reference
//!   an opening balance needs (`charges.source_reference`).
//! - `GET …/charges/{id}`: the balance, the instalments, the adjustments with approver and reason, and
//!   the allocations.
//! - `POST …/charges/{id}/adjustments`: discount, waiver, cancellation or correction, with a reason.
//!   The form states the approval limit: above it, only the director records it (FR-004).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Request;
use db::tuition::writes::{Adjustment, Instalment, NewCharge};
use db::tuition::{reads, writes};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::{Frame, Money, base, frame, guard, month_value, parse_month};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, display_name, may};
use crate::render::SchoolFormat;
use crate::tuition::{self, FieldErrors};
use crate::ui::{Cell, Column, Detail, TableRow};
use crate::ui_forms::Choice;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/finance/tuition/charges/new",
            get(new_form).post(create),
        )
        .route("/s/{slug}/{role}/finance/tuition/charges/{id}", get(show))
        .route(
            "/s/{slug}/{role}/finance/tuition/charges/{id}/adjustments",
            post(adjust),
        )
}

/// How many instalment lines the form offers.
const INSTALMENT_LINES: usize = 4;

const KINDS: [&str; 3] = ["tuition", "opening_balance", "other"];
const ADJUSTMENTS: [&str; 4] = ["discount", "waiver", "cancellation", "correction"];

fn errors_text(tr: Translator, errors: &FieldErrors) -> HashMap<&'static str, String> {
    errors.0.iter().map(|(k, v)| (*k, tr.t(v))).collect()
}

// ---------------------------------------------------------------------------------------------
// New charge

#[derive(Template)]
#[template(path = "finance/charge_new.html")]
#[allow(dead_code)]
struct NewPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    action: String,
    q: String,
    /// Search results (name, link) while no student is chosen.
    found: Vec<(String, String)>,
    student: String,
    student_name: String,
    payers: Vec<Choice>,
    kinds: Vec<Choice>,
    v: HashMap<String, String>,
    lines: Vec<usize>,
    errors: HashMap<&'static str, String>,
}

async fn respond_new(
    req: &Request<'_>,
    auth: &Auth,
    q: &str,
    student: Option<Uuid>,
    v: HashMap<String, String>,
    errors: FieldErrors,
    status: StatusCode,
) -> Result<Response, Problem> {
    let b = base(&req.actor);
    let (layout, shell, mut f) =
        frame(req, auth, "tuition-new-charge-title", "", Some(b.clone())).await?;
    let tr = f.tr;
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let mut found = Vec::new();
    let (mut payers, mut student_name) = (Vec::new(), String::new());
    match student {
        None => {
            for s in db::students::search_brief(&req.tx, q, 20)
                .await
                .map_err(|e| auth.internal(e))?
            {
                let name = display_name(s.name_ar.as_deref(), s.name_latin.as_deref());
                found.push((
                    format!("{name} · {}", s.school_number),
                    format!("{b}/charges/new?student={}", s.student_id),
                ));
            }
        }
        Some(id) => {
            let today = req.actor.school.today;
            let links = reads::payer_links(&req.tx, id, today)
                .await
                .map_err(|e| auth.internal(e))?;
            payers = links
                .iter()
                .map(|l| {
                    let label = if l.is_payer {
                        format!("{} · {}", l.name, tr.t("tuition-payer"))
                    } else {
                        l.name.clone()
                    };
                    Choice::new(l.guardian_id.to_string(), label)
                })
                .collect();
            student_name = reads::names(&req.tx, &[id], &[])
                .await
                .map_err(|e| auth.internal(e))?
                .remove(&id)
                .unwrap_or_default();
        }
    }
    let page = NewPage {
        layout,
        tr,
        shell,
        action: format!("{b}/charges/new"),
        q: q.to_string(),
        found,
        student: student.map(|s| s.to_string()).unwrap_or_default(),
        student_name,
        payers,
        kinds: KINDS
            .iter()
            .map(|k| Choice::new(*k, tr.t(&format!("tuition-kind-{}", k.replace('_', "-")))))
            .collect(),
        v,
        lines: (1..=INSTALMENT_LINES).collect(),
        errors: errors_text(tr, &errors),
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn new_form(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let student = q.get("student").and_then(|s| s.parse().ok());
    let mut v = HashMap::new();
    v.insert("kind".to_string(), "tuition".to_string());
    v.insert("month".to_string(), month_value(req.actor.school.today));
    respond_new(
        &req,
        &auth,
        q.get("q").map(String::as_str).unwrap_or_default(),
        student,
        v,
        FieldErrors::default(),
        StatusCode::OK,
    )
    .await
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

async fn create(
    auth: Auth,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let form = Form::parse(&body);
    let mut v: HashMap<String, String> = HashMap::new();
    for k in [
        "student",
        "payer",
        "kind",
        "description",
        "month",
        "amount",
        "due_on",
        "source_reference",
    ] {
        v.insert(k.into(), form.text(k));
    }
    for i in 1..=INSTALMENT_LINES {
        for k in ["inst_amount_", "inst_due_"] {
            v.insert(format!("{k}{i}"), form.text(&format!("{k}{i}")));
        }
    }
    let minor = Money::of(&req.actor, crate::page::translator_for_actor(&req.actor)).minor_units;
    let mut errors = FieldErrors::default();
    let student = v["student"].parse::<Uuid>().ok();
    let payer = v["payer"].parse::<Uuid>().ok();
    if payer.is_none() {
        errors.put("payer", "tuition-error-payer");
    }
    let kind = KINDS.iter().find(|k| **k == v["kind"]).copied();
    if kind.is_none() {
        errors.put("kind", "problem-validation-failed");
    }
    if !(1..=120).contains(&v["description"].chars().count()) {
        errors.put("description", "tuition-error-description");
    }
    let month = parse_month(&v["month"]);
    if kind == Some("tuition") && month.is_none() {
        errors.put("month", "tuition-error-month");
    }
    let amount = tuition::amount(&v["amount"], minor, "amount", &mut errors);
    let mut instalments = Vec::new();
    for i in 1..=INSTALMENT_LINES {
        let (a, d) = (
            v[&format!("inst_amount_{i}")].clone(),
            v[&format!("inst_due_{i}")].clone(),
        );
        if a.is_empty() && d.is_empty() {
            continue;
        }
        match (domain::money::parse(&a, minor), date(&d)) {
            (Ok(amount), Some(due_on)) => instalments.push(Instalment { amount, due_on }),
            _ => errors.put("instalments", "tuition-error-instalment-line"),
        }
    }
    let due_on = date(&v["due_on"]);
    if instalments.is_empty() && due_on.is_none() {
        errors.put("due_on", "tuition-error-due-on");
    }
    let source = Some(v["source_reference"].as_str()).filter(|s| !s.is_empty());
    if kind == Some("opening_balance") && source.is_none() {
        errors.put("source_reference", "tuition-error-source");
    }
    let (Some(student), Some(payer), Some(kind), Some(amount), true) =
        (student, payer, kind, amount, errors.is_empty())
    else {
        let student = v["student"].parse().ok();
        return respond_new(
            &req,
            &auth,
            "",
            student,
            v,
            errors,
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
    };
    let charge = NewCharge {
        student_id: student,
        payer_id: payer,
        kind,
        description: &v["description"],
        period_month: if kind == "opening_balance" {
            None
        } else {
            month
        },
        amount,
        due_on: if instalments.is_empty() { due_on } else { None },
        instalments,
        source_reference: source,
    };
    match writes::add_charge(&req, &charge).await {
        Ok(id) => {
            let to = format!("{}/charges/{id}?notice=added", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => match tuition::field_of(&e) {
            Some((field, key)) => {
                drop(req);
                let req = auth.begin(&mut conn).await?;
                errors.put(
                    if field == "form" {
                        "description"
                    } else {
                        field
                    },
                    key,
                );
                respond_new(
                    &req,
                    &auth,
                    "",
                    Some(student),
                    v,
                    errors,
                    StatusCode::UNPROCESSABLE_ENTITY,
                )
                .await
            }
            None => Err(auth.problem(tuition::problem(&e))),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// One charge and its adjustments

#[derive(Template)]
#[template(path = "finance/charge.html")]
#[allow(dead_code)]
struct ChargePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    status_kind: String,
    status_label: String,
    facts: Vec<Detail>,
    instalment_columns: Vec<Column>,
    instalments: Vec<TableRow>,
    adjustment_columns: Vec<Column>,
    adjustments: Vec<TableRow>,
    allocation_columns: Vec<Column>,
    allocations: Vec<TableRow>,
    can_adjust: bool,
    payer_href: String,
    adjust_action: String,
    adjustment_kinds: Vec<Choice>,
    limit_text: String,
    v: HashMap<String, String>,
    errors: HashMap<&'static str, String>,
    open: bool,
}

fn columns(tr: Translator, keys: &[&str], numeric: usize) -> Vec<Column> {
    keys.iter()
        .enumerate()
        .map(|(i, k)| Column {
            label: tr.t(k),
            numeric: i == numeric,
            ..Column::default()
        })
        .collect()
}

fn text(t: String) -> Cell {
    Cell {
        text: t,
        ..Cell::default()
    }
}

fn amount_cell(t: String) -> Cell {
    Cell {
        text: t,
        ltr: true,
        ..Cell::default()
    }
}

pub(crate) fn status_chip(status: &str) -> &'static str {
    match status {
        "overdue" => "absent",
        "paid" => "present",
        "waived" => "excused",
        _ => "late",
    }
}

async fn respond_charge(
    req: &Request<'_>,
    auth: &Auth,
    id: Uuid,
    notice: Option<&str>,
    v: HashMap<String, String>,
    errors: FieldErrors,
    status: StatusCode,
) -> Result<Response, Problem> {
    let today = req.actor.school.today;
    let balance = reads::balances(
        &req.tx,
        today,
        reads::BalanceFilter {
            charge: Some(id),
            ..Default::default()
        },
    )
    .await
    .map_err(|e| auth.internal(e))?
    .pop()
    .ok_or_else(|| auth.problem(crate::http::ProblemCode::NotFound))?;
    let b = base(&req.actor);
    let (layout, shell, mut f) =
        frame(req, auth, "tuition-charge-title", "", Some(b.clone())).await?;
    let tr = f.tr;
    f.title = balance.description.clone();
    f.notice = notice.map(|k| tr.t(k));
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let detail = reads::charge_detail(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?;
    let names = reads::names(&req.tx, &[balance.student_id], &[balance.payer_guardian_id])
        .await
        .map_err(|e| auth.internal(e))?;
    let name = |id: Uuid| names.get(&id).cloned().unwrap_or_default();
    let mut facts = vec![
        Detail {
            label: tr.t("tuition-student"),
            value: name(balance.student_id),
            ltr: false,
        },
        Detail {
            label: tr.t("tuition-payer"),
            value: name(balance.payer_guardian_id),
            ltr: false,
        },
        Detail {
            label: tr.t("tuition-kind"),
            value: tr.t(&format!("tuition-kind-{}", balance.kind.replace('_', "-"))),
            ltr: false,
        },
    ];
    if let Some(m) = balance.period_month {
        facts.push(Detail {
            label: tr.t("tuition-filter-month"),
            value: format!(
                "{} {}",
                fmt.month_name(chrono::Datelike::month(&m)),
                fmt.digits(&chrono::Datelike::year(&m).to_string())
            ),
            ltr: false,
        });
    }
    if let Some(s) = &detail.source_reference {
        facts.push(Detail {
            label: tr.t("tuition-source-reference"),
            value: s.clone(),
            ltr: true,
        });
    }
    for (key, value) in [
        ("tuition-amount", balance.amount),
        ("tuition-adjusted-amount", balance.adjusted_amount),
        ("tuition-paid-amount", balance.paid_amount),
        ("tuition-outstanding", balance.outstanding),
    ] {
        facts.push(Detail {
            label: tr.t(key),
            value: money.show(value),
            ltr: true,
        });
    }
    if let Some(d) = balance.next_due_on {
        facts.push(Detail {
            label: tr.t("tuition-due-on"),
            value: fmt.date(d),
            ltr: false,
        });
    }
    let limit = reads::approval_limit(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let can_adjust = may(&req.actor, Action::AdjustCharges);
    let page = ChargePage {
        layout,
        tr,
        shell,
        status_kind: status_chip(&balance.status).into(),
        status_label: tr.t(&format!("tuition-status-{}", balance.status)),
        facts,
        instalment_columns: columns(
            tr,
            &["tuition-instalment", "tuition-amount", "tuition-due-on"],
            1,
        ),
        instalments: detail
            .instalments
            .iter()
            .map(|i| TableRow {
                cells: vec![
                    text(fmt.digits(&i.seq.to_string())),
                    amount_cell(money.show(i.amount)),
                    text(fmt.date(i.due_on)),
                ],
                ..TableRow::default()
            })
            .collect(),
        adjustment_columns: columns(
            tr,
            &[
                "tuition-adjustment",
                "tuition-amount",
                "tuition-reason",
                "tuition-approved-by",
                "tuition-date",
            ],
            1,
        ),
        adjustments: detail
            .adjustments
            .iter()
            .map(|a| TableRow {
                cells: vec![
                    text(tr.t(&format!("tuition-adjustment-{}", a.kind))),
                    amount_cell(money.show(a.amount)),
                    text(a.reason.clone()),
                    text(format!(
                        "{} · {}",
                        a.approver_name,
                        tr.t(&format!("role-{}", a.approver_role.replace('_', "-")))
                    )),
                    text(fmt.date(fmt.local_date(a.created_at))),
                ],
                testid: "adjustment".into(),
                ..TableRow::default()
            })
            .collect(),
        allocation_columns: columns(tr, &["tuition-date", "tuition-amount"], 1),
        allocations: detail
            .allocations
            .iter()
            .map(|a| TableRow {
                cells: vec![
                    text(a.received_on.map(|d| fmt.date(d)).unwrap_or_default()),
                    amount_cell(money.show(a.amount)),
                ],
                ..TableRow::default()
            })
            .collect(),
        can_adjust,
        payer_href: format!("{b}/payers/{}", balance.payer_guardian_id),
        adjust_action: format!("{b}/charges/{id}/adjustments"),
        adjustment_kinds: ADJUSTMENTS
            .iter()
            .map(|k| Choice::new(*k, tr.t(&format!("tuition-adjustment-{k}"))))
            .collect(),
        limit_text: tr.t_args(
            "tuition-approval-limit-note",
            &i18n::Args::new().str("limit", money.show(limit)),
        ),
        open: !errors.is_empty(),
        errors: errors_text(tr, &errors),
        v,
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let notice = match q.get("notice").map(String::as_str) {
        Some("added") => Some("tuition-notice-charge-added"),
        Some("adjusted") => Some("tuition-notice-adjusted"),
        _ => None,
    };
    let mut v = HashMap::new();
    v.insert("kind".to_string(), "discount".to_string());
    respond_charge(
        &req,
        &auth,
        id,
        notice,
        v,
        FieldErrors::default(),
        StatusCode::OK,
    )
    .await
}

async fn adjust(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::AdjustCharges)?;
    let form = Form::parse(&body);
    let v: HashMap<String, String> = ["kind", "amount", "reason"]
        .iter()
        .map(|k| ((*k).to_string(), form.text(k)))
        .collect();
    let minor = Money::of(&req.actor, crate::page::translator_for_actor(&req.actor)).minor_units;
    let mut errors = FieldErrors::default();
    let kind = Adjustment::parse(&v["kind"]);
    // A correction is signed: a leading minus lowers the charge.
    let amount = match (kind, v["amount"].strip_prefix('-')) {
        (Some(Adjustment::Correction), Some(rest)) => {
            tuition::amount(rest, minor, "amount", &mut errors).map(|a| -a)
        }
        _ => tuition::amount(&v["amount"], minor, "amount", &mut errors),
    };
    if v["reason"].chars().count() < 3 {
        errors.put("reason", "problem-reason-required");
    }
    let (Some(kind), Some(amount), true) = (kind, amount, errors.is_empty()) else {
        if kind.is_none() {
            errors.put("kind", "problem-validation-failed");
        }
        return respond_charge(
            &req,
            &auth,
            id,
            None,
            v,
            errors,
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
    };
    match writes::adjust_charge(&req, id, kind, amount, &v["reason"]).await {
        Ok(_) => {
            let to = format!("{}/charges/{id}?notice=adjusted", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => match tuition::field_of(&e) {
            Some((field, key)) => {
                drop(req);
                let req = auth.begin(&mut conn).await?;
                errors.put(if field == "form" { "amount" } else { field }, key);
                let status = tuition::problem(&e).status();
                respond_charge(&req, &auth, id, None, v, errors, status).await
            }
            None => Err(auth.problem(tuition::problem(&e))),
        },
    }
}
