//! The student directory, web (feature 002 T057; US2, FR-009, FR-010; web-routes.md "Directory and
//! student record").
//!
//! `GET /s/{slug}/{role}/students?q=&status=&attention=&cursor=` is a plain GET form that works
//! without JavaScript and is enhanced with `hx-trigger="input changed delay:250ms"`: with
//! `HX-Request` only the rows come back. One statement matches the student's own name and school
//! ID, a linked guardian's name and, only for a holder of `contact_visibility`, the last digits of
//! a guardian's number; each row says why it matched ("عبر: الأم فاطمة"). A teacher sees only the
//! students in reach (inside the statement), and a guardian or a student gets the 403 page. The
//! rows use aligned desktop tables and 009 list rows (#22) on phones; neither renders a phone number.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::search::{Attention, Cursor, MatchedVia, StudentHit};
use domain::students::{Sex, StudentStatus};
use i18n::{Args, Translator};

use super::common::{base_path, chrome, record_path};
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::students::{DirectoryPage, DirectoryQuery, DirectoryView, status_word};
use crate::ui::{Cell, Column, HeaderAction, TableRow};
use crate::ui_forms::Choice;
use crate::web::{directory_print, no_store, render};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/students", get(index))
        .route("/s/{slug}/{role}/students/print", post(print))
        .route("/s/{slug}/{role}/students/print-cards", post(print_cards))
}

/// One row of the directory (009 #22).
pub struct Row {
    pub name: String,
    pub secondary: String,
    pub href: String,
    pub status: String,
    pub number: String,
    pub details: String,
    pub chip_kind: &'static str,
}

/// U+2066 and U+2069 isolate a school ID or a name in Latin letters inside Arabic text.
fn isolate(text: &str) -> String {
    format!("\u{2066}{text}\u{2069}")
}

fn gender(sex: Sex) -> i18n::Gender {
    if sex.is_female() {
        i18n::Gender::Female
    } else {
        i18n::Gender::Male
    }
}

fn guardian_text(tr: Translator, key: &str, g: &db::search::GuardianBrief, sex: Sex) -> String {
    let relationship = g
        .relationship
        .map(|r| tr.t_args(r.message_key(), &Args::new().gender(gender(sex))))
        .unwrap_or_default();
    let name = display_name(g.name_ar.as_deref(), g.name_latin.as_deref());
    tr.t_args(
        key,
        &Args::new()
            .str("relationship", relationship)
            .str("name", name),
    )
    .trim()
    .to_string()
}

/// The row of a hit: the name as entered, the school ID, the guardian (the one it matched
/// through, else the first to call) and, for the office, what needs doing. No phone number.
pub fn row_of(
    hit: &StudentHit,
    tr: Translator,
    actor: &db::context::Actor,
    guardians: bool,
) -> Row {
    let number = arabic::digits::localise_digits(&hit.school_number, tr.digits);
    let mut parts = Vec::new();
    if guardians {
        let via = match (hit.matched_via, &hit.via) {
            (Some(MatchedVia::GuardianName), Some(g)) => {
                Some(guardian_text(tr, "students-via-name", g, hit.sex))
            }
            (Some(MatchedVia::GuardianPhone), Some(g)) => {
                Some(guardian_text(tr, "students-via-phone", g, hit.sex))
            }
            _ => None,
        };
        match (via, &hit.primary) {
            (Some(text), _) => parts.push(text),
            (None, Some(g)) => parts.push(guardian_text(tr, "students-row-guardian", g, hit.sex)),
            (None, None) => {}
        }
    }
    for a in &hit.attention {
        parts.push(tr.t(a.message_key()));
    }
    let details = parts.join(" · ");
    let mut secondary = isolate(&number);
    if !details.is_empty() {
        secondary.push_str(" · ");
        secondary.push_str(&details);
    }
    Row {
        name: display_name(hit.name_ar.as_deref(), hit.name_latin.as_deref()),
        secondary,
        href: record_path(actor, hit.student_id),
        status: status_word(tr, hit.status, hit.sex),
        number,
        details,
        chip_kind: "neutral",
    }
}

/// The directory as the data table (009 #31, 012 FR-031): what needs doing under the name, the
/// school ID and the status chip. The same rows serve the phone list.
fn table(tr: Translator, rows: &[Row]) -> (Vec<Column>, Vec<TableRow>) {
    let column = |key: &str| Column {
        label: tr.t(key),
        ..Column::default()
    };
    let columns = vec![
        column("ui-col-name"),
        column("ui-col-id"),
        column("ui-col-status"),
    ];
    let rows = rows
        .iter()
        .map(|r| TableRow {
            cells: vec![
                Cell::link_sub(r.name.clone(), r.details.clone(), r.href.clone()),
                Cell::ltr_text(r.number.clone()),
                Cell::chip(r.chip_kind, r.status.clone()),
            ],
            ..TableRow::default()
        })
        .collect();
    (columns, rows)
}

#[derive(Template)]
#[template(path = "students/index.html")]
#[allow(dead_code)]
struct IndexPage {
    /// 012 FR-031: the summary numbers above the list.
    stats: Vec<crate::ui::Stat>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    action: String,
    q: String,
    search_label: String,
    status: String,
    statuses: Vec<Choice>,
    office: bool,
    attention: String,
    attentions: Vec<Choice>,
    columns: Vec<Column>,
    table: Vec<TableRow>,
    next_href: Option<String>,
    empty_text: String,
    empty_detail: String,
    empty_action_label: String,
    empty_action_href: String,
}

#[derive(Template)]
#[template(path = "students/_rows.html")]
struct RowsFragment {
    tr: Translator,
    columns: Vec<Column>,
    table: Vec<TableRow>,
    next_href: Option<String>,
    empty_text: String,
    empty_detail: String,
    empty_action_label: String,
    empty_action_href: String,
}

/// The `status` choice of the segmented filter: `current` (the default), `archived`, `all`.
fn statuses_of(status: &str) -> Vec<StudentStatus> {
    match status {
        "archived" => vec![StudentStatus::Withdrawn, StudentStatus::Graduated],
        "all" => StudentStatus::ALL.to_vec(),
        _ => Vec::new(),
    }
}

fn status_param(raw: &str) -> &'static str {
    match raw {
        "archived" => "archived",
        "all" => "all",
        _ => "current",
    }
}

/// The query string of the next page: the same filters and the cursor.
fn next_href(action: &str, q: &str, status: &str, attention: &str, next: &Cursor) -> String {
    let mut href = format!("{action}?q={}&status={status}", crate::forms::url_encode(q));
    if !attention.is_empty() {
        href.push_str(&format!("&attention={attention}"));
    }
    href.push_str(&format!("&cursor={}", next.encode()));
    href
}

async fn index(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let q = query
        .get("q")
        .map(|q| q.trim().to_string())
        .unwrap_or_default();
    let status = status_param(query.get("status").map_or("", String::as_str));
    let attention = query.get("attention").and_then(|a| Attention::parse(a));
    let cursor = query.get("cursor").and_then(|c| Cursor::decode(c));
    let dq = DirectoryQuery {
        q: q.clone(),
        statuses: statuses_of(status),
        attention,
        cursor,
        limit: None,
    };
    let Some(DirectoryPage { hits, next, view }) = crate::students::directory(&req, &dq)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let (tr, layout, shell) = chrome(
        &req,
        &auth,
        &crate::page::translator_for_actor(&req.actor).t("students-directory-title"),
    )
    .await?;
    let actor = req.actor.clone();
    let action = base_path(&actor);
    let rows: Vec<Row> = hits
        .iter()
        .map(|h| row_of(h, tr, &actor, view.guardians))
        .collect();
    let (columns, table) = table(tr, &rows);
    let attention_name = attention.map_or("", Attention::as_str);
    let next_href = next
        .as_ref()
        .map(|n| next_href(&action, &q, status, attention_name, n));

    // The empty state says what is missing: no students at all, a query, or a filter.
    let can_enrol = view.office;
    let (empty_text, empty_detail, empty_action_label, empty_action_href) = if !q.is_empty() {
        (
            tr.t_args("students-empty-query", &Args::new().str("q", q.clone())),
            tr.t("students-empty-hint"),
            String::new(),
            String::new(),
        )
    } else if status != "current" || attention.is_some() {
        (
            tr.t("students-empty-filter"),
            String::new(),
            String::new(),
            String::new(),
        )
    } else if can_enrol {
        (
            tr.t("students-empty-office"),
            String::new(),
            tr.t("students-new-title"),
            format!("{action}/new"),
        )
    } else {
        (
            tr.t("students-empty-teacher"),
            String::new(),
            String::new(),
            String::new(),
        )
    };

    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        let fragment = RowsFragment {
            tr,
            columns,
            table,
            next_href,
            empty_text,
            empty_detail,
            empty_action_label,
            empty_action_href,
        };
        return Ok(no_store(render(StatusCode::OK, &fragment, &headers)?));
    }

    let DirectoryView {
        office, contact, ..
    } = view;
    let mut actions = Vec::new();
    if can_enrol {
        actions.push(HeaderAction {
            icon: "user-plus".into(),
            label: tr.t("students-new-title"),
            href: format!("{action}/new"),
        });
        actions.push(HeaderAction {
            icon: "upload".into(),
            label: tr.t("import-action"),
            href: format!("{action}/import"),
        });
    }
    if office {
        actions.push(HeaderAction {
            icon: "users".into(),
            label: tr.t("duplicates-title"),
            href: format!("{action}/duplicates"),
        });
    }
    let statuses = vec![
        Choice::new("current", tr.t("students-filter-current")),
        Choice::new("archived", tr.t("students-filter-archived")),
        Choice::new("all", tr.t("students-filter-all")),
    ];
    let mut attentions = vec![Choice::new("", tr.t("students-filter-attention-any"))];
    attentions.extend(
        Attention::ALL
            .iter()
            .map(|a| Choice::new(a.as_str(), tr.t(a.message_key()))),
    );
    // 012 FR-031: enrolled, awaiting enrolment, needing follow-up (the office's list only).
    let stats = if office {
        let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
        let c = db::summaries::students(&req.tx, actor.school.today)
            .await
            .map_err(|e| auth.internal(e))?;
        let n = |v: i64| fmt.digits(&v.to_string());
        crate::ui::stats(
            tr,
            &[
                ("students-stat-enrolled", n(c[0]), "present"),
                ("students-stat-applicants", n(c[1]), ""),
                ("students-stat-attention", n(c[2]), "late"),
            ],
        )
    } else {
        Vec::new()
    };
    let page = IndexPage {
        stats,
        layout,
        tr,
        shell,
        title: tr.t("students-directory-title"),
        actions,
        action,
        q,
        search_label: tr.t(if contact {
            "students-directory-search-label-contact"
        } else {
            "students-directory-search-label"
        }),
        status: status.to_string(),
        statuses,
        office,
        attention: attention_name.to_string(),
        attentions,
        columns,
        table,
        next_href,
        empty_text,
        empty_detail,
        empty_action_label,
        empty_action_href,
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    print_directory(auth, &db, &body).await
}

async fn print_cards(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    print_batch(auth, &db, &body, Some(&services.settings.check_in_secret)).await
}

/// The students print batch; the API (018) sends the same fields as a query string.
pub(crate) async fn print_directory(auth: Auth, db: &Db, body: &[u8]) -> Result<Response, Problem> {
    print_batch(auth, db, body, None).await
}

async fn print_batch(
    auth: Auth,
    db: &Db,
    body: &[u8],
    secret: Option<&str>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }

    if secret == Some("") {
        return Err(auth
            .problem(ProblemCode::ValidationFailed)
            .with_page_body("attendance-cards-unavailable"));
    }

    let form = crate::forms::Form::parse(body);
    let q = form.text("q");
    let status = status_param(&form.text("status"));
    let attention = Attention::parse(&form.text("attention"));
    let dir_query = DirectoryQuery {
        q: q.trim().to_owned(),
        statuses: if secret.is_some() {
            vec![StudentStatus::Enrolled]
        } else {
            statuses_of(status)
        },
        attention,
        cursor: Cursor::decode(&form.text("cursor")),
        limit: Some(if secret.is_some() {
            8
        } else {
            directory_print::BATCH_SIZE
        }),
    };
    let DirectoryPage { hits, next, .. } = crate::students::directory(&req, &dir_query)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::Forbidden))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let mut rows = Vec::new();
    let mut cards = secret.map(|_| Vec::new());
    let photos = if cards.is_some() {
        let people: Vec<_> = hits.iter().map(|hit| hit.person_id).collect();
        db::profile_photos::current_many(&req, &people)
            .await
            .map_err(|e| auth.internal(e))?
    } else {
        Default::default()
    };
    for hit in &hits {
        let row = row_of(hit, tr, &req.actor, false);
        if let (Some(secret), Some(cards)) = (secret, cards.as_mut()) {
            let code = crate::check_in::card_code(secret, req.actor.school_id, hit.student_id);
            let photo = photos.get(&hit.person_id).map(|revision| {
                let path = crate::profile_photos::photo_path(
                    &req.actor,
                    crate::profile_photos::Subject::Student(hit.student_id),
                );
                format!("{path}?revision={revision}")
            });
            cards.push(
                directory_print::Card::new(
                    row.name,
                    row.number,
                    super::common::day(hit.date_of_birth, tr),
                    &code,
                    photo,
                    hit.sex.is_female(),
                )
                .map_err(|e| auth.internal(e))?,
            );
        } else {
            rows.push(vec![row.name, row.number, row.status]);
        }
    }
    let filters = vec![
        ("q", q),
        ("status", status.into()),
        ("attention", attention.map_or("", Attention::as_str).into()),
    ];
    let batch = directory_print::Batch {
        kind: if secret.is_some() {
            "student_cards"
        } else {
            "students"
        },
        title_key: if secret.is_some() {
            "attendance-cards-print"
        } else {
            "students-directory-title"
        },
        directory: base_path(&req.actor),
        filters,
        next: next.map(|cursor| cursor.encode()),
        columns: ["ui-col-name", "ui-col-id", "ui-col-status"]
            .map(|key| tr.t(key))
            .to_vec(),
        rows,
        cards,
    };
    directory_print::prepare(req, &auth, batch).await
}
