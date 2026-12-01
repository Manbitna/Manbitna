//! One-time sign-in codes and sessions (feature 001 T037, US1; FR-008, FR-009; data-model.md
//! One-time sign-in code, Session; research R4), through the `crates/db` wrappers of the entry
//! functions, and checked against the rules of `domain::auth` so the two cannot drift.
//!
//! "The response is identical for known and unknown emails" is a property of the HTTP layer
//! (`crates/app/tests/auth.rs`); here the database side of it: an unknown address stores nothing and
//! raises nothing, so the caller has nothing to tell the two apart by.

use access_tests::{TestDb, new_id, new_token_hash};
use chrono::{Duration, Utc};
use db::auth::{ClientKind, CodeStatus, request_sign_in_code, sign_in_code_status, verify_sign_in_code};
use db::context::begin_request;
use domain::Permission;
use domain::auth::{
    CODE_MAX_ATTEMPTS, CODE_RATE_LIMIT, CODE_VALIDITY_MINUTES, CodeAvailability, CodeState, SESSION_IDLE_TIMEOUT_DAYS,
    SESSION_LIFETIME_DAYS, SENSITIVE_IDLE_TIMEOUT_HOURS, SessionCheck, SessionState, attempts_left, check_session,
    code_availability, code_may_be_issued,
};
use seed::{AMINA_EMAIL, SIDR_DIRECTOR_EMAIL, YUSUF_EMAIL, ids};
use uuid::Uuid;

fn hmac(n: u8) -> Vec<u8> {
    vec![n; 32]
}

async fn verify(app: &tokio_postgres::Client, email: &str, code: u8) -> usize {
    verify_sign_in_code(app, email, &hmac(code), &new_token_hash(), ClientKind::Web, Some("test"))
        .await
        .unwrap()
        .len()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_address_stores_nothing_and_raises_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let before: i64 = db.owner.query_one("SELECT count(*) FROM sign_in_codes", &[]).await.unwrap().get(0);
    assert!(!request_sign_in_code(&app, "nobody@example.test", &hmac(1)).await.unwrap());
    let after: i64 = db.owner.query_one("SELECT count(*) FROM sign_in_codes", &[]).await.unwrap().get(0);
    assert_eq!(before, after, "no code is stored for an unknown address");
    assert!(sign_in_code_status(&app, "nobody@example.test").await.unwrap().is_none());
    // Verifying against it is the same as a wrong code: nothing, and no error.
    assert_eq!(verify(&app, "nobody@example.test", 1).await, 0);

    // A known address stores one code, hashed (the pepper stays outside the database).
    assert!(request_sign_in_code(&app, AMINA_EMAIL, &hmac(2)).await.unwrap());
    let stored: Vec<u8> = db
        .owner
        .query_one("SELECT code_hmac FROM sign_in_codes WHERE email = $1", &[&AMINA_EMAIL])
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, hmac(2));
    // Case does not matter for the address.
    assert!(request_sign_in_code(&app, &AMINA_EMAIL.to_uppercase(), &hmac(3)).await.unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_code_is_locked_after_five_failed_attempts() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    assert!(request_sign_in_code(&app, AMINA_EMAIL, &hmac(1)).await.unwrap());

    for tried in 1..=CODE_MAX_ATTEMPTS {
        assert_eq!(verify(&app, AMINA_EMAIL, 9).await, 0, "a wrong code");
        let status = sign_in_code_status(&app, AMINA_EMAIL).await.unwrap().unwrap();
        assert_eq!(status.attempts, i16::from(tried));
        let state = CodeState {
            expires_at: Utc::now() + Duration::minutes(5),
            attempts: u8::try_from(status.attempts).unwrap(),
            consumed: status.consumed,
        };
        let expected = if tried >= CODE_MAX_ATTEMPTS { CodeAvailability::Locked } else { CodeAvailability::Usable };
        assert_eq!(code_availability(&state, Utc::now()), expected);
        assert_eq!(attempts_left(state.attempts), CODE_MAX_ATTEMPTS - tried);
    }
    // Locked: even the right code is refused.
    assert_eq!(verify(&app, AMINA_EMAIL, 1).await, 0, "the right code after five wrong ones");
    let status = sign_in_code_status(&app, AMINA_EMAIL).await.unwrap().unwrap();
    assert_eq!(status, CodeStatus { attempts: 5, expired: false, consumed: false });
    // Four wrong attempts leave the code usable.
    assert!(request_sign_in_code(&app, YUSUF_EMAIL, &hmac(7)).await.unwrap());
    for _ in 0..4 {
        assert_eq!(verify(&app, YUSUF_EMAIL, 8).await, 0);
    }
    assert_eq!(verify(&app, YUSUF_EMAIL, 7).await, 2, "the right code on the fifth try: a session and two schools");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_code_is_valid_for_ten_minutes_and_used_once() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    assert!(request_sign_in_code(&app, SIDR_DIRECTOR_EMAIL, &hmac(5)).await.unwrap());
    let validity_seconds: f64 = db
        .owner
        .query_one("SELECT extract(epoch FROM expires_at - created_at)::float8 FROM sign_in_codes", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(validity_seconds, (CODE_VALIDITY_MINUTES * 60) as f64);

    // Nine minutes in, it still works; the code is then used and cannot be used again.
    db.owner
        .execute("UPDATE sign_in_codes SET created_at = now() - interval '9 minutes', expires_at = now() + interval '1 minute'", &[])
        .await
        .unwrap();
    assert_eq!(verify(&app, SIDR_DIRECTOR_EMAIL, 5).await, 1, "one membership");
    assert_eq!(verify(&app, SIDR_DIRECTOR_EMAIL, 5).await, 0, "single use");
    let status = sign_in_code_status(&app, SIDR_DIRECTOR_EMAIL).await.unwrap().unwrap();
    assert!(status.consumed);

    // Another code, eleven minutes old: expired.
    assert!(request_sign_in_code(&app, AMINA_EMAIL, &hmac(6)).await.unwrap());
    db.owner
        .execute(
            "UPDATE sign_in_codes SET created_at = now() - interval '11 minutes', expires_at = now() - interval '1 minute' \
              WHERE email = $1",
            &[&AMINA_EMAIL],
        )
        .await
        .unwrap();
    assert_eq!(verify(&app, AMINA_EMAIL, 6).await, 0, "ten minutes have passed");
    let status = sign_in_code_status(&app, AMINA_EMAIL).await.unwrap().unwrap();
    assert!(status.expired);
    let state = CodeState { expires_at: Utc::now() - Duration::minutes(1), attempts: 0, consumed: false };
    assert_eq!(code_availability(&state, Utc::now()), CodeAvailability::Expired);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn at_most_three_codes_per_address_per_fifteen_minutes() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    for issued in 0..CODE_RATE_LIMIT {
        assert!(code_may_be_issued(issued));
        assert!(request_sign_in_code(&app, AMINA_EMAIL, &hmac(10 + issued as u8)).await.unwrap(), "code {issued}");
    }
    assert!(!code_may_be_issued(CODE_RATE_LIMIT));
    assert!(!request_sign_in_code(&app, AMINA_EMAIL, &hmac(20)).await.unwrap(), "the fourth within 15 minutes");
    // Another address has its own allowance.
    assert!(request_sign_in_code(&app, YUSUF_EMAIL, &hmac(21)).await.unwrap());
    // Sixteen minutes later the window has moved on.
    db.owner
        .execute("UPDATE sign_in_codes SET created_at = now() - interval '16 minutes', expires_at = now() - interval '6 minutes'", &[])
        .await
        .unwrap();
    assert!(request_sign_in_code(&app, AMINA_EMAIL, &hmac(22)).await.unwrap());
}

// ---------------------------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------------------------

/// Whether `app.begin_request` accepts a session of this membership last used `idle` ago, and what
/// `domain::auth::check_session` says about the same session.
async fn begin(db: &TestDb, membership: Uuid, idle: Duration) -> (bool, SessionCheck) {
    let mut app = db.app().await;
    let token = db.session_for(membership).await;
    let seconds = idle.num_seconds();
    db.owner
        .execute(
            "UPDATE auth_sessions SET last_seen_at = now() - make_interval(secs => $2) WHERE token_hash = $1",
            &[&token, &(seconds as f64)],
        )
        .await
        .unwrap();
    let grants: Vec<String> = db
        .owner
        .query_one(
            "SELECT coalesce(array_agg(permission::text), ARRAY[]::text[]) FROM permission_grants WHERE membership_id = $1",
            &[&membership],
        )
        .await
        .unwrap()
        .get(0);
    let sensitive = domain::auth::is_sensitive(&grants.iter().filter_map(|g| Permission::parse(g)).collect::<Vec<_>>());
    let now = Utc::now();
    let rule = check_session(
        &SessionState {
            last_seen_at: now - idle,
            expires_at: now + Duration::days(SESSION_LIFETIME_DAYS),
            idle_timeout: Duration::days(SESSION_IDLE_TIMEOUT_DAYS),
            revoked: false,
        },
        sensitive,
        now,
    );
    let accepted = begin_request(&mut app, &token, membership, new_id()).await.unwrap().is_some();
    (accepted, rule)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_unused_for_thirty_days_is_refused() {
    let Some(db) = TestDb::start().await else { return };
    let amina = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    for (idle, accepted) in [
        (Duration::hours(1), true),
        (Duration::days(29), true),
        (Duration::days(31), false),
    ] {
        let (db_says, rule) = begin(&db, amina, idle).await;
        assert_eq!(db_says, accepted, "idle {idle}");
        assert_eq!(matches!(rule, SessionCheck::Valid { .. }), accepted, "the domain rule agrees for {idle}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_that_used_tuition_or_salary_is_refused_after_twelve_hours_idle() {
    let Some(db) = TestDb::start().await else { return };
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR; // holds tuition
    let amina = ids::MEMBERSHIP_SIDR_AMINA_TEACHER; // holds nothing sensitive
    let limit = Duration::hours(SENSITIVE_IDLE_TIMEOUT_HOURS);
    for (membership, idle, accepted) in [
        (director, limit - Duration::hours(1), true),
        (director, limit + Duration::hours(1), false),
        (amina, limit + Duration::hours(1), true),
        (amina, Duration::days(2), true),
    ] {
        let (db_says, rule) = begin(&db, membership, idle).await;
        assert_eq!(db_says, accepted, "{membership} idle {idle}");
        assert_eq!(matches!(rule, SessionCheck::Valid { .. }), accepted, "the domain rule agrees: {membership} idle {idle}");
    }

    // The shorter timeout is stored on the session and stays (data-model.md Session.idle_timeout).
    let mut app = db.app().await;
    let token = db.session_for(director).await;
    begin_request(&mut app, &token, director, new_id()).await.unwrap().expect("signed in").commit().await.unwrap();
    let stored: String = db
        .owner
        .query_one("SELECT idle_timeout::text FROM auth_sessions WHERE token_hash = $1", &[&token])
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, "12:00:00");
    // Thirteen hours idle, then presenting an ordinary membership of the same account: still refused,
    // because the timeout was lowered for the life of the session.
    db.owner
        .execute("UPDATE auth_sessions SET last_seen_at = now() - interval '13 hours' WHERE token_hash = $1", &[&token])
        .await
        .unwrap();
    assert!(begin_request(&mut app, &token, director, new_id()).await.unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn last_seen_is_refreshed_at_most_every_five_minutes() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let amina = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let token = db.session_for(amina).await;
    let age = |minutes: i32| {
        let owner = &db.owner;
        let token = token.clone();
        async move {
            owner
                .execute(
                    "UPDATE auth_sessions SET last_seen_at = now() - make_interval(mins => $2) WHERE token_hash = $1",
                    &[&token, &minutes],
                )
                .await
                .unwrap();
        }
    };
    let refreshed = || {
        let owner = &db.owner;
        let token = token.clone();
        async move {
            owner
                .query_one(
                    "SELECT last_seen_at > now() - interval '1 minute' FROM auth_sessions WHERE token_hash = $1",
                    &[&token],
                )
                .await
                .unwrap()
                .get::<_, bool>(0)
        }
    };
    age(3).await;
    begin_request(&mut app, &token, amina, new_id()).await.unwrap().expect("valid").commit().await.unwrap();
    assert!(!refreshed().await, "used 3 minutes ago: not touched");
    age(6).await;
    begin_request(&mut app, &token, amina, new_id()).await.unwrap().expect("valid").commit().await.unwrap();
    assert!(refreshed().await, "used 6 minutes ago: touched");
}
