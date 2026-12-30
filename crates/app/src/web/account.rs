//! The account page (feature 001 T072; FR-010; feature 009 T073 web half, FR-019; web-routes.md
//! "Signed-in, any context").
//!
//! - `GET /account`: the email, the language and appearance preferences, and the live sessions
//!   (device, last use).
//! - `POST /account/preferences`: saves the language (`""` returns to the school's default) and the
//!   appearance (`system`, `light`, `dark`). The same rules as `PATCH /me`
//!   ([`crate::account::Preferences`]); the language must be one a school of the person enables.
//!   `data-theme` of every page is set from the saved appearance.
//! - `POST /account/sign-out-all`: ends every session of the account on every device and clears
//!   this browser's cookie.
//!
//! The page belongs to the account, not to a school, so it takes a [`Session`] and wears ink and the
//! person's own language; the person's appearance applies.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use db::account::{Account, PreferencesError, SessionInfo};
use db::mcp::McpTokenInfo;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::account::{Preferences, Session, layout_for_account, sign_out_all, translator_for_account};
use crate::auth::{Token, clear_session_cookie};
use crate::data_view::{Action as RowAction, DataView, DvColumn, ListDef, ListState, Part, Row, RowActions};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::pdf::{self, PdfError};
use crate::page::{Shell, layout_for_actor, translator_for_actor};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::ui_forms::Choice;
use crate::web::{directory_print, listing, no_store, render, see_other, see_other_with_cookie};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/account", get(page))
        .route("/account/print", post(print))
        .route("/account/preferences", post(save_preferences))
        .route("/account/sign-out-all", post(sign_out_everywhere))
        .route("/account/mcp-tokens", post(create_mcp_token_web))
        .route("/account/mcp-tokens/{tokenId}/revoke", post(revoke_mcp_token_web))
}

const DEF: ListDef = ListDef { views: &[], filters: &[], aliases: &[] };

#[derive(Template)]
#[template(path = "account/sessions.html")]
#[allow(dead_code)]
struct AccountPage {
    layout: Layout,
    p: AccountData,
}

#[derive(Template)]
#[template(path = "account/school.html")]
struct SchoolAccountPage {
    layout: Layout,
    shell: Shell,
    p: AccountData,
}

#[allow(dead_code)]
struct AccountData {
    install: bool,
    stores: crate::layout::StoreListings,
    appearance_saved: String,
    school: Option<(Layout, Shell)>,
    notification_links: Vec<(String, String)>,
    install_school: Option<String>,
    tr: Translator,
    title: String,
    back_href: String,
    back_label: String,
    no_actions: Vec<HeaderAction>,
    notice: Option<String>,
    problem: Option<String>,
    close_label: String,
    email_label: String,
    email: String,
    preferences_title: String,
    preferences_action: String,
    language_legend: String,
    languages: Vec<Choice>,
    language: String,
    language_error: String,
    appearance_legend: String,
    appearances: Vec<Choice>,
    appearance: String,
    appearance_error: String,
    save_label: String,
    sessions_title: String,
    sessions_count: String,
    list: DataView,
    sign_out_all_label: String,
    sign_out_all_title: String,
    sign_out_all_body: String,
    sign_out_all_action: String,
    cancel_label: String,
    mcp_director_memberships: Vec<Choice>,
    has_mcp: bool,
    mcp_title: String,
    mcp_help: String,
    mcp_school_label: String,
    mcp_label_label: String,
    mcp_label_placeholder: String,
    mcp_expiry_label: String,
    mcp_create_label: String,
    mcp_created_notice: String,
    created_mcp_token: Option<String>,
}

/// What the page shows besides the account itself: a notice or the errors of a refused save.
#[derive(Default)]
struct Shown {
    notice: Option<String>,
    language_error: String,
    appearance_error: String,
    problem: Option<String>,
    created_mcp_token: Option<String>,
    /// The values the person submitted, kept in the form when the save was refused.
    language: Option<String>,
    appearance: Option<String>,
}

fn client_label(tr: Translator, s: &SessionInfo) -> String {
    let label = if s.client == "android" {
        tr.t("account-session-client-android")
    } else if s.client == "ios" {
        tr.t("account-session-client-ios")
    } else if s.client == "mcp" {
        let base = tr.t("account-session-client-mcp");
        match s.device_label.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
            Some(name) => format!("{base} · {name}"),
            None => base,
        }
    } else {
        let label = super::browser_label(s.device_label.as_deref().unwrap_or_default());
        if label == "web" { tr.t("account-session-client-web") } else { label }
    };
    label
}

/// The sessions and, for who holds or may make one, the access tokens. A token's value and hash are
/// not read at all, so neither the page nor its document can show them.
fn account_list(tr: Translator, fmt: &SchoolFormat, sessions: &[SessionInfo], tokens: &[McpTokenInfo], with_tokens: bool, ids: Option<&[Uuid]>) -> DataView {
    let state = ListState::parse(DEF, std::iter::empty());
    let mut list = listing::empty_list(tr, "account", tr.t("account-sessions-title"), "/account".into(), &state, tr.t("ui-empty-cell"));
    list.heading = tr.t("account-sessions-title");
    list.columns = vec![
        listing::column(tr, "name", "ui-col-name", 44),
        listing::column(tr, "seen", "account-session-last-seen", 30),
        DvColumn { trail: true, ..listing::column(tr, "status", "ui-col-status", 16) },
    ];
    for s in sessions.iter().filter(|s| listing::chosen(ids, s.session_id)) {
        let (label, seen) = (client_label(tr, s), fmt.datetime(s.last_seen_at));
        list.rows.push(Row {
            id: s.session_id.to_string(),
            name: label.clone(),
            second: seen.clone(),
            cells: vec![Cell::plain(label), Cell::plain(seen), if s.is_current { Cell::chip("present", tr.t("account-session-current")) } else { Cell::plain(String::new()) }],
            testid: "session".into(),
            data_state: if s.is_current { "current".into() } else { "other".into() },
            ..Row::default()
        });
    }
    if with_tokens {
        let rows = tokens
            .iter()
            .filter(|t| listing::chosen(ids, t.id))
            .map(|t| {
                let expires = fmt.date(fmt.local_date(t.expires_at));
                Row {
                    id: t.id.to_string(),
                    name: t.label.clone(),
                    second: format!("{expires} · {}", t.school_name_ar),
                    cells: vec![Cell::plain(t.label.clone()), Cell::plain(t.school_name_ar.clone()), Cell::plain(expires), Cell::plain(fmt.datetime(t.last_seen_at))],
                    actions: RowActions {
                        button: None,
                        items: vec![RowAction { post: format!("/account/mcp-tokens/{}/revoke", t.id), danger: true, ..RowAction::link("circle-minus", tr.t("account-mcp-revoke"), String::new()) }],
                    },
                    testid: "mcp-token".into(),
                    ..Row::default()
                }
            })
            .collect();
        list.more = vec![Part {
            heading: tr.t("account-mcp-title"),
            columns: vec![
                listing::column(tr, "token", "account-mcp-label", 26),
                listing::column(tr, "school", "account-mcp-school", 24),
                listing::column(tr, "expires", "account-mcp-expires", 18),
                DvColumn { optional: true, ..listing::column(tr, "used", "account-session-last-seen", 22) },
            ],
            rows,
            empty: tr.t("account-mcp-empty"),
        }];
    }
    listing::paged(list, &state, fmt)
}

/// The account belongs to no school: its document wears the product's mark and, with no school to
/// hold it, writes no audit entry.
async fn print(session: Session, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let hash = session.token.hash();
    let Some(account) = db::account::my_account(&*conn, &hash).await.map_err(|e| session.internal(e))? else {
        return Err(session.problem(ProblemCode::Unauthenticated));
    };
    let sessions = db::account::my_sessions(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    let tokens = db::mcp::list_tokens(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    let mut memberships = db::context::my_memberships(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    if let Some(host) = &session.school_host { memberships.retain(|m| host.includes(m)); }
    let actor = first_actor(&mut conn, &session, &memberships).await?;
    drop(conn);
    let tr = translator_for_account(account.preferred_language.as_deref(), session.translator);
    let form = Form::parse(&body);
    let ids = listing::selection(&form);
    let fmt = actor.map_or_else(|| SchoolFormat::console(tr), |actor| SchoolFormat::new(&actor.school, tr));
    let list = account_list(tr, &fmt, &sessions, &tokens, !tokens.is_empty(), ids.as_deref());
    let mut table = listing::printed(&list, &ListState::parse(DEF, std::iter::empty()), &fmt, "account_sessions", "account-title", Vec::new(), ids.is_some());
    table.title = directory_print::typed_title(&form);
    let html = directory_print::product_document(tr, &fmt, table).map_err(|e| session.internal(e))?;
    // shortcut: a document outside any school is not counted in browser time; a count needs a new SQL function.
    match services.pdf.render(&html).await {
        Ok(done) => Ok(pdf::file(done.bytes, "account")),
        Err(PdfError::Failed(cause)) => Err(session.internal(cause)),
        Err(PdfError::Busy) => {
            let mut problem = session.problem(ProblemCode::RateLimited).with_page_body("pdf-busy");
            problem.retry_after = Some(10);
            Err(problem)
        }
    }
}

fn language_choices(tr: Translator, account: &Account) -> Vec<Choice> {
    let mut choices = vec![Choice::new("", tr.t("language-default"))];
    for (code, key) in [("ar", "language-ar"), ("fr", "language-fr"), ("en", "language-en")] {
        if account.available_languages.iter().any(|l| l == code) {
            choices.push(Choice::new(code, tr.t(key)));
        }
    }
    choices
}

fn appearance_choices(tr: Translator) -> Vec<Choice> {
    vec![
        Choice::new("system", tr.t("appearance-system")),
        Choice::new("light", tr.t("appearance-light")),
        Choice::new("dark", tr.t("appearance-dark")),
    ]
}

/// The person in the first role they hold here: times on the page follow that school's clock and
/// digits (015 FR-043). Only an account with no school reads them as the console does.
async fn first_actor(conn: &mut db::tokio_postgres::Client, session: &Session, memberships: &[db::context::MembershipChoice]) -> Result<Option<db::context::Actor>, Problem> {
    let Some(id) = memberships.iter().find_map(|m| m.membership_id) else { return Ok(None) };
    match db::context::begin_request_diagnosed(conn, &session.token.hash(), id, session.request_id, None).await.map_err(|e| session.internal(e))? {
        db::context::Entry::Ready(request) => {
            let actor = request.actor.clone();
            request.commit().await.map_err(|e| session.internal(e))?;
            Ok(Some(actor))
        }
        _ => Ok(None),
    }
}

async fn build(
    session: &Session,
    db: &Db,
    shown: Shown,
) -> Result<(AccountData, Option<Account>), Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let hash = session.token.hash();
    let Some(account) = db::account::my_account(&*conn, &hash).await.map_err(|e| session.internal(e))? else {
        return Err(session.problem(ProblemCode::Unauthenticated));
    };
    let sessions = db::account::my_sessions(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    let mut memberships = db::context::my_memberships(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    let all_memberships = memberships.clone();
    if let Some(host) = &session.school_host { memberships.retain(|m| host.includes(m)); }
    let mcp_tokens = db::mcp::list_tokens(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    let actor = first_actor(&mut conn, session, &memberships).await?;
    drop(conn);
    let fmt_school = actor.as_ref().map(|actor| actor.school.clone());
    // Only a school's own address gives the page that school's shell.
    let actor = actor.filter(|_| session.school_host.is_some());

    let tr = actor.as_ref().map_or_else(|| translator_for_account(account.preferred_language.as_deref(), session.translator), translator_for_actor);
    let fmt = fmt_school.as_ref().map_or_else(|| SchoolFormat::console(tr), |school| SchoolFormat::new(school, tr));
    let school = actor.as_ref().map(|actor| {
        let shell = Shell::new(actor, tr, &all_memberships, session.school_host.as_ref()).at("/account");
        (layout_for_actor(actor, tr, tr.t("account-title")), shell)
    });
    let outer = school.as_ref().map_or_else(|| layout_for_account(&account.appearance, tr, tr.t("account-title")), |(layout, _)| layout.clone());
    let back_href = if school.is_some() { String::new() } else { "/choose".to_string() };
    let language = shown.language.clone().unwrap_or_else(|| account.preferred_language.clone().unwrap_or_default());
    let appearance = shown.appearance.clone().unwrap_or_else(|| account.appearance.clone());
    let count = i64::try_from(sessions.len()).unwrap_or(0);
    let director_memberships: Vec<Choice> = memberships
        .iter()
        .filter(|m| m.role.as_deref() == Some("director"))
        .filter_map(|m| {
            let id = m.membership_id?;
            let school = m.school_name_ar.clone().or_else(|| m.school_slug.clone()).unwrap_or_default();
            Some(Choice::new(id.to_string(), school))
        })
        .collect();
    let has_mcp = !director_memberships.is_empty() || !mcp_tokens.is_empty();
    let notification_links = memberships.iter().filter_map(|membership| {
        let slug = membership.school_slug.as_deref()?;
        let role = membership.role.as_deref().and_then(domain::Role::parse)?;
        membership.membership_id?;
        let label = format!(
            "{} · {}",
            membership.school_name_ar.as_deref().unwrap_or(slug),
            tr.t(role.message_key()),
        );
        let href = crate::school_host::school_path(slug, format_args!("/{}/notifications/preferences", role.as_str()));
        Some((href, label))
    }).collect();
    let page = AccountData {
        install: outer.school_install(),
        appearance_saved: account.appearance.clone(),
        stores: outer.stores(),
        school,
        notification_links,
        // Session has already verified a current membership on this host.
        install_school: session.school_host.as_ref().and_then(|host| host.branding()).map(|s| s.name_ar.clone()),
        title: tr.t("account-title"),
        back_href,
        back_label: tr.t("action-back"),
        no_actions: Vec::new(),
        notice: shown.notice.as_deref().map(|key| tr.t(key)),
        problem: shown.problem.clone(),
        close_label: tr.t("action-close"),
        email_label: tr.t("account-email"),
        email: account.email.clone(),
        preferences_title: tr.t("account-preferences-title"),
        preferences_action: "/account/preferences".to_string(),
        language_legend: tr.t("account-language"),
        languages: language_choices(tr, &account),
        language,
        language_error: shown.language_error,
        appearance_legend: tr.t("account-appearance"),
        appearances: appearance_choices(tr),
        appearance,
        appearance_error: shown.appearance_error,
        save_label: tr.t("action-save"),
        sessions_title: tr.t("account-sessions-title"),
        sessions_count: tr.t_args("account-sessions-count", &Args::new().num("count", count)),
        list: account_list(tr, &fmt, &sessions, &mcp_tokens, has_mcp, None),
        sign_out_all_label: tr.t("action-sign-out-all"),
        sign_out_all_title: tr.t("action-sign-out-all"),
        sign_out_all_body: tr.t("account-sign-out-all-confirm"),
        sign_out_all_action: "/account/sign-out-all".to_string(),
        cancel_label: tr.t("action-cancel"),
        mcp_director_memberships: director_memberships,
        has_mcp,
        mcp_title: tr.t("account-mcp-title"),
        mcp_help: tr.t("account-mcp-help"),
        mcp_school_label: tr.t("account-mcp-school"),
        mcp_label_label: tr.t("account-mcp-label"),
        mcp_label_placeholder: tr.t("account-mcp-label-placeholder"),
        mcp_expiry_label: tr.t("account-mcp-expiry"),
        mcp_create_label: tr.t("account-mcp-create"),
        mcp_created_notice: tr.t("account-mcp-created-notice"),
        created_mcp_token: shown.created_mcp_token,
        tr,
    };
    Ok((page, Some(account)))
}

fn respond(status: StatusCode, mut data: AccountData) -> Result<Response, Problem> {
    let headers = axum::http::HeaderMap::new();
    let response = match data.school.take() {
        Some((layout, shell)) => render(status, &SchoolAccountPage { layout, shell, p: data }, &headers)?,
        None => {
            let layout = layout_for_account(&data.appearance_saved, data.tr, data.tr.t("account-title"));
            render(status, &AccountPage { layout, p: data }, &headers)?
        }
    };
    Ok(no_store(response))
}

async fn page(
    session: Session,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let notice = match query.get("notice").map(String::as_str) {
        Some("saved") => Some("account-preferences-saved".to_string()),
        Some("mcp-revoked") => Some("account-mcp-revoked-notice".to_string()),
        _ => None,
    };
    let shown = Shown { notice, ..Shown::default() };
    let (page, _) = build(&session, &db, shown).await?;
    respond(StatusCode::OK, page)
}

/// The preferences of a submitted form: a field that is absent is left alone.
fn preferences_of(form: &Form) -> Preferences {
    Preferences {
        language: form.get("language").map(|l| Some(l.trim().to_string()).filter(|l| !l.is_empty())),
        appearance: form.get("appearance").map(|a| a.trim().to_string()),
    }
}

async fn save_preferences(
    session: Session,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let preferences = preferences_of(&form);
    let tr = session.translator;

    let mut refused = Shown {
        language: form.get("language").map(|l| l.trim().to_string()),
        appearance: form.get("appearance").map(|a| a.trim().to_string()),
        ..Shown::default()
    };
    if let Err(errors) = preferences.validate() {
        for (field, key) in errors {
            match field {
                "preferred_language" => refused.language_error = tr.t(key),
                _ => refused.appearance_error = tr.t(key),
            }
        }
        let (page, _) = build(&session, &db, refused).await?;
        return respond(StatusCode::UNPROCESSABLE_ENTITY, page);
    }

    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let outcome = db::account::update_preferences(&*conn, &session.token.hash(), &preferences.to_update()).await;
    drop(conn);
    match outcome {
        Ok(Some(_)) => Ok(no_store(see_other("/account?notice=saved"))),
        Ok(None) => Err(session.problem(ProblemCode::Unauthenticated)),
        Err(PreferencesError::Language) => {
            refused.language_error = tr.t("validation-language-unavailable");
            let (page, _) = build(&session, &db, refused).await?;
            respond(StatusCode::UNPROCESSABLE_ENTITY, page)
        }
        Err(PreferencesError::Appearance) => {
            refused.appearance_error = tr.t("validation-appearance-invalid");
            let (page, _) = build(&session, &db, refused).await?;
            respond(StatusCode::UNPROCESSABLE_ENTITY, page)
        }
        Err(PreferencesError::Db(e)) => Err(session.internal(e)),
    }
}

/// FR-010: every session of the account ends, on every device. The cookie is cleared whether or
/// not the session was still live.
async fn sign_out_everywhere(
    session: Session,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let mut memberships = db::context::my_memberships(&*conn, &session.token.hash())
        .await
        .map_err(|e| session.internal(e))?;
    if let Some(host) = &session.school_host { memberships.retain(|m| host.includes(m)); }
    if memberships.is_empty() {
        return Ok(no_store(see_other_with_cookie("/sign-in", &clear_session_cookie())));
    }
    sign_out_all(&mut conn, &session.token, &memberships, (config.now_ms)())
        .await
        .map_err(|e| session.internal(e))?;
    Ok(no_store(see_other_with_cookie("/sign-in", &clear_session_cookie())))
}

async fn create_mcp_token_web(
    session: Session,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let tr = session.translator;
    let membership_id = form
        .get("membership_id")
        .and_then(|s| uuid::Uuid::parse_str(s.trim()).ok());
    let label = form.get("label").map(str::trim).unwrap_or_default();
    let days = form
        .get("expires_in_days")
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(90);

    let err_msg = if label.is_empty() || label.chars().count() > 80 {
        Some(tr.t("validation-mcp-token-label"))
    } else if !(1..=365).contains(&days) {
        Some(tr.t("validation-mcp-token-expiry"))
    } else if membership_id.is_none() {
        Some(tr.t("problem-forbidden"))
    } else {
        None
    };

    if let Some(msg) = err_msg {
        let (page, _) = build(&session, &db, Shown { problem: Some(msg), ..Shown::default() }).await?;
        return respond(StatusCode::UNPROCESSABLE_ENTITY, page);
    }

    let now = DateTime::<Utc>::from_timestamp_millis(i64::try_from((config.now_ms)()).unwrap_or(0))
        .filter(|d| d.timestamp() > 0)
        .unwrap_or_else(Utc::now);
    let expires_at = now + chrono::Duration::days(days);
    let pat = Token::generate();
    let request_id = uuid_v7((config.now_ms)());

    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let created = db::mcp::create_token(
        &*conn,
        &session.token.hash(),
        membership_id.unwrap(),
        &pat.hash(),
        label,
        expires_at,
        request_id,
    )
    .await
    .map_err(|e| session.internal(e))?;
    drop(conn);

    if created.is_none() {
        let (page, _) = build(
            &session,
            &db,
            Shown { problem: Some(tr.t("problem-forbidden")), ..Shown::default() },
        )
        .await?;
        return respond(StatusCode::FORBIDDEN, page);
    }

    let (page, _) = build(
        &session,
        &db,
        Shown { created_mcp_token: Some(pat.encode()), ..Shown::default() },
    )
    .await?;
    respond(StatusCode::CREATED, page)
}

async fn revoke_mcp_token_web(
    session: Session,
    Path(token_id): Path<uuid::Uuid>,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let request_id = uuid_v7((config.now_ms)());
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let _ = db::mcp::revoke_token(
        &*conn,
        &session.token.hash(),
        token_id,
        "revoked on account page",
        request_id,
    )
    .await
    .map_err(|e| session.internal(e))?;
    drop(conn);
    Ok(no_store(see_other("/account?notice=mcp-revoked")))
}
