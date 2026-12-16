//! User stories 6 and 7 over HTTP, against the real router, templates and migrations (feature 001
//! T076 to T077, T080 to T081, T084 usage page): sensitive permission grants on web and API (with the
//! cover-desk exception), the sensitive areas that open only with their own grant, support grants, and
//! the operator console (schools from metadata, people under a grant, usage with its 70% alert).
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

// The harness below is shared in shape with us1.rs; each test file uses part of it.
#![allow(dead_code)]

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::seed::ids;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{
    DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota,
    render_invitation,
};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct TestSource(Arc<TestDb>);
struct TestHolder(Client);

impl Holder for TestHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for TestSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestHolder(self.0.app().await))) })
    }
}

/// Sends an invitation at once through the dev mailer (no queue, no quota), like the devserver.
struct InlineQueue(DevMailer);

impl EmailQueue for InlineQueue {
    fn enqueue<'a>(
        &'a self,
        m: &'a QueuedInvitation,
        _delay: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string()))
                .map_err(|e| QueueError(e.to_string()))?;
            self.0
                .send(&email)
                .await
                .map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    mailer: DevMailer,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings {
            app_origin: "http://localhost:8787".into(),
            otp_pepper: "test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let app = router(Config::default())
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services));
    Some(Site { app, mailer, db })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> String {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
    }
    /// The `name=value` pair of a `Set-Cookie` header.
    fn cookie(&self) -> String {
        self.header("set-cookie")
            .split(';')
            .next()
            .unwrap_or_default()
            .to_string()
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        let mut b = Request::builder().uri(uri);
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, body: &str) -> Reply {
        let mut b = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin");
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        self.send(b.body(Body::from(body.to_string())).unwrap())
            .await
    }

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        if !token.is_empty() {
            b = b.header("authorization", format!("Bearer {token}"));
        }
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(b.body(body).unwrap()).await
    }

    /// A live web session of the membership's account (as sign-in leaves it); returns the cookie.
    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
    }

    async fn token_for(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' \
                   FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        token.encode()
    }

    /// The six-digit code in the last email to `to`.
    fn last_code(&self, to: &str) -> String {
        let mail = self
            .mailer
            .outbox()
            .into_iter()
            .rev()
            .find(|e| e.to == to)
            .expect("a code email");
        let text = mail.text;
        let digits: Vec<char> = text.chars().collect();
        (0..digits.len().saturating_sub(5))
            .map(|i| digits[i..i + 6].iter().collect::<String>())
            .find(|w| w.chars().all(|c| c.is_ascii_digit()))
            .expect("six digits in the email")
    }

    /// The invitation token in the last invitation email to `to`.
    fn last_link_token(&self, to: &str) -> String {
        let mail = self
            .mailer
            .outbox()
            .into_iter()
            .rev()
            .find(|e| e.to == to)
            .expect("an invitation email");
        let at = mail.text.find("/i/").expect("a link") + 3;
        mail.text[at..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect()
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

const MEMBERSHIP_BODY: &str =
    "reason=%D8%A7%D9%86%D8%AA%D9%87%D8%A7%D8%A1+%D8%A7%D9%84%D8%B9%D9%82%D8%AF";

fn end_path(school_role: &str, membership: Uuid) -> String {
    format!("/s/sidr/{school_role}/admin/memberships/{membership}/end")
}

fn bare(cookie: &str) -> String {
    cookie.replace("__Host-mb_session=", "")
}

const REASON: &str = "مسؤولة عن الرسوم هذا الفصل";

impl Site {
    /// A live session of the platform operator, as sign-in leaves it; returns the cookie.
    async fn operator_cookie(&self) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
                &[&ids::ACCOUNT_OPERATOR, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        format!("__Host-mb_session={}", token.encode())
    }

    async fn grant_id(&self, membership: Uuid, permission: &str) -> Uuid {
        self.db
            .owner
            .query_one(
                "SELECT id FROM permission_grants WHERE membership_id = $1 AND permission = $2::text::permission \
                  AND revoked_at IS NULL",
                &[&membership, &permission],
            )
            .await
            .unwrap()
            .get(0)
    }

    async fn count(&self, sql: &str) -> i64 {
        self.db.owner.query_one(sql, &[]).await.unwrap().get(0)
    }
}

fn grant_body(membership: Uuid, permission: &str, reason: &str) -> String {
    format!(
        "membership_id={membership}&permission={permission}&reason={}&ends_on=",
        enc(reason)
    )
}

const YUSUF_AREA: &str = "/s/sidr/administrator/finance";

// ---------------------------------------------------------------------------------------------
// US6: grants, web

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_grants_page_is_for_those_who_manage_roles_and_grants_open_only_their_own_area() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let yusuf = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;

    // The page: the director opens it; the administrator (no manage_roles) and the teacher do not.
    let page = site.get("/s/sidr/director/admin/grants", &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(
        page.body.contains("الصلاحيات الحسّاسة") && page.body.contains("role default"),
        "{}",
        page.body
    );
    assert_eq!(
        site.get("/s/sidr/administrator/admin/grants", &yusuf)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get("/s/sidr/teacher/admin/grants", &amina)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get("/s/sidr/director/admin/grants", "").await.status,
        StatusCode::SEE_OTHER,
        "to sign-in"
    );

    // Before: neither area opens for the administrator.
    assert_eq!(
        site.get(&format!("{YUSUF_AREA}/tuition"), &yusuf)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get(&format!("{YUSUF_AREA}/pay"), &yusuf).await.status,
        StatusCode::FORBIDDEN
    );

    // A reason is required: nothing is granted without one.
    let bare = site
        .form(
            "/s/sidr/director/admin/grants",
            &director,
            &grant_body(ids::MEMBERSHIP_SIDR_YUSUF, "tuition", "  "),
        )
        .await;
    assert_eq!(bare.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bare.body.contains("اكتب السبب"));
    assert_eq!(
        site.get(&format!("{YUSUF_AREA}/tuition"), &yusuf)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Tuition without salary visibility: tuition opens, teacher pay stays refused.
    let granted = site
        .form(
            "/s/sidr/director/admin/grants",
            &director,
            &grant_body(ids::MEMBERSHIP_SIDR_YUSUF, "tuition", REASON),
        )
        .await;
    assert_eq!(granted.status, StatusCode::SEE_OTHER);
    assert_eq!(
        granted.header("location"),
        "/s/sidr/director/admin/grants?notice=grant-created"
    );
    let tuition = site.get(&format!("{YUSUF_AREA}/tuition"), &yusuf).await;
    assert_eq!(tuition.status, StatusCode::OK);
    assert!(
        tuition.body.contains("Frais de scolarité"),
        "Yusuf reads French"
    );
    let forbidden = site.get(&format!("{YUSUF_AREA}/pay"), &yusuf).await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
    assert!(
        !forbidden.body.contains("Paie des enseignants"),
        "a refused page shows nothing of the area"
    );
    // 012 FR-050: while 006/007 are not built, no home links to either area.
    let home = site.get("/s/sidr/administrator/", &yusuf).await;
    assert!(!home.body.contains("data-area="));
    // A teacher never reaches either area, whatever the URL.
    assert_eq!(
        site.get("/s/sidr/teacher/finance/tuition", &amina)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // The director may not open the pay area by default; granting salary visibility opens it.
    assert_eq!(
        site.get("/s/sidr/director/finance/pay", &director)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let own = site
        .form(
            "/s/sidr/director/admin/grants",
            &director,
            &grant_body(ids::MEMBERSHIP_SIDR_DIRECTOR, "salary_visibility", REASON),
        )
        .await;
    assert_eq!(own.status, StatusCode::SEE_OTHER);
    assert_eq!(
        site.get("/s/sidr/director/finance/pay", &director)
            .await
            .status,
        StatusCode::OK
    );

    // Granting the same permission again, or one that means nothing for the role, is explained.
    let again = site
        .form(
            "/s/sidr/director/admin/grants",
            &director,
            &grant_body(ids::MEMBERSHIP_SIDR_YUSUF, "tuition", REASON),
        )
        .await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(again.body.contains("يملك الشخص هذه الصلاحية بالفعل"));
    let guardian = site
        .form(
            "/s/sidr/director/admin/grants",
            &director,
            &grant_body(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "tuition", REASON),
        )
        .await;
    assert_eq!(guardian.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(guardian.body.contains("لا تنطبق على دور هذا الشخص"));

    // Revoking needs a reason too, and closes the area at the next request.
    let id = site.grant_id(ids::MEMBERSHIP_SIDR_YUSUF, "tuition").await;
    let path = format!("/s/sidr/director/admin/grants/{id}/revoke");
    assert_eq!(
        site.form(&path, &director, "reason=").await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.get(&format!("{YUSUF_AREA}/tuition"), &yusuf)
            .await
            .status,
        StatusCode::OK,
        "nothing changed"
    );
    let revoked = site
        .form(&path, &director, &format!("reason={}", enc("انتهت المهمة")))
        .await;
    assert_eq!(revoked.status, StatusCode::SEE_OTHER);
    assert_eq!(
        site.get(&format!("{YUSUF_AREA}/tuition"), &yusuf)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(&path, &director, "reason=again+and+again")
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // The administrator cannot grant; the audit trail lists the revocation with its reason.
    let by_admin = site
        .form(
            "/s/sidr/administrator/admin/grants",
            &yusuf,
            &grant_body(ids::MEMBERSHIP_SIDR_YUSUF, "tuition", REASON),
        )
        .await;
    assert_eq!(by_admin.status, StatusCode::FORBIDDEN);
    let audit = site
        .get(
            "/s/sidr/director/admin/audit?action=grant.revoked",
            &director,
        )
        .await;
    assert!(audit.body.contains("انتهت المهمة"));
}

// ---------------------------------------------------------------------------------------------
// US6: grants, API, and the cover-desk exception

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn grants_on_the_api_with_the_cover_desk_exception_and_the_last_manager_guard() {
    let Some(site) = site().await else { return };
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let yusuf = site.token_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let amina = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let base = |m: Uuid| format!("/api/v1/m/{m}/admin/grants");
    let (d, y, a) = (
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        ids::MEMBERSHIP_SIDR_YUSUF,
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
    );

    // The list and the create need manage_roles.
    let list = site.api(Method::GET, &base(d), &director, None).await;
    assert_eq!(list.status, StatusCode::OK);
    assert!(
        list.json()["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["permission"] == "manage_roles")
    );
    assert_eq!(
        site.api(Method::GET, &base(y), &yusuf, None).await.status,
        StatusCode::FORBIDDEN
    );
    let denied = site
        .api(
            Method::POST,
            &base(y),
            &yusuf,
            Some(json!({"membership_id": y, "permission": "tuition", "reason": REASON})),
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.json()["code"], "forbidden");

    let created = site
        .api(
            Method::POST,
            &base(d),
            &director,
            Some(json!({"membership_id": y, "permission": "tuition", "reason": REASON})),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let grant = created.json();
    assert_eq!(
        (grant["permission"].as_str(), grant["state"].as_str()),
        (Some("tuition"), Some("active"))
    );
    let missing = site
        .api(
            Method::POST,
            &base(d),
            &director,
            Some(json!({"membership_id": y, "permission": "salary_visibility", "reason": " "})),
        )
        .await;
    assert_eq!(missing.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(missing.json()["errors"]["reason"].is_string());
    let nonsense = site
        .api(
            Method::POST,
            &base(d),
            &director,
            Some(json!({"membership_id": y, "permission": "root", "reason": REASON})),
        )
        .await;
    assert_eq!(nonsense.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The cover-desk exception: Yusuf holds no manage_roles but is the cover desk (an administrator).
    let group = access_tests::new_id();
    let ends_at = (chrono::Utc::now() + chrono::Duration::days(2)).to_rfc3339();
    let cover = json!({"membership_id": a, "permission": "cover_announcements", "reason": REASON,
                       "ends_at": ends_at, "scope": {"group_id": group}});
    let desk = site
        .api(Method::POST, &base(y), &yusuf, Some(cover.clone()))
        .await;
    assert_eq!(desk.status, StatusCode::CREATED, "{}", desk.body);
    assert_eq!(desk.json()["scope"]["group_id"], json!(group));
    // Not the exception: no end, or no group, or another permission; and a teacher is not the desk.
    for (key, value) in [
        ("ends_at", json!(null)),
        ("scope", json!(null)),
        ("permission", json!("contact_visibility")),
    ] {
        let mut body = cover.clone();
        body[key] = value;
        let refused = site.api(Method::POST, &base(y), &yusuf, Some(body)).await;
        assert_eq!(
            refused.status,
            StatusCode::FORBIDDEN,
            "{key}: {}",
            refused.body
        );
    }
    assert_eq!(
        site.api(Method::POST, &base(a), &amina, Some(cover))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    // The creation is audited with the desk's route.
    let route: serde_json::Value = site
        .db
        .owner
        .query_one(
            "SELECT changes -> 'route' FROM audit_events WHERE action = 'grant.created' AND actor_membership_id = $1",
            &[&y],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(route, json!([null, "cover_desk"]));

    // Revocation: a reason, then 200; the cover desk may not revoke, only a manager.
    let id = grant["grant_id"].as_str().unwrap();
    let revoke = format!("{}/{id}/revoke", base(d));
    assert_eq!(
        site.api(
            Method::POST,
            &revoke,
            &director,
            Some(json!({"reason": ""}))
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.api(
            Method::POST,
            &format!("{}/{id}/revoke", base(y)),
            &yusuf,
            Some(json!({"reason": REASON}))
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let revoked = site
        .api(
            Method::POST,
            &revoke,
            &director,
            Some(json!({"reason": "انتهت المهمة"})),
        )
        .await;
    assert_eq!(revoked.status, StatusCode::OK);
    assert_eq!(revoked.json()["state"], "revoked");
    assert_eq!(
        site.api(
            Method::POST,
            &revoke,
            &director,
            Some(json!({"reason": "انتهت المهمة"}))
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // The last manager: revoking the director's own manage_roles is a 409 with the stable code.
    let manage = site.grant_id(d, "manage_roles").await;
    let last = site
        .api(
            Method::POST,
            &format!("{}/{manage}/revoke", base(d)),
            &director,
            Some(json!({"reason": REASON})),
        )
        .await;
    assert_eq!(last.status, StatusCode::CONFLICT);
    assert_eq!(last.json()["code"], "last_manager");
}

// ---------------------------------------------------------------------------------------------
// US7: support grants and the operator console

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_operator_sees_metadata_and_opens_a_school_only_under_a_grant_the_school_gives() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let yusuf = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let operator = site.operator_cookie().await;
    let people = format!("/ops/schools/{}/people", ids::SIDR);

    // The console: signed out goes to sign-in, a school member is refused, the operator sees schools.
    assert_eq!(site.get("/ops/", "").await.status, StatusCode::SEE_OTHER);
    assert_eq!(
        site.get("/ops/", &director).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get("/ops", &operator).await.header("location"),
        "/ops/"
    );
    let console = site.get("/ops/", &operator).await;
    assert_eq!(console.status, StatusCode::OK);
    assert!(console.body.contains("مدرسة السدر") && console.body.contains("مدرسة النور"));
    assert!(
        !console.body.contains("أمينة بوزيد"),
        "no school records in the console"
    );
    // The operator has no school: the chooser sends them to the console.
    assert_eq!(
        site.get("/choose", &operator).await.header("location"),
        "/ops/"
    );

    // Without a grant the people of the school are refused, and nothing is audited.
    let school = site
        .get(&format!("/ops/schools/{}", ids::SIDR), &operator)
        .await;
    assert_eq!(school.status, StatusCode::OK);
    assert!(
        school.body.contains("لا يمكنك الاطّلاع على سجلّات هذه المدرسة")
            && !school.body.contains("records-link")
    );
    let refused = site.get(&people, &operator).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(!refused.body.contains("أمينة بوزيد"));
    assert_eq!(
        site.get(
            &format!("/ops/schools/{}", access_tests::new_id()),
            &operator
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        site.count("SELECT count(*) FROM audit_events WHERE action = 'support.access'")
            .await,
        0
    );

    // Only a manager grants; the administrator without manage_roles cannot.
    let form = |purpose: &str, duration: &str| {
        format!(
            "operator={}&purpose={}&duration={duration}",
            ids::ACCOUNT_OPERATOR,
            enc(purpose)
        )
    };
    assert_eq!(
        site.form(
            "/s/sidr/administrator/admin/support",
            &yusuf,
            &form("مساعدة في الاستيراد", "2h")
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let page = site.get("/s/sidr/director/admin/support", &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("operator@example.test") && page.body.contains("وصول الدعم"));
    // A purpose is required; a duration outside the list is refused.
    assert_eq!(
        site.form(
            "/s/sidr/director/admin/support",
            &director,
            &form(" ", "2h")
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.form(
            "/s/sidr/director/admin/support",
            &director,
            &form("مساعدة في الاستيراد", "8d")
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.get(&people, &operator).await.status,
        StatusCode::FORBIDDEN
    );

    // Two hours "help with import": the operator opens the records, every request is audited.
    let granted = site
        .form(
            "/s/sidr/director/admin/support",
            &director,
            &form("مساعدة في الاستيراد", "2h"),
        )
        .await;
    assert_eq!(granted.status, StatusCode::SEE_OTHER, "{}", granted.body);
    let shown = site
        .get(&format!("/ops/schools/{}", ids::SIDR), &operator)
        .await;
    assert!(shown.body.contains("records-link"));
    for expected in 1..=2 {
        let open = site.get(&people, &operator).await;
        assert_eq!(open.status, StatusCode::OK);
        assert!(open.body.contains("أمينة بوزيد") && open.body.contains("مساعدة في الاستيراد"));
        assert!(
            !open.body.contains("amina@example.test"),
            "names and roles only, no contact data"
        );
        assert_eq!(
            site.count("SELECT count(*) FROM audit_events WHERE action = 'support.access'")
                .await,
            expected
        );
    }
    site.db.owner.execute(
        "INSERT INTO persons (id,school_id,name_latin,name_search) \
         SELECT app.uuid_v7(),$1,'Fixture '||n,'fixture '||lpad(n::text,3,'0') FROM generate_series(1,55) n",
        &[&ids::SIDR],
    ).await.unwrap();
    let first = site.get(&people, &operator).await;
    assert!(first.body.contains(r#"href="?offset=50""#));
    let second = site.get(&format!("{people}?offset=50"), &operator).await;
    assert_eq!(second.status, StatusCode::OK);
    assert!(second.body.contains(r#"rel="prev" href="?offset=0""#));
    assert!(second.body.contains("Fixture 55") && !first.body.contains("Fixture 55"));
    // The other school stays closed, and the school sees the accesses.
    assert_eq!(
        site.get(&format!("/ops/schools/{}/people", ids::NOUR), &operator)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let audit = site
        .get(
            "/s/sidr/director/admin/audit?action=support.access",
            &director,
        )
        .await;
    assert!(
        audit.body.contains("وصول الدعم إلى السجلات") && audit.body.contains("مساعدة في الاستيراد")
    );
    let support = site.get("/s/sidr/director/admin/support", &director).await;
    assert!(support.body.contains("عدد مرات الوصول") && support.body.contains("ساري"));

    // Revoked: refused at the operator's next request, with the reason in the trail.
    let id: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT id FROM support_grants WHERE revoked_at IS NULL AND ends_at > now()",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let path = format!("/s/sidr/director/admin/support/{id}/revoke");
    assert_eq!(
        site.form(&path, &director, "reason=").await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.form(
            &path,
            &director,
            &format!("reason={}", enc("اكتملت المساعدة"))
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        site.get(&people, &operator).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get(&format!("{people}?offset=50"), &operator)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let audit = site
        .get(
            "/s/sidr/director/admin/audit?action=support_grant.revoked",
            &director,
        )
        .await;
    assert!(audit.body.contains("اكتملت المساعدة"));

    // Sign-out ends the operator's session.
    let out = site.form("/ops/sign-out", &operator, "").await;
    assert_eq!(out.status, StatusCode::SEE_OTHER);
    assert_eq!(
        site.get("/ops/", &operator).await.status,
        StatusCode::SEE_OTHER
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn support_grants_on_the_api_are_limited_audited_and_revocable() {
    let Some(site) = site().await else { return };
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let yusuf = site.token_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let d = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let base = format!("/api/v1/m/{d}/admin/support-grants");
    let now = chrono::Utc::now();
    let body = |hours: i64| {
        json!({
            "operator_email": "Operator@Example.Test",
            "purpose": "help with import",
            "starts_at": (now - chrono::Duration::minutes(1)).to_rfc3339(),
            "ends_at": (now - chrono::Duration::minutes(1) + chrono::Duration::hours(hours)).to_rfc3339(),
        })
    };

    let ym = ids::MEMBERSHIP_SIDR_YUSUF;
    assert_eq!(
        site.api(
            Method::POST,
            &format!("/api/v1/m/{ym}/admin/support-grants"),
            &yusuf,
            Some(body(2))
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    // Longer than seven days, a stranger's address, a blank purpose.
    let long = site
        .api(Method::POST, &base, &director, Some(body(7 * 24 + 1)))
        .await;
    assert_eq!(long.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        long.json()["errors"]["ends_at"]
            .as_str()
            .unwrap()
            .contains("سبعة أيام")
    );
    let mut stranger = body(2);
    stranger["operator_email"] = json!("amina@example.test");
    assert_eq!(
        site.api(Method::POST, &base, &director, Some(stranger))
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut blank = body(2);
    blank["purpose"] = json!(" ");
    assert_eq!(
        site.api(Method::POST, &base, &director, Some(blank))
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let created = site
        .api(Method::POST, &base, &director, Some(body(2)))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let grant = created.json();
    assert_eq!(
        (grant["status"].as_str(), grant["operator_name"].as_str()),
        (Some("active"), Some("operator@example.test"))
    );
    let listed = site.api(Method::GET, &base, &director, None).await.json();
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["support_grant_id"] == grant["support_grant_id"])
    );

    let id = grant["support_grant_id"].as_str().unwrap();
    let path = format!("{base}/{id}/revoke");
    assert_eq!(
        site.api(Method::POST, &path, &director, Some(json!({"reason": "x"})))
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let revoked = site
        .api(
            Method::POST,
            &path,
            &director,
            Some(json!({"reason": "اكتملت المساعدة"})),
        )
        .await;
    assert_eq!(revoked.status, StatusCode::OK);
    assert_eq!(revoked.json()["status"], "revoked");
    assert_eq!(
        site.api(
            Method::POST,
            &path,
            &director,
            Some(json!({"reason": "اكتملت المساعدة"}))
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let events = site
        .count("SELECT count(*) FROM audit_events WHERE action IN ('support_grant.created', 'support_grant.revoked') AND reason IS NOT NULL AND actor_membership_id = '01930000-0000-7000-8000-000000003001'")
        .await;
    assert_eq!(
        events, 2,
        "one event for the creation and one for the revocation"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_usage_page_shows_the_latest_figures_and_alerts_at_seventy_percent() {
    let Some(site) = site().await else { return };
    let operator = site.operator_cookie().await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(
        site.get("/ops/usage", &director).await.status,
        StatusCode::FORBIDDEN
    );

    let empty = site.get("/ops/usage", &operator).await;
    assert_eq!(empty.status, StatusCode::OK);
    assert!(empty.body.contains("استهلاك الخدمة") && empty.body.contains("لا توجد أرقام بعد"));
    assert!(!empty.body.contains(r#"data-kind="warning""#));

    // 69% of the Workers limit is fine; 70% of the daily email quota is an alert.
    site.db
        .owner
        .execute(
            "INSERT INTO usage_daily (day, metric, value) VALUES (current_date, 'worker_requests', 69000), \
                                                              (current_date, 'emails_sent', 70)",
            &[],
        )
        .await
        .unwrap();
    let page = site.get("/ops/usage", &operator).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("طلبات العامل") && page.body.contains("69000"));
    assert!(page.body.contains("الرسائل المرسلة"));
    assert_eq!(
        page.body.matches(r#"data-kind="warning""#).count(),
        1,
        "only the emails are in alert"
    );
}
