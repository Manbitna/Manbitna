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

use arabic::digits::localise_digits;
use askama::Template;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::account::{Account, PreferencesError, SessionInfo};
use i18n::{Args, Translator};

use crate::Config;
use crate::account::{Preferences, Session, layout_for_account, sign_out_all, translator_for_account};
use crate::auth::clear_session_cookie;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::ui::HeaderAction;
use crate::ui_forms::Choice;
use crate::web::{no_store, render, see_other, see_other_with_cookie};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/account", get(page))
        .route("/account/preferences", post(save_preferences))
        .route("/account/sign-out-all", post(sign_out_everywhere))
}

pub struct SessionView {
    pub label: String,
    pub last_seen: String,
    pub current: bool,
}

#[derive(Template)]
#[template(path = "account/sessions.html")]
#[allow(dead_code)]
struct AccountPage {
    install_school: Option<String>,
    layout: Layout,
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
    sessions: Vec<SessionView>,
    current_label: String,
    last_seen_label: String,
    sign_out_all_label: String,
    sign_out_all_title: String,
    sign_out_all_body: String,
    sign_out_all_action: String,
    cancel_label: String,
}

/// What the page shows besides the account itself: a notice or the errors of a refused save.
#[derive(Default)]
struct Shown {
    notice: bool,
    language_error: String,
    appearance_error: String,
    problem: Option<String>,
    /// The values the person submitted, kept in the form when the save was refused.
    language: Option<String>,
    appearance: Option<String>,
}

fn session_view(tr: Translator, s: &SessionInfo) -> SessionView {
    let label = if s.client == "android" {
        tr.t("account-session-client-android")
    } else if s.client == "ios" {
        tr.t("account-session-client-ios")
    } else {
        let label = super::browser_label(s.device_label.as_deref().unwrap_or_default());
        if label == "web" { tr.t("account-session-client-web") } else { label }
    };
    SessionView {
        label,
        last_seen: localise_digits(&s.last_seen_at.format("%Y-%m-%d %H:%M UTC").to_string(), tr.digits),
        current: s.is_current,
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

async fn build(
    session: &Session,
    db: &Db,
    shown: Shown,
) -> Result<(AccountPage, Option<Account>), Problem> {
    let conn = db.lease().await.map_err(|e| session.internal(e))?;
    let hash = session.token.hash();
    let Some(account) = db::account::my_account(&*conn, &hash).await.map_err(|e| session.internal(e))? else {
        return Err(session.problem(ProblemCode::Unauthenticated));
    };
    let sessions = db::account::my_sessions(&*conn, &hash).await.map_err(|e| session.internal(e))?;
    drop(conn);

    let tr = translator_for_account(account.preferred_language.as_deref(), session.translator);
    let language = shown.language.clone().unwrap_or_else(|| account.preferred_language.clone().unwrap_or_default());
    let appearance = shown.appearance.clone().unwrap_or_else(|| account.appearance.clone());
    let count = i64::try_from(sessions.len()).unwrap_or(0);
    let page = AccountPage {
        // Session has already verified a current membership on this host.
        install_school: session.school_host.as_ref().and_then(|host| host.branding()).map(|s| s.name_ar.clone()),
        layout: layout_for_account(&account.appearance, tr, tr.t("account-title")),
        title: tr.t("account-title"),
        back_href: "/choose".to_string(),
        back_label: tr.t("action-back"),
        no_actions: Vec::new(),
        notice: shown.notice.then(|| tr.t("account-preferences-saved")),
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
        sessions: sessions.iter().map(|s| session_view(tr, s)).collect(),
        current_label: tr.t("account-session-current"),
        last_seen_label: tr.t("account-session-last-seen"),
        sign_out_all_label: tr.t("action-sign-out-all"),
        sign_out_all_title: tr.t("action-sign-out-all"),
        sign_out_all_body: tr.t("account-sign-out-all-confirm"),
        sign_out_all_action: "/account/sign-out-all".to_string(),
        cancel_label: tr.t("action-cancel"),
        tr,
    };
    Ok((page, Some(account)))
}

async fn page(
    session: Session,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let shown = Shown { notice: query.get("notice").is_some_and(|n| n == "saved"), ..Shown::default() };
    let (page, _) = build(&session, &db, shown).await?;
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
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
        return Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &axum::http::HeaderMap::new())?));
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
            Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &axum::http::HeaderMap::new())?))
        }
        Err(PreferencesError::Appearance) => {
            refused.appearance_error = tr.t("validation-appearance-invalid");
            let (page, _) = build(&session, &db, refused).await?;
            Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &axum::http::HeaderMap::new())?))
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
