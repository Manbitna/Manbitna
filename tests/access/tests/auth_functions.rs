//! The entry functions of migration 0008 (feature 001 T090): single sign-out, the daily sign-in
//! code purge, and the operator-or-system usage functions, through the `crates/db` wrappers.

use access_tests::{TestDb, new_id, new_token_hash, sqlstate};
use chrono::NaiveDate;
use db::auth::{purge_sign_in_codes, sign_out};
use db::context::{begin_job, begin_request};
use db::usage::{Usage, record_usage, usage_summary};
use seed::ids;

fn day(offset: u64) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 30).unwrap() + chrono::Days::new(offset)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_out_ends_only_that_session() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let phone = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let laptop = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;

    // No request context is needed: the token is the proof.
    assert!(sign_out(&app, &phone).await.unwrap());
    assert!(begin_request(&mut app, &phone, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_none());
    assert!(
        begin_request(&mut app, &laptop, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_some(),
        "the other session of the same account stays signed in"
    );

    let row = db
        .owner
        .query_one(
            "SELECT revoked_reason, revoked_at IS NOT NULL FROM auth_sessions WHERE token_hash = $1",
            &[&phone],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, Option<String>>(0).as_deref(), Some("sign out"));
    assert!(row.get::<_, bool>(1));
    let untouched: i64 = db
        .owner
        .query_one("SELECT count(*) FROM auth_sessions WHERE token_hash = $1 AND revoked_at IS NULL", &[&laptop])
        .await
        .unwrap()
        .get(0);
    assert_eq!(untouched, 1);

    // Idempotent, and an unknown token does nothing.
    assert!(!sign_out(&app, &phone).await.unwrap(), "already signed out");
    assert!(!sign_out(&app, &new_token_hash()).await.unwrap(), "unknown token");
    // A reason already recorded by "sign out all" is not overwritten.
    let other = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    db.owner
        .execute("UPDATE auth_sessions SET revoked_at = now(), revoked_reason = 'sign out all' WHERE token_hash = $1", &[&other])
        .await
        .unwrap();
    assert!(!sign_out(&app, &other).await.unwrap());
    let reason: String = db
        .owner
        .query_one("SELECT revoked_reason FROM auth_sessions WHERE token_hash = $1", &[&other])
        .await
        .unwrap()
        .get(0);
    assert_eq!(reason, "sign out all");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn old_sign_in_codes_are_purged() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    for (label, age) in [("old", "25 hours"), ("older", "3 days"), ("recent", "23 hours"), ("fresh", "0 minutes")] {
        db.owner
            .execute(
                &format!(
                    "INSERT INTO sign_in_codes (id, email, code_hmac, created_at, expires_at) \
                     VALUES (app.uuid_v7(), $1, $2, now() - interval '{age}', now() - interval '{age}' + interval '10 minutes')"
                ),
                &[&format!("{label}@example.test"), &vec![1u8; 32]],
            )
            .await
            .unwrap();
    }
    assert_eq!(purge_sign_in_codes(&app).await.unwrap(), 2);
    let left: Vec<String> = db
        .owner
        .query("SELECT email::text FROM sign_in_codes ORDER BY 1", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(left, vec!["fresh@example.test", "recent@example.test"]);
    assert_eq!(purge_sign_in_codes(&app).await.unwrap(), 0, "nothing more to remove");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn usage_is_for_system_jobs_and_operators_only() {
    let Some(db) = TestDb::start().await else { return };

    // No context.
    let app = db.app().await;
    let err = record_usage(&app, day(0), "worker_requests", 1).await.expect_err("no context");
    assert!(err.to_string().contains("42501"), "{err}");
    let err = usage_summary(&app, day(0), day(1)).await.expect_err("no context");
    assert!(err.to_string().contains("42501"), "{err}");

    // A member of a school, even a director, and even with the actor kind forged.
    for membership in [ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER] {
        for forged in [false, true] {
            let mut app = db.app().await;
            let request = db.act_as(&mut app, membership).await;
            if forged {
                request.tx.execute("SELECT set_config('app.actor_kind', 'system', true)", &[]).await.unwrap();
                request.tx.execute("SELECT set_config('app.role', 'system', true)", &[]).await.unwrap();
            }
            let err = record_usage(&request.tx, day(0), "worker_requests", 1).await.expect_err("a member");
            assert!(err.to_string().contains("42501"), "{err}");
            drop(request);
            let mut app = db.app().await;
            let request = db.act_as(&mut app, membership).await;
            if forged {
                request.tx.execute("SELECT set_config('app.actor_kind', 'operator', true)", &[]).await.unwrap();
            }
            let err = usage_summary(&request.tx, day(0), day(1)).await.expect_err("a member");
            assert!(err.to_string().contains("42501"), "{err}");
        }
    }
    let rows: i64 = db.owner.query_one("SELECT count(*) FROM usage_daily", &[]).await.unwrap().get(0);
    assert_eq!(rows, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_system_job_records_and_reads_usage() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;

    let job = begin_job(&mut app, ids::SIDR, new_id()).await.unwrap();
    record_usage(&job.tx, day(0), "worker_requests", 100).await.unwrap();
    record_usage(&job.tx, day(0), "worker_requests", 150).await.unwrap();
    record_usage(&job.tx, day(0), "emails_sent", 7).await.unwrap();
    record_usage(&job.tx, day(1), "queue_ops", 3).await.unwrap();
    job.commit().await.unwrap();

    let job = begin_job(&mut app, ids::NOUR, new_id()).await.unwrap();
    let all = usage_summary(&job.tx, day(0), day(2)).await.unwrap();
    assert_eq!(
        all,
        vec![
            Usage { day: day(0), metric: "emails_sent".into(), value: 7 },
            Usage { day: day(0), metric: "worker_requests".into(), value: 150 },
            Usage { day: day(1), metric: "queue_ops".into(), value: 3 },
        ],
        "a second record replaces the first; platform figures read the same from any school's job"
    );
    // [from, to) is half-open.
    assert_eq!(usage_summary(&job.tx, day(0), day(1)).await.unwrap().len(), 2);
    assert!(usage_summary(&job.tx, day(2), day(9)).await.unwrap().is_empty());
    assert!(usage_summary(&job.tx, day(1), day(0)).await.unwrap().is_empty());
    drop(job);

    // The CHECK constraints still hold (the wrapper refuses an unknown metric first, so go raw).
    let err = record_usage(&app, day(0), "carrier_pigeons", 1).await.expect_err("unknown metric");
    assert!(err.to_string().contains("unknown usage metric"), "{err}");
    for (metric, value) in [("carrier_pigeons", 1i64), ("emails_sent", -1)] {
        let job = begin_job(&mut app, ids::SIDR, new_id()).await.unwrap();
        let err = job
            .tx
            .query("SELECT app.record_usage($1, $2, $3)", &[&day(0), &metric, &value])
            .await
            .expect_err("constraint");
        assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{metric} {value}: {err}");
    }

    // The table itself stays out of reach.
    let job = begin_job(&mut app, ids::SIDR, new_id()).await.unwrap();
    let err = job.tx.query("SELECT * FROM usage_daily", &[]).await.expect_err("no grant");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_operator_under_a_support_grant_reads_usage() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let job = begin_job(&mut app, ids::SIDR, new_id()).await.unwrap();
    record_usage(&job.tx, day(0), "hyperdrive_queries", 4200).await.unwrap();
    job.commit().await.unwrap();

    let token = new_token_hash();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
            &[&ids::ACCOUNT_OPERATOR, &token],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES ($1, $2, $3, 'usage review', $4, now() - interval '1 minute', now() + interval '1 hour')",
            &[&new_id(), &ids::SIDR, &ids::ACCOUNT_OPERATOR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();

    let tx = app.transaction().await.unwrap();
    let opened = tx
        .query("SELECT * FROM app.begin_operator_request($1, $2)", &[&token, &ids::SIDR])
        .await
        .unwrap();
    assert_eq!(opened.len(), 1);
    let rows = usage_summary(&tx, day(0), day(1)).await.unwrap();
    assert_eq!(rows, vec![Usage { day: day(0), metric: "hyperdrive_queries".into(), value: 4200 }]);
    record_usage(&tx, day(0), "hyperdrive_queries", 4300).await.unwrap();
    tx.commit().await.unwrap();
    let value: i64 = db
        .owner
        .query_one("SELECT value FROM usage_daily WHERE day = $1 AND metric = 'hyperdrive_queries'", &[&day(0)])
        .await
        .unwrap()
        .get(0);
    assert_eq!(value, 4300);
}
