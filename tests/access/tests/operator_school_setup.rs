//! Feature 008: FR-002, FR-003, FR-005, FR-006, FR-007, FR-008 and FR-010.

use access_tests::{TestDb, new_id, new_token_hash};
use chrono::Utc;
use db::auth::{ClientKind, accept_invitation};
use seed::ids;
use tokio_postgres::{Client, Error};
use uuid::Uuid;

struct Setup {
    school: Uuid,
    person: Uuid,
    membership: Uuid,
    invitation: Uuid,
    hash: Vec<u8>,
}

#[tokio::test]
async fn provisioning_jobs_are_limited_to_the_platform_director_invitation() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let token = operator_session(&db).await;
    let setup = Setup::new();
    let mut app = db.app().await;
    create(&app, &token, &setup, "olive").await.unwrap();
    assert!(db::context::begin_job(&mut app, setup.school, new_id()).await.is_err());
    for (school, invitation) in [(setup.school, new_id()), (new_id(), setup.invitation)] {
        let tx = app.transaction().await.unwrap();
        assert!(tx.execute("SELECT app.begin_invitation_job($1, $2)", &[&school, &invitation]).await.is_err());
        tx.rollback().await.unwrap();
    }
    let tx = app.transaction().await.unwrap();
    tx.execute("SELECT app.begin_invitation_job($1, $2)", &[&setup.school, &setup.invitation]).await.unwrap();
    assert_eq!(tx.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get::<_, Uuid>(0), setup.school);
    tx.commit().await.unwrap();
    db.owner
        .execute("UPDATE invitations SET created_by = $1 WHERE id = $2", &[&setup.membership, &setup.invitation])
        .await
        .unwrap();
    let tx = app.transaction().await.unwrap();
    assert!(tx.execute("SELECT app.begin_invitation_job($1, $2)", &[&setup.school, &setup.invitation]).await.is_err());
    tx.rollback().await.unwrap();
    db.owner.execute("UPDATE invitations SET created_by = NULL WHERE id = $1", &[&setup.invitation]).await.unwrap();
    db.owner.execute("UPDATE schools SET status = 'closed' WHERE id = $1", &[&setup.school]).await.unwrap();
    let tx = app.transaction().await.unwrap();
    assert!(tx.execute("SELECT app.begin_invitation_job($1, $2)", &[&setup.school, &setup.invitation]).await.is_err());
    tx.rollback().await.unwrap();
}

impl Setup {
    fn new() -> Self {
        Self { school: new_id(), person: new_id(), membership: new_id(), invitation: new_id(), hash: new_token_hash() }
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

async fn create(app: &Client, token: &[u8], setup: &Setup, slug: &str) -> Result<(), Error> {
    let permissions: Vec<&str> =
        domain::default_permissions(domain::Role::Director).iter().map(|p| p.as_str()).collect();
    create_with_permissions(app, token, setup, slug, &permissions).await
}

async fn create_with_permissions(
    app: &Client,
    token: &[u8],
    setup: &Setup,
    slug: &str,
    permissions: &[&str],
) -> Result<(), Error> {
    let expiry = domain::auth::invitation_expires_at(Utc::now());
    let minor_units: i16 = 2;
    let search = db::persons::name_search(Some("أَمينة"), Some("Amina"));
    app.execute(
        "SELECT app.operator_create_school($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, \
                                          $13, $14, $15, $16, $17, $18)",
        &[
            &token,
            &setup.school,
            &slug,
            &"مدرسة الزيتون",
            &Some("Olive School"),
            &"Africa/Tunis",
            &"TND",
            &minor_units,
            &setup.person,
            &"أَمينة",
            &Some("Amina"),
            &search,
            &"amina@olive.example.test",
            &setup.membership,
            &permissions,
            &setup.invitation,
            &setup.hash,
            &expiry,
        ],
    )
    .await?;
    Ok(())
}

async fn resend(app: &Client, token: &[u8], school: Uuid, email: Option<&str>) -> Result<(Uuid, Vec<u8>), Error> {
    let id = new_id();
    let hash = new_token_hash();
    let expiry = domain::auth::invitation_expires_at(Utc::now());
    app.execute(
        "SELECT app.operator_resend_first_invitation($1, $2, $3, $4, $5, $6)",
        &[&token, &school, &email, &id, &hash, &expiry],
    )
    .await?;
    Ok((id, hash))
}

async fn state(app: &Client, token: &[u8], school: Uuid) -> Result<String, Error> {
    Ok(app.query_one("SELECT state FROM app.operator_first_invitation($1, $2)", &[&token, &school]).await?.get(0))
}

async fn school_count(db: &TestDb, school: Uuid) -> i64 {
    db.owner.query_one("SELECT count(*) FROM schools WHERE id = $1", &[&school]).await.unwrap().get(0)
}

fn code(error: Error, expected: &str) {
    assert_eq!(error.as_db_error().expect("database error").code().code(), expected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn create_is_atomic_has_defaults_and_audits_the_operator() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let token = operator_session(&db).await;
    let app = db.app().await;
    let setup = Setup::new();
    create(&app, &token, &setup, "olive").await.unwrap();
    let school = db
        .owner
        .query_one(
            "SELECT status::text, timezone, currency::text, palette_id, typeface, default_language, \
                cardinality(weekend_days), (SELECT count(*) FROM campuses WHERE school_id = $1) \
           FROM schools WHERE id = $1",
            &[&setup.school],
        )
        .await
        .unwrap();
    assert_eq!(school.get::<_, String>(0), "provisioning");
    assert_eq!(school.get::<_, String>(1), "Africa/Tunis");
    assert_eq!(school.get::<_, String>(2), "TND");
    assert_eq!(school.get::<_, String>(3), "sidr");
    assert_eq!(school.get::<_, String>(4), "readex_pro");
    assert_eq!(school.get::<_, String>(5), "ar");
    assert_eq!(school.get::<_, i32>(6), 0);
    assert_eq!(school.get::<_, i64>(7), 1);
    let person =
        db.owner.query_one("SELECT name_ar, name_search FROM persons WHERE id = $1", &[&setup.person]).await.unwrap();
    assert_eq!(person.get::<_, String>(0), "أَمينة");
    assert_eq!(person.get::<_, String>(1), db::persons::name_search(Some("أَمينة"), Some("Amina")));
    let membership = db
        .owner
        .query_one(
            "SELECT status::text, role::text, created_by, account_id FROM memberships WHERE id = $1",
            &[&setup.membership],
        )
        .await
        .unwrap();
    assert_eq!(membership.get::<_, String>(0), "invited");
    assert_eq!(membership.get::<_, String>(1), "director");
    assert!(membership.get::<_, Option<Uuid>>(2).is_none());
    assert!(membership.get::<_, Option<Uuid>>(3).is_none());
    let events = db
        .owner
        .query(
            "SELECT action, actor_kind::text, actor_account_id, actor_membership_id \
         FROM audit_events WHERE school_id = $1",
            &[&setup.school],
        )
        .await
        .unwrap();
    for event in &events {
        assert_eq!(event.get::<_, String>(1), "operator");
        assert_eq!(event.get::<_, Uuid>(2), ids::ACCOUNT_OPERATOR);
        assert!(event.get::<_, Option<Uuid>>(3).is_none());
    }
    assert_eq!(events.iter().filter(|e| e.get::<_, String>(0) == "school.created").count(), 1);
    assert_eq!(events.iter().filter(|e| e.get::<_, String>(0) == "invitation.created").count(), 1);
    assert_eq!(
        events.iter().filter(|e| e.get::<_, String>(0) == "grant.created").count(),
        domain::default_permissions(domain::Role::Director).len()
    );
    assert_eq!(state(&app, &token, setup.school).await.unwrap(), "queued");

    let broken = Setup::new();
    code(create_with_permissions(&app, &token, &broken, "broken", &["not_a_permission"]).await.unwrap_err(), "22P02");
    assert_eq!(school_count(&db, broken.school).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slug_invalid_reserved_and_taken_leave_nothing_written() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let app = db.app().await;
    let token = operator_session(&db).await;
    for slug in ["ab", "-olive", "olive-", "Olive", "xn--olive", "demo", "staging", "send", "rsend", "www"] {
        let setup = Setup::new();
        code(create(&app, &token, &setup, slug).await.unwrap_err(), "23514");
        assert_eq!(school_count(&db, setup.school).await, 0, "{slug}");
    }
    let setup = Setup::new();
    create(&app, &token, &setup, "olive").await.unwrap();
    let duplicate = Setup::new();
    code(create(&app, &token, &duplicate, "olive").await.unwrap_err(), "23505");
    assert_eq!(school_count(&db, duplicate.school).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn non_operator_removed_disabled_and_expired_sessions_are_refused() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let app = db.app().await;
    let operator = operator_session(&db).await;
    let created = Setup::new();
    create(&app, &operator, &created, "olive").await.unwrap();
    let member = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for token in [&member, &new_token_hash()] {
        let setup = Setup::new();
        code(create(&app, token, &setup, "refused").await.unwrap_err(), "42501");
        code(resend(&app, token, created.school, None).await.unwrap_err(), "42501");
        code(state(&app, token, created.school).await.unwrap_err(), "42501");
        assert_eq!(school_count(&db, setup.school).await, 0);
    }
    for update in [
        "UPDATE platform_operators SET removed_at = now() WHERE account_id = $1",
        "UPDATE accounts SET disabled_at = now() WHERE id = $1",
        "UPDATE auth_sessions SET expires_at = now() WHERE account_id = $1",
    ] {
        db.owner.execute(update, &[&ids::ACCOUNT_OPERATOR]).await.unwrap();
        let setup = Setup::new();
        code(create(&app, &operator, &setup, "refused").await.unwrap_err(), "42501");
        code(resend(&app, &operator, created.school, None).await.unwrap_err(), "42501");
        code(state(&app, &operator, created.school).await.unwrap_err(), "42501");
        assert_eq!(school_count(&db, setup.school).await, 0);
        db.owner
            .execute("UPDATE platform_operators SET removed_at = NULL WHERE account_id = $1", &[&ids::ACCOUNT_OPERATOR])
            .await
            .unwrap();
        db.owner
            .execute("UPDATE accounts SET disabled_at = NULL WHERE id = $1", &[&ids::ACCOUNT_OPERATOR])
            .await
            .unwrap();
    }
    assert_eq!(
        db.owner
            .query_one("SELECT count(*) FROM invitations WHERE school_id = $1", &[&created.school],)
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn resend_revokes_previous_link_corrects_email_and_audits() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let token = operator_session(&db).await;
    let app = db.app().await;
    let setup = Setup::new();
    create(&app, &token, &setup, "olive").await.unwrap();
    let (new_invitation, hash) =
        resend(&app, &token, setup.school, Some("corrected@olive.example.test")).await.unwrap();
    let old = db
        .owner
        .query_one("SELECT status::text, revoked_at FROM invitations WHERE id = $1", &[&setup.invitation])
        .await
        .unwrap();
    assert_eq!(old.get::<_, String>(0), "revoked");
    assert!(old.get::<_, Option<chrono::DateTime<Utc>>>(1).is_some());
    assert_eq!(
        db.owner
            .query_one("SELECT email::text FROM persons WHERE id = $1", &[&setup.person])
            .await
            .unwrap()
            .get::<_, String>(0),
        "corrected@olive.example.test"
    );
    assert!(accept_invitation(&app, &setup.hash, &new_token_hash(), ClientKind::Web, None).await.unwrap().is_empty());
    assert_eq!(
        db.owner
            .query_one(
                "SELECT count(*) FROM audit_events WHERE school_id = $1 AND action = 'invitation.resent' \
         AND entity_id = $2 AND actor_kind = 'operator' AND actor_account_id = $3",
                &[&setup.school, &new_invitation, &ids::ACCOUNT_OPERATOR],
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    let changes = db
        .owner
        .query_one(
            "SELECT changes FROM audit_events WHERE entity_id = $1 AND action = 'invitation.resent'",
            &[&new_invitation],
        )
        .await
        .unwrap()
        .get::<_, serde_json::Value>(0);
    assert_eq!(changes["invitation.email"], serde_json::json!(["…@olive.example.test", "…@olive.example.test"]));
    assert_eq!(accept_invitation(&app, &hash, &new_token_hash(), ClientKind::Web, None).await.unwrap().len(), 1);
    assert_eq!(state(&app, &token, setup.school).await.unwrap(), "accepted");
    code(resend(&app, &token, setup.school, None).await.unwrap_err(), "42501");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invitation_state_tracks_mail_expiry_and_revocation() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let token = operator_session(&db).await;
    let app = db.app().await;
    let setup = Setup::new();
    create(&app, &token, &setup, "olive").await.unwrap();
    assert_eq!(state(&app, &token, setup.school).await.unwrap(), "queued");
    db.owner.execute("UPDATE invitations SET sent_at = now() WHERE id = $1", &[&setup.invitation]).await.unwrap();
    assert_eq!(state(&app, &token, setup.school).await.unwrap(), "sent");
    db.owner.execute(
        "UPDATE invitations SET created_at = now() - interval '8 days', expires_at = now() - interval '1 day' WHERE id = $1",
        &[&setup.invitation],
    ).await.unwrap();
    assert_eq!(state(&app, &token, setup.school).await.unwrap(), "expired");
    let (id, _) = resend(&app, &token, setup.school, None).await.unwrap();
    assert_eq!(state(&app, &token, setup.school).await.unwrap(), "queued");
    db.owner
        .execute("UPDATE invitations SET status = 'revoked', revoked_at = now() WHERE id = $1", &[&id])
        .await
        .unwrap();
    assert_eq!(state(&app, &token, setup.school).await.unwrap(), "revoked");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wrappers_use_domain_defaults_and_do_not_create_a_school_context() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let token = operator_session(&db).await;
    let app = db.app().await;
    let setup = Setup::new();
    let invitation = db::operator::NewFirstInvitation {
        id: setup.invitation,
        token_hash: setup.hash.as_slice().try_into().unwrap(),
        expires_at: domain::auth::invitation_expires_at(Utc::now()),
    };
    db::operator::create_school(
        &app,
        &token,
        &db::operator::NewSchool {
            id: setup.school,
            slug: "olive",
            name_ar: "مدرسة الزيتون",
            name_latin: None,
            timezone: "Africa/Tunis",
            currency: "TND",
            director: db::persons::NewPerson {
                id: setup.person,
                name_ar: Some("أَمينة"),
                name_latin: None,
                email: Some("amina@olive.example.test"),
            },
            membership_id: setup.membership,
            invitation,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        db.owner
            .query_one("SELECT currency_minor_units FROM schools WHERE id = $1", &[&setup.school],)
            .await
            .unwrap()
            .get::<_, i16>(0),
        3
    );
    assert!(app.query("SELECT * FROM persons", &[]).await.unwrap().is_empty());
    assert_eq!(db::operator::first_invitation(&app, &token, setup.school).await.unwrap().unwrap().state, "queued");
    let new = db::operator::NewFirstInvitation {
        id: new_id(),
        token_hash: new_token_hash().as_slice().try_into().unwrap(),
        expires_at: domain::auth::invitation_expires_at(Utc::now()),
    };
    assert_eq!(
        db::operator::resend_first_invitation(&app, &token, setup.school, Some("corrected@olive.example.test"), &new)
            .await
            .unwrap(),
        "corrected@olive.example.test"
    );
    let first = db::operator::first_invitation(&app, &token, setup.school).await.unwrap().unwrap();
    assert_eq!(first.invitation_id, new.id);
    assert_eq!(first.membership_id, setup.membership);
    assert_eq!(first.email, "corrected@olive.example.test");
    assert!(db::operator::first_invitation(&app, &token, new_id()).await.unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn resend_is_refused_when_the_school_is_active_even_if_the_membership_is_invited() {
    let Some(mut db) = TestDb::start().await else {
        return;
    };
    let token = operator_session(&db).await;
    let app = db.app().await;
    let setup = Setup::new();
    create(&app, &token, &setup, "olive").await.unwrap();
    let tx = db.owner.transaction().await.unwrap();
    let (person, membership) = (new_id(), new_id());
    db::persons::insert_person(
        &tx,
        setup.school,
        &db::persons::NewPerson { id: person, name_ar: Some("مدير آخر"), name_latin: None, email: None },
    )
    .await
    .unwrap();
    tx.execute(
        "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on) \
         VALUES ($1, $2, $3, $4, 'director', 'active', current_date)",
        &[&membership, &setup.school, &person, &ids::ACCOUNT_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    tx.execute(
        "INSERT INTO permission_grants (id, school_id, membership_id, permission, reason) \
         VALUES (app.uuid_v7(), $1, $2, 'manage_roles', 'test')",
        &[&setup.school, &membership],
    )
    .await
    .unwrap();
    tx.execute("UPDATE schools SET status = 'active' WHERE id = $1", &[&setup.school]).await.unwrap();
    tx.commit().await.unwrap();
    code(resend(&app, &token, setup.school, Some("different@olive.example.test")).await.unwrap_err(), "42501");
    assert_eq!(
        db.owner
            .query_one("SELECT count(*) FROM invitations WHERE school_id = $1", &[&setup.school],)
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn accepting_activates_school_and_director_can_sign_in_but_operator_has_no_records() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let operator = operator_session(&db).await;
    let mut app = db.app().await;
    let setup = Setup::new();
    create(&app, &operator, &setup, "olive").await.unwrap();
    let session = new_token_hash();
    let memberships = accept_invitation(&app, &setup.hash, &session, ClientKind::Web, None).await.unwrap();
    assert_eq!(memberships.len(), 1);
    assert_eq!(
        db.owner
            .query_one("SELECT status::text FROM schools WHERE id = $1", &[&setup.school])
            .await
            .unwrap()
            .get::<_, String>(0),
        "active"
    );
    let req = db::context::begin_request(&mut app, &session, setup.membership, new_id())
        .await
        .unwrap()
        .expect("director signs in");
    assert_eq!(req.actor.school_id, setup.school);
    assert_eq!(req.actor.role, domain::Role::Director);
    assert!(req.actor.permissions.contains(&domain::Permission::ManageRoles));
    assert_eq!(req.tx.query("SELECT id FROM persons", &[]).await.unwrap().len(), 1);
    req.commit().await.unwrap();
    assert!(db::operator::begin_school_access(&mut app, &operator, setup.school, new_id()).await.unwrap().is_none());
    let console = db::operator::begin_console(&mut app, &operator, new_id()).await.unwrap().unwrap();
    for table in ["persons", "memberships", "students", "permission_grants"] {
        assert!(console.tx.query(&format!("SELECT * FROM {table}"), &[]).await.unwrap().is_empty(), "{table}");
    }
    console.commit().await.unwrap();
}
