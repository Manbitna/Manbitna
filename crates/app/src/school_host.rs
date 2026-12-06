//! Production school addresses. The hostname narrows a request; it never supplies database context.

use axum::extract::{Request, State};
use axum::http::{HeaderMap, Uri, header};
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
    pub slug: String,
    zone: String,
    email_identity: Option<db::context::SchoolEmailIdentity>,
}

impl SchoolHost {
    pub(crate) fn email_identity(&self, origin: &WebOrigin) -> Option<crate::mail::SchoolIdentity> {
        self.email_identity.as_ref().map(|school| crate::mail::SchoolIdentity {
            name_ar: school.name_ar.clone(),
            name_latin: school.name_latin.clone(),
            palette_id: school.palette_id.clone(),
            logo_url: school.logo_object_key.as_ref().map(|key| format!("{}/logos/{key}", origin.for_school(&self.slug).trim_end_matches('/'))),
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        })
    }

    pub(crate) fn includes(&self, membership: &db::context::MembershipChoice) -> bool {
        membership.membership_id.is_some() && membership.school_slug.as_deref() == Some(&self.slug)
    }

    pub(crate) fn home(&self, slug: &str, role: domain::Role) -> String {
        let path = crate::page::home_path(slug, role);
        if self.slug == slug {
            path
        } else {
            format!("{}{path}", school_origin(&self.zone, slug))
        }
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
    if req.uri().scheme_str() == Some("http") {
        if !matches!(
            *req.method(),
            axum::http::Method::GET | axum::http::Method::HEAD
        ) {
            return Err(problem(ProblemCode::Forbidden));
        }
        let target = format!(
            "https://{host}{}",
            req.uri().path_and_query().map_or("/", |p| p.as_str())
        );
        return Ok(Redirect::permanent(&target).into_response());
    }

    let mut email_identity = None;
    if let Some(rest) = path.strip_prefix("/s/") {
        if rest.split('/').next() != Some(slug) {
            return Err(missing());
        }
        // The matching role handler checks both school and live membership in its usual transaction.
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
                | "/.well-known/apple-app-site-association"
        ) || ["/i/", "/inbox/open/", "/logos/"]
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
    req.extensions_mut().insert(SchoolHost {
        slug: slug.into(),
        zone,
        email_identity,
    });
    Ok(next.run(req).await)
}
