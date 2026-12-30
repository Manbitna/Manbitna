//! Receipts of feature 006 (specs/006-family-tuition, research R14 to R19; FR-008, FR-009; constitution
//! III, IV, V): one numbered, immutable receipt per payment, gap-free per school, readable by finance
//! and by the payer only.
//!
//! The seeded Sidr ledger holds أمين's charge (12,000 DA, 2,000 DA discount) with a first payment of
//! 4,000 DA by كريم, which has receipt number 1.

use access_tests::family::date;
use access_tests::tuition::{Ledger, member, seed_both_schools};
use access_tests::{TestDb, new_id, sqlstate};
use chrono::NaiveDate;
use db::tuition::receipts::{self, PrintKind};
use db::tuition::writes::{Allocation, NewPayment};
use db::tuition::{TuitionError, writes};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

fn payment(payer: Uuid, amount: i64, allocations: Vec<Allocation>) -> NewPayment<'static> {
    NewPayment {
        payer_id: payer,
        received_on: NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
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
    nour: Ledger,
    finance: Uuid,
}

async fn setup() -> Option<Setup> {
    let db = TestDb::start().await?;
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let finance = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    Some(Setup { db, sidr, nour, finance })
}

/// Records a payment as `membership` and commits. Returns the payment id and its receipt's id and number.
async fn record(db: &TestDb, membership: Uuid, p: NewPayment<'_>) -> (Uuid, Uuid, i64) {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    let payment = writes::record_payment(&req, &p).await.unwrap();
    let (receipt, number) = receipts::for_payment(&req.tx, payment).await.unwrap().expect("a receipt with every payment");
    req.commit().await.unwrap();
    (payment, receipt, number)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_payment_gets_the_next_number_of_its_own_school() {
    let Some(Setup { db, sidr, nour, finance }) = setup().await else { return };
    let nour_finance = member(&db.owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, "finance_officer", &["tuition"]).await;

    let (_, _, a) = record(&db, finance, payment(sidr.payer, 100_000, vec![Allocation { charge_id: sidr.charge, amount: 100_000 }])).await;
    let (_, _, b) = record(&db, finance, payment(sidr.payer, 50_000, vec![])).await;
    assert_eq!((a, b), (2, 3), "Sidr's seeded receipt is number 1");

    // Nour counts on its own: the seed's number 1, then 2.
    let (_, _, n) = record(&db, nour_finance, payment(nour.payer, 10_000, vec![])).await;
    assert_eq!(n, 2);

    // The audit trail holds the issue.
    let issued: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'tuition.receipt.issued' AND school_id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(issued, 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_payment_leaves_no_gap_and_concurrent_payments_get_distinct_numbers() {
    let Some(Setup { db, sidr, finance, .. }) = setup().await else { return };
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        let refused = writes::record_payment(&req, &payment(sidr.payer, 100, vec![Allocation { charge_id: sidr.charge, amount: 200 }])).await;
        assert!(matches!(refused, Err(TuitionError::Rule(_))));
    }
    let leila_payer = db.owner.query_one("SELECT payer_guardian_id FROM charges WHERE id = $1", &[&sidr.other_charge.unwrap()]).await.unwrap().get::<_, Uuid>(0);
    let (a, b) = tokio::join!(
        record(&db, finance, payment(sidr.payer, 1_000, vec![])),
        record(&db, finance, payment(leila_payer, 2_000, vec![])),
    );
    let mut numbers = [a.2, b.2];
    numbers.sort();
    assert_eq!(numbers, [2, 3], "consecutive after the seed's number 1, no number burned by the refusal");
    let distinct: i64 = db.owner.query_one("SELECT count(DISTINCT number) FROM receipts WHERE school_id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(distinct, 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lines_and_credit_add_up_and_later_changes_leave_the_receipt_alone() {
    let Some(Setup { db, sidr, finance, .. }) = setup().await else { return };
    // 7,000 DA: 6,000 on أمين's charge, 1,000 left as credit.
    let (payment_id, receipt_id, _) =
        record(&db, finance, payment(sidr.payer, 700_000, vec![Allocation { charge_id: sidr.charge, amount: 600_000 }])).await;

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let ids = receipts::sibling_ids(&req.tx, receipt_id).await.unwrap();
    assert_eq!(ids.len(), 2, "one receipt for the student and one for unapplied credit");
    let r = receipts::receipt(&req.tx, ids[0]).await.unwrap().unwrap();
    let rc = receipts::receipt(&req.tx, ids[1]).await.unwrap().unwrap();
    assert_eq!(r.amount, 600_000);
    assert_eq!(r.credit_amount, 0);
    assert_eq!(r.lines.len(), 1);
    assert_eq!(r.lines[0].amount, 600_000);
    assert_eq!(r.lines[0].student_name, "أمين بن علي");
    assert_eq!(rc.amount, 100_000);
    assert_eq!(rc.credit_amount, 100_000);
    assert!(rc.lines.is_empty());
    assert_eq!(rc.number, r.number + 1);
    assert_eq!(r.amount + rc.amount, 700_000);
    assert_eq!(r.payer_name, "كريم بن علي");
    assert_eq!(r.reversed_on, None);
    req.commit().await.unwrap();

    // Reversing it, with a replacement: the receipt rows do not change, the document shows the reversal
    // and the replacement's number (research R17).
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    writes::reverse_payment(&req, payment_id, "أدخل بدل 6000 مبلغ 5000").await.unwrap();
    let mut fixed = payment(sidr.payer, 600_000, vec![Allocation { charge_id: sidr.charge, amount: 500_000 }]);
    fixed.replaces_id = Some(payment_id);
    let (_, replacement_number) = {
        let id = writes::record_payment(&req, &fixed).await.unwrap();
        receipts::for_payment(&req.tx, id).await.unwrap().unwrap()
    };
    let r2 = receipts::receipt(&req.tx, receipt_id).await.unwrap().unwrap();
    assert_eq!((r2.amount, r2.credit_amount, r2.lines.clone()), (r.amount, r.credit_amount, r.lines.clone()));
    assert!(r2.reversed_on.is_some());
    assert_eq!(r2.replacement_number, Some(replacement_number));
    req.commit().await.unwrap();

    let by_payer = {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        receipts::for_payer(&req.tx, sidr.payer).await.unwrap()
    };
    assert_eq!(by_payer.len(), 5, "the seeded receipt, the reversed pair (student + credit) and its replacement pair");
    assert!(by_payer.iter().any(|s| s.receipt_id == receipt_id && s.reversed));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_receipt_keeps_the_group_and_the_address_it_was_issued_with() {
    let Some(Setup { db, sidr, finance, .. }) = setup().await else { return };
    // أمين: one group in September to November, another from December.
    let (programme, term): (Uuid, Uuid) = {
        let r = db
            .owner
            .query_one("SELECT p.id, t.id FROM programmes p, terms t WHERE p.school_id = $1 AND t.school_id = $1 LIMIT 1", &[&ids::SIDR])
            .await
            .unwrap();
        (r.get(0), r.get(1))
    };
    let mut groups = Vec::new();
    for label in ["البراعم 1", "البراعم 2"] {
        let id = new_id();
        db.owner
            .execute(
                "INSERT INTO groups (id, school_id, programme_id, term_id, label, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
                &[&id, &ids::SIDR, &programme, &term, &label, &ids::MEMBERSHIP_SIDR_DIRECTOR],
            )
            .await
            .unwrap();
        groups.push(id);
    }
    db.owner
        .execute(
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, ends_on, ended_reason, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, DATE '2026-09-01', DATE '2026-12-01', 'نقل', $4)",
            &[&ids::SIDR, &groups[0], &sids::STUDENT_AMINE, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) VALUES (app.uuid_v7(), $1, $2, $3, DATE '2026-12-01', $4)",
            &[&ids::SIDR, &groups[1], &sids::STUDENT_AMINE, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    db.owner.execute("UPDATE schools SET contact_address = 'حي الأمل، الجزائر' WHERE id = $1", &[&ids::SIDR]).await.unwrap();
    // A November charge, paid on 3 December: the group is the one of November, not of the payment day.
    let november = access_tests::tuition::insert_charge(&db.owner, ids::SIDR, sids::STUDENT_AMINE, sidr.payer, 850_000, date(2026, 11, 5), ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (_, receipt_id, _) = record(&db, finance, payment(sidr.payer, 850_000, vec![Allocation { charge_id: november, amount: 850_000 }])).await;

    // The group is renamed and the school moves.
    db.owner.execute("UPDATE groups SET label = 'اسم جديد' WHERE id = $1", &[&groups[0]]).await.unwrap();
    db.owner.execute("UPDATE schools SET contact_address = 'عنوان جديد' WHERE id = $1", &[&ids::SIDR]).await.unwrap();

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let r = receipts::receipt(&req.tx, receipt_id).await.unwrap().unwrap();
    assert_eq!(r.lines[0].group_name.as_deref(), Some("البراعم 1"));
    assert_eq!(r.identity["address"], "حي الأمل، الجزائر");
    assert_eq!(r.identity["currency"], "DZD");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_group_is_shown_when_none_is_known() {
    let Some(Setup { db, sidr, finance, .. }) = setup().await else { return };
    let (_, receipt_id, _) = record(&db, finance, payment(sidr.payer, 100_000, vec![Allocation { charge_id: sidr.charge, amount: 100_000 }])).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let r = receipts::receipt(&req.tx, receipt_id).await.unwrap().unwrap();
    assert_eq!(r.lines[0].group_name, None, "the fixture pupil has no enrolment: omitted, not guessed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn receipt_rows_are_insert_only() {
    let Some(Setup { db, finance, .. }) = setup().await else { return };
    for sql in [
        "UPDATE receipts SET number = 99",
        "DELETE FROM receipts",
        "UPDATE receipt_lines SET student_name = 'x'",
        "DELETE FROM receipt_lines",
        "UPDATE receipt_prints SET kind = 'copy'",
        "DELETE FROM receipt_prints",
    ] {
        // An error aborts the request's transaction, so each statement gets its own.
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        let err = req.tx.execute(sql, &[]).await.expect_err(sql);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{sql}: {err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_first_desk_print_is_the_original_and_every_other_is_a_copy() {
    let Some(Setup { db, sidr, finance, .. }) = setup().await else { return };
    let (_, fresh, _) = record(&db, finance, payment(sidr.payer, 100_000, vec![])).await;
    let (_, old, _) = record(&db, finance, payment(sidr.payer, 200_000, vec![])).await;
    // A receipt backfilled by the migration is always a copy.
    db.owner.execute("UPDATE receipts SET backfilled = true WHERE id = $1", &[&old]).await.unwrap();

    let print = |id: Uuid| {
        let db = &db;
        async move {
            let mut conn = db.app().await;
            let req = db.act_as(&mut conn, finance).await;
            let kind = receipts::print(&req, id).await.unwrap();
            req.commit().await.unwrap();
            kind
        }
    };
    assert_eq!(print(fresh).await, PrintKind::Original);
    assert_eq!(print(fresh).await, PrintKind::Copy);
    assert_eq!(print(old).await, PrintKind::Copy);
    // The seeded receipt already has its original.
    assert_eq!(print(sidr.receipt).await, PrintKind::Copy);
    let originals: i64 = db.owner.query_one("SELECT count(*) FROM receipt_prints WHERE kind = 'original' AND school_id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(originals, 2, "the seed's and the fresh receipt's");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_race_for_the_original_has_one_winner() {
    let Some(Setup { db, sidr, finance, .. }) = setup().await else { return };
    let (_, id, _) = record(&db, finance, payment(sidr.payer, 100_000, vec![])).await;
    let one = || async {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        let kind = receipts::print(&req, id).await.unwrap();
        req.commit().await.unwrap();
        kind
    };
    let (a, b) = tokio::join!(one(), one());
    let mut kinds = [a == PrintKind::Original, b == PrintKind::Original];
    kinds.sort();
    assert_eq!(kinds, [false, true]);
}

async fn can_read(db: &TestDb, membership: Uuid, receipt: Uuid) -> bool {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    receipts::receipt(&req.tx, receipt).await.unwrap().is_some()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_finance_and_the_payer_read_a_receipt() {
    let Some(Setup { db, sidr, nour, finance }) = setup().await else { return };
    // Finance and the payer.
    for m in [ids::MEMBERSHIP_SIDR_DIRECTOR, finance, sids::MEMBERSHIP_SIDR_KARIM] {
        assert!(can_read(&db, m, sidr.receipt).await, "{m}");
    }
    // The payer of the sibling, a teacher (also a parent, in her teacher context), a finance-capable
    // role without the grant, and another school's finance officer.
    let without = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "administrator", &["manage_roles"]).await;
    let nour_finance = member(&db.owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, "finance_officer", &["tuition"]).await;
    for m in [sids::MEMBERSHIP_SIDR_FATIMA, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_YUSUF, without, nour_finance] {
        assert!(!can_read(&db, m, sidr.receipt).await, "{m}");
    }
    // A guardian who may see أمين's charges is not the payer: the charges open, the receipt does not.
    db.owner
        .execute(
            "UPDATE guardian_links SET can_see_charges = true WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE],
        )
        .await
        .unwrap();
    assert!(!can_read(&db, sids::MEMBERSHIP_SIDR_FATIMA, sidr.receipt).await);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(receipts::for_payment(&req.tx, sidr.payment).await.unwrap().is_none());
    assert!(receipts::for_payer(&req.tx, sidr.payer).await.unwrap().is_empty());
    drop(req);

    // Nour's receipt is invisible to Sidr's finance, and the payer cannot print or record.
    assert!(!can_read(&db, finance, nour.receipt).await);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_KARIM).await;
    assert!(matches!(receipts::print(&req, sidr.receipt).await, Err(TuitionError::Forbidden)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn legal_identifiers_are_validated_and_frozen_into_the_receipt() {
    let Some(Setup { db, sidr, finance, .. }) = setup().await else { return };
    let ids_ok = vec![
        receipts::LegalIdentifier { label: "الرقم الجبائي".into(), value: "000123456789012".into() },
        receipts::LegalIdentifier { label: "السجل التجاري".into(), value: "16/00-1234567".into() },
    ];
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        receipts::set_legal_identifiers(&req, &ids_ok).await.unwrap();
        assert_eq!(receipts::legal_identifiers(&req.tx).await.unwrap(), ids_ok);
        req.commit().await.unwrap();
    }
    // More than five, or a blank label: refused by the table's own check.
    let six: Vec<_> = (0..6).map(|i| receipts::LegalIdentifier { label: format!("L{i}"), value: "v".into() }).collect();
    for bad in [six, vec![receipts::LegalIdentifier { label: " ".into(), value: "v".into() }]] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        let outcome = receipts::set_legal_identifiers(&req, &bad).await;
        assert!(outcome.is_err(), "{bad:?}");
    }
    // The administrator may not change them (same rule as the approval limit).
    let admin = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "administrator", &["tuition"]).await;
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, admin).await;
        assert!(matches!(receipts::set_legal_identifiers(&req, &ids_ok).await, Err(TuitionError::Forbidden)));
    }
    let (_, receipt_id, _) = record(&db, finance, payment(sidr.payer, 1_000, vec![])).await;
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, finance).await;
        receipts::set_legal_identifiers(&req, &ids_ok[..1]).await.unwrap();
        req.commit().await.unwrap();
    }
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    let r = receipts::receipt(&req.tx, receipt_id).await.unwrap().unwrap();
    assert_eq!(r.identity["legal_identifiers"].as_array().unwrap().len(), 2, "as at issue");
}

/// FR-018: the same request from two connections at once is one payment and one set of receipts, with one
/// audit row; the second waits for the first, then finds it. The numbers stay gap-free.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_repeated_request_returns_the_first_payment_and_burns_no_number() {
    let Some(Setup { db, sidr, nour, finance }) = setup().await else { return };
    let request = new_id();
    let same = |amount: i64| {
        let mut p = payment(sidr.payer, amount, vec![Allocation { charge_id: sidr.charge, amount: 60_000 }]);
        p.request_id = Some(request);
        p
    };
    let audited = || async { db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'tuition.payment.recorded'", &[]).await.unwrap().get::<_, i64>(0) };
    let mut one = db.app().await;
    let first = db.act_as(&mut one, finance).await;
    assert_eq!(writes::record_payment(&first, &same(100_000)).await.unwrap(), request);
    // The second sends the same while the first is not committed.
    let mut two = db.app().await;
    let second = db.act_as(&mut two, finance).await;
    let p = same(100_000);
    {
        let waiting = writes::record_payment(&second, &p);
        tokio::pin!(waiting);
        assert!(tokio::time::timeout(std::time::Duration::from_millis(300), &mut waiting).await.is_err(), "it waits for the payer lock");
        first.commit().await.unwrap();
        assert_eq!(waiting.await.unwrap(), request);
    }
    second.commit().await.unwrap();
    assert_eq!(audited().await, 1);

    // The rest of its credit is allocated later: the first request is still the same request.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, finance).await;
    writes::allocate(&req, request, &[Allocation { charge_id: sidr.charge, amount: 40_000 }]).await.unwrap();
    req.commit().await.unwrap();
    let (again, _, number) = record(&db, finance, same(100_000)).await;
    assert_eq!((again, number, audited().await), (request, 2, 1));

    // Other content under the same id is refused, for this payer, another one and another school.
    let nour_finance = member(&db.owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let leila_payer = db.owner.query_one("SELECT payer_guardian_id FROM charges WHERE id = $1", &[&sidr.other_charge.unwrap()]).await.unwrap().get::<_, Uuid>(0);
    let mut others = vec![(finance, same(110_000))];
    for (who, payer) in [(finance, leila_payer), (nour_finance, nour.payer)] {
        let mut p = payment(payer, 100_000, vec![]);
        p.request_id = Some(request);
        others.push((who, p));
    }
    for (who, p) in others {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, who).await;
        let refused = writes::record_payment(&req, &p).await;
        assert!(matches!(&refused, Err(TuitionError::Rule(code)) if code == "validation_failed"), "{refused:?}");
    }
    let (_, _, next) = record(&db, finance, payment(sidr.payer, 1_000, vec![])).await;
    // The first payment left 40,000 as credit when recorded, so it has two receipts: 2 and 3.
    assert_eq!(next, 4, "no number burned by a repeat or a refusal");
}
