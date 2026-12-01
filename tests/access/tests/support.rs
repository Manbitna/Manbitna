//! Platform support with a school-approved, time-limited grant, and the operator console entry
//! (feature 001 T079, US7; FR-021, FR-022; quickstart V14; data-model.md `Support grant.ends_at`,
//! `.purpose`, `.operator_account_id`, "Database functions"):
//!
//! - operators are refused without a grant;
//! - a grant needs a purpose and an active platform operator, and its creation and revocation are audited;
//! - access is allowed during a grant, with one `support.access` audit entry per request;
//! - access is refused after expiry and after revocation;
//! - grants longer than 7 days are refused;
//! - the console entry (`app.begin_operator_console`) has no school: it lists school metadata and usage
//!   and reaches no school record.

use access_tests::{TestDb, new_id, new_token_hash, sqlstate};
use chrono::{Duration, Utc};
use db::operator::{begin_console, begin_school_access, is_operator, schools};
use db::persons::{PeopleQuery, list_people};
use db::support::{NewSupportGrant, SupportError, SupportState, create, list, operators, revoke};
use seed::ids;
use uuid::Uuid;

const PURPOSE: &str = "مساعدة في استيراد البيانات";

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

async fn access_events(db: &TestDb, school: Uuid) -> i64 {
    db.owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE action = 'support.access' AND school_id = $1 AND actor_kind = 'operator'",
            &[&school],
        )
        .await
        .unwrap()
        .get(0)
}

/// The Sidr director grants the operator `minutes` of access.
async fn grant(db: &TestDb, minutes: i64) -> Uuid {
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let now = Utc::now();
    let row = create(
        &director,
        &NewSupportGrant {
            id: new_id(),
            operator_account_id: ids::ACCOUNT_OPERATOR,
            purpose: PURPOSE,
            starts_at: now - Duration::minutes(1),
            ends_at: now + Duration::minutes(minutes),
        },
    )
    .await
    .expect("grants");
    director.commit().await.unwrap();
    row.id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_operator_is_refused_without_a_grant_and_nothing_is_audited() {
    let Some(db) = TestDb::start().await else { return };
    let token = operator_session(&db).await;
    let mut conn = db.app().await;
    // The fixture grants are expired; the operator has no standing access.
    assert!(begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().is_none());
    assert!(begin_school_access(&mut conn, &token, ids::NOUR, new_id()).await.unwrap().is_none());
    assert!(begin_school_access(&mut conn, &token, new_id(), new_id()).await.unwrap().is_none(), "an unknown school");
    assert_eq!(access_events(&db, ids::SIDR).await, 0);
    // A member's session is not an operator's, grant or no grant.
    grant(&db, 120).await;
    let member = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(begin_school_access(&mut conn, &member, ids::SIDR, new_id()).await.unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_grant_needs_a_purpose_an_active_operator_and_at_most_seven_days() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let now = Utc::now();
    let new = |operator: Uuid, purpose: &'static str, hours: i64| NewSupportGrant {
        id: new_id(),
        operator_account_id: operator,
        purpose,
        starts_at: now - Duration::minutes(1),
        ends_at: now - Duration::minutes(1) + Duration::hours(hours),
    };
    for purpose in ["", "   ", "ab"] {
        assert!(
            matches!(create(&director, &new(ids::ACCOUNT_OPERATOR, purpose, 2)).await, Err(SupportError::PurposeRequired)),
            "{purpose:?}"
        );
    }
    // An account that is not an operator.
    assert!(matches!(create(&director, &new(ids::ACCOUNT_AMINA, PURPOSE, 2)).await, Err(SupportError::OperatorUnknown)));
    assert!(matches!(create(&director, &new(new_id(), PURPOSE, 2)).await, Err(SupportError::OperatorUnknown)));
    // Exactly seven days is the longest; a minute more is refused.
    assert!(matches!(create(&director, &new(ids::ACCOUNT_OPERATOR, PURPOSE, 7 * 24 + 1)).await, Err(SupportError::TooLong)));
    let mut backwards = new(ids::ACCOUNT_OPERATOR, PURPOSE, 2);
    backwards.ends_at = now - Duration::minutes(1);
    assert!(matches!(create(&director, &backwards).await, Err(SupportError::WindowInvalid)));
    let mut past = new(ids::ACCOUNT_OPERATOR, PURPOSE, 2);
    past.starts_at = now - Duration::hours(5);
    past.ends_at = now - Duration::hours(3);
    assert!(matches!(create(&director, &past).await, Err(SupportError::EndsInPast)));
    let week = create(&director, &new(ids::ACCOUNT_OPERATOR, PURPOSE, 7 * 24)).await.expect("seven days");
    assert_eq!(week.state, SupportState::Active);
    director.commit().await.unwrap();

    // The table agrees for a writer that skips the function (and a removed operator is no operator).
    let too_long = db
        .owner
        .execute(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES ($1, $2, $3, 'x', $4, now(), now() + interval '8 days')",
            &[&new_id(), &ids::SIDR, &ids::ACCOUNT_OPERATOR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("8 days");
    assert_eq!(sqlstate(&too_long).as_deref(), Some("23514"));
    db.owner.execute("UPDATE platform_operators SET removed_at = now()", &[]).await.unwrap();
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(create(&director, &new(ids::ACCOUNT_OPERATOR, PURPOSE, 2)).await, Err(SupportError::OperatorUnknown)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creating_and_revoking_a_support_grant_are_audited_with_actor_and_reason() {
    let Some(db) = TestDb::start().await else { return };
    let id = grant(&db, 120).await;
    let created = db
        .owner
        .query_one(
            "SELECT actor_membership_id, actor_kind::text, reason, changes FROM audit_events \
              WHERE action = 'support_grant.created' AND entity_id = $1",
            &[&id],
        )
        .await
        .unwrap();
    assert_eq!(created.get::<_, Option<Uuid>>(0), Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(created.get::<_, String>(1), "user");
    assert_eq!(created.get::<_, Option<String>>(2).as_deref(), Some(PURPOSE));
    let changes: serde_json::Value = created.get(3);
    assert_eq!(changes["operator"][1], "…@example.test", "the operator's address is redacted in the trail");
    assert!(!changes.to_string().contains("operator@example.test"));

    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for reason in ["", "ab"] {
        assert!(matches!(revoke(&director, id, reason).await, Err(SupportError::PurposeRequired)));
    }
    let revoked = revoke(&director, id, "اكتملت المساعدة").await.expect("revokes");
    assert_eq!(revoked.state, SupportState::Revoked);
    assert!(matches!(revoke(&director, id, "اكتملت المساعدة").await, Err(SupportError::NotOpen)));
    assert!(matches!(revoke(&director, new_id(), "اكتملت المساعدة").await, Err(SupportError::NotFound)));
    director.commit().await.unwrap();
    let events: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'support_grant.revoked' AND entity_id = $1 AND reason = 'اكتملت المساعدة'", &[&id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(events, 1);

    // Another school cannot see or revoke it.
    let mut conn = db.app().await;
    let nour = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(list(&nour.tx, "Europe/Paris", 50).await.unwrap().iter().all(|g| g.id != id));
    assert!(matches!(revoke(&nour, id, "محاولة").await, Err(SupportError::NotFound)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn access_during_a_grant_is_read_only_scoped_to_the_school_and_audited_once_per_request() {
    let Some(db) = TestDb::start().await else { return };
    let token = operator_session(&db).await;
    let id = grant(&db, 120).await;

    // Allowed, and one `support.access` event for the request.
    let mut conn = db.app().await;
    let access = begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().expect("allowed");
    assert_eq!((access.school_id, access.support_grant_id, access.purpose.as_str()), (ids::SIDR, id, PURPOSE));
    let people = list_people(&access.tx, &PeopleQuery { limit: 50, ..PeopleQuery::default() }).await.unwrap();
    assert!(people.iter().any(|p| p.person_id == ids::PERSON_SIDR_AMINA), "the school's records are readable");
    assert!(people.iter().all(|p| p.person_id != ids::PERSON_NOUR_DIRECTOR), "and only this school's");
    // Read only: the database refuses a write, whatever a page does.
    let write = access.tx.execute("UPDATE persons SET name_ar = 'x'", &[]).await.expect_err("read only");
    assert_eq!(sqlstate(&write).as_deref(), Some("25006"));
    drop(access);
    assert_eq!(access_events(&db, ids::SIDR).await, 0, "the rolled-back request left no event");

    for expected in 1..=3 {
        let mut conn = db.app().await;
        let access = begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().expect("allowed");
        // A second entry in the same request raises and adds nothing.
        let again = access
            .tx
            .query("SELECT * FROM app.begin_operator_request($1, $2)", &[&token, &ids::SIDR])
            .await
            .expect_err("once per transaction");
        assert_eq!(sqlstate(&again).as_deref(), Some("55000"));
        drop(access);
        let mut conn = db.app().await;
        let access = begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().expect("allowed");
        access.commit().await.unwrap();
        assert_eq!(access_events(&db, ids::SIDR).await, expected, "one event per committed request");
    }
    let event = db
        .owner
        .query_one(
            "SELECT actor_account_id, entity_type, entity_id, reason FROM audit_events WHERE action = 'support.access' LIMIT 1",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(event.get::<_, Option<Uuid>>(0), Some(ids::ACCOUNT_OPERATOR));
    assert_eq!(event.get::<_, String>(1), "support_grant");
    assert_eq!(event.get::<_, Uuid>(2), id);
    assert_eq!(event.get::<_, Option<String>>(3).as_deref(), Some(PURPOSE), "the school sees the purpose");

    // The grant gives nothing in the other school.
    let mut conn = db.app().await;
    assert!(begin_school_access(&mut conn, &token, ids::NOUR, new_id()).await.unwrap().is_none());
    assert_eq!(access_events(&db, ids::NOUR).await, 0);

    // The school sees the accesses against the grant.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let row = list(&director.tx, "Africa/Algiers", 10).await.unwrap().into_iter().find(|g| g.id == id).unwrap();
    assert_eq!(row.accesses, 3);
    assert!(row.last_access.is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn access_is_refused_after_expiry_and_after_revocation() {
    let Some(db) = TestDb::start().await else { return };
    let token = operator_session(&db).await;
    // A grant that ends in two seconds ends by itself.
    db.owner
        .execute(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES ($1, $2, $3, $4, $5, now() - interval '1 minute', now() + interval '2 seconds')",
            &[&new_id(), &ids::SIDR, &ids::ACCOUNT_OPERATOR, &PURPOSE, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    assert!(begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().is_some());
    tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
    let mut conn = db.app().await;
    assert!(begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().is_none(), "expired");

    // A school that revokes ends the access at the operator's next request.
    let id = grant(&db, 120).await;
    let mut conn = db.app().await;
    assert!(begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().is_some());
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    revoke(&director, id, "اكتملت المساعدة").await.unwrap();
    director.commit().await.unwrap();
    let mut conn = db.app().await;
    assert!(begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().is_none(), "revoked");

    // A closed school is not opened either.
    let id = grant(&db, 120).await;
    let _ = id;
    db.owner.execute("UPDATE schools SET status = 'closed' WHERE id = $1", &[&ids::SIDR]).await.unwrap();
    let mut conn = db.app().await;
    assert!(begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_console_entry_has_no_school_and_shows_metadata_and_usage_only() {
    let Some(db) = TestDb::start().await else { return };
    let token = operator_session(&db).await;
    assert!(is_operator(&mut db.app().await, &token).await.unwrap());

    let mut conn = db.app().await;
    let console = begin_console(&mut conn, &token, new_id()).await.unwrap().expect("an operator");
    assert_eq!(console.account_id, ids::ACCOUNT_OPERATOR);
    // Metadata of every school, with no grant in force.
    let list = schools(&console.tx, None).await.unwrap();
    let slugs: Vec<&str> = list.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(slugs.len(), 2);
    assert!(slugs.contains(&"sidr") && slugs.contains(&"nour"));
    assert!(list.iter().all(|s| s.support_grant_ends_at.is_none()));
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
    drop(console);

    // A grant shows on the school's line, for this operator only.
    grant(&db, 120).await;
    let mut conn = db.app().await;
    let console = begin_console(&mut conn, &token, new_id()).await.unwrap().unwrap();
    let list = schools(&console.tx, None).await.unwrap();
    assert!(list.iter().find(|s| s.slug == "sidr").unwrap().support_grant_ends_at.is_some());
    assert!(list.iter().find(|s| s.slug == "nour").unwrap().support_grant_ends_at.is_none());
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

    // The metadata function is for the console context alone: no context, a member, and a school access.
    let err = schools(&conn, None).await.expect_err("no context");
    assert!(err.to_string().contains("42501"), "{err}");
    let mut member_conn = db.app().await;
    let director = db.act_as(&mut member_conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = schools(&director.tx, None).await.expect_err("a member");
    assert!(err.to_string().contains("42501"), "{err}");
    drop(director);
    grant(&db, 120).await;
    let mut conn = db.app().await;
    let access = begin_school_access(&mut conn, &token, ids::SIDR, new_id()).await.unwrap().expect("under a grant");
    let err = schools(&access.tx, None).await.expect_err("a school access is not the console");
    assert!(err.to_string().contains("42501"), "{err}");

    // And the console context cannot be taken twice in one transaction, nor after a member entry.
    drop(access);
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
    assert_eq!((list[0].account_id, list[0].active), (ids::ACCOUNT_OPERATOR, true));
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
