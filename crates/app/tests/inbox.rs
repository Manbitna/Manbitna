//! HTTP coverage for the Arabic inbox and the Android contract (005 FR-003–FR-012, FR-017).

use std::sync::Arc;

use access_tests::seed::{ids, scheduling::groups::ids as group, students::ids as family};
use access_tests::{TestDb, new_id};
use app::auth::{SESSION_COOKIE, Token};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct FromTestDb(Arc<TestDb>);
struct TestConnection(Client);

impl Holder for TestConnection {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for FromTestDb {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestConnection(self.0.app().await))) })
    }
}

async fn session(db: &TestDb, membership: uuid::Uuid) -> Token {
    let token = Token::generate();
    assert_eq!(db.owner.execute(
        "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at)
         SELECT app.uuid_v7(), account_id, $2, 'web', now() + interval '1 day' FROM memberships WHERE id = $1",
        &[&membership, &&token.hash()[..]],
    ).await.unwrap(), 1);
    token
}

async fn api(
    router: &axum::Router,
    method: &str,
    uri: &str,
    token: &Token,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {}", token.encode()))
        .header("idempotency-key", new_id().to_string())
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let value = serde_json::from_slice(&body.collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(
        parts
            .headers
            .get("cache-control")
            .and_then(|v| v.to_str().ok()),
        Some("no-store"),
        "{} {uri}: {value}",
        parts.status
    );
    (parts.status, value)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn student_enquiry_choices_reflect_current_school_policy() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let student = new_id();
    db.owner.execute(
        "WITH account AS (
            INSERT INTO accounts (id, email) VALUES (app.uuid_v7(), 'inbox-student@example.test') RETURNING id
         )
         INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
         SELECT $1, $2, $3, account.id, 'student', 'active', current_date - 1 FROM account",
        &[&student, &ids::SIDR, &family::PERSON_SALMA],
    ).await.unwrap();
    let db = Arc::new(db);
    let source = Db::new(FromTestDb(db.clone()));
    let router = app::router(app::Config::default()).layer(axum::Extension(source));
    let student_session = session(&db, student).await;
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let threads = format!("/api/v1/m/{student}/inbox/threads");
    let (status, page) = api(&router, "GET", &threads, &student_session, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["questionChildren"], json!([]));

    let settings = format!("/api/v1/m/{}/inbox/settings", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let (status, result) = api(&router, "PUT", &settings, &director, json!({
        "officePrimary": null, "officeBackup": null, "urgentPrimary": null, "urgentBackup": null,
        "studentQuestionAges": [{"minimumYears": 6, "maximumYears": 18}], "senderCorrections": true,
    })).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    let (status, page) = api(&router, "GET", &threads, &student_session, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["questionChildren"].as_array().unwrap().len(), 1);
    assert_eq!(page["questionChildren"][0]["id"], json!(family::STUDENT_SALMA));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn send_from_api_read_arabic_and_acknowledge_as_the_linked_guardian() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA],
    ).await.unwrap();
    let db = Arc::new(db);
    let source = Db::new(FromTestDb(db.clone()));
    let router = app::router(app::Config::default()).layer(axum::Extension(source));
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let guardian = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let teacher_inbox = format!("/api/v1/m/{}/inbox", ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    let guardian_inbox = format!("/api/v1/m/{}/inbox", family::MEMBERSHIP_SIDR_FATIMA);
    let notice_text = "درس الأربعاء في القاعة 3";
    let (status, draft) = api(&router, "POST", &format!("{teacher_inbox}/drafts"), &teacher, json!({
        "body": notice_text,
        "selection": {"mode": "groups", "groupIds": [group::SIDR_FIRST_A], "groupRecipients": "guardians"},
        "flags": {"important": true, "requestAcknowledgement": true, "pinUntil": null}
    })).await;
    assert_eq!(status, StatusCode::CREATED, "{draft}");
    let draft_path = format!("{teacher_inbox}/drafts/{}", draft["id"].as_str().unwrap());
    let (status, preview) = api(
        &router,
        "POST",
        &format!("{draft_path}/preview"),
        &teacher,
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["recipientCount"], 1);
    let (status, sent) = api(
        &router,
        "POST",
        &format!("{draft_path}/publish"),
        &teacher,
        json!({
            "draftRevision": preview["draftRevision"], "audienceDigest": preview["audienceDigest"]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{sent}");
    let notice_id = sent["id"].as_str().unwrap();

    let web = format!("/s/sidr/guardian/inbox/notices/{notice_id}");
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(web)
                .header("cookie", format!("{SESSION_COOKIE}={}", guardian.encode()))
                .header("accept-language", "ar")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = String::from_utf8_lossy(&response.into_body().collect().await.unwrap().to_bytes())
        .into_owned();
    assert!(html.contains("dir=\"rtl\""), "{html}");
    assert!(html.contains(notice_text), "{html}");
    assert!(html.contains("أمينة بوزيد"), "{html}");

    let detail = format!("{guardian_inbox}/notices/{notice_id}");
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(
        item["item"]["state"], "not_opened",
        "a GET must not register an open"
    );
    assert_eq!(item["canOpen"], true);
    assert_eq!(item["canAcknowledge"], false);
    assert_eq!(item["canViewStatus"], false);
    assert_eq!(item["canCorrect"], false);
    assert_eq!(item["canArchive"], false);
    assert_eq!(item["item"]["pinned"], false);
    let (status, problem) = api(
        &router,
        "POST",
        &format!("{detail}/acknowledgements"),
        &guardian,
        json!({"sequence": 1}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let problem_fixture: Value = serde_json::from_str(include_str!(
        "../../../specs/005-school-inbox/contracts/fixtures/acknowledgement-unavailable.json"
    )).unwrap();
    for key in ["type", "status", "code"] {
        assert_eq!(problem[key], problem_fixture[key]);
    }
    let (status, opened) = api(
        &router,
        "POST",
        &format!("{detail}/opened"),
        &guardian,
        json!({"sequence": 1}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    assert_eq!(opened["state"], "opened");
    let status_path = format!("{teacher_inbox}/notices/{notice_id}/recipients");
    let (status, recipients) = api(&router, "GET", &status_path, &teacher, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{recipients}");
    assert_eq!(recipients["items"][0]["state"], "opened");
    let (status, _) = api(
        &router,
        "GET",
        &format!("{detail}/recipients"),
        &guardian,
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    for _ in 0..2 {
        let (status, ack) = api(
            &router,
            "POST",
            &format!("{detail}/acknowledgements"),
            &guardian,
            json!({"sequence": 1}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{ack}");
        let receipt_fixture: Value = serde_json::from_str(include_str!(
            "../../../specs/005-school-inbox/contracts/fixtures/acknowledged.json"
        )).unwrap();
        assert_eq!(ack, receipt_fixture);
    }
    let (_, page) = api(
        &router,
        "GET",
        &format!("{guardian_inbox}/notices"),
        &guardian,
        Value::Null,
    )
    .await;
    assert_eq!(page["unreadCount"], 0);
    assert_eq!(page["items"][0]["state"], "acknowledged");

    let correction = format!("{teacher_inbox}/notices/{notice_id}/corrections");
    let (status, minor) = api(
        &router,
        "POST",
        &correction,
        &teacher,
        json!({
            "sequence": 1, "kind": "minor_correction", "body": "درس الأربعاء في القاعة رقم 3",
            "reason": "تصحيح لغوي", "freshAcknowledgement": false,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{minor}");
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(item["item"]["state"], "acknowledged");

    let (status, significant) = api(
        &router,
        "POST",
        &correction,
        &teacher,
        json!({
            "sequence": 2, "kind": "significant_correction", "body": "درس الأربعاء في القاعة رقم 4",
            "reason": "تغيّر مكان الدرس", "freshAcknowledgement": true,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{significant}");
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(item["item"]["state"], "not_opened");
    assert!(item["item"]["correctedAt"].is_string());
    let (status, _) = api(
        &router,
        "POST",
        &format!("{detail}/acknowledgements"),
        &guardian,
        json!({"sequence": 2}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, versions) = api(
        &router,
        "GET",
        &format!("{detail}/history"),
        &guardian,
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{versions}");
    assert_eq!(versions["items"].as_array().unwrap().len(), 3);
    assert_eq!(versions["items"][2]["body"], notice_text);

    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let archive_path = format!(
        "/api/v1/m/{}/inbox/notices/{notice_id}/archive",
        ids::MEMBERSHIP_SIDR_DIRECTOR
    );
    let (status, archived) = api(
        &router,
        "POST",
        &archive_path,
        &director,
        json!({
            "sequence": 3, "reason": "انتهى العمل بالإعلان",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{archived}");
    let (_, active) = api(
        &router,
        "GET",
        &format!("{guardian_inbox}/notices"),
        &guardian,
        Value::Null,
    )
    .await;
    assert_eq!(active["items"].as_array().unwrap().len(), 0);
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(item["item"]["archived"], true);
    assert_eq!(item["body"], "درس الأربعاء في القاعة رقم 4");

    let audit_count: i64 = db.owner.query_one(
        "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action IN ('notice.corrected', 'notice.archived') AND reason IS NOT NULL",
        &[&uuid::Uuid::parse_str(notice_id).unwrap()],
    ).await.unwrap().get(0);
    assert_eq!(audit_count, 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn teacher_can_preview_and_publish_from_a_plain_html_form() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let router =
        app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db))));
    let cookie = format!("{SESSION_COOKIE}={}", teacher.encode());
    let drafts = "/s/sidr/teacher/inbox/drafts";

    async fn form(
        router: &axum::Router,
        uri: &str,
        cookie: &str,
        fields: &[(&str, &str)],
    ) -> String {
        let data = fields
            .iter()
            .map(|(key, value)| format!("{key}={}", app::forms::url_encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        let req = Request::builder()
            .method("POST")
            .uri(uri)
            .header("cookie", cookie)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .body(Body::from(data))
            .unwrap();
        let reply = router.clone().oneshot(req).await.unwrap();
        assert_eq!(reply.status(), StatusCode::SEE_OTHER);
        reply.headers()["location"].to_str().unwrap().to_owned()
    }

    let edit = form(
        &router,
        drafts,
        &cookie,
        &[("command", &new_id().to_string())],
    )
    .await;
    let preview = form(
        &router,
        &edit,
        &cookie,
        &[
            ("command", &new_id().to_string()),
            ("revision", "1"),
            ("mode", "groups"),
            ("group", &group::SIDR_FIRST_A.to_string()),
            ("group", &group::SIDR_THIRD_A.to_string()),
            ("group_recipients", "guardians"),
            ("body", "الفصل صباح الأربعاء"),
            ("intent", "preview"),
        ],
    )
    .await;
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(&preview)
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let html = String::from_utf8_lossy(&response.into_body().collect().await.unwrap().to_bytes())
        .into_owned();
    assert!(html.contains("data-testid=\"inbox-preview\""));
    assert!(html.contains("الأولى أ") && html.contains("الثالثة أ"));
    let digest = html
        .split_once("name=\"digest\" value=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let publication = form(
        &router,
        &format!("{edit}/publish"),
        &cookie,
        &[
            ("command", &new_id().to_string()),
            ("revision", "2"),
            ("digest", digest),
        ],
    )
    .await;
    assert!(publication.starts_with("/s/sidr/teacher/inbox/notices/"));
}

#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delivery_retries_the_same_dispatch_then_skips_a_reminder_acknowledged_after_fanout() {
    use access_tests::inbox as fixtures;
    use app::inbox::delivery::{self, MailTransport, Outbound, Push, PushAlert, Work};
    use app::mail::{DevMailer, MailError};
    use app::services::Settings;
    use db::inbox::{self, ReceiptEvent, dispatch};
    use domain::inbox::{Flags, Selection};
    use std::sync::Mutex;
    use uuid::Uuid;

    #[derive(Default)]
    struct FakePush(Mutex<Vec<Uuid>>);

    impl Push for FakePush {
        fn send<'a>(&'a self, alert: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>> {
            Box::pin(async move {
                assert!(matches!(
                    alert.destination,
                    delivery::PushDestination::Fcm(_)
                ));
                assert!(alert.ttl_seconds <= 23 * 3600 && alert.path.starts_with("/inbox/open/"));
                let mut attempts = self.0.lock().unwrap();
                attempts.push(alert.dispatch_id);
                if attempts.len() == 1 {
                    Err(MailError::Transient {
                        retry_after_secs: Some(90),
                        detail: "retry in test".into(),
                    })
                } else {
                    Ok(())
                }
            })
        }
    }

    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    dispatch::register(&req, dispatch::Device::Fcm("fictional-token"), new_id())
        .await
        .unwrap();
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(
        &req,
        Selection::AllGuardians,
        Flags {
            request_acknowledgement: true,
            ..Flags::default()
        },
    )
    .await;
    let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence)
        .await
        .unwrap()
        .unwrap();
    req.commit().await.unwrap();
    let push = Arc::new(FakePush::default());
    let mailer = Arc::new(DevMailer::new(|_| {}));
    let ports = Outbound {
        push: push.clone(),
        email: Arc::new(MailTransport(mailer.clone())),
    };
    let source = Db::new(FromTestDb(db.clone()));
    let settings = Settings {
        app_origin: app::school_host::WebOrigin::production("https://example.test", true).unwrap(),
        otp_pepper: "fictional-pepper".into(),
    };
    let now = (app::Config::default().now_ms)();
    let school_id = ids::SIDR;
    let fanout = Work::InboxFanout {
        school_id,
        intent_id: intent,
    };
    let work = delivery::process(&source, &ports, &settings, fanout, now)
        .await
        .unwrap();
    assert_eq!(work.len(), 1);
    let work = work.into_iter().next().unwrap();
    for _ in 0..2 {
        assert!(
            delivery::process(&source, &ports, &settings, work.clone(), now)
                .await
                .unwrap()
                .is_empty()
        );
    }
    let ids = push.0.lock().unwrap().clone();
    assert_eq!(ids.len(), 1, "duplicate jobs respect due time");
    let recipient = fixtures::notice_recipient(&db, notice.id, family::MEMBERSHIP_SIDR_KARIM).await;
    let link = format!("https://sidr.example.test/inbox/open/{}", delivery::locator(family::MEMBERSHIP_SIDR_KARIM, recipient));
    let emails = mailer.outbox();
    assert_eq!(emails.len(), 1, "no duplicate or fallback email for the recipient with push");
    assert!(emails[0].html.contains(&link) && emails[0].text.contains(&link));
    db.owner
        .execute(
            "UPDATE inbox_dispatches SET due_at = now() WHERE id = $1",
            &[&ids[0]],
        )
        .await
        .unwrap();
    delivery::process(&source, &ports, &settings, work, now)
        .await
        .unwrap();
    assert_eq!(*push.0.lock().unwrap(), vec![ids[0], ids[0]]);

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let reminder = inbox::remind(&req, notice.id, 1, new_id()).await.unwrap();
    req.commit().await.unwrap();
    let work = delivery::process(
        &source,
        &ports,
        &settings,
        Work::InboxFanout {
            school_id,
            intent_id: reminder.intent_id.unwrap(),
        },
        now,
    )
    .await
    .unwrap();
    assert_eq!(work.len(), 1);
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    for event in [ReceiptEvent::Opened, ReceiptEvent::Acknowledged] {
        inbox::record_receipt(&req, notice.id, 1, new_id(), event)
            .await
            .unwrap();
    }
    req.commit().await.unwrap();
    delivery::process(
        &source,
        &ports,
        &settings,
        work.into_iter().next().unwrap(),
        now,
    )
    .await
    .unwrap();
    assert_eq!(push.0.lock().unwrap().len(), 2);
}
