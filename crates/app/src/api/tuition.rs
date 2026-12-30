//! Tuition JSON API (006 T033, T034; contracts/openapi.yaml of 006). The reads and writes are the
//! web pages' (`db::tuition`): this module only checks the action, validates the body and shapes JSON.
//! A guardian's answers never name another payer, who approved an adjustment or why.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use chrono::{Datelike, NaiveDate};
use db::context::Request;
use db::tuition::{TuitionError, reads, receipts, writes};
use domain::{Action, Role};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::family::Refusal;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::page::may;

pub fn routes() -> Router<Config> {
    const T: &str = "/api/v1/m/{membershipId}/tuition";
    let at = |path: &str| format!("{T}{path}");
    Router::new()
        .route(&at("/summary"), get(summary))
        .route(&at("/charges"), get(charges).post(add_charge))
        .route(&at("/charges/print"), post(print_charges))
        .route(&at("/charges/{chargeId}"), get(charge))
        .route(&at("/charges/{chargeId}/adjustments"), post(adjust))
        .route(&at("/fee-schedules"), get(schedules).post(add_schedule))
        .route(&at("/fee-schedules/{scheduleId}/archive"), post(archive_schedule))
        .route(&at("/generations/preview"), get(preview))
        .route(&at("/generations"), post(generate))
        .route(&at("/students/{studentId}"), get(student_balance))
        .route(&at("/payers/{payerId}"), get(payer))
        .route(&at("/payers/{payerId}/print"), post(print_payer))
        .route(&at("/charges/{chargeId}/print"), post(print_charge))
        .route(&at("/payments"), post(pay))
        .route(&at("/payments/{paymentId}/allocations"), post(allocate))
        .route(&at("/payments/{paymentId}/reversal"), post(reverse))
        .route(&at("/receipts/{receiptId}"), get(receipt))
        .route(&at("/refunds"), post(refund))
        .route(&at("/reconciliation"), get(reconciliation))
        .route(&at("/reconciliation/print"), post(print_reconciliation))
        .route(&at("/settings"), get(settings).merge(put(set_settings)))
        .route("/api/v1/m/{membershipId}/statement", get(statement))
        .route("/api/v1/m/{membershipId}/statement/print", post(print_statement))
        .route("/api/v1/m/{membershipId}/children/{studentId}/charges", get(child_charges))
}

fn refused(auth: &Auth, e: TuitionError) -> Problem {
    match e {
        TuitionError::Db(cause) => auth.internal(cause),
        other => auth.problem(crate::tuition::problem(&other)),
    }
}

fn invalid(auth: &Auth, field: &str) -> Problem {
    let mut p = auth.problem(ProblemCode::ValidationFailed);
    p.errors.insert(field.to_string(), auth.translator.t(ProblemCode::ValidationFailed.title_key()));
    p
}

fn id(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params.get(name).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn date(auth: &Auth, value: Option<&String>, field: &str) -> Result<NaiveDate, Problem> {
    value.and_then(|v| v.parse().ok()).ok_or_else(|| invalid(auth, field))
}

fn opt_day(d: Option<NaiveDate>) -> Option<String> {
    d.map(|d| d.to_string())
}

/// A `YYYY-MM-DD` body field (chrono is built without serde).
fn de_day<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NaiveDate, D::Error> {
    String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
}

fn de_opt_day<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<NaiveDate>, D::Error> {
    Option::<String>::deserialize(d)?.map(|v| v.parse().map_err(serde::de::Error::custom)).transpose()
}

/// Opens the request and checks the action.
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        if !may(&$req.actor, $action) {
            return Err($auth.problem(ProblemCode::Forbidden));
        }
    };
}

/// Commits and answers.
async fn done(auth: &Auth, req: Request<'_>, status: StatusCode, body: Value) -> Result<Response, Problem> {
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(status, &body))
}

/// openapi `Charge` without its detail arrays. `reader` is the guardian reading, `None` for finance:
/// a guardian gets the payer only when it is themselves.
fn charge_json(b: &reads::Balance, names: &HashMap<Uuid, String>, reader: Option<Uuid>) -> Value {
    let named = reader.is_none_or(|g| g == b.payer_guardian_id);
    json!({
        "id": b.charge_id,
        "studentId": b.student_id,
        "studentName": names.get(&b.student_id),
        "payerId": named.then_some(b.payer_guardian_id),
        "payerName": named.then(|| names.get(&b.payer_guardian_id)).flatten(),
        "kind": b.kind,
        "description": b.description,
        "periodMonth": opt_day(b.period_month),
        "amount": b.amount,
        "adjustedAmount": b.adjusted_amount,
        "paidAmount": b.paid_amount,
        "outstanding": b.outstanding,
        "overdueAmount": b.overdue_amount,
        "nextDueOn": opt_day(b.next_due_on),
        "status": b.status,
    })
}

/// The display names of the charges' students and payers, and of `guardian`, in one statement.
async fn names_of(req: &Request<'_>, auth: &Auth, list: &[reads::Balance], guardian: Option<Uuid>) -> Result<HashMap<Uuid, String>, Problem> {
    let students: Vec<Uuid> = list.iter().map(|c| c.student_id).collect();
    let payers: Vec<Uuid> = list.iter().map(|c| c.payer_guardian_id).chain(guardian).collect();
    reads::names(&req.tx, &students, &payers).await.map_err(|e| refused(auth, e))
}

/// The charges with their adjustments, in one statement however many there are.
async fn charge_list(req: &Request<'_>, auth: &Auth, list: &[reads::Balance], names: &HashMap<Uuid, String>, reader: Option<Uuid>) -> Result<Vec<Value>, Problem> {
    let ids: Vec<Uuid> = list.iter().map(|c| c.charge_id).collect();
    let adjustments = reads::adjustments_for(&req.tx, &ids).await.map_err(|e| refused(auth, e))?;
    Ok(list
        .iter()
        .map(|c| {
            let mut v = charge_json(c, names, reader);
            v["adjustments"] = adjustments
                .iter()
                .filter(|a| a.0 == c.charge_id)
                .map(|a| json!({"kind": a.1, "amount": a.2, "createdAt": a.3.to_rfc3339()}))
                .collect();
            v
        })
        .collect())
}

/// openapi `Charge` for finance, with instalments, adjustments and allocations.
async fn full_charge(req: &Request<'_>, auth: &Auth, charge: Uuid) -> Result<Value, Problem> {
    let on = req.actor.school.today;
    let list = reads::balances(&req.tx, on, reads::BalanceFilter { charge: Some(charge), ..Default::default() })
        .await
        .map_err(|e| refused(auth, e))?;
    let b = list.first().ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let names = reads::names(&req.tx, &[b.student_id], &[b.payer_guardian_id]).await.map_err(|e| refused(auth, e))?;
    let detail = reads::charge_detail(&req.tx, charge).await.map_err(|e| refused(auth, e))?;
    let mut v = charge_json(b, &names, None);
    v["sourceReference"] = json!(detail.source_reference);
    v["instalments"] = detail.instalments.iter().map(|i| json!({"amount": i.amount, "dueOn": i.due_on.to_string()})).collect();
    v["adjustments"] = detail
        .adjustments
        .iter()
        .map(|a| json!({"kind": a.kind, "amount": a.amount, "reason": a.reason, "approvedBy": a.approver_name, "createdAt": a.created_at.to_rfc3339()}))
        .collect();
    v["allocations"] = detail
        .allocations
        .iter()
        .map(|a| json!({"paymentId": a.payment_id, "amount": a.amount, "receivedOn": opt_day(a.received_on)}))
        .collect();
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    let label = b.period_month.map_or_else(|| b.description.clone(), |m| crate::web::finance::month_text(&fmt, m));
    let draft = crate::web::finance::follow_up::reminder(tr, &crate::web::finance::Money::of(&req.actor, tr), b.overdue_amount, vec![label]);
    let contacts = crate::web::finance::follow_up::Contacts::load(req, &[b.payer_guardian_id]).await.map_err(|e| refused(auth, e))?;
    contacts.json(&mut v, b.payer_guardian_id, &draft);
    Ok(v)
}

/// openapi `StudentBalance` (FR-019): what the student's record says to a tuition holder.
async fn student_balance(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    let student = id(&auth, &p, "studentId")?;
    if reads::names(&req.tx, &[student], &[]).await.map_err(|e| refused(&auth, e))?.is_empty() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let b = crate::tuition::student_balance(&req, student).await.map_err(|e| refused(&auth, e))?;
    let payers: Vec<Value> = b.payers.iter().map(|p| json!({"payerId": p.id, "payerName": p.name, "outstanding": p.outstanding, "overdue": p.overdue})).collect();
    done(&auth, req, StatusCode::OK, json!({"outstanding": b.outstanding, "overdue": b.overdue, "payers": payers})).await
}

/// openapi `Payment`. `receipt` is the payment's receipt id and number, when it has one the caller may read.
fn payment_json(p: &reads::Payment, receipt: Option<&(Uuid, i64)>) -> Value {
    let unapplied = if p.kind == "payment" && p.reversed_by_id.is_none() { p.amount - p.allocated } else { 0 };
    json!({
        "receiptId": receipt.map(|r| r.0), "receiptNumber": receipt.map(|r| r.1),
        "id": p.id, "kind": p.kind, "payerId": p.payer_guardian_id, "receivedOn": p.received_on.to_string(),
        "method": p.method, "reference": p.reference, "amount": p.amount, "unapplied": unapplied,
        "reason": p.reason, "reversesId": p.reverses_id, "reversedById": p.reversed_by_id, "replacesId": p.replaces_id,
    })
}

async fn one_payment(req: &Request<'_>, auth: &Auth, id: Uuid) -> Result<Value, Problem> {
    let p = reads::payment(&req.tx, id).await.map_err(|e| refused(auth, e))?;
    p.map(|p| payment_json(&p, p.receipt.as_ref())).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn summary(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    let s = reads::summary(&req.tx, req.actor.school.today).await.map_err(|e| refused(&auth, e))?;
    let body = json!({
        "outstanding": s.outstanding, "overdue": s.overdue, "collectedThisMonth": s.collected_month,
        "overdueCharges": s.overdue_charges, "overduePayers": s.overdue_payers,
    });
    done(&auth, req, StatusCode::OK, body).await
}

fn follow_json(r: &reads::FollowRow) -> Value {
    json!({
        "id": r.key, "studentId": r.student_id, "studentName": r.student,
        "groupName": Some(&r.group).filter(|g| !g.is_empty()),
        "payerId": r.payer_guardian_id, "payerName": r.payer, "description": r.description,
        "periodMonth": opt_day(r.period_month), "adjustedAmount": r.adjusted_amount, "paidAmount": r.paid_amount,
        "outstanding": r.outstanding, "overdueAmount": r.overdue_amount, "nextDueOn": opt_day(r.next_due_on), "status": r.status,
    })
}

/// The follow-up as the data view (046 T019): the same items, the counts of every view and the totals.
async fn view_answer(req: &db::context::Request<'_>, q: &HashMap<String, String>) -> Result<Value, db::tuition::TuitionError> {
    use crate::web::finance::follow_up as list;
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = crate::data_view::ListState::parse(list::DEF, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let limit = q.get("limit").and_then(|s| s.parse::<usize>().ok()).unwrap_or(100).clamp(1, 200);
    let offset = q.get("cursor").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let found = list::load(req, tr, &state, None, None, i64::try_from(offset).unwrap_or(i64::MAX), limit).await?;
    let money = crate::web::finance::Money::of(&req.actor, tr);
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    let family = state.filter("by") == "family";
    let page: Vec<Value> = found
        .page
        .rows
        .iter()
        .map(|r| {
            let mut row = follow_json(r);
            if family {
                row["months"] = r.months.iter().map(|m| json!(m.to_string())).collect();
            }
            found.contacts.json(&mut row, r.payer_guardian_id, &list::row_reminder(tr, &money, &fmt, r));
            row
        })
        .collect();
    let next = (offset.saturating_add(page.len()) < found.paged.total).then(|| (offset + page.len()).to_string());
    let mut answer = crate::queue::answer_of(&list::spec(tr, String::new(), &state, false), page, next, found.paged.total, &found.paged.counts, &found.choices);
    answer["totals"] = list::totals(tr, &money, &state, &found.page).into_iter().map(|(label, amount, text)| json!({"label": label, "amount": amount, "text": text})).collect();
    answer["nextCursor"] = answer["next_cursor"].clone();
    Ok(answer)
}

async fn print_charges(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    crate::web::finance::follow_up::print_list(auth, &db, &services, &crate::queue::print_form(&body)).await
}

async fn charges(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    if q.contains_key("view") {
        let answer = view_answer(&req, &q).await.map_err(|e| auth.internal(e))?;
        return done(&auth, req, StatusCode::OK, answer).await;
    }
    let uuid = |key: &str| q.get(key).map(|v| v.parse::<Uuid>().map_err(|_| invalid(&auth, key))).transpose();
    let status = q.get("status").cloned();
    if status.as_deref().is_some_and(|s| !crate::tuition::STATUSES.contains(&s)) {
        return Err(invalid(&auth, "status"));
    }
    let month = q.get("month").map(|_| date(&auth, q.get("month"), "month")).transpose()?;
    let filter = reads::FollowUpFilter {
        status,
        month: month.and_then(|d| d.with_day(1)),
        group: uuid("groupId")?,
        programme: uuid("programmeId")?,
        payer: uuid("payerId")?,
        name: q.get("q").map(|v| arabic::normalise(&v.chars().take(80).collect::<String>())).filter(|v| !v.is_empty()),
        by_student: false,
        after: q.get("cursor").map(|c| crate::tuition::parse_after(c).ok_or_else(|| invalid(&auth, "cursor"))).transpose()?,
    };
    let page = reads::follow_up(&req.tx, req.actor.school.today, &filter).await.map_err(|e| refused(&auth, e))?;
    let items: Vec<Value> = page
        .rows
        .iter()
        .map(follow_json)
        .collect();
    let body = json!({"items": items, "nextCursor": page.next.map(crate::tuition::encode_after)});
    done(&auth, req, StatusCode::OK, body).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalmentBody {
    amount: i64,
    #[serde(deserialize_with = "de_day")]
    due_on: NaiveDate,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChargeBody {
    student_id: Uuid,
    payer_id: Uuid,
    kind: String,
    description: String,
    #[serde(default, deserialize_with = "de_opt_day")]
    period_month: Option<NaiveDate>,
    amount: i64,
    #[serde(default, deserialize_with = "de_opt_day")]
    due_on: Option<NaiveDate>,
    #[serde(default)]
    instalments: Vec<InstalmentBody>,
    source_reference: Option<String>,
}

async fn add_charge(auth: Auth, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let b: ChargeBody = read_json(&headers, &body)?;
    let new = writes::NewCharge {
        student_id: b.student_id,
        payer_id: b.payer_id,
        kind: &b.kind,
        description: &b.description,
        period_month: b.period_month.and_then(|d| d.with_day(1)),
        amount: b.amount,
        due_on: b.due_on,
        instalments: b.instalments.iter().map(|i| writes::Instalment { amount: i.amount, due_on: i.due_on }).collect(),
        source_reference: b.source_reference.as_deref(),
    };
    let created = writes::add_charge(&req, &new).await.map_err(|e| refused(&auth, e))?;
    let body = full_charge(&req, &auth, created).await?;
    done(&auth, req, StatusCode::CREATED, body).await
}

async fn charge(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    let body = full_charge(&req, &auth, id(&auth, &p, "chargeId")?).await?;
    done(&auth, req, StatusCode::OK, body).await
}

#[derive(Deserialize)]
struct AdjustBody {
    kind: String,
    amount: i64,
    reason: String,
}

async fn adjust(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::AdjustCharges);
    let charge = id(&auth, &p, "chargeId")?;
    let b: AdjustBody = read_json(&headers, &body)?;
    let kind = writes::Adjustment::parse(&b.kind).ok_or_else(|| invalid(&auth, "kind"))?;
    writes::adjust_charge(&req, charge, kind, b.amount, &b.reason).await.map_err(|e| refused(&auth, e))?;
    let body = full_charge(&req, &auth, charge).await?;
    done(&auth, req, StatusCode::CREATED, body).await
}

fn schedule_json(s: &reads::Schedule) -> Value {
    json!({"id": s.id, "name": s.name, "amount": s.amount, "dueDay": s.due_day, "programmeId": s.programme_id, "groupId": s.group_id})
}

async fn schedules(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    let list = reads::schedules(&req.tx).await.map_err(|e| refused(&auth, e))?;
    let body = list.iter().map(schedule_json).collect();
    done(&auth, req, StatusCode::OK, body).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleBody {
    name: String,
    amount: i64,
    due_day: i16,
    programme_id: Option<Uuid>,
    group_id: Option<Uuid>,
}

async fn add_schedule(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let b: ScheduleBody = read_json(&headers, &body)?;
    let name = b.name.trim();
    if !(1..=80).contains(&name.chars().count()) {
        return Err(invalid(&auth, "name"));
    }
    if b.amount <= 0 {
        return Err(auth.problem(ProblemCode::AmountInvalid));
    }
    if !(1..=28).contains(&b.due_day) {
        return Err(invalid(&auth, "dueDay"));
    }
    // Exactly one target, and one of this school's.
    let targets = reads::schedule_targets(&req.tx).await.map_err(|e| refused(&auth, e))?;
    let known = |id: Uuid, is_group: bool| targets.iter().any(|t| t.id == id && t.is_group == is_group);
    match (b.programme_id, b.group_id) {
        (Some(p), None) if known(p, false) => {}
        (None, Some(g)) if known(g, true) => {}
        _ => return Err(invalid(&auth, "programmeId")),
    }
    let new = writes::NewSchedule {
        id: uuid_v7((config.now_ms)()),
        name,
        amount: b.amount,
        due_day: b.due_day,
        programme_id: b.programme_id,
        group_id: b.group_id,
    };
    writes::create_schedule(&req, &new).await.map_err(|e| refused(&auth, e))?;
    let body = schedule_json(&reads::Schedule {
        id: new.id,
        name: name.to_string(),
        amount: b.amount,
        due_day: b.due_day,
        programme_id: b.programme_id,
        group_id: b.group_id,
    });
    done(&auth, req, StatusCode::CREATED, body).await
}

async fn archive_schedule(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    writes::archive_schedule(&req, id(&auth, &p, "scheduleId")?).await.map_err(|e| refused(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(axum::response::IntoResponse::into_response(StatusCode::NO_CONTENT))
}

async fn preview(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let schedule = q.get("scheduleId").and_then(|v| v.parse::<Uuid>().ok()).ok_or_else(|| invalid(&auth, "scheduleId"))?;
    let month = date(&auth, q.get("month"), "month")?;
    let (rows, hash) = reads::preview(&req.tx, schedule, month.with_day(1).unwrap_or(month)).await.map_err(|e| refused(&auth, e))?;
    let rows: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "studentId": r.student_id, "studentName": r.student_name, "payerId": r.payer_guardian_id,
                "payerName": r.payer_name, "amount": r.amount, "dueOn": r.due_on.to_string(), "state": r.state,
            })
        })
        .collect();
    done(&auth, req, StatusCode::OK, json!({"hash": hash, "rows": rows})).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GenerationBody {
    schedule_id: Uuid,
    #[serde(deserialize_with = "de_day")]
    month: NaiveDate,
    hash: String,
}

async fn generate(auth: Auth, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let b: GenerationBody = read_json(&headers, &body)?;
    let month = b.month.with_day(1).unwrap_or(b.month);
    let posted = writes::post_charges(&req, b.schedule_id, month, &b.hash).await.map_err(|e| refused(&auth, e))?;
    done(&auth, req, StatusCode::CREATED, json!({"posted": posted})).await
}

/// openapi `Account`: the charges shown and the totals of exactly those, with the payer's credit.
/// 404 for a guardian this school does not have.
async fn account_json(req: &Request<'_>, auth: &Auth, guardian: Uuid, charges: &[reads::Balance], payments: &[reads::Payment], reader: Option<Uuid>) -> Result<Value, Problem> {
    let names = names_of(req, auth, charges, Some(guardian)).await?;
    let payer_name = names.get(&guardian).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let account = reads::account(&req.tx, req.actor.school.today, guardian).await.map_err(|e| refused(auth, e))?.unwrap_or_default();
    let sum = |f: fn(&reads::Balance) -> i64| charges.iter().map(f).sum::<i64>();
    Ok(json!({
        "payerId": guardian,
        "payerName": payer_name,
        "charged": sum(|c| c.adjusted_amount),
        "paid": sum(|c| c.paid_amount),
        "outstanding": sum(|c| c.outstanding),
        "overdue": sum(|c| c.overdue_amount),
        "credit": account.credit,
        "charges": charge_list(req, auth, charges, &names, reader).await?,
        "payments": payments.iter().map(|p| payment_json(p, p.receipt.as_ref())).collect::<Vec<_>>(),
    }))
}

async fn print_payer(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(p): Path<HashMap<String, String>>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let payer = id(&auth, &p, "payerId")?;
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::finance::payers::print_payer(auth, &db, &services, payer, &form).await
}

async fn print_charge(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(p): Path<HashMap<String, String>>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let charge = id(&auth, &p, "chargeId")?;
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::finance::charges::print_charge(auth, &db, &services, charge, &form).await
}

/// `month` (`YYYY-MM`) and `sort` (`date`, `-amount`…) of a payer account, both optional (046).
fn narrow_account(q: &HashMap<String, String>, charges: &mut Vec<reads::Balance>, payments: &mut Vec<reads::Payment>) {
    let state = crate::web::finance::payers::account_state(q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    if let Some(month) = crate::web::finance::payers::month(state.filter("month")) {
        let first = |d: NaiveDate| d.with_day(1).unwrap_or(d);
        charges.retain(|c| c.period_month.map(first) == Some(month));
        payments.retain(|p| first(p.received_on) == month);
    }
    match state.sort.as_str() {
        "amount" => charges.sort_by_key(|c| c.adjusted_amount),
        "outstanding" => charges.sort_by_key(|c| c.outstanding),
        "date" => payments.sort_by_key(|p| p.received_on),
        "paid" => payments.sort_by_key(|p| p.amount),
        _ => {}
    }
    if state.desc {
        if matches!(state.sort.as_str(), "date" | "paid") { payments.reverse() } else { charges.reverse() }
    }
}

async fn payer(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    let guardian = id(&auth, &p, "payerId")?;
    let filter = reads::BalanceFilter { payer: Some(guardian), ..Default::default() };
    let mut charges = reads::balances(&req.tx, req.actor.school.today, filter).await.map_err(|e| refused(&auth, e))?;
    let mut payments = reads::payments_of(&req.tx, guardian).await.map_err(|e| refused(&auth, e))?;
    narrow_account(&q, &mut charges, &mut payments);
    let mut body = account_json(&req, &auth, guardian, &charges, &payments, None).await?;
    body["total"] = json!(charges.len() + payments.len());
    done(&auth, req, StatusCode::OK, body).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AllocationBody {
    charge_id: Uuid,
    amount: i64,
}

fn allocations(list: &[AllocationBody]) -> Vec<writes::Allocation> {
    list.iter().map(|a| writes::Allocation { charge_id: a.charge_id, amount: a.amount }).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaymentBody {
    payer_id: Uuid,
    #[serde(deserialize_with = "de_day")]
    received_on: NaiveDate,
    method: String,
    reference: Option<String>,
    amount: i64,
    #[serde(default)]
    allocations: Vec<AllocationBody>,
    replaces_id: Option<Uuid>,
    request_id: Option<Uuid>,
}

fn method(auth: &Auth, value: &str) -> Result<(), Problem> {
    if matches!(value, "cash" | "transfer") { Ok(()) } else { Err(invalid(auth, "method")) }
}

async fn pay(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<crate::jobs::EventsQueue>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let b: PaymentBody = read_json(&headers, &body)?;
    method(&auth, &b.method)?;
    if b.received_on > req.actor.school.today {
        return Err(invalid(&auth, "receivedOn"));
    }
    let new = writes::NewPayment {
        payer_id: b.payer_id,
        received_on: b.received_on,
        method: &b.method,
        reference: b.reference.as_deref().map(str::trim).filter(|r| !r.is_empty()),
        amount: b.amount,
        allocations: allocations(&b.allocations),
        replaces_id: b.replaces_id,
        request_id: b.request_id,
    };
    let created = writes::record_payment(&req, &new).await.map_err(|e| refused(&auth, e))?;
    let intent = db::inbox::dispatch::feature_intent_for_source(&req, "payments", created)
        .await
        .map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    let body = one_payment(&req, &auth, created).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::obs::biz(crate::obs::BizEvent::PaymentRecorded, Some(crate::obs::BizMode::Payment), 1);
    crate::inbox::delivery::announce(queue.as_ref().map(|q| &q.0), school, intent).await;
    Ok(reply(StatusCode::CREATED, &body))
}

async fn allocate(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let payment = id(&auth, &p, "paymentId")?;
    let list: Vec<AllocationBody> = read_json(&headers, &body)?;
    if list.is_empty() {
        return Err(invalid(&auth, "allocations"));
    }
    writes::allocate(&req, payment, &allocations(&list)).await.map_err(|e| refused(&auth, e))?;
    let body = one_payment(&req, &auth, payment).await?;
    done(&auth, req, StatusCode::CREATED, body).await
}

#[derive(Deserialize)]
struct ReasonBody {
    reason: String,
}

async fn reverse(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let payment = id(&auth, &p, "paymentId")?;
    let b: ReasonBody = read_json(&headers, &body)?;
    let created = writes::reverse_payment(&req, payment, &b.reason).await.map_err(|e| refused(&auth, e))?;
    let body = one_payment(&req, &auth, created).await?;
    crate::obs::biz(crate::obs::BizEvent::PaymentReversed, Some(crate::obs::BizMode::Reversal), 1);
    done(&auth, req, StatusCode::CREATED, body).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefundBody {
    payer_id: Uuid,
    amount: i64,
    method: String,
    #[serde(deserialize_with = "de_day")]
    paid_on: NaiveDate,
    reason: String,
}

async fn refund(auth: Auth, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::RecordTuition);
    let b: RefundBody = read_json(&headers, &body)?;
    method(&auth, &b.method)?;
    if b.paid_on > req.actor.school.today {
        return Err(invalid(&auth, "paidOn"));
    }
    let created = writes::refund(&req, b.payer_id, b.amount, &b.method, &b.reason, b.paid_on).await.map_err(|e| refused(&auth, e))?;
    let body = one_payment(&req, &auth, created).await?;
    done(&auth, req, StatusCode::CREATED, body).await
}

async fn reconciliation(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    let (from, to) = (date(&auth, q.get("from"), "from")?, date(&auth, q.get("to"), "to")?);
    if from > to {
        return Err(invalid(&auth, "to"));
    }
    let totals = reads::reconciliation(&req.tx, from, to).await.map_err(|e| refused(&auth, e))?;
    let of = |method: &str| {
        let found = totals.iter().find(|t| t.method == method);
        json!({
            "total": found.map_or(0, |t| t.total),
            "payments": found.map_or(&[][..], |t| &t.payments).iter().map(|p| json!({
                "id": p.id, "kind": p.kind, "payerId": p.payer_guardian_id, "payerName": p.payer,
                "receivedOn": p.received_on.to_string(), "method": method, "reference": p.reference, "amount": p.amount,
            })).collect::<Vec<_>>(),
        })
    };
    let body = json!({"cash": of("cash"), "transfer": of("transfer")});
    done(&auth, req, StatusCode::OK, body).await
}

async fn settings(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewTuition);
    let limit = reads::approval_limit(&req.tx).await.map_err(|e| refused(&auth, e))?;
    done(&auth, req, StatusCode::OK, json!({"approvalLimit": limit})).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsBody {
    approval_limit: i64,
}

async fn set_settings(auth: Auth, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageTuitionSettings);
    let b: SettingsBody = read_json(&headers, &body)?;
    writes::set_approval_limit(&req, b.approval_limit).await.map_err(|e| refused(&auth, e))?;
    done(&auth, req, StatusCode::OK, json!({"approvalLimit": b.approval_limit})).await
}

/// The guardian's statement. `view`, `child`, `month` and `sort` narrow it (046); without them it
/// is whole. `views` counts the charges under the child and month filters.
async fn statement(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let found = crate::tuition::statement(&req).await.map_err(|e| refused(&auth, e))?;
    let mut s = found.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    if let Some(child) = q.get("child").and_then(|c| c.parse::<Uuid>().ok()) {
        s.charges.retain(|c| c.student_id == child);
        s.payments.clear();
    }
    narrow_account(&q, &mut s.charges, &mut s.payments);
    let owing = s.charges.iter().filter(|c| domain::directory_views::owes(c.outstanding)).count();
    let views = json!({"outstanding": owing, "paid": s.charges.len() - owing, "all": s.charges.len()});
    match q.get("view").map(String::as_str) {
        Some("outstanding") => {
            s.charges.retain(|c| domain::directory_views::owes(c.outstanding));
            s.payments.clear();
        }
        Some("paid") => s.charges.retain(|c| !domain::directory_views::owes(c.outstanding)),
        _ => {}
    }
    let mut body = account_json(&req, &auth, s.guardian, &s.charges, &s.payments, Some(s.guardian)).await?;
    body["views"] = views;
    body["total"] = json!(s.charges.len() + s.payments.len());
    done(&auth, req, StatusCode::OK, body).await
}

async fn print_statement(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::family::statement::print_statement(auth, &db, &services, &form).await
}

async fn child_charges(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let student = id(&auth, &p, "studentId")?;
    // Not linked, or linked without seeing money: the same 403.
    match crate::family::load_child(&req, student).await.map_err(|e| auth.internal(e))? {
        Ok(child) if child.statement => {}
        Ok(_) | Err(Refusal::Forbidden) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(Refusal::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
    }
    let guardian = reads::own_guardian(&req.tx, req.actor.person_id).await.map_err(|e| refused(&auth, e))?;
    let filter = reads::BalanceFilter { student: Some(student), ..Default::default() };
    let list = reads::balances(&req.tx, req.actor.school.today, filter).await.map_err(|e| refused(&auth, e))?;
    let names = names_of(&req, &auth, &list, None).await?;
    let body = Value::Array(charge_list(&req, &auth, &list, &names, Some(guardian.unwrap_or_default())).await?);
    done(&auth, req, StatusCode::OK, body).await
}

/// openapi `Receipt` (research R15, R18): the school as at issue, lines and amounts in minor units.
/// Finance with `ViewReceipt` or the payer of the payment; row-level security leaves nobody else a row.
async fn receipt(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let guardian = req.actor.role == Role::Guardian;
    if !guardian && !may(&req.actor, Action::ViewReceipt) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let found = receipts::receipt(&req.tx, id(&auth, &p, "receiptId")?).await.map_err(|e| refused(&auth, e))?;
    let r = found.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    if guardian {
        receipts::audit_downloaded(&req, r.id, r.number).await.map_err(|e| refused(&auth, e))?;
    }
    let text = |k: &str| r.identity.get(k).and_then(Value::as_str).map(str::to_owned);
    let language = text("language").unwrap_or_else(|| "ar".into());
    let name = if language == "ar" { text("name_ar") } else { text("name_latin").or_else(|| text("name_ar")) };
    let minor_units = r.identity.get("currency_minor_units").and_then(Value::as_i64).unwrap_or(2);
    let currency = text("currency").unwrap_or_default();
    let words = (language == "ar").then(|| domain::amount_words::amount_in_words(r.amount, minor_units.clamp(0, 4) as u8, &currency)).flatten();
    let body = json!({
        "id": r.id, "number": r.number, "paymentId": r.payment_id, "issuedAt": r.issued_at.to_rfc3339(),
        "receivedOn": r.received_on.to_string(), "method": r.method, "reference": r.reference, "payerName": r.payer_name,
        "amount": r.amount, "amountInWords": words, "creditAmount": r.credit_amount, "backfilled": r.backfilled,
        "reversal": r.reversed_on.map(|d| json!({"reversedOn": d.to_string(), "replacementReceiptNumber": r.replacement_number})),
        "lines": r.lines.iter().map(|l| json!({
            "studentName": l.student_name, "groupName": l.group_name, "description": l.description,
            "periodMonth": opt_day(l.period_month), "amount": l.amount,
        })).collect::<Vec<_>>(),
        "school": {
            "name": name, "address": text("address"), "phone": text("phone"), "email": text("email"),
            "logoUrl": text("logo_object_key").map(|k| crate::page::logo_path(Some(&k))),
            "legalIdentifiers": r.identity.get("legal_identifiers").cloned().unwrap_or_else(|| json!([])),
            "currency": currency, "currencyMinorUnits": minor_units, "digitSystem": text("digit_system"),
            "monthNames": text("month_names"), "language": language,
        },
    });
    done(&auth, req, StatusCode::OK, body).await
}

async fn print_reconciliation(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::finance::reconciliation::print_range(req, &auth, &services, &form).await
}
