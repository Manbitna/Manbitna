//! The platform operator console (feature 001 T080, T084 usage page; US7; FR-021, FR-022; web-routes.md
//! "Platform operator console"; research R12).
//!
//! - `GET /ops/`: the schools, from metadata only (status). No school record.
//! - `GET /ops/schools/{id}`: one school's metadata, delivery counts and accesses. Its records open
//!   only through an access (feature 053, `crate::web::ops_access`).
//! - `GET /ops/usage`: the free-tier figures against their daily limits, alerting at 70%.
//! - `POST /ops/sign-out`: ends this session.
//!
//! An operator signs in like everyone, with an email code (`/sign-in`); a signed-in person with no
//! school who is an operator lands here from `/choose`. The console's transaction has no school
//! context at all (`db::operator`).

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
    FirstInvitation, NewFirstInvitation, NewSchool, OperatorSchool, begin_console, schools,
};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::account::{Session, layout_for_account};
use crate::auth::{Token, clear_session_cookie};
use crate::data_view::{DataView, DvColumn, ListDef, ListState, Row};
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
use crate::web::ops_access::AccessPanel;
use crate::nav::NavGroup;
use crate::ui::{Cell, Column, Detail, HeaderAction, NavItem, TableRow};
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
        .route("/ops/push", get(push_page))
        .route("/ops/schools/new", get(new_school).post(create_school))
        .route("/ops/schools/{school_id}", get(school_page))
        .route("/ops/schools/{school_id}/invite", post(resend_first))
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

/// What the console shell shows around every page: the rail, the phone bar and the account dialog.
pub struct ConsoleNav {
    pub brand: String,
    pub person: String,
    pub label: String,
    pub account_label: String,
    pub close_label: String,
    pub signout_label: String,
    pub endorsement: String,
    pub side: Vec<NavGroup>,
    pub bar: Vec<NavItem>,
    /// The actions of the page header.
    pub actions: Vec<HeaderAction>,
}

/// What every console page shares: the base layout and the words of the shell.
pub(crate) struct Shell {
    pub layout: Layout,
    pub tr: Translator,
    pub title: String,
    pub back_href: String,
    pub back_label: String,
    pub nav: ConsoleNav,
}

pub(crate) fn shell(session: &Session, current: &str, title: String) -> Shell {
    let tr = session.translator;
    let item = |id: &str, key: &str, icon: &str, href: &str| NavItem {
        label: tr.t(key),
        href: href.to_string(),
        icon: icon.to_string(),
        badge: String::new(),
        badge_label: String::new(),
        current: id == current,
        badge_src: String::new(),
        slot: String::new(),
    };
    let items = vec![
        item("schools", "ops-nav-schools", "school", "/ops/"),
        item("usage", "ops-nav-usage", "chart-bar", "/ops/usage"),
        item("push", "ops-nav-push", "bell", "/ops/push"),
    ];
    // Phones hide the rail, so the account and its sign-out sit on the bar.
    let mut bar = items.clone();
    bar.push(item("account", "ops-account", "user", "#ops-account"));
    Shell {
        layout: layout_for_account("system", tr, title.clone()),
        tr,
        title,
        back_href: String::new(),
        back_label: tr.t("ops-back"),
        nav: ConsoleNav {
            brand: tr.t("ops-brand"),
            person: tr.t("ops-person"),
            label: tr.t("ops-nav-label"),
            account_label: tr.t("ops-account"),
            close_label: tr.t("action-close"),
            signout_label: tr.t("action-sign-out"),
            endorsement: tr.t("provider-endorsement"),
            side: vec![NavGroup { label: String::new(), items, foot: false }],
            bar,
            actions: Vec::new(),
        },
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
            back_href: String,
            back_label: String,
            nav: ConsoleNav,
            $($field: $ty),*
        }
    };
}

ops_page!(SchoolsPage, "ops/schools.html", { intro: String, list: DataView });
ops_page!(SchoolPage, "ops/school.html", {
    access: AccessPanel, school_id: Uuid,
    details_title: String, details: Vec<Detail>, health_title: String, health: Vec<Detail>, 
    invitation: Option<FirstInvitation>, invitation_details: Vec<Detail>, resend_action: String,
    corrected_email: String, email_error: String, problem: Option<String>,
});
ops_page!(ProvisionPage, "ops/provision.html", {
    values: ProvisionValues, errors: SetupErrors, timezones: Vec<crate::ui_forms::Choice>,
});
ops_page!(UsagePage, "ops/usage.html", { intro: String, alerts: Vec<String>, list: DataView, demo: Option<DemoUsage> });
ops_page!(PushPage, "ops/push.html", {
    intro: String,
    days: i32,
    school_selected: String,
    schools: Vec<(String, String)>,
    kpis: Vec<Detail>,
    reach_title: String,
    reach_columns: Vec<Column>,
    reach_rows: Vec<TableRow>,
    reach_empty: String,
    funnel_title: String,
    funnel_columns: Vec<Column>,
    funnel_rows: Vec<TableRow>,
    funnel_empty: String,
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

const SCHOOLS: ListDef<'static> = ListDef { views: &[], filters: &[], aliases: &[] };
const USAGE: ListDef<'static> = ListDef { views: &[], filters: &[], aliases: &[] };

fn found(text: &str, q: &str) -> bool {
    arabic::normalise(text).contains(&arabic::normalise(q))
}


macro_rules! build {
    ($name:ident, $shell:expr, { $($field:ident : $value:expr),* $(,)? }) => {{
        let s = $shell;
        $name {
            layout: s.layout, tr: s.tr, title: s.title, back_href: s.back_href, back_label: s.back_label, nav: s.nav,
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
    let mut chrome = shell(session, "schools", tr.t("ops-setup-title"));
    chrome.back_href = "/ops/".into();
    let page = build!(ProvisionPage, chrome, {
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
                    AccessPanel::default(),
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
                AccessPanel::default(),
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

pub(crate) fn utc(at: chrono::DateTime<chrono::Utc>, tr: Translator) -> String {
    crate::render::SchoolFormat::console(tr).datetime(at)
}

fn school_name(s: &OperatorSchool) -> String {
    display_name(Some(&s.name_ar), s.name_latin.as_deref())
}

/// Why the database turned a request away: a session that is no longer live is 401 (the web goes to
/// the sign-in page); a live one that is not an operator's, or has no grant for the school, is 403 with
/// the Arabic refusal page.
pub(crate) async fn refused(session: &Session, client: &db::tokio_postgres::Client) -> Problem {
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
        listing::column(tr, "name", "ui-col-name", 30),
        DvColumn { optional: true, ..listing::column(tr, "slug", "ops-school-detail-slug", 16) },
        DvColumn { trail: true, ..listing::column(tr, "status", "ops-school-detail-status", 18) },
    ];
    list.rows = found_schools
        .iter()
        .filter(|s| listing::chosen(ids, s.school_id) && (found(&school_name(s), &state.q) || found(&s.slug, &state.q)))
        .map(|s| {
            let status = status_text(tr, &s.status);
            let href = format!("/ops/schools/{}", s.school_id);
            Row {
                id: s.school_id.to_string(),
                name: school_name(s),
                second: s.slug.clone(),
                cells: vec![Cell::plain(school_name(s)), Cell::ltr_text(s.slug.clone()), Cell::plain(status)],
                href,
                testid: "school-row".into(),
                ..Row::default()
            }
        })
        .collect();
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
    chrome.nav.actions.push(HeaderAction {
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
    let mut table = listing::printed(&list, &state, &SchoolFormat::console(session.translator), "ops_schools", "ops-schools-title", Vec::new(), ids.is_some());
    table.title = directory_print::typed_title(&form);
    // shortcut: a document outside any school is not counted in browser time; a count needs a new SQL function.
    let done = services.pdf.render(&document(&session, table)?).await.map_err(|e| pdf_problem(&session, e))?;
    Ok(pdf::file(done.bytes, "ops_schools"))
}

/// A console document, under the product's mark in place of a school's letterhead (046 FR-028).
fn document(session: &Session, table: directory_print::Table) -> Result<String, Box<Problem>> {
    let tr = session.translator;
    directory_print::product_document(tr, &SchoolFormat::console(tr), table).map_err(|e| Box::new(session.internal(e)))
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
    render_school(&session, &db, id, String::new(), String::new(), problem, AccessPanel::default(), StatusCode::OK).await
}

/// The school page with its access form open: after "send me a code" or a refusal.
pub(crate) async fn school_with_access(
    session: &Session,
    db: &Db,
    id: Uuid,
    panel: AccessPanel,
    status: StatusCode,
) -> Result<Response, Box<Problem>> {
    render_school(session, db, id, String::new(), String::new(), None, panel, status).await
}

#[allow(clippy::too_many_arguments)]
async fn render_school(
    session: &Session,
    db: &Db,
    id: Uuid,
    corrected_email: String,
    email_error: String,
    problem: Option<String>,
    access: AccessPanel,
    status: StatusCode,
) -> Result<Response, Box<Problem>> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(session, &conn).await.into());
    };
    let found = schools(&console.tx, Some(id)).await.map_err(|e| session.internal(e))?;
    let health = db::operator::school_health(&console.tx, id).await.map_err(|e| session.internal(e))?;
    let accesses = db::operator_access::school_accesses(&console.tx, id).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;
    let access = crate::web::ops_access::panel(session, &conn, accesses, id, access).await?;
    let school = found.first().ok_or_else(|| session.problem(ProblemCode::NotFound))?;
    let invitation =
        db::operator::first_invitation(&*conn, &session.token.hash(), id).await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    let detail = |label: &str, value: String, ltr: bool| Detail { label: tr.t(label), value, ltr };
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
    let mut chrome = shell(session, "schools", school_name(school));
    chrome.back_href = "/ops/".into();
    let count = |label: &str, value: i64| detail(label, localise_digits(&value.to_string(), tr.digits), true);
    let page = build!(SchoolPage, chrome, {
        health_title: tr.t("ops-health-title"),
        health: vec![
            count("ops-health-email-sent", health.email_sent),
            count("ops-health-email-failed", health.email_failed),
            count("ops-health-push-sent", health.push_sent),
            count("ops-health-push-failed", health.push_failed),
            count("ops-health-queued", health.queued),
            count("ops-health-stuck", health.stuck),
        ],
        details_title: tr.t("ops-school-about"),
        details: vec![
            detail("ops-school-detail-slug", school.slug.clone(), true),
            detail("ops-school-detail-status", status_text(tr, &school.status), false),
            detail("ops-school-detail-created", SchoolFormat::console(tr).date(school.created_at.date_naive()), false),
        ],
        access: access,
        school_id: id,
        invitation: invitation, invitation_details: invitation_details, resend_action: format!("/ops/schools/{id}/invite"),
        corrected_email: corrected_email, email_error: email_error, problem: problem,
    });
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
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
                    SchoolFormat::console(tr).date(day),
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
                cells: vec![Cell::plain(metric), Cell::plain(day), Cell::ltr_text(value), Cell::ltr_text(num(g.limit)), Cell::plain(percent), Cell::plain(status)],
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
    let mut table = listing::printed(&list, &state, &SchoolFormat::console(session.translator), "ops_usage", "ops-usage-title", Vec::new(), ids.is_some());
    table.title = directory_print::typed_title(&form);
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
                Cell::plain(SchoolFormat::console(tr).date(c.day)),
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

/// Count-only push delivery dashboard (037 FR-034): KPIs, live device reachability and event funnel.
async fn push_page(
    session: Session,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Box<Problem>> {
    let days: i32 = match query.get("days").map(String::as_str) {
        Some("1") => 1,
        Some("30") => 30,
        _ => 7,
    };
    let school_filter = query
        .get("school")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await.into());
    };
    let all_schools = schools(&console.tx, None).await.map_err(|e| session.internal(e))?;
    let summary = db::operator::push_summary(&console.tx, school_filter, days)
        .await
        .map_err(|e| session.internal(e))?;
    let reach = db::operator::push_reachability(&console.tx, school_filter)
        .await
        .map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    let num = |n: i64| localise_digits(&n.to_string(), tr.digits);
    let pct = |part: i64, total: i64| {
        if total <= 0 {
            "—".to_string()
        } else {
            let tenths = (part.saturating_mul(1000)) / total;
            format!("{}%", localise_digits(&format!("{}.{}", tenths / 10, tenths % 10), tr.digits))
        }
    };

    let accepted: i64 = summary.iter().map(|r| r.accepted).sum();
    let failed: i64 = summary.iter().map(|r| r.failed).sum();
    let expired: i64 = summary.iter().map(|r| r.expired).sum();
    let skipped: i64 = summary.iter().map(|r| r.skipped).sum();
    let opened: i64 = summary.iter().map(|r| r.opened).sum();
    let stuck: i64 = reach.first().map_or(0, |r| r.stuck_dispatches);

    let detail = |label: &str, value: String| Detail { label: tr.t(label), value, ltr: true };
    let kpis = vec![
        detail("ops-push-kpi-sent", num(accepted)),
        detail("ops-push-kpi-opened", format!("{} ({})", num(opened), pct(opened, accepted))),
        detail("ops-push-kpi-failed", num(failed)),
        detail("ops-push-kpi-expired", num(expired)),
        detail("ops-push-kpi-skipped", num(skipped)),
        detail("ops-push-kpi-stuck", num(stuck)),
    ];

    let column = |key: &str| Column { label: tr.t(key), ..Column::default() };
    let reach_rows = reach
        .into_iter()
        .map(|r| {
            let role_label = match r.role.as_str() {
                "director" => tr.t("role-director"),
                "administrator" => tr.t("role-administrator"),
                "teacher" => tr.t("role-teacher"),
                "guardian" => tr.t("role-guardian"),
                "finance_officer" => tr.t("role-finance-officer"),
                other => other.to_string(),
            };
            TableRow {
                cells: vec![
                    Cell::plain(role_label),
                    Cell::ltr_text(num(r.active_members)),
                    Cell::ltr_text(format!("{} ({})", num(r.members_with_push), pct(r.members_with_push, r.active_members))),
                    Cell::ltr_text(num(r.fcm_devices)),
                    Cell::ltr_text(num(r.apns_devices)),
                    Cell::ltr_text(num(r.web_push_devices)),
                ],
                ..TableRow::default()
            }
        })
        .collect();

    let funnel_rows = summary
        .into_iter()
        .map(|r| {
            let ev_label = if r.event.is_empty() { "—".to_string() } else { r.event };
            TableRow {
                cells: vec![
                    Cell::ltr_text(ev_label),
                    Cell::ltr_text(r.category),
                    Cell::ltr_text(r.channel),
                    Cell::ltr_text(num(r.accepted)),
                    Cell::ltr_text(format!("{} ({})", num(r.opened), pct(r.opened, r.accepted))),
                    Cell::ltr_text(num(r.failed)),
                    Cell::ltr_text(num(r.expired)),
                    Cell::ltr_text(num(r.skipped)),
                ],
                ..TableRow::default()
            }
        })
        .collect();

    let school_options = all_schools
        .into_iter()
        .map(|s| (s.school_id.to_string(), school_name(&s)))
        .collect();

    let page = build!(PushPage, shell(&session, "push", tr.t("ops-push-title")), {
        intro: tr.t("ops-push-intro"),
        days: days,
        school_selected: school_filter.map(|id| id.to_string()).unwrap_or_default(),
        schools: school_options,
        kpis: kpis,
        reach_title: tr.t("ops-push-reach-title"),
        reach_columns: vec![
            column("ops-push-col-role"),
            column("ops-push-col-members"),
            column("ops-push-col-reachable"),
            column("ops-push-col-fcm"),
            column("ops-push-col-apns"),
            column("ops-push-col-web"),
        ],
        reach_rows: reach_rows,
        reach_empty: tr.t("ops-push-empty"),
        funnel_title: tr.t("ops-push-funnel-title"),
        funnel_columns: vec![
            column("ops-push-col-event"),
            column("ops-push-col-category"),
            column("ops-push-col-channel"),
            column("ops-push-col-sent"),
            column("ops-push-col-opened"),
            column("ops-push-col-failed"),
            column("ops-push-col-expired"),
            column("ops-push-col-skipped"),
        ],
        funnel_rows: funnel_rows,
        funnel_empty: tr.t("ops-push-empty"),
    });
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// Ends this session; the cookie is cleared whether or not it was still live.
async fn sign_out(session: Session, Extension(db): Extension<Db>) -> Result<Response, Box<Problem>> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    db::auth::sign_out(&*conn, &session.token.hash()).await.map_err(|e| session.internal(e))?;
    Ok(no_store(see_other_with_cookie("/sign-in", &clear_session_cookie())))
}
