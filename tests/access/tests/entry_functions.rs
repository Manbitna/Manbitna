//! The security-definer entry functions (feature 001 T023, exercised through the harness): session
//! validity and idle timeouts, sign-in codes, invitations, jobs, operator access, revocation and the
//! last-manager guard. Not an isolation suite, but they are the only doors to the global tables.

use access_tests::{TestDb, new_id, new_token_hash, sqlstate};
use db::context::{active_school_ids, begin_job, begin_request};
use domain::{Permission, Role};
use seed::ids;
use tokio_postgres::types::Type;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn begin_request_returns_the_actor_and_checks_the_membership() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let actor = &request.actor;
    assert_eq!(actor.role, Role::Director);
    assert_eq!(actor.school.slug, "sidr");
    assert_eq!(actor.school.typeface, "readex_pro");
    assert_eq!(actor.school.weekend_days, vec![5, 6]);
    assert!(actor.has_permission(Permission::ManageRoles) && actor.has_permission(Permission::Tuition));
    assert!(!actor.has_permission(Permission::SalaryVisibility), "salary visibility is never a default");
    drop(request);

    // Nour's weekend is Saturday and Sunday.
    let request = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(request.actor.school.weekend_days, vec![6, 7]);
    assert_eq!(request.actor.school.digit_system, "arab");
    drop(request);

    // A membership of another account, an ended one and an invited one are refused.
    let token = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    for membership in [ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_SALMA_INVITED] {
        assert!(begin_request(&mut app, &token, membership, new_id()).await.unwrap().is_none());
    }
    db.owner
        .execute(
            "UPDATE memberships SET status = 'ended', ends_on = DATE '2026-01-01', ended_reason = 'test' WHERE id = $1",
            &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER],
        )
        .await
        .unwrap();
    assert!(begin_request(&mut app, &token, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_none());
    // Her guardian membership still works (V10).
    let guardian_token = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert!(begin_request(&mut app, &guardian_token, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, new_id()).await.unwrap().is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sessions_expire_are_revoked_and_time_out_when_idle() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let age = |token: Vec<u8>, set: &'static str| {
        let owner = &db.owner;
        async move {
            owner
                .execute(&format!("UPDATE auth_sessions SET {set} WHERE token_hash = $1"), &[&token])
                .await
                .unwrap();
        }
    };

    // Revoked.
    let token = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    age(token.clone(), "revoked_at = now(), revoked_reason = 'sign out'").await;
    assert!(begin_request(&mut app, &token, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_none());

    // Past the 30-day lifetime.
    let token = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    age(token.clone(), "expires_at = now() - interval '1 minute'").await;
    assert!(begin_request(&mut app, &token, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_none());

    // Idle for 13 hours: everyone is still in, a director who holds tuition too (001 FR-009 as
    // amended by 0082: one 30-day idle timeout whatever the membership holds).
    let teacher = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    age(teacher.clone(), "last_seen_at = now() - interval '13 hours'").await;
    assert!(begin_request(&mut app, &teacher, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_some());

    let director = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    age(director.clone(), "last_seen_at = now() - interval '13 hours'").await;
    begin_request(&mut app, &director, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap().commit().await.unwrap();
    let idle: String = db
        .owner
        .query_one("SELECT idle_timeout::text FROM auth_sessions WHERE token_hash = $1", &[&director])
        .await
        .unwrap()
        .get(0);
    assert_eq!(idle, "30 days");

    // Idle past 30 days: out.
    let director = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    age(director.clone(), "last_seen_at = now() - interval '31 days'").await;
    assert!(begin_request(&mut app, &director, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().is_none());

    // last_seen_at is refreshed at most every 5 minutes.
    let token = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    age(token.clone(), "last_seen_at = now() - interval '2 minutes'").await;
    begin_request(&mut app, &token, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().unwrap().commit().await.unwrap();
    let fresh: bool = db
        .owner
        .query_one("SELECT last_seen_at < now() - interval '1 minute' FROM auth_sessions WHERE token_hash = $1", &[&token])
        .await
        .unwrap()
        .get(0);
    assert!(fresh, "two minutes is under the refresh interval");
    age(token.clone(), "last_seen_at = now() - interval '6 minutes'").await;
    let request = begin_request(&mut app, &token, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().unwrap();
    request.commit().await.unwrap();
    let refreshed: bool = db
        .owner
        .query_one("SELECT last_seen_at > now() - interval '1 minute' FROM auth_sessions WHERE token_hash = $1", &[&token])
        .await
        .unwrap()
        .get(0);
    assert!(refreshed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_in_codes_are_rate_limited_and_lock_after_five_attempts() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let request = |email: &'static str, hmac: Vec<u8>| {
        let app = &app;
        async move {
            app.query_typed(
                "SELECT app.request_sign_in_code($1::text::citext, $2, NULL)",
                &[(&email, Type::TEXT), (&hmac, Type::BYTEA)],
            )
            .await
            .unwrap()[0]
                .get::<_, bool>(0)
        }
    };
    let verify = |email: &'static str, hmac: Vec<u8>| {
        let app = &app;
        async move {
            app.query_typed(
                "SELECT * FROM app.verify_sign_in_code($1::text::citext, $2, $3, 'web', 'test')",
                &[(&email, Type::TEXT), (&hmac, Type::BYTEA), (&new_token_hash(), Type::BYTEA)],
            )
            .await
            .unwrap()
            .len()
        }
    };

    // An unknown address gets no code (and the caller answers the same either way).
    assert!(!request("nobody@example.test", vec![1; 32]).await);
    // Three codes per 15 minutes, then none.
    for i in 1..=3u8 {
        assert!(request(seed::AMINA_EMAIL, vec![i; 32]).await, "code {i}");
    }
    assert!(!request(seed::AMINA_EMAIL, vec![4; 32]).await, "the fourth code in 15 minutes");

    // Five wrong attempts lock every outstanding code, even for the right one.
    for _ in 0..5 {
        assert_eq!(verify(seed::AMINA_EMAIL, vec![9; 32]).await, 0);
    }
    assert_eq!(verify(seed::AMINA_EMAIL, vec![1; 32]).await, 0, "locked");

    // Yusuf: the right code once, and only once.
    assert!(request(seed::YUSUF_EMAIL, vec![7; 32]).await);
    assert_eq!(verify(seed::YUSUF_EMAIL, vec![8; 32]).await, 0, "wrong code");
    let rows = verify(seed::YUSUF_EMAIL, vec![7; 32]).await;
    assert_eq!(rows, 2, "a session and his two schools");
    assert_eq!(verify(seed::YUSUF_EMAIL, vec![7; 32]).await, 0, "single use");

    // Expired codes do not work.
    assert!(request(seed::NOUR_DIRECTOR_EMAIL, vec![5; 32]).await);
    db.owner
        .execute("UPDATE sign_in_codes SET created_at = now() - interval '11 minutes', expires_at = now() - interval '1 minute'", &[])
        .await
        .unwrap();
    assert_eq!(verify(seed::NOUR_DIRECTOR_EMAIL, vec![5; 32]).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitation_is_single_use_and_expires() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let hash = |token: &str| -> Vec<u8> {
        seed::token_hash(token).map_or_else(|| vec![0; 32], |h| h.to_vec())
    };
    let accept = |token: Vec<u8>| {
        let app = &app;
        async move {
            app.query_typed(
                "SELECT * FROM app.accept_invitation($1, $2, 'android', 'test')",
                &[(&token, Type::BYTEA), (&new_token_hash(), Type::BYTEA)],
            )
            .await
            .unwrap()
        }
    };

    assert!(accept(hash("not-a-token")).await.is_empty());
    let rows = accept(hash(ids::INVITATION_TOKEN_SIDR)).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<_, String>("role"), "teacher");
    assert_eq!(rows[0].get::<_, String>("school_slug"), "sidr");
    assert!(accept(hash(ids::INVITATION_TOKEN_SIDR)).await.is_empty(), "single use");

    let (status, account): (String, bool) = {
        let row = db
            .owner
            .query_one(
                "SELECT m.status::text, m.account_id IS NOT NULL FROM memberships m WHERE m.id = $1",
                &[&ids::MEMBERSHIP_SIDR_SALMA_INVITED],
            )
            .await
            .unwrap();
        (row.get(0), row.get(1))
    };
    assert_eq!((status.as_str(), account), ("active", true));
    let audited: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'invitation.accepted' AND entity_id = $1", &[&ids::INVITATION_SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1);

    // Expired and revoked links do nothing.
    db.owner
        .execute("UPDATE invitations SET expires_at = now() - interval '1 second', created_at = now() - interval '8 days' WHERE id = $1", &[&ids::INVITATION_NOUR])
        .await
        .unwrap();
    assert!(accept(hash(ids::INVITATION_TOKEN_NOUR)).await.is_empty());
    let status: String = db
        .owner
        .query_one("SELECT status::text FROM invitations WHERE id = $1", &[&ids::INVITATION_NOUR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(status, "expired");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn system_jobs_enter_through_begin_job() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let mut schools = active_school_ids(&app).await.unwrap();
    schools.sort();
    assert_eq!(schools, vec![ids::SIDR, ids::NOUR]);

    let job = begin_job(&mut app, ids::NOUR, new_id()).await.unwrap();
    let n: i64 = job.tx.query_one("SELECT count(*) FROM persons WHERE school_id <> $1", &[&ids::NOUR]).await.unwrap().get(0);
    assert_eq!(n, 0);
    let kind: String = job.tx.query_one("SELECT app.current_actor_kind()", &[]).await.unwrap().get(0);
    assert_eq!(kind, "system");
    drop(job);

    // A school that is not active or suspended is refused, and is not listed.
    db.owner.execute("UPDATE schools SET status = 'closed' WHERE id = $1", &[&ids::NOUR]).await.unwrap();
    assert_eq!(active_school_ids(&app).await.unwrap(), vec![ids::SIDR]);
    assert!(begin_job(&mut app, ids::NOUR, new_id()).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_operator_needs_an_active_support_grant_and_is_audited() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
            &[&ids::ACCOUNT_OPERATOR, &vec![3u8; 32]],
        )
        .await
        .unwrap();
    let begin = |school: uuid::Uuid| {
        let app = &app;
        async move {
            app.query_typed(
                "SELECT * FROM app.begin_operator_request($1, $2)",
                &[(&vec![3u8; 32], Type::BYTEA), (&school, Type::UUID)],
            )
            .await
            .unwrap()
            .len()
        }
    };
    // The fixture grants are expired: refused.
    assert_eq!(begin(ids::SIDR).await, 0);

    db.owner
        .execute(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES ($1, $2, $3, 'help with import', $4, now() - interval '1 minute', now() + interval '2 hours')",
            &[&new_id(), &ids::SIDR, &ids::ACCOUNT_OPERATOR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert_eq!(begin(ids::SIDR).await, 1);
    assert_eq!(begin(ids::SIDR).await, 1);
    assert_eq!(begin(ids::NOUR).await, 0, "a grant for one school gives nothing in the other");
    let audited: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'support.access' AND school_id = $1 AND actor_kind = 'operator'", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 2, "every request is audited");

    // A support grant lasts at most 7 days, and only an active operator can hold one.
    let too_long = db
        .owner
        .execute(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES ($1, $2, $3, 'x', $4, now(), now() + interval '8 days')",
            &[&new_id(), &ids::SIDR, &ids::ACCOUNT_OPERATOR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("more than 7 days");
    assert_eq!(sqlstate(&too_long).as_deref(), Some("23514"));
    let not_operator = db
        .owner
        .execute(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES ($1, $2, $3, 'x', $4, now(), now() + interval '1 day')",
            &[&new_id(), &ids::SIDR, &ids::ACCOUNT_AMINA, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("not an operator");
    assert_eq!(sqlstate(&not_operator).as_deref(), Some("23514"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sessions_can_be_ended_by_the_account_or_a_school_administrator() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let victim_session = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;

    // A teacher cannot end the sessions of someone else.
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let err = request
        .tx
        .query_typed("SELECT app.revoke_sessions($1, 'admin ended sessions')", &[(&ids::ACCOUNT_YUSUF, Type::UUID)])
        .await
        .expect_err("not allowed");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"));
    drop(request);

    // The director (an office role of her school) can end Amina's sessions, and it is audited.
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let ended: i32 = request
        .tx
        .query_typed("SELECT app.revoke_sessions($1, 'admin ended sessions')", &[(&ids::ACCOUNT_AMINA, Type::UUID)])
        .await
        .unwrap()[0]
        .get(0);
    assert!(ended >= 1);
    // Not a person of her school: refused.
    let err = request
        .tx
        .query_typed("SELECT app.revoke_sessions($1, 'admin ended sessions')", &[(&ids::ACCOUNT_NOUR_DIRECTOR, Type::UUID)])
        .await
        .expect_err("another school's account");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"));
    drop(request);
    // (the failed statement rolled everything back, so redo the allowed one and commit)
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    request
        .tx
        .query_typed("SELECT app.revoke_sessions($1, 'admin ended sessions')", &[(&ids::ACCOUNT_AMINA, Type::UUID)])
        .await
        .unwrap();
    request.commit().await.unwrap();

    assert!(begin_request(&mut app, &victim_session, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_none());
    let audited: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'sessions.revoked' AND entity_id = $1 AND reason = 'admin ended sessions'", &[&ids::ACCOUNT_AMINA])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_last_manager_cannot_be_removed() {
    let Some(db) = TestDb::start().await else { return };
    // V11 / FR-019: ending the only director's membership is refused at commit; nothing changes.
    let mut owner = db.owner_connection().await;
    let tx = owner.transaction().await.unwrap();
    tx.execute(
        "UPDATE memberships SET status = 'ended', ends_on = DATE '2026-01-01', ended_reason = 'test' WHERE id = $1",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    let err = tx.commit().await.expect_err("the school would have no manager");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{err}");
    let status: String = db
        .owner
        .query_one("SELECT status::text FROM memberships WHERE id = $1", &[&ids::MEMBERSHIP_SIDR_DIRECTOR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(status, "active");

    // Revoking the manage_roles grant is guarded the same way.
    let tx = owner.transaction().await.unwrap();
    tx.execute(
        "UPDATE permission_grants SET revoked_at = now(), revoked_reason = 'test' WHERE membership_id = $1 AND permission = 'manage_roles'",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    assert!(tx.commit().await.is_err());

    // Handing over inside one transaction is fine.
    let tx = owner.transaction().await.unwrap();
    tx.execute(
        "INSERT INTO permission_grants (id, school_id, membership_id, permission, reason) VALUES ($1, $2, $3, 'manage_roles', 'handover')",
        &[&new_id(), &ids::SIDR, &ids::MEMBERSHIP_SIDR_YUSUF],
    )
    .await
    .unwrap();
    tx.execute(
        "UPDATE memberships SET status = 'ended', ends_on = DATE '2026-01-01', ended_reason = 'handover' WHERE id = $1",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
}
