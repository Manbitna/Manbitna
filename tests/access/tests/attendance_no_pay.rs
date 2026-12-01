//! Evidence-only invariant (feature 004 US1 T044; FR-003; research R15; quickstart V30):
//! No 004 migration references any pay/tuition table, and no 004 view exposes money/amount columns.

use access_tests::attendance::start;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_no_pay_migration_and_views_stay_evidence_only() {
    // 1. Static check on executable SQL of 004 migration (excluding `--` comments).
    let sql = include_str!("../../../migrations/0028_attendance_and_cover.sql");
    let executable: String = sql
        .lines()
        .map(|l| l.split("--").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();
    for forbidden in [
        "salary", "payroll", "tuition", "charge", "invoice", "payment",
        "pay_record", "amount_cents", "minor_unit", "ledger",
    ] {
        assert!(
            !executable.contains(forbidden),
            "004 migration SQL must not reference pay/tuition term `{forbidden}` (FR-003)"
        );
    }

    // 2. Runtime check on the 007 evidence views' columns.
    let Some(db) = start().await else { return };
    for view in ["absence_evidence_v", "cover_given_v"] {
        let cols: Vec<String> = db
            .owner
            .query(
                "SELECT column_name FROM information_schema.columns \
                  WHERE table_schema = 'public' AND table_name = $1",
                &[&view],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert!(!cols.is_empty(), "view `{view}` must exist");
        for col in &cols {
            let c = col.to_ascii_lowercase();
            for bad in ["pay", "salary", "amount", "fee", "tuition", "money", "currency", "deduction"] {
                assert!(!c.contains(bad), "view `{view}` exposes non-evidence column `{col}`");
            }
        }
    }
}
