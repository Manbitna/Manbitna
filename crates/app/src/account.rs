//! The signed-in person outside any one school (feature 001 T066 to T072; FR-010, FR-014; feature
//! 009 FR-019): the context chooser, the account page and `GET`/`PATCH /me` answer for an account,
//! not for one membership, so they take a [`Session`] instead of [`crate::auth::Auth`].
//!
//! - [`Session`]: the session token of a request (cookie on the web, bearer on the API), which
//!   rejects with 401 (web: a redirect to `/sign-in`) when there is none.
//! - [`Preferences`]: the language and appearance a person can change, checked once for the web
//!   form (`POST /account/preferences`) and the API (`PATCH /me`), so both apply the same rules.
//! - [`sign_out_all`]: ends every session of the account on every device (FR-010), audited in the
//!   school of one of the person's memberships.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use db::auth::sign_out_all as sign_out_all_without_school;
use db::context::{MembershipChoice, begin_request};
use db::tokio_postgres::Client;
use i18n::{Lang, Translator};
use uuid::Uuid;

use crate::auth::{Token, session_token};
use crate::http::{Problem, ProblemCode, RequestId, Surface, translator_for, uuid_v7};
use crate::layout::Layout;
use crate::page::layout_public;

/// The three appearances of an account (009 FR-019). `system` follows the device.
pub const APPEARANCES: [&str; 3] = ["system", "light", "dark"];

/// A request that carries a session but names no school or role.
#[derive(Clone, Debug)]
pub struct Session {
    pub token: Token,
    pub school_host: Option<crate::school_host::SchoolHost>,
    pub surface: Surface,
    pub request_id: Uuid,
    /// From `Accept-Language`, until the person's own language is known.
    pub translator: Translator,
}

impl<S: Send + Sync> FromRequestParts<S> for Session {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Session, Problem> {
        let surface = Surface::of_path(parts.uri.path());
        let translator = translator_for(&parts.headers);
        let Some(token) = session_token(parts, surface) else {
            return Err(Problem::new(
                ProblemCode::Unauthenticated,
                surface,
                translator,
            ));
        };
        let request_id = parts
            .extensions
            .get::<RequestId>()
            .map_or_else(Uuid::nil, |r| r.0);
        let school_host = parts
            .extensions
            .get::<crate::school_host::SchoolHost>()
            .cloned();
        let session = Session {
            token,
            school_host,
            surface,
            request_id,
            translator,
        };
        if let Some(host) = &session.school_host
            && parts.uri.path().starts_with("/account")
        {
            let db = parts
                .extensions
                .get::<crate::http::Db>()
                .ok_or_else(|| session.internal("DB missing"))?;
            let conn = db.lease().await.map_err(|e| session.internal(e))?;
            let memberships = db::context::my_memberships(&*conn, &session.token.hash())
                .await
                .map_err(|e| session.internal(e))?;
            if memberships.is_empty() {
                return Err(session.problem(ProblemCode::Unauthenticated));
            }
            if !memberships.iter().any(|m| host.includes(m)) {
                return Err(session.problem(ProblemCode::Forbidden));
            }
        }
        Ok(session)
    }
}

impl Session {
    pub fn problem(&self, code: ProblemCode) -> Problem {
        Problem::new(code, self.surface, self.translator)
    }

    /// A database or infrastructure failure: answered 500 with nothing of the cause in the HTTP
    /// response, while keeping the cause on the response extension for server-side logging.
    pub fn internal(&self, cause: impl std::fmt::Display) -> Problem {
        self.problem(ProblemCode::Internal).with_cause(cause)
    }
}

/// The translator of an account: its own language when it chose one, else the request's.
pub fn translator_for_account(preferred_language: Option<&str>, request: Translator) -> Translator {
    match preferred_language.and_then(Lang::parse) {
        Some(lang) => Translator::new(lang, request.digits),
        None => request,
    }
}

/// The layout of a page outside any school (the chooser, the account page): ink, the person's
/// language, and their appearance (`data-theme` set unless it is `system`, 009 FR-019).
pub fn layout_for_account(appearance: &str, tr: Translator, title: impl Into<String>) -> Layout {
    let mut layout = layout_public(tr, title);
    layout.theme = match appearance {
        "light" => Some("light"),
        "dark" => Some("dark"),
        _ => None,
    };
    layout
}

/// What a person asks to change; only what is `Some` is touched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    /// `Some(None)` returns to the school's default language.
    pub language: Option<Option<String>>,
    pub appearance: Option<String>,
}

/// The first field a preference value is wrong for, with the message key that says why.
pub type PreferenceErrors = Vec<(&'static str, &'static str)>;

impl Preferences {
    /// Checks the values themselves. Whether a school enables the language is the database's call
    /// (`app.update_account_preferences`).
    pub fn validate(&self) -> Result<(), PreferenceErrors> {
        let mut errors = PreferenceErrors::new();
        if let Some(Some(language)) = &self.language
            && Lang::parse(language).is_none()
        {
            errors.push(("preferred_language", "validation-language-unavailable"));
        }
        if let Some(appearance) = &self.appearance
            && !APPEARANCES.contains(&appearance.as_str())
        {
            errors.push(("appearance", "validation-appearance-invalid"));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn to_update(&self) -> db::account::PreferencesUpdate {
        db::account::PreferencesUpdate {
            preferred_language: self.language.clone(),
            appearance: self.appearance.clone(),
        }
    }
}

/// Ends every session of the token's account (FR-010). With a usable membership the call runs in
/// that school's context, so `app.revoke_sessions` writes the `sessions.revoked` audit event there;
/// without one it uses `app.sign_out_all`, which needs no school. Returns how many sessions ended.
pub async fn sign_out_all(
    client: &mut Client,
    token: &Token,
    memberships: &[MembershipChoice],
    now_ms: u64,
) -> Result<u32, db::Error> {
    let hash = token.hash();
    match memberships.iter().find_map(|m| m.membership_id) {
        Some(membership_id) => {
            let Some(request) =
                begin_request(client, &hash, membership_id, uuid_v7(now_ms)).await?
            else {
                return Ok(0);
            };
            let ended =
                db::auth::revoke_sessions(&request.tx, request.actor.account_id, "sign out all")
                    .await?;
            request.commit().await?;
            Ok(ended)
        }
        None => sign_out_all_without_school(&*client, &hash).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_and_appearance_are_checked_before_the_database() {
        assert!(Preferences::default().validate().is_ok());
        let ok = Preferences {
            language: Some(Some("fr".into())),
            appearance: Some("dark".into()),
        };
        assert!(ok.validate().is_ok());
        let default_language = Preferences {
            language: Some(None),
            appearance: None,
        };
        assert!(default_language.validate().is_ok());
        let bad = Preferences {
            language: Some(Some("de".into())),
            appearance: Some("sepia".into()),
        };
        let errors = bad.validate().unwrap_err();
        assert_eq!(
            errors,
            [
                ("preferred_language", "validation-language-unavailable"),
                ("appearance", "validation-appearance-invalid")
            ]
        );
    }

    #[test]
    fn an_account_language_wins_over_the_request_language() {
        let request = Translator::new(Lang::En, arabic::DigitSystem::Latn);
        assert_eq!(translator_for_account(Some("fr"), request).lang, Lang::Fr);
        assert_eq!(translator_for_account(None, request).lang, Lang::En);
        assert_eq!(translator_for_account(Some("zz"), request).lang, Lang::En);
    }
}
