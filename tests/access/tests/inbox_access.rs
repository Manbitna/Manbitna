//! FR-002, FR-006 and FR-026. Scope is enforced across request roles and outbound work.
use access_tests::{TestDb, inbox as fixtures, new_id};
use db::context::begin_job;
use db::inbox::{self, NoticeView, dispatch};
use domain::inbox::{Flags, Selection};
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn device_credentials_are_revoked_with_the_session_and_dispatch_identity_survives_purge() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let session = req.actor.session_id;
    let reg = dispatch::register(
        &req,
        dispatch::Device::Fcm("fictional-device-001"),
        new_id(),
    )
    .await
    .unwrap();
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    assert_eq!(
        dispatch::preferences(&req).await.unwrap().registrations,
        vec![reg]
    );
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence)
        .await
        .unwrap()
        .unwrap();
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(
        dispatch::expand(&job, intent)
            .await
            .unwrap()
            .dispatches
            .is_empty()
    );
    job.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    assert_eq!(work.dispatches.len(), 1);
    let id = work.dispatches[0];
    job.commit().await.unwrap();

    db.owner.execute(
        "UPDATE auth_sessions SET revoked_at = now(), revoked_reason = 'sign out' WHERE id = $1",
        &[&session],
    ).await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let (_, pending) = dispatch::recover(&job).await.unwrap();
    assert_eq!(pending, vec![id]);
    let claim = dispatch::claim(&job, id, new_id()).await.unwrap();
    assert!(
        claim.target.is_none(),
        "a revoked session cannot reach its push destination"
    );
    let fallback = claim.fallback.unwrap();
    let email = dispatch::claim(&job, fallback, new_id())
        .await
        .unwrap()
        .target
        .unwrap();
    assert!(email.kind.is_none());
    dispatch::finish(&job, &email, dispatch::Completion::Accepted)
        .await
        .unwrap();
    job.commit().await.unwrap();

    let row = db.owner.query_one(
        "SELECT d.target_id, d.registration_id, d.state FROM inbox_dispatches d WHERE d.id = $1", &[&id],
    ).await.unwrap();
    assert_eq!(row.get::<_, uuid::Uuid>(0), reg);
    assert!(row.get::<_, Option<uuid::Uuid>>(1).is_none());
    assert_eq!(row.get::<_, &str>(2), "skipped");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_context_and_wrong_school_cannot_follow_notice_or_delivery_references() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    req.commit().await.unwrap();
    let recipient =
        fixtures::notice_recipient(&db, notice.id, family::MEMBERSHIP_SIDR_FATIMA).await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(
        dispatch::linked_notice(&req, recipient)
            .await
            .unwrap()
            .is_none()
    );
    assert!(inbox::get_notice(&req, notice.id).await.unwrap().is_none());
    let list = inbox::list_notices(&req, NoticeView::Received, None, None, 25)
        .await
        .unwrap();
    assert!(list.items.is_empty() && list.unread_count == 0);
    req.commit().await.unwrap();

    // Leaving the transaction removes the unforgeable context on the same connection.
    for table in [
        "inbox_notices",
        "inbox_recipients",
        "inbox_live_paths",
        "inbox_alert_intents",
        "inbox_reminders",
        "inbox_devices",
        "inbox_email_preferences",
        "inbox_dispatches",
    ] {
        let count: i64 = conn
            .query_one(&format!("SELECT count(*) FROM {table}"), &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 0, "{table}");
    }
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    let found = job
        .tx
        .query(
            "SELECT * FROM app.inbox_delivery_account($1)",
            &[&family::MEMBERSHIP_SIDR_FATIMA],
        )
        .await
        .unwrap();
    assert!(found.is_empty());
    job.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scoped_cover_grant_stops_authorizing_publication_when_it_expires() {
    use db::inbox::Refusal;
    use domain::inbox::GroupRecipients;
    use seed::scheduling::groups::ids as group;

    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let membership = family::MEMBERSHIP_SIDR_TEACHER2;
    let grant = new_id();
    db.owner.execute(
        "INSERT INTO permission_grants (id, school_id, membership_id, permission, scope, granted_at, ends_at, reason, granted_by)
         VALUES ($1, $2, $3, 'cover_announcements', jsonb_build_object('group_id', $4::uuid),
                 now() - interval '1 day', now() + interval '1 day', 'Fictional group cover', $5)",
        &[&grant, &ids::SIDR, &membership, &group::SIDR_FIRST_A, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    let notice = fixtures::publish(
        &req,
        Selection::Groups {
            ids: vec![group::SIDR_FIRST_A],
            recipients: Some(GroupRecipients::Guardians),
        },
        Flags::default(),
    )
    .await;
    assert!(
        !inbox::recipient_status(&req, notice.id, None, 25)
            .await
            .unwrap()
            .is_empty()
    );
    req.commit().await.unwrap();
    db.owner
        .execute(
            "UPDATE permission_grants SET ends_at = now() - interval '1 minute' WHERE id = $1",
            &[&grant],
        )
        .await
        .unwrap();
    let req = db.act_as(&mut conn, membership).await;
    assert!(matches!(
        inbox::recipient_status(&req, notice.id, None, 25).await,
        Err(Refusal::Missing)
    ));
    assert!(
        inbox::list_notices(&req, NoticeView::Sent, None, None, 25)
            .await
            .unwrap()
            .items
            .is_empty()
    );
    req.commit().await.unwrap();
}
