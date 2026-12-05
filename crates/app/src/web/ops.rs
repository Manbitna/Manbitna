//! The platform operator console (feature 001 T080, T084 usage page; US7; FR-021, FR-022; web-routes.md
//! "Platform operator console"; research R12).
//!
//! - `GET /ops/`: the schools, from metadata only (status, support access in force). No school record.
//! - `GET /ops/schools/{id}`: one school's metadata. Its records open only under an active support
//!   grant.
//! - `GET /ops/schools/{id}/people`: under an active support grant, the school's people (names and
//!   roles, read only, no contact data). Without a grant the answer is 403 and nothing is read. Each
//!   request under a grant writes one `support.access` audit event in that school
//!   (`app.begin_operator_request`); the grant ends by itself at its end time.
//! - `GET /ops/usage`: the free-tier figures against their daily limits, alerting at 70%.
//! - `POST /ops/sign-out`: ends this session.
//!
//! An operator signs in like everyone, with an email code (`/sign-in`); a signed-in person with no
//! school who is an operator lands here from `/choose`. The console and the school access are two
//! separate database entries (`db::operator`): the console's transaction has no school context at all.

use std::collections::HashMap;

use arabic::digits::localise_digits;
use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Days, NaiveDate};
use db::operator::{OperatorSchool, begin_console, begin_school_access, schools};
use db::persons::{PeopleQuery, list_people_with_facets};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::account::{Session, layout_for_account};
use crate::auth::clear_session_cookie;
use crate::http::{Db, Problem, ProblemCode};
use crate::jobs::quota_date;
use crate::layout::Layout;
use crate::ops::{WINDOW_DAYS, gauges, metric_key};
use crate::page::display_name;
use crate::ui::{Cell, Column, Detail, HeaderAction, Tab, TableRow};
use crate::web::{no_store, render, see_other_with_cookie};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/ops", get(to_console))
        .route("/ops/", get(schools_page))
        .route("/ops/usage", get(usage_page))
        .route("/ops/schools/{school_id}", get(school_page))
        .route("/ops/schools/{school_id}/people", get(people_page))
        .route("/ops/sign-out", post(sign_out))
}

async fn to_console() -> Response {
    crate::web::see_other("/ops/")
}

/// Whether the session is an active platform operator's (a signed-in person with no school is sent
/// here from `/choose`). A database failure counts as no.
pub async fn is_operator(db: &Db, token_hash: &[u8]) -> bool {
    match db.lease().await {
        Ok(mut conn) => db::operator::is_operator(&mut conn, token_hash).await.unwrap_or(false),
        Err(_) => false,
    }
}

/// What every console page shares: the base layout and the words of the shell.
struct Shell {
    layout: Layout,
    tr: Translator,
    title: String,
    no_actions: Vec<HeaderAction>,
    nav_label: String,
    tabs: Vec<Tab>,
    signout_label: String,
    endorsement: String,
}

fn shell(session: &Session, current: &str, title: String) -> Shell {
    let tr = session.translator;
    let tab = |id: &str, key: &str, href: &str| Tab {
        label: tr.t(key),
        href: href.to_string(),
        selected: id == current,
        badge: String::new(),
    };
    Shell {
        layout: layout_for_account("system", tr, title.clone()),
        tr,
        title,
        no_actions: Vec::new(),
        nav_label: tr.t("ops-nav-label"),
        tabs: vec![tab("schools", "ops-nav-schools", "/ops/"), tab("usage", "ops-nav-usage", "/ops/usage")],
        signout_label: tr.t("action-sign-out"),
        endorsement: tr.t("provider-endorsement"),
    }
}

macro_rules! ops_page {
    ($name:ident, $path:literal, { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Template)]
        #[template(path = $path)]
        #[allow(dead_code)]
        struct $name {
            layout: Layout,
            tr: Translator,
            title: String,
            no_actions: Vec<HeaderAction>,
            nav_label: String,
            tabs: Vec<Tab>,
            signout_label: String,
            endorsement: String,
            $($field: $ty),*
        }
    };
}

ops_page!(SchoolsPage, "ops/schools.html", { intro: String, empty_text: String, schools: Vec<SchoolRow> });
ops_page!(SchoolPage, "ops/school.html", {
    back_label: String, details: Vec<Detail>, records_href: Option<String>, records_label: String, no_grant: String,
});
ops_page!(PeoplePage, "ops/people.html", {
    back_href: String, back_label: String, banner: String, people: Vec<PersonRow>, empty_text: String,
    count: String, previous: Option<i64>, next: Option<i64>,
});
ops_page!(UsagePage, "ops/usage.html", {
    intro: String, alerts: Vec<String>, caption: String, columns: Vec<Column>, rows: Vec<TableRow>, empty_text: String,
    demo: Option<DemoUsage>,
});

/// The anonymous counts of a demo deployment (feature 010 FR-016): live copies, and copies created,
/// erased and refused per day. `None` in every build without the demo.
pub struct DemoUsage {
    pub title: String,
    pub live: String,
    pub caption: String,
    pub columns: Vec<Column>,
    pub rows: Vec<TableRow>,
    pub empty_text: String,
}

pub struct SchoolRow {
    pub name: String,
    pub secondary: String,
    pub href: String,
    pub chip_kind: String,
    pub chip_label: String,
}

pub struct PersonRow {
    pub name: String,
    pub roles: String,
}

macro_rules! build {
    ($name:ident, $shell:expr, { $($field:ident : $value:expr),* $(,)? }) => {{
        let s = $shell;
        $name {
            layout: s.layout, tr: s.tr, title: s.title, no_actions: s.no_actions, nav_label: s.nav_label,
            tabs: s.tabs, signout_label: s.signout_label, endorsement: s.endorsement,
            $($field: $value),*
        }
    }};
}

fn status_text(tr: Translator, status: &str) -> String {
    tr.t(match status {
        "provisioning" => "ops-status-provisioning",
        "active" => "ops-status-active",
        "suspended" => "ops-status-suspended",
        _ => "ops-status-closed",
    })
}

fn utc(at: chrono::DateTime<chrono::Utc>, tr: Translator) -> String {
    localise_digits(&at.format("%Y-%m-%d %H:%M UTC").to_string(), tr.digits)
}

fn school_name(s: &OperatorSchool) -> String {
    display_name(Some(&s.name_ar), s.name_latin.as_deref())
}

/// Why the database turned a request away: a session that is no longer live is 401 (the web goes to
/// the sign-in page); a live one that is not an operator's, or has no grant for the school, is 403 with
/// the Arabic refusal page.
async fn refused(session: &Session, client: &db::tokio_postgres::Client) -> Problem {
    match db::account::my_account(client, &session.token.hash()).await {
        Ok(None) => session.problem(ProblemCode::Unauthenticated),
        _ => session.problem(ProblemCode::Forbidden),
    }
}

async fn schools_page(session: Session, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) = begin_console(&mut conn, &session.token.hash(), session.request_id)
        .await
        .map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await);
    };
    let list = schools(&console.tx, None).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    let rows = list
        .iter()
        .map(|s| {
            let (chip_kind, chip_label) = match s.support_grant_ends_at {
                Some(ends) => (
                    "present".to_string(),
                    tr.t_args("ops-support-active", &Args::new().str("time", utc(ends, tr))),
                ),
                None => (String::new(), String::new()),
            };
            SchoolRow {
                name: school_name(s),
                secondary: format!("{} · {}", status_text(tr, &s.status), s.slug),
                href: format!("/ops/schools/{}", s.school_id),
                chip_kind,
                chip_label,
            }
        })
        .collect();
    let page = build!(SchoolsPage, shell(&session, "schools", tr.t("ops-schools-title")), {
        intro: tr.t("ops-schools-intro"),
        empty_text: tr.t("ops-schools-empty"),
        schools: rows,
    });
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

fn school_id(session: &Session, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params
        .get("school_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| session.problem(ProblemCode::NotFound))
}

async fn school_page(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = school_id(&session, &params)?;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) = begin_console(&mut conn, &session.token.hash(), session.request_id)
        .await
        .map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await);
    };
    let found = schools(&console.tx, Some(id)).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;
    let school = found.first().ok_or_else(|| session.problem(ProblemCode::NotFound))?;

    let tr = session.translator;
    let detail = |label: &str, value: String, ltr: bool| Detail { label: tr.t(label), value, ltr };
    let support = match school.support_grant_ends_at {
        Some(ends) => tr.t_args("ops-support-active", &Args::new().str("time", utc(ends, tr))),
        None => tr.t("ops-support-none"),
    };
    let page = build!(SchoolPage, shell(&session, "schools", school_name(school)), {
        back_label: tr.t("ops-back"),
        details: vec![
            detail("ops-school-detail-slug", school.slug.clone(), true),
            detail("ops-school-detail-status", status_text(tr, &school.status), false),
            detail("ops-school-detail-created", localise_digits(&school.created_at.format("%Y-%m-%d").to_string(), tr.digits), true),
            detail("ops-school-detail-support", support, false),
        ],
        records_href: school.support_grant_ends_at.map(|_| format!("/ops/schools/{}/people", school.school_id)),
        records_label: tr.t("ops-school-records"),
        no_grant: tr.t("ops-school-no-grant"),
    });
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

async fn people_page(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = school_id(&session, &params)?;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    // One call: one `support.access` audit event for this request. Refused (and not audited) without a
    // grant in force.
    let Some(access) = begin_school_access(&mut conn, &session.token.hash(), id, session.request_id)
        .await
        .map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await);
    };
    const LIMIT: i64 = 50;
    let offset = query
        .get("offset")
        .map(|v| v.parse::<u32>())
        .transpose()
        .map_err(|_| session.problem(ProblemCode::ValidationFailed))?
        .map_or(0, i64::from);
    let page = PeopleQuery { limit: LIMIT, offset, ..PeopleQuery::default() };
    let (people, facets) = list_people_with_facets(&access.tx, &page).await.map_err(|e| session.internal(e))?;
    let (purpose, ends_at) = (access.purpose.clone(), access.ends_at);
    access.commit().await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    if offset > 0 && people.is_empty() {
        let last = (facets.all.saturating_sub(1) / LIMIT) * LIMIT;
        return Ok(no_store(crate::web::see_other(&format!("/ops/schools/{id}/people?offset={last}"))));
    }
    let count = tr.t_args(
        "ops-people-range",
        &Args::new().num("first", offset + 1).num("last", offset + people.len() as i64).num("total", facets.all),
    );
    let rows = people
        .iter()
        .map(|p| PersonRow {
            name: display_name(p.name_ar.as_deref(), p.name_latin.as_deref()),
            roles: p.memberships.iter().map(|m| tr.t(m.role.message_key())).collect::<Vec<_>>().join("، "),
        })
        .collect();
    let page = build!(PeoplePage, shell(&session, "schools", tr.t("ops-people-title")), {
        back_href: format!("/ops/schools/{id}"),
        back_label: tr.t("ops-back"),
        banner: tr.t_args(
            "ops-people-banner",
            &Args::new().str("purpose", purpose).str("time", utc(ends_at, tr)),
        ),
        people: rows,
        empty_text: tr.t("ops-people-empty"),
        count: count,
        previous: (offset > 0).then(|| (offset - LIMIT).max(0)),
        next: (offset + LIMIT < facets.all).then_some(offset + LIMIT),
    });
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

async fn usage_page(
    session: Session,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let today: NaiveDate = quota_date((config.now_ms)());
    let from = today.checked_sub_days(Days::new(WINDOW_DAYS as u64)).unwrap_or(today);
    let to = today.checked_add_days(Days::new(1)).unwrap_or(today);
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) = begin_console(&mut conn, &session.token.hash(), session.request_id)
        .await
        .map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await);
    };
    let figures = db::usage::usage_summary(&console.tx, from, to).await.map_err(|e| session.internal(e))?;
    #[cfg(feature = "demo")]
    let demo_counts = db::demo::counts(&console.tx, from, to).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    #[cfg(feature = "demo")]
    let demo = Some(demo_usage(tr, &demo_counts));
    #[cfg(not(feature = "demo"))]
    let demo = None;
    let num = |n: i64| localise_digits(&n.to_string(), tr.digits);
    let gauges = gauges(&figures);
    let alerts = gauges
        .iter()
        .filter(|g| g.alert)
        .map(|g| {
            tr.t_args(
                "ops-usage-alert-banner",
                &Args::new().str("metric", tr.t(metric_key(g.metric))).str("percent", num(g.percent)),
            )
        })
        .collect();
    let rows = gauges
        .iter()
        .map(|g| {
            let (day, value, percent, status) = match g.latest {
                Some((day, value)) => (
                    localise_digits(&day.to_string(), tr.digits),
                    num(value),
                    tr.t_args("ops-usage-percent", &Args::new().str("percent", num(g.percent))),
                    tr.t(if g.alert { "ops-usage-alert" } else { "ops-usage-ok" }),
                ),
                None => (String::new(), String::new(), String::new(), tr.t("ops-usage-none")),
            };
            TableRow {
                cells: vec![
                    Cell::plain(tr.t(metric_key(g.metric))),
                    Cell::ltr_text(day),
                    Cell::ltr_text(value),
                    Cell::ltr_text(num(g.limit)),
                    Cell::plain(percent),
                    Cell::plain(status),
                ],
                ..TableRow::default()
            }
        })
        .collect();
    let column = |key: &str| Column { label: tr.t(key), ..Column::default() };
    let page = build!(UsagePage, shell(&session, "usage", tr.t("ops-usage-title")), {
        intro: tr.t("ops-usage-intro"),
        alerts: alerts,
        caption: tr.t("ops-usage-title"),
        columns: vec![
            column("ops-usage-col-metric"),
            column("ops-usage-col-day"),
            column("ops-usage-col-value"),
            column("ops-usage-col-limit"),
            column("ops-usage-col-percent"),
            column("ops-usage-col-status"),
        ],
        rows: rows,
        empty_text: tr.t("ops-usage-none"),
        demo: demo,
    });
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

/// The demo's anonymous counts as the operator reads them: how many copies are alive now, and the
/// day-by-day creations, erasures and refusals (busy, and the per-address limit). Nothing about a visitor.
#[cfg(feature = "demo")]
fn demo_usage(tr: Translator, counts: &[db::demo::DailyCount]) -> DemoUsage {
    let num = |n: i64| localise_digits(&n.to_string(), tr.digits);
    let live = counts.first().map_or(0, |c| c.live_copies);
    let cell = |n: i32| Cell::ltr_text(num(i64::from(n)));
    let rows = counts
        .iter()
        .rev()
        .map(|c| TableRow {
            cells: vec![
                Cell::ltr_text(localise_digits(&c.day.to_string(), tr.digits)),
                cell(c.created),
                cell(c.erased),
                cell(c.busy),
                cell(c.limited),
            ],
            ..TableRow::default()
        })
        .collect();
    let column = |key: &str| Column { label: tr.t(key), ..Column::default() };
    DemoUsage {
        title: tr.t("ops-demo-title"),
        live: tr.t_args("ops-demo-live", &Args::new().str("count", num(live))),
        caption: tr.t("ops-demo-title"),
        columns: vec![
            column("ops-usage-col-day"),
            column("ops-demo-col-created"),
            column("ops-demo-col-erased"),
            column("ops-demo-col-busy"),
            column("ops-demo-col-limited"),
        ],
        rows,
        empty_text: tr.t("ops-demo-none"),
    }
}

/// Ends this session; the cookie is cleared whether or not it was still live.
async fn sign_out(session: Session, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    db::auth::sign_out(&*conn, &session.token.hash()).await.map_err(|e| session.internal(e))?;
    Ok(no_store(see_other_with_cookie("/sign-in", &clear_session_cookie())))
}
