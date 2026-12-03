//! Immutability of the 004 history (feature 004 T011; research R17, quickstart V28; constitution "never
//! rewrite history").
//!
//! Run as `manbitna_app` through a request: a submitted mark, a correction, a decision's identity, an
//! assignment's identity, a submitted register and an already-set contact outcome cannot be updated or
//! deleted, whoever asks (the director is the strongest actor in the cast). The only deletion of the feature is
//! `app.purge_register_syncs()`, for a school's system job.

use access_tests::attendance::{School004, Who, act_as, seed_both_schools, start};
use access_tests::{TestDb, new_id, sqlstate};
use db::tokio_postgres::types::ToSql;
use seed::ids;
use uuid::Uuid;

type Param<'a> = &'a (dyn ToSql + Sync);

/// Runs one statement as `who` in its own request (an error aborts the transaction) and returns the SQLSTATE
/// of its failure, or `None` with the number of rows it changed.
async fn attempt(db: &TestDb, who: Who, sql: &str, params: &[Param<'_>]) -> Result<u64, String> {
    let mut app = db.app().await;
    let request = act_as(db, &mut app, who).await;
    match request.tx.execute(sql, params).await {
        Ok(n) => Ok(n),
        Err(e) => Err(sqlstate(&e).unwrap_or_default()),
    }
}

/// The statement is refused by a guard or by a missing privilege (42501), or by a check of the history (23514).
async fn refused(db: &TestDb, who: Who, what: &str, sql: &str, params: &[Param<'_>]) {
    match attempt(db, who, sql, params).await {
        Err(code) => assert!(code == "42501" || code == "23514", "{what}: unexpected SQLSTATE {code}"),
        Ok(n) => panic!("{what}: {n} row(s) changed"),
    }
}

async fn setup() -> Option<(TestDb, School004)> {
    let db = start().await?;
    let (sidr, _) = seed_both_schools(&db.owner).await;
    Some((db, sidr))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_submitted_mark_and_a_correction_are_never_updated_or_deleted() {
    let Some((db, s)) = setup().await else { return };
    let school = ids::SIDR;
    for who in [Who::Director, Who::Coordinator, Who::Amina] {
        refused(&db, who, "update a submitted mark", "UPDATE attendance_marks SET mark = 'absent' WHERE school_id = $1 AND id = $2", &[&school, &s.mark]).await;
        refused(&db, who, "clear a submitted mark's batch", "UPDATE attendance_marks SET batch_id = $3 WHERE school_id = $1 AND id = $2", &[&school, &s.mark, &new_id()]).await;
        refused(&db, who, "delete a submitted mark", "DELETE FROM attendance_marks WHERE school_id = $1 AND id = $2", &[&school, &s.mark]).await;
        refused(&db, who, "rewrite a correction's reason", "UPDATE attendance_corrections SET reason = 'سبب آخر' WHERE school_id = $1 AND id = $2", &[&school, &s.correction]).await;
        refused(&db, who, "rewrite a correction's mark", "UPDATE attendance_corrections SET to_mark = 'absent' WHERE school_id = $1 AND id = $2", &[&school, &s.correction]).await;
        refused(&db, who, "delete a correction", "DELETE FROM attendance_corrections WHERE school_id = $1 AND id = $2", &[&school, &s.correction]).await;
    }
    // Neither the row nor its value moved, and a later mark of the effective view is still the correction's.
    let (mark, to): (String, String) = {
        let m: String = db.owner.query_one("SELECT mark::text FROM attendance_marks WHERE id = $1", &[&s.mark]).await.unwrap().get(0);
        let c: String = db.owner.query_one("SELECT to_mark::text FROM attendance_corrections WHERE id = $1", &[&s.correction]).await.unwrap().get(0);
        (m, c)
    };
    assert_eq!((mark.as_str(), to.as_str()), ("present", "late"));
    // The owner is bound by the same guards (the trigger, not only the grants): only the maintenance bypass
    // of feature 010 lifts them, and that is tested in `school_maintenance`.
    let err = db.owner.execute("UPDATE attendance_marks SET mark = 'absent' WHERE id = $1", &[&s.mark]).await.expect_err("owner update");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    let err = db.owner.execute("DELETE FROM attendance_corrections WHERE id = $1", &[&s.correction]).await.expect_err("owner delete");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_submitted_register_keeps_its_status_and_submission() {
    let Some((db, s)) = setup().await else { return };
    let school = ids::SIDR;
    refused(&db, Who::Director, "reopen a submitted register", "UPDATE registers SET status = 'in_progress' WHERE school_id = $1 AND id = $2", &[&school, &s.register]).await;
    refused(&db, Who::Director, "change who submitted", "UPDATE registers SET submitted_by = $3 WHERE school_id = $1 AND id = $2", &[&school, &s.register, &ids::MEMBERSHIP_SIDR_YUSUF]).await;
    refused(&db, Who::Director, "change when it was submitted", "UPDATE registers SET submitted_at = now() + interval '1 day' WHERE school_id = $1 AND id = $2", &[&school, &s.register]).await;
    refused(&db, Who::Director, "undo a release", "UPDATE registers SET released_at = NULL, release_kind = NULL WHERE school_id = $1 AND id = $2", &[&school, &s.register]).await;
    refused(&db, Who::Director, "delete a register", "DELETE FROM registers WHERE school_id = $1 AND id = $2", &[&school, &s.register]).await;
    let status: String = db.owner.query_one("SELECT status::text FROM registers WHERE id = $1", &[&s.register]).await.unwrap().get(0);
    assert_eq!(status, "submitted");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_decision_and_an_assignment_keep_their_identity_and_are_never_deleted() {
    let Some((db, s)) = setup().await else { return };
    let school = ids::SIDR;
    for who in [Who::Director, Who::Coordinator] {
        refused(&db, who, "change a decision's kind", "UPDATE cover_decisions SET kind = 'cancelled' WHERE school_id = $1 AND id = $2", &[&school, &s.decision]).await;
        refused(&db, who, "change a decision's session", "UPDATE cover_decisions SET session_id = $3 WHERE school_id = $1 AND id = $2", &[&school, &s.decision, &s.rows.taught_session]).await;
        refused(&db, who, "delete a decision", "DELETE FROM cover_decisions WHERE school_id = $1 AND id = $2", &[&school, &s.decision]).await;
        refused(
            &db,
            who,
            "change an assignment's substitute",
            "UPDATE cover_assignments SET substitute_staff_id = $3 WHERE school_id = $1 AND id = $2",
            &[&school, &s.assignment, &s.rows.staff],
        )
        .await;
        refused(&db, who, "change an assignment's session", "UPDATE cover_assignments SET session_id = $3 WHERE school_id = $1 AND id = $2", &[&school, &s.assignment, &s.rows.taught_session]).await;
        refused(&db, who, "delete an assignment", "DELETE FROM cover_assignments WHERE school_id = $1 AND id = $2", &[&school, &s.assignment]).await;
    }
    // The only change a decision allows is its supersession, once; the only one of an assignment is its end,
    // with a cause, once.
    let ended = attempt(
        &db,
        Who::Director,
        "UPDATE cover_assignments SET ended_at = now(), ended_by = $3, ended_cause = 'replaced' WHERE school_id = $1 AND id = $2",
        &[&school, &s.assignment, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await;
    assert_eq!(ended, Ok(1), "the end of an assignment is the one change it allows");
    let substitute: Uuid = db.owner.query_one("SELECT substitute_staff_id FROM cover_assignments WHERE id = $1", &[&s.assignment]).await.unwrap().get(0);
    assert_eq!(substitute, s.substitute);
    let kind: String = db.owner.query_one("SELECT kind::text FROM cover_decisions WHERE id = $1", &[&s.decision]).await.unwrap().get(0);
    assert_eq!(kind, "assigned");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_contact_outcome_is_set_once_and_the_attempt_is_never_deleted() {
    let Some((db, s)) = setup().await else { return };
    let school = ids::SIDR;
    let who = Who::Director;
    refused(&db, who, "delete an attempt", "DELETE FROM family_contact_attempts WHERE school_id = $1 AND id = $2", &[&school, &s.contact_attempt]).await;
    refused(&db, who, "change who called", "UPDATE family_contact_attempts SET started_by = $3 WHERE school_id = $1 AND id = $2", &[&school, &s.contact_attempt, &ids::MEMBERSHIP_SIDR_YUSUF]).await;
    // The first outcome is accepted.
    let set = attempt(
        &db,
        who,
        "UPDATE family_contact_attempts SET outcome = 'no_answer', outcome_by = $3, outcome_at = now() WHERE school_id = $1 AND id = $2",
        &[&school, &s.contact_attempt, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await;
    assert_eq!(set, Ok(1));
    // Committed by the harness' own transaction? The request above rolled back on drop: set it as the owner to
    // test the second write against a stored outcome.
    db.owner
        .execute(
            "UPDATE family_contact_attempts SET outcome = 'no_answer', outcome_by = $2, outcome_at = now() WHERE id = $1",
            &[&s.contact_attempt, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect("the first outcome");
    refused(
        &db,
        who,
        "rewrite a stored outcome",
        "UPDATE family_contact_attempts SET outcome = 'reached', outcome_by = $3, outcome_at = now() WHERE school_id = $1 AND id = $2",
        &[&school, &s.contact_attempt, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await;
    refused(&db, who, "edit the note of a stored outcome", "UPDATE family_contact_attempts SET note = 'تعديل' WHERE school_id = $1 AND id = $2", &[&school, &s.contact_attempt]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_the_only_deletion_is_the_receipt_purge_of_a_system_job() {
    let Some((db, s)) = setup().await else { return };
    let school = ids::SIDR;
    // No member may call it, and the application role has no DELETE on the receipts.
    refused(&db, Who::Director, "delete a receipt", "DELETE FROM register_syncs WHERE school_id = $1 AND batch_id = $2", &[&school, &s.batch]).await;
    {
        let mut app = db.app().await;
        let request = act_as(&db, &mut app, Who::Director).await;
        let err = request.tx.query_one("SELECT app.purge_register_syncs()", &[]).await.expect_err("a member purges");
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    }
    // No other function of the feature deletes: no table has DELETE for the application role (see the
    // isolation suite) and the purge is the one function whose body deletes.
    let deleting: Vec<String> = db
        .owner
        .query(
            "SELECT p.proname::text FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND p.prosecdef AND p.prosrc ~* '\\mdelete\\s+from\\s+(public\\.)?(register_syncs|attendance_|cover_|teacher_absences|registers|family_contact)' \
              ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    // A demo database also has the function that strips a copy of the registers of sessions still to come
    // (migrations/demo/D004, feature 012): private, never granted, and only ever run on a fresh copy.
    let expected: &[&str] = if db.is_demo() { &["demo_trim_copy", "purge_register_syncs"] } else { &["purge_register_syncs"] };
    assert_eq!(deleting, expected, "only app.purge_register_syncs() deletes a row of the 004 tables");
}
