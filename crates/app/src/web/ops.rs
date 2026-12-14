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
use arabic::normalise::normalise;
use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Days, NaiveDate};
use db::operator::{
    FirstInvitation, NewFirstInvitation, NewSchool, OperatorSchool, begin_console, begin_school_access, schools,
};
use db::persons::{PeopleQuery, list_people_with_facets};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::account::{Session, layout_for_account};
use crate::auth::{Token, clear_session_cookie};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::quota_date;
use crate::layout::Layout;
use crate::ops::{WINDOW_DAYS, gauges, metric_key};
use crate::page::display_name;
use crate::services::Services;
use crate::ui::{Cell, Column, Detail, HeaderAction, Tab, TableRow};
use crate::ui_forms::Choice;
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
        .route("/ops/usage", get(usage_page))
        .route("/ops/schools/new", get(new_school).post(create_school))
        .route("/ops/schools/{school_id}", get(school_page))
        .route("/ops/schools/{school_id}/invite", post(resend_first))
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

ops_page!(SchoolsPage, "ops/schools.html", {
    query: String, filter: String, filters: Vec<Choice>, filtered: bool, schools: Vec<SchoolRow>,
});
ops_page!(SchoolPage, "ops/school.html", {
    back_label: String, details: Vec<Detail>, records_href: Option<String>, records_label: String, no_grant: String,
    invitation: Option<FirstInvitation>, invitation_details: Vec<Detail>, resend_action: String,
    corrected_email: String, email_error: String, problem: Option<String>,
});
ops_page!(ProvisionPage, "ops/provision.html", {
    values: ProvisionValues, errors: SetupErrors, timezones: Vec<crate::ui_forms::Choice>,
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
    pub name_latin: Option<String>,
    pub slug: String,
    pub href: String,
    pub status_kind: &'static str,
    pub status_label: String,
    pub support_label: Option<String>,
    pub sign_in: Option<String>,
    pub provisioning: bool,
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
    Ok(no_store(render(status, &page, &axum::http::HeaderMap::new())?))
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

const SCHOOL_STATES: [&str; 4] = ["provisioning", "active", "suspended", "closed"];

fn accessible_support(school: &OperatorSchool) -> Option<chrono::DateTime<chrono::Utc>> {
    school.support_grant_ends_at.filter(|_| school.status != "closed")
}

async fn schools_page(
    session: Session,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Response, Box<Problem>> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await.into());
    };
    let list = schools(&console.tx, None).await.map_err(|e| session.internal(e))?;
    console.commit().await.map_err(|e| session.internal(e))?;

    let tr = session.translator;
    let query: String = params.get("q").map_or("", String::as_str).trim().chars().take(200).collect();
    let needle = normalise(&query);
    let filter = params
        .get("filter")
        .map(String::as_str)
        .filter(|f| *f == "support" || SCHOOL_STATES.contains(f))
        .unwrap_or_default();
    let filters = std::iter::once(Choice::new("", tr.t("ops-filter-all")))
        .chain(SCHOOL_STATES.map(|state| Choice::new(state, status_text(tr, state))))
        .chain(std::iter::once(Choice::new("support", tr.t("ops-filter-support"))))
        .collect();
    let school_origin = services
        .as_ref()
        .map(|services| &services.settings.app_origin)
        .filter(|origin| matches!(origin.zone(), Some((_, true))));
    let rows = list
        .iter()
        .filter(|s| match filter {
            "" => true,
            "support" => accessible_support(s).is_some(),
            state => s.status == state,
        })
        .filter(|s| {
            needle.is_empty()
                || s.slug.contains(&needle)
                || normalise(&s.name_ar).contains(&needle)
                || s.name_latin.as_ref().is_some_and(|name| normalise(name).contains(&needle))
        })
        .map(|s| SchoolRow {
            name: school_name(s),
            name_latin: s.name_latin.clone(),
            slug: s.slug.clone(),
            href: format!("/ops/schools/{}", s.school_id),
            status_kind: match s.status.as_str() {
                "active" => "present",
                "provisioning" => "late",
                "suspended" => "absent",
                _ => "neutral",
            },
            status_label: status_text(tr, &s.status),
            support_label: accessible_support(s)
                .map(|ends| tr.t_args("ops-support-active", &Args::new().str("time", utc(ends, tr)))),
            sign_in: school_origin
                .filter(|_| s.status == "active")
                .map(|origin| format!("{}/sign-in", origin.for_school(&s.slug))),
            provisioning: s.status == "provisioning",
        })
        .collect();
    let mut chrome = shell(&session, "schools", tr.t("ops-schools-title"));
    chrome.no_actions.push(HeaderAction {
        icon: "plus".into(),
        label: tr.t("ops-setup-title"),
        href: "/ops/schools/new".into(),
    });
    let page = build!(SchoolsPage, chrome, {
        filtered: !query.is_empty() || !filter.is_empty(),
        query: query, filter: filter.to_owned(), filters: filters, schools: rows,
    });
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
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
    let support = match accessible_support(school) {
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
        records_href: accessible_support(school).map(|_| format!("/ops/schools/{}/people", school.school_id)),
        records_label: tr.t("ops-school-records"),
        no_grant: tr.t("ops-school-no-grant"),
        invitation: invitation, invitation_details: invitation_details, resend_action: format!("/ops/schools/{id}/invite"),
        corrected_email: corrected_email, email_error: email_error, problem: problem,
    });
    Ok(no_store(render(status, &page, &axum::http::HeaderMap::new())?))
}

async fn people_page(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Box<Problem>> {
    let id = school_id(&session, &params)?;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    // One call: one `support.access` audit event for this request. Refused (and not audited) without a
    // grant in force.
    let Some(access) = begin_school_access(&mut conn, &session.token.hash(), id, session.request_id)
        .await
        .map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await.into());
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
    let school = db::settings::current(&access.tx).await.map_err(|e| session.internal(e))?;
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
    let title = tr.t_args(
        "ops-people-title",
        &Args::new().str("school", display_name(Some(&school.name_ar), school.name_latin.as_deref())),
    );
    let page = build!(PeoplePage, shell(&session, "schools", title), {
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
) -> Result<Response, Box<Problem>> {
    let today: NaiveDate = quota_date((config.now_ms)());
    let from = today.checked_sub_days(Days::new(WINDOW_DAYS as u64)).unwrap_or(today);
    let to = today.checked_add_days(Days::new(1)).unwrap_or(today);
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let Some(console) =
        begin_console(&mut conn, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(&session, &conn).await.into());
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
async fn sign_out(session: Session, Extension(db): Extension<Db>) -> Result<Response, Box<Problem>> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    db::auth::sign_out(&*conn, &session.token.hash()).await.map_err(|e| session.internal(e))?;
    Ok(no_store(see_other_with_cookie("/sign-in", &clear_session_cookie())))
}
