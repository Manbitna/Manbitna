//! Access and privacy tests for feature 062 business metrics SQL functions.
//!
//! `business_metrics_schools`, `business_metrics_hourly`, and `business_metrics_daily` must fail
//! with SQLSTATE 42501 when called without context or inside a member request, and succeed inside
//! `begin_job` and `begin_operator_console` without leaking personal data.

use access_tests::{TestDb, new_id, new_token_hash, sqlstate};
use app::business_metrics::{build_batch, encode_otlp_json};
use db::business_metrics;
use db::context::begin_job;
use db::operator::begin_console;
use seed::ids;

fn assert_denied(err: db::Error, label: &str) {
    match &err {
        db::Error::Postgres(pg) => assert_eq!(sqlstate(pg).as_deref(), Some("42501"), "{label}: got {err}"),
        _ => panic!("{label}: expected postgres 42501, got {err}"),
    }
}

async fn operator_session(db: &TestDb) -> Vec<u8> {
    let token = new_token_hash();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
            &[&ids::ACCOUNT_OPERATOR, &token],
        )
        .await
        .unwrap();
    token
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn business_metrics_require_platform_actor() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;

    // Bare connection (no context) -> denied.
    assert_denied(business_metrics::schools(&app).await.unwrap_err(), "no context schools");
    assert_denied(business_metrics::hourly(&app).await.unwrap_err(), "no context hourly");
    assert_denied(business_metrics::daily(&app).await.unwrap_err(), "no context daily");

    // Director, teacher, and guardian requests -> denied (one transaction per call, since 42501 aborts it).
    for (label, membership) in [
        ("director", ids::MEMBERSHIP_SIDR_DIRECTOR),
        ("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN),
    ] {
        let req = db.act_as(&mut app, membership).await;
        assert_denied(business_metrics::schools(&req.tx).await.unwrap_err(), &format!("{label} schools"));
        req.rollback().await.unwrap();
        let req = db.act_as(&mut app, membership).await;
        assert_denied(business_metrics::hourly(&req.tx).await.unwrap_err(), &format!("{label} hourly"));
        req.rollback().await.unwrap();
        let req = db.act_as(&mut app, membership).await;
        assert_denied(business_metrics::daily(&req.tx).await.unwrap_err(), &format!("{label} daily"));
        req.rollback().await.unwrap();
    }

    // System job context -> allowed and produces zero-PII OTLP JSON.
    let job = begin_job(&mut app, ids::SIDR, new_id()).await.unwrap();
    let schools = business_metrics::schools(&job.tx).await.unwrap();
    let hourly = business_metrics::hourly(&job.tx).await.unwrap();
    let daily = business_metrics::daily(&job.tx).await.unwrap();
    job.commit().await.unwrap();

    assert!(schools.len() >= 2, "expected fixture schools SIDR and NOUR");
    assert!(!hourly.is_empty());
    assert!(!daily.is_empty());

    let encoded = encode_otlp_json(&build_batch(&schools, &daily, "production", "testrev", 1_700_000_000_000)).to_string();
    for forbidden in ["@example", "+213", "email", "phone", "guardian_name", "student_name"] {
        assert!(!encoded.contains(forbidden), "unexpected personal data marker {forbidden}");
    }

    // Operator console context -> allowed.
    let token = operator_session(&db).await;
    let console = begin_console(&mut app, &token, new_id())
        .await
        .unwrap()
        .expect("operator console");
    assert!(!business_metrics::schools(&console.tx).await.unwrap().is_empty());
    assert!(!business_metrics::hourly(&console.tx).await.unwrap().is_empty());
    assert!(!business_metrics::daily(&console.tx).await.unwrap().is_empty());
    console.commit().await.unwrap();
}
