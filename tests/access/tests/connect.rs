//! Database security and handoff lifecycle tests for connect-to-school (feature 065).

use access_tests::{TestDb, new_id, new_token_hash};
use db::auth::{
    ClientKind, ConnectVerification, exchange_connect_grant, redeem_connect_ticket,
    request_sign_in_code, verify_connect_code,
};
use seed::ids;
use uuid::Uuid;

fn hmac_bytes(tag: u8) -> [u8; 32] {
    [tag; 32]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn manbitna_app_cannot_access_connect_handoffs_directly() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let app = db.app().await;
    let res = app
        .query("SELECT token_hash FROM public.connect_handoffs LIMIT 1", &[])
        .await;
    assert!(res.is_err(), "manbitna_app must not read connect_handoffs directly");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn single_school_ticket_redeems_once_and_rejects_cross_school_expired_or_ended() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let app = db.app().await;
    let row = db
        .owner
        .query_one(
            "SELECT a.email::text, m.id FROM accounts a
             JOIN memberships m ON m.account_id = a.id
             WHERE m.school_id = $1 AND m.status = 'active' AND m.role NOT IN ('support', 'director')
               AND (SELECT count(*) FROM memberships m2
                    WHERE m2.account_id = a.id AND m2.status = 'active' AND m2.role <> 'support') = 1
             LIMIT 1",
            &[&ids::SIDR],
        )
        .await
        .unwrap();
    let email: String = row.get(0);
    let membership_id: Uuid = row.get(1);
    let slug_a: String = db
        .owner
        .query_one("SELECT slug FROM schools WHERE id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    let slug_b: String = db
        .owner
        .query_one("SELECT slug FROM schools WHERE id = $1", &[&ids::NOUR])
        .await
        .unwrap()
        .get(0);

    // Request code and verify wrong attempts lock at 5.
    let good_hmac = hmac_bytes(11);
    assert!(request_sign_in_code(&app, &email, &good_hmac).await.unwrap());
    let wrong_hmac = hmac_bytes(12);
    for _ in 0..5 {
        let out = verify_connect_code(&app, &email, &wrong_hmac, &new_token_hash())
            .await
            .unwrap();
        assert!(matches!(out, ConnectVerification::Rejected));
    }
    let locked = verify_connect_code(&app, &email, &good_hmac, &new_token_hash())
        .await
        .unwrap();
    assert!(matches!(locked, ConnectVerification::Rejected));

    // Issue a fresh code and get a single-school ticket.
    let fresh_hmac = hmac_bytes(13);
    assert!(request_sign_in_code(&app, &email, &fresh_hmac).await.unwrap());
    let ticket_cross = new_token_hash();
    let out = verify_connect_code(&app, &email, &fresh_hmac, &ticket_cross)
        .await
        .unwrap();
    assert!(matches!(out, ConnectVerification::Ticket { ref school, .. } if school.school_slug == slug_a));

    // Cross-school redemption fails (and consumes the ticket).
    let rows = redeem_connect_ticket(&app, &ticket_cross, &slug_b, &new_token_hash(), ClientKind::Web, None)
        .await
        .unwrap();
    assert!(rows.is_empty(), "ticket for school A must fail on school B");
    let rows_replay = redeem_connect_ticket(&app, &ticket_cross, &slug_a, &new_token_hash(), ClientKind::Web, None)
        .await
        .unwrap();
    assert!(rows_replay.is_empty(), "consumed ticket must reject replay");

    // Expired ticket fails.
    let hmac_exp = hmac_bytes(14);
    assert!(request_sign_in_code(&app, &email, &hmac_exp).await.unwrap());
    let ticket_exp = new_token_hash();
    let _ = verify_connect_code(&app, &email, &hmac_exp, &ticket_exp).await.unwrap();
    db.owner
        .execute("UPDATE connect_handoffs SET expires_at = now() - interval '1 second' WHERE token_hash = $1", &[&ticket_exp.as_slice()])
        .await
        .unwrap();
    let rows_exp = redeem_connect_ticket(&app, &ticket_exp, &slug_a, &new_token_hash(), ClientKind::Web, None)
        .await
        .unwrap();
    assert!(rows_exp.is_empty(), "expired ticket must fail");

    // Valid ticket redeems once and returns only school A rows.
    let hmac_ok = hmac_bytes(15);
    db.owner
        .execute("DELETE FROM sign_in_codes WHERE email = $1::text::citext", &[&email])
        .await
        .unwrap();
    assert!(request_sign_in_code(&app, &email, &hmac_ok).await.unwrap());
    let ticket_ok = new_token_hash();
    let _ = verify_connect_code(&app, &email, &hmac_ok, &ticket_ok).await.unwrap();
    let rows_ok = redeem_connect_ticket(&app, &ticket_ok, &slug_a, &new_token_hash(), ClientKind::Web, Some("Chrome · Linux"))
        .await
        .unwrap();
    assert!(!rows_ok.is_empty());
    assert!(rows_ok.iter().all(|r| r.school_slug.as_deref() == Some(slug_a.as_str())));
    let rows_second = redeem_connect_ticket(&app, &ticket_ok, &slug_a, &new_token_hash(), ClientKind::Web, None)
        .await
        .unwrap();
    assert!(rows_second.is_empty(), "ticket is single-use");

    // Ended membership is refused at redemption time.
    let hmac_ended = hmac_bytes(16);
    assert!(request_sign_in_code(&app, &email, &hmac_ended).await.unwrap());
    let ticket_ended = new_token_hash();
    let _ = verify_connect_code(&app, &email, &hmac_ended, &ticket_ended).await.unwrap();
    db.owner
        .execute("UPDATE memberships SET status = 'ended', ends_on = current_date, ended_reason = 'left school' WHERE id = $1", &[&membership_id])
        .await
        .unwrap();
    let rows_ended = redeem_connect_ticket(&app, &ticket_ended, &slug_a, &new_token_hash(), ClientKind::Web, None)
        .await
        .unwrap();
    assert!(rows_ended.is_empty(), "ended membership must fail redemption");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn zero_schools_returns_empty_and_multi_school_grant_is_single_use() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let app = db.app().await;

    // Create an account with zero memberships.
    let empty_id = new_id();
    let empty_email = "empty-connect@example.test";
    db.owner
        .execute("INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)", &[&empty_id, &empty_email])
        .await
        .unwrap();
    let h_empty = hmac_bytes(21);
    assert!(request_sign_in_code(&app, empty_email, &h_empty).await.unwrap());
    let token_empty = new_token_hash();
    let res = verify_connect_code(&app, empty_email, &h_empty, &token_empty).await.unwrap();
    assert!(matches!(res, ConnectVerification::Empty));
    let count: i64 = db
        .owner
        .query_one("SELECT count(*) FROM connect_handoffs WHERE account_id = $1", &[&empty_id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0, "empty outcome must not insert a handoff row");

    // Link an active membership from NOUR to an existing SIDR account so it spans both schools.
    let (account_id,): (Uuid,) = {
        let row = db
            .owner
            .query_one(
                "SELECT a.id FROM accounts a
                 JOIN memberships m ON m.account_id = a.id
                 WHERE m.school_id = $1 AND m.status = 'active' AND m.role = 'teacher'
                 LIMIT 1",
                &[&ids::SIDR],
            )
            .await
            .unwrap();
        (row.get(0),)
    };
    let multi_email: String = db
        .owner
        .query_one("SELECT email::text FROM accounts WHERE id = $1", &[&account_id])
        .await
        .unwrap()
        .get(0);
    let person_b = new_id();
    let mem_b = new_id();
    db.owner
        .execute(
            "INSERT INTO persons (id, school_id, name_ar, name_search) VALUES ($1, $2, 'أمينة بوزيد', 'امينة بوزيد')",
            &[&person_b, &ids::NOUR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
             VALUES ($1, $2, $3, $4, 'guardian', 'active', current_date - 1)",
            &[&mem_b, &ids::NOUR, &person_b, &account_id],
        )
        .await
        .unwrap();
    let slug_b: String = db
        .owner
        .query_one("SELECT slug FROM schools WHERE id = $1", &[&ids::NOUR])
        .await
        .unwrap()
        .get(0);

    // Unauthorized school slug fails and consumes the grant.
    let h_unauth = hmac_bytes(22);
    assert!(request_sign_in_code(&app, &multi_email, &h_unauth).await.unwrap());
    let grant_unauth = new_token_hash();
    let _ = verify_connect_code(&app, &multi_email, &h_unauth, &grant_unauth).await.unwrap();
    let bad_school = exchange_connect_grant(&app, &grant_unauth, "unknown-school", &new_token_hash())
        .await
        .unwrap();
    assert!(bad_school.is_none(), "unauthorized school must be refused");
    let replay_after_bad = exchange_connect_grant(&app, &grant_unauth, &slug_b, &new_token_hash())
        .await
        .unwrap();
    assert!(replay_after_bad.is_none(), "failed grant exchange still consumes grant");

    // Exchange once for NOUR succeeds; replay fails.
    let h_multi = hmac_bytes(23);
    assert!(request_sign_in_code(&app, &multi_email, &h_multi).await.unwrap());
    let grant_hash = new_token_hash();
    let res = verify_connect_code(&app, &multi_email, &h_multi, &grant_hash).await.unwrap();
    assert!(matches!(res, ConnectVerification::Grant { ref memberships } if memberships.len() >= 2));

    let ticket_b = new_token_hash();
    let picked = exchange_connect_grant(&app, &grant_hash, &slug_b, &ticket_b).await.unwrap();
    assert_eq!(picked.map(|s| s.school_slug), Some(slug_b.clone()));
    let replay = exchange_connect_grant(&app, &grant_hash, &slug_b, &new_token_hash()).await.unwrap();
    assert!(replay.is_none(), "grant is single-use");
    let redeemed = redeem_connect_ticket(&app, &ticket_b, &slug_b, &new_token_hash(), ClientKind::Web, None)
        .await
        .unwrap();
    assert!(!redeemed.is_empty());
    assert!(redeemed.iter().all(|r| r.school_slug.as_deref() == Some(slug_b.as_str())));
}
