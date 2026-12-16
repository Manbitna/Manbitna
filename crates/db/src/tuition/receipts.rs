//! Receipts (feature 006, receipts milestone: migration 0072, research R14 to R19).
//!
//! A receipt is issued by `app.tuition_record_payment`, so there is no issue call here. This module
//! reads the document ([`receipt`]), records a desk print ([`print`]), lists a payer's receipts and
//! saves the legal identifiers printed on them. Row-level security decides who gets a row: finance with
//! `tuition`, or the payer of the payment, and nobody else.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{TuitionError, TuitionResult, actions};
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// One line of a receipt: an allocation to a pupil's charge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiptLine {
    pub student_name: String,
    /// The group of the billed period; `None` when unknown (the document leaves it out).
    pub group_name: Option<String>,
    /// The charge's own description, for example «رسوم شهر نوفمبر».
    pub description: String,
    /// `tuition`, `opening_balance` or `other`.
    pub kind: String,
    /// First day of the charged month; `None` for an opening balance or an "other" charge.
    pub period_month: Option<NaiveDate>,
    pub amount: i64,
}

/// A receipt as the document shows it. Everything that can change after issue comes frozen from the
/// receipt; amounts and dates come from the insert-only ledger rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub number: i64,
    pub payer_name: String,
    /// Unapplied credit created by this payment at issue.
    pub credit_amount: i64,
    pub backfilled: bool,
    pub issued_at: DateTime<Utc>,
    /// The school as at issue (name, address, logo key, legal identifiers, digits, currency…).
    pub identity: Value,
    pub received_on: NaiveDate,
    /// `cash` or `transfer`.
    pub method: String,
    pub reference: Option<String>,
    /// The single total received.
    pub amount: i64,
    /// Set when the payment was reversed: the reversal's date.
    pub reversed_on: Option<NaiveDate>,
    /// The number of the receipt of the replacement payment, when there is one.
    pub replacement_number: Option<i64>,
    pub lines: Vec<ReceiptLine>,
}

/// The receipt, or `None` when it does not exist or the caller may not read it (both are a 404).
pub async fn receipt(tx: &impl GenericClient, id: Uuid) -> TuitionResult<Option<Receipt>> {
    let rows = tx
        .query_typed(
            "SELECT receipt_id, payment_id, number, payer_name, credit_amount, backfilled, identity, received_on, method, \
                    reference, amount, reversed_on, replacement_number, student_name, group_name, description, charge_kind, \
                    period_month, line_amount, issued_at \
               FROM app.tuition_receipt($1)",
            &[(&id, Type::UUID)],
        )
        .await?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let mut receipt = Receipt {
        id: first.get(0),
        payment_id: first.get(1),
        number: first.get(2),
        payer_name: first.get(3),
        credit_amount: first.get(4),
        backfilled: first.get(5),
        issued_at: first.get(19),
        identity: first.get(6),
        received_on: first.get(7),
        method: first.get(8),
        reference: first.get(9),
        amount: first.get(10),
        reversed_on: first.get(11),
        replacement_number: first.get(12),
        lines: Vec::new(),
    };
    for r in &rows {
        // A receipt whose whole amount is credit comes back as one row with NULL line columns.
        if let Some(student_name) = r.get::<_, Option<String>>(13) {
            receipt.lines.push(ReceiptLine {
                student_name,
                group_name: r.get(14),
                description: r.get(15),
                kind: r.get(16),
                period_month: r.get(17),
                amount: r.get(18),
            });
        }
    }
    Ok(Some(receipt))
}

/// The first receipt of a payment: its id and number. `None` for a reversal, a refund or an unreadable payment.
pub async fn for_payment(
    tx: &impl GenericClient,
    payment: Uuid,
) -> TuitionResult<Option<(Uuid, i64)>> {
    let rows = tx
        .query_typed(
            "SELECT id, number FROM receipts WHERE payment_id = $1 ORDER BY number LIMIT 1",
            &[(&payment, Type::UUID)],
        )
        .await?;
    Ok(rows.first().map(|r| (r.get(0), r.get(1))))
}

/// All receipt ids belonging to the same payment as `receipt_id`, in number order (for 2-up printing of sibling receipts).
pub async fn sibling_ids(tx: &impl GenericClient, receipt_id: Uuid) -> TuitionResult<Vec<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT r2.id FROM receipts r1 JOIN receipts r2 ON r2.payment_id = r1.payment_id \
              WHERE r1.id = $1 ORDER BY r2.number",
            &[(&receipt_id, Type::UUID)],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

/// A receipt in a payer's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiptSummary {
    pub receipt_id: Uuid,
    pub payment_id: Uuid,
    pub number: i64,
    pub received_on: NaiveDate,
    pub amount: i64,
    pub reversed: bool,
    pub replacement_number: Option<i64>,
}

/// The receipts of a payer, newest number first.
pub async fn for_payer(tx: &impl GenericClient, payer: Uuid) -> TuitionResult<Vec<ReceiptSummary>> {
    let rows = tx
        .query_typed(
            "SELECT receipt_id, payment_id, number, received_on, amount, reversed, replacement_number \
               FROM app.tuition_receipts_for_payer($1)",
            &[(&payer, Type::UUID)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| ReceiptSummary {
            receipt_id: r.get(0),
            payment_id: r.get(1),
            number: r.get(2),
            received_on: r.get(3),
            amount: r.get(4),
            reversed: r.get(5),
            replacement_number: r.get(6),
        })
        .collect())
}

/// How a print is marked (research R17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintKind {
    Original,
    Copy,
}

/// Records a desk print and says whether it is the original or a copy. Finance only.
pub async fn print(req: &Request<'_>, receipt: Uuid) -> TuitionResult<PrintKind> {
    let kind: String = req
        .tx
        .query_typed(
            "SELECT app.tuition_print_receipt($1)",
            &[(&receipt, Type::UUID)],
        )
        .await?[0]
        .get(0);
    let mut event = AuditEvent::new(actions::RECEIPT_PRINTED, "receipt", receipt);
    event.changes = json!({"kind": [Value::Null, kind]});
    audit(&req.tx, req, req.request_id, &event)
        .await
        .map_err(TuitionError::from)?;
    Ok(if kind == "original" {
        PrintKind::Original
    } else {
        PrintKind::Copy
    })
}

/// Audits the issue of the receipt of a payment just recorded in this transaction.
pub(super) async fn audit_issued(req: &Request<'_>, payment: Uuid) -> TuitionResult<()> {
    let Some((id, number)) = for_payment(&req.tx, payment).await? else {
        return Ok(());
    };
    let mut event = AuditEvent::new(actions::RECEIPT_ISSUED, "receipt", id);
    event.changes = json!({"number": [Value::Null, number], "payment": [Value::Null, payment]});
    audit(&req.tx, req, req.request_id, &event)
        .await
        .map_err(TuitionError::from)
}

/// A payer's or a guardian's view or download of a receipt (an audit row, nothing else).
pub async fn audit_downloaded(req: &Request<'_>, receipt: Uuid, number: i64) -> TuitionResult<()> {
    let mut event = AuditEvent::new(actions::RECEIPT_DOWNLOADED, "receipt", receipt);
    event.changes = json!({"number": number});
    audit(&req.tx, req, req.request_id, &event)
        .await
        .map_err(TuitionError::from)
}

/// One legal identifier printed on the receipts (research R19).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegalIdentifier {
    pub label: String,
    pub value: String,
}

/// The school's legal identifiers, in the order they print.
pub async fn legal_identifiers(tx: &impl GenericClient) -> TuitionResult<Vec<LegalIdentifier>> {
    let rows = tx
        .query_typed(
            "SELECT e->>'label', e->>'value' FROM tuition_settings t, jsonb_array_elements(t.legal_identifiers) WITH ORDINALITY AS x(e, o) \
              WHERE t.school_id = (SELECT app.current_school_id()) ORDER BY x.o",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| LegalIdentifier {
            label: r.get(0),
            value: r.get(1),
        })
        .collect())
}

/// Saves the legal identifiers (at most five, label and value both set). Row-level security admits
/// the director and the finance officer; another role updates no row and gets [`TuitionError::Forbidden`].
pub async fn set_legal_identifiers(
    req: &Request<'_>,
    items: &[LegalIdentifier],
) -> TuitionResult<()> {
    let body = Value::Array(
        items
            .iter()
            .map(|i| json!({"label": i.label.trim(), "value": i.value.trim()}))
            .collect(),
    );
    let by = req.actor.membership_id;
    let old = req
        .tx
        .query_typed(
            "UPDATE tuition_settings s SET legal_identifiers = $1, updated_at = now(), updated_by = $2 \
               FROM tuition_settings o WHERE s.school_id = o.school_id AND s.school_id = (SELECT app.current_school_id()) \
             RETURNING o.legal_identifiers",
            &[(&body, Type::JSONB), (&by, Type::UUID)],
        )
        .await?;
    let Some(old) = old.first().map(|r| r.get::<_, Value>(0)) else {
        return Err(TuitionError::Forbidden);
    };
    let mut event = AuditEvent::new(actions::SETTINGS_UPDATED, "school", req.actor.school_id);
    event.changes = json!({"legal_identifiers": [old, body]});
    audit(&req.tx, req, req.request_id, &event)
        .await
        .map_err(TuitionError::from)
}
