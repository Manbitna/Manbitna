//! Tuition writes: one call to a 0065 function, then its audit event, in the request's transaction.

use chrono::NaiveDate;
use serde_json::{Value, json};
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{TuitionError, TuitionResult, actions};
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

async fn record(req: &Request<'_>, event: AuditEvent) -> TuitionResult<()> {
    audit(&req.tx, req, req.request_id, &event)
        .await
        .map_err(TuitionError::from)
}

/// An instalment of a new charge.
#[derive(Clone, Copy, Debug)]
pub struct Instalment {
    pub amount: i64,
    pub due_on: NaiveDate,
}

/// A new charge or opening balance (FR-001, FR-002, FR-005).
#[derive(Clone, Debug)]
pub struct NewCharge<'a> {
    pub student_id: Uuid,
    pub payer_id: Uuid,
    /// `tuition`, `opening_balance` or `other`.
    pub kind: &'a str,
    pub description: &'a str,
    pub period_month: Option<NaiveDate>,
    pub amount: i64,
    /// Required when `instalments` is empty.
    pub due_on: Option<NaiveDate>,
    pub instalments: Vec<Instalment>,
    pub source_reference: Option<&'a str>,
}

/// Adds one charge and returns its id.
pub async fn add_charge(req: &Request<'_>, charge: &NewCharge<'_>) -> TuitionResult<Uuid> {
    let body = json!({
        "studentId": charge.student_id,
        "payerId": charge.payer_id,
        "kind": charge.kind,
        "description": charge.description,
        "periodMonth": charge.period_month.map(|d| d.to_string()),
        "amount": charge.amount,
        "dueOn": charge.due_on.map(|d| d.to_string()),
        "instalments": charge.instalments.iter().map(|i| json!({"amount": i.amount, "dueOn": i.due_on.to_string()})).collect::<Vec<_>>(),
        "sourceReference": charge.source_reference,
    });
    let id: Uuid = req
        .tx
        .query_typed("SELECT app.tuition_add_charge($1)", &[(&body, Type::JSONB)])
        .await?[0]
        .get(0);
    let mut event = AuditEvent::new(actions::CHARGE_ADDED, "charge", id);
    event.changes =
        json!({"amount": [Value::Null, charge.amount], "kind": [Value::Null, charge.kind]});
    record(req, event).await?;
    Ok(id)
}

/// The kind of an adjustment. Discount, waiver and cancellation take a positive reduction; a
/// correction is signed as it changes the charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjustment {
    Discount,
    Waiver,
    Cancellation,
    Correction,
}

impl Adjustment {
    pub fn as_str(self) -> &'static str {
        match self {
            Adjustment::Discount => "discount",
            Adjustment::Waiver => "waiver",
            Adjustment::Cancellation => "cancellation",
            Adjustment::Correction => "correction",
        }
    }

    pub fn parse(s: &str) -> Option<Adjustment> {
        Some(match s {
            "discount" => Adjustment::Discount,
            "waiver" => Adjustment::Waiver,
            "cancellation" => Adjustment::Cancellation,
            "correction" => Adjustment::Correction,
            _ => return None,
        })
    }
}

/// Adjusts a charge (FR-004). `amount` is the reduction (positive) for discount, waiver and
/// cancellation, and the signed change for a correction; it is stored signed (data-model.md
/// `charge_adjustments.amount`).
pub async fn adjust_charge(
    req: &Request<'_>,
    charge: Uuid,
    kind: Adjustment,
    amount: i64,
    reason: &str,
) -> TuitionResult<Uuid> {
    let stored = match kind {
        Adjustment::Correction => amount,
        _ => -amount,
    };
    if kind != Adjustment::Correction && amount <= 0 {
        return Err(TuitionError::Rule("amount_invalid".into()));
    }
    let id: Uuid = req
        .tx
        .query_typed(
            "SELECT app.tuition_adjust_charge($1, $2, $3, $4)",
            &[
                (&charge, Type::UUID),
                (&kind.as_str(), Type::TEXT),
                (&stored, Type::INT8),
                (&reason, Type::TEXT),
            ],
        )
        .await?[0]
        .get(0);
    let mut event = AuditEvent::new(actions::CHARGE_ADJUSTED, "charge", charge).reason(reason);
    event.changes = json!({"adjustment": [Value::Null, id], "kind": [Value::Null, kind.as_str()], "amount": [Value::Null, stored]});
    record(req, event).await?;
    Ok(id)
}

/// A part of a payment applied to a charge.
#[derive(Clone, Copy, Debug)]
pub struct Allocation {
    pub charge_id: Uuid,
    pub amount: i64,
}

fn allocations_json(list: &[Allocation]) -> Value {
    Value::Array(
        list.iter()
            .map(|a| json!({"chargeId": a.charge_id, "amount": a.amount}))
            .collect(),
    )
}

/// A payment received at the desk (FR-006, FR-007).
#[derive(Clone, Debug)]
pub struct NewPayment<'a> {
    pub payer_id: Uuid,
    pub received_on: NaiveDate,
    /// `cash` or `transfer`.
    pub method: &'a str,
    pub reference: Option<&'a str>,
    pub amount: i64,
    pub allocations: Vec<Allocation>,
    /// A reversed payment this one corrects (US3).
    pub replaces_id: Option<Uuid>,
}

/// Records a payment with its allocations and returns its id; the rest is unapplied credit.
pub async fn record_payment(req: &Request<'_>, payment: &NewPayment<'_>) -> TuitionResult<Uuid> {
    let body = json!({
        "payerId": payment.payer_id,
        "receivedOn": payment.received_on.to_string(),
        "method": payment.method,
        "reference": payment.reference,
        "amount": payment.amount,
        "allocations": allocations_json(&payment.allocations),
        "replacesId": payment.replaces_id,
    });
    let id: Uuid = req
        .tx
        .query_typed(
            "SELECT app.tuition_record_payment($1)",
            &[(&body, Type::JSONB)],
        )
        .await?[0]
        .get(0);
    let mut event = AuditEvent::new(actions::PAYMENT_RECORDED, "payment", id);
    event.changes = json!({
        "amount": [Value::Null, payment.amount],
        "method": [Value::Null, payment.method],
        "allocations": [Value::Null, allocations_json(&payment.allocations)],
        "replaces": [Value::Null, payment.replaces_id],
    });
    record(req, event).await?;
    super::receipts::audit_issued(req, id).await?;
    Ok(id)
}

/// Allocates part of a payment's unapplied credit (FR-007).
pub async fn allocate(
    req: &Request<'_>,
    payment: Uuid,
    allocations: &[Allocation],
) -> TuitionResult<()> {
    let body = allocations_json(allocations);
    req.tx
        .query_typed(
            "SELECT app.tuition_allocate($1, $2)",
            &[(&payment, Type::UUID), (&body, Type::JSONB)],
        )
        .await?;
    let mut event = AuditEvent::new(actions::PAYMENT_ALLOCATED, "payment", payment);
    event.changes = json!({"allocations": [Value::Null, body]});
    record(req, event).await
}

/// Reverses a payment or a refund with a reason (FR-010) and returns the reversal's id.
pub async fn reverse_payment(
    req: &Request<'_>,
    payment: Uuid,
    reason: &str,
) -> TuitionResult<Uuid> {
    let id: Uuid = req
        .tx
        .query_typed(
            "SELECT app.tuition_reverse_payment($1, $2)",
            &[(&payment, Type::UUID), (&reason, Type::TEXT)],
        )
        .await?[0]
        .get(0);
    let mut event = AuditEvent::new(actions::PAYMENT_REVERSED, "payment", payment).reason(reason);
    event.changes = json!({"reversal": [Value::Null, id]});
    record(req, event).await?;
    Ok(id)
}

/// Pays money back from the payer's credit, with a reason (FR-010). Returns the refund's id.
pub async fn refund(
    req: &Request<'_>,
    payer: Uuid,
    amount: i64,
    method: &str,
    reason: &str,
    on: NaiveDate,
) -> TuitionResult<Uuid> {
    let id: Uuid = req
        .tx
        .query_typed(
            "SELECT app.tuition_refund($1, $2, $3, $4, $5)",
            &[
                (&payer, Type::UUID),
                (&amount, Type::INT8),
                (&method, Type::TEXT),
                (&reason, Type::TEXT),
                (&on, Type::DATE),
            ],
        )
        .await?[0]
        .get(0);
    let mut event = AuditEvent::new(actions::REFUND_RECORDED, "payment", id).reason(reason);
    event.changes = json!({"amount": [Value::Null, amount], "payer": [Value::Null, payer]});
    record(req, event).await?;
    Ok(id)
}

/// Posts a previewed month (FR-003) and returns how many charges were created.
pub async fn post_charges(
    req: &Request<'_>,
    schedule: Uuid,
    month: NaiveDate,
    hash: &str,
) -> TuitionResult<i32> {
    let posted: i32 = req
        .tx
        .query_typed(
            "SELECT app.tuition_post_charges($1, $2, $3)",
            &[
                (&schedule, Type::UUID),
                (&month, Type::DATE),
                (&hash, Type::TEXT),
            ],
        )
        .await?[0]
        .get(0);
    let mut event = AuditEvent::new(actions::CHARGES_POSTED, "fee_schedule", schedule);
    event.changes =
        json!({"month": [Value::Null, month.to_string()], "posted": [Value::Null, posted]});
    record(req, event).await?;
    Ok(posted)
}

/// A new fee schedule (data-model.md fee_schedules): exactly one of programme and group.
#[derive(Clone, Debug)]
pub struct NewSchedule<'a> {
    pub id: Uuid,
    pub name: &'a str,
    pub amount: i64,
    pub due_day: i16,
    pub programme_id: Option<Uuid>,
    pub group_id: Option<Uuid>,
}

/// Creates a fee schedule. Row-level security admits finance only.
pub async fn create_schedule(req: &Request<'_>, s: &NewSchedule<'_>) -> TuitionResult<()> {
    let created_by = req.actor.membership_id;
    let school = req.actor.school_id;
    req.tx
        .query_typed(
            "INSERT INTO fee_schedules (id, school_id, name, amount, due_day, programme_id, group_id, created_by) \
             VALUES ($1, $2, btrim($3), $4, $5, $6, $7, $8)",
            &[
                (&s.id, Type::UUID),
                (&school, Type::UUID),
                (&s.name, Type::TEXT),
                (&s.amount, Type::INT8),
                (&s.due_day, Type::INT2),
                (&s.programme_id, Type::UUID),
                (&s.group_id, Type::UUID),
                (&created_by, Type::UUID),
            ],
        )
        .await?;
    let mut event = AuditEvent::new(actions::SCHEDULE_CREATED, "fee_schedule", s.id);
    event.changes = json!({"name": [Value::Null, s.name], "amount": [Value::Null, s.amount]});
    record(req, event).await
}

/// Archives a fee schedule: it leaves generation; its charges stay.
pub async fn archive_schedule(req: &Request<'_>, schedule: Uuid) -> TuitionResult<()> {
    let by = req.actor.membership_id;
    let rows = req
        .tx
        .query_typed(
            "UPDATE fee_schedules SET archived_at = now(), archived_by = $2 WHERE id = $1 AND archived_at IS NULL RETURNING id",
            &[(&schedule, Type::UUID), (&by, Type::UUID)],
        )
        .await?;
    if rows.is_empty() {
        return Err(TuitionError::NotFound);
    }
    record(
        req,
        AuditEvent::new(actions::SCHEDULE_ARCHIVED, "fee_schedule", schedule),
    )
    .await
}

/// Sets the approval limit (FR-004). Row-level security admits the director only: another role
/// updates no row and gets [`TuitionError::Forbidden`].
pub async fn set_approval_limit(req: &Request<'_>, limit: i64) -> TuitionResult<()> {
    if limit < 0 {
        return Err(TuitionError::Rule("amount_invalid".into()));
    }
    let by = req.actor.membership_id;
    let old = req
        .tx
        .query_typed(
            "UPDATE tuition_settings s SET approval_limit = $1, updated_at = now(), updated_by = $2 \
               FROM tuition_settings o WHERE s.school_id = o.school_id AND s.school_id = (SELECT app.current_school_id()) \
             RETURNING o.approval_limit",
            &[(&limit, Type::INT8), (&by, Type::UUID)],
        )
        .await?;
    let Some(old) = old.first().map(|r| r.get::<_, i64>(0)) else {
        return Err(TuitionError::Forbidden);
    };
    let mut event = AuditEvent::new(actions::SETTINGS_UPDATED, "school", req.actor.school_id);
    event.changes = json!({"approval_limit": [old, limit]});
    record(req, event).await
}
