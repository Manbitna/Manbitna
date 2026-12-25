//! 049 insurance status: one school only, students and staff only, insert-only, audited once per change.

use access_tests::seed::{self, ids};
use access_tests::TestDb;
use db::insurance::{self, Rows};
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn marks_are_tenant_scoped_insert_only_and_audited_once_per_change() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let student = seed::students::ids::STUDENT_SALMA;
    let person: Uuid = db.owner.query_one("SELECT person_id FROM students WHERE id = $1", &[&student]).await.unwrap().get(0);
    let other: Uuid = db.owner.query_one("SELECT person_id FROM students WHERE school_id <> $1 LIMIT 1", &[&ids::SIDR]).await.unwrap().get(0);
    let guardian_only: Uuid = db
        .owner
        .query_one(
            "SELECT g.person_id FROM guardians g WHERE g.school_id = $1 \
               AND NOT EXISTS (SELECT 1 FROM students s WHERE s.person_id = g.person_id) \
               AND NOT EXISTS (SELECT 1 FROM staff s WHERE s.person_id = g.person_id) LIMIT 1",
            &[&ids::SIDR],
        )
        .await
        .unwrap()
        .get(0);
    {
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        // Another school's person and a guardian-only person change nothing.
        assert_eq!(insurance::set(&req, &[person, other, guardian_only], true).await.unwrap(), 1);
        assert_eq!(insurance::set(&req, &[person], true).await.unwrap(), 0, "a repeat writes nothing");
        assert!(insurance::statuses(&req.tx, Rows::Students, &[student]).await.unwrap()[&student].insured);
        assert!(insurance::statuses(&req.tx, Rows::Persons, &[other, guardian_only]).await.unwrap().is_empty());
        assert_eq!(insurance::set(&req, &[person], false).await.unwrap(), 1);
        assert!(!insurance::statuses(&req.tx, Rows::Students, &[student]).await.unwrap()[&student].insured, "the latest mark wins");
        req.commit().await.unwrap();
    }
    let count = async |sql: &str| -> i64 { db.owner.query_one(sql, &[]).await.unwrap().get(0) };
    assert_eq!(count("SELECT count(*) FROM audit_events WHERE action = 'insurance.set'").await, 2);
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(req.tx.execute("UPDATE insurance_marks SET insured = true", &[]).await.is_err(), "insert-only");
}
