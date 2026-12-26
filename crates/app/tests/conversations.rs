//! Feature 031 HTTP API, Web RTL, live notifier, and non-partnership route tests.

use std::sync::{Arc, Mutex};

use access_tests::seed::ids;
use access_tests::{TestDb, new_id};
use app::Config;
use app::auth::Token;
use app::conversations::{LiveHandle, LiveNotifier};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use axum::body::Body;
use axum::http::{Request, StatusCode};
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

async fn bearer_for(db: &TestDb, membership: Uuid) -> String {
    let token = Token::generate();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), m.account_id, $2, 'android', now() + interval '30 days' \
               FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
            &[&membership, &token.hash().to_vec()],
        )
        .await
        .unwrap();
    token.encode()
}

#[derive(Default)]
struct RecordingLive {
    wakes: Mutex<Vec<(Uuid, Vec<String>)>>,
    invalidations: Mutex<Vec<(Uuid, Vec<String>)>>,
}

impl LiveNotifier for RecordingLive {
    fn is_enabled(&self) -> bool {
        true
    }

    fn wake_memberships<'a>(
        &'a self,
        school_id: Uuid,
        membership_tags: &'a [String],
    ) -> BoxFuture<'a, ()> {
        self.wakes
            .lock()
            .unwrap()
            .push((school_id, membership_tags.to_vec()));
        Box::pin(async {})
    }

    fn invalidate_sessions<'a>(
        &'a self,
        school_id: Uuid,
        session_tags: &'a [String],
    ) -> BoxFuture<'a, ()> {
        self.invalidations
            .lock()
            .unwrap()
            .push((school_id, session_tags.to_vec()));
        Box::pin(async {})
    }
}

async fn json_body(res: axum::response::Response) -> Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn conversations_api_live_wakes_and_no_partnership_route() {
    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    let live = Arc::new(RecordingLive::default());
    let router = app::router(Config::default())
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(LiveHandle(live.clone())));

    let dir_token = bearer_for(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let dir_mid = ids::MEMBERSHIP_SIDR_DIRECTOR;

    // 1. Verify NO inter-school partnership route exists (FR-008).
    let partner_res = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/m/{dir_mid}/conversations/partnerships"))
                .header("authorization", format!("Bearer {dir_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(partner_res.status(), StatusCode::NOT_FOUND);

    // 2. Enable group chat & discussions via PUT /conversations/settings.
    let res = router
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/v1/m/{dir_mid}/conversations/settings"))
                .header("authorization", format!("Bearer {dir_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "clientId": new_id(),
                        "groupChatEnabled": true,
                        "noticeDiscussionsEnabled": true,
                        "reason": "تفعيل التواصل"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 3. Preview and create a room.
    let prev_res = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/m/{dir_mid}/conversations/preview"))
                .header("authorization", format!("Bearer {dir_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "segments": [{ "kind": "all_staff" }] }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prev_res.status(), StatusCode::OK);
    let prev = json_body(prev_res).await;
    let token = prev["previewToken"].as_str().unwrap().to_string();

    let create_res = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/m/{dir_mid}/conversations"))
                .header("authorization", format!("Bearer {dir_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "clientId": new_id(),
                        "name": "فريق الرحلة",
                        "purpose": "تنظيم الحافلات",
                        "segments": [{ "kind": "all_staff" }],
                        "previewToken": token
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let room = json_body(create_res).await;
    let room_id = room["id"].as_str().unwrap().to_string();

    // 4. Send a post and verify LiveNotifier received opaque membership tags (no message text!).
    let post_res = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/m/{dir_mid}/conversations/{room_id}/posts"))
                .header("authorization", format!("Bearer {dir_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "clientId": new_id(),
                        "text": "موعد الانطلاق الثامنة صباحًا"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_res.status(), StatusCode::CREATED);
    let wakes = live.wakes.lock().unwrap();
    assert!(!wakes.is_empty(), "posting should trigger a bounded live wake");
    assert!(wakes[0].1.iter().all(|t| t.starts_with("m:")));
    drop(wakes);

    // 033 FR-016: the phone bar's count is the other members' unread posts, never the author's own.
    let badge = |membership: Uuid, role: &'static str| {
        let (db, router) = (db.clone(), router.clone());
        async move {
            let token = Token::generate();
            db.owner
                .execute(
                    "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                     SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' FROM memberships m WHERE m.id = $1",
                    &[&membership, &token.hash().to_vec()],
                )
                .await
                .unwrap();
            let request = Request::builder()
                .uri(format!("/s/sidr/{role}/menu/counts?place=bar:messages"))
                .header("cookie", format!("__Host-mb_session={}", token.encode()))
                .body(Body::empty())
                .unwrap();
            let res = router.oneshot(request).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
            String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
        }
    };
    let teacher = badge(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher").await;
    assert!(teacher.contains(r#"<span class="badge" aria-hidden="true">1</span>"#), "{teacher}");
    assert_eq!(badge(dir_mid, "director").await, "");

    // 5. Fetch changes with cursor and verify incremental sync works.
    let changes_res = router
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/m/{dir_mid}/conversations/{room_id}/changes"))
                .header("authorization", format!("Bearer {dir_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(changes_res.status(), StatusCode::OK);
    let changes = json_body(changes_res).await;
    assert_eq!(changes["posts"].as_array().unwrap().len(), 1);
    assert!(changes["nextCursor"].as_str().is_some());
    assert_eq!(changes["resetRequired"], false);

    // 6. Tampered cursor returns resetRequired: true without erroring.
    let reset_res = router
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/m/{dir_mid}/conversations/{room_id}/changes?cursor=bad.cursor"
                ))
                .header("authorization", format!("Bearer {dir_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset_res.status(), StatusCode::OK);
    assert_eq!(json_body(reset_res).await["resetRequired"], true);
}
