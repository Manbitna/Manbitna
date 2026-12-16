//! The entrance and the role pick (feature 010 T015, T016, T028, T030; contracts/web-routes.md).
//!
//! - `GET /`: the demo's name, the warning not to type real data, the language switch and the seven
//!   personas as list rows. A visitor who already has a live copy is told to continue where they left
//!   off; one whose copy has ended sees a short notice (FR-017).
//! - `POST /demo/enter`: makes the copy on a first visit, signs the visitor in as the chosen persona
//!   and sends them to that persona's home (303).
//! - `POST /demo/role`: another persona of the same copy.
//! - `POST /demo/start-over`: erases the copy and makes a fresh one, as the same persona.
//!
//! The busy and limit refusals are shown on the entrance (banner #33) with their status (429); a copy
//! that has ended is shown as a notice and the visit cookie is cleared, so the next pick starts anew.

use std::collections::HashMap;

use askama::Template;
use axum::Extension;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use db::account::PreferencesUpdate;
use db::auth::ClientKind;
use db::demo::{DemoError, Entered, Persona};
use domain::Role;
use domain::auth::SESSION_COOKIE_MAX_AGE_SECONDS;
use i18n::{Lang, Translator};

use super::{
    PERSONAS, PeerAddress, Settings, address, clear_visit_cookie, school_today,
    see_other_with_cookies, try_list, visit_cookie, visit_token,
};
use crate::Config;
use crate::auth::{Token, session_cookie};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{display_name_for, home_path, layout_public};
use crate::web::{device_label, no_store, problem, render};
use arabic::DigitSystem;

/// What the entrance says besides the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The visitor's copy has ended (FR-017).
    Ended,
    /// The demo is full (FR-007).
    Busy,
    /// One address made too many copies in an hour (FR-007).
    Limited,
    /// The role asked for is not one of the personas.
    Unknown,
}

impl Notice {
    fn kind(self) -> &'static str {
        match self {
            Notice::Ended => "info",
            Notice::Busy | Notice::Limited => "warning",
            Notice::Unknown => "error",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Notice::Ended => "demo-entrance-ended",
            Notice::Busy => "demo-entrance-busy",
            Notice::Limited => "demo-entrance-limited",
            Notice::Unknown => "demo-entrance-unknown",
        }
    }

    fn status(self) -> StatusCode {
        match self {
            Notice::Ended => StatusCode::OK,
            Notice::Busy | Notice::Limited => StatusCode::TOO_MANY_REQUESTS,
            Notice::Unknown => StatusCode::UNPROCESSABLE_ENTITY,
        }
    }
}

struct NoticeView {
    kind: &'static str,
    text: String,
}

struct PersonaView {
    key: String,
    label: String,
    name: String,
    line: String,
    /// Things to try (US6): titles only, because the pages of a copy do not exist before a role is picked.
    tries: Vec<String>,
    /// The school palette that colours this role's initial (012 FR-012: a touch of colour on the ink page).
    palette: &'static str,
}

/// One school palette per role, so the seven initials read apart at a glance.
fn palette_of(key: &str) -> &'static str {
    match key {
        "director" => "sidr",
        "administrator" => "bahr",
        "finance_officer" => "teen",
        "teacher" => "zaytoun",
        "guardian" => "rumman",
        "student" => "nour",
        _ => "khuzama",
    }
}

struct LangLink {
    code: &'static str,
    label: &'static str,
    href: String,
    current: bool,
}

#[derive(Template)]
#[template(path = "demo/entrance.html")]
struct EntrancePage {
    layout: Layout,
    title: String,
    intro: String,
    warning: String,
    pick: String,
    roles_label: String,
    try_title: String,
    try_intro: String,
    continue_text: String,
    notice: Option<NoticeView>,
    personas: Vec<PersonaView>,
    langs: Vec<LangLink>,
    lang_label: String,
    lang_code: &'static str,
}

/// The language asked for (`?lang=` or the form), otherwise Arabic regardless of browser language.
pub(crate) fn language(_headers: &HeaderMap, requested: Option<&str>) -> Lang {
    requested.and_then(Lang::parse).unwrap_or(Lang::Ar)
}

fn views(personas: &[Persona], tr: Translator) -> Vec<PersonaView> {
    personas
        .iter()
        .map(|p| {
            let name = display_name_for(tr.lang, p.name_ar.as_deref(), p.name_latin.as_deref());
            PersonaView {
                key: p.key.clone(),
                label: tr.t(&format!("demo-persona-{}", p.key)),
                name,
                line: tr.t(&format!("demo-persona-{}-line", p.key)),
                tries: try_list::for_persona(&p.key)
                    .iter()
                    .map(|s| try_list::title(tr, s))
                    .collect(),
                palette: palette_of(&p.key),
            }
        })
        .collect()
}

/// The entrance page with an optional notice and the cookies to set.
fn entrance(
    headers: &HeaderMap,
    lang: Lang,
    personas: &[Persona],
    has_copy: bool,
    notice: Option<Notice>,
    cookies: &[String],
) -> Result<Response, Problem> {
    let tr = Translator::new(lang, DigitSystem::Latn);
    let langs = [
        (Lang::Ar, "العربية"),
        (Lang::Fr, "Français"),
        (Lang::En, "English"),
    ]
    .into_iter()
    .map(|(l, label)| LangLink {
        code: l.code(),
        label,
        href: format!("/?lang={}", l.code()),
        current: l == lang,
    })
    .collect();
    let page = EntrancePage {
        layout: layout_public(tr, tr.t("demo-entrance-title")),
        title: tr.t("demo-entrance-title"),
        intro: tr.t("demo-entrance-intro"),
        warning: tr.t("demo-entrance-warning"),
        pick: tr.t("demo-entrance-pick"),
        roles_label: tr.t("demo-entrance-roles"),
        try_title: tr.t("demo-try-title"),
        try_intro: tr.t("demo-try-intro"),
        continue_text: if has_copy {
            tr.t("demo-entrance-continue")
        } else {
            String::new()
        },
        notice: notice.map(|n| NoticeView {
            kind: n.kind(),
            text: tr.t(n.message()),
        }),
        personas: views(personas, tr),
        langs,
        lang_label: tr.t("demo-entrance-language"),
        lang_code: lang.code(),
    };
    let status = notice.map_or(StatusCode::OK, Notice::status);
    let mut response = no_store(render(status, &page, headers)?);
    for cookie in cookies {
        if let Ok(v) = axum::http::HeaderValue::from_str(cookie) {
            response
                .headers_mut()
                .append(axum::http::header::SET_COOKIE, v);
        }
    }
    Ok(response)
}

/// The entrance after a refusal: reads the personas again and shows the notice.
async fn refused(
    db: &Db,
    headers: &HeaderMap,
    lang: Lang,
    visit: Option<&Token>,
    notice: Notice,
    cookies: &[String],
) -> Result<Response, Problem> {
    let conn = db
        .lease()
        .await
        .map_err(|e| problem(ProblemCode::Internal, headers).with_cause(e))?;
    let hash = visit.map(Token::hash);
    let personas = db::demo::personas(&*conn, hash.as_ref().map(|h| h.as_slice()))
        .await
        .map_err(|e| problem(ProblemCode::Internal, headers).with_cause(e))?;
    let has_copy = personas.first().is_some_and(|p| p.has_copy);
    entrance(headers, lang, &personas, has_copy, Some(notice), cookies)
}

/// `GET /`.
pub async fn page(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let lang = language(&headers, query.get("lang").map(String::as_str));
    let visit = visit_token(&headers, false);
    let conn = db
        .lease()
        .await
        .map_err(|e| problem(ProblemCode::Internal, &headers).with_cause(e))?;
    let hash = visit.as_ref().map(Token::hash);
    let personas = db::demo::personas(&*conn, hash.as_ref().map(|h| h.as_slice()))
        .await
        .map_err(|e| problem(ProblemCode::Internal, &headers).with_cause(e))?;
    let has_copy = personas.first().is_some_and(|p| p.has_copy);
    // A cookie whose copy is gone: say so once, and forget it.
    if visit.is_some() && !has_copy {
        return entrance(
            &headers,
            lang,
            &personas,
            false,
            Some(Notice::Ended),
            &[clear_visit_cookie()],
        );
    }
    entrance(&headers, lang, &personas, has_copy, None, &[])
}

/// What a pick needs from the request.
struct Pick {
    persona: String,
    lang: Lang,
    visit: Option<Token>,
    settings: Settings,
    address: Vec<u8>,
}

fn pick(parts: &Parts, body: &Bytes) -> Pick {
    let form = Form::parse(body);
    Pick {
        persona: form.text("persona"),
        lang: language(&parts.headers, form.get("lang")),
        visit: visit_token(&parts.headers, false),
        settings: parts
            .extensions
            .get::<Settings>()
            .copied()
            .unwrap_or_default(),
        address: address(&parts.headers, parts.extensions.get::<PeerAddress>()),
    }
}

/// A new session for the visitor's copy as `persona`, and the cookies and home that follow.
async fn signed_in(
    conn: &db::tokio_postgres::Client,
    headers: &HeaderMap,
    pick: &Pick,
    visit: &Token,
) -> Result<Response, DemoError> {
    let session = Token::generate();
    let entered: Entered = db::demo::enter(
        conn,
        &visit.hash(),
        &pick.persona,
        &session.hash(),
        ClientKind::Web,
        Some(&device_label(headers)),
    )
    .await?;
    // The visitor's language follows them into the copy: the account's preference, not the school's.
    let update = PreferencesUpdate {
        preferred_language: Some(Some(pick.lang.code().to_string())),
        appearance: None,
    };
    let _ = db::account::update_preferences(conn, &session.hash(), &update).await;
    let home = Role::parse(&entered.role).map_or_else(
        || "/choose".to_string(),
        |role| home_path(&entered.school_slug, role),
    );
    Ok(see_other_with_cookies(
        &home,
        &[
            session_cookie(&session, SESSION_COOKIE_MAX_AGE_SECONDS),
            visit_cookie(visit),
        ],
    ))
}

/// The entrance for a refusal of the database, or the internal error.
async fn answer(
    db: &Db,
    headers: &HeaderMap,
    pick: &Pick,
    error: DemoError,
) -> Result<Response, Problem> {
    match error {
        DemoError::Busy => refused(db, headers, pick.lang, None, Notice::Busy, &[]).await,
        DemoError::RateLimited => {
            refused(
                db,
                headers,
                pick.lang,
                pick.visit.as_ref(),
                Notice::Limited,
                &[],
            )
            .await
        }
        DemoError::CopyEnded => {
            refused(
                db,
                headers,
                pick.lang,
                None,
                Notice::Ended,
                &[clear_visit_cookie()],
            )
            .await
        }
        DemoError::UnknownPersona => {
            refused(
                db,
                headers,
                pick.lang,
                pick.visit.as_ref(),
                Notice::Unknown,
                &[],
            )
            .await
        }
        DemoError::Db(e) => Err(problem(ProblemCode::Internal, headers).with_cause(e)),
    }
}

/// `POST /demo/enter`.
pub async fn enter(
    State(config): State<Config>,
    parts: Parts,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let pick = pick(&parts, &body);
    if !PERSONAS.contains(&pick.persona.as_str()) {
        return answer(&db, &parts.headers, &pick, DemoError::UnknownPersona).await;
    }
    let conn = db
        .lease()
        .await
        .map_err(|e| problem(ProblemCode::Internal, &parts.headers).with_cause(e))?;
    let (visit, fresh) = match &pick.visit {
        Some(t) => (t.clone(), false),
        None => (Token::generate(), true),
    };
    if fresh {
        let made = db::demo::new_copy(
            &*conn,
            &visit.hash(),
            &pick.address,
            school_today((config.now_ms)()),
            pick.settings.max_copies,
            pick.settings.copies_per_hour,
        )
        .await;
        if let Err(e) = made {
            drop(conn);
            return answer(&db, &parts.headers, &pick, e).await;
        }
    }
    match signed_in(&conn, &parts.headers, &pick, &visit).await {
        Ok(response) => Ok(no_store(response)),
        Err(e) => {
            drop(conn);
            answer(&db, &parts.headers, &pick, e).await
        }
    }
}

/// `POST /demo/role`: another persona of the same copy; the previous session is revoked.
pub async fn role(
    parts: Parts,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let pick = pick(&parts, &body);
    let Some(visit) = pick.visit.clone() else {
        return Ok(crate::web::see_other("/"));
    };
    let conn = db
        .lease()
        .await
        .map_err(|e| problem(ProblemCode::Internal, &parts.headers).with_cause(e))?;
    match signed_in(&conn, &parts.headers, &pick, &visit).await {
        Ok(response) => Ok(no_store(response)),
        Err(e) => {
            drop(conn);
            answer(&db, &parts.headers, &pick, e).await
        }
    }
}

/// `POST /demo/start-over`: erases the copy and makes a fresh one, as the same persona (FR-009).
pub async fn start_over(
    State(config): State<Config>,
    parts: Parts,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let pick = pick(&parts, &body);
    let Some(visit) = pick.visit.clone() else {
        return Ok(crate::web::see_other("/"));
    };
    let conn = db
        .lease()
        .await
        .map_err(|e| problem(ProblemCode::Internal, &parts.headers).with_cause(e))?;
    let made = db::demo::start_over(
        &*conn,
        &visit.hash(),
        &pick.address,
        school_today((config.now_ms)()),
        pick.settings.copies_per_hour,
    )
    .await;
    if let Err(e) = made {
        drop(conn);
        return answer(&db, &parts.headers, &pick, e).await;
    }
    match signed_in(&conn, &parts.headers, &pick, &visit).await {
        Ok(response) => Ok(no_store(response)),
        Err(e) => {
            drop(conn);
            answer(&db, &parts.headers, &pick, e).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderValue, header};

    #[test]
    fn arabic_is_the_default_even_when_the_browser_requests_another_language() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ACCEPT_LANGUAGE,
            HeaderValue::from_static("en-US,en;q=0.9,fr;q=0.8"),
        );
        for requested in [None, Some(""), Some("not-a-language")] {
            assert_eq!(language(&headers, requested), Lang::Ar);
        }
    }

    #[test]
    fn explicit_supported_languages_override_the_arabic_default() {
        let headers = HeaderMap::new();
        for (requested, expected) in [("ar", Lang::Ar), ("fr", Lang::Fr), ("en", Lang::En)] {
            assert_eq!(language(&headers, Some(requested)), expected);
        }
    }
}
