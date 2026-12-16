//! Imports in a demo (feature 010 T045; FR-013, quickstart V16): only the sample rosters.
//!
//! A demo holds no real person, so the import accepts nothing a visitor brings. The start page offers
//! the sample rosters of `tools/seed/fixtures/` as one-click choices ([`import_sample`]), and refuses
//! every other file in two places:
//!
//! - **in the island** (`static/js/import.js`): the file picker reads the page's
//!   `data-only-files` list and refuses any other file name with the page's message;
//! - **on the server** ([`allows_batch`], [`allows_chunk`], called by `imports::start` and
//!   `imports::stage`, which the island and the API share): a batch must carry a sample's file name,
//!   and every staged row must be exactly that sample's row of the same number. Renaming a file
//!   therefore gains nothing.
//!
//! The four sample files hold the same fifteen rows in different encodings (the 002 parity test keeps
//! them equal to `roster-sample.canonical.json`), so the canonical rows serve all of them.

use std::sync::OnceLock;

use axum::Extension;
use axum::body::Bytes;
use axum::extract::State;
use axum::response::Response;
use i18n::Translator;
use serde_json::{Value, json};

use crate::Config;
use crate::api::students::imports::refusal;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::imports::{self, BatchIn, ChunkIn, Failure, RowIn};
use crate::page::translator_for_actor;
use crate::web::see_other;
use crate::web::students::common::base_path;

/// The canonical rows of the sample rosters, as the island would upload them.
const CANONICAL: &str =
    include_str!("../../../../tools/seed/fixtures/roster-sample.canonical.json");

/// A sample roster: the file name the island reads, its format, and its Fluent label.
pub struct Sample {
    pub file_name: &'static str,
    pub format: &'static str,
    pub label: &'static str,
}

/// The sample rosters, in the order offered. The first two are one-click choices; the others are the
/// same rows in the encodings the import must read (a semicolon CSV, Windows-1256).
pub const SAMPLES: [Sample; 4] = [
    Sample {
        file_name: "roster-sample.csv",
        format: "csv",
        label: "demo-import-sample-csv",
    },
    Sample {
        file_name: "roster-sample.xlsx",
        format: "xlsx",
        label: "demo-import-sample-xlsx",
    },
    Sample {
        file_name: "roster-sample-semicolon.csv",
        format: "csv",
        label: "demo-import-sample-semicolon",
    },
    Sample {
        file_name: "roster-sample-windows-1256.csv",
        format: "csv",
        label: "demo-import-sample-windows",
    },
];

/// How many samples the page offers as buttons.
const ONE_CLICK: usize = 2;

fn canonical_rows() -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(|| {
        serde_json::from_str::<Value>(CANONICAL)
            .ok()
            .and_then(|v| v.get("rows").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    })
}

fn sample_named(name: &str) -> Option<&'static Sample> {
    SAMPLES.iter().find(|s| s.file_name == name)
}

/// What the import start page offers in a demo: the heading and sentence, the one-click choices as
/// `(file name, label)`, the file names the island accepts and its refusal.
pub struct Offer {
    pub title: String,
    pub intro: String,
    pub choices: Vec<(String, String)>,
    pub only_files: String,
    pub err_only_files: String,
}

pub fn offer(tr: Translator) -> Offer {
    Offer {
        title: tr.t("demo-import-title"),
        intro: tr.t("demo-import-intro"),
        choices: SAMPLES
            .iter()
            .take(ONE_CLICK)
            .map(|s| (s.file_name.to_string(), tr.t(s.label)))
            .collect(),
        only_files: SAMPLES
            .iter()
            .map(|s| s.file_name)
            .collect::<Vec<_>>()
            .join("|"),
        err_only_files: tr.t("demo-import-only-samples"),
    }
}

/// Whether a batch may be started for this file name (the server's first check).
pub fn allows_batch(file_name: &str) -> bool {
    sample_named(file_name.trim()).is_some()
}

/// The values of a row that make it the same row: every field, trimmed, so an absent field and an
/// empty one are equal.
fn key(row: &RowIn) -> String {
    fn t(v: &Option<String>) -> &str {
        v.as_deref().map_or("", str::trim)
    }
    let mut parts = Vec::new();
    if let Some(s) = &row.student {
        parts.extend(
            [
                &s.name_ar,
                &s.name_latin,
                &s.date_of_birth,
                &s.sex,
                &s.school_number,
                &s.enrolled_on,
                &s.adult_learner,
            ]
            .map(t),
        );
    }
    parts.push("|");
    for g in row.guardians.iter().flatten() {
        parts.extend(
            [
                &g.name_ar,
                &g.name_latin,
                &g.relationship,
                &g.phone,
                &g.email,
                &g.priority,
                &g.receives_attendance,
                &g.can_see_charges,
                &g.is_payer,
            ]
            .map(t),
        );
        parts.push("|");
    }
    parts.join("\u{1f}")
}

/// Whether every row of a chunk is the sample's row of the same number (the server's second check).
pub fn allows_chunk(rows: &[RowIn]) -> bool {
    let samples = canonical_rows();
    rows.iter().all(|row| {
        let Some(no) = row.row_no else { return false };
        let Some(expected) = samples
            .iter()
            .find(|r| r.get("row_no").and_then(Value::as_i64) == Some(no))
        else {
            return false;
        };
        serde_json::from_value::<RowIn>(expected.clone()).is_ok_and(|e| key(&e) == key(row))
    })
}

/// The sample's rows in chunks of the import's size, as the island would send them.
fn chunks() -> Vec<ChunkIn> {
    canonical_rows()
        .chunks(domain::import::CHUNK_ROWS)
        .filter_map(|c| serde_json::from_value::<ChunkIn>(json!({ "rows": c })).ok())
        .collect()
}

/// `POST /s/{slug}/{role}/students/import/sample`: the one-click import of a sample roster. Does what
/// the island does (start a batch, stage the rows, analyse) in one request, then opens the batch's
/// preview. Without JavaScript it is the whole import.
pub async fn import_sample(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let name = Form::parse(&body).text("sample");
    let Some(sample) = sample_named(&name) else {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let import_page = format!("{}/import", base_path(&req.actor));
    let rows = canonical_rows().len();
    let start = BatchIn {
        file_name: Some(sample.file_name.to_string()),
        source_format: Some(sample.format.to_string()),
        date_format: Some("auto".to_string()),
        rows_expected: i64::try_from(rows).ok(),
    };
    let outcome = async {
        let batch = imports::start(&req, &start, (config.now_ms)()).await?;
        for (i, chunk) in chunks().iter().enumerate() {
            imports::stage(&req, batch.batch_id, i as i64, chunk).await?;
        }
        imports::analyse(&req, batch.batch_id).await
    }
    .await;
    match outcome {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{import_page}/{}", batch.batch_id)))
        }
        // A batch is already open: the start page offers to resume it.
        Err(Failure::Coded(_)) => Ok(see_other(&import_page)),
        Err(f) => refusal(&auth, tr, f),
    }
}
