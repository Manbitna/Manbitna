//! The operator console entry (feature 001 T079; `app.begin_operator_console`): no school, school
//! metadata and usage only. And the end of support grants (053 FR-001): nothing creates, changes or
//! rests on one, and a school still reads the past ones.

use access_tests::{TestDb, new_id, new_token_hash, sqlstate};
use chrono::{Duration, Utc};
use db::operator::{begin_console, is_operator, schools};
use db::support::{list, operators};
use seed::ids;

/// A live session of the platform operator; returns its token hash.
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
async fn the_console_entry_has_no_school_and_shows_metadata_and_usage_only() {
    let Some(db) = TestDb::start().await else { return };
    let token = operator_session(&db).await;
    assert!(is_operator(&mut db.app().await, &token).await.unwrap());

    let mut conn = db.app().await;
    let console = begin_console(&mut conn, &token, new_id()).await.unwrap().expect("an operator");
    assert_eq!(console.account_id, ids::ACCOUNT_OPERATOR);
    // Metadata of every school.
    let list = schools(&console.tx, None).await.unwrap();
    let slugs: Vec<&str> = list.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(slugs.len(), 2);
    assert!(slugs.contains(&"sidr") && slugs.contains(&"nour"));
    let one = schools(&console.tx, Some(ids::SIDR)).await.unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].status, "active");

    // No school record is reachable: every tenant table is empty in this context.
    for table in ["persons", "memberships", "invitations", "permission_grants", "support_grants", "audit_events", "campuses"] {
        let n: i64 = console.tx.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0);
        assert_eq!(n, 0, "{table}");
    }
    // Usage is readable here (and writing is not: the transaction is read only).
    db::usage::usage_summary(&console.tx, Utc::now().date_naive() - Duration::days(7), Utc::now().date_naive()).await.unwrap();
    assert!(db::usage::record_usage(&console.tx, Utc::now().date_naive(), "emails_sent", 1).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_console_entry_and_its_functions_refuse_everyone_else() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;

    // A member's session, a stranger's and an expired one.
    let member = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(begin_console(&mut conn, &member, new_id()).await.unwrap().is_none());
    assert!(begin_console(&mut conn, &new_token_hash(), new_id()).await.unwrap().is_none());
    assert!(!is_operator(&mut conn, &member).await.unwrap());
    let token = operator_session(&db).await;
    db.owner.execute("UPDATE auth_sessions SET revoked_at = now(), revoked_reason = 'sign out' WHERE token_hash = $1", &[&token]).await.unwrap();
    assert!(begin_console(&mut conn, &token, new_id()).await.unwrap().is_none(), "a signed-out operator");
    // A removed operator.
    let token = operator_session(&db).await;
    db.owner.execute("UPDATE platform_operators SET removed_at = now()", &[]).await.unwrap();
    assert!(begin_console(&mut conn, &token, new_id()).await.unwrap().is_none());
    db.owner.execute("UPDATE platform_operators SET removed_at = NULL", &[]).await.unwrap();

    // The metadata function is for the console context alone: no context and a member.
    let err = schools(&conn, None).await.expect_err("no context");
    assert!(err.to_string().contains("42501"), "{err}");
    let mut member_conn = db.app().await;
    let director = db.act_as(&mut member_conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = schools(&director.tx, None).await.expect_err("a member");
    assert!(err.to_string().contains("42501"), "{err}");
    drop(director);
    // And the console context cannot be taken twice in one transaction.
    let token = operator_session(&db).await;
    let mut conn = db.app().await;
    let console = begin_console(&mut conn, &token, new_id()).await.unwrap().unwrap();
    let second = console
        .tx
        .query("SELECT * FROM app.begin_operator_console($1)", &[&token])
        .await
        .expect_err("once per transaction");
    assert_eq!(sqlstate(&second).as_deref(), Some("55000"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_those_who_manage_the_school_list_the_support_operators() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let list = operators(&director.tx).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].account_id, ids::ACCOUNT_OPERATOR);
    drop(director);
    for membership in [ids::MEMBERSHIP_SIDR_YUSUF, ids::MEMBERSHIP_SIDR_AMINA_TEACHER] {
        let mut conn = db.app().await;
        let who = db.act_as(&mut conn, membership).await;
        let err = operators(&who.tx).await.expect_err("not a manager");
        assert!(err.to_string().contains("42501"), "{membership}: {err}");
    }
    let err = operators(&db.app().await).await.expect_err("no context");
    assert!(err.to_string().contains("42501"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_school_reads_past_grants_and_can_grant_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    list(&director.tx, 10).await.unwrap();
    let err = director
        .tx
        .execute(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES (app.uuid_v7(), $1, $2, 'fictional', $3, now(), now() + interval '1 hour')",
            &[&ids::SIDR, &ids::ACCOUNT_OPERATOR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("no new grants");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    drop(director);
    let gone: i64 = db
        .owner
        .query_one("SELECT count(*) FROM pg_proc WHERE proname = 'begin_operator_request'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(gone, 0);
}
