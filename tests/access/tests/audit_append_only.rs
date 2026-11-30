//! The audit trail is append-only (feature 001 T035; constitution IV; research R8).

use access_tests::{TestDb, new_id, sqlstate};
use db::audit::{AuditEvent, audit, audit_many};
use seed::ids;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_role_can_append_and_read_but_not_change_or_remove() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    let entity = new_id();
    audit(
        &request.tx,
        &request,
        request.request_id,
        &AuditEvent::new("grant.created", "permission_grant", entity).reason("test"),
    )
    .await
    .unwrap();
    let rows = request
        .tx
        .query("SELECT actor_kind::text, actor_membership_id FROM audit_events WHERE entity_id = $1", &[&entity])
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<_, String>(0), "user");
    assert_eq!(rows[0].get::<_, uuid::Uuid>(1), ids::MEMBERSHIP_SIDR_DIRECTOR);
    request.commit().await.unwrap();

    for statement in [
        "UPDATE audit_events SET reason = 'rewritten'",
        "DELETE FROM audit_events",
        "TRUNCATE audit_events",
    ] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let err = request.tx.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn not_even_the_owner_can_change_or_remove_events() {
    let Some(db) = TestDb::start().await else { return };
    let before: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    assert!(before > 0);

    for statement in [
        "UPDATE audit_events SET reason = 'rewritten'",
        "UPDATE audit_events SET changes = '{}'",
        "DELETE FROM audit_events",
        "TRUNCATE audit_events",
    ] {
        let err = db.owner.batch_execute(statement).await.expect_err(statement);
        let message = err.as_db_error().map(|d| d.message().to_string()).unwrap_or_default();
        assert!(message.contains("append-only"), "{statement}: {err} / {message}");
    }
    let after: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    assert_eq!(before, after);
    let rewritten: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE reason = 'rewritten'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(rewritten, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn audit_many_writes_every_event_in_the_request_transaction() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (a, b) = (new_id(), new_id());
    let events = [
        AuditEvent::new("membership.ended", "membership", a)
            .reason("left the school")
            .change("status", "active".into(), "ended".into()),
        AuditEvent::new("settings.updated", "school", b).change("name_ar", "أ".into(), "ب".into()),
    ];
    audit_many(&request.tx, &request, request.request_id, &events).await.unwrap();
    let rows = request
        .tx
        .query("SELECT action, reason, changes::text FROM audit_events WHERE request_id = $1 ORDER BY action", &[&request.request_id])
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<_, String>(0), "membership.ended");
    assert_eq!(rows[0].get::<_, Option<String>>(1).as_deref(), Some("left the school"));
    assert!(rows[0].get::<_, String>(2).contains("\"status\": [\"active\", \"ended\"]"));

    // Rolled back with the request: an event never outlives its change.
    let request_id = request.request_id;
    drop(request);
    let n: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE request_id = $1", &[&request_id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(n, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ends_and_revocations_need_a_reason() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for action in ["membership.ended", "grant.revoked", "attendance.corrected"] {
        let err = audit(&request.tx, &request, request.request_id, &AuditEvent::new(action, "x", new_id()))
            .await
            .expect_err(action);
        assert!(err.to_string().contains("needs a reason"), "{err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn events_of_another_school_cannot_be_written_or_read() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = request
        .tx
        .execute(
            "INSERT INTO audit_events (school_id, actor_kind, action, entity_type, entity_id, request_id) \
             VALUES ($1, 'user', 'x.y', 'x', $2, $3)",
            &[&ids::NOUR, &new_id(), &new_id()],
        )
        .await
        .expect_err("event for another school");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"));
}
