//! Sensitive permission grants (feature 001 T075, US6; FR-017, FR-018, FR-020; quickstart V12;
//! data-model.md `Permission grant.permission`, `.reason`, `.revoked_at`, `.granted_by`, `.scope`):
//!
//! - salary visibility is never a default, not even for directors;
//! - tuition without salary opens tuition only;
//! - grants and revocations require a reason (kept apart: `reason`, `revoked_reason`);
//! - only a holder of `manage_roles` grants, except the cover-desk exception;
//! - each grant and revocation writes one `grant.created` or `grant.revoked` audit event with actor
//!   and reason;
//! - a grant or a revocation takes effect on the holder's next request;
//! - a scoped grant never becomes a school-wide permission.

use access_tests::{TestDb, new_id, sqlstate};
use chrono::{Duration, Utc};
use db::context::Actor as DbActor;
use db::grants::{GrantError, GrantState, NewGrant, create, get, revoke};
use domain::{
    Action, Actor, Decision, DenyReason, GrantRequest, GrantRoute, Member, Permission, Resource, can, grant_route,
};
use seed::ids;
use serde_json::json;
use uuid::Uuid;

const REASON: &str = "مسؤولة عن الرسوم هذا الفصل";

fn member(a: &DbActor) -> Actor {
    Actor::Member(Member {
        school_id: a.school_id,
        membership_id: a.membership_id,
        person_id: a.person_id,
        role: a.role,
        grants: a.permissions.clone(),
    })
}

fn allowed(a: &DbActor, action: Action) -> bool {
    matches!(can(&member(a), action, &Resource::School(a.school_id)), Decision::Allow)
}

fn new_grant<'a>(membership: Uuid, permission: Permission, reason: &'a str) -> NewGrant<'a> {
    NewGrant {
        grant_id: new_id(),
        membership_id: membership,
        permission,
        group_id: None,
        ends_at: None,
        reason,
        route: GrantRoute::ManageRoles,
    }
}

/// The permissions a membership's next request carries.
async fn permissions_of(db: &TestDb, membership: Uuid) -> Vec<Permission> {
    let mut conn = db.app().await;
    db.act_as(&mut conn, membership).await.actor.permissions.clone()
}

async fn count_events(db: &TestDb, action: &str, entity: Uuid) -> i64 {
    db.owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = $1 AND entity_id = $2", &[&action, &entity])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn salary_visibility_is_never_a_default_not_even_for_directors() {
    let Some(db) = TestDb::start().await else { return };
    // The fixture director holds the director defaults and nothing more.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(
        director.actor.permissions,
        [Permission::ContactVisibility, Permission::ManageRoles, Permission::Tuition],
        "only the defaults, in the order the database returns them"
    );
    assert!(!director.actor.permissions.contains(&Permission::SalaryVisibility));
    assert!(!allowed(&director.actor, Action::ViewSalary), "the director cannot see salaries");
    assert!(allowed(&director.actor, Action::ViewTuition));

    // A new director invited by the platform's rules gets the same defaults.
    let rows = db
        .owner
        .query(
            "SELECT DISTINCT g.permission::text FROM permission_grants g JOIN memberships m ON m.id = g.membership_id \
              WHERE m.role = 'director'",
            &[],
        )
        .await
        .unwrap();
    let held: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    assert!(!held.contains(&"salary_visibility".to_string()), "{held:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tuition_without_salary_opens_tuition_only_from_the_next_request() {
    let Some(db) = TestDb::start().await else { return };
    let yusuf = ids::MEMBERSHIP_SIDR_YUSUF;

    let mut conn = db.app().await;
    let before = db.act_as(&mut conn, yusuf).await;
    assert!(!allowed(&before.actor, Action::ViewTuition));
    assert!(!allowed(&before.actor, Action::ViewSalary));
    drop(before);

    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let granted = create(&director, &new_grant(yusuf, Permission::Tuition, REASON)).await.expect("grants");
    assert_eq!(granted.state, GrantState::Active);
    assert_eq!(granted.reason, REASON);
    director.commit().await.unwrap();

    let mut conn = db.app().await;
    let after = db.act_as(&mut conn, yusuf).await;
    assert_eq!(after.actor.permissions, [Permission::Tuition]);
    assert!(allowed(&after.actor, Action::ViewTuition), "tuition opens");
    assert!(!allowed(&after.actor, Action::ViewSalary), "teacher pay stays closed");
    assert!(!allowed(&after.actor, Action::ViewContacts));
    drop(after);

    // Salary visibility is a separate grant: given on its own it opens pay and not the rest.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    create(&director, &new_grant(yusuf, Permission::SalaryVisibility, REASON)).await.unwrap();
    director.commit().await.unwrap();
    let mut conn = db.app().await;
    let both = db.act_as(&mut conn, yusuf).await;
    assert!(allowed(&both.actor, Action::ViewSalary));
    assert!(allowed(&both.actor, Action::ViewTuition));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_revocation_takes_effect_on_the_next_request_and_keeps_both_reasons() {
    let Some(db) = TestDb::start().await else { return };
    let yusuf = ids::MEMBERSHIP_SIDR_YUSUF;
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let grant = create(&director, &new_grant(yusuf, Permission::Tuition, REASON)).await.unwrap();
    director.commit().await.unwrap();
    assert_eq!(permissions_of(&db, yusuf).await, [Permission::Tuition]);

    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let revoked = revoke(&director, grant.grant_id, "انتهت مهمة الرسوم").await.expect("revokes");
    assert_eq!(revoked.state, GrantState::Revoked);
    director.commit().await.unwrap();

    assert!(permissions_of(&db, yusuf).await.is_empty(), "the next request no longer carries it");
    let row = db
        .owner
        .query_one(
            "SELECT reason, revoked_reason, revoked_by, revoked_at IS NOT NULL FROM permission_grants WHERE id = $1",
            &[&grant.grant_id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), REASON, "revoking never overwrites why it was granted");
    assert_eq!(row.get::<_, Option<String>>(1).as_deref(), Some("انتهت مهمة الرسوم"));
    assert_eq!(row.get::<_, Option<Uuid>>(2), Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert!(row.get::<_, bool>(3));

    // Revoking again, or a grant that never existed: refused.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(revoke(&director, grant.grant_id, REASON).await, Err(GrantError::NotActive)));
    assert!(matches!(revoke(&director, new_id(), REASON).await, Err(GrantError::NotFound)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn grants_and_revocations_require_a_reason() {
    let Some(db) = TestDb::start().await else { return };
    let yusuf = ids::MEMBERSHIP_SIDR_YUSUF;
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for reason in ["", "   ", "ab", "  a "] {
        assert!(
            matches!(create(&director, &new_grant(yusuf, Permission::Tuition, reason)).await, Err(GrantError::ReasonRequired)),
            "{reason:?}"
        );
    }
    let grant = create(&director, &new_grant(yusuf, Permission::Tuition, REASON)).await.unwrap();
    for reason in ["", "  ", "ab"] {
        assert!(matches!(revoke(&director, grant.grant_id, reason).await, Err(GrantError::ReasonRequired)), "{reason:?}");
    }
    director.commit().await.unwrap();

    // The table says the same, for a writer that skips the function.
    let missing = db
        .owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, reason) \
             VALUES ($1, $2, $3, 'tuition', '  ')",
            &[&new_id(), &ids::SIDR, &yusuf],
        )
        .await
        .expect_err("a blank reason");
    assert_eq!(sqlstate(&missing).as_deref(), Some("23514"));
    let no_revoke_reason = db
        .owner
        .execute("UPDATE permission_grants SET revoked_at = now() WHERE id = $1", &[&grant.grant_id])
        .await
        .expect_err("revoked with no reason");
    assert_eq!(sqlstate(&no_revoke_reason).as_deref(), Some("23514"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_holder_of_manage_roles_can_grant_and_only_the_cover_desk_exception_is_open_to_others() {
    let Some(db) = TestDb::start().await else { return };
    let request = |permission| GrantRequest { permission, scoped_to_group: false, has_end: false };

    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for p in Permission::ALL {
        assert_eq!(grant_route(&member(&director.actor), &request(p), false), Ok(GrantRoute::ManageRoles), "{p:?}");
    }
    drop(director);

    // The administrator and the teacher of the fixture hold no manage_roles.
    for membership in [ids::MEMBERSHIP_SIDR_YUSUF, ids::MEMBERSHIP_SIDR_AMINA_TEACHER] {
        let mut conn = db.app().await;
        let who = db.act_as(&mut conn, membership).await;
        for p in Permission::ALL {
            assert!(grant_route(&member(&who.actor), &request(p), false).is_err(), "{membership} {p:?}");
        }
    }

    // Delegating manage_roles to the administrator makes them a granter.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    create(&director, &new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::ManageRoles, REASON)).await.unwrap();
    director.commit().await.unwrap();
    let mut conn = db.app().await;
    let yusuf = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(
        grant_route(&member(&yusuf.actor), &request(Permission::Tuition), false),
        Ok(GrantRoute::ManageRoles)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cover_desk_exception_creates_a_scoped_grant_with_an_end_and_audits_it() {
    let Some(db) = TestDb::start().await else { return };
    let amina = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let group = new_id();
    let ends_at = Utc::now() + Duration::days(3);

    // The administrator (no manage_roles) is the cover desk: allowed for exactly this shape.
    let mut conn = db.app().await;
    let desk = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    let shape = GrantRequest { permission: Permission::CoverAnnouncements, scoped_to_group: true, has_end: true };
    let route = grant_route(&member(&desk.actor), &shape, false).expect("the cover desk may");
    assert_eq!(route, GrantRoute::CoverDesk);
    // Without the end or the group it is the ordinary route, which the administrator lacks.
    for not_cover in [
        GrantRequest { has_end: false, ..shape },
        GrantRequest { scoped_to_group: false, ..shape },
        GrantRequest { permission: Permission::ContactVisibility, ..shape },
    ] {
        assert_eq!(
            grant_route(&member(&desk.actor), &not_cover, false),
            Err(DenyReason::MissingGrant(Permission::ManageRoles))
        );
    }
    let grant = create(
        &desk,
        &NewGrant {
            grant_id: new_id(),
            membership_id: amina,
            permission: Permission::CoverAnnouncements,
            group_id: Some(group),
            ends_at: Some(ends_at),
            reason: "تغطية حصة الغد",
            route,
        },
    )
    .await
    .expect("the exception creates it");
    assert_eq!(grant.group_id, Some(group));
    assert!(grant.ends_at.is_some());
    desk.commit().await.unwrap();

    // It is audited, with the creator and the route.
    let row = db
        .owner
        .query_one(
            "SELECT actor_membership_id, reason, changes FROM audit_events WHERE action = 'grant.created' AND entity_id = $1",
            &[&grant.grant_id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, Option<Uuid>>(0), Some(ids::MEMBERSHIP_SIDR_YUSUF));
    assert_eq!(row.get::<_, Option<String>>(1).as_deref(), Some("تغطية حصة الغد"));
    let changes: serde_json::Value = row.get(2);
    assert_eq!(changes["route"], json!([null, "cover_desk"]));
    assert_eq!(changes["group_id"], json!([null, group.to_string()]));

    // A scoped grant must never become a school-wide permission: the request context ignores it.
    assert!(
        permissions_of(&db, amina).await.is_empty(),
        "begin_request carries unscoped grants only (migration 0014)"
    );
    let mut conn = db.app().await;
    let teacher = db.act_as(&mut conn, amina).await;
    assert!(!allowed(&teacher.actor, Action::AnnounceCover));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_cover_announcements_can_be_scoped() {
    let Some(db) = TestDb::start().await else { return };
    let scope = json!({ "group_id": new_id().to_string() }).to_string();
    for (permission, scope, ok) in [
        ("cover_announcements", Some(scope.clone()), true),
        ("tuition", Some(scope.clone()), false),
        ("cover_announcements", Some("{}".to_string()), false),
        ("cover_announcements", Some("{\"group_id\": 7}".to_string()), false),
        ("tuition", None, true),
    ] {
        let result = db
            .owner
            .execute(
                "INSERT INTO permission_grants (id, school_id, membership_id, permission, scope, reason) \
                 VALUES ($1, $2, $3, $4::text::permission, $5::text::jsonb, 'test')",
                &[&new_id(), &ids::SIDR, &ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &permission, &scope],
            )
            .await;
        match (ok, result) {
            (true, Ok(_)) => {}
            (false, Err(e)) => assert_eq!(sqlstate(&e).as_deref(), Some("23514"), "{permission} {scope:?}"),
            (ok, other) => panic!("{permission} {scope:?}: expected ok={ok}, got {other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_grant_and_revocation_writes_one_audit_event_with_actor_and_reason() {
    let Some(db) = TestDb::start().await else { return };
    let yusuf = ids::MEMBERSHIP_SIDR_YUSUF;
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let request_id = director.request_id;
    let grant = create(&director, &new_grant(yusuf, Permission::Tuition, REASON)).await.unwrap();
    director.commit().await.unwrap();
    assert_eq!(count_events(&db, "grant.created", grant.grant_id).await, 1);
    assert_eq!(count_events(&db, "grant.revoked", grant.grant_id).await, 0);
    let row = db
        .owner
        .query_one(
            "SELECT actor_kind::text, actor_account_id, actor_membership_id, reason, changes, request_id, school_id \
               FROM audit_events WHERE action = 'grant.created' AND entity_id = $1",
            &[&grant.grant_id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "user");
    assert_eq!(row.get::<_, Option<Uuid>>(1), Some(ids::ACCOUNT_SIDR_DIRECTOR));
    assert_eq!(row.get::<_, Option<Uuid>>(2), Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(row.get::<_, Option<String>>(3).as_deref(), Some(REASON));
    let changes: serde_json::Value = row.get(4);
    assert_eq!(changes["permission"], json!([null, "tuition"]));
    assert_eq!(changes["route"], json!([null, "manage_roles"]));
    assert_eq!(row.get::<_, Uuid>(5), request_id);
    assert_eq!(row.get::<_, Uuid>(6), ids::SIDR);

    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    revoke(&director, grant.grant_id, "انتهت المهمة").await.unwrap();
    director.commit().await.unwrap();
    assert_eq!(count_events(&db, "grant.created", grant.grant_id).await, 1, "still one");
    assert_eq!(count_events(&db, "grant.revoked", grant.grant_id).await, 1);
    let reason: Option<String> = db
        .owner
        .query_one("SELECT reason FROM audit_events WHERE action = 'grant.revoked' AND entity_id = $1", &[&grant.grant_id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(reason.as_deref(), Some("انتهت المهمة"));

    // A refused grant writes nothing.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let before: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    assert!(create(&director, &new_grant(yusuf, Permission::Tuition, "")).await.is_err());
    drop(director);
    let after: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    assert_eq!(before, after);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_grant_is_checked_against_the_holder_the_end_and_duplicates() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // Tuition means nothing for a guardian; cover announcements nothing for an administrator.
    assert!(matches!(
        create(&director, &new_grant(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, Permission::Tuition, REASON)).await,
        Err(GrantError::NotApplicable)
    ));
    assert!(matches!(
        create(&director, &new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::CoverAnnouncements, REASON)).await,
        Err(GrantError::NotApplicable)
    ));
    // The end must be in the future.
    let past = NewGrant { ends_at: Some(Utc::now() - Duration::hours(1)), ..new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::Tuition, REASON) };
    assert!(matches!(create(&director, &past).await, Err(GrantError::EndsInPast)));
    // A duplicate in force is refused; the same permission for another holder is not.
    let yusuf = new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::ContactVisibility, REASON);
    let first = create(&director, &yusuf).await.expect("first");
    assert!(matches!(
        create(&director, &new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::ContactVisibility, REASON)).await,
        Err(GrantError::AlreadyGranted)
    ));
    create(&director, &new_grant(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, Permission::ContactVisibility, REASON)).await.unwrap();
    // After revoking, it can be granted again.
    revoke(&director, first.grant_id, REASON).await.unwrap();
    create(&director, &new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::ContactVisibility, REASON)).await.unwrap();
    // A membership that does not exist (or is another school's) is not found.
    assert!(matches!(
        create(&director, &new_grant(ids::MEMBERSHIP_NOUR_DIRECTOR, Permission::Tuition, REASON)).await,
        Err(GrantError::NotFound)
    ));
    // A grant with an end expires by itself: the holder's request stops carrying it.
    let short = NewGrant { ends_at: Some(Utc::now() + Duration::seconds(2)), ..new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::SalaryVisibility, REASON) };
    let short = create(&director, &short).await.unwrap();
    director.commit().await.unwrap();
    assert!(permissions_of(&db, ids::MEMBERSHIP_SIDR_YUSUF).await.contains(&Permission::SalaryVisibility));
    tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
    assert!(!permissions_of(&db, ids::MEMBERSHIP_SIDR_YUSUF).await.contains(&Permission::SalaryVisibility));
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(get(&director.tx, "Africa/Algiers", short.grant_id).await.unwrap().unwrap().state, GrantState::Expired);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_last_manage_roles_grant_cannot_be_revoked() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let manage: Uuid = db
        .owner
        .query_one(
            "SELECT id FROM permission_grants WHERE membership_id = $1 AND permission = 'manage_roles'",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap()
        .get(0);
    assert!(matches!(revoke(&director, manage, REASON).await, Err(GrantError::LastManager)));
    drop(director);
    assert!(permissions_of(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await.contains(&Permission::ManageRoles), "nothing changed");

    // With a second manager the first can be revoked.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    create(&director, &new_grant(ids::MEMBERSHIP_SIDR_YUSUF, Permission::ManageRoles, REASON)).await.unwrap();
    revoke(&director, manage, REASON).await.expect("another manager exists");
    // The deferred constraint of FR-019 agrees at commit.
    director.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_school_cannot_read_or_revoke_another_schools_grants() {
    let Some(db) = TestDb::start().await else { return };
    let nour_grant: Uuid = db
        .owner
        .query_one(
            "SELECT id FROM permission_grants WHERE school_id = $1 AND permission = 'tuition' LIMIT 1",
            &[&ids::NOUR],
        )
        .await
        .unwrap()
        .get(0);
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(get(&director.tx, "Africa/Algiers", nour_grant).await.unwrap().is_none());
    assert!(matches!(revoke(&director, nour_grant, REASON).await, Err(GrantError::NotFound)));
    let listed = db::grants::list(&director.tx, "Africa/Algiers", 100).await.unwrap();
    assert!(listed.iter().all(|g| g.grant_id != nour_grant));
    assert!(!listed.is_empty());
}
