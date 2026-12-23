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

use std::collections::{BTreeMap, HashMap};

use arabic::digits::localise_digits;
use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Days, NaiveDate};
use db::operator::{
    FirstInvitation, NewFirstInvitation, NewSchool, OperatorSchool, SchoolAccess, begin_console, begin_school_access, schools,
};
use db::persons::{PeopleQuery, list_people_with_facets};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::account::{Session, layout_for_account};
use crate::auth::{Token, clear_session_cookie};
use crate::data_view::{Action as RowAction, DataView, DvColumn, Filter, ListDef, ListState, Row, RowActions};
use crate::pdf::{self, PdfError};
use crate::render::SchoolFormat;
use crate::web::{directory_print, listing};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::quota_date;
use crate::layout::Layout;
use crate::ops::{WINDOW_DAYS, gauges, metric_key};
use crate::page::display_name;
use crate::services::Services;
use crate::ui::{Cell, Column, Detail, HeaderAction, Tab, TableRow};
use crate::web::{no_store, render, see_other_with_cookie};

impl IntoResponse for Box<Problem> {
    fn into_response(self) -> Response {
        (*self).into_response()
    }
}

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/ops", get(to_console))
        .route("/ops/", get(schools_page))
        .route("/ops/print", post(print_schools))
        .route("/ops/usage", get(usage_page))
        .route("/ops/usage/print", post(print_usage))
        .route("/ops/schools/new", get(new_school).post(create_school))
        .route("/ops/schools/{school_id}", get(school_page))
        .route("/ops/schools/{school_id}/invite", post(resend_first))
        .route("/ops/schools/{school_id}/people", get(people_page))
        .route("/ops/schools/{school_id}/people/print", post(print_people))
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

ops_page!(SchoolsPage, "ops/schools.html", { intro: String, list: DataView });
ops_page!(SchoolPage, "ops/school.html", {
    back_label: String, details: Vec<Detail>, records_href: Option<String>, records_label: String, no_grant: String,
    invitation: Option<FirstInvitation>, invitation_details: Vec<Detail>, resend_action: String,
    corrected_email: String, email_error: String, problem: Option<String>,
});
ops_page!(ProvisionPage, "ops/provision.html", {
    values: ProvisionValues, errors: SetupErrors, timezones: Vec<crate::ui_forms::Choice>,
});
ops_page!(PeoplePage, "ops/people.html", { back_href: String, back_label: String, banner: String, list: DataView });
ops_page!(UsagePage, "ops/usage.html", { intro: String, alerts: Vec<String>, list: DataView, demo: Option<DemoUsage> });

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

const SCHOOLS: ListDef<'static> = ListDef { views: &[], filters: &[], sorts: &["default", "name"], aliases: &[] };
const PEOPLE: ListDef<'static> = ListDef { views: &[], filters: &["school"], sorts: &["default", "name"], aliases: &[] };
const USAGE: ListDef<'static> = ListDef { views: &[], filters: &[], sorts: &["default"], aliases: &[] };

fn found(text: &str, q: &str) -> bool {
    arabic::normalise(text).contains(&arabic::normalise(q))
}

fn sort_rows(rows: &mut [Row], state: &ListState) {
    if state.sort == "name" {
        rows.sort_by(|a, b| a.name.cmp(&b.name));
        if state.desc {
            rows.reverse();
        }
    }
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

#[derive(Default)]
struct SetupErrors(BTreeMap<&'static str, String>);

impl SetupErrors {
    fn of(&self, field: &str) -> &str {
        self.0.get(field).map(String::as_str).unwrap_or_default()
    }
}

struct ProvisionValues {
    name_ar: String,
    name_latin: String,
    slug: String,
    timezone: String,
    currency: String,
    director_name_ar: String,
    director_name_latin: String,
    director_email: String,
}

impl Default for ProvisionValues {
    fn default() -> Self {
        Self::of(&Form::parse(b"timezone=Africa%2FAlgiers&currency=DZD"))
    }
}

impl ProvisionValues {
    fn of(form: &Form) -> Self {
        let raw = |name| form.get(name).unwrap_or_default().to_string();
        Self {
            name_ar: raw("name_ar"),
            name_latin: raw("name_latin"),
            slug: raw("slug"),
            timezone: raw("timezone"),
            currency: raw("currency"),
            director_name_ar: raw("director_name_ar"),
            director_name_latin: raw("director_name_latin"),
            director_email: raw("director_email"),
        }
    }

    fn errors(&self, tr: Translator) -> SetupErrors {
        let mut errors = SetupErrors::default();
        for (field, value, required) in [
            ("name_ar", &self.name_ar, true),
            ("name_latin", &self.name_latin, false),
            ("director_name_ar", &self.director_name_ar, true),
            ("director_name_latin", &self.director_name_latin, false),
        ] {
            if required && value.trim().is_empty() {
                errors.0.insert(field, tr.t("validation-required"));
            } else if value.chars().count() > domain::settings::NAME_MAX {
                errors.0.insert(field, tr.t("validation-too-long"));
            }
        }
        let slug = self.slug.as_bytes();
        if !(3..=40).contains(&slug.len())
            || !slug.first().is_some_and(u8::is_ascii_alphanumeric)
            || !slug.last().is_some_and(u8::is_ascii_alphanumeric)
            || !slug.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
            || self.slug.starts_with("xn--")
            || ["demo", "staging", "send", "rsend", "www"].contains(&self.slug.as_str())
        {
            errors.0.insert("slug", tr.t("ops-setup-slug-invalid"));
        }
        if !domain::settings::SUPPORTED_TIMEZONES.contains(&self.timezone.as_str()) {
            errors.0.insert("timezone", tr.t("validation-timezone-unsupported"));
        }
        if self.currency.len() != 3 || !self.currency.bytes().all(|b| b.is_ascii_uppercase()) {
            errors.0.insert("currency", tr.t("validation-currency-invalid"));
        }
        if crate::code::normalise_email(&self.director_email).is_none() {
            errors.0.insert("director_email", tr.t("validation-email-invalid"));
        }
        errors
    }
}

fn provision_page(
    session: &Session,
    values: ProvisionValues,
    errors: SetupErrors,
    status: StatusCode,
) -> Result<Response, Box<Problem>> {
    let tr = session.translator;
    let page = build!(ProvisionPage, shell(session, "schools", tr.t("ops-setup-title")), {
        values: values, errors: errors,
        timezones: domain::settings::SUPPORTED_TIMEZONES.iter().map(|z| crate::ui_forms::Choice::new(*z, *z)).collect(),
    });
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn new_school(session: Session, Extension(db): Extension<Db>) -> Result<Response, Box<Problem>> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await.into());
    };
    console.commit().await.map_err(|e| session.internal(e))?;
    provision_page(&session, ProvisionValues::default(), SetupErrors::default(), StatusCode::OK)
}

fn first_message(
    school_id: Uuid,
    first: &FirstInvitation,
    identity: db::context::SchoolEmailIdentity,
    token: &Token,
    app_origin: &crate::school_host::WebOrigin,
    slug: &str,
    now_ms: u64,
) -> crate::mail::QueuedInvitation {
    let origin = app_origin.for_school(slug);
    crate::mail::QueuedInvitation {
        school_id,
        invitation_id: first.invitation_id,
        to: first.email.clone(),
        content: crate::mail::InvitationContent {
            recipient_name: display_name(Some(&first.name_ar), first.name_latin.as_deref()),
            school: crate::mail::SchoolIdentity {
                name_ar: identity.name_ar,
                name_latin: identity.name_latin,
                palette_id: identity.palette_id,
                logo_url: identity.logo_object_key.map(|key| format!("{}/logos/{key}", origin.trim_end_matches('/'))),
                contact_phone: None,
                contact_email: None,
                contact_address: None,
            },
            role: domain::Role::Director.as_str().to_string(),
            school_install: matches!(app_origin.zone(), Some((_, true))),
            link: format!("{}/i/{}", origin.trim_end_matches('/'), token.encode()),
            expires_in_days: domain::auth::INVITATION_VALIDITY_DAYS,
            lang: "ar".into(),
            digits: "latn".into(),
        },
        not_before_ms: now_ms,
    }
}

async fn create_school(
    session: Session,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    State(config): State<Config>,
    body: Bytes,
) -> Result<Response, Box<Problem>> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await.into());
    };
    console.commit().await.map_err(|e| session.internal(e))?;
    let values = ProvisionValues::of(&Form::parse(&body));
    let mut errors = values.errors(session.translator);
    if !errors.0.is_empty() {
        return provision_page(&session, values, errors, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now_ms = (config.now_ms)();
    let token = Token::generate();
    let email = crate::code::normalise_email(&values.director_email).unwrap_or_default();
    fn optional(s: &str) -> Option<&str> {
        (!s.trim().is_empty()).then_some(s)
    }
    let school = NewSchool {
        id: uuid_v7(now_ms),
        slug: &values.slug,
        name_ar: &values.name_ar,
        name_latin: optional(&values.name_latin),
        timezone: &values.timezone,
        currency: &values.currency,
        director: db::persons::NewPerson {
            id: uuid_v7(now_ms),
            name_ar: Some(&values.director_name_ar),
            name_latin: optional(&values.director_name_latin),
            email: Some(&email),
        },
        membership_id: uuid_v7(now_ms),
        invitation: NewFirstInvitation {
            id: uuid_v7(now_ms),
            token_hash: token.hash(),
            expires_at: domain::auth::invitation_expires_at(
                chrono::DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0)).unwrap_or_default(),
            ),
        },
    };
    if let Err(error) = db::operator::create_school(&*conn, &session.token.hash(), &school).await {
        if let db::Error::Postgres(pg) = &error
            && let Some(error) = pg.as_db_error()
        {
            if error.code().code() == "42501" {
                return Err(refused(&session, &conn).await.into());
            }
            if ["23505", "23514"].contains(&error.code().code())
                && error.constraint().is_some_and(|c| c.contains("slug"))
            {
                errors.0.insert(
                    "slug",
                    session.translator.t(if error.code().code() == "23505" {
                        "ops-setup-slug-taken"
                    } else {
                        "ops-setup-slug-invalid"
                    }),
                );
                return provision_page(&session, values, errors, StatusCode::UNPROCESSABLE_ENTITY);
            }
        }
        return Err(session.internal(error).into());
    }
    let first = db::operator::first_invitation(&*conn, &session.token.hash(), school.id)
        .await
        .map_err(|e| session.internal(e))?
        .ok_or_else(|| session.internal("first invitation missing"))?;
    let identity = db::context::school_email_identity(&*conn, school.slug)
        .await
        .map_err(|e| session.internal(e))?
        .ok_or_else(|| session.internal("school email identity missing"))?;
    let message = first_message(
        school.id,
        &first,
        identity,
        &token,
        &services.settings.app_origin,
        school.slug,
        now_ms,
    );
    drop(conn);
    let failed = first.invitation_id == school.invitation.id
        && crate::jobs::submit_invitation(&db, &services.invitations, message, now_ms).await.is_err();
    Ok(crate::web::see_other(&format!("/ops/schools/{}{}", school.id, if failed { "?mail=failed" } else { "" })))
}

async fn resend_first(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    State(config): State<Config>,
    body: Bytes,
) -> Result<Response, Box<Problem>> {
    let id = school_id(&session, &params)?;
    let form = Form::parse(&body);
    let corrected_email = form.get("director_email").unwrap_or_default().to_string();
    let email = if corrected_email.trim().is_empty() {
        None
    } else {
        match crate::code::normalise_email(&corrected_email) {
            Some(email) => Some(email),
            None => {
                return render_school(
                    &session,
                    &db,
                    id,
                    corrected_email,
                    session.translator.t("validation-email-invalid"),
                    None,
                    StatusCode::UNPROCESSABLE_ENTITY,
                )
                .await;
            }
        }
    };
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await.into());
    };
    let found = schools(&console.tx, Some(id)).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;
    let school = found.first().ok_or_else(|| session.problem(ProblemCode::NotFound))?;
    let mut first = db::operator::first_invitation(&*conn, &session.token.hash(), id)
        .await
        .map_err(|e| session.internal(e))?
        .filter(|i| i.can_resend)
        .ok_or_else(|| session.problem(ProblemCode::Forbidden))?;
    let identity = db::context::school_email_identity(&*conn, &school.slug)
        .await
        .map_err(|e| session.internal(e))?
        .ok_or_else(|| session.internal("school email identity missing"))?;
    let now_ms = (config.now_ms)();
    let token = Token::generate();
    let invitation = NewFirstInvitation {
        id: uuid_v7(now_ms),
        token_hash: token.hash(),
        expires_at: domain::auth::invitation_expires_at(
            chrono::DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0)).unwrap_or_default(),
        ),
    };
    match db::operator::resend_first_invitation(&*conn, &session.token.hash(), id, email.as_deref(), &invitation).await
    {
        Ok(email) => first.email = email,
        Err(db::Error::Postgres(ref e)) if e.code().is_some_and(|c| c.code() == "42501") => {
            return Err(session.problem(ProblemCode::Forbidden).into());
        }
        Err(db::Error::Postgres(ref e)) if e.code().is_some_and(|c| c.code() == "23505") => {
            drop(conn);
            return render_school(
                &session,
                &db,
                id,
                corrected_email,
                session.translator.t("validation-email-taken"),
                None,
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await;
        }
        Err(error) => return Err(session.internal(error).into()),
    }
    first.invitation_id = invitation.id;
    let message =
        first_message(id, &first, identity, &token, &services.settings.app_origin, &school.slug, now_ms);
    drop(conn);
    let failed = crate::jobs::submit_invitation(&db, &services.invitations, message, now_ms).await.is_err();
    Ok(crate::web::see_other(&format!("/ops/schools/{id}{}", if failed { "?mail=failed" } else { "" })))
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

/// Every school of the platform, metadata only: the rows of the state, or of the selection.
async fn school_list(session: &Session, db: &Db, state: &ListState, ids: Option<&[Uuid]>) -> Result<DataView, Box<Problem>> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(session, &conn).await.into());
    };
    let found_schools = schools(&console.tx, None).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    let mut list = listing::empty_list(tr, "ops-schools", tr.t("ops-schools-title"), "/ops/".into(), state, tr.t("ops-schools-empty"));
    list.print = "/ops/print".into();
    list.search = Some((tr.t("ops-schools-search"), state.q.clone()));
    list.columns = vec![
        listing::sortable(listing::column(tr, "name", "ui-col-name", 30), state, "/ops/"),
        DvColumn { optional: true, ..listing::column(tr, "slug", "ops-school-detail-slug", 16) },
        DvColumn { trail: true, ..listing::column(tr, "status", "ops-school-detail-status", 18) },
        DvColumn { optional: true, ..listing::column(tr, "support", "ops-school-detail-support", 34) },
    ];
    list.rows = found_schools
        .iter()
        .filter(|s| listing::chosen(ids, s.school_id) && (found(&school_name(s), &state.q) || found(&s.slug, &state.q)))
        .map(|s| {
            let support = s.support_grant_ends_at.map_or(String::new(), |ends| tr.t_args("ops-support-active", &Args::new().str("time", utc(ends, tr))));
            let status = status_text(tr, &s.status);
            let href = format!("/ops/schools/{}", s.school_id);
            Row {
                id: s.school_id.to_string(),
                name: school_name(s),
                second: [s.slug.clone(), support.clone()].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · "),
                cells: vec![Cell::plain(school_name(s)), Cell::ltr_text(s.slug.clone()), Cell::plain(status), Cell::plain(support)],
                actions: RowActions {
                    button: None,
                    items: s.support_grant_ends_at.map(|_| RowAction::link("users", tr.t("ops-school-records"), format!("{href}/people"))).into_iter().collect(),
                },
                href,
                testid: "school-row".into(),
                ..Row::default()
            }
        })
        .collect();
    sort_rows(&mut list.rows, state);
    Ok(list)
}

async fn schools_page(session: Session, headers: HeaderMap, Query(query): Query<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Box<Problem>> {
    let state = ListState::parse(SCHOOLS, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = school_list(&session, &db, &state, None).await?;
    let tr = session.translator;
    let list = listing::paged(list, &state, &SchoolFormat::console(tr));
    if listing::wants_list(&headers) {
        return Ok(listing::fragment(list, &headers)?);
    }
    let mut chrome = shell(&session, "schools", tr.t("ops-schools-title"));
    chrome.no_actions.push(HeaderAction {
        icon: "plus".into(),
        label: tr.t("ops-setup-title"),
        href: "/ops/schools/new".into(),
    });
    let page = build!(SchoolsPage, chrome, { intro: tr.t("ops-schools-intro"), list: list });
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn print_schools(session: Session, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Box<Problem>> {
    let form = Form::parse(&body);
    let state = ListState::parse(SCHOOLS, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(&form);
    let list = school_list(&session, &db, &state, ids.as_deref()).await?;
    let table = listing::printed(&list, &state, &SchoolFormat::console(session.translator), "ops_schools", "ops-schools-title", Vec::new(), ids.is_some());
    // shortcut: a document outside any school is not counted in browser time; a count needs a new SQL function.
    let done = services.pdf.render(&document(&session, table)?).await.map_err(|e| pdf_problem(&session, e))?;
    Ok(pdf::file(done.bytes, "ops_schools"))
}

/// A console document, under the product's mark in place of a school's letterhead (046 FR-028).
fn document(session: &Session, table: directory_print::Table) -> Result<String, Box<Problem>> {
    let tr = session.translator;
    let fmt = SchoolFormat::console(tr);
    let rtl = tr.lang.dir() == "rtl";
    let palette = &design::PALETTES[0];
    let footer = tr.t_args("pdf-footer", &Args::new().str("name", "Manbitna").str("at", utc(chrono::Utc::now(), tr)));
    let head = directory_print::operator_head(pdf::Head {
        lang: tr.lang.code(),
        dir: tr.lang.dir(),
        start: if rtl { "right" } else { "left" },
        end: if rtl { "left" } else { "right" },
        school: String::new(),
        contact: String::new(),
        logo: String::new(),
        main: palette.light.main,
        second: palette.light.second,
        fonts: pdf::fonts(),
        running_school: String::new(),
        footer: pdf::css_string(&footer),
        page_word: pdf::css_string(&tr.t("pdf-page")),
        digits: if matches!(fmt.digits, arabic::digits::DigitSystem::Latn) { "decimal" } else { "arabic-indic" },
    });
    directory_print::document(head, tr, |n| fmt.digits(n), table).map_err(|e| Box::new(session.internal(e)))
}

fn pdf_problem(session: &Session, error: PdfError) -> Box<Problem> {
    Box::new(match error {
        PdfError::Failed(cause) => session.internal(cause),
        PdfError::Busy => {
            let mut problem = session.problem(ProblemCode::RateLimited).with_page_body("pdf-busy");
            problem.retry_after = Some(10);
            problem
        }
    })
}

fn school_id(session: &Session, params: &HashMap<String, String>) -> Result<Uuid, Box<Problem>> {
    params.get("school_id").and_then(|p| Uuid::parse_str(p).ok())    .ok_or_else(|| Box::new(session.problem(ProblemCode::NotFound)))
}

async fn school_page(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Box<Problem>> {
    let id = school_id(&session, &params)?;
    let problem = query.get("mail").filter(|v| *v == "failed").map(|_| session.translator.t("ops-first-send-failed"));
    render_school(&session, &db, id, String::new(), String::new(), problem, StatusCode::OK).await
}

async fn render_school(
    session: &Session,
    db: &Db,
    id: Uuid,
    corrected_email: String,
    email_error: String,
    problem: Option<String>,
    status: StatusCode,
) -> Result<Response, Box<Problem>> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(session, &conn).await.into());
    };
    let found = schools(&console.tx, Some(id)).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;
    let school = found.first().ok_or_else(|| session.problem(ProblemCode::NotFound))?;
    let invitation =
        db::operator::first_invitation(&*conn, &session.token.hash(), id).await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    let detail = |label: &str, value: String, ltr: bool| Detail { label: tr.t(label), value, ltr };
    let support = match school.support_grant_ends_at {
        Some(ends) => tr.t_args("ops-support-active", &Args::new().str("time", utc(ends, tr))),
        None => tr.t("ops-support-none"),
    };
    let invitation_details = invitation
        .as_ref()
        .map(|i| {
            vec![
                detail("ops-first-email", i.email.clone(), true),
                detail(
                    "ops-first-state",
                    tr.t(match i.state.as_str() {
                        "queued" => "ops-first-queued",
                        "sent" => "ops-first-sent",
                        "accepted" => "invite-status-accepted",
                        "expired" => "invite-status-expired",
                        _ => "invite-status-revoked",
                    }),
                    false,
                ),
            ]
        })
        .unwrap_or_default();
    let page = build!(SchoolPage, shell(session, "schools", school_name(school)), {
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
        invitation: invitation, invitation_details: invitation_details, resend_action: format!("/ops/schools/{id}/invite"),
        corrected_email: corrected_email, email_error: email_error, problem: problem,
    });
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// The people of one school under a support grant: the list, the grant's words, and the access the
/// read opened (audited once per request). Refused, and not audited, without a grant in force.
async fn people_list<'c>(
    session: &Session,
    conn: &'c mut db::tokio_postgres::Client,
    id: Uuid,
    state: &ListState,
    ids: Option<&[Uuid]>,
) -> Result<(SchoolAccess<'c>, DataView), Box<Problem>> {
    let tr = session.translator;
    // The schools this operator may read today, for the filter.
    let Some(console) = begin_console(conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))? else {
        return Err(refused(session, conn).await.into());
    };
    let readable = schools(&console.tx, None).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;
    // One call: one `support.access` audit event for this request.
    let Some(access) = begin_school_access(conn, &session.token.hash(), id, session.request_id).await.map_err(|e| session.internal(e))? else {
        return Err(Box::new(session.problem(ProblemCode::Forbidden)));
    };
    let page = PeopleQuery { limit: directory_print::MAX_ROWS as i64 + 1, ..PeopleQuery::default() };
    let (people, _) = list_people_with_facets(&access.tx, &page).await.map_err(|e| session.internal(e))?;
    let base = format!("/ops/schools/{id}/people");
    let mut list = listing::empty_list(tr, "ops-people", tr.t("ops-people-title"), base.clone(), state, tr.t("ops-people-empty"));
    list.search = Some((tr.t("ops-people-search"), state.q.clone()));
    list.filters = vec![Filter {
        name: "school".into(),
        label: tr.t("ops-nav-schools"),
        choices: readable.iter().filter(|s| s.support_grant_ends_at.is_some()).map(|s| (s.school_id.to_string(), school_name(s))).collect(),
        value: id.to_string(),
        remove_href: base.clone(),
        ..Filter::default()
    }];
    list.columns = vec![
        listing::sortable(listing::column(tr, "name", "ui-col-name", 30), state, &base),
        DvColumn { trail: true, ..listing::column(tr, "roles", "ops-people-roles", 34) },
    ];
    list.rows = people
        .iter()
        .filter(|p| listing::chosen(ids, p.person_id))
        .filter_map(|p| {
            let name = display_name(p.name_ar.as_deref(), p.name_latin.as_deref());
            let roles = p.memberships.iter().map(|m| tr.t(m.role.message_key())).collect::<Vec<_>>().join("، ");
            found(&name, &state.q).then(|| Row {
                id: p.person_id.to_string(),
                name: name.clone(),
                second: roles.clone(),
                cells: vec![Cell::plain(name), Cell::plain(roles)],
                testid: "person-row".into(),
                ..Row::default()
            })
        })
        .collect();
    sort_rows(&mut list.rows, state);
    Ok((access, list))
}

async fn people_page(
    session: Session,
    headers: HeaderMap,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Box<Problem>> {
    let id = school_id(&session, &params)?;
    // The school filter picks another school's own page: one school is ever read at a time.
    if let Some(other) = query.get("school").and_then(|v| Uuid::parse_str(v).ok()).filter(|other| *other != id) {
        return Ok(crate::web::see_other(&format!("/ops/schools/{other}/people")));
    }
    let state = ListState::parse(PEOPLE, query.iter().filter(|(k, _)| *k != "school").map(|(k, v)| (k.as_str(), v.as_str())));
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let (access, list) = people_list(&session, &mut conn, id, &state, None).await?;
    let (purpose, ends_at) = (access.purpose.clone(), access.ends_at);
    access.commit().await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    let list = listing::paged(list, &state, &SchoolFormat::console(tr));
    if listing::wants_list(&headers) {
        return Ok(listing::fragment(list, &headers)?);
    }
    let page = build!(PeoplePage, shell(&session, "schools", tr.t("ops-people-title")), {
        back_href: format!("/ops/schools/{id}"),
        back_label: tr.t("ops-back"),
        banner: tr.t_args("ops-people-banner", &Args::new().str("purpose", purpose).str("time", utc(ends_at, tr))),
        list: list,
    });
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn print_people(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Box<Problem>> {
    let id = school_id(&session, &params)?;
    let form = Form::parse(&body);
    let state = ListState::parse(PEOPLE, form.pairs().filter(|(k, _)| *k != "cursor" && *k != "school"));
    let ids = listing::selection(&form);
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let (access, list) = people_list(&session, &mut conn, id, &state, ids.as_deref()).await?;
    let table = listing::printed(&list, &state, &SchoolFormat::console(session.translator), "ops_people", "ops-people-title", Vec::new(), ids.is_some());
    let done = services.pdf.render(&document(&session, table)?).await.map_err(|e| pdf_problem(&session, e))?;
    // Support access is a read-only transaction: the school's trail holds this print as its `support.access`.
    // shortcut: no `directory.printed` entry and no browser-time count; both need a new SQL function.
    access.commit().await.map_err(|e| session.internal(e))?;
    Ok(pdf::file(done.bytes, "ops_people"))
}

/// The latest figure of each metric as a list, with the alerts above it and the demo's counts.
async fn usage_list(
    session: &Session,
    config: &Config,
    db: &Db,
    state: &ListState,
    ids: Option<&[Uuid]>,
) -> Result<(DataView, Vec<String>, Option<DemoUsage>), Box<Problem>> {
    let today: NaiveDate = quota_date((config.now_ms)());
    let from = today.checked_sub_days(Days::new(WINDOW_DAYS as u64)).unwrap_or(today);
    let to = today.checked_add_days(Days::new(1)).unwrap_or(today);
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(session, &conn).await.into());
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
    let mut list = listing::empty_list(tr, "ops-usage", tr.t("ops-usage-title"), "/ops/usage".into(), state, tr.t("ops-usage-none"));
    list.columns = vec![
        listing::column(tr, "metric", "ops-usage-col-metric", 30),
        listing::column(tr, "day", "ops-usage-col-day", 16),
        DvColumn { trail: true, ..listing::numeric(listing::column(tr, "value", "ops-usage-col-value", 14)) },
        DvColumn { optional: true, ..listing::numeric(listing::column(tr, "limit", "ops-usage-col-limit", 14)) },
        DvColumn { optional: true, ..listing::numeric(listing::column(tr, "percent", "ops-usage-col-percent", 12)) },
        DvColumn { optional: true, ..listing::column(tr, "status", "ops-usage-col-status", 14) },
    ];
    list.rows = gauges
        .iter()
        .enumerate()
        // A metric has no id of its own: its place in the fixed set stands for one.
        .filter_map(|(i, g)| listing::chosen(ids, Uuid::from_u128(i as u128 + 1)).then_some((i, g)))
        .map(|(i, g)| {
            let (day, value, percent, status) = match g.latest {
                Some((day, value)) => (
                    localise_digits(&day.to_string(), tr.digits),
                    num(value),
                    tr.t_args("ops-usage-percent", &Args::new().str("percent", num(g.percent))),
                    tr.t(if g.alert { "ops-usage-alert" } else { "ops-usage-ok" }),
                ),
                None => (String::new(), String::new(), String::new(), tr.t("ops-usage-none")),
            };
            let metric = tr.t(metric_key(g.metric));
            Row {
                id: Uuid::from_u128(i as u128 + 1).to_string(),
                name: metric.clone(),
                second: [day.clone(), percent.clone(), status.clone()].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · "),
                cells: vec![Cell::plain(metric), Cell::ltr_text(day), Cell::ltr_text(value), Cell::ltr_text(num(g.limit)), Cell::plain(percent), Cell::plain(status)],
                testid: "usage-row".into(),
                ..Row::default()
            }
        })
        .collect();
    Ok((list, alerts, demo))
}

async fn usage_page(
    session: Session,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Box<Problem>> {
    let state = ListState::parse(USAGE, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (list, alerts, demo) = usage_list(&session, &config, &db, &state, None).await?;
    let tr = session.translator;
    let list = listing::paged(list, &state, &SchoolFormat::console(tr));
    if listing::wants_list(&headers) {
        return Ok(listing::fragment(list, &headers)?);
    }
    let page = build!(UsagePage, shell(&session, "usage", tr.t("ops-usage-title")), {
        intro: tr.t("ops-usage-intro"),
        alerts: alerts,
        list: list,
        demo: demo,
    });
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn print_usage(
    session: Session,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Box<Problem>> {
    let form = Form::parse(&body);
    let state = ListState::parse(USAGE, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(&form);
    let (list, _, _) = usage_list(&session, &config, &db, &state, ids.as_deref()).await?;
    let table = listing::printed(&list, &state, &SchoolFormat::console(session.translator), "ops_usage", "ops-usage-title", Vec::new(), ids.is_some());
    let done = services.pdf.render(&document(&session, table)?).await.map_err(|e| pdf_problem(&session, e))?;
    Ok(pdf::file(done.bytes, "ops_usage"))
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
async fn sign_out(session: Session, Extension(db): Extension<Db>) -> Result<Response, Box<Problem>> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    db::auth::sign_out(&*conn, &session.token.hash()).await.map_err(|e| session.internal(e))?;
    Ok(no_store(see_other_with_cookie("/sign-in", &clear_session_cookie())))
}
