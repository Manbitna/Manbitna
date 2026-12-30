//! What the tuition pages and the tuition API share (feature 006 T013): the follow-up filter, the
//! amount fields, and the mapping of a ledger refusal to a problem code or a form field.

pub mod receipt;

use std::collections::BTreeMap;

use chrono::NaiveDate;
use db::context::Request;
use db::tuition::{TuitionError, TuitionResult, reads};
use domain::money;
use uuid::Uuid;

use crate::http::ProblemCode;

/// The follow-up filter (US5): every field is optional; an unreadable value is ignored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// `due`, `overdue`, `paid` or `waived`.
    pub status: Option<String>,
    /// `status=all`: every status (the follow-up otherwise opens on `overdue`).
    pub all: bool,
    pub group: Option<Uuid>,
    pub programme: Option<Uuid>,
    /// `by=student`: one row per student and payer.
    pub by_student: bool,
    /// The first day of a month.
    pub month: Option<NaiveDate>,
    /// A name to look for, trimmed.
    pub q: Option<String>,
}

pub const STATUSES: [&str; 4] = ["due", "overdue", "paid", "waived"];

impl Filter {
    /// From query pairs (`?status=overdue&group=…&month=2026-10&q=…`).
    pub fn parse<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Filter {
        let mut f = Filter::default();
        for (k, v) in pairs {
            let v = v.trim();
            match k {
                "status" if STATUSES.contains(&v) => f.status = Some(v.to_string()),
                "status" if v == "all" => f.all = true,
                "programme" => f.programme = v.parse().ok(),
                "by" => f.by_student = v == "student",
                "group" => f.group = v.parse().ok(),
                "month" => f.month = NaiveDate::parse_from_str(&format!("{v}-01"), "%Y-%m-%d").ok(),
                "q" if !v.is_empty() => f.q = Some(v.chars().take(80).collect()),
                _ => {}
            }
        }
        f
    }
}

/// The field messages of a refused tuition form: field name to Fluent key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldErrors(pub BTreeMap<&'static str, &'static str>);

impl FieldErrors {
    pub fn put(&mut self, field: &'static str, key: &'static str) {
        self.0.entry(field).or_insert(key);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A required positive amount typed in a form, in minor units; the message goes on `field`.
pub fn amount(input: &str, minor_units: u8, field: &'static str, errors: &mut FieldErrors) -> Option<i64> {
    let parsed = money::parse(input, minor_units).ok();
    if parsed.is_none() {
        errors.put(field, "problem-amount-invalid");
    }
    parsed
}

/// The problem code of a ledger refusal.
pub fn problem(e: &TuitionError) -> ProblemCode {
    match e {
        TuitionError::NotFound => ProblemCode::NotFound,
        TuitionError::Forbidden => ProblemCode::Forbidden,
        TuitionError::Db(_) => ProblemCode::Internal,
        TuitionError::Rule(code) => match code.as_str() {
            "reason_required" => ProblemCode::ReasonRequired,
            "validation_failed" => ProblemCode::ValidationFailed,
            other => ProblemCode::of_tuition(other).unwrap_or(ProblemCode::ValidationFailed),
        },
    }
}

/// The form field a ledger refusal belongs to, with its message, or `None` when it is a page-level
/// refusal (not found, forbidden, the preview changed, an internal error).
pub fn field_of(e: &TuitionError) -> Option<(&'static str, &'static str)> {
    if !matches!(e, TuitionError::Rule(_)) {
        return None;
    }
    let code = problem(e);
    let field = match code {
        ProblemCode::AmountInvalid | ProblemCode::RefundExceedsCredit | ProblemCode::AboveApprovalLimit
        | ProblemCode::AdjustmentBelowPaid => "amount",
        ProblemCode::AllocationExceedsPayment | ProblemCode::AllocationExceedsOutstanding
        | ProblemCode::AllocationWrongPayer => "allocations",
        ProblemCode::ReasonRequired => "reason",
        ProblemCode::InstalmentsMismatch => "instalments",
        ProblemCode::NoPayer => "payer",
        ProblemCode::ValidationFailed => "form",
        _ => return None,
    };
    Some((field, code.title_key()))
}

/// The follow-up's keyset cursor: `{overdue}_{row}_{payer}`.
pub fn encode_after(a: (i64, Uuid, Uuid)) -> String {
    format!("{}_{}_{}", a.0, a.1, a.2)
}

pub fn parse_after(s: &str) -> Option<(i64, Uuid, Uuid)> {
    let mut parts = s.split('_');
    let after = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    parts.next().is_none().then_some(after)
}

/// What is owed for one student (FR-019).
#[derive(Default)]
pub struct StudentBalance {
    pub outstanding: i64,
    pub overdue: i64,
    /// Those who owe, then the current payers who do not.
    pub payers: Vec<StudentPayer>,
}

pub struct StudentPayer {
    pub id: Uuid,
    pub name: String,
    pub outstanding: i64,
    pub overdue: i64,
}

/// What is owed for `student`, per payer. The caller has checked `ViewTuition`.
pub async fn student_balance(req: &Request<'_>, student: Uuid) -> TuitionResult<StudentBalance> {
    let today = req.actor.school.today;
    let charges = reads::balances(&req.tx, today, reads::BalanceFilter { student: Some(student), ..Default::default() }).await?;
    let mut out = StudentBalance::default();
    for c in charges.iter().filter(|c| c.outstanding > 0) {
        out.outstanding += c.outstanding;
        out.overdue += c.overdue_amount;
        match out.payers.iter_mut().find(|p| p.id == c.payer_guardian_id) {
            Some(p) => {
                p.outstanding += c.outstanding;
                p.overdue += c.overdue_amount;
            }
            None => out.payers.push(StudentPayer { id: c.payer_guardian_id, name: String::new(), outstanding: c.outstanding, overdue: c.overdue_amount }),
        }
    }
    for l in reads::payer_links(&req.tx, student, today).await?.into_iter().filter(|l| l.is_payer) {
        if !out.payers.iter().any(|p| p.id == l.guardian_id) {
            out.payers.push(StudentPayer { id: l.guardian_id, name: String::new(), outstanding: 0, overdue: 0 });
        }
    }
    let names = reads::names(&req.tx, &[], &out.payers.iter().map(|p| p.id).collect::<Vec<_>>()).await?;
    for p in &mut out.payers {
        p.name = names.get(&p.id).cloned().unwrap_or_default();
    }
    Ok(out)
}

/// What a guardian's statement holds, on the web and in the API (FR-012).
pub struct Statement {
    pub guardian: Uuid,
    pub charges: Vec<reads::Balance>,
    pub payments: Vec<reads::Payment>,
}

/// The acting guardian's statement: charges billed to them or of a child they pay, and their own
/// payments. `None` when they pay nothing: no payer link, no charge, no money received.
pub async fn statement(req: &Request<'_>) -> TuitionResult<Option<Statement>> {
    let today = req.actor.school.today;
    let Some(guardian) = reads::own_guardian(&req.tx, req.actor.person_id).await? else { return Ok(None) };
    let pays_for = reads::payer_students(&req.tx, guardian, today).await?;
    let charges: Vec<reads::Balance> = reads::balances(&req.tx, today, reads::BalanceFilter::default())
        .await?
        .into_iter()
        .filter(|c| c.payer_guardian_id == guardian || pays_for.contains(&c.student_id))
        .collect();
    let payments = reads::payments_of(&req.tx, guardian).await?;
    let empty = pays_for.is_empty() && charges.is_empty() && payments.is_empty();
    Ok((!empty).then_some(Statement { guardian, charges, payments }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_keeps_what_it_can_read() {
        let g = Uuid::nil();
        let f = Filter::parse([("status", "overdue"), ("group", &g.to_string()), ("month", "2026-10"), ("q", "  أمين ")]);
        assert_eq!(f.status.as_deref(), Some("overdue"));
        assert_eq!(f.group, Some(g));
        assert_eq!(f.month, NaiveDate::from_ymd_opt(2026, 10, 1));
        assert_eq!(f.q.as_deref(), Some("أمين"));
        assert_eq!(Filter::parse([("status", "late"), ("month", "October"), ("q", " ")]), Filter::default());
    }

    #[test]
    fn every_ledger_code_maps_to_a_006_problem_or_a_shared_one() {
        for code in db::tuition::RULE_CODES {
            let p = problem(&TuitionError::Rule(code.into()));
            assert_eq!(p.as_str(), code, "{code}");
        }
        assert_eq!(problem(&TuitionError::NotFound), ProblemCode::NotFound);
        assert_eq!(field_of(&TuitionError::Rule("allocation_wrong_payer".into())), Some(("allocations", "problem-allocation-wrong-payer")));
        assert_eq!(field_of(&TuitionError::Rule("preview_changed".into())), None);
        assert_eq!(field_of(&TuitionError::Forbidden), None);
    }

    #[test]
    fn an_amount_field_reports_one_message() {
        let mut e = FieldErrors::default();
        assert_eq!(amount("12 000,50", 2, "amount", &mut e), Some(1_200_050));
        assert_eq!(amount("0", 2, "amount", &mut e), None);
        assert_eq!(amount("x", 2, "amount", &mut e), None);
        assert_eq!(e.0.get("amount"), Some(&"problem-amount-invalid"));
    }
}
