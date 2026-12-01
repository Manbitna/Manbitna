//! The template covers every shipped feature (feature 010 T043; FR-014, quickstart V15; research R7).
//!
//! After `seed demo-template`, every table that holds a school's data has at least one row of the
//! template school, except a short, commented allow-list. The tables come from the catalog (every
//! table of `public` with a `school_id`), and from the access suite's own lists, so a later feature
//! that adds a table without demo data fails here until its module under `tools/seed/src/demo/` writes
//! some. The template must also hold the content counts of data-model.md "Template content".

use std::collections::BTreeSet;

use access_tests::demo::TEMPLATE;
use access_tests::{DEMO_GLOBAL_TABLES, DEMO_TENANT_TABLES, TENANT_TABLES, TIMETABLE_TABLES, TestDb};
use tokio_postgres::GenericClient;
use uuid::Uuid;

/// Tables with a `school_id` that the template legitimately leaves empty. Keep this short: a feature
/// that ships school data adds its demo data instead of adding itself here (AGENTS.md).
const ALLOWED_EMPTY: [(&str, &str); 4] = [
    // A copy is never imported into, and the template is not a school anyone works in: a batch is
    // what a visitor starts in a copy (the sample rosters only, FR-013).
    ("import_batches", "the work of a visitor in a copy, never part of the template"),
    ("import_rows", "the rows of an import batch"),
    // Operators open a support window on a real school; a demo school has none to ask for.
    ("support_grants", "a platform operator's access to a real school"),
    // The mailbox fills when a copy invites someone (FR-012); the template sends nothing.
    ("demo_mailbox", "filled by what a copy would send"),
];

async fn tables_with_school(client: &impl GenericClient) -> BTreeSet<String> {
    client
        .query(
            "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
               JOIN pg_attribute a ON a.attrelid = c.oid AND a.attname = 'school_id' AND NOT a.attisdropped \
              WHERE n.nspname = 'public' AND c.relkind = 'r'",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

async fn count(client: &impl GenericClient, table: &str, school: Uuid) -> i64 {
    let key = if table == "schools" { "id" } else { "school_id" };
    client.query_one(&format!("SELECT count(*) FROM public.{table} WHERE {key} = $1"), &[&school]).await.unwrap().get(0)
}

/// The tables of `tables` with no template row that the allow-list does not excuse.
async fn uncovered(client: &impl GenericClient, tables: &BTreeSet<String>) -> Vec<String> {
    let allowed: BTreeSet<&str> = ALLOWED_EMPTY.iter().map(|(t, _)| *t).collect();
    let mut empty = Vec::new();
    for table in tables {
        if count(client, table, TEMPLATE).await == 0 && !allowed.contains(table.as_str()) {
            empty.push(table.clone());
        }
    }
    empty
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_tenant_table_holds_template_rows_except_the_commented_allow_list() {
    let Some(mut db) = TestDb::start_demo().await else { return };
    db.write_template().await;
    let pending: i64 = db.owner.query_one(
        "SELECT (SELECT count(*) FROM inbox_alert_intents WHERE school_id = $1 AND NOT complete)
           + (SELECT count(*) FROM inbox_dispatches WHERE school_id = $1 AND state IN ('pending', 'leased'))
           + (SELECT count(*) FROM demo_mailbox WHERE school_id = $1)", &[&TEMPLATE],
    ).await.unwrap().get(0);
    assert_eq!(pending, 0, "seeded inbox notices must never enqueue alerts");

    // The tables to check: the catalog's, so a table nobody listed is checked too...
    let mut tables = tables_with_school(&db.owner).await;
    tables.insert("schools".to_string());
    // ...and the access suite's lists must be inside it, so the two cannot drift apart.
    for (table, _) in TENANT_TABLES.iter().chain(TIMETABLE_TABLES.iter()).chain(DEMO_TENANT_TABLES.iter()) {
        assert!(tables.contains(*table), "`{table}` is listed by the access suite but has no school_id in the catalog");
    }
    // The demo's platform tables are not the school's data: none of them is the template's.
    for table in DEMO_GLOBAL_TABLES {
        tables.remove(table);
    }
    // The allow-list names real tables, so it cannot silently outlive them.
    for (table, why) in ALLOWED_EMPTY {
        assert!(tables.contains(table), "the allow-list names `{table}` ({why}), which is not a tenant table");
    }

    let empty = uncovered(&db.owner, &tables).await;
    assert!(
        empty.is_empty(),
        "the demo template has no rows in {empty:?}: a feature that adds school data adds its demo data in `tools/seed/src/demo/` in the same change (AGENTS.md)"
    );
    // The allow-list is short on purpose.
    assert!(ALLOWED_EMPTY.len() <= 8, "the allow-list is for exceptions, not for features without demo data");
    // And an allowed table that does hold rows is a stale exception.
    for (table, why) in ALLOWED_EMPTY {
        if table != "demo_mailbox" {
            let n = count(&db.owner, table, TEMPLATE).await;
            assert_eq!(n, 0, "`{table}` ({why}) now holds template rows: take it off the allow-list");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_later_features_table_without_demo_data_is_caught() {
    let Some(mut db) = TestDb::start_demo().await else { return };
    db.write_template().await;
    // What a later feature's migration does: a tenant table the template does not fill.
    db.owner.batch_execute("CREATE TABLE zz_later_feature (school_id uuid NOT NULL REFERENCES schools (id), note text)").await.unwrap();
    let mut tables = tables_with_school(&db.owner).await;
    for table in DEMO_GLOBAL_TABLES {
        tables.remove(table);
    }
    assert_eq!(uncovered(&db.owner, &tables).await, vec!["zz_later_feature".to_string()]);
    // Its demo data is what makes the check pass again.
    db.owner.batch_execute(&format!("INSERT INTO zz_later_feature (school_id, note) VALUES ('{TEMPLATE}', 'demo')")).await.unwrap();
    assert!(uncovered(&db.owner, &tables).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_template_holds_the_content_of_the_data_model() {
    let Some(mut db) = TestDb::start_demo().await else { return };
    db.write_template().await;
    let n = |table: &'static str, filter: &'static str| {
        let c = &db.owner;
        async move {
            c.query_one(&format!("SELECT count(*) FROM public.{table} WHERE school_id = $1 {filter}"), &[&TEMPLATE]).await.unwrap().get::<_, i64>(0)
        }
    };
    // data-model.md "Template content".
    assert_eq!(n("terms", "").await, 3, "three terms");
    assert_eq!(n("programmes", "").await, 3, "full-time, Arabic and Qur'an");
    assert_eq!(n("rooms", "").await, 6, "six rooms");
    assert_eq!(n("staff", "").await, 12, "twelve staff");
    assert_eq!(n("groups", "").await, 8, "eight groups");
    assert_eq!(n("demo_personas", "").await, 7, "seven personas");
    let students = n("students", "").await;
    assert!((90..=110).contains(&students), "about 100 students, found {students}");
    // About 60 families: their guardians are at least as many (a family has one or two).
    let guardians = n("guardians", "").await;
    assert!(guardians >= 60, "about 60 families, found {guardians} guardians");
    assert!(n("students", "AND status::text = 'withdrawn'").await >= 1, "a withdrawn student");
    assert!(n("students", "AND status::text = 'applicant'").await >= 3, "three applicants");
    assert!(n("students", "AND adult_learner").await >= 1, "an adult learner");
    assert!(n("timetables", "AND status::text = 'published'").await >= 1, "a published timetable");
    assert!(n("sessions", "").await > 0, "the term's sessions are materialised");
    assert!(n("contact_numbers", "AND verified_at IS NULL").await >= 1, "unverified numbers");
}
