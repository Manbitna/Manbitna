//! Tenant isolation (feature 001 T033; constitution II; quickstart V15).
//!
//! Every tenant table returns nothing of the other school, `schools` returns only the caller's row,
//! writes into another school fail, and `manbitna_app` can neither bypass row-level security nor
//! become a role that can.

use access_tests::{
    ACTIVE_MEMBERSHIPS, CONVERSATION_TABLES, DEMO_GLOBAL_TABLES, DEMO_TENANT_TABLES, GLOBAL_TABLES, PROFILE_PHOTO_TABLES, PAPER_TABLES, PRIVATE_TABLES, PROGRESS_TABLES, TENANT_TABLES, TIMETABLE_TABLES, TestDb,
    inbox::INBOX_TABLES, new_id, sqlstate,
};
use seed::ids;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_role_cannot_bypass_row_level_security() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;

    let me = app
        .query_one(
            "SELECT current_user::text, r.rolsuper, r.rolbypassrls, r.rolcreaterole, r.rolcreatedb \
               FROM pg_roles r WHERE r.rolname = current_user",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(me.get::<_, String>(0), "manbitna_app");
    assert!(!me.get::<_, bool>(1), "manbitna_app must not be a superuser");
    assert!(!me.get::<_, bool>(2), "manbitna_app must not have BYPASSRLS");
    assert!(!me.get::<_, bool>(3) && !me.get::<_, bool>(4), "manbitna_app must not create roles or databases");

    // It is not a member of any role that bypasses RLS.
    let members = app
        .query(
            "SELECT rolname::text FROM pg_roles \
              WHERE (rolsuper OR rolbypassrls) AND pg_has_role(current_user, oid, 'MEMBER')",
            &[],
        )
        .await
        .unwrap();
    assert!(members.is_empty(), "manbitna_app is a member of a bypassing role: {members:?}");

    // And SET ROLE to any role that has it fails (the owner and every superuser or BYPASSRLS role).
    let targets: Vec<String> = db
        .owner
        .query(
            "SELECT rolname::text FROM pg_roles WHERE rolsuper OR rolbypassrls OR rolname = 'manbitna_owner'",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(targets.contains(&"manbitna_owner".to_string()));
    for role in targets {
        let err = app
            .batch_execute(&format!("SET ROLE \"{role}\""))
            .await
            .expect_err(&format!("manbitna_app must not SET ROLE {role}"));
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "SET ROLE {role}: {err}");
        let err = app
            .batch_execute(&format!("SET SESSION AUTHORIZATION \"{role}\""))
            .await
            .expect_err(&format!("manbitna_app must not SET SESSION AUTHORIZATION {role}"));
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_table_is_tenant_scoped_or_unreachable() {
    let Some(db) = TestDb::start().await else { return };
    let tables: Vec<String> = db
        .owner
        .query(
            "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
              WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p') ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();

    // A demo database (feature 010) has the demo migration's tables too.
    let demo_tenant: &[(&str, &str)] = if db.is_demo() { &DEMO_TENANT_TABLES } else { &[] };
    let demo_global: &[&str] = if db.is_demo() { &DEMO_GLOBAL_TABLES } else { &[] };
    for table in &tables {
        let tenant = TENANT_TABLES
            .iter()
            .chain(TIMETABLE_TABLES.iter())
            .chain(access_tests::imports::IMPORT_TABLES.iter())
            .chain(access_tests::attendance::ATTENDANCE_TABLES.iter())
            .chain(INBOX_TABLES.iter())
            .chain(access_tests::tuition::TUITION_TABLES.iter())
            .chain(PROFILE_PHOTO_TABLES.iter())
        .chain(PROGRESS_TABLES.iter())
        .chain(PAPER_TABLES.iter())
        .chain(CONVERSATION_TABLES.iter())
        .chain(PRIVATE_TABLES.iter())
            .chain(demo_tenant.iter())
            .find(|(t, _)| t == table);
        let global = GLOBAL_TABLES.contains(&table.as_str()) || demo_global.contains(&table.as_str());
        assert!(
            tenant.is_some() ^ global,
            "table `{table}` is neither a listed tenant table nor a listed global table: \
             add it to the relevant tenant inventory (with FORCE ROW LEVEL SECURITY) or GLOBAL_TABLES"
        );
        let flags = db
            .owner
            .query_one(
                "SELECT relrowsecurity, relforcerowsecurity FROM pg_class WHERE oid = ('public.' || $1)::regclass",
                &[table],
            )
            .await
            .unwrap();
        if let Some((_, key)) = tenant {
            assert!(flags.get::<_, bool>(0) && flags.get::<_, bool>(1), "`{table}` needs ENABLE and FORCE ROW LEVEL SECURITY");
            let policy = db
                .owner
                .query_one(
                    "SELECT pg_get_expr(polqual, polrelid) FROM pg_policy \
                      WHERE polrelid = ('public.' || $1)::regclass AND polname = 'tenant_isolation'",
                    &[table],
                )
                .await
                .unwrap_or_else(|e| panic!("`{table}` has no tenant_isolation policy: {e}"));
            let expression: String = policy.get(0);
            assert!(
                expression.contains("current_school_id") && expression.contains(key),
                "`{table}` policy is `{expression}`"
            );
        } else if table != "schema_migrations" {
            assert!(flags.get::<_, bool>(0), "global table `{table}` should have RLS enabled (no policy) as a second wall");
        }
    }
    for (table, _) in TENANT_TABLES
        .iter()
        .chain(TIMETABLE_TABLES.iter())
        .chain(access_tests::imports::IMPORT_TABLES.iter())
        .chain(access_tests::attendance::ATTENDANCE_TABLES.iter())
        .chain(INBOX_TABLES.iter())
        .chain(access_tests::tuition::TUITION_TABLES.iter())
        .chain(PROFILE_PHOTO_TABLES.iter())
        .chain(PROGRESS_TABLES.iter())
        .chain(PAPER_TABLES.iter())
        .chain(CONVERSATION_TABLES.iter())
        .chain(PRIVATE_TABLES.iter())
    {
        assert!(tables.iter().any(|t| t == table), "tenant table `{table}` is missing");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn global_tables_are_not_reachable_by_the_app_role() {
    let Some(db) = TestDb::start().await else { return };
    // Each statement on its own transaction: an error aborts the one it is in.
    for table in GLOBAL_TABLES {
        for statement in [
            format!("SELECT * FROM public.{table}"),
            format!("INSERT INTO public.{table} DEFAULT VALUES"),
            format!("DELETE FROM public.{table}"),
        ] {
            let mut app = db.app().await;
            let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
            let err = request.tx.batch_execute(&statement).await.expect_err(&statement);
            assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_actor_sees_only_its_own_school() {
    let Some(db) = TestDb::start().await else { return };

    // The fixtures put rows of both schools in every tenant table, so the checks below mean something.
    for (table, key) in TENANT_TABLES {
        for school in [ids::SIDR, ids::NOUR] {
            let n: i64 = db
                .owner
                .query_one(&format!("SELECT count(*) FROM {table} WHERE {key} = $1"), &[&school])
                .await
                .unwrap()
                .get(0);
            assert!(n > 0, "the fixtures hold no `{table}` row of school {school}");
        }
    }

    for (who, membership, school) in ACTIVE_MEMBERSHIPS {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        assert_eq!(request.actor.school_id, school, "{who}");
        for (table, key) in TENANT_TABLES {
            let own: i64 = db
                .owner
                .query_one(&format!("SELECT count(*) FROM {table} WHERE {key} = $1"), &[&school])
                .await
                .unwrap()
                .get(0);
            let row = request
                .tx
                .query_one(
                    &format!("SELECT count(*), count(*) FILTER (WHERE {key} <> $1) FROM {table}"),
                    &[&school],
                )
                .await
                .unwrap();
            let (seen, foreign): (i64, i64) = (row.get(0), row.get(1));
            assert_eq!(foreign, 0, "{who} sees {foreign} row(s) of the other school in `{table}`");
            assert_eq!(seen, own, "{who} sees {seen} of its school's {own} rows in `{table}`");
        }
        let schools = request.tx.query("SELECT id FROM schools", &[]).await.unwrap();
        assert_eq!(schools.len(), 1, "{who}: `schools` must return only the caller's row");
        assert_eq!(schools[0].get::<_, uuid::Uuid>(0), school);

        // Looking a foreign row up by its id finds nothing.
        let other = if school == ids::SIDR { ids::NOUR } else { ids::SIDR };
        let found = request
            .tx
            .query("SELECT id FROM memberships WHERE school_id = $1 OR person_id IN (SELECT id FROM persons WHERE school_id = $1)", &[&other])
            .await
            .unwrap();
        assert!(found.is_empty(), "{who} found memberships of the other school");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn writes_into_another_school_fail() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // Updates reach only the caller's rows: the other school's rows are invisible, so 0 are touched.
    let touched = request
        .tx
        .execute("UPDATE campuses SET name = 'تعديل' WHERE school_id = $1", &[&ids::NOUR])
        .await
        .unwrap();
    assert_eq!(touched, 0);
    let touched = request
        .tx
        .execute("UPDATE persons SET archived_at = now() WHERE school_id = $1", &[&ids::NOUR])
        .await
        .unwrap();
    assert_eq!(touched, 0);
    let touched = request
        .tx
        .execute("UPDATE schools SET name_ar = 'تعديل' WHERE id = $1", &[&ids::NOUR])
        .await
        .unwrap();
    assert_eq!(touched, 0);
    drop(request);

    // The failed insert aborts its transaction, so it gets its own request.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // Insert with the other school's id: the policy's WITH CHECK refuses.
    let err = request
        .tx
        .execute(
            "INSERT INTO campuses (id, school_id, name) VALUES ($1, $2, 'خارج المدرسة')",
            &[&new_id(), &ids::NOUR],
        )
        .await
        .expect_err("insert into another school");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");

    drop(request);

    // Nour's data is untouched.
    let name: String = db
        .owner
        .query_one("SELECT name_ar FROM schools WHERE id = $1", &[&ids::NOUR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(name, "مدرسة النور");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn composite_foreign_keys_keep_rows_inside_their_school() {
    let Some(db) = TestDb::start().await else { return };
    // Even the owner cannot link a Sidr row to a Nour row.
    let mut owner = db.owner_connection().await;
    let tx = owner.transaction().await.unwrap();
    tx.execute("SELECT set_config('app.school_id', $1, true)", &[&ids::SIDR.to_string()])
        .await
        .unwrap();
    let err = tx
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, role, status, starts_on) \
             VALUES ($1, $2, $3, 'teacher', 'invited', DATE '2025-09-01')",
            &[&new_id(), &ids::SIDR, &ids::PERSON_NOUR_HUDA],
        )
        .await
        .expect_err("a Sidr membership of a Nour person");
    assert_eq!(sqlstate(&err).as_deref(), Some("23503"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_managers_change_school_settings() {
    let Some(db) = TestDb::start().await else { return };
    let update = "UPDATE schools SET contact_phone = '0000' WHERE id = $1";

    // Director: allowed. Administrator without manage_roles, teacher, guardian: nothing changes.
    for (who, membership, school, expected) in [
        ("director", ids::MEMBERSHIP_SIDR_DIRECTOR, ids::SIDR, 1),
        ("administrator", ids::MEMBERSHIP_SIDR_YUSUF, ids::SIDR, 0),
        ("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::SIDR, 0),
        ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::SIDR, 0),
    ] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        let touched = request.tx.execute(update, &[&school]).await.unwrap();
        assert_eq!(touched, expected, "{who}");
    }

    // An administrator who holds manage_roles may (data-model.md School, RLS).
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, reason) \
             VALUES ($1, $2, $3, 'manage_roles', 'test')",
            &[&new_id(), &ids::SIDR, &ids::MEMBERSHIP_SIDR_YUSUF],
        )
        .await
        .unwrap();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(request.tx.execute(update, &[&ids::SIDR]).await.unwrap(), 1);
}
