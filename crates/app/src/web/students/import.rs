//! Spreadsheet import, web (feature 002 T082; web-routes.md "Import"; FR-013, FR-014, FR-015; US3).
//!
//! `GET …/students/import` is the start page: the history of batches and the file picker (#41). The
//! browser island (`static/js/import.js`) reads the file on the device, suggests the mapping of the
//! columns, and uploads canonical rows in chunks through the four JSON endpoints below; they run the
//! same functions as the API (`crate::imports`). `GET …/import/{batchId}` is the batch: the upload
//! interrupted, the preview (rows below 600 px as list rows, #31) with a decision per flagged row, the
//! confirm dialog (#35) with the counts, the progress with «متابعة», or the summary.
//!
//! Every page works without JavaScript except the file read itself (the island). Director and
//! administrator only (`Action::ImportStudents`).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use db::context::Request;
use db::imports::{Batch, RowFilter};
use i18n::{Args, Translator};
use uuid::Uuid;

use super::common::{allow, base_path, chrome, home_path};
use crate::Config;
use crate::school_host::school_path;
use crate::api::read_json;
use crate::api::students::imports::refusal;
use crate::auth::Auth;
use crate::data_view::{DataView, DvColumn, ListState, Row};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::imports::{self, BatchIn, ChunkIn, DecisionIn, DecisionsIn, Failure, RowItem};
use crate::layout::Layout;
use crate::page::{Shell, display_name, may};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::ui_forms::Choice;
use crate::web::{listing, no_store, render, see_other};

use domain::Action;

/// The rows of one preview page.
const PAGE_ROWS: i64 = 50;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students/import";
    let one = format!("{base}/{{batch_id}}");
    Router::new()
        .route(base, get(index))
        .route(&format!("{base}/print"), post(print))
        // The island's JSON endpoints (same bodies as the API).
        .route(&format!("{base}/batches"), post(island_create))
        .route(&format!("{one}/chunks/{{chunk}}"), put(island_chunk))
        .route(&format!("{one}/analyse"), post(island_analyse))
        .route(&format!("{one}/apply"), post(island_apply))
        // The pages.
        .route(&one, get(show))
        .route(&format!("{one}/rows"), get(rows_fragment))
        .route(&format!("{one}/left-out.csv"), get(left_out))
        .route(&format!("{one}/decisions"), post(decisions))
        .route(&format!("{one}/confirm"), post(confirm))
        .route(&format!("{one}/cancel"), post(cancel))
}

// ---------------------------------------------------------------------------------------------
// Paths and views

fn import_path(req: &Request<'_>) -> String {
    format!("{}/import", base_path(&req.actor))
}

fn batch_path(req: &Request<'_>, id: Uuid) -> String {
    format!("{}/{id}", import_path(req))
}

fn batch_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("batch_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// One field of the mapping step: the target the island fills (`s.name_ar`, `g2.phone`, ...).
pub struct MapField {
    pub target: String,
    pub label: String,
}

/// A group of fields: the student, or one guardian slot.
pub struct MapGroup {
    pub title: String,
    pub fields: Vec<MapField>,
    /// The second and third guardian are folded away until needed.
    pub folded: bool,
}

/// The sentences the island shows, with its own placeholders (`{n}`, `{done}`, `{total}`).
pub struct IslandText {
    pub read: String,
    pub upload: String,
    pub analyse: String,
    pub apply: String,
    pub err_open: String,
    pub err_large: String,
    pub err_unreadable: String,
    pub err_failed: String,
    /// The school's digit style (`latn` or `arab`) for the numbers the island writes.
    pub digits: &'static str,
}

fn island_text(tr: Translator) -> IslandText {
    let ph = |n: &str, d: &str, t: &str| Args::new().str("n", n.to_string()).str("done", d.to_string()).str("total", t.to_string()).str("max", arabic::digits::localise_digits(&domain::import::MAX_ROWS.to_string(), tr.digits));
    IslandText {
        read: tr.t_args("import-mapping-read", &ph("{n}", "", "")),
        upload: tr.t_args("import-progress-upload", &ph("", "{done}", "{total}")),
        analyse: tr.t("import-progress-analyse"),
        apply: tr.t_args("import-progress-apply", &ph("", "{done}", "{total}")),
        err_open: tr.t("import-error-open"),
        err_large: tr.t("import-error-large"),
        err_unreadable: tr.t("import-error-unreadable"),
        err_failed: tr.t("import-error-failed"),
        digits: tr.digits.code(),
    }
}

fn mapping_groups(tr: Translator, with_phone: bool) -> Vec<MapGroup> {
    let student = ["name_ar", "name_latin", "date_of_birth", "sex", "school_number", "enrolled_on", "adult_learner", "group"];
    let mut groups = vec![MapGroup {
        title: tr.t("students-section-student"),
        fields: student
            .iter()
            .map(|f| MapField { target: format!("s.{f}"), label: tr.t(&format!("import-field-student-{}", f.replace('_', "-"))) })
            .collect(),
        folded: false,
    }];
    let guardian: Vec<&str> = [("name_ar", true), ("name_latin", true), ("relationship", true), ("phone", with_phone), ("email", true), ("is_payer", true)]
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(f, _)| f)
        .collect();
    for slot in 1..=domain::import::MAX_GUARDIANS {
        groups.push(MapGroup {
            title: tr.t_args("import-guardian-section", &Args::new().num("slot", slot as i64)),
            fields: guardian
                .iter()
                .map(|f| MapField { target: format!("g{slot}.{f}"), label: tr.t(&format!("import-field-guardian-{}", f.replace('_', "-"))) })
                .collect(),
            folded: slot > 1,
        });
    }
    groups
}

fn date_formats(tr: Translator) -> Vec<Choice> {
    domain::import::DateFormat::ALL.iter().map(|f| Choice::new(f.as_str(), tr.t(&format!("import-date-format-{}", f.as_str())))).collect()
}

/// A row of the history.
pub struct HistoryRow {
    pub file: String,
    pub secondary: String,
    pub href: String,
    pub status: String,
    pub status_word: String,
    pub counts: String,
    pub banner: String,
}

fn history_row(req: &Request<'_>, tr: Translator, b: &Batch) -> HistoryRow {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let by = display_name(b.created_by_name_ar.as_deref(), b.created_by_name_latin.as_deref());
    let date = fmt.date(fmt.local_date(b.created_at));
    HistoryRow {
        file: b.file_name.clone(),
        secondary: tr.t_args("import-history-by", &Args::new().str("name", by).str("date", date)),
        href: batch_path(req, b.batch_id),
        status: b.status.clone(),
        status_word: tr.t(&format!("import-status-{}", b.status)),
        banner: tr.t_args("import-open-banner", &Args::new().str("file", b.file_name.clone())),
        counts: if b.status == "completed" {
            tr.t_args("import-history-counts", &Args::new().num("students", i64::from(b.students_created)).num("guardians", i64::from(b.guardians_created)))
        } else {
            String::new()
        },
    }
}

/// The counts and decisions panel of the preview, which a decision redraws.
pub struct Summary {
    pub text: String,
    pub undecided: Option<String>,
    pub can_confirm: bool,
    pub confirm_body: String,
    pub confirm_action: String,
    pub cancel_action: String,
}

fn summary_of(req: &Request<'_>, tr: Translator, b: &Batch) -> Summary {
    let base = batch_path(req, b.batch_id);
    let skip_errors = if b.rows_error > 0 { "?skip_errors=1" } else { "" };
    Summary {
        text: tr.t_args(
            "import-summary",
            &Args::new().num("ready", i64::from(b.rows_ready)).num("review", i64::from(b.rows_needs_review)).num("error", i64::from(b.rows_error)),
        ),
        undecided: (b.rows_undecided > 0).then(|| tr.t_args("import-undecided", &Args::new().num("count", b.rows_undecided))),
        can_confirm: b.rows_undecided == 0 && b.will_create > 0,
        confirm_body: tr.t_args("import-confirm-body", &Args::new().num("create", b.will_create).num("skip", b.will_skip)),
        confirm_action: format!("{base}/confirm{skip_errors}"),
        cancel_action: format!("{base}/cancel"),
    }
}

/// A row in words, for the table and the list rows.
pub struct RowView {
    pub row_no: i32,
    pub row_text: String,
    pub name: String,
    /// The record of a created pupil; empty otherwise.
    pub href: String,
    pub status: String,
    pub status_word: String,
    pub issues: Vec<IssueLine>,
    pub proposals: Vec<String>,
    pub decision: String,
    pub decidable: bool,
    pub can_create: bool,
    pub decision_label: String,
    pub outcome_word: String,
}

pub struct IssueLine {
    pub text: String,
    pub error: bool,
}

/// The rows of one page, redrawn by a decision and by the filter.
pub struct RowsView {
    pub rows: Vec<RowView>,
    pub next_href: Option<String>,
    pub decisions_href: String,
    pub rows_href: String,
    pub filter: String,
    pub cursor: i32,
    pub show_decisions: bool,
    pub show_outcome: bool,
    pub empty_text: String,
    /// `(key, label, count)` of each view (046 T020), and the footer's «shown of total».
    pub views: Vec<(&'static str, String, String)>,
    pub count_text: String,
}

fn row_view(req: &Request<'_>, tr: Translator, r: &RowItem) -> RowView {
    RowView {
        row_no: r.row_no,
        row_text: arabic::digits::localise_digits(&r.row_no.to_string(), tr.digits),
        name: r.student_name.clone().unwrap_or_else(|| tr.t("ui-empty-cell")),
        href: r.student_id.filter(|_| r.outcome == "created").map(|id| super::common::record_path(&req.actor, id)).unwrap_or_default(),
        status: r.status.clone(),
        status_word: r.status_word.clone(),
        issues: r.issues.iter().map(|i| IssueLine { text: i.message.clone(), error: i.severity == "error" }).collect(),
        proposals: r.proposal_lines.clone(),
        decision: r.decision.clone().unwrap_or_default(),
        decidable: r.decidable,
        can_create: r.can_create,
        decision_label: tr.t_args("import-decision-label", &Args::new().num("row", i64::from(r.row_no))),
        outcome_word: r.outcome_word.clone(),
    }
}

async fn rows_view(req: &Request<'_>, tr: Translator, b: &Batch, filter: RowFilter, after: i32) -> Result<RowsView, Failure> {
    let (items, next) = imports::row_page(req, tr, b.batch_id, filter, after, PAGE_ROWS).await?;
    let base = batch_path(req, b.batch_id);
    let showing_preview = b.status == "analysed";
    let digits = |n: i64| arabic::digits::localise_digits(&n.to_string(), tr.digits);
    let counts = [
        ("needs_review", "import-filter-review", i64::from(b.rows_needs_review)),
        ("error", "import-filter-error", i64::from(b.rows_error)),
        ("ready", "import-filter-ready", i64::from(b.rows_ready)),
        ("all", "import-filter-all", b.rows_received),
    ];
    let total = counts.iter().find(|c| c.0 == filter.as_str()).map_or(0, |c| c.2);
    let count_text = tr.t_args("dv-count", &Args::new().str("loaded", digits(items.len() as i64)).str("total", digits(total)));
    Ok(RowsView {
        rows: items.iter().map(|r| row_view(req, tr, r)).collect(),
        next_href: next.map(|n| format!("{base}?filter={}&cursor={n}", filter.as_str())),
        decisions_href: format!("{base}/decisions"),
        rows_href: format!("{base}/rows"),
        filter: filter.as_str().to_string(),
        cursor: after,
        show_decisions: showing_preview,
        show_outcome: !showing_preview,
        empty_text: tr.t("import-rows-empty"),
        views: counts.iter().map(|c| (c.0, tr.t(c.1), digits(c.2))).collect(),
        count_text,
    })
}

// ---------------------------------------------------------------------------------------------
// Pages

#[derive(Template)]
#[template(path = "students/import_index.html")]
#[allow(dead_code)]
struct IndexPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    base: String,
    open: Option<HistoryRow>,
    history: DataView,
    groups: Vec<MapGroup>,
    date_formats: Vec<Choice>,
    with_phone: bool,
    text: IslandText,
    max_rows_help: String,
    type_error: String,
    size_error: String,
    /// What a demo offers instead of an upload (feature 010); empty in the product.
    samples: SampleOffer,
}

/// The sample rosters a demo offers on the start page, and the file names its island accepts (feature
/// 010 FR-013). Empty, and so invisible, in every other build.
#[derive(Default)]
pub struct SampleOffer {
    pub title: String,
    pub intro: String,
    /// `(file name, label)` of each one-click choice.
    pub choices: Vec<(String, String)>,
    pub only_files: String,
    pub err_only_files: String,
    pub action: String,
}

fn sample_offer(tr: Translator, base: &str) -> SampleOffer {
    #[cfg(feature = "demo")]
    {
        let o = crate::demo::samples::offer(tr);
        SampleOffer { title: o.title, intro: o.intro, choices: o.choices, only_files: o.only_files, err_only_files: o.err_only_files, action: format!("{base}/sample") }
    }
    #[cfg(not(feature = "demo"))]
    {
        let _ = (tr, base);
        SampleOffer::default()
    }
}

#[derive(Template)]
#[template(path = "students/import_batch.html")]
#[allow(dead_code)]
struct BatchPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    base: String,
    problem: Option<String>,
    status: String,
    status_word: String,
    file: String,
    summary: Option<Summary>,
    rows: Option<RowsView>,
    filter: String,
    counts: Vec<(String, String)>,
    /// The list of the pupils this import created; empty when it created none.
    created_href: String,
    /// New guardians still to verify: the list that shows them.
    guardians_href: String,
    /// The download of the rows that will not be created; empty when every row will.
    left_out_href: String,
    purged: bool,
    batch_href: String,
    cancel_action: String,
    apply_url: String,
    text: IslandText,
    applied: i64,
    expected: i32,
}

#[derive(Template)]
#[template(path = "students/_import_rows.html")]
struct RowsFragment {
    tr: Translator,
    rows: RowsView,
}

#[derive(Template)]
#[template(path = "students/_import_summary.html")]
struct SummaryFragment {
    tr: Translator,
    summary: Summary,
    oob: bool,
}

fn failure_page(auth: &Auth, tr: Translator, f: Failure) -> Result<Response, Problem> {
    refusal(auth, tr, f)
}

/// The finished batches, newest first; the one still open has its own banner.
fn history_list(req: &Request<'_>, tr: Translator, batches: &[Batch], state: &ListState) -> DataView {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut list = listing::empty_list(tr, "imports", tr.t("import-history-title"), import_path(req), state, tr.t("import-history-empty"));
    list.columns = vec![
        listing::column(tr, "file", "import-col-file", 0),
        listing::column(tr, "when", "records-when", 16),
        listing::column(tr, "by", "audit-col-who", 18),
        listing::column(tr, "result", "ui-col-details", 26),
        DvColumn { trail: true, ..listing::column(tr, "status", "ui-col-status", 14) },
    ];
    list.rows = batches
        .iter()
        .filter(|b| !is_open(b))
        .map(|b| {
            let row = history_row(req, tr, b);
            let by = display_name(b.created_by_name_ar.as_deref(), b.created_by_name_latin.as_deref());
            let date = fmt.date(fmt.local_date(b.created_at));
            Row {
                id: b.batch_id.to_string(),
                name: row.file.clone(),
                href: row.href,
                second: format!("{date} · {by}"),
                cells: vec![Cell::plain(row.file), Cell::plain(date), Cell::plain(by), Cell::plain(listing::dash(row.counts)), Cell::chip(if b.status == "completed" { "present" } else { "neutral" }, row.status_word)],
                ..Row::default()
            }
        })
        .collect();
    list
}

fn is_open(b: &Batch) -> bool {
    matches!(b.status.as_str(), "uploading" | "analysed" | "applying")
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    print_imports(req, &auth, &services, &Form::parse(&body)).await
}

/// The document of the import history, for the web and the API; the caller has checked the action.
pub(crate) async fn print_imports(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let batches = match imports::history(&req).await {
        Ok(b) => b,
        Err(f) => return failure_page(auth, tr, f),
    };
    let state = ListState::parse(listing::PLAIN, form.pairs());
    let list = history_list(&req, tr, &batches, &state);
    listing::print_rows(req, auth, services, list, &state, "imports", "import-history-title", form).await
}

pub(crate) async fn index(auth: Auth, headers: HeaderMap, Query(query): Query<Vec<(String, String)>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let batches = match imports::history(&req).await {
        Ok(b) => b,
        Err(f) => return failure_page(&auth, tr, f),
    };
    let state = ListState::parse(listing::PLAIN, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let history = listing::paged(history_list(&req, tr, &batches, &state), &state, &SchoolFormat::new(&req.actor.school, tr));
    if listing::wants_list(&headers) {
        return listing::fragment(history, &headers);
    }
    let (title, ..) = (tr.t("import-title"),);
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let open = batches.iter().find(|b| is_open(b)).map(|b| history_row(&req, tr, b));
    let with_phone = may(&req.actor, Action::ChangeContactNumber);
    let page = IndexPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: home_path(&req.actor),
        base: import_path(&req),
        open,
        history,
        groups: mapping_groups(tr, with_phone),
        date_formats: date_formats(tr),
        with_phone,
        text: island_text(tr),
        max_rows_help: tr.t_args("import-file-help", &Args::new().num("max", domain::import::MAX_ROWS as i64)),
        type_error: tr.t("import-file-type-error"),
        size_error: tr.t("import-file-size-error"),
        samples: sample_offer(tr, &import_path(&req)),
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

fn query_filter(query: &HashMap<String, String>) -> (RowFilter, i32) {
    let filter = RowFilter::parse(query.get("filter").map(String::as_str).unwrap_or("all")).unwrap_or(RowFilter::All);
    let after = query.get("cursor").and_then(|c| c.parse().ok()).filter(|n: &i32| *n >= 0).unwrap_or(0);
    (filter, after)
}

#[allow(clippy::too_many_arguments)]
async fn page_of(req: &Request<'_>, auth: &Auth, batch: &Batch, filter: RowFilter, after: i32, problem: Option<String>) -> Result<BatchPage, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t_args("import-batch-title", &Args::new().str("file", batch.file_name.clone()));
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let (summary, rows) = match batch.status.as_str() {
        "analysed" | "applying" | "completed" | "cancelled" => {
            let rows = if batch.status == "cancelled" && batch.rows_received == 0 {
                None
            } else {
                Some(rows_view(req, tr, batch, filter, after).await.map_err(|f| match f {
                    Failure::NotFound => auth.problem(ProblemCode::NotFound),
                    Failure::Forbidden => auth.problem(ProblemCode::Forbidden),
                    _ => auth.problem(ProblemCode::Internal),
                })?)
            };
            (Some(summary_of(req, tr, batch)), rows)
        }
        _ => (None, None),
    };
    let count = |label: &str, n: i32| (tr.t(label), arabic::digits::localise_digits(&n.to_string(), tr.digits));
    let counts = if batch.status == "completed" {
        vec![
            count("import-count-students", batch.students_created),
            count("import-count-guardians", batch.guardians_created),
            count("import-count-linked", batch.guardians_linked),
            count("import-count-links", batch.links_created),
            count("import-count-skipped", batch.rows_skipped),
            count("import-count-failed", batch.rows_failed),
        ]
    } else {
        Vec::new()
    };
    let base = batch_path(req, batch.batch_id);
    Ok(BatchPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: import_path(req),
        base: import_path(req),
        problem,
        status: batch.status.clone(),
        status_word: tr.t(&format!("import-status-{}", batch.status)),
        file: batch.file_name.clone(),
        summary,
        rows,
        filter: filter.as_str().to_string(),
        counts,
        created_href: if batch.status == "completed" && batch.students_created > 0 { format!("{}?import={}", super::common::base_path(&req.actor), batch.batch_id) } else { String::new() },
        guardians_href: if batch.status == "completed" && batch.guardians_created > 0 {
            school_path(&req.actor.school.slug, format_args!("/{}/guardians?view=identity", req.actor.role.as_str()))
        } else {
            String::new()
        },
        left_out_href: if batch.status == "analysed" && batch.will_skip > 0 { format!("{base}/left-out.csv") } else { String::new() },
        purged: batch.payload_purged,
        batch_href: base.clone(),
        cancel_action: format!("{base}/cancel"),
        apply_url: format!("{base}/apply"),
        text: island_text(tr),
        applied: batch.rows_applied,
        expected: batch.rows_expected,
    })
}

async fn show(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let batch = match imports::get(&req, id).await {
        Ok(b) => b,
        Err(f) => return failure_page(&auth, tr, f),
    };
    let (filter, after) = query_filter(&query);
    let page = page_of(&req, &auth, &batch, filter, after, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

/// The rows alone (htmx): the filter and the pages. Without htmx the batch page itself is the answer.
async fn rows_fragment(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let (filter, after) = query_filter(&query);
    if !headers.contains_key("hx-request") {
        return Ok(see_other(&format!("{}?filter={}&cursor={after}", batch_path(&req, id), filter.as_str())));
    }
    let batch = match imports::get(&req, id).await {
        Ok(b) => b,
        Err(f) => return failure_page(&auth, tr, f),
    };
    let rows = match rows_view(&req, tr, &batch, filter, after).await {
        Ok(r) => r,
        Err(f) => return failure_page(&auth, tr, f),
    };
    Ok(no_store(render(StatusCode::OK, &RowsFragment { tr, rows }, &headers)?))
}

/// The rows confirming would not create, with their reasons (FR-031); only while the preview has names.
async fn left_out(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    match imports::left_out_csv(&req, tr, id).await {
        Ok(Some(csv)) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(imports::csv_response(csv))
        }
        Ok(None) => Ok(see_other(&batch_path(&req, id))),
        Err(f) => failure_page(&auth, tr, f),
    }
}

/// One decision of the preview (a form per row). With htmx the answer is the redrawn rows and, out of
/// band, the redrawn summary; without it, back to the page.
async fn decisions(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let input = DecisionsIn {
        decisions: Some(vec![DecisionIn { row_no: form.text("row_no").parse().ok(), decision: Some(form.text("decision")) }]),
    };
    // An empty choice is "no decision yet": nothing to save.
    let (filter, after) = query_filter(&HashMap::from([("filter".to_string(), form.text("filter")), ("cursor".to_string(), form.text("cursor"))]));
    let batch = if form.text("decision").is_empty() {
        match imports::get(&req, id).await {
            Ok(b) => b,
            Err(f) => return failure_page(&auth, tr, f),
        }
    } else {
        match imports::decide(&req, id, &input).await {
            Ok(b) => b,
            Err(f) => return failure_page(&auth, tr, f),
        }
    };
    let rows = match rows_view(&req, tr, &batch, filter, after).await {
        Ok(r) => r,
        Err(f) => return failure_page(&auth, tr, f),
    };
    let summary = summary_of(&req, tr, &batch);
    let back = format!("{}?filter={}&cursor={after}", batch_path(&req, id), filter.as_str());
    req.commit().await.map_err(|e| auth.internal(e))?;
    if !headers.contains_key("hx-request") {
        return Ok(see_other(&back));
    }
    let mut html = RowsFragment { tr, rows }.render().map_err(|_| auth.problem(ProblemCode::Internal))?;
    html.push_str(&SummaryFragment { tr, summary, oob: true }.render().map_err(|_| auth.problem(ProblemCode::Internal))?);
    Ok(no_store(axum::response::IntoResponse::into_response((StatusCode::OK, axum::response::Html(html)))))
}

async fn confirm(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let skip_errors = query.get("skip_errors").is_some_and(|v| v == "1");
    match imports::confirm(&req, id, skip_errors).await {
        Ok(_) => {
            let to = batch_path(&req, id);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        // Refused: the preview again, with what is missing. Nothing was written.
        Err(Failure::Coded(code @ (crate::students::Code::ImportUnresolved | crate::students::Code::ImportInvalidState))) => {
            let batch = match imports::get(&req, id).await {
                Ok(b) => b,
                Err(f) => return failure_page(&auth, tr, f),
            };
            let page = page_of(&req, &auth, &batch, RowFilter::NeedsReview, 0, Some(super::common::code_text(code, tr))).await?;
            Ok(no_store(render(code.status(), &page, &headers)?))
        }
        Err(f) => failure_page(&auth, tr, f),
    }
}

async fn cancel(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ImportStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    match imports::cancel(&req, id).await {
        Ok(_) => {
            let to = batch_path(&req, id);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(f) => failure_page(&auth, tr, f),
    }
}

// ---------------------------------------------------------------------------------------------
// The island's JSON endpoints: the same functions as the API, the same bodies.

async fn island_create(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let input: BatchIn = read_json(&headers, &body)?;
    match imports::start(&req, &input, (config.now_ms)()).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(crate::api::reply(StatusCode::CREATED, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn island_chunk(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let index: i64 = params.get("chunk").and_then(|p| p.parse().ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let input: ChunkIn = read_json(&headers, &body)?;
    match imports::stage(&req, id, index, &input).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(crate::api::reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn island_analyse(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    match imports::analyse(&req, id).await {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(crate::api::reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}

async fn island_apply(auth: Auth, Extension(db): Extension<Db>, log: Option<Extension<crate::obs::Logger>>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = batch_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let result = match log {
        Some(Extension(log)) => imports::apply_logged(&req, id, &log).await,
        None => imports::apply(&req, id, 0).await,
    };
    match result {
        Ok(batch) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            crate::obs::biz(crate::obs::BizEvent::ImportApplied, None, 1);
            Ok(crate::api::reply(StatusCode::OK, &imports::batch_json(&batch)))
        }
        Err(f) => refusal(&auth, tr, f),
    }
}
