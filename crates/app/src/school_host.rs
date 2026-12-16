//! Production school addresses. The hostname narrows a request; it never supplies database context.

use std::cell::RefCell;
use std::fmt::Display;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};

use crate::http::{Db, Problem, ProblemCode};

#[derive(Clone, Debug)]
pub struct WebOrigin {
    base: String,
    zone: Option<String>,
    school_hosts: bool,
}

impl WebOrigin {
    pub fn production(origin: &str, school_hosts: bool) -> Result<Self, &'static str> {
        let zone = origin
            .strip_suffix('/')
            .unwrap_or(origin)
            .strip_prefix("https://")
            .filter(|s| s.len() <= 253 && s.contains('.') && s.split('.').all(dns_label))
            .ok_or("production APP_ORIGIN must be an HTTPS DNS origin without a port or path")?;
        Ok(Self {
            base: format!("https://{zone}"),
            zone: Some(zone.into()),
            school_hosts,
        })
    }

    pub(crate) fn zone(&self) -> Option<(&str, bool)> {
        self.zone.as_deref().map(|zone| (zone, self.school_hosts))
    }

    pub fn for_school(&self, slug: &str) -> String {
        match self.zone() {
            Some((zone, true)) => school_origin(zone, slug),
            _ => self.base.clone(),
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub(crate) fn school_home_url(&self, slug: &str, role: domain::Role) -> String {
        match self.zone() {
            Some((zone, true)) => format!("{}/{}/", school_origin(zone, slug), role.as_str()),
            _ => format!(
                "{}/s/{slug}/{}/",
                self.base.trim_end_matches('/'),
                role.as_str()
            ),
        }
    }
}

impl From<String> for WebOrigin {
    fn from(base: String) -> Self {
        Self {
            base,
            zone: None,
            school_hosts: false,
        }
    }
}

impl From<&str> for WebOrigin {
    fn from(base: &str) -> Self {
        Self::from(base.to_owned())
    }
}

fn school_origin(zone: &str, slug: &str) -> String {
    format!("https://{slug}.{zone}")
}

#[derive(Clone, Debug)]
pub struct SchoolHost {
    slug: Arc<str>,
    zone: String,
    email_identity: Option<db::context::SchoolEmailIdentity>,
}

impl SchoolHost {
    /// Only populated on public and account routes by the validated host lookup.
    pub(crate) fn branding(&self) -> Option<&db::context::SchoolEmailIdentity> {
        self.email_identity.as_ref()
    }

    pub(crate) fn slug(&self) -> &str {
        &self.slug
    }

    pub(crate) fn email_identity(&self, origin: &WebOrigin) -> Option<crate::mail::SchoolIdentity> {
        self.email_identity
            .as_ref()
            .map(|school| crate::mail::SchoolIdentity {
                name_ar: school.name_ar.clone(),
                name_latin: school.name_latin.clone(),
                palette_id: school.palette_id.clone(),
                logo_url: school.logo_object_key.as_ref().map(|key| {
                    format!(
                        "{}/logos/{key}",
                        origin.for_school(&self.slug).trim_end_matches('/')
                    )
                }),
                contact_phone: None,
                contact_email: None,
                contact_address: None,
            })
    }

    pub(crate) fn includes(&self, membership: &db::context::MembershipChoice) -> bool {
        membership.membership_id.is_some()
            && membership.school_slug.as_deref() == Some(self.slug.as_ref())
    }

    pub(crate) fn local_path<'a>(&self, path: &'a str) -> &'a str {
        legacy_path(path, &self.slug).unwrap_or(path)
    }

    pub(crate) fn home(&self, slug: &str, role: domain::Role) -> String {
        let path = format!("/{}/", role.as_str());
        if self.slug.as_ref() == slug {
            path
        } else {
            format!("{}{path}", school_origin(&self.zone, slug))
        }
    }
}

thread_local! {
    static PATH_SCHOOL: RefCell<Option<Arc<str>>> = const { RefCell::new(None) };
}

/// Format a role path like `/teacher/registers` for the current browser address.
pub(crate) fn school_path(slug: &str, path: impl Display) -> String {
    let short = PATH_SCHOOL.with(|school| school.borrow().as_deref() == Some(slug));
    if short {
        path.to_string()
    } else {
        format!("/s/{slug}{path}")
    }
}

/// Like the CSP nonce, the rendering context follows the request on every poll.
/// The role handlers still take their school and permissions from the database.
async fn with_school_paths<F: Future>(slug: Arc<str>, future: F) -> F::Output {
    struct Restore(Option<Arc<str>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PATH_SCHOOL.with(|school| school.replace(self.0.take()));
        }
    }
    let mut future = pin!(future);
    poll_fn(|cx| {
        let _restore = Restore(PATH_SCHOOL.with(|school| school.replace(Some(slug.clone()))));
        future.as_mut().poll(cx)
    })
    .await
}

fn legacy_path<'a>(path: &'a str, slug: &str) -> Option<&'a str> {
    let tail = path.strip_prefix("/s/")?.strip_prefix(slug)?;
    match tail.as_bytes().first() {
        None => Some("/"),
        Some(b'/') => Some(tail),
        _ => None,
    }
}

pub(crate) fn on_school_host() -> bool {
    PATH_SCHOOL.with(|school| school.borrow().is_some())
}

pub(crate) fn is_role_path(path: &str) -> bool {
    path.strip_prefix('/')
        .and_then(|path| path.split('/').next())
        .and_then(domain::Role::parse)
        .is_some()
}

fn with_query(path: &str, uri: &Uri) -> String {
    match uri.query() {
        Some(query) => format!("{path}?{query}"),
        None => path.to_owned(),
    }
}

fn dns_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn authority<'a>(uri: &'a Uri, headers: &'a HeaderMap) -> Option<&'a str> {
    let port = if uri.scheme_str() == Some("http") {
        ":80"
    } else {
        ":443"
    };
    let mut hosts = headers.get_all(header::HOST).iter();
    let host = match hosts.next() {
        Some(h) => Some(h.to_str().ok()?),
        None => None,
    };
    if hosts.next().is_some() {
        return None;
    }
    let host = host.map(|h| h.strip_suffix(port).unwrap_or(h));
    let url = uri
        .authority()
        .map(|a| a.as_str())
        .map(|a| a.strip_suffix(port).unwrap_or(a));
    match (url, host) {
        (Some(a), Some(h)) if !a.eq_ignore_ascii_case(h) => None,
        _ => url.or(host),
    }
}

pub(crate) async fn route(
    State((zone, enabled)): State<(String, bool)>,
    mut req: Request,
    next: Next,
) -> Result<Response, Problem> {
    let path = req.uri().path();
    let headers = req.headers();
    let problem = |code| Problem::for_request(code, path, headers);
    let missing = || problem(ProblemCode::NotFound);
    let host = authority(req.uri(), headers)
        .ok_or_else(missing)?
        .to_ascii_lowercase();
    if host == zone {
        return Ok(next.run(req).await);
    }
    if !enabled {
        return Err(missing());
    }
    let slug = host
        .strip_suffix(&zone)
        .and_then(|s| s.strip_suffix('.'))
        .filter(|s| {
            (3..=40).contains(&s.len())
                && dns_label(s)
                && !s.starts_with("xn--")
                && !matches!(*s, "demo" | "staging" | "send" | "rsend" | "www")
        })
        .ok_or_else(missing)?;
    let read = matches!(*req.method(), Method::GET | Method::HEAD);
    if req.uri().scheme_str() == Some("http") {
        if !read {
            return Err(problem(ProblemCode::Forbidden));
        }
        let target = format!(
            "https://{host}{}",
            req.uri().path_and_query().map_or("/", |p| p.as_str())
        );
        return Ok(Redirect::permanent(&target).into_response());
    }

    let mut email_identity = None;
    if path.starts_with("/s/") {
        let local = legacy_path(path, slug).ok_or_else(missing)?;
        if !is_role_path(local) && !(read && local == "/") {
            return Err(missing());
        }
        if read {
            if !local[1..].contains('/') && local != "/" {
                let home = format!("{local}/");
                return Ok(Redirect::permanent(&with_query(&home, req.uri())).into_response());
            }
            return Ok(Redirect::permanent(&with_query(local, req.uri())).into_response());
        }
        // Open forms and queued writes can still reach the original same-school handler.
    } else if is_role_path(path) {
        let mut uri = req.uri().clone().into_parts();
        let internal_path = format!(
            "/s/{slug}{}",
            req.uri().path_and_query().map_or(path, |p| p.as_str())
        );
        uri.path_and_query = Some(internal_path.parse().map_err(|_| missing())?);
        *req.uri_mut() = Uri::from_parts(uri).map_err(|_| missing())?;
    } else {
        let public_or_account = matches!(
            path,
            "/" | "/sign-in"
                | "/sign-in/code"
                | "/choose"
                | "/account"
                | "/account/preferences"
                | "/account/sign-out"
                | "/account/sign-out-all"
                | "/account/mcp-tokens"
                | "/mcp"
                | "/.well-known/apple-app-site-association"
        ) || (read
            && matches!(path, "/school.webmanifest" | "/school-touch.png"))
            || ["/account/mcp-tokens/", "/i/", "/inbox/open/", "/logos/"]
                .iter()
                .any(|prefix| path.starts_with(prefix));
        if !public_or_account {
            return Err(missing());
        }
        let db = req.extensions().get::<Db>().ok_or_else(|| {
            problem(ProblemCode::Internal).with_cause("school address lookup requires DB")
        })?;
        let internal = |e: db::Error| problem(ProblemCode::Internal).with_cause(e);
        let conn = db.lease().await.map_err(internal)?;
        let school = db::context::school_email_identity(&*conn, slug)
            .await
            .map_err(internal)?
            .ok_or_else(missing)?;
        if let Some(key) = path.strip_prefix("/logos/")
            && !key.starts_with(&format!("{}-", school.id))
        {
            return Err(missing());
        }
        email_identity = Some(school);
    }
    let slug: Arc<str> = slug.into();
    req.extensions_mut().insert(SchoolHost {
        slug: slug.clone(),
        zone,
        email_identity,
    });
    Ok(with_school_paths(slug, next.run(req)).await)
}
