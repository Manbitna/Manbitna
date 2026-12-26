//! An operator's access to a school (feature 053; quickstart "Automated" 1 to 7; FR-002 to FR-010,
//! FR-016 to FR-018): it opens with a fresh code, enters as "Manbitna support" or as a member through
//! a single-use ticket, is recorded with the operator as actor, changes nothing when it reads, reaches
//! one school only, and stops at once when ended.

use access_tests::{TestDb, new_id, new_token_hash, sqlstate};
use db::context::{Entry, Request, begin_request_diagnosed};
use db::operator_access::{self, Level};
use db::persons::{PeopleQuery, list_people};
use seed::ids;
use tokio_postgres::Client;
use uuid::Uuid;

const REASON: &str = "المعلّمة لا تستطيع إرسال سجلّ الحضور";
const CODE: [u8; 32] = [7; 32];
const WRITE: &str = "POST /s/sidr/director/admin/people";

/// A live console session of the platform operator; returns its token hash.
async fn console(db: &TestDb) -> Vec<u8> {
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

async fn issue_code(db: &TestDb) {
    db.owner
        .execute(
            "INSERT INTO sign_in_codes (id, email, code_hmac, expires_at) \
             VALUES (app.uuid_v7(), 'operator@example.test', $1, now() + interval '10 minutes')",
            &[&CODE.as_slice()],
        )
        .await
        .unwrap();
}

async fn open(db: &TestDb, console: &[u8], school: Uuid, level: Level) -> Uuid {
    issue_code(db).await;
    let conn = db.app().await;
    operator_access::open(&conn, console, school, level, REASON, &CODE).await.unwrap().expect("opens")
}

/// The bound session and its membership: `None` enters as "Manbitna support".
async fn enter(db: &TestDb, console: &[u8], access: Uuid, membership: Option<Uuid>) -> (Vec<u8>, Uuid) {
    let conn = db.app().await;
    let (ticket, session) = (new_token_hash(), new_token_hash());
    operator_access::create_ticket(&conn, console, access, membership, &ticket).await.unwrap();
    let entered = operator_access::redeem_ticket(&conn, &ticket, &session, "web").await.unwrap().expect("redeems");
    (session, entered.membership_id)
}

async fn try_request<'a>(conn: &'a mut Client, session: &[u8], membership: Uuid, line: Option<&str>) -> Option<Request<'a>> {
    match begin_request_diagnosed(conn, session, membership, new_id(), line).await.unwrap() {
        Entry::Ready(request) => Some(request),
        _ => None,
    }
}

async fn count(db: &TestDb, sql: &str) -> i64 {
    db.owner.query_one(sql, &[]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opening_needs_an_operator_and_a_fresh_code_and_tells_the_managers() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let conn = db.app().await;

    let director = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let refused = operator_access::open(&conn, &director, ids::SIDR, Level::Act, REASON, &CODE).await;
    assert!(refused.is_err(), "a director is not an operator");

    issue_code(&db).await;
    let wrong = operator_access::open(&conn, &token, ids::SIDR, Level::Act, REASON, &[1; 32]).await.unwrap();
    assert_eq!(wrong, None);
    assert_eq!(count(&db, "SELECT max(attempts)::bigint FROM sign_in_codes WHERE email = 'operator@example.test'").await, 1);
    let first = operator_access::open(&conn, &token, ids::SIDR, Level::Act, REASON, &CODE).await.unwrap().unwrap();
    assert_eq!(operator_access::open(&conn, &token, ids::SIDR, Level::Act, REASON, &CODE).await.unwrap(), None, "a code works once");

    assert_eq!(count(&db, "SELECT count(*) FROM audit_events WHERE action = 'support.opened' AND actor_kind = 'operator'").await, 1);
    let told = count(&db, "SELECT count(*) FROM operator_access_notices n JOIN memberships m ON m.id = n.membership_id \
                           WHERE n.kind = 'opened' AND m.role = 'director'").await;
    assert_eq!(told, 1);

    // One "Manbitna support" per school and operator, however often it opens.
    assert!(operator_access::end(&conn, first, Some(&token)).await.unwrap());
    assert!(!operator_access::end(&conn, first, Some(&token)).await.unwrap(), "already ended");
    open(&db, &token, ids::SIDR, Level::Read).await;
    assert_eq!(count(&db, "SELECT count(*) FROM memberships WHERE role = 'support'").await, 1);
    let mine = operator_access::mine(&conn, &token).await.unwrap();
    assert_eq!((mine.len(), mine[0].level, mine[0].school_slug.as_str()), (1, Level::Read, "sidr"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_act_support_writes_and_the_trail_names_the_operator() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let (session, support) = enter(&db, &token, access, None).await;

    let mut conn = db.app().await;
    let request = try_request(&mut conn, &session, support, Some(WRITE)).await.expect("enters");
    assert_eq!(request.actor.role, domain::Role::Director);
    assert_eq!(request.actor.operator.map(|o| o.access_id), Some(access));
    let updated = request
        .tx
        .execute("UPDATE persons SET name_latin = 'Changed' WHERE id = $1", &[&ids::PERSON_SIDR_SALMA])
        .await
        .unwrap();
    assert_eq!(updated, 1);
    // Whatever the writer says, the actor is the operator and the membership stays.
    request
        .tx
        .execute(
            "INSERT INTO audit_events (school_id, actor_kind, actor_membership_id, action, entity_type, entity_id, request_id) \
             VALUES ($1, 'user', $2, 'person.updated', 'person', $3, app.uuid_v7())",
            &[&ids::SIDR, &support, &ids::PERSON_SIDR_SALMA],
        )
        .await
        .unwrap();
    // School A's access reaches nothing of school B.
    let other: i64 = request.tx.query_one("SELECT count(*) FROM persons WHERE school_id = $1", &[&ids::NOUR]).await.unwrap().get(0);
    assert_eq!(other, 0);
    request.commit().await.unwrap();

    let row = db
        .owner
        .query_one(
            "SELECT actor_kind::text, actor_account_id, actor_membership_id, operator_access_id \
               FROM audit_events WHERE action = 'person.updated' AND operator_access_id IS NOT NULL",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, &str>(0), "operator");
    assert_eq!(row.get::<_, Uuid>(1), ids::ACCOUNT_OPERATOR);
    assert_eq!(row.get::<_, Uuid>(2), support);
    assert_eq!(row.get::<_, Uuid>(3), access);
    assert_eq!(count(&db, &format!("SELECT count(*) FROM audit_events WHERE action = 'support.request' AND changes->'request'->>1 = '{WRITE}'")).await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_view_is_recorded_although_nothing_commits_it() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let access = open(&db, &token, ids::SIDR, Level::Read).await;
    let (session, support) = enter(&db, &token, access, None).await;
    let mut conn = db.app().await;
    // A page handler reads and drops its transaction.
    drop(try_request(&mut conn, &session, support, Some("GET /s/sidr/director/")).await.expect("enters"));
    let lines = "SELECT count(*) FROM audit_events WHERE action = 'support.request' AND actor_kind = 'operator'";
    assert_eq!(count(&db, lines).await, 1);
    // What the request does afterwards still reads only, under the school's context, and adds no line.
    let request = try_request(&mut conn, &session, support, Some("GET /s/sidr/director/")).await.expect("enters");
    let write = request.tx.execute("UPDATE persons SET name_latin = 'x' WHERE id = $1", &[&ids::PERSON_SIDR_SALMA]).await;
    assert_eq!(sqlstate(&write.unwrap_err()).as_deref(), Some("25006"));
    drop(request);
    assert_eq!(count(&db, lines).await, 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn support_is_in_no_school_list_and_counts_as_no_manager() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    open(&db, &token, ids::SIDR, Level::Act).await;

    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let query = PeopleQuery { limit: 200, q: Some("support".into()), ..PeopleQuery::default() };
    assert!(list_people(&director.tx, &query).await.unwrap().is_empty(), "the directory and its search");
    let grants = db::grants::list(&director.tx, "Africa/Algiers", 200).await.unwrap();
    let support: Uuid = db.owner.query_one("SELECT id FROM memberships WHERE role = 'support'", &[]).await.unwrap().get(0);
    assert!(grants.iter().all(|g| g.membership_id != support), "the grants screen");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_access_and_a_get_change_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    for (level, line) in [
        (Level::Read, Some(WRITE)),
        (Level::Act, Some("GET /s/sidr/director/")),
        (Level::Act, None),
    ] {
        let access = open(&db, &token, ids::SIDR, level).await;
        let (session, support) = enter(&db, &token, access, None).await;
        let mut conn = db.app().await;
        let request = try_request(&mut conn, &session, support, line).await.expect("enters");
        let error = request
            .tx
            .execute("UPDATE persons SET name_latin = 'Changed' WHERE id = $1", &[&ids::PERSON_SIDR_SALMA])
            .await
            .unwrap_err();
        assert_eq!(sqlstate(&error).as_deref(), Some("25006"), "{level:?} {line:?}");
        drop(request);
        operator_access::end(&db.app().await, access, Some(&token)).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn impersonation_is_the_member_without_their_account() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let theirs = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let (session, teacher) = enter(&db, &token, access, Some(ids::MEMBERSHIP_SIDR_AMINA_TEACHER)).await;
    assert_eq!(teacher, ids::MEMBERSHIP_SIDR_AMINA_TEACHER);

    let mut conn = db.app().await;
    // One membership: no other role of theirs, no other school.
    let listed = db::context::my_memberships(&conn, &session).await.unwrap();
    assert_eq!(listed.iter().map(|m| m.membership_id).collect::<Vec<_>>(), [Some(teacher)]);
    assert_eq!(db::account::my_account(&conn, &session).await.unwrap().map(|a| a.account_id), Some(ids::ACCOUNT_AMINA));
    // Nothing by token reaches their account or the console.
    assert!(db::account::my_sessions(&conn, &session).await.unwrap().is_empty());
    assert!(operator_access::mine(&conn, &session).await.unwrap().is_empty());
    let changed = conn
        .query("SELECT * FROM app.update_account_preferences($1, false, NULL, true, 'dark')", &[&session])
        .await
        .unwrap();
    assert!(changed.is_empty());
    assert!(
        try_request(&mut conn, &session, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, Some(WRITE)).await.is_none(),
        "the session opens exactly one membership"
    );

    let request = try_request(&mut conn, &session, teacher, Some(WRITE)).await.expect("enters");
    assert_eq!((request.actor.role, request.actor.account_id), (domain::Role::Teacher, ids::ACCOUNT_AMINA));
    let error = request
        .tx
        .execute("SELECT app.revoke_sessions($1, 'sign out all')", &[&ids::ACCOUNT_AMINA])
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "never signs the member out");
    drop(request);
    let mut other = db.app().await;
    assert!(try_request(&mut other, &theirs, teacher, None).await.is_some(), "their own session is untouched");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ended_access_a_removed_operator_and_a_closed_school_are_refused_at_once() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let (session, support) = enter(&db, &token, access, None).await;

    // The director ends it from their own request.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(operator_access::end(&director.tx, access, None).await.unwrap());
    director.commit().await.unwrap();
    let mut conn = db.app().await;
    assert!(try_request(&mut conn, &session, support, Some(WRITE)).await.is_none());
    assert_eq!(count(&db, "SELECT count(*) FROM audit_events WHERE action = 'support.ended' AND actor_kind = 'user'").await, 1);
    assert_eq!(count(&db, "SELECT count(*) FROM operator_access_notices WHERE kind = 'ended'").await, 1);

    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let (session, support) = enter(&db, &token, access, None).await;
    for (break_it, mend_it) in [
        ("UPDATE platform_operators SET removed_at = now()", "UPDATE platform_operators SET removed_at = NULL"),
        ("UPDATE schools SET status = 'closed' WHERE slug = 'sidr'", "UPDATE schools SET status = 'active' WHERE slug = 'sidr'"),
    ] {
        db.owner.batch_execute(break_it).await.unwrap();
        let mut conn = db.app().await;
        assert!(try_request(&mut conn, &session, support, Some(WRITE)).await.is_none(), "{break_it}");
        db.owner.batch_execute(mend_it).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_ticket_works_once_and_only_in_its_school() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let conn = db.app().await;

    let elsewhere: Uuid = db
        .owner
        .query_one("SELECT id FROM memberships WHERE school_id = $1 AND status = 'active' LIMIT 1", &[&ids::NOUR])
        .await
        .unwrap()
        .get(0);
    assert!(operator_access::create_ticket(&conn, &token, access, Some(elsewhere), &new_token_hash()).await.is_err());

    let ticket = new_token_hash();
    operator_access::create_ticket(&conn, &token, access, None, &ticket).await.unwrap();
    assert!(operator_access::redeem_ticket(&conn, &ticket, &new_token_hash(), "web").await.unwrap().is_some());
    assert!(operator_access::redeem_ticket(&conn, &ticket, &new_token_hash(), "web").await.unwrap().is_none());

    let ticket = new_token_hash();
    operator_access::create_ticket(&conn, &token, access, None, &ticket).await.unwrap();
    db.owner.execute("UPDATE operator_entry_tickets SET expires_at = now() WHERE used_at IS NULL", &[]).await.unwrap();
    assert!(operator_access::redeem_ticket(&conn, &ticket, &new_token_hash(), "web").await.unwrap().is_none());

    let members = operator_access::members(&conn, &token, access, None, None).await.unwrap();
    assert!(members.iter().any(|m| m.membership_id == ids::MEMBERSHIP_SIDR_YUSUF));
    assert!(members.iter().all(|m| m.role != "support"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_operator_account_enters_a_school_and_support_is_no_manager() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let (session, support) = enter(&db, &token, access, None).await;

    for statement in [
        "INSERT INTO persons (id, school_id, name_latin, name_search, email) \
         VALUES (app.uuid_v7(), app.current_school_id(), 'O', 'o', 'operator@example.test')",
        "UPDATE persons SET email = 'operator@example.test' WHERE name_latin IS NOT NULL",
        "UPDATE audit_events SET reason = 'x'",
        "DELETE FROM audit_events",
    ] {
        let mut conn = db.app().await;
        let request = try_request(&mut conn, &session, support, Some(WRITE)).await.expect("enters");
        let error = request.tx.execute(statement, &[]).await.unwrap_err();
        assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "{statement}");
    }

    // The school may not be left with support as its only manager.
    let error = db
        .owner
        .batch_execute(
            "UPDATE permission_grants g SET revoked_at = now(), revoked_reason = 'test' FROM memberships m \
              WHERE m.id = g.membership_id AND g.permission = 'manage_roles' AND m.role <> 'support' \
                AND m.school_id = (SELECT id FROM schools WHERE slug = 'sidr')",
        )
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&error).as_deref(), Some("23514"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn members_without_an_account_or_of_two_schools_open_in_this_school_only() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let (person, member) = (new_id(), new_id());
    db.owner
        .execute(
            "INSERT INTO persons (id, school_id, name_latin, name_search) VALUES ($1, $2, 'Invited Teacher', 'invited teacher')",
            &[&person, &ids::SIDR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, role, status, starts_on) VALUES ($1, $2, $3, 'teacher', 'invited', current_date - 1)",
            &[&member, &ids::SIDR, &person],
        )
        .await
        .unwrap();
    // Amina also belongs to the other school.
    let elsewhere = new_id();
    db.owner
        .execute(
            "INSERT INTO persons (id, school_id, name_latin, name_search) VALUES ($1, $2, 'Amina', 'amina')",
            &[&elsewhere, &ids::NOUR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on) \
             VALUES (app.uuid_v7(), $1, $2, $3, 'teacher', 'active', current_date - 1)",
            &[&ids::NOUR, &elsewhere, &ids::ACCOUNT_AMINA],
        )
        .await
        .unwrap();

    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let listed = operator_access::members(&db.app().await, &token, access, None, None).await.unwrap();
    let invited = listed.iter().find(|m| m.membership_id == member).expect("invited members are offered");
    assert!(!invited.has_account);

    let (session, entered) = enter(&db, &token, access, Some(member)).await;
    let mut conn = db.app().await;
    let request = try_request(&mut conn, &session, entered, Some(WRITE)).await.expect("enters");
    assert_eq!((request.actor.role, request.actor.account_id), (domain::Role::Teacher, ids::ACCOUNT_OPERATOR));
    assert_eq!(request.actor.account_email, "", "the operator's address is shown to nobody");
    drop(request);

    let (session, amina) = enter(&db, &token, access, Some(ids::MEMBERSHIP_SIDR_AMINA_TEACHER)).await;
    let conn = db.app().await;
    let mine = db::context::my_memberships(&conn, &session).await.unwrap();
    assert_eq!(mine.iter().map(|m| m.membership_id).collect::<Vec<_>>(), [Some(amina)], "not her other school");
}

/// FR-014: a changed address is told to the other managers and at the old address; a manager's
/// permissions too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn changing_an_address_or_a_managers_permissions_is_told() {
    let Some(db) = TestDb::start().await else { return };
    let token = console(&db).await;
    let notices = "SELECT count(*) FROM operator_access_notices WHERE kind = ";
    db.owner.execute("UPDATE persons SET email = 'before@example.test' WHERE id = $1", &[&ids::PERSON_SIDR_SALMA]).await.unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM operator_access_notices").await, 0);

    let access = open(&db, &token, ids::SIDR, Level::Act).await;
    let (session, support) = enter(&db, &token, access, None).await;
    let mut conn = db.app().await;
    let request = try_request(&mut conn, &session, support, Some(WRITE)).await.expect("enters");
    request.tx.execute("UPDATE persons SET email = 'after@example.test' WHERE id = $1", &[&ids::PERSON_SIDR_SALMA]).await.unwrap();
    request
        .tx
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
             VALUES (app.uuid_v7(), $1, $2, 'manage_roles', $3, 'fictional')",
            &[&ids::SIDR, &ids::MEMBERSHIP_SIDR_YUSUF, &support],
        )
        .await
        .unwrap();
    request.commit().await.unwrap();

    assert_eq!(count(&db, &format!("{notices}'address_changed' AND old_address = 'before@example.test'")).await, 1);
    assert!(count(&db, &format!("{notices}'address_changed' AND old_address IS NULL")).await >= 1);
    assert!(count(&db, &format!("{notices}'permissions_changed'")).await >= 1);
}

