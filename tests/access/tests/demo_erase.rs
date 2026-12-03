//! Erasing a copy (feature 010 T024; FR-010, SC-006; research R4, R8).
//!
//! Erasing a whole school is not rewriting history: its records leave together, in a maintenance window
//! of that school that no other school's guards honour. Afterwards nothing of the copy is left in any
//! table (not its accounts, sessions, visits or a visitor's own imports), and other copies and the
//! template are untouched. The cleanup erases only copies idle for 7 days, at most `max` a call.

use access_tests::TestDb;
use access_tests::demo::{TEMPLATE, day_in_week, enter, new_copy, total_rows, visit};
use access_tests::new_token_hash;
use uuid::Uuid;

async fn ready() -> Option<TestDb> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    Some(db)
}

async fn account_ids(db: &TestDb, school: Uuid) -> Vec<Uuid> {
    db.owner
        .query("SELECT account_id FROM memberships WHERE school_id = $1 AND account_id IS NOT NULL ORDER BY 1", &[&school])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

async fn exists(db: &TestDb, school: Uuid) -> bool {
    db.owner.query_one("SELECT EXISTS (SELECT FROM schools WHERE id = $1)", &[&school]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn erasing_a_copy_leaves_no_row_of_it_and_touches_nothing_else() {
    let Some(db) = ready().await else { return };
    let (a, b) = (new_copy(&db.owner, &visit(1), day_in_week(0)).await, new_copy(&db.owner, &visit(2), day_in_week(0)).await);
    // Copy A is used: sessions, a role change, and an import of the visitor's own.
    for persona in ["director", "teacher", "guardian"] {
        assert_eq!(enter(&db.owner, &visit(1), persona, &new_token_hash()).await.0, "ok");
    }
    db.owner
        .execute(
            "INSERT INTO import_batches (id, school_id, file_name, source_format, date_format, rows_expected, created_by) \
             SELECT $1, $2, 'roster.csv', (enum_range(NULL::import_source))[1], (enum_range(NULL::import_date_format))[1], 3, m.id \
               FROM memberships m WHERE m.school_id = $2 AND m.role = 'director'",
            &[&access_tests::new_id(), &a],
        )
        .await
        .unwrap();
    let accounts = account_ids(&db, a).await;
    // The seven personas' accounts, and those of the guardians who opened the latest notice (feature 012).
    assert_eq!(accounts.len(), account_ids(&db, TEMPLATE).await.len());
    assert!(accounts.len() > 7);
    let sessions: i64 = db.owner.query_one("SELECT count(*) FROM auth_sessions WHERE account_id = ANY ($1)", &[&accounts]).await.unwrap().get(0);
    assert_eq!(sessions, 3);
    assert!(total_rows(&db.owner, a).await > 1000);
    let (b_before, template_before) = (total_rows(&db.owner, b).await, total_rows(&db.owner, TEMPLATE).await);
    let b_accounts = account_ids(&db, b).await;

    let erased: bool = db.owner.query_one("SELECT app.demo_erase_copy($1)", &[&a]).await.unwrap().get(0);
    assert!(erased);

    assert_eq!(total_rows(&db.owner, a).await, 0, "rows of the erased copy remain");
    assert!(!exists(&db, a).await);
    let left: i64 = db.owner.query_one("SELECT count(*) FROM accounts WHERE id = ANY ($1)", &[&accounts]).await.unwrap().get(0);
    assert_eq!(left, 0, "the copy's accounts remain");
    let left: i64 = db.owner.query_one("SELECT count(*) FROM auth_sessions WHERE account_id = ANY ($1)", &[&accounts]).await.unwrap().get(0);
    assert_eq!(left, 0, "the copy's sessions remain");
    let left: i64 = db.owner.query_one("SELECT count(*) FROM demo_visits WHERE token_hash = $1", &[&visit(1)]).await.unwrap().get(0);
    assert_eq!(left, 0, "the copy's visit remains");
    assert_eq!(total_rows(&db.owner, b).await, b_before, "another copy changed");
    assert_eq!(total_rows(&db.owner, TEMPLATE).await, template_before, "the template changed");
    assert_eq!(account_ids(&db, b).await, b_accounts);
    // The visit points at nothing now: entering says the copy has ended.
    assert_eq!(enter(&db.owner, &visit(1), "director", &new_token_hash()).await.0, "copy_ended");
    // Erasing again, or erasing something that is not a copy (the template), does nothing.
    let again: bool = db.owner.query_one("SELECT app.demo_erase_copy($1)", &[&a]).await.unwrap().get(0);
    assert!(!again);
    let template: bool = db.owner.query_one("SELECT app.demo_erase_copy($1)", &[&TEMPLATE]).await.unwrap().get(0);
    assert!(!template, "the template is never erased as a copy");
    assert!(exists(&db, TEMPLATE).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_fixture_schools_are_untouched_by_a_copy_and_its_erasure() {
    let Some(db) = ready().await else { return };
    let before: Vec<i64> = {
        let mut v = Vec::new();
        for school in [seed::ids::SIDR, seed::ids::NOUR] {
            v.push(total_rows(&db.owner, school).await);
        }
        v
    };
    let copy = new_copy(&db.owner, &visit(1), day_in_week(0)).await;
    db.owner.query_one("SELECT app.demo_erase_copy($1)", &[&copy]).await.unwrap();
    let mut after = Vec::new();
    for school in [seed::ids::SIDR, seed::ids::NOUR] {
        after.push(total_rows(&db.owner, school).await);
    }
    assert_eq!(before, after);
    // And the guards still protect them: the window of the erasure ended with its transaction.
    let err = db.owner.execute("DELETE FROM audit_events WHERE school_id = $1", &[&seed::ids::SIDR]).await.expect_err("protected");
    assert_eq!(access_tests::sqlstate(&err).as_deref(), Some("42501"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cleanup_erases_only_copies_idle_for_seven_days_and_at_most_max_a_call() {
    let Some(db) = ready().await else { return };
    // Five copies, each used once (so each has a session). Ages of their last use, in days:
    // oldest idle 12, 10, 9, 8 (all expired), and one idle for 6 days (not yet), then a fresh one.
    let ages = [12i64, 10, 9, 8, 6, 0];
    let mut copies = Vec::new();
    for (i, age) in ages.iter().enumerate() {
        let n = u32::try_from(i + 1).unwrap();
        let copy = new_copy(&db.owner, &visit(n), day_in_week(0)).await;
        assert_eq!(enter(&db.owner, &visit(n), "director", &new_token_hash()).await.0, "ok");
        let accounts = account_ids(&db, copy).await;
        db.owner
            .execute("UPDATE auth_sessions SET last_seen_at = now() - make_interval(days => $2::int) WHERE account_id = ANY ($1)", &[&accounts, &i32::try_from(*age).unwrap()])
            .await
            .unwrap();
        db.owner
            .execute("UPDATE demo_copies SET created_at = now() - make_interval(days => $2::int) WHERE school_id = $1", &[&copy, &i32::try_from(*age + 1).unwrap()])
            .await
            .unwrap();
        copies.push(copy);
    }
    // The template is idle for ever and must never be a candidate.
    let first: i32 = db.owner.query_one("SELECT app.demo_erase_expired(2)", &[]).await.unwrap().get(0);
    assert_eq!(first, 2, "at most max a call");
    assert!(!exists(&db, copies[0]).await && !exists(&db, copies[1]).await, "the longest idle go first");
    assert!(exists(&db, copies[2]).await && exists(&db, copies[3]).await);
    let second: i32 = db.owner.query_one("SELECT app.demo_erase_expired(5)", &[]).await.unwrap().get(0);
    assert_eq!(second, 2, "the two other expired copies");
    assert!(!exists(&db, copies[2]).await && !exists(&db, copies[3]).await);
    assert!(exists(&db, copies[4]).await, "idle for 6 days: kept");
    assert!(exists(&db, copies[5]).await, "used today: kept");
    assert!(exists(&db, TEMPLATE).await);
    let third: i32 = db.owner.query_one("SELECT app.demo_erase_expired(5)", &[]).await.unwrap().get(0);
    assert_eq!(third, 0);
    for erased in &copies[..4] {
        assert_eq!(total_rows(&db.owner, *erased).await, 0);
    }
    // The last use is the newest sign-in activity: a copy whose session is refreshed is no longer idle.
    let accounts = account_ids(&db, copies[4]).await;
    db.owner.execute("UPDATE auth_sessions SET last_seen_at = now() - interval '8 days' WHERE account_id = ANY ($1)", &[&accounts]).await.unwrap();
    db.owner.execute("UPDATE demo_copies SET created_at = now() - interval '9 days' WHERE school_id = $1", &[&copies[4]]).await.unwrap();
    db.owner.execute("UPDATE auth_sessions SET last_seen_at = now() WHERE account_id = ANY ($1) AND id = (SELECT id FROM auth_sessions WHERE account_id = ANY ($1) LIMIT 1)", &[&accounts]).await.unwrap();
    let kept: i32 = db.owner.query_one("SELECT app.demo_erase_expired(5)", &[]).await.unwrap().get(0);
    assert_eq!(kept, 0, "a session used now keeps the copy");
    // A copy that was never entered is judged by its creation.
    let quiet = new_copy(&db.owner, &visit(50), day_in_week(0)).await;
    db.owner.execute("UPDATE demo_copies SET created_at = now() - interval '8 days' WHERE school_id = $1", &[&quiet]).await.unwrap();
    let gone: i32 = db.owner.query_one("SELECT app.demo_erase_expired(5)", &[]).await.unwrap().get(0);
    assert_eq!(gone, 1);
    assert!(!exists(&db, quiet).await);
}
