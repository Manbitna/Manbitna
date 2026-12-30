//! Spreadsheet import, the part web and API share (feature 002, user story 3: T080, T082; FR-013,
//! FR-014, FR-015; research R10).
//!
//! The file is read in the browser or on the phone; both send canonical rows (text values already
//! mapped to fields) in chunks of at most 50. This module validates and normalises each row with
//! `domain::import::check_row`, stages it with `db::imports` and runs the batch through its stages:
//! analyse (set-based SQL), decide, confirm and apply. The Worker never parses a file and never loops
//! over rows in a request beyond the 50 of a chunk.
//!
//! Director and administrator only (`Action::ImportStudents`). A number in a row is read only for a
//! caller holding `contact_visibility` (`Action::ChangeContactNumber`); without it the phone column is
//! ignored and nothing of it is stored.

use std::collections::{BTreeSet, HashMap};

use db::context::Request;
use db::imports::{Batch, ImportError, NewBatch, RowFilter, RowView};
use domain::Action;
use domain::import::{self, Context, DateFormat, IssueCode, MAX_GUARDIANS, RawGuardian, RawRow, RawStudent};
use i18n::{Args, Translator};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::page::{display_name, may};
use crate::students::{Code, Errors};

// ---------------------------------------------------------------------------------------------
// Request bodies (openapi `ImportBatchCreate`, `ImportChunk`, `ImportDecisions`, `ImportConfirm`)

#[derive(Debug, Default, Deserialize)]
pub struct BatchIn {
    pub file_name: Option<String>,
    pub source_format: Option<String>,
    pub date_format: Option<String>,
    pub rows_expected: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct StudentIn {
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub date_of_birth: Option<String>,
    pub sex: Option<String>,
    pub school_number: Option<String>,
    pub enrolled_on: Option<String>,
    pub adult_learner: Option<String>,
    /// The label of the pupil's group (FR-024).
    pub group: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct GuardianIn {
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub relationship: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub priority: Option<String>,
    pub receives_attendance: Option<String>,
    pub can_see_charges: Option<String>,
    pub is_payer: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RowIn {
    pub row_no: Option<i64>,
    pub student: Option<StudentIn>,
    pub guardians: Option<Vec<GuardianIn>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ChunkIn {
    pub rows: Option<Vec<RowIn>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct DecisionIn {
    pub row_no: Option<i64>,
    pub decision: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct DecisionsIn {
    pub decisions: Option<Vec<DecisionIn>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ConfirmIn {
    pub skip_errors: Option<bool>,
}

fn text(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

fn raw_row(row_no: i32, r: &RowIn) -> RawRow {
    let s = r.student.as_ref();
    let field = |f: fn(&StudentIn) -> &Option<String>| s.map(|s| text(f(s))).unwrap_or_default();
    RawRow {
        row_no,
        student: RawStudent {
            name_ar: field(|s| &s.name_ar),
            name_latin: field(|s| &s.name_latin),
            date_of_birth: field(|s| &s.date_of_birth),
            sex: field(|s| &s.sex),
            school_number: field(|s| &s.school_number),
            enrolled_on: field(|s| &s.enrolled_on),
            adult_learner: field(|s| &s.adult_learner),
        },
        guardians: r
            .guardians
            .iter()
            .flatten()
            .map(|g| RawGuardian {
                name_ar: text(&g.name_ar),
                name_latin: text(&g.name_latin),
                relationship: text(&g.relationship),
                phone: text(&g.phone),
                email: text(&g.email),
                receives_attendance: text(&g.receives_attendance),
                can_see_charges: text(&g.can_see_charges),
                is_payer: text(&g.is_payer),
            })
            .collect(),
    }
}

// ---------------------------------------------------------------------------------------------
// Failures

/// Why an operation answered something other than its result.
#[derive(Debug)]
pub enum Failure {
    Forbidden,
    NotFound,
    /// A field message per path (`file_name`, `rows.3.student`, ...).
    Invalid(Errors),
    /// A stable code of the contract (`import_open_exists`, `import_unresolved`, ...).
    Coded(Code),
    Db(db::Error),
}

impl From<db::Error> for Failure {
    fn from(e: db::Error) -> Self {
        Failure::Db(e)
    }
}

impl From<db::tokio_postgres::Error> for Failure {
    fn from(e: db::tokio_postgres::Error) -> Self {
        Failure::Db(db::Error::Postgres(e))
    }
}

impl From<ImportError> for Failure {
    fn from(e: ImportError) -> Self {
        match e {
            ImportError::OpenExists => Failure::Coded(Code::ImportOpenExists),
            ImportError::TooLarge => Failure::Coded(Code::ImportTooLarge),
            ImportError::NotFound => Failure::NotFound,
            ImportError::InvalidState => Failure::Coded(Code::ImportInvalidState),
            ImportError::Unresolved { .. } => Failure::Coded(Code::ImportUnresolved),
            ImportError::ContactNotAllowed => Failure::Forbidden,
            ImportError::Db(e) => Failure::Db(e),
        }
    }
}

/// 403 unless the caller may import.
pub fn guard(req: &Request<'_>) -> Result<(), Failure> {
    if may(&req.actor, Action::ImportStudents) { Ok(()) } else { Err(Failure::Forbidden) }
}

fn invalid(path: &str, key: &'static str) -> Failure {
    Failure::Invalid(vec![(path.to_string(), key)])
}

// ---------------------------------------------------------------------------------------------
// Operations

/// Starts a batch (`POST /student-imports`).
pub async fn start(req: &Request<'_>, input: &BatchIn, now_ms: u64) -> Result<Batch, Failure> {
    guard(req)?;
    let name = input.file_name.as_deref().map(str::trim).unwrap_or_default();
    if name.is_empty() || name.chars().count() > 200 {
        return Err(invalid("file_name", "validation-required"));
    }
    // A demo imports only its sample rosters (feature 010 FR-013).
    #[cfg(feature = "demo")]
    if !crate::demo::samples::allows_batch(name) {
        return Err(invalid("file_name", "demo-import-only-samples"));
    }
    let source = input.source_format.as_deref().unwrap_or_default();
    if !matches!(source, "csv" | "xlsx") {
        return Err(invalid("source_format", "validation-choice-invalid"));
    }
    let format = DateFormat::parse(input.date_format.as_deref().unwrap_or_default());
    let Some(format) = format else {
        return Err(invalid("date_format", "validation-choice-invalid"));
    };
    let expected = input.rows_expected.unwrap_or(0);
    if expected < 1 {
        return Err(invalid("rows_expected", "validation-required"));
    }
    if expected > import::MAX_ROWS as i64 {
        return Err(Failure::Coded(Code::ImportTooLarge));
    }
    let id = crate::http::uuid_v7(now_ms);
    let new = NewBatch { file_name: name, source_format: source, date_format: format.as_str(), rows_expected: expected as i32 };
    Ok(db::imports::create(&req.tx, &req.actor, req.request_id, id, &new).await?)
}

/// Stages one chunk of at most 50 rows (`PUT …/chunks/{chunkIndex}`): each row is validated and
/// normalised here, the file is never parsed. Safe to repeat.
pub async fn stage(req: &Request<'_>, batch_id: Uuid, chunk_index: i64, chunk: &ChunkIn) -> Result<Batch, Failure> {
    guard(req)?;
    if !(0..=(import::MAX_ROWS / import::CHUNK_ROWS) as i64).contains(&chunk_index) {
        return Err(invalid("chunk_index", "validation-choice-invalid"));
    }
    let rows = chunk.rows.as_deref().unwrap_or_default();
    if rows.is_empty() || rows.len() > import::CHUNK_ROWS {
        return Err(invalid("rows", "validation-required"));
    }
    let chunk_ctx = db::imports::chunk_context(&req.tx, batch_id).await?;
    // ...and only the rows of those samples, whatever the batch is called (feature 010 FR-013).
    #[cfg(feature = "demo")]
    if !crate::demo::samples::allows_batch(&chunk_ctx.batch.file_name) || !crate::demo::samples::allows_chunk(rows) {
        return Err(invalid("rows", "demo-import-only-samples"));
    }
    let format = DateFormat::parse(&chunk_ctx.batch.date_format).unwrap_or(DateFormat::Auto);
    let today = chunk_ctx.today;
    let ctx = Context {
        today,
        date_format: format,
        phone_region: req.actor.school.phone_region.as_str(),
        with_phone: may(&req.actor, Action::ChangeContactNumber),
    };
    // Only a file with the column costs the read of the groups.
    let label = |row: &RowIn| row.student.as_ref().map(|s| text(&s.group)).unwrap_or_default();
    let groups: Vec<(Uuid, String)> = if rows.iter().any(|r| !label(r).trim().is_empty()) {
        crate::groups::open_groups(req).await?.into_iter().map(|g| (g.id, g.label)).collect()
    } else {
        Vec::new()
    };
    let mut seen = BTreeSet::new();
    let mut staged = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let no = row.row_no.unwrap_or(0);
        if no < 1 || no > i64::from(i32::MAX) || !seen.insert(no) {
            return Err(invalid(&format!("rows.{i}.row_no"), "validation-choice-invalid"));
        }
        if row.guardians.as_ref().is_some_and(|g| g.len() > MAX_GUARDIANS) {
            return Err(invalid(&format!("rows.{i}.guardians"), "validation-choice-invalid"));
        }
        let mut checked = import::check_row(&raw_row(no as i32, row), &ctx);
        let group = import::match_group(&label(row), &groups);
        if let Err(code) = group {
            checked.issues.push(import::Issue { code, field: Some("group".into()) });
        }
        staged.push(db::imports::StagedRow { group_id: group.unwrap_or(None), ..db::imports::stage_row(&checked) });
    }
    Ok(db::imports::put_chunk(&req.tx, &chunk_ctx, chunk_index as i32, &staged).await?)
}

/// `POST …/analyse`.
pub async fn analyse(req: &Request<'_>, batch_id: Uuid) -> Result<Batch, Failure> {
    guard(req)?;
    Ok(db::imports::analyse(&req.tx, batch_id).await?)
}

/// `POST …/decisions`: `create` or `skip` for flagged rows.
pub async fn decide(req: &Request<'_>, batch_id: Uuid, input: &DecisionsIn) -> Result<Batch, Failure> {
    guard(req)?;
    let list = input.decisions.as_deref().unwrap_or_default();
    if list.is_empty() || list.len() > 500 {
        return Err(invalid("decisions", "validation-required"));
    }
    let mut decisions: Vec<(i32, &str)> = Vec::with_capacity(list.len());
    for (i, d) in list.iter().enumerate() {
        let no = d.row_no.unwrap_or(0);
        let value = d.decision.as_deref().unwrap_or_default();
        if no < 1 || no > i64::from(i32::MAX) {
            return Err(invalid(&format!("decisions.{i}.row_no"), "validation-choice-invalid"));
        }
        if !matches!(value, "create" | "skip") {
            return Err(invalid(&format!("decisions.{i}.decision"), "validation-choice-invalid"));
        }
        decisions.push((no as i32, value));
    }
    let changed = db::imports::decide(&req.tx, batch_id, &decisions).await?;
    if changed != decisions.len() as u64 {
        // A row that is not flagged, does not exist, or has an error and cannot be created.
        return Err(invalid("decisions", "validation-choice-invalid"));
    }
    db::imports::get(&req.tx, batch_id).await?.ok_or(Failure::NotFound)
}

/// `POST …/confirm`.
pub async fn confirm(req: &Request<'_>, batch_id: Uuid, skip_errors: bool) -> Result<Batch, Failure> {
    guard(req)?;
    Ok(db::imports::confirm(&req.tx, &req.actor, req.request_id, batch_id, skip_errors).await?)
}

/// `POST …/apply`: the next chunk. Resumable from any session of an administrator. The pupils it
/// creates join the group their row names, in the same transaction; a group that is full or archived
/// by now leaves the pupil without one and says so on the row, so a batch never stops on a group.
pub async fn apply(req: &Request<'_>, batch_id: Uuid, now_ms: u64) -> Result<Batch, Failure> {
    guard(req)?;
    let batch = db::imports::apply(&req.tx, batch_id).await?;
    let wanted = db::imports::just_created_with_group(&req.tx, batch_id).await?;
    if !wanted.is_empty() {
        let rows: Vec<(Uuid, Uuid, Uuid)> = wanted.iter().map(|(student, group)| (crate::http::uuid_v7(now_ms), *group, *student)).collect();
        let placed = db::groups::place(req, &rows, req.actor.school.today).await.map_err(|r| match r {
            db::groups::Refusal::Db(e) => Failure::Db(e),
            other => Failure::Db(db::Error::Data(format!("the group of an imported pupil: {other:?}"))),
        })?;
        db::imports::note_group(&req.tx, batch_id, &placed.full, IssueCode::GroupFull).await?;
        db::imports::note_group(&req.tx, batch_id, &placed.archived, IssueCode::GroupArchived).await?;
    }
    Ok(batch)
}

/// The rows of an analysed batch that confirming would not create, as a CSV with their reasons
/// (FR-031): the names are erased when the batch ends. `None` once it is no longer in preview.
pub async fn left_out_csv(req: &Request<'_>, tr: Translator, batch_id: Uuid) -> Result<Option<String>, Failure> {
    guard(req)?;
    let batch = db::imports::get(&req.tx, batch_id).await?.ok_or(Failure::NotFound)?;
    if batch.status != "analysed" {
        return Ok(None);
    }
    let (rows, _) = db::imports::rows(&req.tx, batch_id, RowFilter::All, 0, import::MAX_ROWS as i64).await?;
    let out: Vec<RowView> = rows
        .into_iter()
        .filter(|r| match r.status.as_str() {
            "ready" => r.decision.as_deref() == Some("skip"),
            "needs_review" => r.decision.as_deref() != Some("create"),
            _ => true,
        })
        .collect();
    let count = out.len();
    let mut csv = format!("\u{feff}{},{},{}\r\n", cell(&tr.t("import-col-row")), cell(&tr.t("import-col-student")), cell(&tr.t("import-left-out-why")));
    for r in items(req, tr, out).await? {
        let mut why: Vec<String> = r.issues.iter().map(|i| i.message.clone()).collect();
        if r.can_create {
            why.push(tr.t(if r.decision.is_some() { "import-left-out-skipped" } else { "import-left-out-undecided" }));
        }
        csv.push_str(&format!("{},{},{}\r\n", r.row_no, cell(&r.student_name.unwrap_or_default()), cell(&why.join(" "))));
    }
    let event = db::audit::AuditEvent::new(db::audit::actions::IMPORT_LEFT_OUT_EXPORTED, "import_batch", batch_id).change("rows", Value::Null, json!(count));
    db::audit::audit(&req.tx, req, req.request_id, &event).await?;
    Ok(Some(csv))
}

/// A quoted CSV cell; a value a spreadsheet would run as a formula is kept as text.
fn cell(text: &str) -> String {
    let guard = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

/// The CSV as a download.
pub fn csv_response(csv: String) -> axum::response::Response {
    use axum::http::{HeaderValue, header};
    let mut response = axum::response::Response::new(axum::body::Body::from(csv));
    let h = response.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"import-left-out.csv\""));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The `ev=job` entry of one import chunk (feature 032 FR-005): the school, how long, how it ended.
/// A failure carries its class only; the batch, the file and the rows never reach the log.
pub fn chunk_entry(school: Uuid, ms: u64, failure: Option<&Failure>) -> crate::obs::Entry {
    use crate::obs::{Entry, ErrorClass, JobOutcome, Level};
    let entry = Entry::job("import_chunk").school(school).attempt(1).ms(ms);
    match failure {
        None => entry.job_outcome(JobOutcome::Done),
        Some(f) => entry.level(Level::Error).job_outcome(JobOutcome::Failed).class(
            if matches!(f, Failure::Db(_)) { ErrorClass::Database } else { ErrorClass::Internal },
        ),
    }
}

/// [`apply`] plus its job line, timed with the logger's clock (no `Instant` on the Worker).
pub async fn apply_logged(
    req: &Request<'_>,
    batch_id: Uuid,
    log: &crate::obs::Logger,
) -> Result<Batch, Failure> {
    let started = log.now_ms();
    let result = apply(req, batch_id, started).await;
    let ms = log.now_ms().saturating_sub(started);
    log.emit(&chunk_entry(req.actor.school_id, ms, result.as_ref().err()));
    result
}

/// `POST …/cancel`: before confirmation; nothing was created.
pub async fn cancel(req: &Request<'_>, batch_id: Uuid) -> Result<Batch, Failure> {
    guard(req)?;
    Ok(db::imports::cancel(&req.tx, &req.actor, req.request_id, batch_id).await?)
}

/// `GET …/student-imports/{batchId}`.
pub async fn get(req: &Request<'_>, batch_id: Uuid) -> Result<Batch, Failure> {
    guard(req)?;
    db::imports::get(&req.tx, batch_id).await?.ok_or(Failure::NotFound)
}

/// `GET …/student-imports`: the history.
pub async fn history(req: &Request<'_>) -> Result<Vec<Batch>, Failure> {
    guard(req)?;
    Ok(db::imports::history(&req.tx, 50).await?)
}

// ---------------------------------------------------------------------------------------------
// Answers

/// openapi `ImportBatch`.
pub fn batch_json(b: &Batch) -> Value {
    let name = display_name(b.created_by_name_ar.as_deref(), b.created_by_name_latin.as_deref());
    json!({
        "batch_id": b.batch_id,
        "file_name": b.file_name,
        "source_format": b.source_format,
        "date_format": b.date_format,
        "status": b.status,
        "rows_expected": b.rows_expected,
        "rows_received": b.rows_received,
        "rows_ready": b.rows_ready,
        "rows_needs_review": b.rows_needs_review,
        "rows_error": b.rows_error,
        "rows_applied": b.rows_applied,
        "students_created": b.students_created,
        "guardians_created": b.guardians_created,
        "guardians_linked": b.guardians_linked,
        "links_created": b.links_created,
        "rows_skipped": b.rows_skipped,
        "rows_failed": b.rows_failed,
        "created_by_name": if name.is_empty() { Value::Null } else { json!(name) },
        "created_at": b.created_at.to_rfc3339(),
        "confirmed_at": b.confirmed_at.map(|t| t.to_rfc3339()),
        "completed_at": b.completed_at.map(|t| t.to_rfc3339()),
        "payload_purged": b.payload_purged,
    })
}

/// The preview filter of a query string.
pub fn filter_of(text: Option<&str>) -> Option<RowFilter> {
    RowFilter::parse(text.unwrap_or("all"))
}

/// An issue in words, for the person.
#[derive(Clone, Debug, PartialEq)]
pub struct IssueView {
    pub code: String,
    pub severity: String,
    pub field: Option<String>,
    pub message: String,
    pub related: Value,
}

/// A row of the preview with every sentence localised.
#[derive(Clone, Debug, PartialEq)]
pub struct RowItem {
    pub row_no: i32,
    pub status: String,
    pub status_word: String,
    pub student_name: Option<String>,
    pub issues: Vec<IssueView>,
    pub proposal_lines: Vec<String>,
    pub decision: Option<String>,
    pub outcome: String,
    pub outcome_word: String,
    pub student_id: Option<Uuid>,
    /// Whether `create` may be chosen (no error issue): `skip` always may.
    pub can_create: bool,
    /// Whether a decision may be asked for at all (flagged rows, and ready rows may be skipped).
    pub decidable: bool,
    pub raw_proposal: Value,
}

fn uuid_of(v: &Value, key: &str) -> Option<Uuid> {
    v.get(key).and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok())
}

/// Turns stored rows into rows with sentences: the names of what a row refers to (an existing
/// student or guardian of this school) are read in one query.
pub async fn items(req: &Request<'_>, tr: Translator, rows: Vec<RowView>) -> db::Result<Vec<RowItem>> {
    let mut guardians: Vec<Uuid> = Vec::new();
    let mut students: Vec<Uuid> = Vec::new();
    for r in &rows {
        for i in r.issues.as_array().into_iter().flatten() {
            if let Some(rel) = i.get("related") {
                students.extend(uuid_of(rel, "student_id"));
                guardians.extend(uuid_of(rel, "guardian_id"));
            }
        }
        students.extend(uuid_of(&r.proposal, "student_id"));
        for g in r.proposal.get("guardians").and_then(Value::as_array).into_iter().flatten() {
            if g.get("action").and_then(Value::as_str) == Some("link_existing") {
                guardians.extend(uuid_of(g, "guardian_id"));
            }
        }
    }
    let named: HashMap<Uuid, String> = db::imports::names(&req.tx, &guardians, &students)
        .await?
        .into_iter()
        .map(|n| (n.id, display_name(n.name_ar.as_deref(), n.name_latin.as_deref())))
        .collect();
    let name_of = |id: Option<Uuid>| id.and_then(|i| named.get(&i).cloned()).unwrap_or_default();

    Ok(rows
        .into_iter()
        .map(|r| {
            let issues: Vec<IssueView> = r
                .issues
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| {
                    let code = IssueCode::parse(i.get("code")?.as_str()?)?;
                    let related = i.get("related").cloned().unwrap_or(Value::Null);
                    let who = name_of(uuid_of(&related, "student_id").or_else(|| uuid_of(&related, "guardian_id")));
                    let row = related.get("row_no").and_then(Value::as_i64).unwrap_or(0);
                    let args = Args::new().str("name", who).num("row", row);
                    Some(IssueView {
                        code: code.as_str().to_string(),
                        severity: code.severity().as_str().to_string(),
                        field: i.get("field").and_then(Value::as_str).map(str::to_string),
                        message: tr.t_args(&code.message_key(), &args),
                        related,
                    })
                })
                .collect();
            let mut lines = Vec::new();
            if let Some(g) = r.proposal.get("guardians").and_then(Value::as_array) {
                for g in g {
                    let slot = g.get("slot").and_then(Value::as_i64).unwrap_or(0);
                    let row = g.get("row_no").and_then(Value::as_i64).unwrap_or(0);
                    let (key, who) = match g.get("action").and_then(Value::as_str) {
                        Some("link_existing") => ("import-proposal-guardian-link-existing", name_of(uuid_of(g, "guardian_id"))),
                        Some("link_in_file") => ("import-proposal-guardian-link-in-file", String::new()),
                        Some("create_shared_phone") => ("import-proposal-guardian-create-shared", String::new()),
                        _ => ("import-proposal-guardian-create", String::new()),
                    };
                    lines.push(tr.t_args(key, &Args::new().num("slot", slot).num("row", row).str("name", who)));
                }
            }
            if r.proposal.get("student").and_then(Value::as_str) == Some("existing") {
                let who = name_of(uuid_of(&r.proposal, "student_id"));
                lines.insert(0, tr.t_args("import-proposal-student-existing", &Args::new().str("name", who)));
            }
            let can_create = !issues.iter().any(|i| i.severity == "error");
            let name = display_name(r.name_ar.as_deref(), r.name_latin.as_deref());
            RowItem {
                row_no: r.row_no,
                status_word: tr.t(&format!("import-row-status-{}", r.status.replace('_', "-"))),
                status: r.status.clone(),
                student_name: Some(name).filter(|n| !n.is_empty()),
                issues,
                proposal_lines: lines,
                decision: r.decision.clone(),
                outcome_word: tr.t(&format!("import-outcome-{}", r.outcome)),
                outcome: r.outcome.clone(),
                student_id: r.student_id,
                can_create,
                decidable: matches!(r.status.as_str(), "needs_review" | "ready") && r.outcome == "pending",
                raw_proposal: r.proposal,
            }
        })
        .collect())
}

/// openapi `ImportRow`.
pub fn row_json(r: &RowItem) -> Value {
    json!({
        "row_no": r.row_no,
        "status": r.status,
        "student_name": r.student_name,
        "issues": r.issues.iter().map(|i| {
            let mut o = json!({ "code": i.code, "severity": i.severity, "message": i.message });
            if let Some(f) = &i.field {
                o["field"] = json!(f);
            }
            if i.related.is_object() {
                o["related"] = i.related.clone();
            }
            o
        }).collect::<Vec<_>>(),
        "proposal": r.raw_proposal,
        "decision": r.decision,
        "outcome": r.outcome,
        "student_id": r.student_id,
    })
}

/// One page of rows with sentences, and the cursor of the next page.
pub async fn row_page(
    req: &Request<'_>,
    tr: Translator,
    batch_id: Uuid,
    filter: RowFilter,
    after: i32,
    limit: i64,
) -> Result<(Vec<RowItem>, Option<i32>), Failure> {
    guard(req)?;
    db::imports::get(&req.tx, batch_id).await?.ok_or(Failure::NotFound)?;
    let (rows, next) = db::imports::rows(&req.tx, batch_id, filter, after, limit).await?;
    Ok((items(req, tr, rows).await?, next))
}
