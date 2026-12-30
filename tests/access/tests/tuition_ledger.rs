//! The ledger rules of the 0065 functions (feature 006 T012; research R2 to R7; FR-002 to FR-007,
//! FR-010; constitution V). Amounts are in centimes of DZD: 1,200,000 is 12,000 DA.
//!
//! The seeded Sidr ledger: أمين's charge of 12,000 DA with a 2,000 DA discount, and 4,000 DA paid by
//! كريم; ليلى's charge of 12,000 DA, payer فاطمة.

use access_tests::TestDb;
use access_tests::tuition::{Ledger, member, seed_both_schools};
use chrono::{Duration, NaiveDate};
use db::context::Request;
use db::tuition::writes::{Adjustment, Allocation, Instalment, NewCharge, NewPayment};
use db::tuition::{TuitionError, TuitionResult, reads, writes};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

fn code<T: std::fmt::Debug>(r: TuitionResult<T>) -> String {
    match r {
        Err(e) => e.code().to_string(),
        Ok(v) => panic!("expected a refusal, got {v:?}"),
    }
}

async fn balance(req: &Request<'_>, charge: Uuid) -> reads::Balance {
    let today = req.actor.school.today;
    reads::balances(&req.tx, today, reads::BalanceFilter { charge: Some(charge), ..Default::default() })
        .await
        .unwrap()
        .pop()
        .expect("the charge is readable")
}

fn payment(payer: Uuid, amount: i64, allocations: Vec<Allocation>) -> NewPayment<'static> {
    NewPayment {
        payer_id: payer,
        received_on: NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
        method: "cash",
        reference: None,
        amount,
        allocations,
        replaces_id: None,
        request_id: None,
    }
}

struct Setup {
    db: TestDb,
    sidr: Ledger,
    finance: Uuid,
}

async fn setup() -> Option<Setup> {
    let db = TestDb::start().await?;
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let finance = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    Some(Setup { db, sidr, finance })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_payment_allocates_within_its_amount_the_outstanding_and_its_payer() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    let leila_charge = sidr.other_charge.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;

    // US2 scenario 1: 12,000 − 2,000 discount − 4,000 paid = 6,000 outstanding.
    let b = balance(&req, sidr.charge).await;
    assert_eq!((b.adjusted_amount, b.paid_amount, b.outstanding), (1_000_000, 400_000, 600_000));
    req.commit().await.unwrap();

    let refused = [
        (payment(sidr.payer, 100, vec![Allocation { charge_id: sidr.charge, amount: 200 }]), "allocation_exceeds_payment"),
        (payment(sidr.payer, 700_000, vec![Allocation { charge_id: sidr.charge, amount: 700_000 }]), "allocation_exceeds_outstanding"),
        (payment(sidr.payer, 100, vec![Allocation { charge_id: leila_charge, amount: 100 }]), "allocation_wrong_payer"),
        (payment(sidr.payer, 0, vec![]), "amount_invalid"),
    ];
    for (p, expected) in refused {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        assert_eq!(code(writes::record_payment(&req, &p).await), expected);
    }

    // An overpayment: the charge is paid, the rest is unapplied credit, never a negative charge.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    writes::record_payment(&req, &payment(sidr.payer, 700_000, vec![Allocation { charge_id: sidr.charge, amount: 600_000 }]))
        .await
        .unwrap();
    let b = balance(&req, sidr.charge).await;
    assert_eq!((b.outstanding, b.status.as_str()), (0, "paid"));
    let account = reads::account(&req.tx, req.actor.school.today, sidr.payer).await.unwrap().unwrap();
    assert_eq!(account.credit, 100_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_correction_is_a_reversal_and_a_replacement_and_both_stay_visible() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        assert_eq!(code(writes::reverse_payment(&req, sidr.payment, "  ").await), "reason_required");
    }
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let reversal = writes::reverse_payment(&req, sidr.payment, "أدخل 4000 بدل 3500").await.unwrap();
    assert_eq!(balance(&req, sidr.charge).await.paid_amount, 0, "the reversed payment no longer pays the charge");
    let mut fixed = payment(sidr.payer, 350_000, vec![Allocation { charge_id: sidr.charge, amount: 350_000 }]);
    fixed.replaces_id = Some(sidr.payment);
    let replacement = writes::record_payment(&req, &fixed).await.unwrap();
    // US3 scenario 1: 6,500 DA outstanding.
    assert_eq!(balance(&req, sidr.charge).await.outstanding, 650_000);
    let listed = reads::payments_of(&req.tx, sidr.payer).await.unwrap();
    let original = listed.iter().find(|p| p.id == sidr.payment).unwrap();
    assert_eq!(original.reversed_by_id, Some(reversal));
    assert_eq!(original.allocated, 0);
    assert!(listed.iter().any(|p| p.id == replacement && p.replaces_id == Some(sidr.payment)));
    let audited: i64 = req
        .tx
        .query_one(
            "SELECT count(*) FROM audit_events WHERE action = 'tuition.payment.reversed' AND entity_id = $1 AND reason IS NOT NULL",
            &[&sidr.payment],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1);
    req.commit().await.unwrap();

    for target in [sidr.payment, reversal] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        assert_eq!(code(writes::reverse_payment(&req, target, "مرة ثانية").await), "already_reversed");
    }
    // A replacement must correct a reversed payment of the same payer.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let mut wrong = payment(sidr.payer, 100, vec![]);
    wrong.replaces_id = Some(replacement);
    assert_eq!(code(writes::record_payment(&req, &wrong).await), "validation_failed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refund_comes_out_of_credit_only() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    let on = NaiveDate::from_ymd_opt(2026, 10, 2).unwrap();
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        writes::record_payment(&req, &payment(sidr.payer, 50_000, vec![])).await.unwrap();
        req.commit().await.unwrap();
    }
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        assert_eq!(code(writes::refund(&req, sidr.payer, 60_000, "cash", "إرجاع الزائد", on).await), "refund_exceeds_credit");
    }
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let refund = writes::refund(&req, sidr.payer, 50_000, "cash", "إرجاع الزائد", on).await.unwrap();
    assert_eq!(reads::account(&req.tx, on, sidr.payer).await.unwrap().unwrap().credit, 0);
    // Reversing the refund gives the credit back.
    writes::reverse_payment(&req, refund, "لم يُسلَّم المبلغ").await.unwrap();
    assert_eq!(reads::account(&req.tx, on, sidr.payer).await.unwrap().unwrap().credit, 50_000);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adjustments_follow_the_limit_the_roles_and_never_go_below_paid() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    let try_adjust = |m: Uuid, kind: Adjustment, amount: i64| {
        let db = &db;
        async move {
            let mut conn = db.app().await;
            let req = db.act_as(&mut conn, m).await;
            let r = writes::adjust_charge(&req, sidr.charge, kind, amount, "قرار المدير").await;
            if r.is_ok() {
                req.commit().await.unwrap();
            }
            r
        }
    };
    // The limit starts at 0: every adjustment needs the director.
    assert_eq!(code(try_adjust(finance, Adjustment::Discount, 100).await), "above_approval_limit");
    // The administrator with the grant adjusts too, within the limit (FR-004, founder decision 2026-12-10).
    let admin = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "administrator", &["tuition"]).await;
    assert_eq!(code(try_adjust(admin, Adjustment::Discount, 100).await), "above_approval_limit");
    // The administrator cannot set the limit; the finance officer and the director can.
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, admin).await;
        assert!(matches!(writes::set_approval_limit(&req, 200_000).await, Err(TuitionError::Forbidden)));
    }
    for m in [ids::MEMBERSHIP_SIDR_DIRECTOR, finance] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, m).await;
        writes::set_approval_limit(&req, 200_000).await.unwrap();
        assert_eq!(reads::approval_limit(&req.tx).await.unwrap(), 200_000);
        req.commit().await.unwrap();
    }
    try_adjust(finance, Adjustment::Discount, 100_000).await.unwrap();
    try_adjust(admin, Adjustment::Discount, 50_000).await.unwrap();
    assert_eq!(code(try_adjust(finance, Adjustment::Discount, 300_000).await), "above_approval_limit");
    assert_eq!(code(try_adjust(admin, Adjustment::Discount, 300_000).await), "above_approval_limit");
    // 1,000,000 − 150,000 = 850,000 adjusted, 400,000 paid: a 600,000 waiver would go below what was paid.
    assert_eq!(code(try_adjust(ids::MEMBERSHIP_SIDR_DIRECTOR, Adjustment::Waiver, 600_000).await), "adjustment_below_paid");
    // Waiving exactly the rest (edge case: a waiver after a partial payment) leaves it paid.
    try_adjust(ids::MEMBERSHIP_SIDR_DIRECTOR, Adjustment::Waiver, 450_000).await.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let b = balance(&req, sidr.charge).await;
    assert_eq!((b.outstanding, b.status.as_str()), (0, "paid"));
    let approvers: Vec<String> = req
        .tx
        .query("SELECT approver_role::text FROM charge_adjustments WHERE charge_id = $1 ORDER BY created_at", &[&sidr.charge])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(approvers, ["director", "finance_officer", "administrator", "director"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn instalments_add_up_and_only_the_late_ones_are_overdue() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let today = req.actor.school.today;
    let base = NewCharge {
        student_id: sids::STUDENT_AMINE,
        payer_id: sidr.payer,
        kind: "other",
        description: "رسوم التسجيل",
        period_month: None,
        amount: 900_000,
        due_on: None,
        instalments: vec![
            Instalment { amount: 300_000, due_on: today - Duration::days(10) },
            Instalment { amount: 300_000, due_on: today + Duration::days(20) },
            Instalment { amount: 200_000, due_on: today + Duration::days(50) },
        ],
        source_reference: None,
    };
    assert_eq!(code(writes::add_charge(&req, &base).await), "instalments_mismatch");
    drop(req);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let mut ok = base.clone();
    ok.instalments[2].amount = 300_000;
    let charge = writes::add_charge(&req, &ok).await.unwrap();
    let b = balance(&req, charge).await;
    assert_eq!((b.status.as_str(), b.overdue_amount, b.next_due_on), ("overdue", 300_000, Some(today - Duration::days(10))));
    // Paying the late instalment leaves it due, not overdue, with the next date.
    writes::record_payment(&req, &payment(sidr.payer, 300_000, vec![Allocation { charge_id: charge, amount: 300_000 }]))
        .await
        .unwrap();
    let b = balance(&req, charge).await;
    assert_eq!((b.status.as_str(), b.overdue_amount, b.next_due_on), ("due", 0, Some(today + Duration::days(20))));
    // An opening balance needs its source reference.
    let mut opening = ok.clone();
    opening.kind = "opening_balance";
    assert_eq!(code(writes::add_charge(&req, &opening).await), "validation_failed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_month_is_generated_from_its_preview_once() {
    let Some(Setup { db, finance, .. }) = setup().await else { return };
    // The fixture group with the most open enrolments, and the month after its latest enrolment starts.
    let row = db
        .owner
        .query_one(
            "SELECT group_id, (date_trunc('month', max(starts_on)) + interval '1 month')::date FROM group_enrolments \
              WHERE school_id = $1 AND ends_on IS NULL GROUP BY group_id ORDER BY count(*) DESC, group_id LIMIT 1",
            &[&ids::SIDR],
        )
        .await
        .expect("a fixture group with enrolments");
    let (group, month): (Uuid, NaiveDate) = (row.get(0), row.get(1));
    let schedule = access_tests::new_id();
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        let s = writes::NewSchedule { id: schedule, name: "رسوم الفوج", amount: 1_200_000, due_day: 5, programme_id: None, group_id: Some(group) };
        writes::create_schedule(&req, &s).await.unwrap();
        req.commit().await.unwrap();
    }
    let (rows, hash) = {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        reads::preview(&req.tx, schedule, month).await.unwrap()
    };
    let new = rows.iter().filter(|r| r.state == "new").count();
    assert!(new > 0, "the fixture group has enrolled students with a payer: {rows:?}");
    assert!(rows.iter().all(|r| r.due_on == month + Duration::days(4) && r.amount == 1_200_000));
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        assert_eq!(code(writes::post_charges(&req, schedule, month, "stale").await), "preview_changed");
    }
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    assert_eq!(writes::post_charges(&req, schedule, month, &hash).await.unwrap() as usize, new);
    req.commit().await.unwrap();
    // The month is now charged: the old hash no longer matches, and a fresh preview posts nothing.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let (again, fresh) = reads::preview(&req.tx, schedule, month).await.unwrap();
    assert!(again.iter().all(|r| r.state != "new"));
    assert_ne!(fresh, hash);
    assert_eq!(writes::post_charges(&req, schedule, month, &fresh).await.unwrap(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_who_may_see_charges_reads_the_same_paid_amount_as_finance() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        writes::reverse_payment(&req, sidr.payment, "حوالة مرفوضة").await.unwrap();
        writes::record_payment(&req, &payment(sidr.payer, 150_000, vec![Allocation { charge_id: sidr.charge, amount: 150_000 }]))
            .await
            .unwrap();
        req.commit().await.unwrap();
    }
    db.owner
        .execute(
            "UPDATE guardian_links SET can_see_charges = true WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE],
        )
        .await
        .unwrap();
    let mut seen = Vec::new();
    for m in [finance, sids::MEMBERSHIP_SIDR_FATIMA, sids::MEMBERSHIP_SIDR_KARIM] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, m).await;
        let b = balance(&req, sidr.charge).await;
        seen.push((b.paid_amount, b.outstanding, b.status));
    }
    assert_eq!(seen[0], (150_000, 850_000, seen[0].2.clone()));
    assert!(seen.iter().all(|s| *s == seen[0]), "{seen:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_desks_paying_the_same_charge_at_once_never_over_allocate() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    let second = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let full = || payment(sidr.payer, 600_000, vec![Allocation { charge_id: sidr.charge, amount: 600_000 }]);
    let mut conn_a = db.app().await;
    let mut conn_b = db.app().await;
    let a = db.act_as(&mut conn_a, finance).await;
    let b = db.act_as(&mut conn_b, second).await;
    writes::record_payment(&a, &full()).await.unwrap();
    // B waits for A's lock on the payer, then sees A's allocation.
    let pay_b = full();
    let (second_outcome, ()) = tokio::join!(writes::record_payment(&b, &pay_b), async {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        a.commit().await.unwrap();
    });
    assert_eq!(code(second_outcome), "allocation_exceeds_outstanding");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_payer_of_the_child_may_pay_a_charge_billed_to_the_first() {
    let Some(Setup { db, sidr, finance }) = setup().await else { return };
    let leila_charge = sidr.other_charge.unwrap();
    // فاطمة becomes a payer of أمين too; his charge stays billed to كريم (founder decision 2026-12-10).
    db.owner
        .execute(
            "UPDATE guardian_links SET is_payer = true WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE],
        )
        .await
        .unwrap();
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_FATIMA).await;
        let visible = reads::balances(&req.tx, req.actor.school.today, reads::BalanceFilter::default()).await.unwrap();
        assert!(visible.iter().any(|b| b.charge_id == sidr.charge), "a co-payer reads the child's charges");
    }
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    // كريم is no payer of ليلى: his money cannot pay her charge.
    assert_eq!(
        code(writes::record_payment(&req, &payment(sidr.payer, 100, vec![Allocation { charge_id: leila_charge, amount: 100 }])).await),
        "allocation_wrong_payer"
    );
    drop(req);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let paid = payment(sids::GUARDIAN_FATIMA, 250_000, vec![Allocation { charge_id: sidr.charge, amount: 200_000 }]);
    writes::record_payment(&req, &paid).await.unwrap();
    let b = balance(&req, sidr.charge).await;
    assert_eq!((b.payer_guardian_id, b.paid_amount, b.outstanding), (sidr.payer, 600_000, 400_000));
    let today = req.actor.school.today;
    assert_eq!(reads::account(&req.tx, today, sidr.payer).await.unwrap().unwrap().outstanding, 400_000, "the billed payer owes less");
    assert_eq!(reads::account(&req.tx, today, sids::GUARDIAN_FATIMA).await.unwrap().unwrap().credit, 50_000, "the co-payer keeps the rest");
}
