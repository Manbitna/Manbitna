//! Sessions and request context (feature 001 T028).
//!
//! - [`Token`]: the 32-byte opaque token of a session or an invitation, base64url on the wire,
//!   SHA-256 in the database (research R4). The database never sees the token itself.
//! - The web carries the session in the `__Host-mb_session` cookie; the Android app sends it as
//!   `Authorization: Bearer`. [`Auth`] reads whichever the surface uses and says where the
//!   request is going: `/s/{slug}/{role}/…` on the web, `/api/v1/m/{membershipId}/…` on the API.
//! - [`Auth::begin`] opens the transaction of the request through `db::context`
//!   (`app.begin_request`, research R2) and answers 401 or 403 when the database refuses.
//!
//! A handler:
//!
//! ```ignore
//! async fn home(auth: Auth, Extension(db): Extension<Db>) -> Result<Html<String>, Problem> {
//!     let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
//!     let request = auth.begin(&mut conn).await?;
//!     // request.actor, request.tx
//!     request.commit().await.map_err(|e| auth.internal(e))?;
//!     /* … */
//! }
//! ```

use std::collections::HashMap;

use axum::extract::{FromRequestParts, Path};
use axum::http::header;
use axum::http::request::Parts;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use db::context::{Entry, Request};
use db::tokio_postgres::Client;
use domain::Role;
use i18n::Translator;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::http::{Problem, ProblemCode, RequestId, Surface, random_bytes, translator_for};

/// Name of the web session cookie. The `__Host-` prefix makes browsers accept it only with
/// `Secure`, `Path=/` and no `Domain`.
pub const SESSION_COOKIE: &str = "__Host-mb_session";
/// The cookie of an operator's session inside a school (053). Kept apart from [`SESSION_COOKIE`] so
/// that it never replaces the operator's console session where both share a host.
pub const SUPPORT_COOKIE: &str = "__Host-mb_support";

/// An opaque 32-byte token (session or invitation).
#[derive(Clone, PartialEq, Eq)]
pub struct Token([u8; 32]);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(..)")
    }
}

impl Token {
    /// A new token from the platform's secure random generator.
    pub fn generate() -> Token {
        Token(random_bytes::<32>())
    }

    /// Parses the wire form: exactly 32 bytes, base64url without padding. Anything else is not a
    /// token and is refused without touching the database.
    pub fn parse(text: &str) -> Option<Token> {
        let bytes = URL_SAFE_NO_PAD.decode(text.trim()).ok()?;
        <[u8; 32]>::try_from(bytes).ok().map(Token)
    }

    /// The wire form (cookie value, bearer value, invitation link segment).
    pub fn encode(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }

    /// Draft recovery uses a separate key for each school membership and browser session.
    pub(crate) fn inbox_draft_key(&self, membership: Uuid) -> String {
        let mut digest = Sha256::new();
        digest.update(b"manbitna/inbox/draft-recovery/v1");
        digest.update(membership.as_bytes());
        digest.update(self.0);
        URL_SAFE_NO_PAD.encode(digest.finalize())
    }

    /// SHA-256 of the 32 token bytes: the value stored in `auth_sessions.token_hash` and
    /// `invitations.token_hash`.
    pub fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0).into()
    }
}

/// `Set-Cookie` value that starts or renews the web session. `max_age_seconds` follows the
/// session's lifetime (30 days, research R4).
pub fn session_cookie(token: &Token, max_age_seconds: u64) -> String {
    format!(
        "{SESSION_COOKIE}={}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age={max_age_seconds}",
        token.encode()
    )
}

/// `Set-Cookie` value that removes the session cookie (sign-out).
pub fn clear_session_cookie() -> String {
    format!("{SESSION_COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0")
}

pub fn support_cookie(token: &Token) -> String {
    format!("{SUPPORT_COOKIE}={}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=43200", token.encode())
}

pub fn clear_support_cookie() -> String {
    format!("{SUPPORT_COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0")
}

/// Whether the browser holds a support session (053).
pub fn in_support(headers: &axum::http::HeaderMap) -> bool {
    headers.get(header::COOKIE).and_then(|v| v.to_str().ok()).is_some_and(|c| cookie_value(c, SUPPORT_COOKIE).is_some())
}

/// The value of cookie `name` in a `Cookie` header.
pub(crate) fn cookie_value<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header.split(';').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k.trim() == name).then_some(v.trim())
    })
}

/// The session token of a request: the cookie on the web, the bearer on the API. `None` when it
/// is missing or is not a well-formed token.
pub fn session_token(parts: &Parts, surface: Surface) -> Option<Token> {
    match surface {
        Surface::Web => {
            let cookies = parts.headers.get(header::COOKIE)?.to_str().ok()?;
            // Outside the console, a support session comes before the browser's own.
            let support = (!parts.uri.path().starts_with("/ops")).then(|| cookie_value(cookies, SUPPORT_COOKIE)).flatten();
            Token::parse(support.or_else(|| cookie_value(cookies, SESSION_COOKIE))?)
        }
        Surface::Api => {
            let value = parts.headers.get(header::AUTHORIZATION)?.to_str().ok()?;
            let (scheme, token) = value.split_once(' ')?;
            scheme
                .eq_ignore_ascii_case("bearer")
                .then(|| Token::parse(token))?
        }
    }
}

/// Where in the world of schools a request is going.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// Web: `/s/{slug}/{role}/…`.
    Role { slug: String, role: Role },
    /// API: `/api/v1/m/{membershipId}/…`.
    Membership(Uuid),
}

/// An authenticated request that has not touched the database yet: the token, the target and
/// what is needed to answer an error in the right language and form. Extract it in a handler;
/// call [`Auth::begin`] to start the transaction.
///
/// Rejects with 401 when there is no valid-looking token (web: a redirect to `/sign-in`), 404 when
/// the web role segment is not a role, and 400 when the API membership id is not a UUID.
#[derive(Clone, Debug)]
pub struct Auth {
    pub token: Token,
    pub target: Target,
    pub school_host: Option<crate::school_host::SchoolHost>,
    pub request_id: Uuid,
    pub surface: Surface,
    /// Method and path, without the query (names are searched there): what 053 logs.
    pub line: String,
    /// The path of the request, for the page to mark its entry in the navigation.
    pub path: String,
    /// The raw `ret` query value (027 FR-007), up to 512 bytes: where a dated page returns to. Read it
    /// through [`Auth::return_to`], which checks it.
    pub ret: Option<String>,
    /// The search, filters and page of the list a form was sent from (013 FR-036), for the refusals that show
    /// that list again; empty for a read.
    pub filters: HashMap<String, String>,
    /// From `Accept-Language`, for errors raised before the actor (and so the person's language)
    /// is known.
    pub translator: Translator,
    /// What this request tells the log (feature 032): the school, once the context is set.
    pub facts: Option<crate::obs::RequestFacts>,
}

impl<S: Send + Sync> FromRequestParts<S> for Auth {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Auth, Problem> {
        let surface = Surface::of_path(parts.uri.path());
        let problem_surface = Surface::for_problem(parts.uri.path(), &parts.headers);
        let translator = translator_for(&parts.headers);
        let problem = |code| Problem::new(code, problem_surface, translator);

        let Some(token) = session_token(parts, surface) else {
            return Err(problem(ProblemCode::Unauthenticated));
        };
        let Path(params) = Path::<HashMap<String, String>>::from_request_parts(parts, state)
            .await
            .map_err(|_| problem(ProblemCode::NotFound))?;
        let target = match surface {
            Surface::Web => {
                let slug = params
                    .get("slug")
                    .ok_or_else(|| problem(ProblemCode::NotFound))?;
                let role = params
                    .get("role")
                    .and_then(|r| Role::parse(r))
                    .ok_or_else(|| problem(ProblemCode::NotFound))?;
                Target::Role {
                    slug: slug.clone(),
                    role,
                }
            }
            Surface::Api => {
                let id = params
                    .get("membershipId")
                    .and_then(|m| Uuid::parse_str(m).ok())
                    .ok_or_else(|| problem(ProblemCode::ValidationFailed))?;
                Target::Membership(id)
            }
        };
        let request_id = parts
            .extensions
            .get::<RequestId>()
            .map_or_else(Uuid::nil, |r| r.0);
        let school_host = parts
            .extensions
            .get::<crate::school_host::SchoolHost>()
            .cloned();
        let path = parts.uri.path();
        let path = school_host
            .as_ref()
            .map_or(path, |host| host.local_path(path))
            .to_owned();
        let ret = parts
            .uri
            .query()
            .and_then(|q| {
                form_urlencoded::parse(q.as_bytes())
                    .find(|(k, _)| k == "ret")
                    .map(|(_, v)| v.into_owned())
            })
            .filter(|v| v.len() <= crate::page::RETURN_MAX);
        Ok(Auth {
            token,
            target,
            school_host,
            request_id,
            surface: problem_surface,
            line: format!("{} {path}", parts.method),
            path,
            ret,
            filters: crate::http::page_filters(&parts.method, &parts.uri, &parts.headers),
            translator,
            facts: parts.extensions.get::<crate::obs::RequestFacts>().cloned(),
        })
    }
}

impl Auth {
    /// The page this one was opened from, when `ret` names a path of the school (027 FR-007).
    pub fn return_to(&self, slug: &str) -> Option<crate::page::ReturnTo> {
        crate::page::return_to(self.ret.as_deref(), slug)
    }

    pub fn problem(&self, code: ProblemCode) -> Problem {
        Problem::new(code, self.surface, self.translator)
    }

    /// A database or infrastructure failure: answered 500 with nothing of the cause in the HTTP
    /// response, while keeping the cause on the response extension for server-side logging.
    pub fn internal(&self, cause: impl std::fmt::Display) -> Problem {
        self.problem(ProblemCode::Internal).with_cause(cause)
    }

    /// Starts the transaction of the request: `app.begin_request` for the target, with the
    /// school context set. 401 when the session is not valid, 403 when the account holds no active
    /// membership as asked (another school or role, ended, outside its window): nothing of the
    /// requested page is read. Dropping the returned request without committing rolls it back.
    pub async fn begin<'a>(&self, client: &'a mut Client) -> Result<Request<'a>, Problem> {
        let hash = self.token.hash();
        let line = Some(self.line.as_str());
        let entry = match &self.target {
            Target::Role { slug, role } => {
                db::context::begin_request_for_role(client, &hash, slug, *role, self.request_id, line)
                    .await
            }
            Target::Membership(id) => {
                // Inbox links name a membership, not a slug. Check the host before entering it.
                if let Some(host) = &self.school_host {
                    let rows = db::context::my_memberships(&*client, &hash)
                        .await
                        .map_err(|e| self.internal(e))?;
                    if rows.is_empty() {
                        return Err(self.problem(ProblemCode::Unauthenticated));
                    }
                    if !rows
                        .iter()
                        .any(|m| m.membership_id == Some(*id) && host.includes(m))
                    {
                        return Err(self.problem(ProblemCode::NotFound));
                    }
                }
                db::context::begin_request_diagnosed(client, &hash, *id, self.request_id, line).await
            }
        }
        .map_err(|e| self.internal(e))?;
        match entry {
            Entry::Ready(request) => {
                // The school comes from the request context alone (032 FR-002).
                if let Some(facts) = &self.facts {
                    facts.set_school(request.actor.school_id);
                    facts.set_actor(request.actor.person_id, request.actor.membership_id, request.actor.role.as_str());
                    facts.set_account(request.actor.account_id, &request.actor.account_email);
                }
                Ok(request)
            }
            Entry::NoSession => Err(self
                .problem(ProblemCode::Unauthenticated)
                .refused("no_session")),
            Entry::NoMembership => Err(self
                .problem(ProblemCode::Forbidden)
                .refused("no_membership")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request as HttpRequest;

    fn parts(path: &str, headers: &[(&str, &str)]) -> Parts {
        let mut b = HttpRequest::builder().uri(path);
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        b.body(()).unwrap().into_parts().0
    }

    #[test]
    fn token_round_trips_and_hashes_the_bytes() {
        let t = Token::generate();
        assert_ne!(t, Token::generate());
        let wire = t.encode();
        assert_eq!(wire.len(), 43);
        assert_eq!(Token::parse(&wire), Some(t.clone()));
        assert_eq!(t.hash().len(), 32);
        assert_eq!(t.hash(), Sha256::digest(t.0).as_slice());
        assert_eq!(format!("{t:?}"), "Token(..)", "never printed");
    }

    #[test]
    fn malformed_tokens_are_refused() {
        assert!(Token::parse("").is_none());
        assert!(Token::parse("short").is_none());
        assert!(Token::parse(&"A".repeat(44)).is_none());
        assert!(
            Token::parse(&format!("{}=", "A".repeat(43))).is_none(),
            "padding"
        );
        assert!(Token::parse(&"+".repeat(43)).is_none(), "standard alphabet");
    }

    #[test]
    fn cookie_has_the_required_attributes() {
        let t = Token::generate();
        let c = session_cookie(&t, 2_592_000);
        assert!(c.starts_with(&format!("__Host-mb_session={}", t.encode())));
        for attr in [
            "HttpOnly",
            "Secure",
            "SameSite=Lax",
            "Path=/",
            "Max-Age=2592000",
        ] {
            assert!(c.contains(attr), "{attr}");
        }
        assert!(!c.contains("Domain"));
        assert!(clear_session_cookie().contains("Max-Age=0"));
    }

    #[test]
    fn web_reads_the_cookie_and_ignores_a_bearer() {
        let t = Token::generate();
        let cookie = format!("theme=dark; __Host-mb_session={}; other=1", t.encode());
        let p = parts("/s/sidr/teacher/", &[("cookie", &cookie)]);
        assert_eq!(session_token(&p, Surface::Web), Some(t.clone()));
        let p = parts(
            "/s/sidr/teacher/",
            &[("authorization", &format!("Bearer {}", t.encode()))],
        );
        assert_eq!(session_token(&p, Surface::Web), None);
        let p = parts("/s/sidr/teacher/", &[("cookie", "mb_session=abc")]);
        assert_eq!(
            session_token(&p, Surface::Web),
            None,
            "only the __Host- cookie counts"
        );
    }

    #[test]
    fn api_reads_the_bearer_and_ignores_cookies() {
        let t = Token::generate();
        let p = parts(
            "/api/v1/me",
            &[("authorization", &format!("Bearer {}", t.encode()))],
        );
        assert_eq!(session_token(&p, Surface::Api), Some(t.clone()));
        let p = parts(
            "/api/v1/me",
            &[("authorization", &format!("bearer {}", t.encode()))],
        );
        assert_eq!(session_token(&p, Surface::Api), Some(t.clone()));
        let p = parts(
            "/api/v1/me",
            &[("authorization", &format!("Basic {}", t.encode()))],
        );
        assert_eq!(session_token(&p, Surface::Api), None);
        let p = parts(
            "/api/v1/me",
            &[("cookie", &format!("__Host-mb_session={}", t.encode()))],
        );
        assert_eq!(
            session_token(&p, Surface::Api),
            None,
            "a cookie never authenticates the API"
        );
    }
}
