//! Feature 029, slice 1 over HTTP: a teacher records, practises, corrects and voids; the family, the
//! pupil's school and the office read the same page; nobody else reaches it.
//!
//! The database suite skips without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::seed::ids;
use access_tests::seed::students::ids as sids;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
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

struct InlineQueue(DevMailer);

impl EmailQueue for InlineQueue {
    fn enqueue<'a>(&'a self, m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string())).map_err(|e| QueueError(e.to_string()))?;
            self.0.send(&email).await.map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services));
    Some(Site { app, db })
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
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, headers: parts.headers, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned() }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap()).await
    }

    async fn get_fragment(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).header("hx-request", "true").body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
        self.send(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .header("cookie", cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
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

    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
    }

    /// A membership of `role` in Sidr for the matrix (the fixtures hold no finance officer or student).
    async fn member(&self, role: &str, email: &str) -> Uuid {
        let (account, person, membership) = (new_id(), new_id(), new_id());
        let o = &self.db.owner;
        o.execute("INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)", &[&account, &email]).await.unwrap();
        db::persons::insert_person(o, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some("عضو"), name_latin: None, email: None }).await.unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, 'active', DATE '2025-09-01', $6)",
            &[&membership, &ids::SIDR, &person, &account, &role, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

const PUPIL: Uuid = sids::STUDENT_SALMA;

#[tokio::test]
async fn a_teacher_records_and_the_family_and_office_read_the_same_page() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let outsider = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let staff = format!("/s/sidr/teacher/students/{PUPIL}/progress");
    let family = format!("/s/sidr/guardian/family/progress/{PUPIL}");
    let office = format!("/s/sidr/director/students/{PUPIL}/progress");
    let today: chrono::NaiveDate = site.db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);
    let today = today.to_string();

    let empty = site.get(&staff, &teacher).await;
    assert_eq!(empty.status, StatusCode::OK, "{}", empty.body);
    assert!(empty.body.contains("id=\"add-lesson\""));

    // Arabic-Indic digits, as the pages of an Arabic school type them.
    let lesson = [("date", today.as_str()), ("kind", "new"), ("page", "٥٦٢"), ("mark", "19"), ("target", "10")];
    let refused = site.form(&format!("{staff}/lessons"), &teacher, &[("date", &today), ("kind", "new"), ("page", "605")]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    let recorded = site.form(&format!("{staff}/lessons"), &teacher, &lesson).await;
    assert_eq!(recorded.status, StatusCode::SEE_OTHER, "{}", recorded.body);
    let root: Uuid = site.db.owner.query_one("SELECT root_id FROM progress_lessons", &[]).await.unwrap().get(0);
    let root = root.to_string();

    let practice = format!("{staff}/practice");
    let added = site.form(&practice, &teacher, &[("lesson", &root), ("count", "5"), ("date", &today)]).await;
    assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
    let beyond = site.form(&practice, &teacher, &[("lesson", &root), ("count", "6"), ("date", &today)]).await;
    assert_eq!(beyond.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", beyond.body);
    let one = site.get(&format!("{staff}?lesson={root}"), &teacher).await;
    assert!(one.body.contains("void-lesson") && one.body.contains("name=\"count\""), "{}", one.body);

    // The family and the office read it, and get no form (FR-022).
    for (uri, cookie) in [(&family, &guardian), (&office, &director)] {
        let page = site.get(uri, cookie).await;
        assert_eq!(page.status, StatusCode::OK, "{uri}: {}", page.body);
        assert!(page.body.contains("المُلك") && !page.body.contains("<form method=\"post\" action=\"/s/sidr/guardian/students"), "{}", page.body);
        assert!(!page.body.contains("id=\"add-lesson\""));
    }
    let office_write = site.form(&format!("{office}/lessons"), &director, &lesson).await;
    assert_eq!(office_write.status, StatusCode::FORBIDDEN);
    let family_write = site.form(&format!("/s/sidr/guardian/students/{PUPIL}/progress/practice"), &guardian, &[("lesson", &root), ("count", "1"), ("date", &today)]).await;
    assert_eq!(family_write.status, StatusCode::FORBIDDEN);
    assert_eq!(site.get(&format!("/s/sidr/teacher/students/{PUPIL}/progress"), &outsider).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.form(&format!("{staff}/lessons"), &outsider, &lesson).await.status, StatusCode::FORBIDDEN);
    // Each kind of reader has its own address.
    assert_eq!(site.get(&format!("/s/sidr/guardian/students/{PUPIL}/progress"), &guardian).await.status, StatusCode::FORBIDDEN);

    // Correct with a reason, then void.
    let mut correction = lesson.to_vec();
    correction.push(("lesson", &root));
    assert_eq!(site.form(&format!("{staff}/lessons"), &teacher, &correction).await.status, StatusCode::UNPROCESSABLE_ENTITY, "no reason");
    correction.push(("reason", "خطأ في العلامة"));
    assert_eq!(site.form(&format!("{staff}/lessons"), &teacher, &correction).await.status, StatusCode::SEE_OTHER);
    let voided = site.form(&format!("{staff}/lessons/{root}/void"), &teacher, &[("reason", "سُجّل خطأً")]).await;
    assert_eq!(voided.status, StatusCode::SEE_OTHER, "{}", voided.body);
    assert!(!site.get(&family, &guardian).await.body.contains("المُلك"));

    // The ways in (tasks.md T027).
    let record = site.get(&format!("/s/sidr/director/students/{PUPIL}"), &director).await;
    assert!(record.body.contains(&office), "{}", record.body);
    let home = site.get("/s/sidr/guardian/", &guardian).await;
    assert!(home.body.contains(&family), "{}", home.body);
    let group = access_tests::seed::scheduling::groups::ids::SIDR_SECOND_B;
    let roster = site.get(&format!("/s/sidr/teacher/groups/{group}"), &teacher).await;
    assert!(roster.body.contains(&staff), "{}", roster.body);
}

#[tokio::test]
async fn a_student_opens_their_own_page_read_only() {
    let Some(site) = site().await else { return };
    let student = site.member("student", "pupil.progress@example.invalid").await;
    site.db
        .owner
        .execute("UPDATE memberships SET person_id = (SELECT person_id FROM students WHERE id = $2) WHERE id = $1", &[&student, &PUPIL])
        .await
        .unwrap();
    let cookie = site.cookie_for(student).await;
    let page = site.get(&format!("/s/sidr/student/students/{PUPIL}/progress"), &cookie).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(!page.body.contains("id=\"add-lesson\""));
    let other = sids::STUDENT_AMINE;
    assert_eq!(site.get(&format!("/s/sidr/student/students/{other}/progress"), &cookie).await.status, StatusCode::FORBIDDEN);
    assert!(site.get("/s/sidr/student/", &cookie).await.body.contains(&format!("/s/sidr/student/students/{PUPIL}/progress")));
}
