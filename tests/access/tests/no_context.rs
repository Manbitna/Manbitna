//! Unset context (feature 001 T034; research R3): with no `app.school_id`, every tenant table
//! returns zero rows. The context is transaction-local, so it never leaks to the next transaction
//! on a pooled connection.

use access_tests::{CONVERSATION_TABLES, PROFILE_PHOTO_TABLES, PAPER_TABLES, PRIVATE_TABLES, PROGRESS_TABLES, TENANT_TABLES, TIMETABLE_TABLES, TestDb, new_id, new_token_hash};
use db::context::begin_request;
use seed::ids;

async fn assert_all_empty(client: &impl tokio_postgres::GenericClient, what: &str) {
    for (table, _) in TENANT_TABLES
        .into_iter()
        .chain(TIMETABLE_TABLES)
        .chain(access_tests::imports::IMPORT_TABLES)
        .chain(access_tests::attendance::ATTENDANCE_TABLES)
        .chain(access_tests::inbox::INBOX_TABLES)
        .chain(access_tests::tuition::TUITION_TABLES)
        .chain(PROFILE_PHOTO_TABLES)
        .chain(PROGRESS_TABLES)
        .chain(PAPER_TABLES)
        .chain(CONVERSATION_TABLES)
        .chain(PRIVATE_TABLES)
    {
        let n: i64 = client
            .query_one(&format!("SELECT count(*) FROM {table}"), &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0, "{what}: `{table}` returned {n} row(s)");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_context_means_no_rows() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let unset: Option<uuid::Uuid> = app.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get(0);
    assert_eq!(unset, None);
    assert_all_empty(&app, "no context").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_empty_or_unknown_context_means_no_rows() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    for value in ["", &new_id().to_string()] {
        let tx = app.transaction().await.unwrap();
        tx.execute("SELECT set_config('app.school_id', $1, true)", &[&value]).await.unwrap();
        assert_all_empty(&tx, &format!("context `{value}`")).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_request_leaves_no_context() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    // An unknown token, and a real session used with another account's membership.
    let refused = begin_request(&mut app, &new_token_hash(), ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().is_none();
    assert!(refused);
    let token = db.session_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let refused = begin_request(&mut app, &token, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().is_none();
    assert!(refused);

    // The same, but looking at the tables inside the very transaction that asked.
    let tx = app.transaction().await.unwrap();
    let rows = tx
        .query("SELECT * FROM app.begin_request($1, $2)", &[&new_token_hash(), &ids::MEMBERSHIP_SIDR_DIRECTOR])
        .await
        .unwrap();
    assert!(rows.is_empty());
    assert_all_empty(&tx, "after a refused begin_request").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_context_does_not_outlive_its_transaction() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    {
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let n: i64 = request.tx.query_one("SELECT count(*) FROM persons", &[]).await.unwrap().get(0);
        assert!(n > 0);
        request.commit().await.unwrap();
    }
    // The same connection, as a pooled connection would be reused by another request.
    assert_all_empty(&app, "after COMMIT on a reused connection").await;
    {
        let request = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
        drop(request); // rollback
    }
    assert_all_empty(&app, "after ROLLBACK on a reused connection").await;
}
