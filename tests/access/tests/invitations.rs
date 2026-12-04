//! Invitations (feature 001 T036, US1; FR-006, FR-007, FR-020; data-model.md Invitation): they are
//! single-use, expire after 7 days and can be revoked; creating, revoking, resending and accepting
//! each write one `invitation.*` audit event with the actor and the time.
//!
//! The tests act as the application does: the Sidr director on a `manbitna_app` connection creates
//! the invitation through `db::invitations`, and a person with no session accepts it through
//! `app.accept_invitation`. The token itself never reaches the database, so a stand-in for its
//! SHA-256 is all that is passed around.

use access_tests::{TestDb, new_id, new_token_hash};
use chrono::{DateTime, Duration, Utc};
use db::auth::{ClientKind, accept_invitation, invitation_preview};
use db::invitations::{InvitationState, InviteError, NewInvitation, create, resend, revoke};
use db::persons::{NewPerson, insert_person};
use domain::auth::{INVITATION_VALIDITY_DAYS, invitation_expires_at};
use domain::{Permission, Role};
use seed::ids;
use tokio_postgres::Client;
use uuid::Uuid;

fn hash32() -> [u8; 32] {
    <[u8; 32]>::try_from(new_token_hash()).expect("32 bytes")
}

/// The Sidr director makes a person with an email address and invites them as `role`. Returns the
/// invitation id, the membership id, the person id and the token hash.
async fn invite(
    db: &TestDb,
    app: &mut Client,
    email: &str,
    role: Role,
    grants: &[Permission],
) -> (Uuid, Uuid, Uuid, [u8; 32]) {
    let req = db.act_as(app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let person_id = new_id();
    insert_person(
        &req.tx,
        ids::SIDR,
        &NewPerson {
            id: person_id,
            name_ar: Some("هالة رشيد"),
            name_latin: Some("Hala Rashid"),
            email: Some(email),
        },
    )
    .await
    .unwrap();
    let (invitation_id, membership_id, token_hash) = (new_id(), new_id(), hash32());
    create(
        &req,
        &NewInvitation {
            invitation_id,
            membership_id,
            person_id,
            role,
            token_hash,
            expires_at: invitation_expires_at(Utc::now()),
            starts_on: None,
            ends_on: None,
            grants,
        },
    )
    .await
    .unwrap();
    req.commit().await.unwrap();
    (invitation_id, membership_id, person_id, token_hash)
}

async fn accept(app: &Client, token_hash: &[u8; 32]) -> usize {
    accept_invitation(app, token_hash, &new_token_hash(), ClientKind::Web, Some("test"))
        .await
        .unwrap()
        .len()
}

struct Event {
    action: String,
    entity_type: String,
    reason: Option<String>,
    actor_kind: String,
    actor_account: Option<Uuid>,
    actor_membership: Option<Uuid>,
    occurred_at: DateTime<Utc>,
    changes: serde_json::Value,
}

/// The `invitation.*` events about one invitation, oldest first.
async fn events(db: &TestDb, invitation_id: Uuid) -> Vec<Event> {
    db.owner
        .query(
            "SELECT action, entity_type, reason, actor_kind::text, actor_account_id, actor_membership_id, \
                    occurred_at, changes \
               FROM audit_events WHERE entity_id = $1 AND action LIKE 'invitation.%' ORDER BY occurred_at, id",
            &[&invitation_id],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| Event {
            action: r.get(0),
            entity_type: r.get(1),
            reason: r.get(2),
            actor_kind: r.get(3),
            actor_account: r.get(4),
            actor_membership: r.get(5),
            occurred_at: r.get(6),
            changes: r.get(7),
        })
        .collect()
}

async fn status_of(db: &TestDb, invitation_id: Uuid) -> String {
    db.owner
        .query_one("SELECT status::text FROM invitations WHERE id = $1", &[&invitation_id])
        .await
        .unwrap()
        .get(0)
}

async fn membership_status(db: &TestDb, membership_id: Uuid) -> String {
    db.owner
        .query_one("SELECT status::text FROM memberships WHERE id = $1", &[&membership_id])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitation_is_created_pending_for_seven_days_and_audited_once() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let (invitation_id, membership_id, _, token_hash) =
        invite(&db, &mut app, "hala@example.test", Role::Teacher, &[]).await;

    assert_eq!(status_of(&db, invitation_id).await, "pending");
    assert_eq!(membership_status(&db, membership_id).await, "invited");
    let row = db
        .owner
        .query_one(
            "SELECT 0, token_hash, created_by, email::text FROM invitations WHERE id = $1",
            &[&invitation_id],
        )
        .await
        .unwrap();
    let validity_seconds: f64 = db
        .owner
        .query_one(
            "SELECT extract(epoch FROM expires_at - created_at)::float8 FROM invitations WHERE id = $1",
            &[&invitation_id],
        )
        .await
        .unwrap()
        .get(0);
    let seven_days = (INVITATION_VALIDITY_DAYS * 24 * 3600) as f64;
    assert!((validity_seconds - seven_days).abs() < 60.0, "expires 7 days after creation: {validity_seconds}");
    assert_eq!(row.get::<_, Vec<u8>>(1), token_hash.to_vec(), "only the hash is stored");
    assert_eq!(row.get::<_, Option<Uuid>>(2), Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(row.get::<_, String>(3), "hala@example.test");

    // One invitation event, with the actor and the time.
    let events = events(&db, invitation_id).await;
    assert_eq!(events.len(), 1, "exactly one invitation.* event");
    let e = &events[0];
    assert_eq!((e.action.as_str(), e.entity_type.as_str()), ("invitation.created", "invitation"));
    assert_eq!(e.actor_kind, "user");
    assert_eq!(e.actor_membership, Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(e.actor_account, Some(ids::ACCOUNT_SIDR_DIRECTOR));
    assert!(Utc::now() - e.occurred_at < Duration::minutes(1));
    assert_eq!(e.changes["invitation.status"], serde_json::json!([null, "pending"]));
    assert_eq!(e.changes["membership.role"], serde_json::json!([null, "teacher"]));
    assert!(!e.changes.to_string().contains(&format!("{token_hash:?}")), "no token in the trail");
    // A teacher gets no grants by default.
    let grants: i64 = db
        .owner
        .query_one("SELECT count(*) FROM permission_grants WHERE membership_id = $1", &[&membership_id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(grants, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn initial_grants_and_role_defaults_are_given_and_audited() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    // A director gets the role defaults; the extra grant is added once even if repeated.
    let (invitation_id, membership_id, ..) = invite(
        &db,
        &mut app,
        "second.director@example.test",
        Role::Director,
        &[Permission::ContactVisibility, Permission::CoverAnnouncements],
    )
    .await;
    let granted: Vec<String> = db
        .owner
        .query(
            "SELECT permission::text FROM permission_grants WHERE membership_id = $1 ORDER BY permission::text",
            &[&membership_id],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(granted, ["contact_visibility", "cover_announcements", "manage_roles", "tuition"]);
    let grant_events: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE action = 'grant.created' AND changes->'membership_id'->>1 = $1::text",
            &[&membership_id.to_string()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(grant_events, 4, "one grant.created per grant");
    assert_eq!(events(&db, invitation_id).await.len(), 1, "still one invitation.* event");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitation_is_single_use_and_accepting_it_is_audited_once() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let (invitation_id, membership_id, _, token_hash) =
        invite(&db, &mut app, "hala@example.test", Role::Teacher, &[]).await;

    // Before it is opened, anyone with the link may see which school and role it offers.
    let preview = invitation_preview(&app, &token_hash, Some("sidr")).await.unwrap().expect("a pending link has a preview");
    assert_eq!((preview.school_slug.as_str(), preview.role.as_str()), ("sidr", "teacher"));
    assert_eq!(preview.person_name_ar.as_deref(), Some("هالة رشيد"));

    assert_eq!(accept(&app, &token_hash).await, 1, "the session and the new membership");
    assert_eq!(status_of(&db, invitation_id).await, "accepted");
    assert_eq!(membership_status(&db, membership_id).await, "active");
    assert_eq!(accept(&app, &token_hash).await, 0, "a second use does nothing");
    assert!(invitation_preview(&app, &token_hash, None).await.unwrap().is_none(), "a used link has no preview");

    let events = events(&db, invitation_id).await;
    let actions: Vec<&str> = events.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(actions, ["invitation.created", "invitation.accepted"], "accepting added exactly one event");
    let accepted = &events[1];
    assert_eq!(accepted.actor_kind, "user");
    assert!(accepted.actor_account.is_some(), "the new account accepted it");
    assert_eq!(accepted.actor_membership, Some(membership_id));
    assert!(Utc::now() - accepted.occurred_at < Duration::minutes(1));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitation_past_seven_days_cannot_be_accepted() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let (invitation_id, membership_id, _, token_hash) =
        invite(&db, &mut app, "hala@example.test", Role::Teacher, &[]).await;

    // Eight days later.
    db.owner
        .execute(
            "UPDATE invitations SET created_at = now() - interval '8 days', expires_at = now() - interval '1 day' WHERE id = $1",
            &[&invitation_id],
        )
        .await
        .unwrap();
    assert!(invitation_preview(&app, &token_hash, None).await.unwrap().is_none());
    assert_eq!(accept(&app, &token_hash).await, 0);
    assert_eq!(status_of(&db, invitation_id).await, "expired", "marked when the link was opened");
    assert_eq!(membership_status(&db, membership_id).await, "invited", "nobody got in");
    let accepted = events(&db, invitation_id).await.iter().filter(|e| e.action == "invitation.accepted").count();
    assert_eq!(accepted, 0);

    // The last second of the seventh day still works.
    let mut app2 = db.app().await;
    let (id2, _, _, hash2) = invite(&db, &mut app2, "nour@example.test", Role::Teacher, &[]).await;
    db.owner
        .execute(
            "UPDATE invitations SET created_at = now() - interval '7 days' + interval '1 minute', \
                    expires_at = now() + interval '1 minute' WHERE id = $1",
            &[&id2],
        )
        .await
        .unwrap();
    assert_eq!(accept(&app2, &hash2).await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_revoked_invitation_stops_working_and_is_audited_once_with_its_reason() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let (invitation_id, membership_id, person_id, token_hash) =
        invite(&db, &mut app, "hala@example.test", Role::Teacher, &[]).await;

    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let record = revoke(&req, invitation_id, "wrong address").await.unwrap();
    assert_eq!(record.state, InvitationState::Revoked);
    req.commit().await.unwrap();

    assert_eq!(status_of(&db, invitation_id).await, "revoked");
    assert!(invitation_preview(&app, &token_hash, None).await.unwrap().is_none());
    assert_eq!(accept(&app, &token_hash).await, 0, "the link no longer works");
    assert_eq!(membership_status(&db, membership_id).await, "ended", "no invitation left for the membership");

    let events = events(&db, invitation_id).await;
    assert_eq!(events.len(), 2);
    let revoked = &events[1];
    assert_eq!(revoked.action, "invitation.revoked");
    assert_eq!(revoked.reason.as_deref(), Some("wrong address"));
    assert_eq!(revoked.actor_membership, Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert!(Utc::now() - revoked.occurred_at < Duration::minutes(1));

    // Revoking twice is refused, and the role can be offered again.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(revoke(&req, invitation_id, "again").await, Err(InviteError::NotOpen)));
    drop(req);
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let again = create(
        &req,
        &NewInvitation {
            invitation_id: new_id(),
            membership_id: new_id(),
            person_id,
            role: Role::Teacher,
            token_hash: hash32(),
            expires_at: invitation_expires_at(Utc::now()),
            starts_on: None,
            ends_on: None,
            grants: &[],
        },
    )
    .await
    .unwrap();
    assert_eq!(again.state, InvitationState::Pending);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn resending_replaces_the_link_and_is_audited_once() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let (old_id, membership_id, person_id, old_hash) =
        invite(&db, &mut app, "hala@example.test", Role::Teacher, &[]).await;

    // The office corrects the address, then sends a new link: it goes to the corrected address.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let change = db::persons::set_person_email(&req.tx, person_id, Some("hala.rashid@example.test"))
        .await
        .unwrap();
    assert_eq!(change, db::persons::EmailChange::Changed { old: Some("hala@example.test".into()) });
    let (new_id_, new_hash) = (new_id(), hash32());
    let record = resend(&req, old_id, new_id_, new_hash, invitation_expires_at(Utc::now())).await.unwrap();
    assert_eq!(record.state, InvitationState::Pending);
    assert_eq!((record.membership_id, record.email.as_str()), (membership_id, "hala.rashid@example.test"));
    req.commit().await.unwrap();

    assert_eq!(status_of(&db, old_id).await, "revoked");
    assert_eq!(status_of(&db, new_id_).await, "pending");
    assert_eq!(accept(&app, &old_hash).await, 0, "the old link stops working");
    assert_eq!(membership_status(&db, membership_id).await, "invited", "the membership is not ended by a resend");

    let resent = events(&db, new_id_).await;
    assert_eq!(resent.len(), 1, "one invitation.* event for the resend");
    assert_eq!(resent[0].action, "invitation.resent");
    assert_eq!(resent[0].actor_membership, Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(resent[0].changes["invitation.replaces"][1], serde_json::json!(old_id.to_string()));
    assert!(Utc::now() - resent[0].occurred_at < Duration::minutes(1));

    assert_eq!(accept(&app, &new_hash).await, 1, "the new link works");
    let accepted = events(&db, new_id_).await;
    assert_eq!(accepted.last().map(|e| e.action.as_str()), Some("invitation.accepted"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_expired_invitation_can_be_resent_but_an_accepted_one_cannot() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let (expired_id, _, _, _) = invite(&db, &mut app, "a@example.test", Role::Teacher, &[]).await;
    db.owner
        .execute(
            "UPDATE invitations SET created_at = now() - interval '9 days', expires_at = now() - interval '2 days' WHERE id = $1",
            &[&expired_id],
        )
        .await
        .unwrap();
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let fresh = resend(&req, expired_id, new_id(), hash32(), invitation_expires_at(Utc::now())).await.unwrap();
    assert_eq!(fresh.state, InvitationState::Pending);
    req.commit().await.unwrap();

    let (accepted_id, _, _, hash) = invite(&db, &mut app, "b@example.test", Role::Teacher, &[]).await;
    assert_eq!(accept(&app, &hash).await, 1);
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(
        resend(&req, accepted_id, new_id(), hash32(), invitation_expires_at(Utc::now())).await,
        Err(InviteError::NotOpen)
    ));
    assert!(matches!(revoke(&req, accepted_id, "late").await, Err(InviteError::NotOpen)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_needs_an_address_and_cannot_invite_twice_or_across_schools() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // A person with no email cannot be invited (FR-008).
    let no_email = new_id();
    insert_person(
        &req.tx,
        ids::SIDR,
        &NewPerson { id: no_email, name_ar: Some("بلا بريد"), name_latin: None, email: None },
    )
    .await
    .unwrap();
    let attempt = |person_id: Uuid, role: Role| NewInvitation {
        invitation_id: new_id(),
        membership_id: new_id(),
        person_id,
        role,
        token_hash: hash32(),
        expires_at: invitation_expires_at(Utc::now()),
        starts_on: None,
        ends_on: None,
        grants: &[],
    };
    assert!(matches!(create(&req, &attempt(no_email, Role::Teacher)).await, Err(InviteError::NoEmail)));

    // Amina is already a Sidr teacher.
    assert!(matches!(
        create(&req, &attempt(ids::PERSON_SIDR_AMINA, Role::Teacher)).await,
        Err(InviteError::MembershipExists)
    ));
    // A person of the other school does not exist here (row-level security).
    assert!(matches!(
        create(&req, &attempt(ids::PERSON_NOUR_HUDA, Role::Teacher)).await,
        Err(InviteError::NotFound)
    ));
    // A window must end after it starts.
    let mut window = attempt(ids::PERSON_SIDR_YUSUF, Role::Teacher);
    window.starts_on = chrono::NaiveDate::from_ymd_opt(2027, 1, 10);
    window.ends_on = chrono::NaiveDate::from_ymd_opt(2027, 1, 10);
    assert!(matches!(create(&req, &window).await, Err(InviteError::InvalidWindow)));
    window.ends_on = chrono::NaiveDate::from_ymd_opt(2027, 1, 11);
    assert_eq!(create(&req, &window).await.unwrap().state, InvitationState::Pending);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_membership_window_is_stored_on_the_pending_membership() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (membership_id, invitation_id) = (new_id(), new_id());
    create(
        &req,
        &NewInvitation {
            invitation_id,
            membership_id,
            person_id: ids::PERSON_SIDR_YUSUF,
            role: Role::Teacher,
            token_hash: hash32(),
            expires_at: invitation_expires_at(Utc::now()),
            starts_on: chrono::NaiveDate::from_ymd_opt(2027, 1, 10),
            ends_on: chrono::NaiveDate::from_ymd_opt(2027, 1, 24),
            grants: &[],
        },
    )
    .await
    .unwrap();
    req.commit().await.unwrap();
    let row = db
        .owner
        .query_one("SELECT starts_on::text, ends_on::text, status::text FROM memberships WHERE id = $1", &[&membership_id])
        .await
        .unwrap();
    assert_eq!(
        (row.get::<_, String>(0), row.get::<_, Option<String>>(1), row.get::<_, String>(2)),
        ("2027-01-10".to_string(), Some("2027-01-24".to_string()), "invited".to_string())
    );
    let e = events(&db, invitation_id).await;
    assert_eq!(e[0].changes["membership.ends_on"], serde_json::json!([null, "2027-01-24"]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_school_cannot_see_or_change_an_invitation() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let (invitation_id, ..) = invite(&db, &mut app, "hala@example.test", Role::Teacher, &[]).await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(db::invitations::get(&req.tx, invitation_id).await.unwrap().is_none());
    assert!(matches!(revoke(&req, invitation_id, "not yours").await, Err(InviteError::NotFound)));
    assert!(matches!(
        resend(&req, invitation_id, new_id(), hash32(), invitation_expires_at(Utc::now())).await,
        Err(InviteError::NotFound)
    ));
}
