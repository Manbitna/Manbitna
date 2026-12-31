//! Configuration for the browser's privacy-limited Sentry transport (feature 032).
use std::sync::Arc;

use uuid::Uuid;

use crate::obs::RequestFacts;

#[derive(Debug)]
pub struct BrowserTelemetry {
    pub(crate) origin: String,
    endpoint: String,
    revision: String,
}

impl BrowserTelemetry {
    /// Accept only a public, hosted Sentry DSN. The origin is also used in a CSP header.
    pub fn production(environment: &str, dsn: &str, revision: &str) -> Option<Arc<Self>> {
        if cfg!(feature = "demo") || environment != "production" {
            return None;
        }
        let (key, address) = dsn.strip_prefix("https://")?.split_once('@')?;
        let (host, project) = address.split_once('/')?;
        let (org, domain) = host.strip_prefix('o')?.split_once('.')?;
        if key.len() != 32
            || !key.bytes().all(|c| c.is_ascii_hexdigit())
            || org.is_empty()
            || !org.bytes().all(|c| c.is_ascii_digit())
            || !matches!(
                domain,
                "ingest.sentry.io" | "ingest.us.sentry.io" | "ingest.de.sentry.io"
            )
            || project.is_empty()
            || !project.bytes().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        let origin = format!("https://{host}");
        let endpoint =
            format!("{origin}/api/{project}/envelope/?sentry_version=7&sentry_key={key}");
        let revision = if revision.len() <= 40 && revision.bytes().all(|c| c.is_ascii_hexdigit()) {
            revision.to_owned()
        } else {
            String::new()
        };
        Some(Arc::new(Self {
            origin,
            endpoint,
            revision,
        }))
    }
}

#[derive(Clone)]
pub struct BrowserRequest {
    pub(crate) config: Arc<BrowserTelemetry>,
    id: Uuid,
    facts: RequestFacts,
}

impl BrowserRequest {
    pub fn new(config: Arc<BrowserTelemetry>, id: Uuid, facts: RequestFacts) -> Self {
        Self { config, id, facts }
    }

    pub(crate) fn page(&self) -> BrowserPage {
        BrowserPage {
            endpoint: self.config.endpoint.clone(),
            revision: self.config.revision.clone(),
            request_id: self.id.to_string(),
            screen: self
                .facts
                .route()
                .map_or_else(|| "unmatched".into(), |route| route.as_str().to_owned()),
            user: self.user(),
        }
    }

    /// FR-042: only once a request has entered a school.
    fn user(&self) -> Option<BrowserUser> {
        let (account, email) = self.facts.account()?;
        let (_, membership, role) = self.facts.actor()?;
        Some(BrowserUser {
            account,
            email,
            membership,
            school: self.facts.school()?,
            role,
        })
    }
}

pub struct BrowserPage {
    pub endpoint: String,
    pub revision: String,
    pub request_id: String,
    pub screen: String,
    pub user: Option<BrowserUser>,
}

pub struct BrowserUser {
    pub account: Uuid,
    pub email: String,
    pub membership: Uuid,
    pub school: Uuid,
    pub role: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Extension,
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;

    const DSN: &str = "https://0123456789abcdef0123456789abcdef@o42.ingest.us.sentry.io/123";

    #[test]
    fn production_accepts_only_the_public_sentry_endpoint() {
        for environment in ["demo", "staging", "dev", ""] {
            assert!(BrowserTelemetry::production(environment, DSN, "abcdef12").is_none());
        }
        for dsn in [
            "",
            "http://0123456789abcdef0123456789abcdef@o42.ingest.us.sentry.io/123",
            "https://0123456789abcdef0123456789abcdef@o42.ingest.us.sentry.io.evil.test/123",
            "https://0123456789abcdef0123456789abcdef@o42.ingest.us.sentry.io/123?name=fixture",
        ] {
            assert!(BrowserTelemetry::production("production", dsn, "abcdef12").is_none());
        }
        #[cfg(feature = "demo")]
        assert!(BrowserTelemetry::production("production", DSN, "abcdef12").is_none());
    }

    #[test]
    fn a_page_names_the_signed_in_person_only_inside_a_school() {
        let config = BrowserTelemetry {
            origin: String::new(),
            endpoint: String::new(),
            revision: String::new(),
        };
        let facts = RequestFacts::default();
        let request = BrowserRequest::new(Arc::new(config), Uuid::nil(), facts.clone());
        assert!(request.page().user.is_none());
        facts.set_school(Uuid::from_u128(1));
        facts.set_actor(Uuid::from_u128(2), Uuid::from_u128(3), "director");
        facts.set_account(Uuid::from_u128(4), "someone@example.test");
        let user = request.page().user.unwrap();
        assert_eq!(
            (user.account, user.email.as_str(), user.membership, user.school, user.role),
            (Uuid::from_u128(4), "someone@example.test", Uuid::from_u128(3), Uuid::from_u128(1), "director")
        );
    }

    #[tokio::test]
    async fn reporter_and_connect_policy_are_only_rendered_when_configured() {
        let request = || {
            Request::builder()
                .uri("/missing-test-route")
                .body(Body::empty())
                .unwrap()
        };
        let router = crate::router(crate::Config::default());
        let response = router.clone().oneshot(request()).await.unwrap();
        assert!(
            !response.headers()["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("connect-src")
        );
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(!String::from_utf8_lossy(&body).contains("browser-telemetry.js"));

        #[cfg(not(feature = "demo"))]
        {
            let config = BrowserTelemetry::production("production", DSN, "abcdef12").unwrap();
            let response = router
                .layer(Extension(config))
                .oneshot(request())
                .await
                .unwrap();
            let request_id = response.headers()["x-request-id"]
                .to_str()
                .unwrap()
                .to_owned();
            assert!(
                response.headers()["content-security-policy"]
                    .to_str()
                    .unwrap()
                    .contains("connect-src 'self' https://o42.ingest.us.sentry.io")
            );
            assert_eq!(response.headers()["x-manbitna-problem-code"], "not_found");
            let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            let body = String::from_utf8_lossy(&body);
            assert!(body.contains("browser-telemetry.js"));
            assert!(body.contains(&format!("data-request-id=\"{request_id}\"")));
            assert!(body.contains("data-report-problem=\"not_found\""));
            assert!(!body.contains("missing-test-route"));
        }
    }

    #[test]
    fn sheet_photo_templates_opt_out_of_session_replay() {
        let marker = "{% block browser_telemetry_options %} data-skip-replay{% endblock %}";
        let templates = [
            ("office/scan.html", include_str!("../templates/office/scan.html")),
            ("paper/sheet.html", include_str!("../templates/paper/sheet.html")),
            ("paper/memorise.html", include_str!("../templates/paper/memorise.html")),
            ("paper/extras.html", include_str!("../templates/paper/extras.html")),
            ("paper/check_in.html", include_str!("../templates/paper/check_in.html")),
        ];
        for (name, body) in templates {
            assert!(body.contains(marker), "{name} must disable session replay (063 FR-022)");
        }
    }
}
