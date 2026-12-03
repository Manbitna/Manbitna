//! Helpers of the demo suites (feature 010): making, entering and measuring copies of the demo template
//! through the functions of `migrations/demo/D001_demo.sql`, as the owner (the copy and erase functions
//! are `SECURITY DEFINER`, so the owner and the app role reach them the same way).

use chrono::NaiveDate;
use sha2::{Digest, Sha256};
use tokio_postgres::GenericClient;
use uuid::Uuid;

pub use seed::demo::{ANCHOR, SCHOOL as TEMPLATE};

/// 32 bytes standing in for the SHA-256 of a visit cookie, one per `n`.
pub fn visit(n: u32) -> Vec<u8> {
    Sha256::digest(format!("demo-test-visit-{n}-{}", std::process::id())).to_vec()
}

/// A school date in the anchor week or `weeks` weeks from it: the Wednesday of that week.
pub fn day_in_week(weeks: i64) -> NaiveDate {
    ANCHOR + chrono::Duration::days(weeks * 7 + 3)
}

/// `app.demo_new_copy` with generous limits. Returns `(status, school_id)`.
pub async fn try_new_copy(
    client: &impl GenericClient,
    visit: &[u8],
    address: &str,
    today: NaiveDate,
    max_copies: i32,
    per_hour: i32,
) -> (String, Option<Uuid>) {
    let row = client
        .query_one(
            "SELECT status, school_id FROM app.demo_new_copy($1, $2, $3, $4, $5)",
            &[&visit, &address.as_bytes(), &today, &max_copies, &per_hour],
        )
        .await
        .unwrap_or_else(|e| panic!("demo_new_copy: {e}"));
    (row.get(0), row.get(1))
}

/// A copy made for `visit`, from a distinct address and with generous limits. Panics unless it is made.
pub async fn new_copy(client: &impl GenericClient, visit: &[u8], today: NaiveDate) -> Uuid {
    let address = format!("test-address-{}", hex(visit));
    let (status, school) = try_new_copy(client, visit, &address, today, 1000, 1000).await;
    assert_eq!(status, "ok", "the copy was refused");
    school.expect("a school id")
}

/// A copy as it would be made at `now` (a timestamp such as `2026-12-01T09:20:00Z`, or `infinity`): the
/// template moved to `today`'s week, then stripped of the registers of the sessions that end at or after
/// `now` (`migrations/demo/D004`). `infinity` keeps every register, whatever the clock says, so the tests
/// of the copy's fidelity do not depend on the hour they run at.
pub async fn new_copy_at(client: &impl GenericClient, visit: &[u8], today: NaiveDate, now: &str) -> Uuid {
    client
        .query_one("SELECT app.demo_make_copy_at($1, $2, $3::text::timestamptz)", &[&visit, &today, &now])
        .await
        .unwrap_or_else(|e| panic!("demo_make_copy_at: {e:?}"))
        .get(0)
}

/// `app.demo_enter` for a persona. Returns `(status, membership_id)`.
pub async fn enter(client: &impl GenericClient, visit: &[u8], persona: &str, session_hash: &[u8]) -> (String, Option<Uuid>) {
    let row = client
        .query_one(
            "SELECT status, membership_id FROM app.demo_enter($1, $2, $3, 'web', 'test')",
            &[&visit, &persona, &session_hash],
        )
        .await
        .unwrap_or_else(|e| panic!("demo_enter: {e}"));
    (row.get(0), row.get(1))
}

/// The tables of a copy, in foreign-key order, as `app.demo_copy_plan` says (the schools row first).
pub async fn plan(client: &impl GenericClient, erase: bool) -> Vec<(String, Option<Vec<String>>)> {
    client
        .query("SELECT tbl, deferred_columns FROM app.demo_copy_plan($1) ORDER BY seq", &[&erase])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// Rows with this school id in a table (`schools` is keyed by `id`).
pub async fn rows(client: &impl GenericClient, table: &str, school: Uuid) -> i64 {
    let key = if table == "schools" { "id" } else { "school_id" };
    client
        .query_one(&format!("SELECT count(*) FROM public.{table} WHERE {key} = $1"), &[&school])
        .await
        .unwrap()
        .get(0)
}

/// The number of rows of the school over every table that has a `school_id`, the demo platform tables
/// included, plus the school row itself.
pub async fn total_rows(client: &impl GenericClient, school: Uuid) -> i64 {
    let tables: Vec<String> = client
        .query(
            "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
               JOIN pg_attribute a ON a.attrelid = c.oid AND a.attname = 'school_id' AND NOT a.attisdropped \
              WHERE n.nspname = 'public' AND c.relkind = 'r' ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut total = rows(client, "schools", school).await;
    for table in tables {
        total += rows(client, &table, school).await;
    }
    total
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().take(8).map(|b| format!("{b:02x}")).collect()
}
