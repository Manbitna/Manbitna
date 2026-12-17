//! The demo school (feature 010; research R1, R5, R12). Compiled only with the `demo` feature: a build
//! without it has no demo route, template, cookie or call, and a database that was not migrated with
//! `--demo` has none of the functions these calls use.
//!
//! - [`entrance`]: `GET /` (the entrance), `POST /demo/enter`, `POST /demo/role` and
//!   `POST /demo/start-over`.
//! - [`api`]: the same four operations for the Android app, under `/api/v1/demo/*`.
//! - [`bar`]: the demo bar that `layouts/app.html` shows on every signed-in page.
//!
//! A role pick makes an ordinary session for a persona's account in the visitor's copy
//! (`app.demo_enter`), so every policy, RLS rule and access test of the product applies unchanged
//! (FR-005). No account is ever created from a typed address: in a demo build `/sign-in` leads back to
//! the entrance, an invitation can be read but not accepted, and the code and invitation endpoints of
//! the API do not exist ([`intercept`]).
//!
//! The visit is the `mb_demo` cookie: 32 random bytes, `HttpOnly`, `Secure`, `SameSite=Lax`, kept 30 days.
//! The database stores only its SHA-256 and the copy it points at.

use axum::Router;
use axum::extract::Request;
use axum::http::header::{self, HeaderValue};
use axum::http::{HeaderMap, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;

use crate::Config;
use crate::auth::Token;
use crate::http::{Db, Problem, ProblemCode};

pub mod api;
pub mod bar;
pub mod entrance;
mod inbox_delivery;
pub mod log;
pub mod mailbox;
pub mod mailer;
pub mod samples;
pub mod try_list;

/// The personas in entrance order (`demo_personas.key`); the position plus one is `demo_personas.sort`
/// and the `<n>` of the persona's account address `persona.<n>.<copy>@demo.manbitna.invalid`.
pub const PERSONAS: [&str; 7] = [
    "director",
    "administrator",
    "finance_officer",
    "teacher",
    "guardian",
    "student",
    "adult_learner",
];

/// The persona of an account address `persona.<n>.<copy>@demo.manbitna.invalid`, if it is one.
pub fn persona_of_email(email: &str) -> Option<&'static str> {
    let rest = email.strip_prefix("persona.")?;
    let (n, tail) = rest.split_once('.')?;
    tail.ends_with("@demo.manbitna.invalid").then_some(())?;
    let n: usize = n.parse().ok()?;
    PERSONAS.get(n.checked_sub(1)?).copied()
}

/// Name of the visit cookie (research R5).
pub const VISIT_COOKIE: &str = "mb_demo";
const VISIT_COOKIE_MAX_AGE_SECONDS: u64 = 30 * 24 * 60 * 60;

/// `Set-Cookie` value that starts or renews the visit.
pub fn visit_cookie(token: &Token) -> String {
    format!(
        "{VISIT_COOKIE}={}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age={VISIT_COOKIE_MAX_AGE_SECONDS}",
        token.encode()
    )
}

/// `Set-Cookie` value that removes the visit (its copy has ended).
pub fn clear_visit_cookie() -> String {
    format!("{VISIT_COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0")
}

/// The visit of a request: the `mb_demo` cookie on the web, the `X-Demo-Visit` header of the API.
pub fn visit_token(headers: &HeaderMap, api: bool) -> Option<Token> {
    if api {
        return Token::parse(headers.get("x-demo-visit")?.to_str().ok()?);
    }
    let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
    let value = cookies.split(';').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name.trim() == VISIT_COOKIE).then_some(value.trim())
    })?;
    Token::parse(value)
}

/// What the deployment chooses: the capacity and the per-address limit (research R8). The Worker reads
/// `DEMO_MAX_COPIES` and `DEMO_COPIES_PER_HOUR`; the devserver `MANBITNA_DEMO_MAX_COPIES` and
/// `MANBITNA_DEMO_COPIES_PER_HOUR`. A handler uses the defaults when the extension is absent.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub max_copies: i32,
    pub copies_per_hour: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            max_copies: db::demo::DEFAULT_MAX_COPIES,
            copies_per_hour: db::demo::DEFAULT_COPIES_PER_HOUR,
        }
    }
}

/// The address of the connection, for the devserver, which has no `CF-Connecting-IP`: a layer there
/// puts it in the request's extensions. On Workers the header is used and this is absent.
#[derive(Clone, Debug)]
pub struct PeerAddress(pub String);

/// The network address of a request, as bytes for `app.demo_new_copy`, which keeps only its salted hash
/// for 24 hours and nothing else about the visitor (FR-016): Cloudflare's header, else the peer address
/// of the connection, else a shared bucket.
pub(crate) fn address(headers: &HeaderMap, peer: Option<&PeerAddress>) -> Vec<u8> {
    let cloudflare = headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty());
    match (cloudflare, peer) {
        (Some(ip), _) => ip.to_string(),
        (None, Some(peer)) => peer.0.clone(),
        (None, None) => crate::web::client_key(headers),
    }
    .into_bytes()
}

/// The school's date for a clock reading: the template's school is in Africa/Algiers, so the copy's
/// week is the one the visitor's day falls in there.
pub fn school_today(now_ms: u64) -> NaiveDate {
    DateTime::<Utc>::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0))
        .unwrap_or_default()
        .with_timezone(&Tz::Africa__Algiers)
        .date_naive()
}

/// The demo routes. Merged into [`crate::router`] in demo builds only.
pub fn routes() -> Router<Config> {
    Router::new()
        .route("/", get(entrance::page))
        .route("/demo/enter", post(entrance::enter))
        .route("/demo/role", post(entrance::role))
        .route("/demo/start-over", post(entrance::start_over))
        .route("/demo/mailbox", get(mailbox::page))
        .route("/demo/mailbox/{id}", get(mailbox::message))
        .route(
            "/s/{slug}/{role}/students/import/sample",
            post(samples::import_sample),
        )
        .merge(api::routes())
}

/// What a demo build closes (research R5): the sign-in pages lead back to the entrance, an invitation
/// cannot be accepted (the page shows it with a notice), and the API's code and invitation endpoints,
/// the only ways to a session that the entrance does not give, answer 404. So no account is ever
/// created from an address a visitor typed.
pub async fn intercept(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    if path == "/sign-in" || path.starts_with("/sign-in/") {
        return crate::web::see_other("/");
    }
    if path.starts_with("/i/") && request.method() == Method::POST {
        return crate::web::see_other(path);
    }
    if path.starts_with("/api/v1/auth/code/") || path == "/api/v1/auth/invitations/accept" {
        return Problem::for_request(ProblemCode::NotFound, path, request.headers())
            .into_response();
    }
    next.run(request).await
}

/// The startup guard of a demo build (research R1): refuses a database that holds a school that is
/// neither the demo template nor a demo copy, or that was not migrated with `--demo`. A demo build
/// pointed at a real database would otherwise open a no-password entrance into real schools.
pub async fn check_database(db: &Db) -> Result<(), String> {
    let conn = db
        .lease()
        .await
        .map_err(|e| format!("demo startup check: {e}"))?;
    match db::demo::check_database(&*conn).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(
            "this database holds a school that is neither the demo template nor a demo copy: a demo build refuses to run against it"
                .to_string(),
        ),
        Err(e) => Err(format!(
            "demo startup check failed ({e}): is the database migrated with `migrate up --demo`?"
        )),
    }
}

/// A `303` that also sets cookies (the visit and the session).
pub(crate) fn see_other_with_cookies(to: &str, cookies: &[String]) -> Response {
    let mut response = crate::web::see_other(to);
    for cookie in cookies {
        if let Ok(v) = HeaderValue::from_str(cookie) {
            response.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_persona_account_names_its_persona() {
        assert_eq!(
            persona_of_email("persona.1.0123abcd@demo.manbitna.invalid"),
            Some("director")
        );
        assert_eq!(
            persona_of_email("persona.7.0123abcd@demo.manbitna.invalid"),
            Some("adult_learner")
        );
        assert_eq!(
            persona_of_email("persona.8.0123abcd@demo.manbitna.invalid"),
            None
        );
        assert_eq!(
            persona_of_email("persona.0.0123abcd@demo.manbitna.invalid"),
            None
        );
        assert_eq!(
            persona_of_email("persona.x1.0123abcd@demo.manbitna.invalid"),
            None
        );
        assert_eq!(persona_of_email("persona.1.0123abcd@example.test"), None);
        assert_eq!(persona_of_email("someone@example.test"), None);
    }

    #[test]
    fn the_visit_cookie_has_the_attributes_of_the_research() {
        let t = Token::generate();
        let c = visit_cookie(&t);
        for attr in [
            "HttpOnly",
            "Secure",
            "SameSite=Lax",
            "Path=/",
            "Max-Age=2592000",
        ] {
            assert!(c.contains(attr), "{attr}");
        }
        assert!(c.starts_with(&format!("mb_demo={}", t.encode())));
        assert!(clear_visit_cookie().contains("Max-Age=0"));
    }

    #[test]
    fn the_visit_comes_from_the_cookie_on_the_web_and_the_header_in_the_api() {
        let t = Token::generate();
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("a=b; mb_demo={}; c=d", t.encode())).unwrap(),
        );
        assert_eq!(visit_token(&h, false), Some(t.clone()));
        assert_eq!(visit_token(&h, true), None);
        let mut h = HeaderMap::new();
        h.insert("x-demo-visit", HeaderValue::from_str(&t.encode()).unwrap());
        assert_eq!(visit_token(&h, true), Some(t));
        assert_eq!(visit_token(&h, false), None);
    }

    #[test]
    fn the_address_prefers_cloudflare_then_the_peer() {
        let mut h = HeaderMap::new();
        assert_eq!(address(&h, None), b"unknown");
        assert_eq!(
            address(&h, Some(&PeerAddress("127.0.0.1".into()))),
            b"127.0.0.1"
        );
        h.insert("cf-connecting-ip", HeaderValue::from_static("198.51.100.7"));
        assert_eq!(
            address(&h, Some(&PeerAddress("127.0.0.1".into()))),
            b"198.51.100.7"
        );
    }

    #[test]
    fn the_school_day_is_algiers_time() {
        // 2026-12-01T23:30:00Z is already the 2nd in Algiers (UTC+1).
        let ms = DateTime::parse_from_rfc3339("2026-12-01T23:30:00Z")
            .unwrap()
            .timestamp_millis() as u64;
        assert_eq!(
            school_today(ms),
            NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
        );
    }
}
