//! Feature 008 FR-010: a newly accepted director can use feature 002's existing import.

use std::sync::{Arc, Mutex};

use access_tests::seed::ids;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::auth::{ClientKind, accept_invitation};
use db::operator::{NewFirstInvitation, NewSchool, create_school};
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

#[derive(Default)]
struct TestQueue {
    messages: Mutex<Vec<(QueuedInvitation, u32)>>,
    fail: bool,
}

impl EmailQueue for TestQueue {
    fn enqueue<'a>(
        &'a self,
        message: &'a QueuedInvitation,
        delay: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            if self.fail {
                return Err(QueueError("test queue unavailable".into()));
            }
            self.messages.lock().unwrap().push((message.clone(), delay));
            Ok(())
        })
    }
}

fn router(db: Arc<TestDb>, queue: Arc<TestQueue>, quota: Quota) -> axum::Router {
    let services = Services {
        settings: Settings {
            app_origin: app::school_host::WebOrigin::production("https://manbitna.com", true)
                .unwrap(),
            otp_pepper: "fictional-test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer: Arc::new(DevMailer::new(|_| {})),
        inbox: None,
        invitations: InvitationSender::new(queue, quota),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    app::router(app::Config::default())
        .layer(axum::Extension(Db::new(TestSource(db))))
        .layer(axum::Extension(services))
}

async fn session(db: &TestDb, account: Uuid) -> Token {
    let token = Token::generate();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
            &[&account, &token.hash().to_vec()],
        )
        .await
        .unwrap();
    token
}

async fn request(
    router: &axum::Router,
    method: Method,
    uri: &str,
    token: &Token,
    body: &str,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("cookie", format!("__Host-mb_session={}", token.encode()))
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .header("accept-language", "ar")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
    )
}

fn values(slug: &str) -> String {
    format!(
        "name_ar={}&name_latin=Olive+School&slug={slug}&timezone=Africa%2FTunis&currency=TND&director_name_ar={}&director_name_latin=Amina&director_email=Amina%40Olive.Example.Test",
        app::forms::url_encode("مدرسة الزيتون"),
        app::forms::url_encode("أَمينة")
    )
}

async fn counts(db: &TestDb) -> (i64, i64) {
    let row = db
        .owner
        .query_one(
            "SELECT (SELECT count(*) FROM schools), (SELECT count(*) FROM invitations)",
            &[],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn operator_form_renders_the_slim_fields_and_list_action_in_rtl() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let operator = session(&db, ids::ACCOUNT_OPERATOR).await;
    let site = router(db.clone(), Arc::new(TestQueue::default()), Quota::default());
    let (status, _, body) = request(&site, Method::GET, "/ops/", &operator, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("href=\"/ops/schools/new\""));
    let (status, headers, body) =
        request(&site, Method::GET, "/ops/schools/new", &operator, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        headers["cache-control"]
            .to_str()
            .unwrap()
            .contains("no-store")
    );
    assert!(body.contains("dir=\"rtl\""));
    for field in [
        "name_ar",
        "name_latin",
        "slug",
        "timezone",
        "currency",
        "director_name_ar",
        "director_name_latin",
        "director_email",
    ] {
        assert!(
            body.contains(&format!("name=\"{field}\"")),
            "{field}: {body}"
        );
    }
    for field in [
        "request_key",
        "owner_attestation",
        "year_start",
        "template",
        "typeface",
        "palette",
    ] {
        assert!(!body.contains(&format!("name=\"{field}\"")), "{field}");
    }
    assert!(body.contains("value=\"Africa/Tunis\""));
    assert!(body.contains("data-submit-status"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn validation_retains_values_and_duplicate_or_reserved_slugs_write_nothing() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let operator = session(&db, ids::ACCOUNT_OPERATOR).await;
    let queue = Arc::new(TestQueue::default());
    let site = router(db.clone(), queue.clone(), Quota::default());
    let before = counts(&db).await;
    for slug in ["demo", "xn--olive", "olive--", "OLIVE"] {
        let (status, _, body) = request(
            &site,
            Method::POST,
            "/ops/schools/new",
            &operator,
            &values(slug),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body.contains("value=\"Olive School\""));
        assert!(body.contains("value=\"Amina@Olive.Example.Test\""));
        assert!(body.contains("aria-invalid=\"true\""));
        assert_eq!(counts(&db).await, before);
    }
    let invalid = values("olive")
        .replace("currency=TND", "currency=tn")
        .replace(
            "director_email=Amina%40Olive.Example.Test",
            "director_email=invalid",
        )
        .replace("timezone=Africa%2FTunis", "timezone=invalid");
    let (status, _, body) =
        request(&site, Method::POST, "/ops/schools/new", &operator, &invalid).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    for field in ["currency-error", "timezone-error", "director_email-error"] {
        assert!(body.contains(field));
    }
    assert_eq!(counts(&db).await, before);
    assert!(queue.messages.lock().unwrap().is_empty());
    assert_eq!(
        request(
            &site,
            Method::POST,
            "/ops/schools/new",
            &operator,
            &values("olive")
        )
        .await
        .0,
        StatusCode::SEE_OTHER
    );
    let after = counts(&db).await;
    let (status, _, body) = request(
        &site,
        Method::POST,
        "/ops/schools/new",
        &operator,
        &values("olive"),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body.contains(
        &i18n::Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn).t("ops-setup-slug-taken")
    ));
    assert_eq!(counts(&db).await, after);
    assert_eq!(queue.messages.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creation_uses_branded_school_host_mail_and_the_existing_delivery_consumer() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let operator = session(&db, ids::ACCOUNT_OPERATOR).await;
    let queue = Arc::new(TestQueue::default());
    let site = router(db.clone(), queue.clone(), Quota::default());
    let (status, headers, _) = request(
        &site,
        Method::POST,
        "/ops/schools/new",
        &operator,
        &values("olive"),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let (message, delay) = queue.messages.lock().unwrap()[0].clone();
    assert_eq!(delay, 0);
    assert_eq!(message.to, "amina@olive.example.test");
    assert_eq!(message.content.recipient_name, "أَمينة");
    assert_eq!(message.content.school.name_ar, "مدرسة الزيتون");
    assert_eq!(message.content.school.palette_id, "sidr");
    assert_eq!(message.content.role, "director");
    assert!(
        message
            .content
            .link
            .starts_with("https://olive.manbitna.com/i/")
    );
    assert_eq!(
        headers["location"],
        format!("/ops/schools/{}", message.school_id)
    );
    let mailer = DevMailer::new(|_| {});
    assert_eq!(
        app::jobs::deliver_invitation(
            &Db::new(TestSource(db.clone())),
            &mailer,
            &Quota::default(),
            &message,
            message.not_before_ms
        )
        .await
        .unwrap(),
        app::jobs::Delivery::Sent
    );
    assert_eq!(mailer.outbox().len(), 1);
    let app = db.app().await;
    assert_eq!(
        db::operator::first_invitation(&app, &operator.hash(), message.school_id)
            .await
            .unwrap()
            .unwrap()
            .state,
        "sent"
    );
    let row = db
        .owner
        .query_one(
            "SELECT status::text, currency_minor_units FROM schools WHERE id = $1",
            &[&message.school_id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "provisioning");
    assert_eq!(row.get::<_, i16>(1), 3);
    drop(app);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn resend_corrects_email_replaces_expired_link_and_is_refused_after_acceptance() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let operator = session(&db, ids::ACCOUNT_OPERATOR).await;
    let queue = Arc::new(TestQueue::default());
    let site = router(db.clone(), queue.clone(), Quota::default());
    let (_, headers, _) = request(
        &site,
        Method::POST,
        "/ops/schools/new",
        &operator,
        &values("olive"),
    )
    .await;
    let path = headers["location"].to_str().unwrap();
    let first = queue.messages.lock().unwrap()[0].0.clone();
    let old_hash: Vec<u8> = db
        .owner
        .query_one(
            "SELECT token_hash FROM invitations WHERE id = $1",
            &[&first.invitation_id],
        )
        .await
        .unwrap()
        .get(0);
    db.owner
        .execute(
            "UPDATE invitations SET created_at = now() - interval '8 days', expires_at = now() - interval '1 day' WHERE id = $1",
            &[&first.invitation_id],
        )
        .await
        .unwrap();
    let (status, _, body) = request(&site, Method::GET, path, &operator, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(
            &i18n::Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn)
                .t("invite-status-expired")
        )
    );
    let (status, _, body) = request(
        &site,
        Method::POST,
        &format!("{path}/invite"),
        &operator,
        "director_email=invalid",
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body.contains("value=\"invalid\""));
    assert_eq!(queue.messages.lock().unwrap().len(), 1);
    let (status, _, _) = request(
        &site,
        Method::POST,
        &format!("{path}/invite"),
        &operator,
        "director_email=Corrected%40Olive.Example.Test",
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let second = queue.messages.lock().unwrap()[1].0.clone();
    assert_eq!(second.to, "corrected@olive.example.test");
    assert_ne!(first.invitation_id, second.invitation_id);
    assert_ne!(first.content.link, second.content.link);
    let app = db.app().await;
    assert!(
        accept_invitation(
            &app,
            &old_hash,
            &Token::generate().hash(),
            ClientKind::Web,
            None
        )
        .await
        .unwrap()
        .is_empty()
    );
    let new_hash: Vec<u8> = db
        .owner
        .query_one(
            "SELECT token_hash FROM invitations WHERE id = $1",
            &[&second.invitation_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        accept_invitation(
            &app,
            &new_hash,
            &Token::generate().hash(),
            ClientKind::Web,
            None
        )
        .await
        .unwrap()
        .len(),
        1
    );
    let before = counts(&db).await;
    assert_eq!(
        request(
            &site,
            Method::POST,
            &format!("{path}/invite"),
            &operator,
            ""
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let (_, _, body) = request(&site, Method::GET, path, &operator, "").await;
    assert!(!body.contains(&format!("action=\"{path}/invite\"")));
    assert_eq!(counts(&db).await, before);
    assert_eq!(queue.messages.lock().unwrap().len(), 2);
    drop(app);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn non_operator_and_removed_operator_cannot_open_or_submit_setup_forms() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let operator = session(&db, ids::ACCOUNT_OPERATOR).await;
    let director = session(&db, ids::ACCOUNT_SIDR_DIRECTOR).await;
    let queue = Arc::new(TestQueue::default());
    let site = router(db.clone(), queue.clone(), Quota::default());
    let (_, headers, _) = request(
        &site,
        Method::POST,
        "/ops/schools/new",
        &operator,
        &values("olive"),
    )
    .await;
    let school_path = headers["location"].to_str().unwrap();
    db.owner
        .execute(
            "UPDATE platform_operators SET removed_at = now() WHERE account_id = $1",
            &[&ids::ACCOUNT_OPERATOR],
        )
        .await
        .unwrap();
    let before = counts(&db).await;
    for actor in [&director, &operator] {
        for (method, path, body) in [
            (Method::GET, "/ops/schools/new".to_string(), String::new()),
            (
                Method::POST,
                "/ops/schools/new".to_string(),
                values("olive-other"),
            ),
            (Method::GET, school_path.to_string(), String::new()),
            (
                Method::POST,
                format!("{school_path}/invite"),
                "director_email=other%40example.test".into(),
            ),
        ] {
            assert_eq!(
                request(&site, method, &path, actor, &body).await.0,
                StatusCode::FORBIDDEN
            );
        }
    }
    assert_eq!(counts(&db).await, before);
    assert_eq!(queue.messages.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quota_hold_is_recorded_and_queue_failure_keeps_a_recoverable_school() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let operator = session(&db, ids::ACCOUNT_OPERATOR).await;
    let queue = Arc::new(TestQueue::default());
    let site = router(
        db.clone(),
        queue.clone(),
        Quota {
            daily_limit: 0,
            reserved_for_codes: 0,
        },
    );
    assert_eq!(
        request(
            &site,
            Method::POST,
            "/ops/schools/new",
            &operator,
            &values("olive")
        )
        .await
        .0,
        StatusCode::SEE_OTHER
    );
    let (message, delay) = queue.messages.lock().unwrap()[0].clone();
    assert!(delay > 0);
    assert!(
        db.owner
            .query_one(
                "SELECT queued_until IS NOT NULL FROM invitations WHERE id = $1",
                &[&message.invitation_id]
            )
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    let failed_site = router(
        db.clone(),
        Arc::new(TestQueue {
            fail: true,
            ..TestQueue::default()
        }),
        Quota::default(),
    );
    let (status, headers, _) = request(
        &failed_site,
        Method::POST,
        "/ops/schools/new",
        &operator,
        &values("olive-failed"),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let path = headers["location"].to_str().unwrap();
    assert!(path.ends_with("?mail=failed"));
    let (status, _, body) = request(&failed_site, Method::GET, path, &operator, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(
            &i18n::Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn)
                .t("ops-first-send-failed")
        )
    );
    assert!(body.contains("data-ops-submit"));
}

#[cfg(feature = "demo")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn demo_operator_route_uses_only_the_demo_mailbox_and_existing_copy_cleanup() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let db = Arc::new(db);
    let operator = session(&db, ids::ACCOUNT_OPERATOR).await;
    let handle = Db::new(TestSource(db.clone()));
    let (mailer, invitations, inbox) =
        app::demo::mailer::outbound(handle.clone(), app::Config::default().now_ms);
    let services = Services {
        settings: Settings {
            app_origin: "http://localhost:8857".into(),
            otp_pepper: "fictional-test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer,
        invitations,
        inbox: Some(inbox),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    assert!(services.outbound().iter().all(|(_, is_demo)| *is_demo));
    let site = app::router(app::Config::default())
        .layer(axum::Extension(handle))
        .layer(axum::Extension(services));
    assert_eq!(
        request(&site, Method::GET, "/ops/schools/new", &operator, "")
            .await
            .0,
        StatusCode::OK
    );
    let (status, headers, _) = request(
        &site,
        Method::POST,
        "/ops/schools/new",
        &operator,
        &values("olive"),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(
        !headers["location"]
            .to_str()
            .unwrap()
            .contains("mail=failed")
    );
    let school: Uuid = db
        .owner
        .query_one("SELECT id FROM schools WHERE slug = 'olive'", &[])
        .await
        .unwrap()
        .get(0);
    let row = db
        .owner
        .query_one(
            "SELECT recipient, body FROM demo_mailbox WHERE school_id = $1",
            &[&school],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "amina@olive.example.test");
    assert!(row.get::<_, String>(1).contains("http://localhost:8857/i/"));
    assert!(
        db.owner
            .query_one(
                "SELECT EXISTS (SELECT FROM demo_copies WHERE school_id = $1)",
                &[&school]
            )
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    db.owner
        .execute(
            "UPDATE demo_copies SET created_at = now() - interval '8 days' WHERE school_id = $1",
            &[&school],
        )
        .await
        .unwrap();
    assert_eq!(
        db.owner
            .query_one("SELECT app.demo_erase_expired(10)", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        1
    );
    assert!(
        !db.owner
            .query_one(
                "SELECT EXISTS (SELECT FROM schools WHERE id = $1)",
                &[&school]
            )
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    assert_eq!(
        request(&site, Method::GET, "/ops/schools/new", &operator, "")
            .await
            .0,
        StatusCode::OK
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn newly_accepted_director_can_open_existing_import_but_operator_cannot() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let app = db.app().await;
    let operator = Token::generate();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
         VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
            &[&ids::ACCOUNT_OPERATOR, &operator.hash().to_vec()],
        )
        .await
        .unwrap();
    let (school, membership) = (new_id(), new_id());
    let invitation = Token::generate();
    create_school(
        &app,
        &operator.hash(),
        &NewSchool {
            id: school,
            slug: "olive",
            name_ar: "مدرسة الزيتون",
            name_latin: None,
            timezone: "Africa/Tunis",
            currency: "TND",
            director: db::persons::NewPerson {
                id: new_id(),
                name_ar: Some("أمينة"),
                name_latin: None,
                email: Some("amina@olive.example.test"),
            },
            membership_id: membership,
            invitation: NewFirstInvitation {
                id: new_id(),
                token_hash: invitation.hash(),
                expires_at: domain::auth::invitation_expires_at(chrono::Utc::now()),
            },
        },
    )
    .await
    .unwrap();
    let director = Token::generate();
    assert_eq!(
        accept_invitation(
            &app,
            &invitation.hash(),
            &director.hash(),
            ClientKind::Web,
            None
        )
        .await
        .unwrap()
        .len(),
        1
    );
    let router =
        app::router(app::Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone()))));
    let path = "/s/olive/director/students/import";
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(path)
                .header("cookie", format!("__Host-mb_session={}", director.encode()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = String::from_utf8(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(body.contains("dir=\"rtl\""), "{body}");
    assert!(body.contains("/s/olive/director/students/import"), "{body}");
    let refused = router
        .oneshot(
            Request::builder()
                .uri(path)
                .header("cookie", format!("__Host-mb_session={}", operator.encode()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(refused.status(), StatusCode::SEE_OTHER);
    assert_eq!(refused.headers().get("location").unwrap(), "/sign-in");
}
