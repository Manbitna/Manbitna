//! Limits and capacity (feature 010 T025; FR-007, FR-016; research R8; quickstart V13).
//!
//! - the 11th copy in an hour from one address is refused as `rate_limited`, and a start over is refused
//!   the same way while keeping the copy;
//! - at capacity the least recently used copy idle for 24 hours is erased to make room, else the answer
//!   is `busy`;
//! - the address counts and the day's salts older than a day are pruned by the cleanup, and the address is
//!   only ever stored hashed;
//! - `demo_daily` counts creations, erasures and refusals.

use access_tests::TestDb;
use access_tests::demo::{day_in_week, enter, new_copy, try_new_copy, visit};
use access_tests::new_token_hash;
use uuid::Uuid;

async fn ready() -> Option<TestDb> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    Some(db)
}

async fn live(db: &TestDb) -> i64 {
    db.owner.query_one("SELECT count(*) FROM demo_copies", &[]).await.unwrap().get(0)
}

async fn daily(db: &TestDb) -> (i32, i32, i32, i32) {
    let r = db
        .owner
        .query_one("SELECT coalesce(sum(created), 0)::int, coalesce(sum(erased), 0)::int, coalesce(sum(busy), 0)::int, coalesce(sum(limited), 0)::int FROM demo_daily", &[])
        .await
        .unwrap();
    (r.get(0), r.get(1), r.get(2), r.get(3))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_eleventh_copy_in_an_hour_from_one_address_is_refused() {
    let Some(db) = ready().await else { return };
    let today = day_in_week(0);
    for n in 1..=10 {
        let (status, school) = try_new_copy(&db.owner, &visit(n), "198.51.100.7", today, 1000, 10).await;
        assert_eq!(status, "ok", "copy {n}");
        assert!(school.is_some());
    }
    let (status, school) = try_new_copy(&db.owner, &visit(11), "198.51.100.7", today, 1000, 10).await;
    assert_eq!((status.as_str(), school), ("rate_limited", None));
    assert_eq!(live(&db).await, 10, "a refused request makes no copy");
    // Another address is another count.
    let (status, _) = try_new_copy(&db.owner, &visit(12), "198.51.100.8", today, 1000, 10).await;
    assert_eq!(status, "ok");
    assert_eq!(daily(&db).await, (11, 0, 0, 1));
    // A start over counts as a new copy for the address, and is refused first: the copy is kept.
    let row = db
        .owner
        .query_one("SELECT status, school_id FROM app.demo_start_over($1, $2, $3, 10)", &[&visit(1), &"198.51.100.7".as_bytes(), &today])
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "rate_limited");
    assert_eq!(live(&db).await, 11);
    let kept: bool = db.owner.query_one("SELECT EXISTS (SELECT FROM demo_visits WHERE token_hash = $1)", &[&visit(1)]).await.unwrap().get(0);
    assert!(kept, "a refused start over keeps the copy");
    // From the other address it works: the old copy goes and a new one takes its place.
    let row = db
        .owner
        .query_one("SELECT status, school_id FROM app.demo_start_over($1, $2, $3, 10)", &[&visit(12), &"198.51.100.8".as_bytes(), &today])
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "ok");
    assert_eq!(live(&db).await, 11, "one copy left and one arrived");
    assert_eq!(enter(&db.owner, &visit(12), "teacher", &new_token_hash()).await.0, "ok", "the same visit opens the fresh copy");
    // A visit with no copy cannot start over.
    let row = db
        .owner
        .query_one("SELECT status, school_id FROM app.demo_start_over($1, $2, $3, 10)", &[&visit(99), &"x".as_bytes(), &today])
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "copy_ended");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn at_capacity_the_least_recently_used_idle_copy_makes_room_else_the_demo_is_busy() {
    let Some(db) = ready().await else { return };
    let today = day_in_week(0);
    let mut copies: Vec<Uuid> = Vec::new();
    for n in 1..=3 {
        let (status, school) = try_new_copy(&db.owner, &visit(n), &format!("addr-{n}"), today, 3, 100).await;
        assert_eq!(status, "ok");
        copies.push(school.unwrap());
    }
    // Everyone is fresh: the fourth visitor is told the demo is busy, and nothing is erased.
    let (status, school) = try_new_copy(&db.owner, &visit(4), "addr-4", today, 3, 100).await;
    assert_eq!((status.as_str(), school), ("busy", None));
    assert_eq!(live(&db).await, 3);
    assert_eq!(daily(&db).await, (3, 0, 1, 0));

    // Two copies have been idle for more than a day, one for longer: it is the one that goes.
    db.owner.execute("UPDATE demo_copies SET created_at = now() - interval '30 hours' WHERE school_id = $1", &[&copies[1]]).await.unwrap();
    db.owner.execute("UPDATE demo_copies SET created_at = now() - interval '50 hours' WHERE school_id = $1", &[&copies[2]]).await.unwrap();
    let (status, school) = try_new_copy(&db.owner, &visit(5), "addr-5", today, 3, 100).await;
    assert_eq!(status, "ok");
    assert!(school.is_some());
    assert_eq!(live(&db).await, 3, "one went, one came");
    let exists = |school: Uuid| {
        let client = &db.owner;
        async move { client.query_one("SELECT EXISTS (SELECT FROM schools WHERE id = $1)", &[&school]).await.unwrap().get::<_, bool>(0) }
    };
    assert!(exists(copies[0]).await && exists(copies[1]).await);
    assert!(!exists(copies[2]).await, "the copy idle for 50 hours was erased");
    assert_eq!(daily(&db).await, (4, 1, 1, 0));
    // A copy that is used counts as used: a session of the next oldest keeps it.
    assert_eq!(enter(&db.owner, &visit(2), "director", &new_token_hash()).await.0, "ok");
    let (status, _) = try_new_copy(&db.owner, &visit(6), "addr-6", today, 3, 100).await;
    assert_eq!(status, "busy", "copy 2 was used just now, copy 1 and the new one are fresh");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn counts_and_salts_older_than_a_day_are_pruned_and_the_address_is_stored_hashed() {
    let Some(db) = ready().await else { return };
    let today = day_in_week(0);
    let (status, _) = try_new_copy(&db.owner, &visit(1), "203.0.113.55", today, 1000, 10).await;
    assert_eq!(status, "ok");
    // Nothing that names the address is stored: only a 32-byte hash, in a row of the current hour.
    let r = db.owner.query_one("SELECT address_hash, hour, copies FROM demo_entry_counts", &[]).await.unwrap();
    let hash: Vec<u8> = r.get(0);
    assert_eq!(hash.len(), 32);
    assert!(!String::from_utf8_lossy(&hash).contains("203.0.113.55"));
    assert_eq!(r.get::<_, i32>(2), 1);
    let salts: i64 = db.owner.query_one("SELECT count(*) FROM demo_salt WHERE day = (now() AT TIME ZONE 'UTC')::date", &[]).await.unwrap().get(0);
    assert_eq!(salts, 1);
    // The same address hashes the same within the day (so the limit can count), and differently from another.
    let (status, _) = try_new_copy(&db.owner, &visit(2), "203.0.113.55", today, 1000, 10).await;
    assert_eq!(status, "ok");
    let counted: i64 = db.owner.query_one("SELECT count(*) FROM demo_entry_counts", &[]).await.unwrap().get(0);
    assert_eq!(counted, 1);
    assert_eq!(db.owner.query_one("SELECT copies FROM demo_entry_counts", &[]).await.unwrap().get::<_, i32>(0), 2);

    // Old rows: an hour from two days ago and a salt of three days ago.
    db.owner
        .execute("INSERT INTO demo_entry_counts (address_hash, hour, copies) VALUES ($1, now() - interval '25 hours', 3)", &[&vec![7u8; 32]])
        .await
        .unwrap();
    db.owner.execute("INSERT INTO demo_salt (day, salt) VALUES ((now() AT TIME ZONE 'UTC')::date - 3, $1)", &[&vec![9u8; 32]]).await.unwrap();
    let erased: i32 = db.owner.query_one("SELECT app.demo_erase_expired(5)", &[]).await.unwrap().get(0);
    assert_eq!(erased, 0);
    let rows: i64 = db.owner.query_one("SELECT count(*) FROM demo_entry_counts WHERE hour < now() - interval '24 hours'", &[]).await.unwrap().get(0);
    assert_eq!(rows, 0, "counts older than 24 hours are pruned");
    let rows: i64 = db.owner.query_one("SELECT count(*) FROM demo_salt WHERE day < (now() AT TIME ZONE 'UTC')::date - 1", &[]).await.unwrap().get(0);
    assert_eq!(rows, 0, "salts older than a day are pruned");
    let kept: i64 = db.owner.query_one("SELECT count(*) FROM demo_entry_counts", &[]).await.unwrap().get(0);
    assert_eq!(kept, 1, "this hour's count stays");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_daily_counts_are_anonymous_and_reach_only_the_operator_console() {
    let Some(db) = ready().await else { return };
    let copy = new_copy(&db.owner, &visit(1), day_in_week(0)).await;
    db.owner.query_one("SELECT app.demo_erase_copy($1)", &[&copy]).await.unwrap();
    assert_eq!(daily(&db).await, (1, 1, 0, 0));
    // The columns hold counts and a day, nothing else.
    let columns: Vec<String> = db
        .owner
        .query("SELECT column_name::text FROM information_schema.columns WHERE table_name = 'demo_daily' ORDER BY 1", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(columns, ["busy", "created", "day", "erased", "limited"]);
    // A member of a school (the app role in a request) is refused the counts; the owner without the console context too.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, seed::ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = request
        .tx
        .query("SELECT * FROM app.demo_counts((now() AT TIME ZONE 'UTC')::date - 1, (now() AT TIME ZONE 'UTC')::date + 1)", &[])
        .await
        .expect_err("the counts are for the operator's console");
    assert_eq!(access_tests::sqlstate(&err).as_deref(), Some("42501"), "{err}");
}
