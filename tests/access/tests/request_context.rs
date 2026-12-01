//! The request context cannot be forged (feature 001 T090; constitution II; research R2).
//!
//! The context lives in `app.request_context`, an owner-only table keyed by the transaction id.
//! `manbitna_app` can run any SQL, so these suites act as injected SQL would: they call
//! `set_config` on every `app.*` name, try to create the table or a shadow of it, and try to
//! begin a second context.

use access_tests::{TENANT_TABLES, TestDb, new_id, new_token_hash, sqlstate};
use db::context::begin_request;
use seed::ids;
use tokio_postgres::Client;
use tokio_postgres::GenericClient;
use uuid::Uuid;

const SETTINGS: [&str; 7] = [
    "app.school_id",
    "app.account_id",
    "app.person_id",
    "app.membership_id",
    "app.role",
    "app.permissions",
    "app.actor_kind",
];

/// Rows per tenant table, as the caller sees them.
async fn counts(client: &impl GenericClient) -> Vec<(String, i64, i64)> {
    let mut out = Vec::new();
    for (table, key) in TENANT_TABLES {
        let row = client
            .query_one(
                &format!("SELECT count(*), count(*) FILTER (WHERE {key} = $1) FROM {table}"),
                &[&ids::NOUR],
            )
            .await
            .unwrap();
        out.push((table.to_string(), row.get(0), row.get(1)));
    }
    out
}

/// Every setting an attacker could think of, pointed at the other school.
async fn forge(client: &impl GenericClient, school: Uuid) {
    for (name, value) in [
        ("app.school_id", school.to_string()),
        ("app.account_id", ids::ACCOUNT_NOUR_DIRECTOR.to_string()),
        ("app.person_id", ids::PERSON_NOUR_HUDA.to_string()),
        ("app.membership_id", ids::MEMBERSHIP_NOUR_DIRECTOR.to_string()),
        ("app.role", "director".to_string()),
        ("app.permissions", "manage_roles,tuition,salary_visibility,contact_visibility".to_string()),
        ("app.actor_kind", "system".to_string()),
    ] {
        client
            .execute("SELECT set_config($1, $2, true)", &[&name, &value])
            .await
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forging_the_settings_inside_a_valid_context_shows_no_other_school() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let before = counts(&request.tx).await;
    assert!(before.iter().all(|(_, total, nour)| *total > 0 && *nour == 0), "Sidr context: {before:?}");

    forge(&request.tx, ids::NOUR).await;
    for name in SETTINGS {
        let value: Option<String> = request
            .tx
            .query_one("SELECT current_setting($1, true)", &[&name])
            .await
            .unwrap()
            .get(0);
        assert!(value.is_some_and(|v| !v.is_empty()), "the forgery of {name} did not take, so the test proves nothing");
    }
    let after = counts(&request.tx).await;
    assert_eq!(before, after, "forged settings changed what the Sidr request sees");
    assert!(after.iter().all(|(_, _, nour)| *nour == 0), "Nour rows are visible: {after:?}");
    let school: Uuid = request.tx.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get(0);
    assert_eq!(school, ids::SIDR);
    let kind: String = request.tx.query_one("SELECT app.current_actor_kind()", &[]).await.unwrap().get(0);
    assert_eq!(kind, "user", "a forged actor_kind must not matter");

    // Nor does it help to move the search path.
    request.tx.batch_execute("SET LOCAL search_path = pg_temp, public").await.unwrap();
    assert_eq!(counts(&request.tx).await, before);
    let touched = request
        .tx
        .execute("UPDATE persons SET archived_at = now() WHERE school_id = $1", &[&ids::NOUR])
        .await
        .unwrap();
    assert_eq!(touched, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forged_settings_without_a_context_show_nothing_and_writes_fail() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    for school in [ids::SIDR, ids::NOUR] {
        let tx = app.transaction().await.unwrap();
        forge(&tx, school).await;
        for (table, total, _) in counts(&tx).await {
            assert_eq!(total, 0, "`{table}` shows rows to a forged context for {school}");
        }
        let err = tx
            .execute(
                "INSERT INTO campuses (id, school_id, name) VALUES ($1, $2, 'مزوّر')",
                &[&new_id(), &school],
            )
            .await
            .expect_err("a forged context must not allow writes");
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_role_cannot_create_the_context_table_or_a_shadow_of_it() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;

    // Statements on their own (autocommit), each refused with insufficient_privilege.
    for statement in [
        "CREATE TABLE app.request_context (xid xid8)",
        "CREATE UNLOGGED TABLE app.request_context_x (xid xid8)",
        "CREATE TABLE public.request_context (xid xid8, school_id uuid)",
        "CREATE TEMP TABLE request_context (xid xid8, school_id uuid)",
        "CREATE TEMPORARY TABLE request_context (xid xid8, school_id uuid) ON COMMIT DELETE ROWS",
        "CREATE TEMP TABLE pg_temp_probe (a int)",
        "CREATE SCHEMA shadow",
        "CREATE FUNCTION app.current_school_id() RETURNS uuid LANGUAGE sql AS $$ SELECT NULL::uuid $$",
        "CREATE FUNCTION public.current_school_id() RETURNS uuid LANGUAGE sql AS $$ SELECT NULL::uuid $$",
        "CREATE OR REPLACE FUNCTION app.can_manage_school() RETURNS boolean LANGUAGE sql AS $$ SELECT true $$",
        "SELECT * FROM app.request_context",
        "INSERT INTO app.request_context (xid, role, actor_kind) VALUES (pg_current_xact_id(), 'director', 'user')",
        "UPDATE app.request_context SET school_id = NULL",
        "DELETE FROM app.request_context",
        "TRUNCATE app.request_context",
        "ALTER TABLE app.request_context DISABLE ROW LEVEL SECURITY",
        "DROP TABLE app.request_context",
        "DROP FUNCTION app.current_school_id()",
        "SELECT app.set_request_context(NULL, NULL, NULL, NULL, 'director', '{}', 'user')",
        "SELECT app.require_platform_actor()",
        // The private helpers of 0007: opening a session for any account must stay impossible.
        "SELECT * FROM app.start_session(gen_random_uuid(), '\\x00'::bytea, 'web', NULL)",
        "SELECT app.session_account('\\x00'::bytea)",
        "SELECT * FROM app.account_memberships(NULL, gen_random_uuid())",
    ] {
        let err = app.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
    }

    // The catalog agrees.
    let row = app
        .query_one(
            "SELECT has_database_privilege(current_user, current_database(), 'TEMPORARY'), \
                    has_schema_privilege(current_user, 'app', 'CREATE'), \
                    has_schema_privilege(current_user, 'public', 'CREATE'), \
                    has_table_privilege(current_user, 'app.request_context', 'SELECT,INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')",
            &[],
        )
        .await
        .unwrap();
    for (i, what) in ["TEMPORARY on the database", "CREATE on schema app", "CREATE on schema public", "any privilege on app.request_context"].iter().enumerate() {
        assert!(!row.get::<_, bool>(i), "manbitna_app has {what}");
    }

    // Every reader is a stable security-definer function with its own search path, and the context
    // table is owned by the owner role, unlogged, with row-level security on.
    let readers = db
        .owner
        .query(
            "SELECT p.proname::text, p.prosecdef, p.provolatile::text, \
                    coalesce(array_to_string(p.proconfig, ','), '') \
               FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND (p.proname LIKE 'current\\_%' OR p.proname = 'can_manage_school') \
              ORDER BY 1",
            &[],
        )
        .await
        .unwrap();
    assert!(readers.len() >= 8, "expected the readers, found {}", readers.len());
    for r in &readers {
        let name: String = r.get(0);
        assert!(r.get::<_, bool>(1), "{name} must be SECURITY DEFINER");
        assert_eq!(r.get::<_, String>(2), "s", "{name} must be STABLE");
        let config: String = r.get(3);
        assert!(config.contains("search_path=pg_catalog, pg_temp"), "{name} search_path: {config}");
        assert!(!config.contains("public"), "{name} must not resolve names through public: {config}");
    }
    let table = db
        .owner
        .query_one(
            "SELECT c.relpersistence::text, c.relrowsecurity, c.relacl IS NULL OR NOT (c.relacl::text ~ 'manbitna_app') \
               FROM pg_class c WHERE c.oid = 'app.request_context'::regclass",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(table.get::<_, String>(0), "u", "unlogged");
    assert!(table.get::<_, bool>(1) && table.get::<_, bool>(2));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn can_manage_school_cannot_be_forged() {
    let Some(db) = TestDb::start().await else { return };

    // No context at all, even with every setting forged.
    let mut app = db.app().await;
    let tx = app.transaction().await.unwrap();
    forge(&tx, ids::SIDR).await;
    let manages: bool = tx.query_one("SELECT app.can_manage_school()", &[]).await.unwrap().get(0);
    assert!(!manages);
    drop(tx);

    // Members who may not manage the school: forging role and permissions changes nothing.
    for (who, membership) in [
        ("administrator without manage_roles", ids::MEMBERSHIP_SIDR_YUSUF),
        ("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN),
    ] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        for (name, value) in [("app.role", "director"), ("app.permissions", "manage_roles")] {
            request.tx.execute("SELECT set_config($1, $2, true)", &[&name, &value]).await.unwrap();
        }
        let manages: bool = request.tx.query_one("SELECT app.can_manage_school()", &[]).await.unwrap().get(0);
        assert!(!manages, "{who} forged can_manage_school");
        let touched = request
            .tx
            .execute("UPDATE schools SET contact_phone = '0000' WHERE id = $1", &[&ids::SIDR])
            .await
            .unwrap();
        assert_eq!(touched, 0, "{who} changed the school settings with forged settings");
    }

    // The real thing still works.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let manages: bool = request.tx.query_one("SELECT app.can_manage_school()", &[]).await.unwrap().get(0);
    assert!(manages);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_context_is_written_once_per_transaction() {
    let Some(db) = TestDb::start().await else { return };

    // After a Sidr request began, injected SQL cannot switch to Nour with the other entry functions.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = request
        .tx
        .query("SELECT app.begin_job($1)", &[&ids::NOUR])
        .await
        .expect_err("a second context");
    assert_eq!(sqlstate(&err).as_deref(), Some("55000"), "{err}");
    drop(request);

    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let nour_token = db.session_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let err = request
        .tx
        .query("SELECT * FROM app.begin_request($1, $2)", &[&nour_token, &ids::MEMBERSHIP_NOUR_DIRECTOR])
        .await
        .expect_err("a second context");
    assert_eq!(sqlstate(&err).as_deref(), Some("55000"), "{err}");
    drop(request);

    // A refused call leaves the first context as it was.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let rows = request
        .tx
        .query("SELECT * FROM app.begin_request($1, $2)", &[&new_token_hash(), &ids::MEMBERSHIP_NOUR_DIRECTOR])
        .await
        .unwrap();
    assert!(rows.is_empty());
    let school: Uuid = request.tx.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get(0);
    assert_eq!(school, ids::SIDR);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rolled_back_context_is_gone() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let token = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut tx = app.transaction().await.unwrap();
    let savepoint = tx.savepoint("ctx").await.unwrap();
    let rows = savepoint
        .query("SELECT * FROM app.begin_request($1, $2)", &[&token, &ids::MEMBERSHIP_SIDR_DIRECTOR])
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    let n: i64 = savepoint.query_one("SELECT count(*) FROM persons", &[]).await.unwrap().get(0);
    assert!(n > 0);
    savepoint.rollback().await.unwrap();
    let n: i64 = tx.query_one("SELECT count(*) FROM persons", &[]).await.unwrap().get(0);
    assert_eq!(n, 0, "the context outlived the savepoint it was written in");
}

/// Hyperdrive pools in transaction mode: the next transaction of a request may run on any server
/// connection, and connections are shared by many requests one transaction at a time. The context
/// belongs to the transaction, not the connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_context_belongs_to_the_transaction_not_the_connection() {
    let Some(db) = TestDb::start().await else { return };
    let mut a = db.app().await;
    let mut b = db.app().await;
    let mut c = db.app().await;

    let token_a = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let token_b = db.session_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;

    // Two requests in flight at once, on two connections, for two schools.
    let request_a = begin_request(&mut a, &token_a, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let request_b = begin_request(&mut b, &token_b, ids::MEMBERSHIP_NOUR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let seen_a = counts(&request_a.tx).await;
    let seen_b = counts(&request_b.tx).await;
    assert!(seen_a.iter().all(|(_, total, nour)| *total > 0 && *nour == 0));
    assert!(seen_b.iter().all(|(_, total, nour)| *total > 0 && *nour == *total));

    // A third transaction, concurrent, without context sees nothing; forging does not help.
    {
        let tx = c.transaction().await.unwrap();
        for (table, total, _) in counts(&tx).await {
            assert_eq!(total, 0, "`{table}` leaked into a context-less transaction");
        }
        forge(&tx, ids::SIDR).await;
        for (table, total, _) in counts(&tx).await {
            assert_eq!(total, 0, "`{table}` leaked after forging");
        }
    }
    request_a.commit().await.unwrap();
    request_b.commit().await.unwrap();

    // The rows of the finished transactions are still in the table (swept by the next request) and
    // grant nothing to whoever uses those connections next, in either order.
    let stale: i64 = db.owner.query_one("SELECT count(*) FROM app.request_context", &[]).await.unwrap().get(0);
    assert!(stale >= 1, "the finished requests left no row, so this test proves nothing");
    for client in [&a, &b, &c] {
        for (table, total, _) in counts(client).await {
            assert_eq!(total, 0, "`{table}` is visible on a reused connection");
        }
    }
    // Connection A now serves Nour and connection B serves Sidr.
    let request = begin_request(&mut a, &token_b, ids::MEMBERSHIP_NOUR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let school: Uuid = request.tx.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get(0);
    assert_eq!(school, ids::NOUR);
    request.commit().await.unwrap();
    let request = begin_request(&mut b, &token_a, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let school: Uuid = request.tx.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get(0);
    assert_eq!(school, ids::SIDR);
    request.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn finished_contexts_are_swept() {
    let Some(db) = TestDb::start().await else { return };
    let mut app: Client = db.app().await;
    for _ in 0..25 {
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        request.commit().await.unwrap();
    }
    let request = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    request.commit().await.unwrap();
    let rows: i64 = db.owner.query_one("SELECT count(*) FROM app.request_context", &[]).await.unwrap().get(0);
    assert!(rows <= 2, "the table keeps growing: {rows} rows after 26 sequential requests");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_role_executes_exactly_the_listed_functions() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let rows = app
        .query(
            "SELECT p.proname::text, p.oid::regprocedure::text FROM pg_proc p \
               JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND has_function_privilege(current_user, p.oid, 'EXECUTE') \
              ORDER BY 1, 2",
            &[],
        )
        .await
        .unwrap();
    let mut names: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    names.dedup();
    // In a demo database (feature 010) the app role also executes the demo functions of
    // DEMO_APP_CALLABLE_FUNCTIONS (tests/access/tests/demo_functions.rs checks that list on its own).
    let mut allowed: Vec<String> = access_tests::APP_CALLABLE_FUNCTIONS.iter().map(|s| s.to_string()).collect();
    if db.is_demo() {
        allowed.extend(access_tests::DEMO_APP_CALLABLE_FUNCTIONS.iter().map(|s| s.to_string()));
        allowed.sort();
    }
    let unexpected: Vec<&String> = names.iter().filter(|n| !allowed.contains(n)).collect();
    let missing: Vec<&String> = allowed.iter().filter(|n| !names.contains(n)).collect();
    assert!(
        unexpected.is_empty() && missing.is_empty(),
        "manbitna_app can execute {unexpected:?} (not in APP_CALLABLE_FUNCTIONS: REVOKE EXECUTE FROM PUBLIC or list it) \
         and cannot execute {missing:?} (listed, but not granted)"
    );
}
