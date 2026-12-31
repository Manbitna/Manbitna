//! JSON API of feature 066, the office operations (specs/066-easy-timetable-changes/contracts/openapi.yaml):
//! shapes, problem codes, who may call, and another school's ids (FR-048, FR-049, SC-009).
//!
//! Skips cleanly without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`. Every name is invented.

use std::sync::Arc;

use access_tests::seed::ids;
use access_tests::seed::scheduling::calendar::ids as cal;
use access_tests::seed::scheduling::staff::ids as staff;
use access_tests::timetable::published_sidr_week;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{MemoryTimetableQueue, TimetableQueue};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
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

struct NoMail;

impl EmailQueue for NoMail {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(DevMailer::new(|_| {})),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(NoMail), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let queue: TimetableQueue = Arc::new(MemoryTimetableQueue::default());
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services)).layer(axum::Extension(queue));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    content_type: String,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON ({}): {}", self.status, self.body))
    }
}

impl Site {
    async fn api(&self, method: Method, membership: Uuid, path: &str, token: &str, body: Option<Value>) -> Reply {
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        let req = Request::builder()
            .method(method)
            .uri(format!("/api/v1/m/{membership}{path}"))
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"))
            .body(body)
            .unwrap();
        let (parts, body) = self.app.clone().oneshot(req).await.unwrap().into_parts();
        Reply {
            status: parts.status,
            content_type: parts.headers.get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string(),
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    async fn token_for(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'android', now() + interval '30 days' FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        token.encode()
    }
}

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_reads_the_week_previews_confirms_and_undoes() {
    let Some(site) = site().await else { return };
    let (_, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let token = site.token_for(DIRECTOR).await;
    let get = async |path: &str| site.api(Method::GET, DIRECTOR, path, &token, None).await;
    let post = async |path: &str, body: Value| site.api(Method::POST, DIRECTOR, path, &token, Some(body)).await;

    // The week.
    let week = get(&format!("/timetable/week?week={sunday}")).await;
    assert_eq!(week.status, StatusCode::OK, "{}", week.body);
    let week = week.json();
    for key in ["from", "openDay", "timetable", "days", "hours", "lessons", "movedAway", "preparing"] {
        assert!(week.get(key).is_some(), "Week.{key}: {week}");
    }
    assert_eq!(week["days"].as_array().unwrap().len(), 7);
    let lesson: Uuid = site
        .db
        .owner
        .query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday])
        .await
        .unwrap()
        .get(0);
    let shown = week["lessons"].as_array().unwrap().iter().find(|l| l["sessionId"] == lesson.to_string()).expect("the lesson is in its week").clone();
    for key in ["sessionId", "date", "start", "end", "group", "status", "fingerprint", "canChange", "weekly", "teacher", "room"] {
        assert!(shown.get(key).is_some(), "Lesson.{key}: {shown}");
    }
    let by_room = get(&format!("/timetable/week?week={sunday}&subject=room&subjectId={}", cal::SIDR_ROOM_1)).await.json();
    assert!(by_room["lessons"].as_array().unwrap().iter().all(|l| l["room"]["id"] == cal::SIDR_ROOM_1.to_string()), "{by_room}");
    assert_eq!(get(&format!("/timetable/week?subject=room&subjectId={}", cal::NOUR_ROOM)).await.status, StatusCode::NOT_FOUND);
    assert_eq!(get("/timetable/week?subject=group").await.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Where it fits, and who is free.
    let options = get(&format!("/timetable/lessons/{lesson}/options?week={sunday}")).await;
    assert_eq!(options.status, StatusCode::OK, "{}", options.body);
    let options = options.json();
    assert!(!options["times"].as_array().unwrap().is_empty() && !options["blocks"].as_array().unwrap().is_empty(), "{options}");
    let second = options["rooms"].as_array().unwrap().iter().find(|r| r["id"] == cal::SIDR_ROOM_2.to_string()).unwrap();
    assert_eq!((&second["section"], second["busyUntil"].is_string()), (&json!("busy"), true), "{second}");
    assert!(options["teachers"].as_array().unwrap().iter().any(|t| t["id"] == staff::STAFF_SIDR_SAID.to_string()), "{options}");

    // Preview, then confirm with its fingerprints.
    let change = json!({ "action": "move", "sessionId": lesson, "date": sunday.to_string(), "start": "12:00", "end": "13:00" });
    let preview = post("/timetable/changes/preview", change.clone()).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    let preview = preview.json();
    for key in ["before", "after", "once", "weekly", "audience", "fingerprints"] {
        assert!(preview.get(key).is_some(), "Preview.{key}: {preview}");
    }
    assert_eq!((&preview["once"]["allowed"], &preview["weekly"]["allowed"]), (&json!(true), &json!(true)), "{preview}");
    let mut confirm = change.clone();
    confirm["clientId"] = json!(new_id());
    confirm["scope"] = json!("once");
    confirm["fingerprints"] = preview["fingerprints"].clone();
    let applied = post("/timetable/changes", confirm.clone()).await;
    assert_eq!(applied.status, StatusCode::CREATED, "{}", applied.body);
    let applied = applied.json();
    assert_eq!((&applied["action"], &applied["scope"], &applied["canUndo"]), (&json!("move"), &json!("once"), &json!(true)), "{applied}");
    assert!(applied["sentence"].as_str().unwrap().contains("الأولى أ") && applied["byName"].is_string(), "{applied}");
    let again = post("/timetable/changes", confirm.clone()).await;
    assert_eq!((again.status, &again.json()["id"]), (StatusCode::OK, &applied["id"]), "{}", again.body);

    // The same window, confirmed again after the lesson changed.
    confirm["clientId"] = json!(new_id());
    let stale = post("/timetable/changes", confirm).await;
    assert_eq!((stale.status, stale.json()["code"].clone()), (StatusCode::CONFLICT, json!("lesson_changed")), "{}", stale.body);
    assert_eq!(stale.json()["lesson"]["start"], "12:00", "{}", stale.body);

    let listed = get("/timetable/changes").await.json();
    assert_eq!(listed["items"][0]["id"], applied["id"], "{listed}");

    let undo = format!("/timetable/changes/{}/undo", applied["id"].as_str().unwrap());
    let undone = post(&undo, json!({ "clientId": new_id() })).await;
    assert_eq!(undone.status, StatusCode::CREATED, "{}", undone.body);
    assert_eq!(undone.json()["undone"], true);
    let twice = post(&undo, json!({ "clientId": new_id() })).await;
    assert_eq!((twice.status, twice.json()["code"].clone()), (StatusCode::CONFLICT, json!("already_undone")), "{}", twice.body);
    assert_eq!(post(&undo, json!({})).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    // A weekly change that cannot run says so.
    let taken = post("/timetable/changes/preview", json!({ "action": "room", "sessionId": lesson, "roomId": cal::SIDR_ROOM_2 })).await.json();
    let refused = post(
        "/timetable/changes",
        json!({ "action": "room", "sessionId": lesson, "roomId": cal::SIDR_ROOM_2, "clientId": new_id(), "scope": "weekly", "fingerprints": taken["fingerprints"] }),
    )
    .await;
    assert_eq!((refused.status, refused.json()["code"].clone()), (StatusCode::CONFLICT, json!("place_taken")), "{}", refused.body);
    assert_eq!(refused.json()["week"], sunday.to_string(), "{}", refused.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nobody_else_may_call_and_another_schools_ids_are_not_found() {
    let Some(site) = site().await else { return };
    let (_, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let lesson: Uuid = site
        .db
        .owner
        .query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday])
        .await
        .unwrap()
        .get(0);
    let calls: [(Method, String, Option<Value>); 6] = [
        (Method::GET, "/timetable/week".into(), None),
        (Method::GET, format!("/timetable/lessons/{lesson}/options"), None),
        (Method::POST, "/timetable/changes/preview".into(), Some(json!({ "action": "cancel", "sessionId": lesson }))),
        (Method::GET, "/timetable/changes".into(), None),
        (Method::POST, "/timetable/changes".into(), Some(json!({ "action": "cancel", "sessionId": lesson, "clientId": new_id(), "scope": "weekly", "fingerprints": {} }))),
        (Method::POST, format!("/timetable/changes/{}/undo", new_id()), Some(json!({ "clientId": new_id() }))),
    ];
    for membership in [ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN] {
        let token = site.token_for(membership).await;
        for (method, path, body) in &calls {
            let reply = site.api(method.clone(), membership, path, &token, body.clone()).await;
            assert_eq!(reply.status, StatusCode::FORBIDDEN, "{method} {path}: {}", reply.body);
        }
    }
    let nour = ids::MEMBERSHIP_NOUR_DIRECTOR;
    let token = site.token_for(nour).await;
    for (method, path, body) in calls.iter().skip(1).filter(|c| c.1 != "/timetable/changes") {
        let reply = site.api(method.clone(), nour, path, &token, body.clone()).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{method} {path}: {}", reply.body);
    }
}
