//! Feature 006's demo data (data-model.md "Demo template content"): two fee schedules, October to
//! December billed to every enrolled student, most families paid up, six behind, and one of each
//! correction (discounts within and above the limit, a waiver, an opening balance, a reversal with its
//! replacement, a credit and a refund). Every payment has its numbered receipt (006 receipts milestone):
//! the school's legal identifiers are set, the replaced payment's receipt is reversed with its
//! replacement named, and the first receipt has been printed once as the original. Amounts are minor
//! units of DZD.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{Ids, Rows, SCHOOL, day};
use crate::Result;

/// The school's approval limit: the finance officer may take off up to this much alone.
const LIMIT: i64 = 200_000;
const MONTHS: [u32; 3] = [10, 11, 12];
/// Every `BEHIND`th family has paid nothing.
const BEHIND: usize = 9;

#[derive(Clone, Debug)]
pub struct Charge {
    pub id: Uuid,
    pub instalment: Uuid,
    pub student: Uuid,
    pub payer: Uuid,
    pub kind: &'static str,
    pub description: &'static str,
    pub month: Option<NaiveDate>,
    pub amount: i64,
    pub schedule: Option<Uuid>,
    pub due_on: NaiveDate,
}

#[derive(Clone, Debug)]
pub struct Payment {
    pub id: Uuid,
    pub payer: Uuid,
    pub kind: &'static str,
    pub on: NaiveDate,
    pub method: &'static str,
    pub amount: i64,
    pub reverses: Option<Uuid>,
    pub replaces: Option<Uuid>,
    pub reason: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Allocation {
    pub id: Uuid,
    pub payment: Uuid,
    pub charge: Uuid,
    pub amount: i64,
    pub reverses: Option<Uuid>,
}

#[derive(Default)]
pub struct Data {
    /// (id, name, amount, programme).
    pub schedules: Vec<(Uuid, &'static str, i64, Uuid)>,
    pub charges: Vec<Charge>,
    /// (id, charge, kind, signed amount, reason, by the director).
    pub adjustments: Vec<(Uuid, Uuid, &'static str, i64, &'static str, bool)>,
    pub payments: Vec<Payment>,
    pub allocations: Vec<Allocation>,
}

fn pay(
    d: &mut Data,
    ids: &mut Ids,
    payer: Uuid,
    on: NaiveDate,
    method: &'static str,
    amount: i64,
    to: &[(Uuid, i64)],
) -> Uuid {
    let id = ids.id();
    d.payments.push(Payment {
        id,
        payer,
        kind: "payment",
        on,
        method,
        amount,
        reverses: None,
        replaces: None,
        reason: None,
    });
    for (charge, part) in to {
        d.allocations.push(Allocation {
            id: ids.id(),
            payment: id,
            charge: *charge,
            amount: *part,
            reverses: None,
        });
    }
    id
}

pub fn build(r: &Rows, ids: &mut Ids) -> Data {
    let mut d = Data::default();
    let (Some(first), Some(second)) = (r.programmes.first(), r.programmes.get(1)) else {
        return d;
    };
    d.schedules
        .push((ids.id(), "الرسوم الشهرية", 800_000, first.id));
    d.schedules
        .push((ids.id(), "رسوم البرنامج المسائي", 600_000, second.id));

    // Each enrolled student is billed to their first current payer; families are grouped by that payer.
    let mut families: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    for student in r.students.iter().filter(|s| s.status == "enrolled") {
        let payer = r
            .links
            .iter()
            .filter(|l| {
                l.student == student.id
                    && l.payer
                    && l.starts_on <= super::ANCHOR
                    && l.ends_on.is_none_or(|e| super::ANCHOR < e)
            })
            .min_by_key(|l| l.priority);
        if let Some(link) = payer {
            families.entry(link.guardian).or_default().push(student.id);
        }
    }

    for (index, (payer, students)) in families.iter().enumerate() {
        let mut months: [Vec<(Uuid, i64)>; 3] = Default::default();
        for student in students {
            let programme = r
                .enrolments
                .iter()
                .find(|e| e.student == *student)
                .and_then(|e| r.groups.iter().find(|g| g.id == e.group))
                .map(|g| g.programme);
            let (schedule, amount) = match d.schedules.iter().find(|s| Some(s.3) == programme) {
                Some(s) => (Some(s.0), s.2),
                None => (None, 500_000),
            };
            for (slot, month) in MONTHS.into_iter().enumerate() {
                let id = ids.id();
                d.charges.push(Charge {
                    id,
                    instalment: ids.id(),
                    student: *student,
                    payer: *payer,
                    kind: "tuition",
                    description: ["رسوم أكتوبر", "رسوم نوفمبر", "رسوم ديسمبر"][slot],
                    month: Some(day(2026, month, 1)),
                    amount,
                    schedule,
                    due_on: day(2026, month, 5),
                });
                months[slot].push((id, amount));
            }
        }
        let total = |list: &[(Uuid, i64)]| list.iter().map(|c| c.1).sum::<i64>();
        let method = if index % 3 == 0 { "transfer" } else { "cash" };
        let on = day(2026, 10, 3) + chrono::Duration::days((index % 20) as i64);
        match index {
            // Behind: nothing paid.
            i if i % BEHIND == 4 => {}
            // A discount within the limit, then paid net.
            1 => {
                let (charge, amount) = months[0][0];
                d.adjustments
                    .push((ids.id(), charge, "discount", -150_000, "خصم الإخوة", false));
                months[0][0] = (charge, amount - 150_000);
                pay(
                    &mut d,
                    ids,
                    *payer,
                    on,
                    method,
                    total(&months[0]),
                    &months[0],
                );
            }
            // A discount above the limit, approved by the director.
            2 => {
                let (charge, amount) = months[0][0];
                d.adjustments
                    .push((ids.id(), charge, "discount", -400_000, "دعم اجتماعي", true));
                months[0][0] = (charge, amount - 400_000);
                pay(
                    &mut d,
                    ids,
                    *payer,
                    on,
                    method,
                    total(&months[0]),
                    &months[0],
                );
            }
            // A waiver of one month, and the next paid.
            3 => {
                let (charge, amount) = months[0][0];
                d.adjustments.push((
                    ids.id(),
                    charge,
                    "waiver",
                    -amount,
                    "إعفاء بقرار المديرة",
                    true,
                ));
                months[0].remove(0);
                months[0].extend(months[1].clone());
                pay(
                    &mut d,
                    ids,
                    *payer,
                    on,
                    method,
                    total(&months[0]),
                    &months[0],
                );
            }
            // A wrong amount reversed and replaced.
            5 => {
                let owed = total(&months[0]);
                let wrong = pay(&mut d, ids, *payer, on, "cash", owed, &months[0]);
                let reversal = ids.id();
                d.payments.push(Payment {
                    id: reversal,
                    payer: *payer,
                    kind: "reversal",
                    on,
                    method: "cash",
                    amount: owed,
                    reverses: Some(wrong),
                    replaces: None,
                    reason: Some("خطأ في المبلغ المسجل"),
                });
                let undone: Vec<Allocation> = d
                    .allocations
                    .iter()
                    .filter(|a| a.payment == wrong)
                    .cloned()
                    .collect();
                for a in undone {
                    d.allocations.push(Allocation {
                        id: ids.id(),
                        payment: wrong,
                        charge: a.charge,
                        amount: -a.amount,
                        reverses: Some(a.id),
                    });
                }
                let mut part = months[0].clone();
                part[0].1 -= 100_000;
                pay(&mut d, ids, *payer, on, "cash", total(&part), &part);
                if let Some(p) = d.payments.last_mut() {
                    p.replaces = Some(wrong);
                }
            }
            // Paid more than owed (a credit), part of it paid back.
            6 => {
                let mut both = months[0].clone();
                both.extend(months[1].clone());
                pay(
                    &mut d,
                    ids,
                    *payer,
                    on,
                    "transfer",
                    total(&both) + 500_000,
                    &both,
                );
                d.payments.push(Payment {
                    id: ids.id(),
                    payer: *payer,
                    kind: "refund",
                    on: on + chrono::Duration::days(7),
                    method: "cash",
                    amount: 200_000,
                    reverses: None,
                    replaces: None,
                    reason: Some("استرجاع جزء من الرصيد"),
                });
            }
            // Paid up to November.
            _ => {
                let mut both = months[0].clone();
                both.extend(months[1].clone());
                pay(&mut d, ids, *payer, on, method, total(&both), &both);
            }
        }
        // One balance carried over from the paper ledger, still owed by a family that is behind.
        if index == 4 {
            d.charges.push(Charge {
                id: ids.id(),
                instalment: ids.id(),
                student: students[0],
                payer: *payer,
                kind: "opening_balance",
                description: "رصيد السنة الماضية",
                month: None,
                amount: 350_000,
                schedule: None,
                due_on: day(2026, 9, 30),
            });
        }
    }
    d
}

/// Written as the owner, in the template's transaction.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let d = &r.tuition;
    let finance = r.finance_officer;
    tx.execute(
        "UPDATE public.tuition_settings SET approval_limit = $2 WHERE school_id = $1",
        &[&SCHOOL, &LIMIT],
    )
    .await?;
    for (id, name, amount, programme) in &d.schedules {
        tx.execute(
            "INSERT INTO public.fee_schedules (id, school_id, name, amount, due_day, programme_id, created_by, created_at) \
             VALUES ($1, $2, $3, $4, 5, $5, $6, $7::date)",
            &[id, &SCHOOL, name, amount, programme, &finance, &day(2026, 9, 1)],
        )
        .await?;
    }
    for c in &d.charges {
        let source = (c.kind == "opening_balance").then_some("دفتر السنة الماضية، ص 12");
        tx.execute(
            "INSERT INTO public.charges (id, school_id, student_id, payer_guardian_id, kind, description, period_month, amount, \
                 fee_schedule_id, source_reference, created_by, created_at) \
             VALUES ($1, $2, $3, $4, $5::text::charge_kind, $6, $7, $8, $9, $10, $11, $12::date)",
            &[&c.id, &SCHOOL, &c.student, &c.payer, &c.kind, &c.description, &c.month, &c.amount, &c.schedule, &source, &finance,
              &c.month.unwrap_or(day(2026, 9, 6))],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.charge_instalments (id, school_id, charge_id, seq, amount, due_on) VALUES ($1, $2, $3, 1, $4, $5)",
            &[&c.instalment, &SCHOOL, &c.id, &c.amount, &c.due_on],
        )
        .await?;
    }
    for (id, charge, kind, amount, reason, by_director) in &d.adjustments {
        let (by, role) = if *by_director {
            (r.director, "director")
        } else {
            (finance, "finance_officer")
        };
        tx.execute(
            "INSERT INTO public.charge_adjustments (id, school_id, charge_id, kind, amount, reason, approved_by, approver_role, created_at) \
             VALUES ($1, $2, $3, $4::text::charge_adjustment_kind, $5, $6, $7, $8::text::role, $9::date)",
            &[id, &SCHOOL, charge, kind, amount, reason, &by, &role, &day(2026, 10, 2)],
        )
        .await?;
    }
    for (order, p) in d.payments.iter().enumerate() {
        // Rows of one day keep the order they were recorded in.
        let order = i32::try_from(order).unwrap_or_default();
        tx.execute(
            "INSERT INTO public.payments (id, school_id, payer_guardian_id, kind, received_on, method, amount, reverses_id, replaces_id, \
                 reason, created_by, created_at) \
             VALUES ($1, $2, $3, $4::text::payment_kind, $5, $6::text::payment_method, $7, $8, $9, $10, $11, \
                 $5::date + time '09:00' + make_interval(secs => $12::int))",
            &[&p.id, &SCHOOL, &p.payer, &p.kind, &p.on, &p.method, &p.amount, &p.reverses, &p.replaces, &p.reason, &finance, &order],
        )
        .await?;
    }
    for a in &d.allocations {
        tx.execute(
            "INSERT INTO public.payment_allocations (id, school_id, payment_id, charge_id, amount, reverses_allocation_id, created_by, created_at) \
             SELECT $1, $2, $3, $4, $5, $6, $7, p.created_at FROM public.payments p WHERE p.id = $3",
            &[&a.id, &SCHOOL, &a.payment, &a.charge, &a.amount, &a.reverses, &finance],
        )
        .await?;
    }
    receipts(tx, finance).await?;
    Ok(())
}

/// One receipt per student allocated in each payment (plus one for unapplied credit if any),
/// numbered in recording order as `app.tuition_record_payment` issues them.
async fn receipts(tx: &Transaction<'_>, finance: Uuid) -> Result<()> {
    tx.execute(
        "WITH targets AS ( \
             SELECT p.school_id, p.id AS payment_id, c.student_id, 0::bigint AS credit_amount, \
                    p.created_at, p.created_by, min(a.id::text) AS ord \
               FROM public.payments p \
               JOIN public.payment_allocations a ON a.payment_id = p.id AND a.amount > 0 \
               JOIN public.charges c ON c.id = a.charge_id \
              WHERE p.school_id = $1 AND p.kind = 'payment' \
              GROUP BY p.school_id, p.id, c.student_id, p.created_at, p.created_by \
             UNION ALL \
             SELECT p.school_id, p.id AS payment_id, NULL::uuid AS student_id, \
                    (p.amount - coalesce((SELECT sum(a.amount) FROM public.payment_allocations a WHERE a.payment_id = p.id AND a.amount > 0), 0))::bigint, \
                    p.created_at, p.created_by, NULL::text AS ord \
               FROM public.payments p \
              WHERE p.school_id = $1 AND p.kind = 'payment' \
                AND (p.amount > coalesce((SELECT sum(a.amount) FROM public.payment_allocations a WHERE a.payment_id = p.id AND a.amount > 0), 0) \
                     OR NOT EXISTS (SELECT FROM public.payment_allocations a WHERE a.payment_id = p.id AND a.amount > 0)) \
         ) \
         INSERT INTO public.receipts (id, school_id, payment_id, student_id, number, payer_name, credit_amount, identity, backfilled, issued_by, issued_at) \
         SELECT app.uuid_v7(), t.school_id, t.payment_id, t.student_id, \
                row_number() OVER (ORDER BY t.created_at, t.payment_id, t.ord NULLS LAST), \
                coalesce(gp.name_ar, gp.name_latin, ''), t.credit_amount, \
                app.tuition_receipt_identity(t.school_id), false, t.created_by, t.created_at \
           FROM targets t \
           JOIN public.payments p ON p.id = t.payment_id \
           JOIN public.guardians g ON g.school_id = p.school_id AND g.id = p.payer_guardian_id \
           JOIN public.persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id",
        &[&SCHOOL],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.receipt_lines (id, school_id, receipt_id, seq, allocation_id, student_name, group_name) \
         SELECT app.uuid_v7(), r.school_id, r.id, (row_number() OVER (PARTITION BY r.id ORDER BY a.id))::smallint, a.id, \
                coalesce(sp.name_ar, sp.name_latin, ''), app.tuition_receipt_group(a.charge_id, p.received_on) \
           FROM public.receipts r \
           JOIN public.payments p ON p.id = r.payment_id \
           JOIN public.payment_allocations a ON a.payment_id = p.id AND a.amount > 0 \
           JOIN public.charges c ON c.id = a.charge_id AND c.student_id = r.student_id \
           JOIN public.students s ON s.id = c.student_id \
           JOIN public.persons sp ON sp.school_id = s.school_id AND sp.id = s.person_id \
          WHERE r.school_id = $1",
        &[&SCHOOL],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.receipt_prints (id, school_id, receipt_id, kind, printed_by, printed_at) \
         SELECT app.uuid_v7(), r.school_id, r.id, 'original'::receipt_print_kind, $2, r.issued_at + interval '5 minutes' \
           FROM public.receipts r WHERE r.school_id = $1 AND r.number = 1",
        &[&SCHOOL, &finance],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_money_in_the_template_adds_up() {
        let r = super::super::build();
        let d = &r.tuition;
        assert_eq!(d.schedules.len(), 2);
        assert!(d.payments.len() >= 20);
        for kind in ["payment", "reversal", "refund"] {
            assert!(d.payments.iter().any(|p| p.kind == kind), "{kind}");
        }
        assert!(
            d.adjustments.iter().any(|a| a.3 < -LIMIT && a.5),
            "one above the limit, by the director"
        );
        assert!(d.adjustments.iter().any(|a| a.3 >= -LIMIT && !a.5));
        // No charge is paid beyond what it is worth, and no payment gives more than it holds.
        for c in &d.charges {
            let off: i64 = d
                .adjustments
                .iter()
                .filter(|a| a.1 == c.id)
                .map(|a| a.3)
                .sum();
            let paid: i64 = d
                .allocations
                .iter()
                .filter(|a| a.charge == c.id)
                .map(|a| a.amount)
                .sum();
            assert!(paid >= 0 && paid <= c.amount + off, "{c:?}");
        }
        for p in &d.payments {
            let used: i64 = d
                .allocations
                .iter()
                .filter(|a| a.payment == p.id)
                .map(|a| a.amount)
                .sum();
            assert!(used >= 0 && used <= p.amount, "{p:?}");
        }
        let behind: std::collections::BTreeSet<Uuid> = d
            .charges
            .iter()
            .filter(|c| {
                c.month == Some(day(2026, 11, 1)) && !d.allocations.iter().any(|a| a.charge == c.id)
            })
            .map(|c| c.payer)
            .collect();
        assert!(behind.len() >= 3, "{}", behind.len());
    }
}
