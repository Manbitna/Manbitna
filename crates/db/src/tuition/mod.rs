//! Feature 006, family tuition: the ledger of migration 0065 (specs/006-family-tuition, data-model.md).
//!
//! - [`reads`]: the dated balances (`app.tuition_charge_balances`, `app.tuition_payer_accounts`), the
//!   generation preview and the settings.
//! - [`writes`]: thin calls to the write functions of 0065, each followed by its audit event in the same
//!   transaction (the SQL functions cannot see the request id).
//!
//! Every amount is an `i64` in the school currency's minor unit. The functions check the role, the
//! `tuition` grant and the ledger rules; row-level security narrows every read to what the caller may
//! see. A refusal comes back as a [`TuitionError`] carrying the problem code of contracts/openapi.yaml.

pub mod reads;
pub mod receipts;
pub mod writes;

use crate::Error;

/// The audit actions of the tuition writes (data-model.md "Audit").
pub mod actions {
    pub const CHARGES_POSTED: &str = "tuition.charges.posted";
    pub const CHARGE_ADDED: &str = "tuition.charge.added";
    pub const CHARGE_ADJUSTED: &str = "tuition.charge.adjusted";
    pub const PAYMENT_RECORDED: &str = "tuition.payment.recorded";
    pub const PAYMENT_ALLOCATED: &str = "tuition.payment.allocated";
    pub const PAYMENT_REVERSED: &str = "tuition.payment.reversed";
    pub const REFUND_RECORDED: &str = "tuition.refund.recorded";
    pub const SCHEDULE_CREATED: &str = "tuition.schedule.created";
    pub const SCHEDULE_ARCHIVED: &str = "tuition.schedule.archived";
    pub const SETTINGS_UPDATED: &str = "tuition.settings.updated";
    pub const RECEIPT_ISSUED: &str = "tuition.receipt.issued";
    pub const RECEIPT_PRINTED: &str = "tuition.receipt.printed";
    pub const RECEIPT_DOWNLOADED: &str = "tuition.receipt.downloaded";

    pub const ALL: [&str; 13] = [
        CHARGES_POSTED,
        CHARGE_ADDED,
        CHARGE_ADJUSTED,
        PAYMENT_RECORDED,
        PAYMENT_ALLOCATED,
        PAYMENT_REVERSED,
        REFUND_RECORDED,
        SCHEDULE_CREATED,
        SCHEDULE_ARCHIVED,
        SETTINGS_UPDATED,
        RECEIPT_ISSUED,
        RECEIPT_PRINTED,
        RECEIPT_DOWNLOADED,
    ];
}

/// Why a tuition write or read was refused.
#[derive(Debug)]
pub enum TuitionError {
    /// A ledger rule, with its problem code (`allocation_exceeds_payment`, `preview_changed`, …).
    Rule(String),
    /// Unknown or unreadable id (404).
    NotFound,
    /// The role or the grant does not allow it (403).
    Forbidden,
    Db(Error),
}

impl TuitionError {
    /// The stable problem code of contracts/openapi.yaml.
    pub fn code(&self) -> &str {
        match self {
            TuitionError::Rule(code) => code,
            TuitionError::NotFound => "not_found",
            TuitionError::Forbidden => "forbidden",
            TuitionError::Db(_) => "internal",
        }
    }
}

impl std::fmt::Display for TuitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TuitionError::Db(e) => write!(f, "{e}"),
            other => f.write_str(other.code()),
        }
    }
}

impl std::error::Error for TuitionError {}

impl From<Error> for TuitionError {
    fn from(e: Error) -> Self {
        TuitionError::Db(e)
    }
}

/// The problem codes the 0065 functions raise with SQLSTATE 22023.
pub const RULE_CODES: [&str; 13] = [
    "amount_invalid",
    "allocation_exceeds_payment",
    "allocation_exceeds_outstanding",
    "allocation_wrong_payer",
    "refund_exceeds_credit",
    "already_reversed",
    "reason_required",
    "above_approval_limit",
    "adjustment_below_paid",
    "instalments_mismatch",
    "preview_changed",
    "no_payer",
    "validation_failed",
];

impl From<tokio_postgres::Error> for TuitionError {
    fn from(e: tokio_postgres::Error) -> Self {
        let Some(db) = e.as_db_error() else {
            return TuitionError::Db(Error::from(e));
        };
        match (db.code().code(), db.message()) {
            ("22023", m) if RULE_CODES.contains(&m) => TuitionError::Rule(m.to_string()),
            ("P0002", _) => TuitionError::NotFound,
            // The functions' own check, or a row-level policy refusing the insert.
            ("42501", _) => TuitionError::Forbidden,
            // A table constraint (amount, reason, reference length…): the input was invalid.
            ("23514", _) => TuitionError::Rule("validation_failed".into()),
            // A malformed id, date or enum value in the request body.
            ("22P02" | "22007" | "22008", _) => TuitionError::Rule("validation_failed".into()),
            _ => TuitionError::Db(Error::from(e)),
        }
    }
}

pub type TuitionResult<T> = std::result::Result<T, TuitionError>;
