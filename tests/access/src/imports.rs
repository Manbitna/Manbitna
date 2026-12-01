//! Helpers of the import suites (feature 002 T069 to T071, T077): rows to stage, and the steps of a
//! batch run the way the application runs them, one request (one transaction) per step.
//!
//! The rows are `domain::import::RawRow`s, checked and staged with the same functions the Worker
//! uses (`domain::import::check_row`, `db::imports::stage_row`). Everything is invented.

use chrono::NaiveDate;
use db::context::Request;
use db::imports::{Batch, ImportError, NewBatch};
use domain::import::{self, Context, DateFormat, RawGuardian, RawRow, RawStudent};
use serde_json::Value;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::{TestDb, new_id};

/// The import tables of feature 002 (T075), for the isolation and no-context suites.
pub const IMPORT_TABLES: [(&str, &str); 2] = [("import_batches", "school_id"), ("import_rows", "school_id")];

/// A row: a student and up to three guardians `(name, relationship, phone)`.
pub fn row(row_no: i32, name: &str, dob: &str, sex: &str, guardians: &[(&str, &str, &str)]) -> RawRow {
    RawRow {
        row_no,
        student: RawStudent { name_ar: name.into(), date_of_birth: dob.into(), sex: sex.into(), ..RawStudent::default() },
        guardians: guardians
            .iter()
            .map(|(n, r, p)| RawGuardian { name_ar: (*n).into(), relationship: (*r).into(), phone: (*p).into(), ..RawGuardian::default() })
            .collect(),
    }
}

/// The 12 canonical rows of `tools/seed/fixtures/roster-sample.canonical.json`.
pub fn sample_rows() -> Vec<RawRow> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/seed/fixtures/roster-sample.canonical.json");
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the sample's canonical rows")).expect("JSON");
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    json["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| RawRow {
            row_no: r["row_no"].as_i64().expect("row_no") as i32,
            student: RawStudent {
                name_ar: text(&r["student"], "name_ar"),
                name_latin: text(&r["student"], "name_latin"),
                date_of_birth: text(&r["student"], "date_of_birth"),
                sex: text(&r["student"], "sex"),
                school_number: text(&r["student"], "school_number"),
                enrolled_on: text(&r["student"], "enrolled_on"),
                adult_learner: text(&r["student"], "adult_learner"),
            },
            guardians: r["guardians"]
                .as_array()
                .expect("guardians")
                .iter()
                .map(|g| RawGuardian {
                    name_ar: text(g, "name_ar"),
                    name_latin: text(g, "name_latin"),
                    relationship: text(g, "relationship"),
                    phone: text(g, "phone"),
                    email: text(g, "email"),
                    ..RawGuardian::default()
                })
                .collect(),
        })
        .collect()
}

/// One request of `membership`: opens it, runs `f`, commits when `f` succeeded.
macro_rules! step {
    ($db:expr, $membership:expr, |$req:ident| $body:expr) => {{
        let mut conn = $db.app().await;
        let $req = $db.act_as(&mut conn, $membership).await;
        let out = $body;
        if out.is_ok() {
            $req.commit().await.expect("commit");
        }
        out
    }};
}

/// Starts a batch of `rows_expected` rows.
pub async fn start(db: &TestDb, membership: Uuid, rows_expected: i32, format: DateFormat) -> Result<Uuid, ImportError> {
    let id = new_id();
    step!(db, membership, |req| {
        let new = NewBatch { file_name: "roster-sample.csv", source_format: "csv", date_format: format.as_str(), rows_expected };
        db::imports::create(&req.tx, &req.actor, req.request_id, id, &new).await.map(|_| id)
    })
}

/// Stages `rows` as chunk `index`, with the importer's context (`with_phone`: holds contact_visibility).
pub async fn stage(db: &TestDb, membership: Uuid, batch: Uuid, index: i32, rows: &[RawRow], format: DateFormat, with_phone: bool) -> Result<Batch, ImportError> {
    step!(db, membership, |req| {
        let chunk = db::imports::chunk_context(&req.tx, batch).await?;
        let ctx = Context { today: chunk.today, date_format: format, phone_region: &req.actor.school.phone_region, with_phone };
        let staged: Vec<_> = rows.iter().map(|r| db::imports::stage_row(&import::check_row(r, &ctx))).collect();
        db::imports::put_chunk(&req.tx, &chunk, index, &staged).await
    })
}

/// Stages all rows in chunks of 50.
pub async fn stage_all(db: &TestDb, membership: Uuid, batch: Uuid, rows: &[RawRow], format: DateFormat, with_phone: bool) {
    for (i, chunk) in rows.chunks(db::imports::CHUNK_ROWS).enumerate() {
        stage(db, membership, batch, i as i32, chunk, format, with_phone).await.expect("stage");
    }
}

pub async fn analyse(db: &TestDb, membership: Uuid, batch: Uuid) -> Result<Batch, ImportError> {
    step!(db, membership, |req| db::imports::analyse(&req.tx, batch).await)
}

/// Starts, stages and analyses a batch.
pub async fn upload(db: &TestDb, membership: Uuid, rows: &[RawRow], format: DateFormat, with_phone: bool) -> Uuid {
    let id = start(db, membership, rows.len() as i32, format).await.expect("start");
    stage_all(db, membership, id, rows, format, with_phone).await;
    analyse(db, membership, id).await.expect("analyse");
    id
}

pub async fn decide(db: &TestDb, membership: Uuid, batch: Uuid, decisions: &[(i32, &str)]) -> Result<u64, ImportError> {
    step!(db, membership, |req| db::imports::decide(&req.tx, batch, decisions).await)
}

pub async fn confirm(db: &TestDb, membership: Uuid, batch: Uuid, skip_errors: bool) -> Result<Batch, ImportError> {
    step!(db, membership, |req| db::imports::confirm(&req.tx, &req.actor, req.request_id, batch, skip_errors).await)
}

pub async fn apply(db: &TestDb, membership: Uuid, batch: Uuid) -> Result<Batch, ImportError> {
    step!(db, membership, |req| db::imports::apply(&req.tx, batch).await)
}

/// Applies until the batch is completed (the client's loop).
pub async fn apply_all(db: &TestDb, membership: Uuid, batch: Uuid) -> Batch {
    for _ in 0..100 {
        let b = apply(db, membership, batch).await.expect("apply");
        if b.status == "completed" {
            return b;
        }
    }
    panic!("the batch never completed");
}

pub async fn cancel(db: &TestDb, membership: Uuid, batch: Uuid) -> Result<Batch, ImportError> {
    step!(db, membership, |req| db::imports::cancel(&req.tx, &req.actor, req.request_id, batch).await)
}

pub async fn get(db: &TestDb, membership: Uuid, batch: Uuid) -> Batch {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    db::imports::get(&req.tx, batch).await.expect("get").expect("the batch")
}

/// The rows of a batch as `(row_no, status, issue codes, decision, outcome)`.
pub async fn rows(db: &TestDb, membership: Uuid, batch: Uuid) -> Vec<db::imports::RowView> {
    let mut conn = db.app().await;
    let req: Request<'_> = db.act_as(&mut conn, membership).await;
    db::imports::rows(&req.tx, batch, db::imports::RowFilter::All, 0, 5000).await.expect("rows").0
}

/// The issue codes of a row.
pub fn codes(row: &db::imports::RowView) -> Vec<String> {
    let mut v: Vec<String> = row.issues.as_array().into_iter().flatten().filter_map(|i| i["code"].as_str().map(str::to_string)).collect();
    v.sort();
    v
}

/// The row with that number.
pub fn by_no(rows: &[db::imports::RowView], no: i32) -> &db::imports::RowView {
    rows.iter().find(|r| r.row_no == no).unwrap_or_else(|| panic!("no row {no}"))
}

/// A date.
pub fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("a date")
}

/// Writes a small batch with one staged row into `school` as the owner, so that the isolation suites
/// have staged rows of both schools.
pub async fn seed_batch(owner: &Client, school: Uuid, created_by: Uuid) -> (Uuid, Uuid) {
    let (batch, row) = (new_id(), new_id());
    owner
        .execute(
            "INSERT INTO import_batches (id, school_id, file_name, source_format, date_format, rows_expected, created_by) \
             VALUES ($1, $2, 'roster.csv', 'csv', 'auto', 1, $3)",
            &[&batch, &school, &created_by],
        )
        .await
        .expect("seed batch");
    owner
        .execute(
            "INSERT INTO import_rows (id, school_id, batch_id, row_no, chunk_index, input, student_name_key, guardian_name_keys, \
                                      student_dob, guardian_phones) \
             VALUES ($1, $2, $3, 2, 0, '{\"student\":{\"name_ar\":\"سري\"},\"guardians\":[]}'::jsonb, 'سري', ARRAY['ولي'], DATE '2014-01-01', \
                     ARRAY['+213555000000'])",
            &[&row, &school, &batch],
        )
        .await
        .expect("seed row");
    (batch, row)
}
