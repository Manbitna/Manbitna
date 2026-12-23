//! Shared HTTP test harness for feature 004 integration tests.
#![allow(dead_code)]

use std::sync::Arc;

use access_tests::attendance::{Who, start};
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{MemoryTimetableQueue, TimetableQueue};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use chrono::NaiveDate;
use db::tokio_postgres::Client;
use http_body_util::BodyExt as _;
use seed::ids;
use serde_json::Value;
use tower::ServiceExt as _;
use uuid::Uuid;

pub struct AttendanceSite {
    pub app: Router,
    pub db: Arc<TestDb>,
    #[allow(dead_code, reason = "used by the suites that upload media")]
    pub photos: Arc<MemoryLogoStore>,
}

pub struct HttpReply {
    pub status: StatusCode,
    pub body: String,
    pub headers: HeaderMap,
}

impl HttpReply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|_| panic!("not JSON ({}): {}", self.status, self.body))
    }
}

struct SiteSource(Arc<TestDb>);
struct SiteHolder(Client);

impl Holder for SiteHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for SiteSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(SiteHolder(self.0.app().await))) })
    }
}

struct SiteNoMail;

impl EmailQueue for SiteNoMail {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

impl AttendanceSite {
    pub async fn start() -> Option<Self> {
        Self::start_with_config(Config::default()).await
    }

    pub async fn start_with_config(config: Config) -> Option<Self> {
        let db = Arc::new(start().await?);
        let photos = Arc::new(MemoryLogoStore::default());
        let services = Services {
            settings: Settings {
                app_origin: "http://localhost:8787".into(),
                otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into(),
            },
            mailer: Arc::new(DevMailer::new(|_| {})),
            inbox: None,
            invitations: InvitationSender::new(Arc::new(SiteNoMail), Quota::default()),
            profile_photos: Some(photos.clone()),
            logos: Arc::new(MemoryLogoStore::default()),
            code_limiter: Arc::new(Unlimited),
            background: Arc::new(Inline),
            pdf: std::sync::Arc::new(app::pdf::FakePdf),
        };
        let shared: TimetableQueue = Arc::new(MemoryTimetableQueue::default());
        let app = router(config)
            .layer(axum::Extension(Db::new(SiteSource(db.clone()))))
            .layer(axum::Extension(services))
            .layer(axum::Extension(shared));
        Some(Self { app, db, photos })
    }

    /// The database handle background jobs use (queue consumers, sweeps), on this site's test database.
    #[allow(dead_code, reason = "used by the suites that run jobs")]
    pub fn jobs_db(&self) -> Db {
        Db::new(SiteSource(self.db.clone()))
    }

    pub async fn token_for(&self, who: Who) -> String {
        let tok = Token::generate();
        let hash = tok.hash().to_vec();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'android', now() + interval '30 days' \
                   FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&who.membership(), &hash],
            )
            .await
            .expect("insert auth_session");
        tok.encode()
    }

    pub async fn web_cookie_for(&self, who: Who) -> String {
        let tok = Token::generate();
        let hash = tok.hash().to_vec();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' \
                   FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&who.membership(), &hash],
            )
            .await
            .expect("insert web auth_session");
        format!("__Host-mb_session={}", tok.encode())
    }

    pub async fn api(&self, who: Who, method: Method, path_suffix: &str, body: Option<Value>) -> HttpReply {
        let token = self.token_for(who).await;
        let uri = format!("/api/v1/m/{}{}", who.membership(), path_suffix);
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {token}"));
        let req_body = if let Some(v) = body {
            builder = builder.header("content-type", "application/json");
            Body::from(v.to_string())
        } else {
            Body::empty()
        };
        let resp = self.app.clone().oneshot(builder.body(req_body).unwrap()).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        HttpReply {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            headers,
        }
    }

    pub async fn web(&self, who: Who, method: Method, path: &str, form_body: Option<&str>) -> HttpReply {
        let cookie = self.web_cookie_for(who).await;
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("cookie", cookie)
            .header("origin", "http://localhost:8787");
        let req_body = if let Some(f) = form_body {
            builder = builder.header("content-type", "application/x-www-form-urlencoded");
            Body::from(f.to_string())
        } else {
            Body::empty()
        };
        let resp = self.app.clone().oneshot(builder.body(req_body).unwrap()).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        HttpReply {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            headers,
        }
    }

    /// A web request with the headers a browser adds on its own: a prefetch's `Sec-Purpose`, a
    /// navigation's fetch metadata, `HX-Request`.
    pub async fn web_with(&self, who: Who, method: Method, path: &str, extra: &[(&str, &str)], form_body: Option<&str>) -> HttpReply {
        let cookie = self.web_cookie_for(who).await;
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("cookie", cookie)
            .header("origin", "http://localhost:8787");
        for (name, value) in extra {
            builder = builder.header(*name, *value);
        }
        let req_body = if let Some(f) = form_body {
            builder = builder.header("content-type", "application/x-www-form-urlencoded");
            Body::from(f.to_string())
        } else {
            Body::empty()
        };
        let resp = self.app.clone().oneshot(builder.body(req_body).unwrap()).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        HttpReply {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            headers,
        }
    }

    /// Inserts Amina's Sunday pair (08:00 «الأولى أ», 10:00 «الثالثة أ») on `date`.
    pub async fn seed_amina_sessions(&self, date: NaiveDate) -> (Uuid, Uuid) {
        let s1 = new_id();
        let s2 = new_id();
        let g1 = seed::scheduling::groups::ids::SIDR_FIRST_A;
        let g2 = seed::scheduling::groups::ids::SIDR_THIRD_A;
        let amina = seed::scheduling::staff::ids::STAFF_SIDR_AMINA;
        let school = ids::SIDR;
        self.db
            .owner
            .execute(
                "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
                 VALUES ($1, $3, $4, $6, TIME '08:00', TIME '09:00', $7, 'scheduled', 'one_off'), \
                        ($2, $3, $5, $6, TIME '10:00', TIME '11:00', $7, 'scheduled', 'one_off')",
                &[&s1, &s2, &school, &g1, &g2, &date, &amina],
            )
            .await
            .expect("seed amina sessions");
        (s1, s2)
    }
}
