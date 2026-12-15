//! Rows of the tuition ledger for the 006 suites (specs/006-family-tuition, tasks T010 to T012).
//!
//! The fixtures of `tools/seed` do not hold tuition rows: [`seed_both_schools`] writes a small ledger
//! into Sidr and Nour as the owner, so the structural and isolation suites see rows of both schools in
//! every 006 table. The Sidr rows follow the Benali family of the 002 fixtures: كريم pays for أمين,
//! فاطمة pays for ليلى and is a non-payer for أمين. Everything is invented.

use seed::ids;
use seed::students::ids as sids;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::new_id;

/// The tenant tables of feature 006. Not in [`crate::TENANT_TABLES`], whose fixtures every suite
/// relies on: the structural suites chain this list, and [`seed_both_schools`] fills it.
pub const TUITION_TABLES: [(&str, &str); 10] = [
    ("tuition_settings", "school_id"),
    ("fee_schedules", "school_id"),
    ("charges", "school_id"),
    ("charge_instalments", "school_id"),
    ("charge_adjustments", "school_id"),
    ("payments", "school_id"),
    ("payment_allocations", "school_id"),
    ("receipts", "school_id"),
    ("receipt_lines", "school_id"),
    ("receipt_prints", "school_id"),
];

/// The ids of one school's seeded ledger.
#[derive(Clone, Copy, Debug)]
pub struct Ledger {
    pub school: Uuid,
    pub schedule: Uuid,
    /// The first charge: 12,000 with a 2,000 discount, 4,000 allocated from `payment`.
    pub charge: Uuid,
    pub student: Uuid,
    pub payer: Uuid,
    pub payment: Uuid,
    /// The receipt of `payment` (number 1 in its school), with one line and one print.
    pub receipt: Uuid,
    /// Sidr only: ليلى's charge, payer فاطمة (the sibling under another payer).
    pub other_charge: Option<Uuid>,
}

async fn programme_of(owner: &Client, school: Uuid) -> Uuid {
    owner
        .query_one("SELECT id FROM programmes WHERE school_id = $1 ORDER BY id LIMIT 1", &[&school])
        .await
        .expect("a fixture programme")
        .get(0)
}

async fn payer_of(owner: &Client, student: Uuid) -> Uuid {
    owner
        .query_one(
            "SELECT guardian_id FROM guardian_links WHERE student_id = $1 AND is_payer ORDER BY priority LIMIT 1",
            &[&student],
        )
        .await
        .expect("a fixture payer")
        .get(0)
}

/// Inserts one charge with a single instalment, as the owner.
pub async fn insert_charge(
    owner: &Client,
    school: Uuid,
    student: Uuid,
    payer: Uuid,
    amount: i64,
    due_on: chrono::NaiveDate,
    created_by: Uuid,
) -> Uuid {
    let charge = new_id();
    owner
        .execute(
            "INSERT INTO charges (id, school_id, student_id, payer_guardian_id, kind, description, period_month, amount, created_by) \
             VALUES ($1, $2, $3, $4, 'tuition', 'رسوم شهر سبتمبر', date_trunc('month', $5::date)::date, $6, $7)",
            &[&charge, &school, &student, &payer, &due_on, &amount, &created_by],
        )
        .await
        .expect("insert charge");
    owner
        .execute(
            "INSERT INTO charge_instalments (id, school_id, charge_id, seq, amount, due_on) VALUES ($1, $2, $3, 1, $4, $5)",
            &[&new_id(), &school, &charge, &amount, &due_on],
        )
        .await
        .expect("insert instalment");
    charge
}

async fn seed_school(owner: &Client, school: Uuid, director: Uuid, student: Uuid, other_student: Option<Uuid>) -> Ledger {
    let schedule = new_id();
    let programme = programme_of(owner, school).await;
    owner
        .execute(
            "INSERT INTO fee_schedules (id, school_id, name, amount, due_day, programme_id, created_by) \
             VALUES ($1, $2, 'الرسوم الشهرية', 1200000, 5, $3, $4)",
            &[&schedule, &school, &programme, &director],
        )
        .await
        .expect("insert fee schedule");
    let payer = payer_of(owner, student).await;
    let due = crate::family::date(2026, 9, 5);
    let charge = insert_charge(owner, school, student, payer, 1_200_000, due, director).await;
    owner
        .execute(
            "INSERT INTO charge_adjustments (id, school_id, charge_id, kind, amount, reason, approved_by, approver_role) \
             VALUES ($1, $2, $3, 'discount', -200000, 'تخفيض الإخوة', $4, 'director')",
            &[&new_id(), &school, &charge, &director],
        )
        .await
        .expect("insert adjustment");
    let payment = new_id();
    owner
        .execute(
            "INSERT INTO payments (id, school_id, payer_guardian_id, kind, received_on, method, amount, created_by) \
             VALUES ($1, $2, $3, 'payment', DATE '2026-09-10', 'cash', 400000, $4)",
            &[&payment, &school, &payer, &director],
        )
        .await
        .expect("insert payment");
    let allocation = new_id();
    owner
        .execute(
            "INSERT INTO payment_allocations (id, school_id, payment_id, charge_id, amount, created_by) \
             VALUES ($1, $2, $3, $4, 400000, $5)",
            &[&allocation, &school, &payment, &charge, &director],
        )
        .await
        .expect("insert allocation");
    // The owner inserts the receipt rows the way app.tuition_record_payment would have.
    let receipt = new_id();
    owner
        .execute(
            "INSERT INTO receipts (id, school_id, payment_id, number, payer_name, credit_amount, identity, issued_by) \
             VALUES ($1, $2, $3, 1, 'كريم بن علي', 0, app.tuition_receipt_identity($2), $4)",
            &[&receipt, &school, &payment, &director],
        )
        .await
        .expect("insert receipt");
    owner
        .execute(
            "INSERT INTO receipt_lines (id, school_id, receipt_id, seq, allocation_id, student_name, group_name) \
             VALUES ($1, $2, $3, 1, $4, 'أمين', 'البراعم 2')",
            &[&new_id(), &school, &receipt, &allocation],
        )
        .await
        .expect("insert receipt line");
    owner
        .execute(
            "INSERT INTO receipt_prints (id, school_id, receipt_id, kind, printed_by) VALUES ($1, $2, $3, 'original', $4)",
            &[&new_id(), &school, &receipt, &director],
        )
        .await
        .expect("insert receipt print");
    let other_charge = match other_student {
        Some(other) => {
            let other_payer = payer_of(owner, other).await;
            Some(insert_charge(owner, school, other, other_payer, 1_200_000, due, director).await)
        }
        None => None,
    };
    Ledger { school, schedule, charge, student, payer, payment, receipt, other_charge }
}

/// Writes a small ledger into both fixture schools, as the owner.
pub async fn seed_both_schools(owner: &Client) -> (Ledger, Ledger) {
    let sidr = seed_school(owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, sids::STUDENT_AMINE, Some(sids::STUDENT_LEILA)).await;
    let nour = seed_school(owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, sids::STUDENT_NOUR_FIRST, None).await;
    (sidr, nour)
}

/// A membership of `role` in `school` with its own account and person, holding `grants`, created as
/// the owner (the fixtures have no finance officer). Returns the membership id.
pub async fn member(owner: &Client, school: Uuid, granted_by: Uuid, role: &str, grants: &[&str]) -> Uuid {
    let person = new_id();
    let account = new_id();
    let membership = new_id();
    let email = format!("{role}-{}@example.test", &membership.simple().to_string()[..8]);
    db::persons::insert_person(
        owner,
        school,
        &db::persons::NewPerson { id: person, name_ar: Some("موظف المالية"), name_latin: Some("Finance Desk"), email: Some(&email) },
    )
    .await
    .expect("insert person");
    owner.execute("INSERT INTO accounts (id, email) VALUES ($1, $2)", &[&account, &email]).await.expect("insert account");
    owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, 'active', DATE '2025-09-01', $6)",
            &[&membership, &school, &person, &account, &role, &granted_by],
        )
        .await
        .expect("insert membership");
    for grant in grants {
        owner
            .execute(
                "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
                 VALUES (app.uuid_v7(), $1, $2, $3::text::permission, $4, 'test')",
                &[&school, &membership, grant, &granted_by],
            )
            .await
            .expect("insert grant");
    }
    membership
}
