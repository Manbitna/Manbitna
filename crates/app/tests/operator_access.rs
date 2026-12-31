//! Feature 053 over HTTP: the operator opens an access from the console with a fresh code, enters the
//! school as "Manbitna support" or as a member, and every page the school offers them then renders
//! under the support bar, including under a read-only session (so no page writes when opened).
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use access_tests::TestDb;
use access_tests::seed::ids;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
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

struct NoQueue;

impl app::mail::EmailQueue for NoQueue {
    fn enqueue<'a>(&'a self, _: &'a QueuedInvitation, _: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

struct Site {
    app: Router,
    mailer: DevMailer,
    db: Arc<TestDb>,
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> String {
        self.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
    }
    fn cookies(&self) -> String {
        self.headers.get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()).collect::<Vec<_>>().join("\n")
    }
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(NoQueue), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: Arc::new(app::pdf::FakePdf),
    };
    let app = router(Config::default())
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services));
    Some(Site { app, mailer, db })
}

impl Site {
    async fn request(&self, method: Method, uri: &str, cookie: &str, body: &str, site: &str) -> Reply {
        let mut b = Request::builder().method(method).uri(uri).header("sec-fetch-site", site);
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        if !body.is_empty() {
            b = b.header("content-type", "application/x-www-form-urlencoded");
        }
        let res = self.app.clone().oneshot(b.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    /// A signed-in cookie for the member's own account, and their address.
    async fn member(&self, membership: Uuid) -> (String, String) {
        let token = Token::generate();
        let email: String = self
            .db
            .owner
            .query_one(
                "WITH s AS (INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                   SELECT app.uuid_v7(), account_id, $2, 'web', now() + interval '30 days' FROM memberships WHERE id = $1 \
                   RETURNING account_id) \
                 SELECT a.email::text FROM s JOIN accounts a ON a.id = s.account_id",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap()
            .get(0);
        (format!("__Host-mb_session={}", token.encode()), email)
    }

    fn notices_to(&self, to: &str) -> usize {
        self.mailer.outbox().iter().filter(|e| e.to == to && e.text.contains("/admin/support")).count()
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.request(Method::GET, uri, cookie, "", "same-origin").await
    }

    async fn post(&self, uri: &str, cookie: &str, body: &str) -> Reply {
        self.request(Method::POST, uri, cookie, body, "same-origin").await
    }

    async fn operator(&self) -> (String, String) {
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
        let email: String = self
            .db
            .owner
            .query_one("SELECT email::text FROM accounts WHERE id = $1", &[&ids::ACCOUNT_OPERATOR])
            .await
            .unwrap()
            .get(0);
        (format!("__Host-mb_session={}", token.encode()), email)
    }

    fn last_code(&self, to: &str) -> String {
        let mail = self.mailer.outbox().into_iter().rev().find(|e| e.to == to).expect("a code email");
        let digits: Vec<char> = mail.text.chars().collect();
        (0..digits.len().saturating_sub(5))
            .map(|i| digits[i..i + 6].iter().collect::<String>())
            .find(|w| w.chars().all(|c| c.is_ascii_digit()))
            .expect("six digits in the email")
    }

    /// Opens an access on the school through the console; returns its page, `/ops/access/{id}`.
    async fn open(&self, console: &str, email: &str, level: &str) -> String {
        let school = format!("/ops/schools/{}", ids::SIDR);
        let sent = self.post(&format!("{school}/access/code"), console, &format!("level={level}&reason=debug")).await;
        assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
        let wrong = self.post(&format!("{school}/access"), console, &format!("level={level}&reason=debug&code=000000x")).await;
        assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
        let code = self.last_code(email);
        let opened = self.post(&format!("{school}/access"), console, &format!("level={level}&reason=debug&code={code}")).await;
        assert_eq!(opened.status, StatusCode::SEE_OTHER, "{}", opened.body);
        opened.header("location")
    }

    /// Enters as the membership (as "Manbitna support" without one); returns (cookie, home).
    async fn enter(&self, console: &str, access: &str, membership: Option<Uuid>) -> (String, String) {
        let body = membership.map(|m| format!("membership={m}")).unwrap_or_default();
        let page = self.post(&format!("{access}/enter"), console, &body).await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.body);
        assert!(page.body.contains("action=\"/support/enter\""), "{}", page.body);
        let at = page.body.find("name=\"ticket\" value=\"").expect("a ticket") + 21;
        let ticket: String = page.body[at..].chars().take_while(|c| *c != '"').collect();
        let entered = self.request(Method::POST, "/support/enter", "", &format!("ticket={ticket}"), "same-site").await;
        assert_eq!(entered.status, StatusCode::SEE_OTHER, "{}", entered.body);
        let again = self.post("/support/enter", "", &format!("ticket={ticket}")).await;
        assert_eq!(again.status, StatusCode::FORBIDDEN, "a ticket works once");
        let cookie = entered.cookies().split(';').next().unwrap().to_string();
        assert!(cookie.starts_with("__Host-mb_support="), "{cookie}");
        (cookie, entered.header("location"))
    }

    /// Opens every page of the school reachable by links from `home`, two clicks deep and more, and
    /// returns how many. Each must render (or refuse), and every full page wears the support bar.
    async fn walk(&self, cookie: &str, home: &str) -> usize {
        assert_eq!(self.get(home, cookie).await.status, StatusCode::OK, "{home}");
        let prefix = "/s/sidr/";
        let mut seen = BTreeSet::from([home.to_string()]);
        let mut queue = VecDeque::from([home.to_string()]);
        let mut failed = Vec::new();
        let mut opened = 0;
        while let Some(path) = queue.pop_front() {
            if opened == 250 {
                break;
            }
            let page = self.get(&path, cookie).await;
            opened += 1;
            if page.status.is_server_error() {
                failed.push(format!("{} {path}", page.status));
                continue;
            }
            if page.status.is_redirection() && page.header("location") == path {
                failed.push(format!("{} {path} -> self", page.status));
                continue;
            }
            if page.status == StatusCode::OK && page.body.contains("class=\"app-shell\"") {
                assert!(page.body.contains("data-testid=\"support-bar\""), "no support bar on {path}");
            }
            for part in page.body.split("href=\"").skip(1) {
                let href = part.split('"').next().unwrap_or_default().split('#').next().unwrap_or_default();
                let href = href.replace("&amp;", "&").replace("&#38;", "&");
                if href.starts_with(prefix) && seen.len() < 600 && seen.insert(href.clone()) {
                    queue.push_back(href);
                }
            }
        }
        assert!(failed.is_empty(), "pages that failed under a support session: {failed:#?}");
        opened
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_operator_enters_a_school_and_every_page_wears_the_bar() {
    let Some(site) = site().await else { return };
    let (console, email) = site.operator().await;

    let school = site.get(&format!("/ops/schools/{}", ids::SIDR), &console).await;
    assert_eq!(school.status, StatusCode::OK);
    assert!(school.body.contains("data-testid=\"access-start\""), "{}", school.body);

    let (director, address) = site.member(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let access = site.open(&console, &email, "act").await;
    // Opening used one of the three codes of the quarter hour; the fourth request is refused out loud.
    let code_path = format!("/ops/schools/{}/access/code", ids::NOUR);
    site.post(&code_path, &console, "level=act&reason=debug").await;
    site.post(&code_path, &console, "level=act&reason=debug").await;
    let refused = site.post(&code_path, &console, "level=act&reason=debug").await;
    assert!(refused.body.contains("بعد 15 دقيقة"), "{}", refused.body);
    // The direction is told at once, by email and in the product, and sees it at home.
    assert_eq!(site.notices_to(&address), 1);
    let centre = site.get("/s/sidr/director/notifications", &director).await;
    assert!(centre.body.contains(&format!("دخول دعم منبتنا · {email}")), "041 FR-006, whose access: {}", centre.body);
    let school_home = site.get("/s/sidr/director/", &director).await;
    assert!(school_home.body.contains("data-testid=\"home-support-access\""), "{}", school_home.body);
    let list = site.get("/s/sidr/director/admin/support", &director).await;
    assert!(list.body.contains(&email) && list.body.contains("/end"), "{}", list.body);
    let picker = site.get(&access, &console).await;
    assert_eq!(picker.status, StatusCode::OK, "{}", picker.body);
    assert!(picker.body.contains("data-testid=\"access-members\""), "{}", picker.body);

    let (support, home) = site.enter(&console, &access, None).await;
    assert_eq!(home, "/s/sidr/director/");
    assert!(!site.get(&home, &support).await.body.contains("web-push-offer.js"), "no push offer under support");
    assert!(site.walk(&support, &home).await > 10);
    // The account of the person acted as is out of reach, and the console still answers.
    assert_eq!(site.get("/account", &support).await.status, StatusCode::FORBIDDEN);
    let both = format!("{console}; {support}");
    assert_eq!(site.get("/ops/", &both).await.status, StatusCode::OK);

    // Ending from the console cuts the school session off and drops its cookie.
    let ended = site.post(&format!("{access}/end"), &console, "").await;
    assert_eq!(ended.status, StatusCode::SEE_OTHER);
    let after = site.get(&home, &support).await;
    assert_ne!(after.status, StatusCode::OK);
    assert!(after.cookies().contains("__Host-mb_support=; "), "{}", after.cookies());
    assert_eq!(site.notices_to(&address), 2, "told that it ended");

    // The school ends one itself: the operator is cut off.
    let access = site.open(&console, &email, "read").await;
    let (support, home) = site.enter(&console, &access, None).await;
    let id = access.rsplit('/').next().unwrap();
    let stopped = site.post(&format!("/s/sidr/director/admin/support/{id}/end"), &director, "").await;
    assert_eq!(stopped.status, StatusCode::SEE_OTHER, "{}", stopped.body);
    assert_ne!(site.get(&home, &support).await.status, StatusCode::OK);
    assert_eq!(site.notices_to(&address), 4);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_access_opens_each_members_pages_without_writing() {
    let Some(site) = site().await else { return };
    let (console, email) = site.operator().await;
    let access = site.open(&console, &email, "read").await;
    for member in [
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        ids::MEMBERSHIP_SIDR_YUSUF,
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
        ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
    ] {
        let (support, home) = site.enter(&console, &access, Some(member)).await;
        assert!(site.walk(&support, &home).await > 3, "{home}");
    }
    // A member who never signed in has no account: their pages still open.
    let (person, member) = (access_tests::new_id(), access_tests::new_id());
    for (sql, args) in [
        ("INSERT INTO persons (id, school_id, name_latin, name_search) VALUES ($1, $2, 'Invited', 'invited')", vec![person, ids::SIDR]),
        (
            "INSERT INTO memberships (id, school_id, person_id, role, status, starts_on) VALUES ($1, $2, $3, 'teacher', 'invited', current_date - 1)",
            vec![member, ids::SIDR, person],
        ),
    ] {
        let args: Vec<&(dyn db::tokio_postgres::types::ToSql + Sync)> = args.iter().map(|a| a as _).collect();
        site.db.owner.execute(sql, &args).await.unwrap();
    }
    let (support, home) = site.enter(&console, &access, Some(member)).await;
    assert!(site.walk(&support, &home).await > 3, "{home}");

    let (support, home) = site.enter(&console, &access, None).await;
    // Printing is reading (FR-012): allowed under `read`, both the GET and the POST kind.
    let printed = site.post(&format!("{home}admin/people/print"), &support, "").await;
    assert_eq!(printed.status, StatusCode::OK, "{}", printed.body);
    assert_eq!(printed.header("content-type"), "application/pdf");
    let refused = site.post(&format!("{home}admin/campuses"), &support, "name=Annexe").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "a change under read");

    // The school reads who did what: the operator, and as whom (FR-017).
    let (director, _) = site.member(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let trail = site.get("/s/sidr/director/admin/audit?action=support.request", &director).await;
    assert!(trail.body.contains("دعم منبتنا باسم "), "{}", trail.body);

    // The support bar's own button leaves and ends, under a read access too.
    let left = site.post("/support/leave", &support, &format!("access={}&end=1", access.rsplit('/').next().unwrap())).await;
    assert_eq!(left.status, StatusCode::OK, "{}", left.body);
    assert_eq!(site.get(&access, &console).await.status, StatusCode::SEE_OTHER, "the access is over");
}

impl Site {
    async fn api(&self, method: Method, uri: &str, token: &str, body: &str) -> (StatusCode, serde_json::Value) {
        let mut b = Request::builder().method(method).uri(uri).header("authorization", format!("Bearer {token}"));
        if !body.is_empty() {
            b = b.header("content-type", "application/json");
        }
        let res = self.app.clone().oneshot(b.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }
}

/// Every `/m/{membershipId}/…` path of the API contracts with no other parameter.
fn api_paths() -> BTreeSet<String> {
    let specs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../specs");
    let mut paths = BTreeSet::new();
    for spec in std::fs::read_dir(specs).unwrap().flatten() {
        let Ok(text) = std::fs::read_to_string(spec.path().join("contracts/openapi.yaml")) else { continue };
        for line in text.lines() {
            let Some(path) = line.trim().strip_suffix(':') else { continue };
            let path = path.strip_prefix("/api/v1").unwrap_or(path);
            if let Some(rest) = path.strip_prefix("/m/{membershipId}/")
                && !rest.contains('{')
            {
                paths.insert(rest.to_string());
            }
        }
    }
    paths
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_apps_act_as_a_member_and_read_what_the_member_reads() {
    let Some(site) = site().await else { return };
    let (console, email) = site.operator().await;
    let access = site.open(&console, &email, "read").await;
    let access_id = access.rsplit('/').next().unwrap();
    let operator = console.split_once('=').unwrap().1;
    let one = format!("/api/v1/operator/accesses/{access_id}");

    let (status, list) = site.api(Method::GET, "/api/v1/operator/accesses", operator, "").await;
    assert_eq!((status, list[0]["access_id"].as_str()), (StatusCode::OK, Some(access_id)), "{list}");
    let (_, members) = site.api(Method::GET, &format!("{one}/members?role=teacher"), operator, "").await;
    assert!(members.as_array().unwrap().iter().all(|m| m["role"] == "teacher"), "{members}");
    // A member of another school is no member here.
    let other = format!("{{\"membership_id\":\"{}\"}}", access_tests::new_id());
    assert_eq!(site.api(Method::POST, &format!("{one}/sessions"), operator, &other).await.0, StatusCode::NOT_FOUND);
    // A school member is not an operator.
    let (director, _) = site.member(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let director = director.split_once('=').unwrap().1.to_string();
    assert_eq!(site.api(Method::GET, "/api/v1/operator/accesses", &director, "").await.0, StatusCode::FORBIDDEN);

    let paths = api_paths();
    assert!(paths.len() > 30, "{paths:?}");
    let mut bound = String::new();
    for member in [
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        ids::MEMBERSHIP_SIDR_YUSUF,
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
        ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
    ] {
        let body = format!("{{\"membership_id\":\"{member}\",\"client\":\"ios\"}}");
        let (status, entered) = site.api(Method::POST, &format!("{one}/sessions"), operator, &body).await;
        assert_eq!(status, StatusCode::CREATED, "{entered}");
        bound = entered["token"].as_str().unwrap().to_string();
        let (own, _) = site.member(member).await;
        let own = own.split_once('=').unwrap().1.to_string();
        let (_, context) = site.api(Method::GET, &format!("/api/v1/m/{member}/context"), &bound, "").await;
        assert_eq!(context["support"]["level"], "read", "{context}");
        let (_, me) = site.api(Method::GET, "/api/v1/me", &bound, "").await;
        assert_eq!(me["memberships"].as_array().map(Vec::len), Some(1), "{me}");
        // The same answers as the member's own: a GET that wrote would be refused here alone.
        let mut differ = Vec::new();
        for path in &paths {
            let uri = format!("/api/v1/m/{member}/{path}");
            let theirs = site.api(Method::GET, &uri, &own, "").await.0;
            let ours = site.api(Method::GET, &uri, &bound, "").await.0;
            if ours != theirs || ours.is_server_error() {
                differ.push(format!("{path}: member {theirs}, operator {ours}"));
            }
        }
        assert!(differ.is_empty(), "{member}: {differ:#?}");
        // A change is refused, and the bound token reaches no operator route.
        assert_eq!(site.api(Method::GET, "/api/v1/operator/accesses", &bound, "").await.0, StatusCode::FORBIDDEN);
    }

    // The school reads who was in and as whom, and ends it from the phone (FR-017).
    let school = format!("/api/v1/m/{}/admin/operator-accesses", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let (manager, _) = site.member(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let manager = manager.split_once('=').unwrap().1.to_string();
    let (status, seen) = site.api(Method::GET, &school, &manager, "").await;
    assert_eq!((status, seen[0]["access_id"].as_str()), (StatusCode::OK, Some(access_id)), "{seen}");
    assert!(seen[0]["ended_at"].is_null() && seen[0]["impersonated"].as_str().is_some(), "{seen}");
    assert_eq!(site.api(Method::POST, &format!("{school}/{access_id}/end"), &manager, "").await.0, StatusCode::NO_CONTENT);
    let after = site.api(Method::GET, &format!("/api/v1/m/{}/context", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN), &bound, "").await.0;
    assert_eq!(after, StatusCode::UNAUTHORIZED);
}

/// 053 FR-007, FR-016: opening conversations as an operator must not write member windows,
/// participation/read state, or auto-pause rooms, and must never loop on 303 back to itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn operator_opens_conversations_without_writing_or_looping() {
    let Some(site) = site().await else { return };
    let owner = &site.db.owner;
    owner
        .execute(
            "INSERT INTO conversation_settings (school_id, group_chat_enabled, notice_discussions_enabled) \
             VALUES ($1, true, true) \
             ON CONFLICT (school_id) DO UPDATE SET group_chat_enabled = true, notice_discussions_enabled = true",
            &[&ids::SIDR],
        )
        .await
        .unwrap();

    // Ended staff membership to act as an inactive room moderator.
    let (ended_person, ended_member) = (access_tests::new_id(), access_tests::new_id());
    owner
        .execute(
            "INSERT INTO persons (id, school_id, name_latin, name_search) VALUES ($1, $2, 'Former Mod', 'former mod')",
            &[&ended_person, &ids::SIDR],
        )
        .await
        .unwrap();
    owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, role, status, starts_on, ends_on) \
             VALUES ($1, $2, $3, 'teacher', 'invited', current_date - 30, current_date - 1)",
            &[&ended_member, &ids::SIDR, &ended_person],
        )
        .await
        .unwrap();

    let (room_active, room_inactive_mod) = (access_tests::new_id(), access_tests::new_id());
    for (room, name, moderator, body) in [
        (room_active, "غرفة المعلمين", ids::MEMBERSHIP_SIDR_DIRECTOR, "مرحبا بالمعلمين"),
        (room_inactive_mod, "غرفة مشرف سابق", ended_member, "رسالة سابقة"),
    ] {
        owner
            .execute(
                "INSERT INTO conversations (id, school_id, kind, name, purpose, created_by_membership_id, moderator_membership_id, state, last_change_pos, last_post_pos) \
                 VALUES ($1, $2, 'group_room', $3, 'تنسيق', $4, $5, 'active', 1, 1)",
                &[&room, &ids::SIDR, &name, &ids::MEMBERSHIP_SIDR_DIRECTOR, &moderator],
            )
            .await
            .unwrap();
        owner
            .execute(
                "INSERT INTO conversation_segments (id, school_id, conversation_id, segment_kind, starts_on, added_by_membership_id) \
                 VALUES ($1, $2, $3, 'all_staff', current_date - 7, $4)",
                &[&access_tests::new_id(), &ids::SIDR, &room, &ids::MEMBERSHIP_SIDR_DIRECTOR],
            )
            .await
            .unwrap();
        owner
            .execute(
                "INSERT INTO conversation_posts (id, school_id, conversation_id, post_pos, kind, author_membership_id, author_role, author_name_snapshot, body, body_norm) \
                 VALUES ($1, $2, $3, 1, 'message', $4, 'director', 'المدير', $5, $5)",
                &[&access_tests::new_id(), &ids::SIDR, &room, &ids::MEMBERSHIP_SIDR_DIRECTOR, &body],
            )
            .await
            .unwrap();
    }

    let (console, email) = site.operator().await;
    let access = site.open(&console, &email, "read").await;
    let (support, _) = site.enter(&console, &access, Some(ids::MEMBERSHIP_SIDR_AMINA_TEACHER)).await;

    let list = site.get("/s/sidr/teacher/conversations", &support).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert!(list.body.contains("data-testid=\"support-bar\""), "{}", list.body);
    assert!(list.body.contains("غرفة المعلمين"), "{}", list.body);

    for room in [room_active, room_inactive_mod] {
        let detail = site.get(&format!("/s/sidr/teacher/conversations/{room}"), &support).await;
        assert_eq!(detail.status, StatusCode::OK, "{}", detail.body);
        assert!(detail.body.contains("data-testid=\"support-bar\""), "{}", detail.body);
    }

    let rooms = vec![room_active, room_inactive_mod];
    let windows: i64 = owner
        .query_one(
            "SELECT count(*) FROM conversation_member_windows WHERE school_id = $1 AND membership_id = $2 AND conversation_id = ANY($3)",
            &[&ids::SIDR, &ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &rooms],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(windows, 0, "operator GET must not create member windows");

    let participation: i64 = owner
        .query_one(
            "SELECT count(*) FROM conversation_participation WHERE school_id = $1 AND membership_id = $2 AND conversation_id = ANY($3)",
            &[&ids::SIDR, &ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &rooms],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(participation, 0, "operator GET must not touch participation/read state");

    let state: String = owner
        .query_one(
            "SELECT state FROM conversations WHERE school_id = $1 AND id = $2",
            &[&ids::SIDR, &room_inactive_mod],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(state, "active", "operator GET must not auto-pause room");

    let events: i64 = owner
        .query_one(
            "SELECT count(*) FROM conversation_moderation_events WHERE school_id = $1 AND conversation_id = $2",
            &[&ids::SIDR, &room_inactive_mod],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(events, 0, "operator GET must not write moderation events");
}
