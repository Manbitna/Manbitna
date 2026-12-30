//! Tuition isolation and the relationship matrix (feature 006 T011; research R8; FR-012, FR-013,
//! FR-016, FR-017; constitution II and III).
//!
//! Row-level security alone decides what each membership reads of the seven 006 tables: finance with
//! the `tuition` grant reads the school's ledger, a payer reads the charges and payments assigned to
//! them, a guardian with `can_see_charges` reads that child's charges (never the payer's payments),
//! and everybody else reads nothing. The other school is invisible and its ids are unknown.

use access_tests::TestDb;
use access_tests::tuition::{Ledger, TUITION_TABLES, member, seed_both_schools};
use db::context::Request;
use db::tuition::{TuitionError, reads, writes};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

async fn count(req: &Request<'_>, table: &str) -> i64 {
    req.tx.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0)
}

async fn ids_of(req: &Request<'_>, table: &str) -> Vec<Uuid> {
    let mut list: Vec<Uuid> =
        req.tx.query(&format!("SELECT id FROM {table}"), &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
    list.sort();
    list
}

fn sorted(mut v: Vec<Uuid>) -> Vec<Uuid> {
    v.sort();
    v
}

/// The school-local day of Sidr, as the policies compute it.
async fn sidr_today(db: &TestDb) -> chrono::NaiveDate {
    db.owner
        .query_one("SELECT (now() AT TIME ZONE timezone)::date FROM schools WHERE id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_school_reads_nothing_and_its_ids_are_unknown() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _nour) = seed_both_schools(&db.owner).await;
    let nour_finance = member(&db.owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, "finance_officer", &["tuition"]).await;

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, nour_finance).await;
    for (table, key) in TUITION_TABLES {
        let foreign: i64 = req
            .tx
            .query_one(&format!("SELECT count(*) FROM {table} WHERE {key} <> $1"), &[&ids::NOUR])
            .await
            .unwrap()
            .get(0);
        assert_eq!(foreign, 0, "`{table}` shows rows of another school");
        assert!(count(&req, table).await > 0, "`{table}` should hold Nour's own seeded rows");
    }
    let today = req.actor.school.today;
    assert!(reads::balances(&req.tx, today, reads::BalanceFilter { charge: Some(sidr.charge), ..Default::default() })
        .await
        .unwrap()
        .is_empty());
    assert!(reads::account(&req.tx, today, sidr.payer).await.unwrap().is_none());
    drop(req);

    // Every write named with Sidr's ids is refused as unknown, and writes nothing.
    macro_rules! refused {
        ($req:ident => $call:expr) => {{
            let mut conn = db.app().await;
            let $req = db.act_as(&mut conn, nour_finance).await;
            let outcome = $call.await;
            assert!(
                matches!(outcome, Err(TuitionError::NotFound) | Err(TuitionError::Rule(_))),
                "{}: {outcome:?}",
                stringify!($call)
            );
        }};
    }
    refused!(req => writes::reverse_payment(&req, sidr.payment, "خطأ في الإدخال"));
    refused!(req => writes::adjust_charge(&req, sidr.charge, writes::Adjustment::Correction, 100, "تصحيح المبلغ"));
    refused!(req => writes::allocate(&req, sidr.payment, &[writes::Allocation { charge_id: sidr.charge, amount: 1 }]));
    refused!(req => writes::refund(&req, sidr.payer, 1, "cash", "إرجاع المبلغ", sidr_date()));
    refused!(req => async { reads::preview(&req.tx, sidr.schedule, sidr_date()).await.map(|_| ()) });
    refused!(req => writes::record_payment(
        &req,
        &writes::NewPayment {
            payer_id: sidr.payer,
            received_on: sidr_date(),
            method: "cash",
            reference: None,
            amount: 100,
            allocations: Vec::new(),
            replaces_id: None,
            request_id: None,
        }
    ));
    let n: i64 = db.owner.query_one("SELECT count(*) FROM payments WHERE school_id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(n, 1, "no write reached Sidr");
}

fn sidr_date() -> chrono::NaiveDate {
    access_tests::family::date(2026, 10, 1)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_functions_are_not_public_and_touch_no_pay_record() {
    let Some(db) = TestDb::start().await else { return };
    let public: Vec<String> = db
        .owner
        .query(
            "SELECT p.proname::text FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND p.proname LIKE 'tuition%' \
                AND EXISTS (SELECT FROM aclexplode(coalesce(p.proacl, acldefault('f', p.proowner))) a WHERE a.grantee = 0)",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(public.is_empty(), "executable by PUBLIC: {public:?}");
    // FR-017: tuition never writes teacher pay. The functions name only the 006 tables and audit.
    let bodies: Vec<(String, String)> = db
        .owner
        .query(
            "SELECT p.proname::text, p.prosrc FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND p.proname LIKE 'tuition%'",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert!(bodies.len() >= 13);
    for (name, body) in bodies {
        for word in ["salar", "pay_record", "pay_agreement", "teacher_pay"] {
            assert!(!body.contains(word), "`{name}` mentions `{word}`");
        }
    }
}

struct Seen {
    charges: Vec<Uuid>,
    payments: Vec<Uuid>,
    schedules: i64,
    allocations: i64,
    adjustments: i64,
    instalments: i64,
}

async fn seen(db: &TestDb, membership: Uuid) -> Seen {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    Seen {
        charges: ids_of(&req, "charges").await,
        payments: ids_of(&req, "payments").await,
        schedules: count(&req, "fee_schedules").await,
        allocations: count(&req, "payment_allocations").await,
        adjustments: count(&req, "charge_adjustments").await,
        instalments: count(&req, "charge_instalments").await,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_membership_reads_only_what_its_relationship_allows() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let Ledger { charge: amine_charge, payment: karim_payment, .. } = sidr;
    let leila_charge = sidr.other_charge.expect("Leila's charge");
    let both = sorted(vec![amine_charge, leila_charge]);

    // Finance with the grant: the whole school ledger.
    let finance = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    for m in [ids::MEMBERSHIP_SIDR_DIRECTOR, finance] {
        let s = seen(&db, m).await;
        assert_eq!(s.charges, both);
        assert_eq!(s.payments, [karim_payment]);
        assert_eq!((s.schedules, s.allocations, s.adjustments, s.instalments), (1, 1, 1, 2));
    }

    // Finance-capable roles without the grant, the teacher (also a parent, in her teacher context) and
    // a finance officer whose grant is another one: nothing (FR-016).
    let finance_without = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["salary_visibility"]).await;
    let admin_without = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "administrator", &["manage_roles"]).await;
    for m in [finance_without, admin_without, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_YUSUF] {
        let s = seen(&db, m).await;
        assert!(s.charges.is_empty() && s.payments.is_empty(), "{m}");
        assert_eq!((s.schedules, s.allocations, s.adjustments, s.instalments), (0, 0, 0, 0), "{m}");
    }
    // Amina as a guardian: her daughter has no charge, so nothing either.
    assert!(seen(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await.charges.is_empty());

    // كريم, payer of أمين: his charge, its adjustment and allocation, his payment; no schedule.
    let karim = seen(&db, sids::MEMBERSHIP_SIDR_KARIM).await;
    assert_eq!(karim.charges, [amine_charge]);
    assert_eq!(karim.payments, [karim_payment]);
    assert_eq!((karim.schedules, karim.allocations, karim.adjustments, karim.instalments), (0, 1, 1, 1));

    // فاطمة, payer of ليلى and non-payer for أمين without the flag: only ليلى's charge (the sibling
    // under another payer is invisible) and no payment.
    let fatima = seen(&db, sids::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(fatima.charges, [leila_charge]);
    assert!(fatima.payments.is_empty());
    assert_eq!(fatima.allocations, 0);

    // With `can_see_charges` for أمين: his charge and what was paid on it, never كريم's payment (FR-013).
    db.owner
        .execute(
            "UPDATE guardian_links SET can_see_charges = true WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE],
        )
        .await
        .unwrap();
    let fatima = seen(&db, sids::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(fatima.charges, both);
    assert!(fatima.payments.is_empty(), "a guardian who may see charges never sees the payer's payments");
    assert_eq!(fatima.allocations, 1);

    // The link ends today (school-local): the charge closes again at once.
    let today = sidr_today(&db).await;
    db.owner
        .execute(
            "UPDATE guardian_links SET ends_on = $3, ended_reason = 'انتهاء الرابط', ended_by = $4 \
              WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE, &today, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert_eq!(seen(&db, sids::MEMBERSHIP_SIDR_FATIMA).await.charges, [leila_charge]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_finance_writes() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    for m in [sids::MEMBERSHIP_SIDR_KARIM, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_YUSUF] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, m).await;
        let outcome = writes::record_payment(
            &req,
            &writes::NewPayment {
                payer_id: sidr.payer,
                received_on: sidr_date(),
                method: "cash",
                reference: None,
                amount: 100,
                allocations: Vec::new(),
                replaces_id: None,
                request_id: None,
            },
        )
        .await;
        assert!(matches!(outcome, Err(TuitionError::Forbidden)), "{m}: {outcome:?}");
    }
    // A direct insert past the functions meets the row-level policy.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, sids::MEMBERSHIP_SIDR_KARIM).await;
    let err = req
        .tx
        .execute(
            "INSERT INTO payments (id, school_id, payer_guardian_id, kind, received_on, method, amount, created_by) \
             VALUES (app.uuid_v7(), $1, $2, 'payment', DATE '2026-10-01', 'cash', 1, $3)",
            &[&ids::SIDR, &sidr.payer, &sids::MEMBERSHIP_SIDR_KARIM],
        )
        .await
        .unwrap_err();
    assert_eq!(access_tests::sqlstate(&err).as_deref(), Some("42501"));
}

/// FR-014: the payer search stops at the school, and a number is read only with the contact permission.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn payers_are_searched_in_their_school_and_numbers_need_the_grant() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let plain = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let contact = member(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition", "contact_visibility"]).await;
    let nour = member(&db.owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, "finance_officer", &["tuition", "contact_visibility"]).await;
    let today = sidr_today(&db).await;
    for (who, finds, phone) in [(plain, true, false), (contact, true, true), (nour, false, false)] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, who).await;
        let rows = reads::payer_rows(&req.tx, today, "أمين", 100).await.unwrap();
        let row = rows.iter().find(|r| r.id == sidr.payer);
        assert_eq!(row.is_some(), finds, "the child's name finds the payer in his school only");
        assert_eq!(row.is_some_and(|r| r.phone.is_some()), phone);
        assert_eq!(reads::phones(&req.tx, today, &[sidr.payer]).await.unwrap().len(), usize::from(phone));
    }
}
