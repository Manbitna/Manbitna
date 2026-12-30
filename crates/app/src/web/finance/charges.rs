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

use super::follow_up::{Contacts, reminder};
use super::{Frame, Money, base, frame, guard, month_value, parse_month};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::data_view::{DataView, DvColumn, ListDef, ListState, Part, Row};
use crate::services::Services;
use crate::web::listing;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, display_name, may};
use crate::render::SchoolFormat;
use crate::tuition::{self, FieldErrors};
use crate::ui::{Cell, Detail};
use crate::ui_forms::Choice;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/finance/tuition/charges/new", get(new_form).post(create))
        .route("/s/{slug}/{role}/finance/tuition/charges/{id}", get(show))
        .route("/s/{slug}/{role}/finance/tuition/charges/{id}/print", post(print))
        .route("/s/{slug}/{role}/finance/tuition/charges/{id}/adjustments", post(adjust))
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
    /// The instalments and the source reference are closed until they hold something to see.
    split: bool,
    sourced: bool,
    errors: HashMap<&'static str, String>,
}

async fn respond_new(req: &Request<'_>, auth: &Auth, q: &str, student: Option<Uuid>, v: HashMap<String, String>, errors: FieldErrors, status: StatusCode) -> Result<Response, Problem> {
    let b = base(&req.actor);
    let (layout, shell, mut f) = frame(req, auth, "tuition-new-charge-title", "", Some(b.clone())).await?;
    let tr = f.tr;
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let mut found = Vec::new();
    let (mut payers, mut student_name) = (Vec::new(), String::new());
    match student {
        None => {
            for s in db::students::search_brief(&req.tx, q, 20).await.map_err(|e| auth.internal(e))? {
                let name = display_name(s.name_ar.as_deref(), s.name_latin.as_deref());
                found.push((format!("{name} · {}", s.school_number), format!("{b}/charges/new?student={}", s.student_id)));
            }
        }
        Some(id) => {
            let today = req.actor.school.today;
            let links = reads::payer_links(&req.tx, id, today).await.map_err(|e| auth.internal(e))?;
            payers = links
                .iter()
                .map(|l| {
                    let label = if l.is_payer { format!("{} · {}", l.name, tr.t("tuition-payer")) } else { l.name.clone() };
                    Choice::new(l.guardian_id.to_string(), label)
                })
                .collect();
            student_name = reads::names(&req.tx, &[id], &[]).await.map_err(|e| auth.internal(e))?.remove(&id).unwrap_or_default();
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
        kinds: KINDS.iter().map(|k| Choice::new(*k, tr.t(&format!("tuition-kind-{}", k.replace('_', "-"))))).collect(),
        split: errors.0.contains_key("instalments") || v.iter().any(|(k, x)| k.starts_with("inst_") && !x.is_empty()),
        sourced: errors.0.contains_key("source_reference") || v.get("kind").is_some_and(|k| k == "opening_balance") || v.get("source_reference").is_some_and(|x| !x.is_empty()),
        v,
        lines: (1..=INSTALMENT_LINES).collect(),
        errors: errors_text(tr, &errors),
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn new_form(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let student = q.get("student").and_then(|s| s.parse().ok());
    let mut v = HashMap::new();
    v.insert("kind".to_string(), "tuition".to_string());
    v.insert("month".to_string(), month_value(req.actor.school.today));
    respond_new(&req, &auth, q.get("q").map(String::as_str).unwrap_or_default(), student, v, FieldErrors::default(), StatusCode::OK).await
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

async fn create(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let form = Form::parse(&body);
    let mut v: HashMap<String, String> = HashMap::new();
    for k in ["student", "payer", "kind", "description", "month", "amount", "due_on", "source_reference"] {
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
        let (a, d) = (v[&format!("inst_amount_{i}")].clone(), v[&format!("inst_due_{i}")].clone());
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
    let (Some(student), Some(payer), Some(kind), Some(amount), true) = (student, payer, kind, amount, errors.is_empty()) else {
        let student = v["student"].parse().ok();
        return respond_new(&req, &auth, "", student, v, errors, StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    let charge = NewCharge {
        student_id: student,
        payer_id: payer,
        kind,
        description: &v["description"],
        period_month: if kind == "opening_balance" { None } else { month },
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
                req.rollback().await.map_err(|e| auth.internal(e))?;
                let req = auth.begin(&mut conn).await?;
                errors.put(if field == "form" { "description" } else { field }, key);
                respond_new(&req, &auth, "", Some(student), v, errors, StatusCode::UNPROCESSABLE_ENTITY).await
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
    list: DataView,
    can_adjust: bool,
    payer_href: String,
    adjust_action: String,
    adjustment_kinds: Vec<Choice>,
    limit_text: String,
    v: HashMap<String, String>,
    errors: HashMap<&'static str, String>,
    open: bool,
    /// Write to the payer or call them (FR-014).
    contact: Vec<crate::data_view::Action>,
    /// The conversation with the director, with a draft; set when the approval limit refused.
    director_href: Option<String>,
}

const DETAIL: ListDef<'static> = ListDef { views: &[], filters: &[], aliases: &[] };

/// The instalments, adjustments and allocations of one charge under one bar (046), with every row or
/// those of the selection. These records are only read here, so a row's id is its place on the page.
pub(crate) async fn charge_parts(req: &Request<'_>, auth: &Auth, charge: Uuid, state: &ListState, ids: Option<&[Uuid]>) -> Result<DataView, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let path = format!("{}/charges/{charge}", base(&req.actor));
    let detail = reads::charge_detail(&req.tx, charge).await.map_err(|e| auth.internal(e))?;
    let key = |table: u128, i: usize| Uuid::from_u128((table << 64) | (i as u128 + 1));
    let row = |id: Uuid, testid: &str, cells: Vec<Cell>, second: String| Row { id: id.to_string(), name: cells[0].text.clone(), cells, second, testid: testid.into(), ..Row::default() };

    let instalments: Vec<_> = detail.instalments.iter().enumerate().filter(|(i, _)| listing::chosen(ids, key(1, *i))).collect();
    let adjustments: Vec<_> = detail.adjustments.iter().enumerate().filter(|(i, _)| listing::chosen(ids, key(2, *i))).collect();
    let allocations: Vec<_> = detail.allocations.iter().enumerate().filter(|(i, _)| listing::chosen(ids, key(3, *i))).collect();

    let mut list = listing::empty_list(tr, "charge", tr.t("tuition-instalments"), path.clone(), state, tr.t("tuition-instalments-empty"));
    list.heading = tr.t("tuition-instalments");
    let sorted = |key: &str, label: &str, width: u8| listing::column(tr, key, label, width);
    list.columns = vec![
        listing::column(tr, "seq", "tuition-instalment", 30),
        DvColumn { trail: true, ..listing::numeric(sorted("amount", "tuition-amount", 30)) },
        sorted("due", "tuition-due-on", 34),
    ];
    list.rows = instalments
        .iter()
        .map(|(i, x)| {
            let due = fmt.date(x.due_on);
            row(key(1, *i), "instalment", vec![Cell::plain(fmt.digits(&x.seq.to_string())), Cell::ltr_text(money.show(x.amount)), Cell::plain(due.clone())], due)
        })
        .collect();
    let adjustment_rows = adjustments
        .iter()
        .map(|(i, a)| {
            let approver = format!("{} · {}", a.approver_name, tr.t(&format!("role-{}", a.approver_role.replace('_', "-"))));
            let cells = vec![
                Cell::plain(tr.t(&format!("tuition-adjustment-{}", a.kind))),
                Cell::ltr_text(money.show(a.amount)),
                Cell::plain(a.reason.clone()),
                Cell::plain(approver),
                Cell::plain(fmt.date(fmt.local_date(a.created_at))),
            ];
            row(key(2, *i), "adjustment", cells, a.reason.clone())
        })
        .collect();
    let allocation_rows = allocations
        .iter()
        .map(|(i, a)| {
            let day = a.received_on.map(|d| fmt.date(d)).unwrap_or_default();
            row(key(3, *i), "allocation", vec![Cell::plain(day), Cell::ltr_text(money.show(a.amount))], String::new())
        })
        .collect();
    list.more = vec![
        Part {
            heading: tr.t("tuition-adjustments"),
            columns: vec![
                listing::column(tr, "kind", "tuition-adjustment", 18),
                DvColumn { trail: true, ..listing::numeric(sorted("adjusted", "tuition-amount", 14)) },
                listing::column(tr, "reason", "tuition-reason", 30),
                DvColumn { optional: true, ..listing::column(tr, "approver", "tuition-approved-by", 20) },
                sorted("adjusted_on", "tuition-date", 16),
            ],
            rows: adjustment_rows,
            empty: tr.t("tuition-adjustments-empty"),
        },
        Part {
            heading: tr.t("tuition-allocations"),
            columns: vec![sorted("received", "tuition-date", 60), DvColumn { trail: true, ..listing::numeric(sorted("allocated", "tuition-amount", 34)) }],
            rows: allocation_rows,
            empty: tr.t("tuition-allocations-empty"),
        },
    ];
    Ok(list)
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    print_charge(auth, &db, &services, id, &Form::parse(&body)).await
}

/// The document of one charge, for the web form and the API.
pub(crate) async fn print_charge(auth: Auth, db: &Db, services: &Services, id: Uuid, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    // A charge of another school, or none, prints nothing.
    let today = req.actor.school.today;
    reads::balances(&req.tx, today, reads::BalanceFilter { charge: Some(id), ..Default::default() })
        .await
        .map_err(|e| auth.internal(e))?
        .pop()
        .ok_or_else(|| auth.problem(crate::http::ProblemCode::NotFound))?;
    let state = ListState::parse(DETAIL, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let list = charge_parts(&req, &auth, id, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "charge", "tuition-charge-title", Vec::new(), ids.is_some());
    listing::print(req, &auth, &services, form, table).await
}

pub(crate) fn status_chip(status: &str) -> &'static str {
    match status {
        "overdue" => "absent",
        "paid" => "present",
        "waived" => "excused",
        _ => "late",
    }
}

async fn respond_charge(req: &Request<'_>, auth: &Auth, id: Uuid, state: &ListState, notice: Option<&str>, v: HashMap<String, String>, errors: FieldErrors, status: StatusCode) -> Result<Response, Problem> {
    let today = req.actor.school.today;
    let balance = reads::balances(&req.tx, today, reads::BalanceFilter { charge: Some(id), ..Default::default() })
        .await
        .map_err(|e| auth.internal(e))?
        .pop()
        .ok_or_else(|| auth.problem(crate::http::ProblemCode::NotFound))?;
    let b = base(&req.actor);
    let (layout, shell, mut f) = frame(req, auth, "tuition-charge-title", "", Some(b.clone())).await?;
    let tr = f.tr;
    f.title = balance.description.clone();
    f.notice = notice.map(|k| tr.t(k));
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let detail = reads::charge_detail(&req.tx, id).await.map_err(|e| auth.internal(e))?;
    let names = reads::names(&req.tx, &[balance.student_id], &[balance.payer_guardian_id]).await.map_err(|e| auth.internal(e))?;
    let name = |id: Uuid| names.get(&id).cloned().unwrap_or_default();
    let mut facts = vec![
        Detail { label: tr.t("tuition-student"), value: name(balance.student_id), ltr: false },
        Detail { label: tr.t("tuition-payer"), value: name(balance.payer_guardian_id), ltr: false },
        Detail { label: tr.t("tuition-kind"), value: tr.t(&format!("tuition-kind-{}", balance.kind.replace('_', "-"))), ltr: false },
    ];
    if let Some(m) = balance.period_month {
        facts.push(Detail { label: tr.t("tuition-filter-month"), value: format!("{} {}", fmt.month_name(chrono::Datelike::month(&m)), fmt.digits(&chrono::Datelike::year(&m).to_string())), ltr: false });
    }
    if let Some(s) = &detail.source_reference {
        facts.push(Detail { label: tr.t("tuition-source-reference"), value: s.clone(), ltr: true });
    }
    for (key, value) in [
        ("tuition-amount", balance.amount),
        ("tuition-adjusted-amount", balance.adjusted_amount),
        ("tuition-paid-amount", balance.paid_amount),
        ("tuition-outstanding", balance.outstanding),
    ] {
        facts.push(Detail { label: tr.t(key), value: money.show(value), ltr: true });
    }
    if let Some(d) = balance.next_due_on {
        facts.push(Detail { label: tr.t("tuition-due-on"), value: fmt.date(d), ltr: false });
    }
    let limit = reads::approval_limit(&req.tx).await.map_err(|e| auth.internal(e))?;
    let can_adjust = may(&req.actor, Action::AdjustCharges);
    let contacts = Contacts::load(req, &[balance.payer_guardian_id]).await.map_err(|e| auth.internal(e))?;
    let mut errors_shown = errors_text(tr, &errors);
    // Above the limit only the director decides: say which limit, and offer to ask them (FR-004).
    let mut director_href = None;
    if errors.0.get("amount") == Some(&crate::http::ProblemCode::AboveApprovalLimit.title_key()) {
        errors_shown.insert("amount", tr.t_args("tuition-above-limit", &i18n::Args::new().str("limit", money.show(limit))));
        let text = |k: &str| v.get(k).cloned().unwrap_or_default();
        let amount = domain::money::parse(text("amount").trim_start_matches('-'), money.minor_units).unwrap_or(0);
        let draft = tr.t_args(
            "tuition-limit-draft",
            &i18n::Args::new()
                .str("kind", tr.t(&format!("tuition-adjustment-{}", text("kind"))))
                .str("amount", money.show(amount))
                .str("charge", balance.description.clone())
                .str("student", name(balance.student_id))
                .str("reason", text("reason")),
        );
        director_href = contacts.director(req, &draft).await.map_err(|e| auth.internal(e))?;
    }
    let page = ChargePage {
        contact: contacts.actions(tr, balance.payer_guardian_id, &reminder(tr, &money, balance.overdue_amount, vec![balance.period_month.map_or_else(|| balance.description.clone(), |m| super::month_text(&fmt, m))])),
        director_href,
        layout,
        tr,
        shell,
        status_kind: status_chip(&balance.status).into(),
        status_label: tr.t(&format!("tuition-status-{}", balance.status)),
        facts,
        list: listing::paged(charge_parts(req, auth, id, state, None).await?, state, &fmt),
        can_adjust,
        payer_href: format!("{b}/payers/{}", balance.payer_guardian_id),
        adjust_action: format!("{b}/charges/{id}/adjustments"),
        adjustment_kinds: ADJUSTMENTS.iter().map(|k| Choice::new(*k, tr.t(&format!("tuition-adjustment-{k}")))).collect(),
        limit_text: tr.t_args("tuition-approval-limit-note", &i18n::Args::new().str("limit", money.show(limit))),
        open: !errors.is_empty(),
        errors: errors_shown,
        v,
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn show(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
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
    let state = ListState::parse(DETAIL, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    if listing::wants_list(&headers) {
        let fmt = SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor));
        let list = charge_parts(&req, &auth, id, &state, None).await?;
        return listing::fragment(listing::paged(list, &state, &fmt), &headers);
    }
    respond_charge(&req, &auth, id, &state, notice, v, FieldErrors::default(), StatusCode::OK).await
}

async fn adjust(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::AdjustCharges)?;
    let form = Form::parse(&body);
    let v: HashMap<String, String> = ["kind", "amount", "reason"].iter().map(|k| ((*k).to_string(), form.text(k))).collect();
    let minor = Money::of(&req.actor, crate::page::translator_for_actor(&req.actor)).minor_units;
    let mut errors = FieldErrors::default();
    let kind = Adjustment::parse(&v["kind"]);
    // A correction is signed: a leading minus lowers the charge.
    let amount = match (kind, v["amount"].strip_prefix('-')) {
        (Some(Adjustment::Correction), Some(rest)) => tuition::amount(rest, minor, "amount", &mut errors).map(|a| -a),
        _ => tuition::amount(&v["amount"], minor, "amount", &mut errors),
    };
    if v["reason"].chars().count() < 3 {
        errors.put("reason", "problem-reason-required");
    }
    let (Some(kind), Some(amount), true) = (kind, amount, errors.is_empty()) else {
        if kind.is_none() {
            errors.put("kind", "problem-validation-failed");
        }
        return respond_charge(&req, &auth, id, &ListState::parse(DETAIL, []), None, v, errors, StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    match writes::adjust_charge(&req, id, kind, amount, &v["reason"]).await {
        Ok(_) => {
            let to = format!("{}/charges/{id}?notice=adjusted", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => match tuition::field_of(&e) {
            Some((field, key)) => {
                req.rollback().await.map_err(|e| auth.internal(e))?;
                let req = auth.begin(&mut conn).await?;
                errors.put(if field == "form" { "amount" } else { field }, key);
                let status = tuition::problem(&e).status();
                respond_charge(&req, &auth, id, &ListState::parse(DETAIL, []), None, v, errors, status).await
            }
            None => Err(auth.problem(tuition::problem(&e))),
        },
    }
}
