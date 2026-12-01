//! The audit trail of an import (feature 002 T070; quickstart V19; constitution IV): `import.started`,
//! `import.confirmed`, `import.completed` and `import.cancelled` carry counts in `changes`; every
//! record an import creates also gets `student.created` and `guardian.created` events carrying the
//! `import_batch_id`; no number or email appears in clear text.

use access_tests::TestDb;
use access_tests::imports::{apply_all, cancel, confirm, decide, row, sample_rows, upload};
use domain::import::DateFormat;
use seed::ids;
use serde_json::Value;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

async fn events(db: &TestDb, action: &str, batch: Uuid) -> Vec<(String, Uuid, Option<Uuid>, String, Value)> {
    db.owner
        .query(
            "SELECT entity_type, entity_id, actor_membership_id, actor_kind::text, changes FROM audit_events \
              WHERE action = $1 AND (entity_id = $2::text::uuid OR changes->>'import_batch_id' = $2) ORDER BY occurred_at, id",
            &[&action, &batch.to_string()],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_batch_events_carry_the_actor_and_the_counts() {
    let Some(db) = TestDb::start().await else { return };
    let batch = upload(&db, DIRECTOR, &sample_rows(), DateFormat::Auto, true).await;
    decide(&db, DIRECTOR, batch, &[(4, "create"), (6, "skip"), (8, "skip")]).await.unwrap();
    confirm(&db, DIRECTOR, batch, true).await.unwrap();
    apply_all(&db, DIRECTOR, batch).await;

    let started = events(&db, "import.started", batch).await;
    assert_eq!(started.len(), 1);
    assert_eq!((started[0].0.as_str(), started[0].1, started[0].2, started[0].3.as_str()), ("import_batch", batch, Some(DIRECTOR), "user"));
    assert_eq!(started[0].4["rows_expected"][1], 12);
    assert_eq!(started[0].4["source_format"][1], "csv");

    let confirmed = events(&db, "import.confirmed", batch).await;
    assert_eq!(confirmed.len(), 1);
    assert_eq!(confirmed[0].2, Some(DIRECTOR));
    let c = &confirmed[0].4;
    assert_eq!((c["rows_to_create"][1].as_i64(), c["rows_to_skip"][1].as_i64(), c["rows_error"][1].as_i64()), (Some(9), Some(3), Some(1)));
    assert_eq!(c["skip_errors"][1], true);

    let completed = events(&db, "import.completed", batch).await;
    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].2, Some(DIRECTOR));
    let c = &completed[0].4;
    assert_eq!(
        (c["students_created"][1].as_i64(), c["guardians_created"][1].as_i64(), c["guardians_linked"][1].as_i64(), c["links_created"][1].as_i64(), c["rows_skipped"][1].as_i64()),
        (Some(9), Some(10), Some(1), Some(11), Some(3))
    );

    // A cancelled batch is recorded too.
    let second = upload(&db, DIRECTOR, &[row(2, "طالب ملغى", "2014-01-01", "ذكر", &[("ولي", "أب", "")])], DateFormat::Auto, true).await;
    cancel(&db, DIRECTOR, second).await.unwrap();
    let cancelled = events(&db, "import.cancelled", second).await;
    assert_eq!(cancelled.len(), 1);
    assert_eq!((cancelled[0].2, cancelled[0].4["status"][1].as_str()), (Some(DIRECTOR), Some("cancelled")));
    assert_eq!(cancelled[0].4["status"][0], "analysed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_record_an_import_creates_has_its_own_event_with_the_batch_id_and_no_contact_data() {
    let Some(db) = TestDb::start().await else { return };
    let batch = upload(&db, DIRECTOR, &sample_rows(), DateFormat::Auto, true).await;
    decide(&db, DIRECTOR, batch, &[(4, "create"), (6, "skip"), (8, "skip")]).await.unwrap();
    confirm(&db, DIRECTOR, batch, true).await.unwrap();
    apply_all(&db, DIRECTOR, batch).await;

    for (action, expected) in [("student.created", 9), ("guardian.created", 10), ("guardian_link.created", 11), ("contact_number.added", 9)] {
        let found = events(&db, action, batch).await;
        assert_eq!(found.len(), expected, "{action}");
        assert!(found.iter().all(|e| e.2 == Some(DIRECTOR) && e.3 == "user"), "{action}: the actor is the importer");
    }
    // The student event names the school ID and the status; ids of the created rows match.
    let student_events: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events a JOIN import_rows r ON r.student_id = a.entity_id \
              WHERE a.action = 'student.created' AND r.batch_id = $1 AND a.changes->'status'->>1 = 'enrolled'",
            &[&batch],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(student_events, 9);

    // No number or email in clear text anywhere in the school's trail (V19).
    let leaks: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE school_id = $1 AND (changes::text ~ '\\+[0-9]{8,}' OR changes::text ~ '[^ ]@[^ ]' \
                OR changes::text ~ '0555[0-9 ]{6,}')",
            &[&ids::SIDR],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(leaks, 0);
    // A number is audited as its last four digits.
    let number: String = db
        .owner
        .query_one("SELECT changes->'number'->>1 FROM audit_events WHERE action = 'contact_number.added' AND changes->>'import_batch_id' = $1 LIMIT 1", &[&batch.to_string()])
        .await
        .unwrap()
        .get(0);
    assert!(number.starts_with('…') && number.chars().count() == 5, "{number}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_possible_duplicate_created_by_decision_is_recorded_as_resolved_with_its_fixed_reason() {
    let Some(db) = TestDb::start().await else { return };
    let batch = upload(&db, DIRECTOR, &[row(2, "نور الدين", "2014-09-09", "ذكر", &[("ولي نور", "أب", "")])], DateFormat::Auto, true).await;
    decide(&db, DIRECTOR, batch, &[(2, "create")]).await.unwrap();
    confirm(&db, DIRECTOR, batch, false).await.unwrap();
    apply_all(&db, DIRECTOR, batch).await;
    let found: Vec<(Option<String>, Value)> = db
        .owner
        .query(
            "SELECT reason, changes FROM audit_events WHERE action = 'duplicate.resolved' AND changes->>'import_batch_id' = $1",
            &[&batch.to_string()],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert_eq!(found.len(), 2, "one pair per match");
    assert!(found.iter().all(|(reason, c)| reason.as_deref() == Some("confirmed_distinct_at_import") && c["status"][1] == "distinct"));
}
