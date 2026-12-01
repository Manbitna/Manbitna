//! The demo's functions and tables exist only in demo databases, and the app role reaches exactly the
//! listed ones (feature 010 T009; research R1; AGENTS.md database rule).
//!
//! In a database migrated with `--demo`, the functions `manbitna_app` may execute are exactly
//! `APP_CALLABLE_FUNCTIONS` plus `DEMO_APP_CALLABLE_FUNCTIONS`. In a product database, no `app.demo_*`
//! function, no `demo_*` table and no `demo/` row of the ledger exists, and a run of `migrate up` without
//! `--demo` never reads the demo folder.

use access_tests::{APP_CALLABLE_FUNCTIONS, DEMO_APP_CALLABLE_FUNCTIONS, TestDb};
use tokio_postgres::GenericClient;

async fn app_executable(client: &impl GenericClient) -> Vec<String> {
    let mut names: Vec<String> = client
        .query(
            "SELECT DISTINCT p.proname::text FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND has_function_privilege(current_user, p.oid, 'EXECUTE') ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn in_a_demo_database_the_app_role_executes_the_product_list_plus_the_demo_list() {
    let Some(db) = TestDb::start_demo().await else { return };
    let app = db.app().await;
    let mut expected: Vec<String> =
        APP_CALLABLE_FUNCTIONS.iter().chain(DEMO_APP_CALLABLE_FUNCTIONS.iter()).map(|s| s.to_string()).collect();
    expected.sort();
    let actual = app_executable(&app).await;
    let unexpected: Vec<&String> = actual.iter().filter(|n| !expected.contains(n)).collect();
    let missing: Vec<&String> = expected.iter().filter(|n| !actual.contains(n)).collect();
    assert!(
        unexpected.is_empty() && missing.is_empty(),
        "manbitna_app can execute {unexpected:?} (REVOKE EXECUTE ... FROM PUBLIC in migrations/demo, or list it in \
         DEMO_APP_CALLABLE_FUNCTIONS) and cannot execute {missing:?} (listed, but not granted)"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_demo_function_is_a_definer_with_its_own_search_path_and_none_is_public() {
    let Some(db) = TestDb::start_demo().await else { return };
    let rows = db
        .owner
        .query(
            "SELECT p.proname::text, p.prosecdef, coalesce(array_to_string(p.proconfig, ','), ''), \
                    has_function_privilege('public', p.oid, 'EXECUTE'), has_function_privilege('manbitna_app', p.oid, 'EXECUTE') \
               FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace \
              WHERE n.nspname = 'app' AND p.proname LIKE 'demo\\_%' ORDER BY 1",
            &[],
        )
        .await
        .unwrap();
    assert!(rows.len() >= DEMO_APP_CALLABLE_FUNCTIONS.len(), "{} demo functions found", rows.len());
    for r in &rows {
        let name: String = r.get(0);
        // Pure helpers (`demo_map`, `demo_copy_excluded`, `demo_week_start`, `demo_last_use`) are invoker
        // functions without privileges of their own; every other one is a definer.
        let pure = ["demo_map", "demo_map_json", "demo_copy_excluded", "demo_week_start", "demo_last_use"].contains(&name.as_str());
        if !pure {
            assert!(r.get::<_, bool>(1), "{name} must be SECURITY DEFINER");
            assert!(r.get::<_, String>(2).contains("search_path"), "{name} needs an explicit search_path");
        }
        assert!(!r.get::<_, bool>(3), "{name} must not be executable by PUBLIC");
        let listed = DEMO_APP_CALLABLE_FUNCTIONS.contains(&name.as_str());
        assert_eq!(r.get::<_, bool>(4), listed, "{name}: manbitna_app EXECUTE");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn in_a_product_database_no_demo_function_or_table_exists() {
    let Some(db) = TestDb::start_product().await else { return };
    let functions: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname = 'app' AND p.proname LIKE 'demo\\_%'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(functions, 0, "an app.demo_* function exists in a product database");
    let tables: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
              WHERE n.nspname = 'public' AND c.relkind IN ('r', 'v') AND c.relname LIKE 'demo\\_%'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(tables, 0, "a demo_* table exists in a product database");
    let ledger: i64 = db
        .owner
        .query_one("SELECT count(*) FROM public.schema_migrations WHERE name LIKE 'demo/%'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(ledger, 0);
    // The app role cannot even name a demo function.
    let app = db.app().await;
    let err = app.query_one("SELECT app.demo_personas(NULL)", &[]).await.expect_err("no such function");
    assert_eq!(access_tests::sqlstate(&err).as_deref(), Some("42883"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_demo_migration_is_applied_once_and_a_product_run_leaves_it_alone() {
    let Some(db) = TestDb::start_demo().await else { return };
    let mut owner = db.owner_connection().await;
    // A second `up --demo` applies nothing.
    let with_demo = migrate::load_set(&migrate::default_dir(), true).unwrap();
    let report = migrate::up(&mut owner, &with_demo).await.unwrap();
    assert!(report.applied.is_empty(), "{:?}", report.applied);
    // A product-only run of the same database neither reads the demo folder nor complains about its ledger rows.
    let product_only = migrate::load_set(&migrate::default_dir(), false).unwrap();
    let report = migrate::up(&mut owner, &product_only).await.unwrap();
    assert!(report.applied.is_empty(), "{:?}", report.applied);
    // `status` lists both sets, all applied.
    let status = migrate::status(&owner, &with_demo).await.unwrap();
    assert!(status.iter().any(|(name, applied)| name == "demo/D001_demo" && *applied), "{status:?}");
    assert!(status.iter().any(|(name, applied)| name == "0027_school_maintenance" && *applied), "{status:?}");
    assert!(status.iter().all(|(_, applied)| *applied));
}
