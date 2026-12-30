//! Spreadsheet import batches (feature 002 T079; research R10): staging, analysis, decisions,
//! confirmation, the chunked apply, cancellation and history.
//!
//! The file is read on the client; the Worker stages canonical rows it has already validated
//! (`domain::import::check_row`), and the heavy work is set-based SQL: `app.analyse_import` and
//! `app.apply_import_chunk` (migration 0025). One batch is open per school at a time. When a batch
//! ends (completion or cancellation) its payload and every key derived from it are erased in the same
//! transaction; the row skeleton (number, status, issue codes, outcome, created ids) stays for review.
//!
//! Nothing here reads a phone number back: the numbers of the staging table are only ever matched in
//! SQL, and the preview shows issues, never a number.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, actions, audit};
use crate::context::Actor;
use crate::{Error, Result};

/// The rows of one chunk at most.
pub const CHUNK_ROWS: usize = domain::import::CHUNK_ROWS;
/// The rows of one apply step.
pub const APPLY_ROWS: i32 = 50;

/// Why an import operation did nothing.
#[derive(Debug)]
pub enum ImportError {
    /// Another batch of the school is open (`import_open_exists`).
    OpenExists,
    /// More than 2,000 rows (`import_too_large`).
    TooLarge,
    /// No such batch in this school.
    NotFound,
    /// The batch is not at the stage this operation needs (`import_invalid_state`).
    InvalidState,
    /// Rows still need a decision, or errors are present without `skip_errors` (`import_unresolved`).
    Unresolved { undecided: i64, errors: i64 },
    /// The batch holds numbers and the caller may not enter them (no `contact_visibility`).
    ContactNotAllowed,
    Db(Error),
}

impl From<Error> for ImportError {
    fn from(e: Error) -> Self {
        ImportError::Db(e)
    }
}

impl From<tokio_postgres::Error> for ImportError {
    fn from(e: tokio_postgres::Error) -> Self {
        match e.code().map(|c| c.code()) {
            Some("55000") => ImportError::InvalidState,
            Some("P0002") => ImportError::NotFound,
            Some("42501") => ImportError::ContactNotAllowed,
            _ => ImportError::Db(Error::Postgres(e)),
        }
    }
}

/// A batch to start.
#[derive(Clone, Copy, Debug)]
pub struct NewBatch<'a> {
    pub file_name: &'a str,
    /// `csv` or `xlsx`.
    pub source_format: &'a str,
    /// `auto`, `dmy`, `mdy` or `ymd`.
    pub date_format: &'a str,
    pub rows_expected: i32,
}

/// A batch with its counts (openapi `ImportBatch`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub batch_id: Uuid,
    pub file_name: String,
    pub source_format: String,
    pub date_format: String,
    pub status: String,
    pub skip_errors: bool,
    pub rows_expected: i32,
    pub rows_received: i64,
    /// Rows settled so far (created, skipped or failed).
    pub rows_applied: i64,
    pub rows_ready: i32,
    pub rows_needs_review: i32,
    pub rows_error: i32,
    /// `needs_review` rows with no decision yet.
    pub rows_undecided: i64,
    /// What confirming would create, and skip.
    pub will_create: i64,
    pub will_skip: i64,
    pub students_created: i32,
    pub guardians_created: i32,
    pub guardians_linked: i32,
    pub links_created: i32,
    pub rows_skipped: i32,
    pub rows_failed: i32,
    pub created_by_name_ar: Option<String>,
    pub created_by_name_latin: Option<String>,
    pub created_at: DateTime<Utc>,
    pub confirmed_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub payload_purged: bool,
}

const BATCH_COLUMNS: &str = "b.id, b.file_name, b.source_format::text, b.date_format::text, b.status::text, b.skip_errors, b.rows_expected, \
     coalesce(c.received, 0), coalesce(c.applied, 0), b.rows_ready, b.rows_needs_review, b.rows_error, coalesce(c.undecided, 0), \
     coalesce(c.will_create, 0), coalesce(c.received, 0) - coalesce(c.will_create, 0), \
     b.students_created, b.guardians_created, b.guardians_linked, b.links_created, b.rows_skipped, b.rows_failed, \
     p.name_ar, p.name_latin, b.created_at, b.confirmed_at, b.completed_at, b.payload_purged_at IS NOT NULL";

const BATCH_FROM: &str = "FROM public.import_batches b \
     LEFT JOIN LATERAL ( \
        SELECT count(*) AS received, \
               count(*) FILTER (WHERE r.outcome <> 'pending') AS applied, \
               count(*) FILTER (WHERE r.status = 'needs_review' AND r.decision IS NULL) AS undecided, \
               count(*) FILTER (WHERE (r.status = 'ready' AND r.decision IS DISTINCT FROM 'skip') \
                                   OR (r.status = 'needs_review' AND r.decision = 'create')) AS will_create \
          FROM public.import_rows r WHERE r.school_id = b.school_id AND r.batch_id = b.id) c ON true \
     LEFT JOIN public.memberships m ON m.school_id = b.school_id AND m.id = b.created_by \
     LEFT JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id";

fn batch_of(r: &tokio_postgres::Row) -> Result<Batch> {
    Ok(Batch {
        batch_id: r.try_get(0)?,
        file_name: r.try_get(1)?,
        source_format: r.try_get(2)?,
        date_format: r.try_get(3)?,
        status: r.try_get(4)?,
        skip_errors: r.try_get(5)?,
        rows_expected: r.try_get(6)?,
        rows_received: r.try_get(7)?,
        rows_applied: r.try_get(8)?,
        rows_ready: r.try_get(9)?,
        rows_needs_review: r.try_get(10)?,
        rows_error: r.try_get(11)?,
        rows_undecided: r.try_get(12)?,
        will_create: r.try_get(13)?,
        will_skip: r.try_get(14)?,
        students_created: r.try_get(15)?,
        guardians_created: r.try_get(16)?,
        guardians_linked: r.try_get(17)?,
        links_created: r.try_get(18)?,
        rows_skipped: r.try_get(19)?,
        rows_failed: r.try_get(20)?,
        created_by_name_ar: r.try_get(21)?,
        created_by_name_latin: r.try_get(22)?,
        created_at: r.try_get(23)?,
        confirmed_at: r.try_get(24)?,
        completed_at: r.try_get(25)?,
        payload_purged: r.try_get(26)?,
    })
}

/// One batch of the caller's school.
pub async fn get(tx: &impl GenericClient, batch_id: Uuid) -> Result<Option<Batch>> {
    let sql = format!("SELECT {BATCH_COLUMNS} {BATCH_FROM} WHERE b.school_id = (SELECT app.current_school_id()) AND b.id = $1");
    let rows = tx.query_typed(&sql, &[(&batch_id, Type::UUID)]).await?;
    rows.first().map(batch_of).transpose()
}

/// The history of imports, newest first (FR-015).
pub async fn history(tx: &impl GenericClient, limit: i64) -> Result<Vec<Batch>> {
    let sql = format!(
        "SELECT {BATCH_COLUMNS} {BATCH_FROM} WHERE b.school_id = (SELECT app.current_school_id()) \
          ORDER BY b.created_at DESC, b.id DESC LIMIT $1"
    );
    let rows = tx.query_typed(&sql, &[(&limit, Type::INT8)]).await?;
    rows.iter().map(batch_of).collect()
}

/// The batch that is open (uploading, analysed or applying), if any.
pub async fn open_batch(tx: &impl GenericClient) -> Result<Option<Batch>> {
    let sql = format!(
        "SELECT {BATCH_COLUMNS} {BATCH_FROM} WHERE b.school_id = (SELECT app.current_school_id()) \
           AND b.status IN ('uploading', 'analysed', 'applying')"
    );
    let rows = tx.query_typed(&sql, &[]).await?;
    rows.first().map(batch_of).transpose()
}

/// Starts a batch (one open per school) and writes `import.started`.
pub async fn create(tx: &impl GenericClient, actor: &Actor, request_id: Uuid, batch_id: Uuid, new: &NewBatch<'_>) -> std::result::Result<Batch, ImportError> {
    if new.rows_expected < 1 || new.rows_expected as usize > domain::import::MAX_ROWS {
        return Err(ImportError::TooLarge);
    }
    let inserted = tx
        .query_typed(
            "INSERT INTO public.import_batches (id, school_id, file_name, source_format, date_format, rows_expected, created_by) \
             VALUES ($1, $2, $3, $4::text::import_source, $5::text::import_date_format, $6, $7)",
            &[
                (&batch_id, Type::UUID),
                (&actor.school_id, Type::UUID),
                (&new.file_name, Type::TEXT),
                (&new.source_format, Type::TEXT),
                (&new.date_format, Type::TEXT),
                (&new.rows_expected, Type::INT4),
                (&actor.membership_id, Type::UUID),
            ],
        )
        .await;
    if let Err(e) = inserted {
        if e.as_db_error().is_some_and(|d| d.code() == &tokio_postgres::error::SqlState::UNIQUE_VIOLATION && d.constraint() == Some("import_batches_one_open")) {
            return Err(ImportError::OpenExists);
        }
        return Err(e.into());
    }
    audit(
        tx,
        actor,
        request_id,
        &AuditEvent::new(actions::IMPORT_STARTED, "import_batch", batch_id)
            .change("source_format", Value::Null, json!(new.source_format))
            .change("date_format", Value::Null, json!(new.date_format))
            .change("rows_expected", Value::Null, json!(new.rows_expected)),
    )
    .await?;
    get(tx, batch_id).await?.ok_or(ImportError::NotFound)
}

/// One validated row to stage (`domain::import::Staged` as the database holds it).
#[derive(Clone, Debug)]
pub struct StagedRow {
    pub row_no: i32,
    /// `{student: {...}, guardians: [...]}`, normalised.
    pub input: Value,
    pub student_name_key: String,
    pub guardian_name_keys: Vec<String>,
    pub student_dob: Option<NaiveDate>,
    /// One element per guardian slot, or none at all without `contact_visibility`.
    pub guardian_phones: Vec<Option<String>>,
    /// `error` or `pending`.
    pub status: &'static str,
    /// The issues the Worker found: `[{code, severity, field}]`.
    pub issues: Value,
    /// The group the file names, matched by the Worker (FR-024).
    pub group_id: Option<Uuid>,
}

/// A checked row as the database stages it.
pub fn stage_row(s: &domain::import::Staged) -> StagedRow {
    let student = &s.student;
    let guardians: Vec<Value> = s
        .guardians
        .iter()
        .map(|g| {
            json!({
                "name_ar": g.name_ar,
                "name_latin": g.name_latin,
                "relationship": g.relationship,
                "phone": g.phone,
                "email": g.email,
                "receives_attendance": g.receives_attendance,
                "can_see_charges": g.can_see_charges,
                "is_payer": g.is_payer,
            })
        })
        .collect();
    StagedRow {
        row_no: s.row_no,
        input: json!({
            "student": {
                "name_ar": student.name_ar,
                "name_latin": student.name_latin,
                "sex": student.sex,
                "school_number": student.school_number,
                "enrolled_on": student.enrolled_on,
                "adult_learner": student.adult_learner,
            },
            "guardians": guardians,
        }),
        student_name_key: s.student_name_key.clone(),
        guardian_name_keys: s.guardian_name_keys.clone(),
        student_dob: s.student_dob,
        guardian_phones: s.guardian_phones.clone(),
        status: s.initial_status(),
        issues: Value::Array(
            s.issues
                .iter()
                .map(|i| {
                    let mut issue = json!({ "code": i.code.as_str(), "severity": i.code.severity().as_str() });
                    if let Some(field) = &i.field {
                        issue["field"] = json!(field);
                    }
                    issue
                })
                .collect(),
        ),
        group_id: None,
    }
}

async fn lock_batch(tx: &impl GenericClient, batch_id: Uuid) -> std::result::Result<(String, i32), ImportError> {
    let rows = tx
        .query_typed(
            "SELECT status::text, rows_expected FROM public.import_batches \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&batch_id, Type::UUID)],
        )
        .await?;
    let row = rows.first().ok_or(ImportError::NotFound)?;
    Ok((row.try_get(0).map_err(Error::from)?, row.try_get(1).map_err(Error::from)?))
}

/// What a chunk upload needs to know before it checks the rows: the batch (locked, so two uploads of
/// the same batch take turns) and the school's date.
#[derive(Clone, Debug)]
pub struct ChunkContext {
    pub batch: Batch,
    pub today: NaiveDate,
}

/// Locks the batch and reads it with the school's date, in one statement.
pub async fn chunk_context(tx: &impl GenericClient, batch_id: Uuid) -> std::result::Result<ChunkContext, ImportError> {
    let sql = format!(
        "SELECT {BATCH_COLUMNS}, (now() AT TIME ZONE sc.timezone)::date {BATCH_FROM} \
           JOIN public.schools sc ON sc.id = b.school_id \
          WHERE b.school_id = (SELECT app.current_school_id()) AND b.id = $1 FOR UPDATE OF b"
    );
    let rows = tx.query_typed(&sql, &[(&batch_id, Type::UUID)]).await?;
    let row = rows.first().ok_or(ImportError::NotFound)?;
    Ok(ChunkContext { batch: batch_of(row)?, today: row.try_get(27).map_err(Error::from)? })
}

/// Stages one chunk, replacing the rows with the same row numbers, in one statement. Idempotent. A
/// chunk sent to an analysed batch sends it back to `uploading`: it must be analysed again before it is
/// confirmed. Returns the batch as it is now.
pub async fn put_chunk(tx: &impl GenericClient, ctx: &ChunkContext, chunk_index: i32, rows: &[StagedRow]) -> std::result::Result<Batch, ImportError> {
    let mut batch = ctx.batch.clone();
    if !matches!(batch.status.as_str(), "uploading" | "analysed") {
        return Err(ImportError::InvalidState);
    }
    let batch_id = batch.batch_id;
    let numbers: Vec<i32> = rows.iter().map(|r| r.row_no).collect();
    let inputs: Vec<&Value> = rows.iter().map(|r| &r.input).collect();
    let keys: Vec<&str> = rows.iter().map(|r| r.student_name_key.as_str()).collect();
    let gkeys: Vec<Value> = rows.iter().map(|r| json!(r.guardian_name_keys)).collect();
    let dobs: Vec<Option<NaiveDate>> = rows.iter().map(|r| r.student_dob).collect();
    let gphones: Vec<Value> = rows.iter().map(|r| json!(r.guardian_phones)).collect();
    let statuses: Vec<&str> = rows.iter().map(|r| r.status).collect();
    let issues: Vec<&Value> = rows.iter().map(|r| &r.issues).collect();
    let groups: Vec<Option<Uuid>> = rows.iter().map(|r| r.group_id).collect();
    let sent = rows.len() as i64;
    let result = tx
        .query_typed(
            "WITH others AS ( \
                SELECT count(*) AS n FROM public.import_rows \
                 WHERE school_id = (SELECT app.current_school_id()) AND batch_id = $1 AND row_no <> ALL ($3)), \
             ins AS ( \
                INSERT INTO public.import_rows (school_id, batch_id, row_no, chunk_index, input, student_name_key, guardian_name_keys, \
                                                student_dob, guardian_phones, status, issues, group_id) \
                SELECT (SELECT app.current_school_id()), $1, u.row_no, $2, u.input, u.skey, \
                       ARRAY(SELECT jsonb_array_elements_text(u.gkeys)), u.dob, ARRAY(SELECT jsonb_array_elements_text(u.gphones)), \
                       u.status::import_row_status, u.issues, u.group_id \
                  FROM unnest($3::int4[], $4::jsonb[], $5::text[], $6::jsonb[], $7::date[], $8::jsonb[], $9::text[], $10::jsonb[], $13::uuid[]) \
                       AS u(row_no, input, skey, gkeys, dob, gphones, status, issues, group_id) \
                 WHERE (SELECT n FROM others) + $11 <= $12 \
                ON CONFLICT (school_id, batch_id, row_no) DO UPDATE \
                   SET chunk_index = EXCLUDED.chunk_index, input = EXCLUDED.input, student_name_key = EXCLUDED.student_name_key, \
                       guardian_name_keys = EXCLUDED.guardian_name_keys, student_dob = EXCLUDED.student_dob, \
                       guardian_phones = EXCLUDED.guardian_phones, status = EXCLUDED.status, issues = EXCLUDED.issues, \
                       group_id = EXCLUDED.group_id, \
                       proposal = '{}', decision = NULL, outcome = 'pending', student_id = NULL, applied_at = NULL \
                RETURNING 1), \
             reset AS ( \
                UPDATE public.import_batches SET status = 'uploading', rows_ready = 0, rows_needs_review = 0, rows_error = 0 \
                 WHERE school_id = (SELECT app.current_school_id()) AND id = $1 AND status = 'analysed' \
                   AND (SELECT n FROM others) + $11 <= $12 \
                RETURNING 1) \
             SELECT (SELECT n FROM others), (SELECT count(*) FROM ins), (SELECT count(*) FROM reset)",
            &[
                (&batch_id, Type::UUID),
                (&chunk_index, Type::INT4),
                (&numbers, Type::INT4_ARRAY),
                (&inputs, Type::JSONB_ARRAY),
                (&keys, Type::TEXT_ARRAY),
                (&gkeys, Type::JSONB_ARRAY),
                (&dobs, Type::DATE_ARRAY),
                (&gphones, Type::JSONB_ARRAY),
                (&statuses, Type::TEXT_ARRAY),
                (&issues, Type::JSONB_ARRAY),
                (&sent, Type::INT8),
                (&i64::from(batch.rows_expected), Type::INT8),
                (&groups, Type::UUID_ARRAY),
            ],
        )
        .await?;
    let (others, inserted): (i64, i64) = (result[0].try_get(0).map_err(Error::from)?, result[0].try_get(1).map_err(Error::from)?);
    if inserted == 0 {
        return Err(ImportError::TooLarge);
    }
    batch.rows_received = others + sent;
    if batch.status == "analysed" {
        batch.status = "uploading".into();
        batch.rows_ready = 0;
        batch.rows_needs_review = 0;
        batch.rows_error = 0;
        batch.rows_undecided = 0;
        batch.will_create = 0;
        batch.will_skip = batch.rows_received;
    }
    Ok(batch)
}

/// Matches the staged rows against the school's records and against each other
/// (`app.analyse_import`). Needs every row received. Nothing is created.
pub async fn analyse(tx: &impl GenericClient, batch_id: Uuid) -> std::result::Result<Batch, ImportError> {
    tx.query_typed("SELECT * FROM app.analyse_import($1)", &[(&batch_id, Type::UUID)]).await?;
    get(tx, batch_id).await?.ok_or(ImportError::NotFound)
}

/// Which rows a preview page lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFilter {
    All,
    NeedsReview,
    Error,
    Ready,
}

impl RowFilter {
    pub fn parse(text: &str) -> Option<RowFilter> {
        match text {
            "all" | "" => Some(RowFilter::All),
            "needs_review" => Some(RowFilter::NeedsReview),
            "error" => Some(RowFilter::Error),
            "ready" => Some(RowFilter::Ready),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            RowFilter::All => "all",
            RowFilter::NeedsReview => "needs_review",
            RowFilter::Error => "error",
            RowFilter::Ready => "ready",
        }
    }
}

/// One row of the preview or of the outcome list.
#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    pub row_no: i32,
    pub status: String,
    /// The name as uploaded; `None` once the payload is erased.
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub issues: Value,
    pub proposal: Value,
    pub decision: Option<String>,
    pub outcome: String,
    pub student_id: Option<Uuid>,
}

fn row_view(r: &tokio_postgres::Row) -> Result<RowView> {
    Ok(RowView {
        row_no: r.try_get(0)?,
        status: r.try_get(1)?,
        name_ar: r.try_get(2)?,
        name_latin: r.try_get(3)?,
        issues: r.try_get(4)?,
        proposal: r.try_get(5)?,
        decision: r.try_get(6)?,
        outcome: r.try_get(7)?,
        student_id: r.try_get(8)?,
    })
}

/// The name of a created row is the student's own: it outlives the payload (FR-031).
const ROW_COLUMNS: &str = "r.row_no, r.status::text, CASE WHEN p.id IS NULL THEN NULLIF(r.input->'student'->>'name_ar', '') ELSE p.name_ar END, \
     CASE WHEN p.id IS NULL THEN NULLIF(r.input->'student'->>'name_latin', '') ELSE p.name_latin END, \
     r.issues, r.proposal, r.decision::text, r.outcome::text, r.student_id";

const ROW_FROM: &str = "public.import_rows r \
     LEFT JOIN public.students s ON s.school_id = r.school_id AND s.id = r.student_id AND r.outcome = 'created' \
     LEFT JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id";

/// A page of rows after `after` (a row number), at most `limit`; `next` is the cursor of the next page.
pub async fn rows(tx: &impl GenericClient, batch_id: Uuid, filter: RowFilter, after: i32, limit: i64) -> Result<(Vec<RowView>, Option<i32>)> {
    let found = tx
        .query_typed(
            &format!(
                "SELECT {ROW_COLUMNS} FROM {ROW_FROM} \
                  WHERE r.school_id = (SELECT app.current_school_id()) AND r.batch_id = $1 AND r.row_no > $2 \
                    AND ($3 = 'all' OR r.status::text = $3) \
                  ORDER BY r.row_no LIMIT $4"
            ),
            &[(&batch_id, Type::UUID), (&after, Type::INT4), (&filter.as_str(), Type::TEXT), (&(limit + 1), Type::INT8)],
        )
        .await?;
    let mut out: Vec<RowView> = found.iter().map(row_view).collect::<Result<_>>()?;
    let next = if out.len() as i64 > limit {
        out.truncate(limit as usize);
        out.last().map(|r| r.row_no)
    } else {
        None
    };
    Ok((out, next))
}

/// The given rows, for a fragment that redraws what a decision changed.
pub async fn rows_by_number(tx: &impl GenericClient, batch_id: Uuid, numbers: &[i32]) -> Result<Vec<RowView>> {
    let found = tx
        .query_typed(
            &format!(
                "SELECT {ROW_COLUMNS} FROM {ROW_FROM} \
                  WHERE r.school_id = (SELECT app.current_school_id()) AND r.batch_id = $1 AND r.row_no = ANY ($2) ORDER BY r.row_no"
            ),
            &[(&batch_id, Type::UUID), (&numbers, Type::INT4_ARRAY)],
        )
        .await?;
    found.iter().map(row_view).collect()
}

/// A name for something a row refers to: an existing student or guardian.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
}

/// The names of existing guardians (`kind = guardian`) or students, by id, for the proposals and the
/// duplicate matches of a page of rows. Ids of another school are never found (RLS).
pub async fn names(tx: &impl GenericClient, guardians: &[Uuid], students: &[Uuid]) -> Result<Vec<Named>> {
    if guardians.is_empty() && students.is_empty() {
        return Ok(Vec::new());
    }
    let found = tx
        .query_typed(
            "SELECT g.id, p.name_ar, p.name_latin FROM public.guardians g \
               JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
              WHERE g.school_id = (SELECT app.current_school_id()) AND g.id = ANY ($1) \
             UNION ALL \
             SELECT s.id, p.name_ar, p.name_latin FROM public.students s \
               JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = ANY ($2)",
            &[(&guardians, Type::UUID_ARRAY), (&students, Type::UUID_ARRAY)],
        )
        .await?;
    found
        .iter()
        .map(|r| Ok(Named { id: r.try_get(0)?, name_ar: r.try_get(1)?, name_latin: r.try_get(2)? }))
        .collect()
}

/// Saves decisions (`create` or `skip`) for rows of an analysed batch. `create` is refused for a row
/// with an error (it could not be created); `skip` is always allowed on a row that is not an error.
/// Returns how many rows were changed.
pub async fn decide(tx: &impl GenericClient, batch_id: Uuid, decisions: &[(i32, &str)]) -> std::result::Result<u64, ImportError> {
    let (status, _) = lock_batch(tx, batch_id).await?;
    if status != "analysed" {
        return Err(ImportError::InvalidState);
    }
    let numbers: Vec<i32> = decisions.iter().map(|d| d.0).collect();
    let values: Vec<&str> = decisions.iter().map(|d| d.1).collect();
    let changed = tx
        .execute_typed(
            "UPDATE public.import_rows r SET decision = d.decision::import_decision \
               FROM unnest($2::int4[], $3::text[]) AS d(row_no, decision) \
              WHERE r.school_id = (SELECT app.current_school_id()) AND r.batch_id = $1 AND r.row_no = d.row_no \
                AND r.status IN ('ready', 'needs_review') \
                AND (d.decision = 'skip' OR NOT EXISTS (SELECT 1 FROM jsonb_array_elements(r.issues) i WHERE i->>'severity' = 'error'))",
            &[(&batch_id, Type::UUID), (&numbers, Type::INT4_ARRAY), (&values, Type::TEXT_ARRAY)],
        )
        .await?;
    Ok(changed)
}

/// Confirms the preview: the batch moves to `applying`. Refused while a flagged row has no decision
/// or an error is present without `skip_errors`. Writes `import.confirmed` with the counts.
pub async fn confirm(tx: &impl GenericClient, actor: &Actor, request_id: Uuid, batch_id: Uuid, skip_errors: bool) -> std::result::Result<Batch, ImportError> {
    lock_batch(tx, batch_id).await?;
    let batch = get(tx, batch_id).await?.ok_or(ImportError::NotFound)?;
    if batch.status != "analysed" {
        return Err(ImportError::InvalidState);
    }
    if batch.rows_undecided > 0 || (batch.rows_error > 0 && !skip_errors) {
        return Err(ImportError::Unresolved { undecided: batch.rows_undecided, errors: i64::from(batch.rows_error) });
    }
    tx.execute_typed(
        "UPDATE public.import_batches SET status = 'applying', skip_errors = $2, confirmed_by = $3, confirmed_at = now() \
          WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
        &[(&batch_id, Type::UUID), (&skip_errors, Type::BOOL), (&actor.membership_id, Type::UUID)],
    )
    .await?;
    audit(
        tx,
        actor,
        request_id,
        &AuditEvent::new(actions::IMPORT_CONFIRMED, "import_batch", batch_id)
            .change("status", json!("analysed"), json!("applying"))
            .change("rows_to_create", Value::Null, json!(batch.will_create))
            .change("rows_to_skip", Value::Null, json!(batch.will_skip))
            .change("rows_error", Value::Null, json!(batch.rows_error))
            .change("skip_errors", Value::Null, json!(skip_errors)),
    )
    .await?;
    get(tx, batch_id).await?.ok_or(ImportError::NotFound)
}

/// Applies the next chunk (`app.apply_import_chunk`) and returns the batch with its progress. A batch
/// that is already completed is returned as it is (the client may repeat the last call).
pub async fn apply(tx: &impl GenericClient, batch_id: Uuid) -> std::result::Result<Batch, ImportError> {
    tx.query_typed("SELECT * FROM app.apply_import_chunk($1, $2)", &[(&batch_id, Type::UUID), (&APPLY_ROWS, Type::INT4)]).await?;
    get(tx, batch_id).await?.ok_or(ImportError::NotFound)
}

/// The rows [`apply`] just created that name a group: `(student, group)`. Read in the same transaction.
pub async fn just_created_with_group(tx: &impl GenericClient, batch_id: Uuid) -> Result<Vec<(Uuid, Uuid)>> {
    let rows = tx
        .query_typed(
            "SELECT r.student_id, r.group_id FROM public.import_rows r \
              WHERE r.school_id = (SELECT app.current_school_id()) AND r.batch_id = $1 AND r.outcome = 'created' \
                AND r.applied_at = now() AND r.group_id IS NOT NULL ORDER BY r.row_no",
            &[(&batch_id, Type::UUID)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect()
}

/// Says on the rows of `students` why they were created without their group.
pub async fn note_group(tx: &impl GenericClient, batch_id: Uuid, students: &[Uuid], code: domain::import::IssueCode) -> Result<()> {
    if students.is_empty() {
        return Ok(());
    }
    let issue = json!([{ "code": code.as_str(), "severity": code.severity().as_str(), "field": "group" }]);
    tx.execute_typed(
        "UPDATE public.import_rows SET issues = issues || $3::jsonb \
          WHERE school_id = (SELECT app.current_school_id()) AND batch_id = $1 AND student_id = ANY ($2)",
        &[(&batch_id, Type::UUID), (&students, Type::UUID_ARRAY), (&issue, Type::JSONB)],
    )
    .await?;
    Ok(())
}

/// Cancels a batch before confirmation: nothing was created, and the payload and every derived key
/// are erased in the same transaction. Writes `import.cancelled`.
pub async fn cancel(tx: &impl GenericClient, actor: &Actor, request_id: Uuid, batch_id: Uuid) -> std::result::Result<Batch, ImportError> {
    let (status, expected) = lock_batch(tx, batch_id).await?;
    if !matches!(status.as_str(), "uploading" | "analysed") {
        return Err(ImportError::InvalidState);
    }
    tx.execute_typed(
        "UPDATE public.import_rows SET input = NULL, student_name_key = NULL, guardian_name_keys = ARRAY[]::text[], \
                student_dob = NULL, guardian_phones = ARRAY[]::text[] \
          WHERE school_id = (SELECT app.current_school_id()) AND batch_id = $1",
        &[(&batch_id, Type::UUID)],
    )
    .await?;
    tx.execute_typed(
        "UPDATE public.import_batches SET status = 'cancelled', payload_purged_at = now() \
          WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
        &[(&batch_id, Type::UUID)],
    )
    .await?;
    audit(
        tx,
        actor,
        request_id,
        &AuditEvent::new(actions::IMPORT_CANCELLED, "import_batch", batch_id)
            .change("status", json!(status), json!("cancelled"))
            .change("rows_expected", Value::Null, json!(expected)),
    )
    .await?;
    get(tx, batch_id).await?.ok_or(ImportError::NotFound)
}

/// The daily purge for the school entered through `app.begin_job` (`app.purge_stale_imports`): how many
/// batches it cancelled or erased. At most 50 per call.
pub async fn purge_stale(tx: &impl GenericClient) -> Result<i32> {
    let rows = tx.query_typed("SELECT app.purge_stale_imports()", &[]).await?;
    Ok(rows[0].try_get(0)?)
}
