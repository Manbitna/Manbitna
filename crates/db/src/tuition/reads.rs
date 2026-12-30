//! Tuition reads (research R1, R5, R7). Each is one statement; row-level security decides the rows.

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::TuitionResult;

/// A charge with its derived amounts and status on a day (`app.tuition_charge_balances`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Balance {
    pub charge_id: Uuid,
    pub student_id: Uuid,
    pub payer_guardian_id: Uuid,
    /// `tuition`, `opening_balance` or `other`.
    pub kind: String,
    pub description: String,
    pub period_month: Option<NaiveDate>,
    pub fee_schedule_id: Option<Uuid>,
    pub amount: i64,
    pub adjusted_amount: i64,
    pub paid_amount: i64,
    pub outstanding: i64,
    pub overdue_amount: i64,
    pub next_due_on: Option<NaiveDate>,
    /// `due`, `overdue`, `paid` or `waived`.
    pub status: String,
}

/// Which charges to read.
#[derive(Clone, Copy, Debug, Default)]
pub struct BalanceFilter {
    pub charge: Option<Uuid>,
    pub payer: Option<Uuid>,
    pub student: Option<Uuid>,
}

const BALANCE_COLUMNS: &str = "b.charge_id, b.student_id, b.payer_guardian_id, b.kind::text, b.description, b.period_month, \
     b.fee_schedule_id, b.amount, b.adjusted_amount, b.paid_amount, b.outstanding, b.overdue_amount, b.next_due_on, b.status";

fn balance_of(r: &tokio_postgres::Row) -> Balance {
    Balance {
        charge_id: r.get(0),
        student_id: r.get(1),
        payer_guardian_id: r.get(2),
        kind: r.get(3),
        description: r.get(4),
        period_month: r.get(5),
        fee_schedule_id: r.get(6),
        amount: r.get(7),
        adjusted_amount: r.get(8),
        paid_amount: r.get(9),
        outstanding: r.get(10),
        overdue_amount: r.get(11),
        next_due_on: r.get(12),
        status: r.get(13),
    }
}

/// The charges the caller may read on `on`, narrowed by `filter`, oldest period first.
pub async fn balances(tx: &impl GenericClient, on: NaiveDate, filter: BalanceFilter) -> TuitionResult<Vec<Balance>> {
    let sql = format!(
        "SELECT {BALANCE_COLUMNS} FROM app.tuition_charge_balances($1) b \
          WHERE ($2::uuid IS NULL OR b.charge_id = $2) AND ($3::uuid IS NULL OR b.payer_guardian_id = $3) \
            AND ($4::uuid IS NULL OR b.student_id = $4) \
          ORDER BY b.period_month NULLS FIRST, b.next_due_on, b.charge_id"
    );
    let rows = tx
        .query_typed(
            &sql,
            &[(&on, Type::DATE), (&filter.charge, Type::UUID), (&filter.payer, Type::UUID), (&filter.student, Type::UUID)],
        )
        .await?;
    Ok(rows.iter().map(balance_of).collect())
}

/// One payer's totals on a day (`app.tuition_payer_accounts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub charged: i64,
    pub paid: i64,
    pub outstanding: i64,
    pub overdue: i64,
    /// Unapplied credit: received, net of reversals and refunds, minus what is allocated.
    pub credit: i64,
}

/// The payer's totals, or `None` when the caller sees nothing of this payer.
pub async fn account(tx: &impl GenericClient, on: NaiveDate, payer: Uuid) -> TuitionResult<Option<Account>> {
    let row = tx
        .query_typed(
            "SELECT a.charged, a.paid, a.outstanding, a.overdue, a.credit \
               FROM app.tuition_payer_accounts($1) a WHERE a.payer_guardian_id = $2",
            &[(&on, Type::DATE), (&payer, Type::UUID)],
        )
        .await?;
    Ok(row.first().map(|r| Account { charged: r.get(0), paid: r.get(1), outstanding: r.get(2), overdue: r.get(3), credit: r.get(4) }))
}

/// A payment row as finance and the payer see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payment {
    pub id: Uuid,
    pub payer_guardian_id: Uuid,
    /// `payment`, `reversal` or `refund`.
    pub kind: String,
    pub received_on: NaiveDate,
    /// `cash` or `transfer`.
    pub method: String,
    pub reference: Option<String>,
    pub amount: i64,
    pub reverses_id: Option<Uuid>,
    pub reversed_by_id: Option<Uuid>,
    pub replaces_id: Option<Uuid>,
    pub reason: Option<String>,
    /// What this payment allocates today (net of compensating rows). Zero for reversals and refunds.
    pub allocated: i64,
    /// The receipt issued with it and its number; `None` for a reversal or a refund, or when the caller may not read it.
    pub receipt: Option<(Uuid, i64)>,
}

/// The amount as money in: a refund and the reversal of a payment are negative, the reversal of a refund
/// is not (the rule of `app.tuition_payer_accounts`). `list` holds the payments it may reverse.
pub fn signed(p: &Payment, list: &[Payment]) -> i64 {
    let reverses_refund = || list.iter().any(|o| Some(o.id) == p.reverses_id && o.kind == "refund");
    match p.kind.as_str() {
        "payment" => p.amount,
        "reversal" if reverses_refund() => p.amount,
        _ => -p.amount,
    }
}

/// The payments of a payer, newest first.
pub async fn payments_of(tx: &impl GenericClient, payer: Uuid) -> TuitionResult<Vec<Payment>> {
    let rows = tx
        .query_typed(
            "SELECT p.id, p.payer_guardian_id, p.kind::text, p.received_on, p.method::text, p.reference, p.amount, \
                    p.reverses_id, (SELECT r.id FROM payments r WHERE r.reverses_id = p.id), p.replaces_id, p.reason, \
                    coalesce((SELECT sum(a.amount) FROM payment_allocations a WHERE a.payment_id = p.id), 0)::bigint, \
                    rc.id, rc.number \
               FROM payments p \
               LEFT JOIN LATERAL (SELECT id, number FROM receipts WHERE payment_id = p.id ORDER BY number LIMIT 1) rc ON true \
              WHERE p.payer_guardian_id = $1 \
              ORDER BY p.received_on DESC, p.created_at DESC",
            &[(&payer, Type::UUID)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Payment {
            id: r.get(0),
            payer_guardian_id: r.get(1),
            kind: r.get(2),
            received_on: r.get(3),
            method: r.get(4),
            reference: r.get(5),
            amount: r.get(6),
            reverses_id: r.get(7),
            reversed_by_id: r.get(8),
            replaces_id: r.get(9),
            reason: r.get(10),
            allocated: r.get(11),
            receipt: r.get::<_, Option<Uuid>>(12).zip(r.get::<_, Option<i64>>(13)),
        })
        .collect())
}

/// One row of a generation preview (research R7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewRow {
    pub student_id: Uuid,
    pub student_name: String,
    pub payer_guardian_id: Option<Uuid>,
    pub payer_name: Option<String>,
    pub amount: i64,
    pub due_on: NaiveDate,
    /// `new`, `already_charged` or `no_payer`.
    pub state: String,
}

/// The preview of a schedule's month and its hash (empty for an empty preview), which the post sends back.
pub async fn preview(tx: &impl GenericClient, schedule: Uuid, month: NaiveDate) -> TuitionResult<(Vec<PreviewRow>, String)> {
    let rows = tx
        .query_typed(
            "SELECT student_id, student_name, payer_guardian_id, payer_name, amount, due_on, state, hash \
               FROM app.tuition_preview_charges($1, $2)",
            &[(&schedule, Type::UUID), (&month, Type::DATE)],
        )
        .await?;
    let hash = rows.first().map(|r| r.get::<_, String>(7)).unwrap_or_default();
    let list = rows
        .iter()
        .map(|r| PreviewRow {
            student_id: r.get(0),
            student_name: r.get(1),
            payer_guardian_id: r.get(2),
            payer_name: r.get(3),
            amount: r.get(4),
            due_on: r.get(5),
            state: r.get(6),
        })
        .collect();
    Ok((list, hash))
}

/// A fee schedule (data-model.md fee_schedules).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub id: Uuid,
    pub name: String,
    pub amount: i64,
    pub due_day: i16,
    pub programme_id: Option<Uuid>,
    pub group_id: Option<Uuid>,
}

/// The schedules that are not archived, by name.
pub async fn schedules(tx: &impl GenericClient) -> TuitionResult<Vec<Schedule>> {
    let rows = tx
        .query_typed(
            "SELECT id, name, amount, due_day, programme_id, group_id FROM fee_schedules \
              WHERE archived_at IS NULL ORDER BY name, id",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Schedule { id: r.get(0), name: r.get(1), amount: r.get(2), due_day: r.get(3), programme_id: r.get(4), group_id: r.get(5) })
        .collect())
}

/// The school's approval limit (FR-004), in minor units. Zero when the row is not readable.
pub async fn approval_limit(tx: &impl GenericClient) -> TuitionResult<i64> {
    let row = tx
        .query_typed(
            "SELECT approval_limit FROM tuition_settings WHERE school_id = (SELECT app.current_school_id())",
            &[],
        )
        .await?;
    Ok(row.first().map(|r| r.get(0)).unwrap_or(0))
}

/// A person's display name in SQL: the Arabic name, else the Latin one.
const NAME: &str = "coalesce(p.name_ar, p.name_latin, '')";

/// A student with a current link to a guardian on a day, as the new-charge form offers them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PayerLink {
    pub guardian_id: Uuid,
    pub name: String,
    pub is_payer: bool,
}

/// The guardians linked to `student` on `on`, payers first (US1: the payer of a new charge).
pub async fn payer_links(tx: &impl GenericClient, student: Uuid, on: NaiveDate) -> TuitionResult<Vec<PayerLink>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT DISTINCT ON (g.id) g.id, {NAME}, l.is_payer, l.priority \
                   FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                   JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                  WHERE l.student_id = $1 AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
                  ORDER BY g.id, l.is_payer DESC, l.priority"
            ),
            &[(&student, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    let mut list: Vec<(bool, i32, PayerLink)> = rows
        .iter()
        .map(|r| (r.get(2), r.get::<_, i16>(3).into(), PayerLink { guardian_id: r.get(0), name: r.get(1), is_payer: r.get(2) }))
        .collect();
    list.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.name.cmp(&b.2.name)));
    Ok(list.into_iter().map(|(_, _, l)| l).collect())
}

/// The display names of students and guardians, by id (whatever the caller may read).
pub async fn names(tx: &impl GenericClient, students: &[Uuid], guardians: &[Uuid]) -> TuitionResult<std::collections::HashMap<Uuid, String>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT s.id, {NAME} FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.id = ANY($1) \
                 UNION ALL \
                 SELECT g.id, {NAME} FROM guardians g JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id WHERE g.id = ANY($2)"
            ),
            &[(&students, Type::UUID_ARRAY), (&guardians, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// An instalment of a charge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalmentRow {
    pub seq: i16,
    pub amount: i64,
    pub due_on: NaiveDate,
}

/// An adjustment with who approved it and why (FR-004).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdjustmentRow {
    pub kind: String,
    /// Signed as stored: negative reduces the charge.
    pub amount: i64,
    pub reason: String,
    pub approver_role: String,
    pub approver_name: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// An allocation to a charge (negative for one undone by a reversal).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationRow {
    pub payment_id: Uuid,
    pub received_on: Option<NaiveDate>,
    pub amount: i64,
}

/// What the charge page shows beside the balance.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChargeDetail {
    pub source_reference: Option<String>,
    pub instalments: Vec<InstalmentRow>,
    pub adjustments: Vec<AdjustmentRow>,
    pub allocations: Vec<AllocationRow>,
}

pub async fn charge_detail(tx: &impl GenericClient, charge: Uuid) -> TuitionResult<ChargeDetail> {
    let id = [(&charge as &(dyn tokio_postgres::types::ToSql + Sync), Type::UUID)];
    let source = tx.query_typed("SELECT source_reference FROM charges WHERE id = $1", &id).await?;
    let instalments = tx
        .query_typed("SELECT seq, amount, due_on FROM charge_instalments WHERE charge_id = $1 ORDER BY seq", &id)
        .await?;
    let adjustments = tx
        .query_typed(
            &format!(
                "SELECT a.kind::text, a.amount, a.reason, a.approver_role::text, coalesce({NAME}, ''), a.created_at \
                   FROM charge_adjustments a LEFT JOIN memberships m ON m.id = a.approved_by \
                   LEFT JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id \
                  WHERE a.charge_id = $1 ORDER BY a.created_at, a.id"
            ),
            &id,
        )
        .await?;
    // A guardian who may see charges reads allocations but not payments: the date is then unknown.
    let allocations = tx
        .query_typed(
            "SELECT a.payment_id, p.received_on, a.amount FROM payment_allocations a \
               LEFT JOIN payments p ON p.id = a.payment_id WHERE a.charge_id = $1 ORDER BY a.created_at, a.id",
            &id,
        )
        .await?;
    Ok(ChargeDetail {
        source_reference: source.first().and_then(|r| r.get(0)),
        instalments: instalments.iter().map(|r| InstalmentRow { seq: r.get(0), amount: r.get(1), due_on: r.get(2) }).collect(),
        adjustments: adjustments
            .iter()
            .map(|r| AdjustmentRow {
                kind: r.get(0),
                amount: r.get(1),
                reason: r.get(2),
                approver_role: r.get(3),
                approver_name: r.get(4),
                created_at: r.get(5),
            })
            .collect(),
        allocations: allocations.iter().map(|r| AllocationRow { payment_id: r.get(0), received_on: r.get(1), amount: r.get(2) }).collect(),
    })
}

/// A programme or a group a fee schedule can target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: Uuid,
    pub name: String,
    pub is_group: bool,
}

/// The enabled programmes and the groups that are not archived, by name.
pub async fn schedule_targets(tx: &impl GenericClient) -> TuitionResult<Vec<Target>> {
    let rows = tx
        .query_typed(
            "SELECT id, name, false FROM programmes WHERE enabled \
             UNION ALL SELECT id, label, true FROM groups WHERE archived_at IS NULL ORDER BY 3, 2, 1",
            &[],
        )
        .await?;
    Ok(rows.iter().map(|r| Target { id: r.get(0), name: r.get(1), is_group: r.get(2) }).collect())
}

/// The students for whom `guardian` holds an `is_payer` link current on `on`: the children whose
/// charges they may pay, whoever is billed (founder decision 2026-12-10).
pub async fn payer_students(tx: &impl GenericClient, guardian: Uuid, on: NaiveDate) -> TuitionResult<Vec<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT DISTINCT student_id FROM guardian_links \
              WHERE guardian_id = $1 AND is_payer AND starts_on <= $2 AND (ends_on IS NULL OR $2 < ends_on)",
            &[(&guardian, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

/// The open charges a payer may pay on `on`: billed to them, or of a child they are a current payer
/// of. Oldest due first, as the payment form fills them.
pub async fn payable(tx: &impl GenericClient, on: NaiveDate, payer: Uuid) -> TuitionResult<Vec<Balance>> {
    let sql = format!(
        "SELECT {BALANCE_COLUMNS} FROM app.tuition_charge_balances($1) b \
          WHERE b.outstanding > 0 AND (b.payer_guardian_id = $2 OR b.student_id IN ( \
                SELECT l.student_id FROM guardian_links l WHERE l.guardian_id = $2 AND l.is_payer \
                   AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on))) \
          ORDER BY b.next_due_on NULLS LAST, b.period_month NULLS FIRST, b.charge_id"
    );
    let rows = tx.query_typed(&sql, &[(&on, Type::DATE), (&payer, Type::UUID)]).await?;
    Ok(rows.iter().map(balance_of).collect())
}

/// One payment, refund or reversal by id.
pub async fn payment(tx: &impl GenericClient, id: Uuid) -> TuitionResult<Option<Payment>> {
    let rows = tx.query_typed("SELECT payer_guardian_id FROM payments WHERE id = $1", &[(&id, Type::UUID)]).await?;
    let Some(payer) = rows.first().map(|r| r.get::<_, Uuid>(0)) else { return Ok(None) };
    Ok(payments_of(tx, payer).await?.into_iter().find(|p| p.id == id))
}

/// Whether the guardian belongs to this school (as the caller sees it).
pub async fn guardian_exists(tx: &impl GenericClient, guardian: Uuid) -> TuitionResult<bool> {
    Ok(!tx.query_typed("SELECT 1 FROM guardians WHERE id = $1", &[(&guardian, Type::UUID)]).await?.is_empty())
}

/// Money received minus refunded, each net of its reversals: the sign of one payment row `p`
/// (the same rule as `app.tuition_payer_accounts`).
const SIGNED: &str = "CASE p.kind WHEN 'payment' THEN p.amount WHEN 'refund' THEN -p.amount \
     ELSE CASE (SELECT o.kind FROM payments o WHERE o.id = p.reverses_id) WHEN 'payment' THEN -p.amount ELSE p.amount END END";

/// The school's figures on `on` (US5): the follow-up page and the homes show the same ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub outstanding: i64,
    pub overdue: i64,
    /// Charges with an overdue amount, and the payers they belong to.
    pub overdue_charges: i64,
    pub overdue_payers: i64,
    /// Net money received from the first of the month to `on`.
    pub collected_month: i64,
}

pub async fn summary(tx: &impl GenericClient, on: NaiveDate) -> TuitionResult<Summary> {
    let sql = format!(
        "SELECT coalesce(sum(b.outstanding), 0)::bigint, coalesce(sum(b.overdue_amount), 0)::bigint, \
                count(*) FILTER (WHERE b.overdue_amount > 0), count(DISTINCT b.payer_guardian_id) FILTER (WHERE b.overdue_amount > 0), \
                (SELECT coalesce(sum({SIGNED}), 0)::bigint FROM payments p \
                  WHERE p.received_on >= date_trunc('month', $1::date)::date AND p.received_on <= $1) \
           FROM app.tuition_charge_balances($1) b"
    );
    let rows = tx.query_typed(&sql, &[(&on, Type::DATE)]).await?;
    let r = &rows[0];
    Ok(Summary { outstanding: r.get(0), overdue: r.get(1), overdue_charges: r.get(2), overdue_payers: r.get(3), collected_month: r.get(4) })
}

/// Which rows the follow-up shows (US5). `name` is already normalised with `crates/arabic`.
#[derive(Clone, Debug, Default)]
pub struct FollowUpFilter {
    /// `due`, `overdue`, `paid` or `waived`; `None` shows every status.
    pub status: Option<String>,
    pub month: Option<NaiveDate>,
    pub group: Option<Uuid>,
    pub programme: Option<Uuid>,
    pub name: Option<String>,
    pub by_student: bool,
    pub payer: Option<Uuid>,
    /// The last row of the previous page: its overdue amount, row id and payer.
    pub after: Option<(i64, Uuid, Uuid)>,
}

/// One row: a charge, or (by student) a student's charges billed to one payer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowRow {
    /// The charge id, or the student id when grouped by student.
    pub key: Uuid,
    pub student_id: Uuid,
    pub student: String,
    pub payer_guardian_id: Uuid,
    pub payer: String,
    pub group: String,
    pub group_id: Option<Uuid>,
    pub period_month: Option<NaiveDate>,
    pub next_due_on: Option<NaiveDate>,
    pub adjusted_amount: i64,
    pub paid_amount: i64,
    pub outstanding: i64,
    pub overdue_amount: i64,
    pub status: String,
    pub charges: i64,
    /// The charge's description (the first one's when grouped by student).
    pub description: String,
    /// Latest non-reversed receipt allocated to this charge (when not grouped by student).
    pub receipt_id: Option<Uuid>,
    /// By family: the months behind the amounts.
    pub months: Vec<NaiveDate>,
    /// By family: the overdue months, and the descriptions of overdue charges without a month.
    pub late_months: Vec<NaiveDate>,
    pub late_other: Vec<String>,
}

/// A page of the follow-up with the totals of everything the filter matches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FollowPage {
    pub rows: Vec<FollowRow>,
    pub total: i64,
    pub outstanding: i64,
    pub overdue: i64,
    /// Pass back as [`FollowUpFilter::after`] for the next page.
    pub next: Option<(i64, Uuid, Uuid)>,
}

pub const FOLLOW_UP_PAGE: usize = 50;

/// The follow-up list (FR-014), most overdue first, [`FOLLOW_UP_PAGE`] rows a page.
pub async fn follow_up(tx: &impl GenericClient, on: NaiveDate, f: &FollowUpFilter) -> TuitionResult<FollowPage> {
    let pattern = f.name.as_ref().map(|n| format!("%{}%", n.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")));
    // The group shown is the one the student was in on the due date, preferring the schedule's group.
    // One group per charge (LIMIT 1), so a student in two programmes does not double the totals.
    let sql = "\
        WITH f AS ( \
            SELECT b.* FROM app.tuition_charge_balances($1) b \
              JOIN students s ON s.id = b.student_id JOIN persons sp ON sp.id = s.person_id \
              JOIN guardians g ON g.id = b.payer_guardian_id JOIN persons pp ON pp.id = g.person_id \
             WHERE ($2::text IS NULL OR b.status = $2) AND ($3::date IS NULL OR b.period_month = $3) \
               AND ($4::uuid IS NULL OR EXISTS (SELECT FROM group_enrolments e WHERE e.student_id = b.student_id AND e.group_id = $4 \
                        AND e.starts_on <= coalesce(b.next_due_on, b.period_month, $1) \
                        AND (e.ends_on IS NULL OR coalesce(b.next_due_on, b.period_month, $1) < e.ends_on))) \
               AND ($5::uuid IS NULL OR EXISTS (SELECT FROM group_enrolments e JOIN groups gr ON gr.id = e.group_id \
                        WHERE e.student_id = b.student_id AND gr.programme_id = $5 \
                        AND e.starts_on <= coalesce(b.next_due_on, b.period_month, $1) \
                        AND (e.ends_on IS NULL OR coalesce(b.next_due_on, b.period_month, $1) < e.ends_on))) \
               AND ($6::text IS NULL OR sp.name_search LIKE $6 OR pp.name_search LIKE $6) \
               AND ($12::uuid IS NULL OR b.payer_guardian_id = $12) \
        ), r AS ( \
            SELECT CASE WHEN $7 THEN f.student_id ELSE f.charge_id END AS key, f.student_id, f.payer_guardian_id AS payer, \
                   min(f.period_month) AS period_month, min(f.next_due_on) AS next_due, \
                   sum(f.adjusted_amount)::bigint AS adjusted, sum(f.paid_amount)::bigint AS paid, \
                   sum(f.outstanding)::bigint AS outstanding, sum(f.overdue_amount)::bigint AS overdue, \
                   CASE WHEN bool_or(f.status = 'overdue') THEN 'overdue' WHEN bool_or(f.status = 'due') THEN 'due' \
                        WHEN bool_or(f.status = 'paid') THEN 'paid' ELSE 'waived' END AS status, \
                   count(*) AS charges, (array_agg(f.fee_schedule_id))[1] AS schedule, min(f.description) AS description \
              FROM f GROUP BY 1, 2, 3 \
        ), t AS ( \
            SELECT r.*, count(*) OVER () AS total, (sum(r.outstanding) OVER ())::bigint AS all_outstanding, \
                   (sum(r.overdue) OVER ())::bigint AS all_overdue FROM r \
        ), page AS ( \
            SELECT * FROM t WHERE $8::bigint IS NULL OR t.overdue < $8 OR (t.overdue = $8 AND (t.key, t.payer) > ($9, $10)) \
             ORDER BY t.overdue DESC, t.key, t.payer LIMIT $11 \
        ) \
        SELECT p.key, p.student_id, coalesce(sp.name_ar, sp.name_latin, ''), p.payer, coalesce(pp.name_ar, pp.name_latin, ''), \
               coalesce(grp.label, ''), p.period_month, p.next_due, p.adjusted, p.paid, p.outstanding, p.overdue, p.status, \
               p.charges, p.total, p.all_outstanding, p.all_overdue, p.description, rc.id, grp.id \
          FROM page p \
          JOIN students s ON s.id = p.student_id JOIN persons sp ON sp.id = s.person_id \
          JOIN guardians g ON g.id = p.payer JOIN persons pp ON pp.id = g.person_id \
          LEFT JOIN LATERAL ( \
               SELECT gr.id, gr.label FROM group_enrolments e JOIN groups gr ON gr.id = e.group_id \
                 LEFT JOIN fee_schedules fs ON fs.id = p.schedule \
                WHERE e.student_id = p.student_id AND e.starts_on <= coalesce(p.next_due, p.period_month, $1) \
                  AND (e.ends_on IS NULL OR coalesce(p.next_due, p.period_month, $1) < e.ends_on) \
                ORDER BY (gr.id = fs.group_id) DESC NULLS LAST, gr.label, gr.id LIMIT 1) grp ON true \
          LEFT JOIN LATERAL ( \
               SELECT r.id FROM payment_allocations pa \
                 JOIN receipt_lines rl ON rl.allocation_id = pa.id \
                 JOIN receipts r ON r.id = rl.receipt_id \
                 JOIN payments py ON py.id = pa.payment_id \
                WHERE NOT $7 AND pa.charge_id = p.key AND pa.amount > 0 \
                  AND NOT EXISTS (SELECT FROM payments rev WHERE rev.reverses_id = py.id) \
                ORDER BY py.received_on DESC, py.created_at DESC, r.number DESC LIMIT 1) rc ON true \
         ORDER BY p.overdue DESC, p.key, p.payer";
    let (after_overdue, after_key, after_payer) = match f.after {
        Some((o, k, p)) => (Some(o), Some(k), Some(p)),
        None => (None, None, None),
    };
    // One row more than a page, to know whether there is a next one.
    let size = FOLLOW_UP_PAGE;
    let limit = size as i64 + 1;
    let rows = tx
        .query_typed(
            sql,
            &[
                (&on, Type::DATE),
                (&f.status, Type::TEXT),
                (&f.month, Type::DATE),
                (&f.group, Type::UUID),
                (&f.programme, Type::UUID),
                (&pattern, Type::TEXT),
                (&f.by_student, Type::BOOL),
                (&after_overdue, Type::INT8),
                (&after_key, Type::UUID),
                (&after_payer, Type::UUID),
                (&limit, Type::INT8),
                (&f.payer, Type::UUID),
            ],
        )
        .await?;
    let mut page = FollowPage::default();
    if let Some(r) = rows.first() {
        (page.total, page.outstanding, page.overdue) = (r.get(14), r.get(15), r.get(16));
    }
    page.rows = rows
        .iter()
        .take(size)
        .map(|r| FollowRow {
            key: r.get(0),
            student_id: r.get(1),
            student: r.get(2),
            payer_guardian_id: r.get(3),
            payer: r.get(4),
            group: r.get(5),
            period_month: r.get(6),
            next_due_on: r.get(7),
            adjusted_amount: r.get(8),
            paid_amount: r.get(9),
            outstanding: r.get(10),
            overdue_amount: r.get(11),
            status: r.get(12),
            charges: r.get(13),
            description: r.get(17),
            receipt_id: r.get(18),
            group_id: r.get(19),
            months: Vec::new(),
            late_months: Vec::new(),
            late_other: Vec::new(),
        })
        .collect();
    if rows.len() > size {
        page.next = page.rows.last().map(|r| (r.overdue_amount, r.key, r.payer_guardian_id));
    }
    Ok(page)
}

/// What the follow-up data view asks for (046): its view, search, filters, order, selection and page.
#[derive(Clone, Debug, Default)]
pub struct FollowView {
    pub by_student: bool,
    /// One row per payer ([`families`]).
    pub by_family: bool,
    pub programme: Option<Uuid>,
    /// `overdue`, `month`, `paid` or `all`.
    pub view: String,
    /// Already normalised with `crates/arabic`; empty for none.
    pub search: String,
    pub month: Option<NaiveDate>,
    /// The group shown on the row.
    pub group: Option<Uuid>,
    /// `student` or `amount`; anything else is the most overdue first.
    pub sort: String,
    pub desc: bool,
    pub ids: Option<Vec<Uuid>>,
    pub offset: i64,
    pub limit: i64,
}

/// One page of the view, with what was counted and summed over every charge, not the page.
#[derive(Clone, Debug, Default)]
pub struct FollowViewPage {
    pub rows: Vec<FollowRow>,
    /// Rows of `all`, `overdue`, `month` and `paid` under the search and the filters.
    pub all: i64,
    pub overdue_count: i64,
    pub month_count: i64,
    pub paid_count: i64,
    /// Sums over the view (and the selection): integer minor units.
    pub outstanding: i64,
    pub overdue: i64,
    pub paid: i64,
    /// The months and groups the caller's rows hold, whatever the filters.
    pub months: Vec<NaiveDate>,
    pub groups: Vec<(Uuid, String)>,
}

/// Rows with their names, shown group, and whether the search and filters keep them.
/// `$1` day, `$2` by pupil, `$3` programme, `$4` search, `$5` month, `$6` group, `$7` view, `$8` ids.
const FOLLOW_VIEW: &str = "\
    WITH f AS ( \
        SELECT b.* FROM app.tuition_charge_balances($1) b \
         WHERE $3::uuid IS NULL OR EXISTS (SELECT FROM group_enrolments e JOIN groups gr ON gr.id = e.group_id \
                    WHERE e.student_id = b.student_id AND gr.programme_id = $3 \
                    AND e.starts_on <= coalesce(b.next_due_on, b.period_month, $1) \
                    AND (e.ends_on IS NULL OR coalesce(b.next_due_on, b.period_month, $1) < e.ends_on)) \
    ), r AS ( \
        SELECT CASE WHEN $2 THEN f.student_id ELSE f.charge_id END AS key, f.student_id, f.payer_guardian_id AS payer, \
               min(f.period_month) AS period_month, min(f.next_due_on) AS next_due, \
               sum(f.adjusted_amount)::bigint AS adjusted, sum(f.paid_amount)::bigint AS paid, \
               sum(f.outstanding)::bigint AS outstanding, sum(f.overdue_amount)::bigint AS overdue, \
               CASE WHEN bool_or(f.status = 'overdue') THEN 'overdue' WHEN bool_or(f.status = 'due') THEN 'due' \
                    WHEN bool_or(f.status = 'paid') THEN 'paid' ELSE 'waived' END AS status, \
               count(*) AS charges, (array_agg(f.fee_schedule_id))[1] AS schedule, min(f.description) AS description \
          FROM f GROUP BY 1, 2, 3 \
    ), n AS ( \
        SELECT r.*, coalesce(sp.name_ar, sp.name_latin, '') AS student_name, coalesce(pp.name_ar, pp.name_latin, '') AS payer_name, \
               sp.name_search AS student_search, pp.name_search AS payer_search, grp.id AS group_id, coalesce(grp.label, '') AS group_label \
          FROM r \
          JOIN students s ON s.id = r.student_id JOIN persons sp ON sp.id = s.person_id \
          JOIN guardians g ON g.id = r.payer JOIN persons pp ON pp.id = g.person_id \
          LEFT JOIN LATERAL ( \
               SELECT gr.id, gr.label FROM group_enrolments e JOIN groups gr ON gr.id = e.group_id \
                 LEFT JOIN fee_schedules fs ON fs.id = r.schedule \
                WHERE e.student_id = r.student_id AND e.starts_on <= coalesce(r.next_due, r.period_month, $1) \
                  AND (e.ends_on IS NULL OR coalesce(r.next_due, r.period_month, $1) < e.ends_on) \
                ORDER BY (gr.id = fs.group_id) DESC NULLS LAST, gr.label, gr.id LIMIT 1) grp ON true \
    ), x AS ( \
        SELECT n.*, \
               coalesce(($4 = '' OR strpos(n.student_search, $4) > 0 OR strpos(n.payer_search, $4) > 0) \
                        AND ($5::date IS NULL OR n.period_month = $5) AND ($6::uuid IS NULL OR n.group_id = $6), false) AS kept, \
               coalesce(n.outstanding > 0 AND date_trunc('month', n.next_due) = date_trunc('month', $1::date), false) AS in_month \
          FROM n \
    ), v AS ( \
        SELECT x.*, x.kept AND CASE $7 WHEN 'overdue' THEN x.status = 'overdue' WHEN 'paid' THEN x.status = 'paid' \
                                    WHEN 'month' THEN x.in_month ELSE true END \
                      AND ($8::uuid[] IS NULL OR x.key = ANY($8)) AS shown \
          FROM x \
    ) ";

/// The follow-up as a data view (046 T019): counts, sums and one page, all in SQL.
pub async fn follow_view(tx: &impl GenericClient, on: NaiveDate, q: &FollowView) -> TuitionResult<FollowViewPage> {
    if q.by_family {
        return families(tx, on, q).await;
    }
    let params: [(&(dyn tokio_postgres::types::ToSql + Sync), Type); 8] = [
        (&on, Type::DATE),
        (&q.by_student, Type::BOOL),
        (&q.programme, Type::UUID),
        (&q.search, Type::TEXT),
        (&q.month, Type::DATE),
        (&q.group, Type::UUID),
        (&q.view, Type::TEXT),
        (&q.ids, Type::UUID_ARRAY),
    ];
    let totals = format!(
        "{FOLLOW_VIEW} SELECT count(*) FILTER (WHERE kept), count(*) FILTER (WHERE kept AND status = 'overdue'), \
                count(*) FILTER (WHERE kept AND in_month), count(*) FILTER (WHERE kept AND status = 'paid'), \
                coalesce(sum(outstanding) FILTER (WHERE shown), 0)::bigint, coalesce(sum(overdue) FILTER (WHERE shown), 0)::bigint, \
                coalesce(sum(paid) FILTER (WHERE shown), 0)::bigint, \
                coalesce(array_agg(DISTINCT period_month) FILTER (WHERE period_month IS NOT NULL), '{{}}'), \
                coalesce(jsonb_agg(DISTINCT jsonb_build_array(group_id, group_label)) FILTER (WHERE group_id IS NOT NULL), '[]') \
           FROM v"
    );
    let r = tx.query_typed(&totals, &params).await?;
    let r = &r[0];
    let groups: serde_json::Value = r.get(8);
    let mut page = FollowViewPage {
        all: r.get(0),
        overdue_count: r.get(1),
        month_count: r.get(2),
        paid_count: r.get(3),
        outstanding: r.get(4),
        overdue: r.get(5),
        paid: r.get(6),
        months: r.get(7),
        groups: group_choices(&groups),
        rows: Vec::new(),
    };
    let order = match (q.sort.as_str(), q.desc) {
        ("student", false) => "student_search, key, payer",
        ("student", true) => "student_search DESC, key DESC, payer DESC",
        ("amount", false) => "outstanding, key, payer",
        ("amount", true) => "outstanding DESC, key DESC, payer DESC",
        _ => "overdue DESC, key, payer",
    };
    let rows = format!(
        "{FOLLOW_VIEW}, p AS (SELECT * FROM v WHERE shown ORDER BY {order} LIMIT $9 OFFSET $10) \
         SELECT p.key, p.student_id, p.student_name, p.payer, p.payer_name, p.group_label, p.period_month, p.next_due, p.adjusted, \
                p.paid, p.outstanding, p.overdue, p.status, p.charges, p.description, rc.id, p.group_id \
           FROM p \
           LEFT JOIN LATERAL ( \
                SELECT r.id FROM payment_allocations pa \
                  JOIN receipt_lines rl ON rl.allocation_id = pa.id \
                  JOIN receipts r ON r.id = rl.receipt_id \
                  JOIN payments py ON py.id = pa.payment_id \
                 WHERE NOT $2 AND pa.charge_id = p.key AND pa.amount > 0 \
                   AND NOT EXISTS (SELECT FROM payments rev WHERE rev.reverses_id = py.id) \
                 ORDER BY py.received_on DESC, py.created_at DESC, r.number DESC LIMIT 1) rc ON true \
          ORDER BY {order}"
    );
    let mut with_page = params.to_vec();
    with_page.push((&q.limit, Type::INT8));
    with_page.push((&q.offset, Type::INT8));
    page.rows = tx
        .query_typed(&rows, &with_page)
        .await?
        .iter()
        .map(|r| FollowRow {
            key: r.get(0),
            student_id: r.get(1),
            student: r.get(2),
            payer_guardian_id: r.get(3),
            payer: r.get(4),
            group: r.get(5),
            period_month: r.get(6),
            next_due_on: r.get(7),
            adjusted_amount: r.get(8),
            paid_amount: r.get(9),
            outstanding: r.get(10),
            overdue_amount: r.get(11),
            status: r.get(12),
            charges: r.get(13),
            description: r.get(14),
            receipt_id: r.get(15),
            group_id: r.get(16),
            months: Vec::new(),
            late_months: Vec::new(),
            late_other: Vec::new(),
        })
        .collect();
    Ok(page)
}

/// The follow-up by payer (FR-014): the charges of each view summed per family. The search keeps a whole
/// family when it finds the payer or one child; the month and class filters keep their charges.
async fn families(tx: &impl GenericClient, on: NaiveDate, q: &FollowView) -> TuitionResult<FollowViewPage> {
    let order = match (q.sort.as_str(), q.desc) {
        ("student", false) => "students, key",
        ("student", true) => "students DESC, key DESC",
        ("amount", false) => "outstanding, key",
        ("amount", true) => "outstanding DESC, key DESC",
        _ => "overdue DESC, key",
    };
    // `$4` and `$8` of FOLLOW_VIEW stay open: here the search and the selection are about payers.
    let sql = format!(
        "{FOLLOW_VIEW}, m AS ( \
            SELECT payer FROM v GROUP BY payer \
            HAVING $9 = '' OR bool_or(strpos(payer_search, $9) > 0 OR strpos(student_search, $9) > 0) \
         ), w AS (SELECT v.*, v.shown AND ($10::uuid[] IS NULL OR v.payer = ANY($10)) AS picked FROM v JOIN m USING (payer)), \
         fam AS ( \
            SELECT payer AS key, min(payer_name) AS payer_name, (array_agg(student_id ORDER BY student_name, student_id))[1] AS student_id, \
                   string_agg(DISTINCT student_name, '، ') AS students, min(next_due) AS next_due, sum(adjusted)::bigint AS adjusted, \
                   sum(paid)::bigint AS paid, sum(outstanding)::bigint AS outstanding, sum(overdue)::bigint AS overdue, \
                   CASE WHEN bool_or(status = 'overdue') THEN 'overdue' WHEN bool_or(status = 'due') THEN 'due' \
                        WHEN bool_or(status = 'paid') THEN 'paid' ELSE 'waived' END AS status, count(*) AS charges, \
                   coalesce(array_agg(DISTINCT period_month) FILTER (WHERE period_month IS NOT NULL AND (outstanding > 0 OR $7 = 'paid')), '{{}}') AS months, \
                   coalesce(array_agg(DISTINCT period_month) FILTER (WHERE period_month IS NOT NULL AND overdue > 0), '{{}}') AS late_months, \
                   coalesce(array_agg(DISTINCT description) FILTER (WHERE period_month IS NULL AND overdue > 0), '{{}}') AS late_other \
              FROM w WHERE picked GROUP BY payer \
         ), t AS ( \
            SELECT count(DISTINCT payer) FILTER (WHERE kept) AS n_all, count(DISTINCT payer) FILTER (WHERE kept AND status = 'overdue') AS n_overdue, \
                   count(DISTINCT payer) FILTER (WHERE kept AND in_month) AS n_month, count(DISTINCT payer) FILTER (WHERE kept AND status = 'paid') AS n_paid, \
                   coalesce(sum(outstanding) FILTER (WHERE picked), 0)::bigint AS s_outstanding, coalesce(sum(overdue) FILTER (WHERE picked), 0)::bigint AS s_overdue, \
                   coalesce(sum(paid) FILTER (WHERE picked), 0)::bigint AS s_paid FROM w \
         ), c AS ( \
            SELECT coalesce(array_agg(DISTINCT period_month) FILTER (WHERE period_month IS NOT NULL), '{{}}') AS all_months, \
                   coalesce(jsonb_agg(DISTINCT jsonb_build_array(group_id, group_label)) FILTER (WHERE group_id IS NOT NULL), '[]') AS all_groups FROM v \
         ), p AS (SELECT * FROM fam ORDER BY {order} LIMIT $11 OFFSET $12) \
         SELECT t.*, c.*, p.key, p.payer_name, p.student_id, p.students, p.next_due, p.adjusted, p.paid, p.outstanding, p.overdue, p.status, \
                p.charges, p.months, p.late_months, p.late_other \
           FROM t CROSS JOIN c LEFT JOIN p ON true ORDER BY {order}"
    );
    let rows = tx
        .query_typed(
            &sql,
            &[
                (&on, Type::DATE),
                (&false, Type::BOOL),
                (&q.programme, Type::UUID),
                (&"", Type::TEXT),
                (&q.month, Type::DATE),
                (&q.group, Type::UUID),
                (&q.view, Type::TEXT),
                (&None::<Vec<Uuid>>, Type::UUID_ARRAY),
                (&q.search, Type::TEXT),
                (&q.ids, Type::UUID_ARRAY),
                (&q.limit, Type::INT8),
                (&q.offset, Type::INT8),
            ],
        )
        .await?;
    let r = &rows[0];
    let groups: serde_json::Value = r.get(8);
    Ok(FollowViewPage {
        all: r.get(0),
        overdue_count: r.get(1),
        month_count: r.get(2),
        paid_count: r.get(3),
        outstanding: r.get(4),
        overdue: r.get(5),
        paid: r.get(6),
        months: r.get(7),
        groups: group_choices(&groups),
        rows: rows
            .iter()
            .filter_map(|r| {
                let key: Uuid = r.get::<_, Option<Uuid>>(9)?;
                Some(FollowRow {
                    key,
                    payer_guardian_id: key,
                    payer: r.get(10),
                    student_id: r.get(11),
                    student: r.get(12),
                    next_due_on: r.get(13),
                    adjusted_amount: r.get(14),
                    paid_amount: r.get(15),
                    outstanding: r.get(16),
                    overdue_amount: r.get(17),
                    status: r.get(18),
                    charges: r.get(19),
                    months: r.get(20),
                    late_months: r.get(21),
                    late_other: r.get(22),
                    group: String::new(),
                    group_id: None,
                    period_month: None,
                    description: String::new(),
                    receipt_id: None,
                })
            })
            .collect(),
    })
}

/// The `[id, label]` pairs of the classes behind the rows.
fn group_choices(groups: &serde_json::Value) -> Vec<(Uuid, String)> {
    groups.as_array().into_iter().flatten().filter_map(|g| Some((g[0].as_str()?.parse().ok()?, g[1].as_str()?.to_string()))).collect()
}

/// One payment of the reconciliation, its amount signed (a refund or a payment's reversal is negative).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reconciled {
    pub id: Uuid,
    pub payer_guardian_id: Uuid,
    pub payer: String,
    pub kind: String,
    pub received_on: NaiveDate,
    pub reference: Option<String>,
    pub amount: i64,
    pub receipt: Option<(Uuid, i64)>,
}

/// Cash or transfers received in a range (FR-015, research R10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodTotal {
    pub method: String,
    pub total: i64,
    pub payments: Vec<Reconciled>,
}

/// Per method, the net total from `from` to `to` inclusive and the rows behind it.
pub async fn reconciliation(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate) -> TuitionResult<Vec<MethodTotal>> {
    let sql = format!(
        "SELECT p.method::text, sum({SIGNED})::bigint, \
                json_agg(json_build_object('id', p.id, 'payer', p.payer_guardian_id, \
                    'name', coalesce(pp.name_ar, pp.name_latin, ''), 'kind', p.kind::text, 'on', p.received_on, \
                    'ref', p.reference, 'amount', {SIGNED}, 'receipt_id', rc.id, 'receipt_number', rc.number) \
                    ORDER BY p.received_on, p.created_at, p.id) \
           FROM payments p JOIN guardians g ON g.id = p.payer_guardian_id JOIN persons pp ON pp.id = g.person_id \
           LEFT JOIN LATERAL (SELECT id, number FROM receipts WHERE payment_id = p.id ORDER BY number LIMIT 1) rc ON true \
          WHERE p.received_on >= $1 AND p.received_on <= $2 \
          GROUP BY p.method ORDER BY p.method"
    );
    let rows = tx.query_typed(&sql, &[(&from, Type::DATE), (&to, Type::DATE)]).await?;
    Ok(rows
        .iter()
        .map(|r| {
            let list: serde_json::Value = r.get(2);
            let payments = list
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| {
                    let receipt = v["receipt_id"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .zip(v["receipt_number"].as_i64());
                    Some(Reconciled {
                        id: v["id"].as_str()?.parse().ok()?,
                        payer_guardian_id: v["payer"].as_str()?.parse().ok()?,
                        payer: v["name"].as_str()?.to_string(),
                        kind: v["kind"].as_str()?.to_string(),
                        received_on: v["on"].as_str()?.parse().ok()?,
                        reference: v["ref"].as_str().map(str::to_string),
                        amount: v["amount"].as_i64()?,
                        receipt,
                    })
                })
                .collect();
            MethodTotal { method: r.get(0), total: r.get(1), payments }
        })
        .collect())
}

/// A recent payment row for the finance home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    pub payer_guardian_id: Uuid,
    pub payer: String,
    pub kind: String,
    pub received_on: NaiveDate,
    pub amount: i64,
}

/// The payments of the finance home (012 FR-025), in one statement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HomePayments {
    /// The last payments and refunds still standing, newest first: a reversal and what it cancels stay in the
    /// payer's account.
    pub recent: Vec<Recent>,
    /// Per method received on the day, the net total of the daily reconciliation.
    pub today: Vec<(String, i64)>,
}

pub async fn home_payments(tx: &impl GenericClient, on: NaiveDate, limit: i64) -> TuitionResult<HomePayments> {
    let sql = format!(
        "(SELECT p.payer_guardian_id, coalesce(pp.name_ar, pp.name_latin, ''), p.kind::text, p.received_on, p.amount, p.created_at, p.id \
            FROM payments p JOIN guardians g ON g.id = p.payer_guardian_id JOIN persons pp ON pp.id = g.person_id \
           WHERE p.kind <> 'reversal' AND NOT EXISTS (SELECT FROM payments r WHERE r.reverses_id = p.id) \
           ORDER BY p.received_on DESC, p.created_at DESC, p.id LIMIT $2) \
         UNION ALL \
         (SELECT NULL, p.method::text, NULL, $1, sum({SIGNED})::bigint, NULL, NULL FROM payments p WHERE p.received_on = $1 GROUP BY p.method) \
         ORDER BY 4 DESC, 6 DESC, 7, 2"
    );
    let mut out = HomePayments::default();
    for r in tx.query_typed(&sql, &[(&on, Type::DATE), (&limit, Type::INT8)]).await? {
        match r.get::<_, Option<Uuid>>(0) {
            Some(payer_guardian_id) => out.recent.push(Recent { payer_guardian_id, payer: r.get(1), kind: r.get(2), received_on: r.get(3), amount: r.get(4) }),
            None => out.today.push((r.get(1), r.get(4))),
        }
    }
    Ok(out)
}

/// One line of the payer picker: the payer, the children they currently pay for and what they owe.
#[derive(Clone, Debug)]
pub struct PayerRow {
    pub id: Uuid,
    pub name: String,
    pub children: String,
    pub outstanding: i64,
    /// Only for a holder of `contact_visibility` (`app.reveal_contact_number`).
    pub phone: Option<String>,
}

/// Every payer of the school, in name order: a current payer of a student, or one billed before. Each word
/// of `q` matches the payer's name, a child's name or a child's school number; digits also match the end of
/// the payer's phone number for a holder of `contact_visibility` (FR-014).
pub async fn payer_rows(tx: &impl GenericClient, on: NaiveDate, q: &str, limit: i64) -> TuitionResult<Vec<PayerRow>> {
    let t = crate::search::terms(q);
    let rows = tx
        .query_typed(
            "WITH kids AS ( \
                SELECT l.guardian_id, l.student_id, true AS now FROM guardian_links l \
                 WHERE l.is_payer AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                UNION SELECT c.payer_guardian_id, c.student_id, false FROM charges c \
             ), k AS ( \
                SELECT kids.*, sp.name_search, lower(s.school_number) AS number, coalesce(sp.name_ar, sp.name_latin, '') AS name \
                  FROM kids JOIN students s ON s.id = kids.student_id JOIN persons sp ON sp.id = s.person_id \
             ) \
             SELECT g.id, coalesce(pp.name_ar, pp.name_latin, ''), \
                    coalesce((SELECT string_agg(k.name, '، ' ORDER BY k.name_search) FROM k WHERE k.guardian_id = g.id AND k.now), ''), \
                    coalesce(a.outstanding, 0)::bigint, n.number_e164 \
               FROM guardians g JOIN persons pp ON pp.id = g.person_id \
               LEFT JOIN app.tuition_payer_accounts($1) a ON a.payer_guardian_id = g.id \
               LEFT JOIN LATERAL app.reveal_contact_number(g.person_id, $1) n ON true \
              WHERE EXISTS (SELECT FROM kids WHERE kids.guardian_id = g.id) \
                AND (NOT EXISTS (SELECT FROM unnest($2::text[]) t(pat) \
                                  WHERE NOT (pp.name_search LIKE t.pat \
                                             OR EXISTS (SELECT FROM k WHERE k.guardian_id = g.id AND (k.name_search LIKE t.pat OR k.number LIKE t.pat)))) \
                     OR ($3::text IS NOT NULL AND n.number_e164 LIKE '%' || $3)) \
              ORDER BY pp.name_search, g.id LIMIT $4",
            &[(&on, Type::DATE), (&t.any, Type::TEXT_ARRAY), (&t.phone, Type::TEXT), (&limit, Type::INT8)],
        )
        .await?;
    Ok(rows.iter().map(|r| PayerRow { id: r.get(0), name: r.get(1), children: r.get(2), outstanding: r.get(3), phone: r.get(4) }).collect())
}

/// The phone numbers of these guardians on `on`, empty without `contact_visibility`.
pub async fn phones(tx: &impl GenericClient, on: NaiveDate, guardians: &[Uuid]) -> TuitionResult<std::collections::HashMap<Uuid, String>> {
    let rows = tx
        .query_typed(
            "SELECT g.id, n.number_e164 FROM guardians g CROSS JOIN LATERAL app.reveal_contact_number(g.person_id, $1) n WHERE g.id = ANY($2)",
            &[(&on, Type::DATE), (&guardians, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// The guardian record of the person acting, if they have one in this school.
pub async fn own_guardian(tx: &impl GenericClient, person: Uuid) -> TuitionResult<Option<Uuid>> {
    let rows = tx.query_typed("SELECT id FROM guardians WHERE person_id = $1 LIMIT 1", &[(&person, Type::UUID)]).await?;
    Ok(rows.first().map(|r| r.get(0)))
}

/// The adjustments of these charges, oldest first: `(charge, kind, amount, when)`.
pub async fn adjustments_for(tx: &impl GenericClient, charges: &[Uuid]) -> TuitionResult<Vec<(Uuid, String, i64, chrono::DateTime<chrono::Utc>)>> {
    let rows = tx
        .query_typed(
            "SELECT charge_id, kind::text, amount, created_at FROM charge_adjustments WHERE charge_id = ANY($1) ORDER BY created_at, id",
            &[(&charges, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1), r.get(2), r.get(3))).collect())
}

/// Whether anything is billed to, or was received from, the person's guardian record.
pub async fn has_account(tx: &impl GenericClient, person: Uuid) -> TuitionResult<bool> {
    let rows = tx
        .query_typed(
            "SELECT 1 FROM guardians g WHERE g.person_id = $1 AND (EXISTS (SELECT FROM charges c WHERE c.payer_guardian_id = g.id) \
                 OR EXISTS (SELECT FROM payments p WHERE p.payer_guardian_id = g.id)) LIMIT 1",
            &[(&person, Type::UUID)],
        )
        .await?;
    Ok(!rows.is_empty())
}
