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

/// What a browser sends when a person goes to a page (as opposed to a prefetch or a script's fetch).
const NAVIGATION: [(&str, &str); 2] = [("sec-fetch-mode", "navigate"), ("sec-fetch-dest", "document")];

/// A web page request as a signed-in browser makes it, with the headers it adds on its own.
async fn page(router: &axum::Router, method: &str, uri: &str, token: &Token, headers: &[(&str, &str)]) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("cookie", format!("{SESSION_COOKIE}={}", token.encode()))
        .header("accept-language", "ar");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = router.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
    let status = response.status();
    (status, String::from_utf8_lossy(&response.into_body().collect().await.unwrap().to_bytes()).into_owned())
}

/// Where a navigation to `uri` sends the browser on (the `Location` of its answer).
#[cfg(not(feature = "demo"))]
async fn redirect(router: &axum::Router, uri: &str, token: &Token) -> (StatusCode, Option<String>) {
    let request = Request::builder()
        .uri(uri)
        .header("cookie", format!("{SESSION_COOKIE}={}", token.encode()))
        .header("sec-fetch-mode", "navigate")
        .header("sec-fetch-dest", "document")
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let location = response.headers().get("location").and_then(|v| v.to_str().ok()).map(str::to_string);
    (response.status(), location)
}

/// A form post as a browser sends it from one of the site's own pages.
#[cfg(not(feature = "demo"))]
async fn post_form(router: &axum::Router, uri: &str, token: &Token, body: &str) -> (StatusCode, Option<String>) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("cookie", format!("{SESSION_COOKIE}={}", token.encode()))
        .header("content-type", "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let location = response.headers().get("location").and_then(|v| v.to_str().ok()).map(str::to_string);
    (response.status(), location)
}

/// How many receipts (openings and acknowledgements) one person's copy of a notice has.
async fn receipts(db: &TestDb, notice: &str, person: uuid::Uuid) -> i64 {
    db.owner
        .query_one(
            "SELECT count(*) FROM inbox_recipient_receipts r JOIN inbox_recipients p
               ON p.school_id = r.school_id AND p.id = r.recipient_id
              WHERE p.notice_id = $1 AND p.person_id = $2",
            &[&uuid::Uuid::parse_str(notice).unwrap(), &person],
        )
        .await
        .unwrap()
        .get(0)
}

/// How many receipts every copy of a notice has, whoever it was sent to.
#[cfg(not(feature = "demo"))]
async fn all_receipts(db: &TestDb, notice: uuid::Uuid) -> i64 {
    db.owner
        .query_one(
            "SELECT count(*) FROM inbox_recipient_receipts r JOIN inbox_recipients p
               ON p.school_id = r.school_id AND p.id = r.recipient_id WHERE p.notice_id = $1",
            &[&notice],
        )
        .await
        .unwrap()
        .get(0)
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

    let detail = format!("{guardian_inbox}/notices/{notice_id}");
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(item["item"]["state"], "not_opened", "an API read registers nothing");
    assert_eq!(item["canOpen"], true);
    // One acknowledgement also records the opening (015 FR-026), so it is offered before the notice is opened.
    assert_eq!(item["canAcknowledge"], true);
    assert_eq!(item["canViewStatus"], false);
    assert_eq!(item["canCorrect"], false);
    assert_eq!(item["canArchive"], false);
    assert_eq!(item["item"]["pinned"], false);

    // A page fetched ahead of any tap, a preview, a HEAD and a script's fetch open nothing.
    let web = format!("/s/sidr/guardian/inbox/notices/{notice_id}");
    for speculative in [
        ("sec-purpose", "prefetch;anonymous-client-ip"),
        ("sec-purpose", "prefetch;prerender"),
        ("purpose", "prefetch"),
        ("x-moz", "prefetch"),
    ] {
        let (status, _) = page(&router, "GET", &web, &guardian, &[speculative]).await;
        assert_eq!(status, StatusCode::TOO_EARLY, "{speculative:?} is declined, never displayed");
    }
    assert_eq!(page(&router, "HEAD", &web, &guardian, &[]).await.0, StatusCode::OK);
    let script = [("sec-fetch-mode", "cors"), ("sec-fetch-dest", "empty")];
    assert_eq!(page(&router, "GET", &web, &guardian, &script).await.0, StatusCode::OK);
    assert_eq!(receipts(&db, notice_id, family::PERSON_FATIMA).await, 0, "none of them opened the notice");
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(item["item"]["state"], "not_opened");

    // Going to the page is what opens it: no tap on a "mark as opened" button, and no acknowledgement.
    let (status, html) = page(&router, "GET", &web, &guardian, &NAVIGATION).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("dir=\"rtl\""), "{html}");
    assert!(html.contains(notice_text), "{html}");
    assert!(html.contains("أمينة بوزيد"), "{html}");
    assert!(html.contains("/acknowledgements"), "the one explicit act that remains is on the page");
    assert!(!html.contains("/opened"), "nothing to tap to record an opening");
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(item["item"]["state"], "opened");
    assert_eq!(item["canOpen"], false);
    assert_eq!(item["canAcknowledge"], true, "opened is not acknowledged");
    page(&router, "GET", &web, &guardian, &NAVIGATION).await;
    assert_eq!(receipts(&db, notice_id, family::PERSON_FATIMA).await, 1, "a revisit writes nothing");
    // The sender's own copy of the page is theirs to read, not an opening.
    let sender = page(&router, "GET", &format!("/s/sidr/teacher/inbox/notices/{notice_id}"), &teacher, &NAVIGATION).await;
    assert_eq!(sender.0, StatusCode::OK);
    assert_eq!(receipts(&db, notice_id, ids::PERSON_SIDR_AMINA).await, 0);

    // The explicit API call stays available for a client that displays the notice itself; it is a no-op now.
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
    assert_eq!(receipts(&db, notice_id, family::PERSON_FATIMA).await, 1);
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
    // An archived notice can no longer be acknowledged (archiving is itself the latest revision).
    let (status, problem) = api(
        &router,
        "POST",
        &format!("{detail}/acknowledgements"),
        &guardian,
        json!({"sequence": 4}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    let problem_fixture: Value = serde_json::from_str(include_str!(
        "../../../specs/005-school-inbox/contracts/fixtures/acknowledgement-unavailable.json"
    )).unwrap();
    for key in ["type", "status", "code"] {
        assert_eq!(problem[key], problem_fixture[key]);
    }

    let audit_count: i64 = db.owner.query_one(
        "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action IN ('notice.corrected', 'notice.archived') AND reason IS NOT NULL",
        &[&uuid::Uuid::parse_str(notice_id).unwrap()],
    ).await.unwrap().get(0);
    assert_eq!(audit_count, 3);
}

/// 015 FR-026: a notice is opened by going to it (from the list, from an alert's link, by the address),
/// never by a link that only resolves, a list, or a page fetched ahead; the opening is not an
/// acknowledgement, and one acknowledgement from a notice never opened records both.
#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn going_to_a_notice_opens_it_and_acknowledging_is_one_act_that_also_records_the_opening() {
    use access_tests::inbox as fixtures;
    use app::inbox::delivery;
    use domain::inbox::{Flags, Selection};

    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(
        &req,
        Selection::AllGuardians,
        Flags { request_acknowledgement: true, ..Flags::default() },
    )
    .await;
    req.commit().await.unwrap();
    let id = notice.id.to_string();
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let karim = session(&db, family::MEMBERSHIP_SIDR_KARIM).await;
    let fatima = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let here = format!("/s/sidr/guardian/inbox/notices/{id}");

    // The list shows the notice as a plain link and opens nothing, for anyone who reads it.
    let (status, list) = page(&router, "GET", "/s/sidr/guardian/inbox", &karim, &NAVIGATION).await;
    assert_eq!(status, StatusCode::OK);
    assert!(list.contains(&format!("href=\"{here}\"")), "{list}");
    assert!(!list.contains("/opened"), "no button to mark a notice opened");
    assert_eq!(all_receipts(&db, notice.id).await, 0);

    // The link in an alert resolves to the notice and records nothing itself; the page it leads to does.
    let recipient = fixtures::notice_recipient(&db, notice.id, family::MEMBERSHIP_SIDR_KARIM).await;
    let link = format!("/inbox/open/{}", delivery::locator(family::MEMBERSHIP_SIDR_KARIM, recipient));
    assert_eq!(redirect(&router, &link, &karim).await, (StatusCode::SEE_OTHER, Some(here.clone())));
    assert_eq!(all_receipts(&db, notice.id).await, 0, "resolving a link is not an opening");
    // Fetched ahead of the tap, as the speculation rules of every page would, the notice is not shown.
    let ahead = [("sec-purpose", "prefetch")];
    assert_eq!(page(&router, "GET", &here, &karim, &ahead).await.0, StatusCode::TOO_EARLY);
    assert_eq!(all_receipts(&db, notice.id).await, 0);
    let (status, html) = page(&router, "GET", &here, &karim, &NAVIGATION).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains(&format!("{here}/acknowledgements")), "{html}");
    assert_eq!(receipts(&db, &id, family::PERSON_KARIM).await, 1, "going to the notice opened it");
    assert_eq!(all_receipts(&db, notice.id).await, 1, "it opened nobody else's copy");
    // The person who sent it reads the notice without being its recipient, and leaves no receipt.
    let theirs = format!("/s/sidr/director/inbox/notices/{id}");
    assert_eq!(page(&router, "GET", &theirs, &director, &NAVIGATION).await.0, StatusCode::OK);
    assert_eq!(all_receipts(&db, notice.id).await, 1);

    // The acknowledgement is its own act, from the page, with no JavaScript.
    let (status, location) = post_form(&router, &format!("{here}/acknowledgements"), &karim, &format!("command={}&revision=1", new_id())).await;
    assert_eq!((status, location), (StatusCode::SEE_OTHER, Some(here.clone())));
    assert_eq!(receipts(&db, &id, family::PERSON_KARIM).await, 2, "one opening and one acknowledgement");
    // The same act again (a second tap, another device) adds nothing.
    let (status, _) = post_form(&router, &format!("{here}/acknowledgements"), &karim, &format!("command={}&revision=1", new_id())).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(receipts(&db, &id, family::PERSON_KARIM).await, 2);

    // Acknowledging a notice never opened records the opening with it, once.
    assert_eq!(receipts(&db, &id, family::PERSON_FATIMA).await, 0);
    let (status, _) = post_form(&router, &format!("{here}/acknowledgements"), &fatima, &format!("command={}&revision=1", new_id())).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(receipts(&db, &id, family::PERSON_FATIMA).await, 2);
    let kinds: Vec<String> = db
        .owner
        .query(
            "SELECT r.event_kind FROM inbox_recipient_receipts r JOIN inbox_recipients p
               ON p.school_id = r.school_id AND p.id = r.recipient_id
              WHERE p.notice_id = $1 AND p.person_id = $2 ORDER BY r.event_kind",
            &[&notice.id, &family::PERSON_FATIMA],
        )
        .await
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect();
    assert_eq!(kinds, ["acknowledged", "opened"]);
    // Her page afterwards shows it acknowledged, and a revisit is still a no-op.
    let (_, html) = page(&router, "GET", &here, &fatima, &NAVIGATION).await;
    assert!(html.contains("تم تأكيد الاطّلاع"), "{html}");
    assert!(!html.contains(&format!("{here}/acknowledgements")), "nothing left to acknowledge: {html}");
    assert_eq!(all_receipts(&db, notice.id).await, 4);
}

/// 050 FR-019 to FR-021: a title is optional, travels with the notice and its thread, and a
/// correction keeps it unless it says otherwise.
#[tokio::test]
async fn a_notice_and_a_private_thread_can_carry_a_title() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA],
    ).await.unwrap();
    let db = Arc::new(db);
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let guardian = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let teacher_inbox = format!("/api/v1/m/{}/inbox", ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    let guardian_inbox = format!("/api/v1/m/{}/inbox", family::MEMBERSHIP_SIDR_FATIMA);
    let (status, draft) = api(&router, "POST", &format!("{teacher_inbox}/drafts"), &teacher, json!({
        "title": " اجتماع أولياء الأمور ", "body": "يوم الخميس",
        "selection": {"mode": "groups", "groupIds": [group::SIDR_FIRST_A], "groupRecipients": "guardians"},
        "flags": {"important": false, "requestAcknowledgement": false, "pinUntil": null}
    })).await;
    assert_eq!(status, StatusCode::CREATED, "{draft}");
    assert_eq!(draft["content"]["title"], "اجتماع أولياء الأمور");
    let path = format!("{teacher_inbox}/drafts/{}", draft["id"].as_str().unwrap());
    let (_, preview) = api(&router, "POST", &format!("{path}/preview"), &teacher, Value::Null).await;
    let (status, sent) = api(&router, "POST", &format!("{path}/publish"), &teacher, json!({
        "draftRevision": preview["draftRevision"], "audienceDigest": preview["audienceDigest"]
    })).await;
    assert_eq!(status, StatusCode::CREATED, "{sent}");
    let notice = sent["id"].as_str().unwrap();
    let detail = format!("{guardian_inbox}/notices/{notice}");
    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    assert_eq!(item["item"]["title"], "اجتماع أولياء الأمور", "{item}");

    let corrections = format!("{teacher_inbox}/notices/{notice}/corrections");
    for (sequence, title, expected) in [(1, None, json!("اجتماع أولياء الأمور")), (2, Some(""), Value::Null)] {
        let mut body = json!({"sequence": sequence, "kind": "minor_correction", "body": "يوم الأحد",
            "reason": "تاريخ", "freshAcknowledgement": false});
        if let Some(title) = title {
            body["title"] = json!(title);
        }
        let (status, done) = api(&router, "POST", &corrections, &teacher, body).await;
        assert_eq!(status, StatusCode::CREATED, "{done}");
        let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
        assert_eq!(item["item"]["title"], expected, "{item}");
    }

    let (_, item) = api(&router, "GET", &detail, &guardian, Value::Null).await;
    let (status, thread) = api(&router, "POST", &format!("{guardian_inbox}/threads"), &guardian, json!({
        "kind": "notice_reply", "noticeId": notice, "childId": item["replyChildren"][0]["id"],
        "title": "موعد الاجتماع", "body": "متى يبدأ؟"
    })).await;
    assert_eq!(status, StatusCode::CREATED, "{thread}");
    let path = format!("{guardian_inbox}/threads/{}", thread["id"].as_str().unwrap());
    let (_, thread) = api(&router, "GET", &path, &guardian, Value::Null).await;
    assert_eq!(thread["thread"]["title"], "موعد الاجتماع", "{thread}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn teacher_can_preview_and_publish_from_a_plain_html_form() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let db = Arc::new(db);
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let router =
        app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db))));
    let cookie = format!("{SESSION_COOKIE}={}", teacher.encode());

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
        "/s/sidr/teacher/inbox/compose",
        &cookie,
        &[("command", &new_id().to_string()), ("mode", "")],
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

/// 017 US2: `apns` registers a lowercase-hex token of 64 to 200 characters; a demo server accepts only `demo`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn apns_registration_takes_only_a_hex_token_and_a_demo_server_refuses_it() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let devices = format!("/api/v1/m/{}/inbox/devices", ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    let accepted = if cfg!(feature = "demo") { StatusCode::UNPROCESSABLE_ENTITY } else { StatusCode::CREATED };

    for token in ["0".repeat(64), "ab12".repeat(50), "f".repeat(200)] {
        let (status, body) = api(&router, "POST", &devices, &teacher, json!({"kind": "apns", "token": token})).await;
        assert_eq!(status, accepted, "{} characters: {body}", token.len());
    }
    for token in ["a".repeat(63), "a".repeat(201), "A".repeat(64), "g".repeat(64), format!("{} ", "a".repeat(64)), String::new()] {
        let (status, body) = api(&router, "POST", &devices, &teacher, json!({"kind": "apns", "token": token})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{token:?}: {body}");
    }
    let (status, _) = api(&router, "POST", &devices, &teacher, json!({"kind": "apns", "token": "a".repeat(64), "extra": 1})).await;
    assert!(status.is_client_error());
    let (status, _) = api(&router, "POST", &devices, &teacher, json!({"kind": "apns"})).await;
    assert!(status.is_client_error());
    if !cfg!(feature = "demo") {
        let kinds: Vec<String> = db.owner.query("SELECT DISTINCT kind FROM inbox_devices", &[]).await.unwrap()
            .iter().map(|row| row.get(0)).collect();
        assert_eq!(kinds, ["apns"]);
    }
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
    let logo = format!("{}-fictional-email.png", ids::SIDR);
    db.owner.execute("UPDATE schools SET logo_object_key=$1 WHERE id=$2", &[&logo, &ids::SIDR]).await.unwrap();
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
        releases: &app::release::NONE,
        log: None,
    };
    let source = Db::new(FromTestDb(db.clone()));
    let settings = Settings {
        app_origin: app::school_host::WebOrigin::production("https://example.test", true).unwrap(),
        otp_pepper: "fictional-pepper".into(), check_in_secret: "fictional-check-in-secret".into(),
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
    assert_eq!(emails.len(), 2, "one email each for the two who turned email on, push or not, and no duplicate");
    let emails: Vec<_> = emails.into_iter().filter(|e| e.text.contains(&link)).collect();
    assert_eq!(emails.len(), 1);
    assert!(emails[0].html.contains(&link) && emails[0].text.contains(&link));
    assert!(emails[0].html.contains(design::palette("sidr").unwrap().light.main));
    assert!(emails[0].html.contains(&format!("https://sidr.example.test/logos/{logo}")));
    assert!(emails[0].html.contains("بدعم من منبتنا"));
    assert!(!emails[0].html.contains("مدرسة النور"));
    // 050 US3: the preferences of the recipient's school role, behind sign-in.
    let preferences = "https://sidr.example.test/guardian/notifications/preferences";
    assert!(emails[0].html.contains(preferences) && emails[0].text.contains(preferences), "{}", emails[0].text);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notification_categories_are_scoped_and_mandatory_categories_cannot_be_disabled() {
    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let fatima = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let karim = session(&db, family::MEMBERSHIP_SIDR_KARIM).await;
    let path = format!("/api/v1/m/{}/notification-preferences", family::MEMBERSHIP_SIDR_FATIMA);
    let (status, body) = api(&router, "GET", &path, &fatima, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let categories = body["categories"].as_array().unwrap();
    // 050 FR-002: a guardian sees the nine categories that reach one, no staff category among them.
    assert_eq!(categories.len(), 9);
    assert!(!categories.iter().any(|c| ["cover_action", "register_reminders", "extra_sessions"].contains(&c["category"].as_str().unwrap())));
    assert!(categories.iter().all(|c| c["enabled"] == true));
    let (status, body) = api(&router, "PUT", &path, &fatima, json!({"category":"school_notices", "enabled":false})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["categories"].as_array().unwrap().iter().find(|c| c["category"] == "school_notices").unwrap()["enabled"], false);
    // Mandatory push categories cannot be switched off (037 FR-002).
    for category in ["essential_notices", "cover_action", "urgent_presence_requests", "extra_sessions", "unknown"] {
        let (status, _) = api(&router, "PUT", &path, &fatima, json!({"category":category, "enabled":false})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (status, _) = api(&router, "GET", &path, &karim, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

/// 005 FR-029, FR-030, FR-036 (amended 2026-12-20): the office addresses the guardians of named pupils
/// from the web composer, unticks one guardian in the preview and must confirm a pupil left with none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn office_addresses_named_pupils_and_unticks_a_guardian_from_the_web_composer() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let db = Arc::new(db);
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let router =
        app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let cookie = format!("{SESSION_COOKIE}={}", director.encode());

    async fn form(router: &axum::Router, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> (StatusCode, String) {
        let data = fields
            .iter()
            .map(|(key, value)| format!("{key}={}", app::forms::url_encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        let reply = router.clone().oneshot(Request::builder()
            .method("POST").uri(uri).header("cookie", cookie)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .body(Body::from(data)).unwrap()).await.unwrap();
        let status = reply.status();
        let location = reply.headers().get("location").map(|l| l.to_str().unwrap().to_owned()).unwrap_or_default();
        (status, location)
    }
    async fn get(router: &axum::Router, uri: &str, cookie: &str) -> String {
        let response = router.clone().oneshot(Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap()).await.unwrap();
        String::from_utf8_lossy(&response.into_body().collect().await.unwrap().to_bytes()).into_owned()
    }
    let digest = |html: &str| html.split_once("name=\"digest\" value=\"").unwrap().1.split('"').next().unwrap().to_owned();

    let (_, edit) = form(&router, "/s/sidr/director/inbox/compose", &cookie, &[("command", &new_id().to_string()), ("mode", "")]).await;
    let compose = get(&router, &edit, &cookie).await;
    assert!(compose.contains("data-inbox-pupils") && compose.contains("value=\"pupils\""));
    let (_, preview) = form(&router, &edit, &cookie, &[
        ("command", &new_id().to_string()), ("revision", "1"), ("mode", "pupils"),
        ("pupil", &family::STUDENT_AMINE.to_string()), ("body", "موعد مع وليّ الأمر"), ("intent", "preview"),
    ]).await;
    let html = get(&router, &preview, &cookie).await;
    assert_eq!(html.matches("data-testid=\"inbox-preview-pupil\"").count(), 1);
    assert_eq!(html.matches("name=\"guardian\"").count(), 2, "both of أمين's parents, by name");

    // Untick both: the pupil is flagged and publishing needs the confirmation.
    for guardian in [family::GUARDIAN_FATIMA, family::GUARDIAN_KARIM] {
        let (status, back) = form(&router, &format!("{edit}/guardians"), &cookie, &[
            ("student", &family::STUDENT_AMINE.to_string()), ("guardian", &guardian.to_string()), ("ticked", "0"),
        ]).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert!(back.ends_with("?preview=1"));
    }
    let html = get(&router, &format!("{edit}?preview=1"), &cookie).await;
    assert!(html.contains("data-flagged=\"true\"") && html.contains("name=\"confirm_no_recipient\""));
    let fields = [("command", new_id().to_string()), ("revision", "2".into()), ("digest", digest(&html))];
    let refs: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, _) = form(&router, &format!("{edit}/publish"), &cookie, &refs).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Tick فاطمة back and publish one notice to her alone.
    form(&router, &format!("{edit}/guardians"), &cookie, &[
        ("student", &family::STUDENT_AMINE.to_string()), ("guardian", &family::GUARDIAN_FATIMA.to_string()), ("ticked", "1"),
    ]).await;
    let html = get(&router, &format!("{edit}?preview=1"), &cookie).await;
    assert!(!html.contains("name=\"confirm_no_recipient\""));
    let fields = [("command", new_id().to_string()), ("revision", "2".into()), ("digest", digest(&html))];
    let refs: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, notice) = form(&router, &format!("{edit}/publish"), &cookie, &refs).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let notice: uuid::Uuid = notice.rsplit('/').next().unwrap().split('?').next().unwrap().parse().unwrap();
    let people: i64 = db.owner.query_one("SELECT count(*) FROM inbox_recipients WHERE notice_id = $1", &[&notice]).await.unwrap().get(0);
    assert_eq!(people, 1);
    let choices: i64 = db.owner.query_one("SELECT count(*) FROM inbox_pupil_choices", &[]).await.unwrap().get(0);
    assert_eq!(choices, 3, "every tick and untick is kept with the send");
}

/// 005 FR-030 over the JSON API: a pupil left without recipients refuses publishing with the stable
/// `pupils_unconfirmed` code until `confirmNoRecipient`; the office's untick returns the new preview.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_publish_of_a_pupil_without_recipients_needs_the_confirmation() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let db = Arc::new(db);
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let router =
        app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let inbox = format!("/api/v1/m/{}/inbox", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let (status, draft) = api(&router, "POST", &format!("{inbox}/drafts"), &director, json!({
        "body": "موعد مع وليّ الأمر",
        "selection": {"mode": "pupils", "studentIds": [family::STUDENT_LEILA]},
        "flags": {"important": false, "requestAcknowledgement": false},
    })).await;
    assert_eq!(status, StatusCode::CREATED, "{draft}");
    assert_eq!(draft["content"]["selection"]["studentIds"][0], family::STUDENT_LEILA.to_string());
    let path = format!("{inbox}/drafts/{}", draft["id"].as_str().unwrap());
    // Dropping studentIds cannot empty the per-pupil draft.
    let (status, _) = api(&router, "PUT", &path, &director, json!({"expectedRevision": 1, "content": {
        "body": "x", "selection": {"mode": "pupils"}, "flags": {"important": false, "requestAcknowledgement": false},
    }})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, preview) = api(&router, "PUT", &format!("{path}/guardians"), &director, json!({
        "studentId": family::STUDENT_LEILA, "guardianId": family::GUARDIAN_FATIMA, "ticked": false,
    })).await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["pupils"][0]["flagged"], true);
    assert_eq!(preview["pupils"][0]["guardians"][0]["ticked"], false);
    let publish = |confirm: bool| json!({"draftRevision": preview["draftRevision"],
        "audienceDigest": preview["audienceDigest"], "confirmNoRecipient": confirm});
    let (status, problem) = api(&router, "POST", &format!("{path}/publish"), &director, publish(false)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(problem["code"], "pupils_unconfirmed");
    assert!(!problem["title"].as_str().unwrap_or_default().is_empty());
    let (status, _) = api(&router, "POST", &format!("{path}/publish"), &director, publish(true)).await;
    assert_eq!(status, StatusCode::CREATED);
}

/// 046: the recipients of a notice by view, and the API's counts only for a client that asks.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recipients_take_a_view_and_count_it_when_asked() {
    use access_tests::inbox as fixtures;
    use domain::inbox::{Flags, Selection};

    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    req.commit().await.unwrap();
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let base = format!("/api/v1/m/{}/inbox/notices/{}/recipients", ids::MEMBERSHIP_SIDR_DIRECTOR, notice.id);

    let (status, old) = api(&router, "GET", &base, &director, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{old}");
    assert!(old.get("views").is_none() && old.get("total").is_none(), "{old}");
    let (_, opened) = api(&router, "GET", &format!("{base}?view=opened"), &director, Value::Null).await;
    assert_eq!((opened["total"].as_u64(), opened["items"].as_array().unwrap().len()), (Some(0), 0), "{opened}");
    assert_eq!(opened["views"][0]["count"].as_u64(), old["items"].as_array().map(|i| i.len() as u64));

    // The web opens on those who have not opened it, and an unknown view falls back to that.
    let web = format!("/s/sidr/director/inbox/notices/{}/recipients", notice.id);
    for address in [web.clone(), format!("{web}?view=nope")] {
        let (status, html) = page(&router, "GET", &address, &director, &NAVIGATION).await;
        assert!(status == StatusCode::OK && html.contains("data-testid=\"recipient-"), "{html}");
    }
    let (_, html) = page(&router, "GET", &format!("{web}?view=opened"), &director, &NAVIGATION).await;
    assert!(!html.contains("data-testid=\"recipient-"));
}

/// 050 FR-014, US3: a link in an email never grants access; once it has ended, sign-in leads to a
/// page that shows nothing of the item. FR-016: an email that waits past its deadline for quota is
/// dropped and counted for the operator.
#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ended_access_shows_nothing_and_a_quota_drop_is_counted() {
    use access_tests::inbox as fixtures;
    use app::inbox::delivery::{self, MailTransport, Outbound, Push, PushAlert, Work};
    use app::mail::{DevMailer, MailError};
    use app::services::Settings;
    use db::inbox::dispatch;
    use domain::inbox::{Flags, Selection};

    struct NoPush;
    impl Push for NoPush {
        fn send<'a>(&'a self, _: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>> {
            Box::pin(async { Ok(()) })
        }
    }

    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence).await.unwrap().unwrap();
    req.commit().await.unwrap();

    // The day's quota, the sign-in reserve aside, is taken; the next one starts after the deadline.
    let now = app::mail::next_quota_day_ms((app::Config::default().now_ms)()) - 86_400_000 + 1_000;
    let day = app::jobs::quota_date(now);
    db.owner.execute(
        "INSERT INTO mail_quota_reservations (day, kind, id) SELECT $1, 'inbox', app.uuid_v7() FROM generate_series(1, 80)",
        &[&day],
    ).await.unwrap();
    let mailer = Arc::new(DevMailer::new(|_| {}));
    let ports = Outbound { push: Arc::new(NoPush), email: Arc::new(MailTransport(mailer.clone())), releases: &app::release::NONE, log: None };
    let source = Db::new(FromTestDb(db.clone()));
    let settings = Settings {
        app_origin: "http://localhost:8787".into(),
        otp_pepper: "fictional-pepper".into(), check_in_secret: "fictional-check-in-secret".into(),
    };
    let mut work = vec![Work::InboxFanout { school_id: ids::SIDR, intent_id: intent }];
    while let Some(next) = work.pop() {
        work.extend(delivery::process(&source, &ports, &settings, next, now).await.unwrap());
    }
    assert!(mailer.outbox().is_empty(), "nothing is sent past the quota");
    let dropped: i64 = db.owner.query_one(
        "SELECT value FROM usage_daily WHERE day = $1 AND metric = 'emails_skipped'", &[&day],
    ).await.unwrap().get(0);
    assert_eq!(dropped, 1);

    // Access ends after the email went out: its link shows nothing of the notice.
    let recipient = fixtures::notice_recipient(&db, notice.id, family::MEMBERSHIP_SIDR_KARIM).await;
    let link = format!("/inbox/open/{}", delivery::locator(family::MEMBERSHIP_SIDR_KARIM, recipient));
    let karim = session(&db, family::MEMBERSHIP_SIDR_KARIM).await;
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    assert_eq!(redirect(&router, &link, &karim).await.0, StatusCode::SEE_OTHER);
    db.owner.execute(
        "UPDATE memberships SET status = 'ended', ends_on = current_date, ended_reason = 'test' WHERE id = $1",
        &[&family::MEMBERSHIP_SIDR_KARIM],
    ).await.unwrap();
    let (status, html) = page(&router, "GET", &link, &karim, &NAVIGATION).await;
    assert!(status.is_client_error(), "{status}");
    assert!(!html.contains(&notice.id.to_string()), "{html}");
}

#[cfg(not(feature = "demo"))]
mod email_delivery {
    use super::*;
    use app::inbox::delivery::{self, InboxEmail, Outbound, Push, PushAlert, ScopedEmail, Work};
    use app::mail::MailError;
    use app::services::Settings;
    use db::inbox::dispatch;
    use domain::inbox::{Flags, Selection};
    use domain::notifications::Category;
    use std::sync::Mutex;

    struct NoPush;
    impl Push for NoPush {
        fn send<'a>(&'a self, _: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>> {
            Box::pin(async { Ok(()) })
        }
    }

    /// Keeps every attempt as (address, idempotency key); `down` refuses them all for now.
    #[derive(Default)]
    struct Mail {
        sent: Mutex<Vec<(String, Option<String>)>>,
        down: bool,
    }
    impl InboxEmail for Mail {
        fn send<'a>(&'a self, email: &'a ScopedEmail<'_>) -> BoxFuture<'a, Result<(), MailError>> {
            Box::pin(async move {
                self.sent.lock().unwrap().push((email.message.to.clone(), email.message.idempotency_key.clone()));
                if self.down {
                    Err(MailError::Transient { retry_after_secs: None, detail: "down in test".into() })
                } else {
                    Ok(())
                }
            })
        }
    }

    struct Delivery {
        source: Db,
        ports: Outbound,
        mail: Arc<Mail>,
    }

    impl Delivery {
        fn new(db: &Arc<TestDb>, down: bool) -> Delivery {
            let mail = Arc::new(Mail { down, ..Mail::default() });
            Delivery {
                source: Db::new(FromTestDb(db.clone())),
                ports: Outbound { push: Arc::new(NoPush), email: mail.clone(), releases: &app::release::NONE, log: None },
                mail,
            }
        }

        async fn process(&self, work: Work) -> Vec<Work> {
            let settings = Settings {
                app_origin: "http://localhost:8787".into(),
                otp_pepper: "fictional-pepper".into(),
                check_in_secret: "fictional-check-in-secret".into(),
            };
            delivery::process(&self.source, &self.ports, &settings, work, (app::Config::default().now_ms)()).await.unwrap()
        }

        async fn drain(&self, intent: uuid::Uuid) {
            let mut work = vec![Work::InboxFanout { school_id: ids::SIDR, intent_id: intent }];
            while let Some(next) = work.pop() {
                work.extend(self.process(next).await);
            }
        }

        fn sent(&self) -> Vec<(String, Option<String>)> {
            self.mail.sent.lock().unwrap().clone()
        }
    }

    async fn email_on(db: &TestDb, conn: &mut db::tokio_postgres::Client, membership: uuid::Uuid, category: Category) {
        let req = db.act_as(conn, membership).await;
        db::notifications::set_email_preference(&req, category, true).await.unwrap();
        req.commit().await.unwrap();
    }

    async fn notice(db: &TestDb, conn: &mut db::tokio_postgres::Client) -> uuid::Uuid {
        let req = db.act_as(conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let notice = access_tests::inbox::publish(&req, Selection::AllGuardians, Flags::default()).await;
        let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence).await.unwrap().unwrap();
        req.commit().await.unwrap();
        intent
    }

    /// 050 FR-015: one email per event and recipient; a provider outage is retried six times in all.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn one_email_per_event_and_recipient_with_limited_retries() {
        let Some(db) = TestDb::start().await else { return };
        let db = Arc::new(db);
        access_tests::inbox::verify_sidr_guardians(&db).await;
        let mut conn = db.app().await;
        for guardian in [family::MEMBERSHIP_SIDR_FATIMA, family::MEMBERSHIP_SIDR_KARIM] {
            email_on(&db, &mut conn, guardian, Category::SchoolNotices).await;
        }
        let ok = Delivery::new(&db, false);
        let intent = notice(&db, &mut conn).await;
        ok.drain(intent).await;
        ok.drain(intent).await;
        let sent = ok.sent();
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert!(sent[0].0 != sent[1].0 && sent[0].1 != sent[1].1);

        let down = Delivery::new(&db, true);
        let intent = notice(&db, &mut conn).await;
        let work = down.process(Work::InboxFanout { school_id: ids::SIDR, intent_id: intent }).await;
        for _ in 0..8 {
            db.owner.execute("UPDATE inbox_dispatches SET due_at = now() WHERE state = 'pending'", &[]).await.unwrap();
            for batch in &work {
                down.process(batch.clone()).await;
            }
        }
        assert_eq!(down.sent().len(), 2 * 6);
        let failed: i64 = db.owner.query_one(
            "SELECT count(*) FROM inbox_dispatches WHERE intent_id = $1 AND state = 'failed' AND attempts = 6", &[&intent],
        ).await.unwrap().get(0);
        assert_eq!(failed, 2);
    }

    /// 050 FR-015: what push groups in 15 minutes is one email too.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn suggestions_of_one_window_make_one_email() {
        let Some(db) = TestDb::start().await else { return };
        let db = Arc::new(db);
        let mut conn = db.app().await;
        email_on(&db, &mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR, Category::Suggestions).await;
        let mail = Delivery::new(&db, false);
        // Two in the first window, then one after it closed.
        for (sent, emails) in [(2, 1), (1, 2)] {
            let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
            for _ in 0..sent {
                db::suggestions::send(&req, new_id(), "اقتراح خيالي", None).await.unwrap();
            }
            req.commit().await.unwrap();
            let intent: uuid::Uuid = db.owner.query_one(
                "UPDATE inbox_alert_intents SET feature_ready_at = now() - interval '1 second'
                 WHERE feature_kind = 'suggestion_submission' AND NOT complete RETURNING id", &[],
            ).await.unwrap().get(0);
            mail.drain(intent).await;
            assert_eq!(mail.sent().len(), emails);
        }
    }

    /// 050 FR-015: an email still waiting 23 hours after its event is dropped, notices and staff alerts alike.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn nothing_is_emailed_after_23_hours() {
        use db::staff_alerts::{StaffAlertTarget, enqueue_staff_alert};
        let Some(db) = TestDb::start().await else { return };
        let db = Arc::new(db);
        access_tests::inbox::verify_sidr_guardians(&db).await;
        let mut conn = db.app().await;
        let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
        email_on(&db, &mut conn, family::MEMBERSHIP_SIDR_FATIMA, Category::SchoolNotices).await;
        email_on(&db, &mut conn, teacher, Category::TeacherNotes).await;
        let mail = Delivery::new(&db, false);

        let intent = notice(&db, &mut conn).await;
        let work = mail.process(Work::InboxFanout { school_id: ids::SIDR, intent_id: intent }).await;
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let alerts = enqueue_staff_alert(
            &req, &[teacher], domain::notifications::Event::NoteToDirection,
            StaffAlertTarget { route: "behaviour_note", id: new_id() },
        ).await.unwrap();
        req.commit().await.unwrap();
        let staff = mail.process(Work::StaffAlerts { school_id: ids::SIDR, alert_ids: alerts }).await;
        assert_eq!((work.len(), staff.len()), (1, 1));
        for table in ["inbox_alert_intents", "staff_alerts"] {
            db.owner.execute(&format!("UPDATE {table} SET created_at = now() - interval '23 hours 1 minute'"), &[]).await.unwrap();
        }
        for batch in work.into_iter().chain(staff) {
            mail.process(batch).await;
        }
        assert!(mail.sent().is_empty());
        for table in ["inbox_dispatches", "staff_alert_dispatches"] {
            let skipped: i64 = db.owner.query_one(
                &format!("SELECT count(*) FROM {table} WHERE channel = 'email' AND state = 'skipped'"), &[],
            ).await.unwrap().get(0);
            assert_eq!(skipped, 1, "{table}");
        }
    }
}

/// The value of the first `name="…"` field of a page.
fn field(html: &str, name: &str) -> String {
    html.split_once(&format!("name=\"{name}\" value=\"")).map(|(_, rest)| rest.split('"').next().unwrap().to_owned()).unwrap_or_default()
}

/// 005 FR-037 to FR-040: the office composer starts with no audience and saves nothing on opening, a review
/// without one keeps the text and says so beside the field, an audience of nobody cannot be confirmed and
/// names the reason with the way out, and a sent notice says how many people it went to.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_web_notice_starts_without_an_audience_and_never_goes_to_nobody() {
    let Some(db) = TestDb::start().await else { return };
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = NULL, verified_by = NULL, verification_document = NULL WHERE school_id = $1",
        &[&ids::SIDR],
    ).await.unwrap();
    let db = Arc::new(db);
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let drafts = async || -> i64 { db.owner.query_one("SELECT count(*) FROM inbox_drafts", &[]).await.unwrap().get(0) };
    let before = drafts().await;

    let compose = "/s/sidr/director/inbox/compose";
    let (status, html) = page(&router, "GET", compose, &director, &NAVIGATION).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("<option value=\"\" selected>اختر المستلمين</option>"), "nothing is chosen");
    assert_eq!(drafts().await, before, "opening saves nothing");

    let command = field(&html, "command");
    let (status, to) = post_form(&router, compose, &director, &format!("command={command}&revision=0&mode=&body=%D8%A7%D8%AC%D8%AA%D9%85%D8%A7%D8%B9&intent=preview")).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let (_, html) = page(&router, "GET", &to.unwrap(), &director, &NAVIGATION).await;
    assert!(html.contains("اختر من يستلم الإعلان.") && html.contains("اجتماع</textarea>"), "the text is kept");
    assert!(!html.contains("inbox-preview\""), "nothing to confirm");

    // Everybody's link is unverified: the review says so, links the way out and has no confirmation.
    let edit = html.split_once("method=\"post\" action=\"").unwrap().1;
    let edit = html.match_indices("/inbox/drafts/").map(|(at, _)| &html[at..at + "/inbox/drafts/".len() + 36]).next().map_or(edit, |v| v);
    let edit = format!("/s/sidr/director{edit}");
    let (_, to) = post_form(&router, &edit, &director, &format!("command={}&revision=1&mode=all_guardians&body=x&intent=preview", new_id())).await;
    let (_, html) = page(&router, "GET", &to.clone().unwrap(), &director, &NAVIGATION).await;
    assert!(html.contains("لا يوجد من يستلم هذا الإعلان.") && html.contains("inbox-preview-excluded"));
    assert!(html.contains("/s/sidr/director/students?attention=unverified_link"));
    assert!(!html.contains(">تأكيد الإرسال<") && !html.contains("id=\"inbox-body\""), "the review replaces the form");
    let digest = field(&html, "digest");
    let (status, _) = post_form(&router, &format!("{edit}/publish"), &director, &format!("command={}&revision=2&digest={digest}", new_id())).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    access_tests::inbox::verify_sidr_guardians(&db).await;
    let (_, html) = page(&router, "GET", &to.unwrap(), &director, &NAVIGATION).await;
    assert!(html.contains(">تأكيد الإرسال<") && html.contains("كل الأولياء"));
    let body = format!("command={}&revision=2&digest={}&recipients={}", field(&html[html.find("data-inbox-publish").unwrap()..], "command"), field(&html, "digest"), field(&html, "recipients"));
    let (status, to) = post_form(&router, &format!("{edit}/publish"), &director, &body).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let (_, html) = page(&router, "GET", &to.unwrap(), &director, &NAVIGATION).await;
    assert!(html.contains("أُرسل الإعلان إلى"), "the sender is told it went out");
}

/// 005 FR-015: the assignment control shows who is in charge, assigning them again records nothing, and a
/// reassignment is confirmed by name on the list it returns to.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reassigning_a_thread_starts_from_the_current_assignee_and_is_confirmed() {
    let Some(db) = TestDb::start().await else { return };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let db = Arc::new(db);
    let guardian = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let guardian_threads = "/s/sidr/guardian/inbox/threads";
    let (status, to) = post_form(&router, guardian_threads, &guardian, &format!("command={}&child={}&body=x", new_id(), family::STUDENT_AMINE)).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let thread: uuid::Uuid = to.unwrap().rsplit('/').next().unwrap().parse().unwrap();
    let row = db.owner.query_one(
        "SELECT e.assignee_id, m.role::text FROM inbox_thread_events e JOIN memberships m ON m.id = e.assignee_id WHERE e.thread_id = $1 AND e.kind = 'assigned'",
        &[&thread],
    ).await.unwrap();
    let (assignee, role): (uuid::Uuid, String) = (row.get(0), row.get(1));
    let owner = session(&db, assignee).await;
    let uri = format!("/s/sidr/{role}/inbox/threads/{thread}");
    let (_, html) = page(&router, "GET", &uri, &owner, &NAVIGATION).await;
    assert!(html.contains(&format!("<option value=\"{assignee}\" selected>")) && html.contains("data-testid=\"thread-assignee\""));

    let events = async || -> i64 { db.owner.query_one("SELECT count(*) FROM inbox_thread_events WHERE thread_id = $1 AND kind = 'assigned'", &[&thread]).await.unwrap().get(0) };
    let (status, _) = post_form(&router, &format!("{uri}/assignment"), &owner, &format!("command={}&assignee={assignee}", new_id())).await;
    assert_eq!((status, events().await), (StatusCode::SEE_OTHER, 1));
    let (_, to) = post_form(&router, &format!("{uri}/assignment"), &owner, &format!("command={}&assignee={}", new_id(), ids::MEMBERSHIP_SIDR_AMINA_TEACHER)).await;
    let to = to.unwrap();
    assert_eq!(events().await, 2);
    assert!(!to.contains("أمينة") && !to.contains("%D8"), "no name in the address: {to}");
    let (_, html) = page(&router, "GET", &to, &owner, &NAVIGATION).await;
    assert!(html.contains("La conversation est confiée à") && html.contains("أمينة"), "the reassignment is confirmed (this member reads French)");
}

/// 005 FR-042 to FR-044, 054 FR-017, FR-023: a guardian's second reply lands in the same conversation, which the
/// notice then offers instead of the form; the thread reads oldest first without the office's handling, says who
/// it went to, and its row names the other party, the child and the last message. Correcting and archiving are on
/// the notice, not in its history.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_private_reply_reads_as_one_conversation_from_the_notice_to_the_list() {
    let Some(db) = TestDb::start().await else { return };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let db = Arc::new(db);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let selection = domain::inbox::Selection::Pupils { ids: vec![family::STUDENT_AMINE], item: None };
    let notice = access_tests::inbox::publish(&req, selection, Default::default()).await.id;
    req.commit().await.unwrap();
    let guardian = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let notice_uri = format!("/s/sidr/guardian/inbox/notices/{notice}");

    let (_, html) = page(&router, "GET", &notice_uri, &guardian, &NAVIGATION).await;
    assert!(html.contains("id=\"notice-reply-sheet\"") && !html.contains("data-testid=\"notice-thread\""));
    assert!(!html.contains("/corrections") && !html.contains("/archive\""), "a recipient corrects nothing");
    let mut threads = Vec::new();
    for body in ["first-question", "second-question"] {
        let (status, to) = post_form(&router, "/s/sidr/guardian/inbox/threads", &guardian, &format!("command={}&notice={notice}&child={}&body={body}", new_id(), family::STUDENT_AMINE)).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        threads.push(to.unwrap());
    }
    assert_eq!(threads[0], threads[1], "one thread");
    let (_, html) = page(&router, "GET", &notice_uri, &guardian, &NAVIGATION).await;
    assert!(html.contains(&format!("href=\"{}\"", threads[0])) && !html.contains("id=\"notice-reply-sheet\""), "the notice opens the conversation");

    let uri = &threads[0];
    let (status, _) = page(&router, "GET", uri, &guardian, &[("sec-purpose", "prefetch")]).await;
    assert_eq!(status, StatusCode::TOO_EARLY, "a page fetched ahead of a tap reads nothing");
    let (_, html) = page(&router, "GET", uri, &guardian, &NAVIGATION).await;
    assert!(html.find("first-question").unwrap() < html.find("second-question").unwrap(), "oldest first");
    assert!(html.contains("إدارة المدرسة") && html.contains("أُرسلت إلى الإدارة") && html.contains("بخصوص"));
    assert!(html.contains(&format!("href=\"{notice_uri}\"")), "back to the notice");
    assert!(!html.contains("أُسندت المحادثة") && !html.contains("فُتحت المحادثة"));

    let (_, list) = page(&router, "GET", "/s/sidr/guardian/conversations", &guardian, &NAVIGATION).await;
    assert!(list.contains("إدارة المدرسة") && list.contains("second-question") && list.contains("ردّ خاص"));
    assert!(!list.contains("محادثة سابقة"));
    assert!(list.contains("data-testid=\"conv-office-enquiry\""), "a guardian's button is the enquiry");
    let own = family::MEMBERSHIP_SIDR_FATIMA;
    let (_, messages) = api(&router, "GET", &format!("/api/v1/m/{own}/messages"), &guardian, json!({})).await;
    let row = &messages["items"][0]["thread"];
    assert_eq!((row["label"].as_str(), row["kind"].as_str(), row["unreadCount"].as_i64(), row["sentByViewer"].as_bool()), (Some("إدارة المدرسة"), Some("reply"), Some(0), Some(true)), "{row}");
    assert!(row.get("assignee").is_none() && row["childName"].is_string() && row["lastMessage"] == "second-question");
    let (_, detail) = api(&router, "GET", &format!("/api/v1/m/{own}/inbox/notices/{notice}"), &guardian, json!({})).await;
    assert_eq!(detail["replyThreads"][0]["childId"], json!(family::STUDENT_AMINE));

    // The office corrects and archives from the notice; its history only shows versions.
    let office = format!("/s/sidr/director/inbox/notices/{notice}");
    let (_, html) = page(&router, "GET", &office, &director, &NAVIGATION).await;
    assert!(html.contains(&format!("action=\"{office}/corrections\"")) && html.contains(&format!("action=\"{office}/archive\"")));
    let (_, html) = page(&router, "GET", &format!("{office}/history"), &director, &NAVIGATION).await;
    assert!(!html.contains("/corrections") && !html.contains("/archive\"") && !html.contains("<textarea"));
    let (status, to) = post_form(&router, &format!("{office}/archive"), &director, &format!("command={}&revision=1&reason=done", new_id())).await;
    assert_eq!((status, to), (StatusCode::SEE_OTHER, Some(office)), "back to the notice");
}

/// 005 FR-017, FR-019, FR-041, 054 FR-014, 012 FR-019: small promises of the messages pages. Unreadable ages come
/// back as typed with how to write them, a save is confirmed; the office's announcements open on «المرسل» when it
/// received nothing; the status names pupils and reminds the unopened; the class page writes to the class; role
/// titles follow the person, also in the role picker; the enquiry flag of the family home follows the rule.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_pages_explain_themselves() {
    let Some(db) = TestDb::start().await else { return };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    db.owner.execute("UPDATE persons SET form_of_address = 'f' WHERE id = (SELECT person_id FROM memberships WHERE id = $1)", &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER]).await.unwrap();
    let db = Arc::new(db);
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let guardian = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let root = "/s/sidr/director";

    let settings = format!("{root}/inbox/settings");
    let (_, html) = page(&router, "GET", &settings, &director, &NAVIGATION).await;
    assert!(!html.contains("تم حفظ الإعدادات."));
    for typed in ["abc", "18-12", "6-12,10-14"] {
        let request = Request::builder().method("POST").uri(&settings)
            .header("cookie", format!("{SESSION_COOKIE}={}", director.encode()))
            .header("content-type", "application/x-www-form-urlencoded").header("sec-fetch-site", "same-origin")
            .body(Body::from(format!("command={}&student_ages={typed}&sender_corrections=on", new_id()))).unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY, "{typed}");
        let html = String::from_utf8_lossy(&response.into_body().collect().await.unwrap().to_bytes()).into_owned();
        assert!(html.contains("id=\"student-ages-error\"") && html.contains(&format!("value=\"{typed}\"")), "{typed}: the form keeps what was typed");
    }
    let (status, to) = post_form(&router, &settings, &director, &format!("command={}&student_ages=12-14&sender_corrections=on", new_id())).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let (_, html) = page(&router, "GET", &to.unwrap(), &director, &NAVIGATION).await;
    assert!(html.contains("تم حفظ الإعدادات."));

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = access_tests::inbox::publish(&req, domain::inbox::Selection::AllGuardians, Default::default()).await.id;
    req.commit().await.unwrap();
    let (_, html) = page(&router, "GET", &format!("{root}/inbox"), &director, &NAVIGATION).await;
    assert!(html.contains(&format!("/inbox/notices/{notice}")) && html.contains("aria-current=\"page\">المرسل"), "nothing received: what was sent");
    let (status, html) = page(&router, "GET", &format!("{root}/inbox?view=received"), &director, &NAVIGATION).await;
    assert!(status == StatusCode::OK && html.contains("class=\"folder-menu\""), "the received folder stays reachable, by a menu");
    assert!(!html.contains("المحادثات الخاصة"), "private threads are in the conversation list");

    let recipients = format!("{root}/inbox/notices/{notice}/recipients");
    let (_, html) = page(&router, "GET", &format!("{recipients}?view=all&q=%D8%A3%D9%85%D9%8A%D9%86"), &director, &NAVIGATION).await;
    assert!(html.contains("أمين") && html.contains("فاطمة") && html.contains("تذكير من لم يطّلع بعد"), "found by the pupil");
    let (_, to) = post_form(&router, &format!("{root}/inbox/notices/{notice}/reminders"), &director, &format!("command={}&revision=1", new_id())).await;
    let (_, html) = page(&router, "GET", &to.unwrap(), &director, &NAVIGATION).await;
    assert!(html.contains("أُرسل التذكير إلى شخصين."), "two guardians had not opened it");
    let (_, json) = api(&router, "GET", &format!("/api/v1/m/{}/inbox/notices/{notice}/recipients?view=all", ids::MEMBERSHIP_SIDR_DIRECTOR), &director, Value::Null).await;
    assert!(json["items"].as_array().unwrap().iter().all(|r| !r["pupils"].as_array().unwrap().is_empty()), "{json}");

    for (role, token, uri) in [("director", &director, format!("{root}/office/groups/{}", group::SIDR_FIRST_A)), ("teacher", &teacher, format!("/s/sidr/teacher/groups/{}", group::SIDR_FIRST_A))] {
        let (status, html) = page(&router, "GET", &uri, token, &NAVIGATION).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert!(html.contains(&format!("/s/sidr/{role}/inbox/compose?groups={}&amp;recipients=guardians", group::SIDR_FIRST_A)) || html.contains(&format!("/s/sidr/{role}/inbox/compose?groups={}&#38;recipients=guardians", group::SIDR_FIRST_A)), "{role} writes to the class");
    }

    let (_, html) = page(&router, "GET", &format!("{root}/conversations?new=1&rq=%D8%A3%D9%85%D9%8A%D9%86%D8%A9"), &director, &NAVIGATION).await;
    assert!(html.contains("المعلّمة") && !html.contains("partner-concept"));
    let (_, me) = api(&router, "GET", "/api/v1/me", &teacher, Value::Null).await;
    assert!(me["memberships"].as_array().unwrap().iter().all(|m| m["form_of_address"] == "f"), "{me}");
    let (_, home) = api(&router, "GET", &format!("/api/v1/m/{}/home", family::MEMBERSHIP_SIDR_FATIMA), &guardian, Value::Null).await;
    assert_eq!(home["can_message_school"], true);
    let (_, home) = api(&router, "GET", &format!("/api/v1/m/{}/home", ids::MEMBERSHIP_SIDR_DIRECTOR), &director, Value::Null).await;
    assert!(home.get("can_message_school").is_none());
}
