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

async fn call(router: &axum::Router, request: axum::http::request::Builder, body: String) -> (StatusCode, String, Option<String>) {
    let res = router.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap();
    let status = res.status();
    let location = res.headers().get("location").map(|v| v.to_str().unwrap().to_string());
    (status, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap(), location)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn direct_messages_on_the_web_and_the_api() {
    let Some(db) = TestDb::start().await else { return };
    let db = Arc::new(db);
    let router = app::router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone()))));
    let director = bearer_for(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = bearer_for(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let third = bearer_for(&db, ids::MEMBERSHIP_SIDR_YUSUF).await;
    let api = |method: &str, membership: Uuid, path: &str, token: &str| {
        Request::builder()
            .method(method)
            .uri(format!("/api/v1/m/{membership}/{path}"))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
    };
    let (d, t) = (ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER);

    // The picker, then open: chat is off in this school and it does not matter.
    let (status, body, _) = call(&router, api("GET", d, "messages/recipients?q=%D8%A3%D9%85%D9%8A%D9%86%D8%A9", &director), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let found: Value = serde_json::from_str(&body).unwrap();
    let amina = found["items"].as_array().unwrap().iter().find(|i| i["as"] == "staff").unwrap()["personId"].clone();
    let open = json!({"personId": amina, "as": "staff"}).to_string();
    let (status, body, _) = call(&router, api("POST", d, "conversations/direct", &director), open).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let id = serde_json::from_str::<Value>(&body).unwrap()["conversationId"].as_str().unwrap().to_string();

    // A retried send appears once.
    let send = json!({"clientId": new_id(), "text": "هل أنتِ متاحة غدًا؟"}).to_string();
    for _ in 0..2 {
        let (status, body, _) = call(&router, api("POST", d, &format!("conversations/{id}/posts"), &director), send.clone()).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let (_, body, _) = call(&router, api("GET", t, &format!("conversations/{id}/changes"), &teacher), String::new()).await;
    let changes: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(changes["posts"].as_array().unwrap().len(), 1);
    assert_eq!(changes["conversation"]["kind"], "direct");

    // Installed apps never meet the new kind unless they ask.
    let (_, body, _) = call(&router, api("GET", t, "conversations", &teacher), String::new()).await;
    assert!(!body.contains("\"direct\""), "{body}");
    let (_, body, _) = call(&router, api("GET", t, "conversations?includeDirect=true", &teacher), String::new()).await;
    assert!(body.contains("\"direct\""), "{body}");

    // 054 US2: one list, its filters, and a search that also finds people.
    let (status, body, _) = call(&router, api("GET", t, "messages", &teacher), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let list: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(list["items"][0]["type"], "conversation", "{body}");
    assert_eq!(list["items"][0]["conversation"]["id"], id.as_str(), "{body}");
    let (_, body, _) = call(&router, api("GET", t, "messages?kind=groups", &teacher), String::new()).await;
    assert!(!body.contains(&id), "{body}");
    let (status, _, _) = call(&router, api("GET", t, "messages?before=yesterday", &teacher), String::new()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body, _) = call(&router, api("GET", d, "messages/search?q=%D8%A3%D9%85%D9%8A%D9%86%D8%A9", &director), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let found: Value = serde_json::from_str(&body).unwrap();
    assert!(found["conversations"].to_string().contains(&id), "{body}");

    // Someone else's conversation does not exist.
    let y = ids::MEMBERSHIP_SIDR_YUSUF;
    let (status, _, _) = call(&router, api("GET", y, &format!("conversations/{id}/changes"), &third), String::new()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The web: picker, private banner, send.
    let token = Token::generate();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' FROM memberships m WHERE m.id = $1",
            &[&d, &token.hash().to_vec()],
        )
        .await
        .unwrap();
    let web = |method: &str, path: &str| {
        Request::builder()
            .method(method)
            .uri(format!("/s/sidr/director/conversations{path}"))
            .header("cookie", format!("__Host-mb_session={}", token.encode()))
            .header("sec-fetch-site", "same-origin")
            .header("content-type", "application/x-www-form-urlencoded")
    };
    let (status, page, _) = call(&router, web("GET", "?new=1"), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(page.contains("new-message-dialog") && page.contains("conv-recipient"), "{page}");
    let (status, page, _) = call(&router, web("GET", &format!("/{id}")), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(page.contains("conv-private-banner") && !page.contains("new-poll-dialog"), "{page}");
    let (_, page, _) = call(&router, web("GET", "?kind=private"), String::new()).await;
    assert!(page.contains(&id) && page.contains("conv-filter"), "{page}");
    let (_, page, _) = call(&router, web("GET", "?kind=groups"), String::new()).await;
    assert!(!page.contains(&id), "{page}");
    let (_, page, _) = call(&router, web("GET", "?q=%D8%A3%D9%85%D9%8A%D9%86%D8%A9"), String::new()).await;
    assert!(page.contains("conv-section") && page.contains(&id), "{page}");

    // 054 US4: one list to start anything; typing leaves only people; the composer says which kind.
    db.owner.execute("INSERT INTO conversation_settings (school_id, group_chat_enabled, notice_discussions_enabled) SELECT school_id, true, true FROM memberships WHERE id = $1 ON CONFLICT (school_id) DO UPDATE SET group_chat_enabled = true, notice_discussions_enabled = true", &[&d]).await.unwrap();
    let (_, page, _) = call(&router, web("GET", "?new=1"), String::new()).await;
    for row in ["conv-create-group", "conv-create-notice", "conv-create-discussion"] {
        assert!(page.contains(row), "{row}: {page}");
    }
    let (_, page, _) = call(&router, web("GET", "?new=1&rq=%D8%A3%D9%85"), String::new()).await;
    assert!(!page.contains("data-testid=\"conv-create-"), "{page}");
    let compose = |query: &str| Request::builder().uri(format!("/s/sidr/director/inbox/compose{query}")).header("cookie", format!("__Host-mb_session={}", token.encode())).header("sec-fetch-site", "same-origin");
    let on = "name=\"discussion_enabled\" value=\"on\"";
    let (status, page, _) = call(&router, compose("?discussion=1"), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(page.contains(&format!("{on} checked")), "{page}");
    let (_, page, _) = call(&router, compose(""), String::new()).await;
    assert!(page.contains(on) && !page.contains(&format!("{on} checked")), "{page}");

    // 054 US3: «مراسلة» where a person appears, never for oneself, and «الملف» back.
    let amina_id = amina.as_str().unwrap().to_string();
    let link = format!("conversations/write?person={amina_id}&#38;as=staff");
    let person_of = |m: Uuid| {
        let db = db.clone();
        async move {
            let row = db.owner.query_one("SELECT st.id, st.person_id FROM memberships m JOIN staff st ON st.school_id = m.school_id AND st.person_id = m.person_id WHERE m.id = $1", &[&m]).await.unwrap();
            (row.get::<_, Uuid>(0), row.get::<_, Uuid>(1))
        }
    };
    let at = |path: String| {
        Request::builder().uri(format!("/s/sidr/director/{path}")).header("cookie", format!("__Host-mb_session={}", token.encode())).header("sec-fetch-site", "same-origin")
    };
    let (amina_staff, _) = person_of(t).await;
    let (status, page, _) = call(&router, at("office/staff".into()), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(page.contains(&link), "{page}");
    let (_, page, _) = call(&router, at(format!("office/staff/{amina_staff}")), String::new()).await;
    assert!(page.contains(&link), "{page}");
    let (_, me) = person_of(d).await;
    let (_, page, _) = call(&router, at("office/staff".into()), String::new()).await;
    assert!(!page.contains(&format!("write?person={me}")), "no one writes to themselves");
    for who in [amina_id.clone(), amina_staff.to_string()] {
        let (status, body, location) = call(&router, at(format!("conversations/write?person={who}&as=staff")), String::new()).await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{body}");
        assert!(location.unwrap().ends_with(&id));
    }
    // 054 FR-014, 006 FR-014: a draft fills the field and nothing is sent.
    let posts = db.owner.query_one("SELECT count(*) FROM conversation_posts", &[]).await.unwrap().get::<_, i64>(0);
    let (_, _, location) = call(&router, at(format!("conversations/write?person={amina_id}&as=staff&draft=%D9%86%D8%B0%D9%83%D9%91%D8%B1%3Cb%3E")), String::new()).await;
    let location = location.unwrap();
    assert!(location.contains(&format!("{id}?draft=")), "{location}");
    let (_, page, _) = call(&router, at(location.split("/director/").nth(1).unwrap().to_string()), String::new()).await;
    assert!(page.contains("data-conv-draft>نذكّر&#60;b&#62;</textarea>"), "{page}");
    assert_eq!(db.owner.query_one("SELECT count(*) FROM conversation_posts", &[]).await.unwrap().get::<_, i64>(0), posts);
    let foreign = at(format!("conversations/write?person={amina_id}&as=staff")).header("sec-fetch-site", "cross-site");
    let foreign = { let mut r = foreign.body(axum::body::Body::empty()).unwrap(); r.headers_mut().remove("sec-fetch-site"); r.headers_mut().insert("sec-fetch-site", "cross-site".parse().unwrap()); r };
    let answer = tower::ServiceExt::oneshot(router.clone(), foreign).await.unwrap();
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    let (_, page, _) = call(&router, web("GET", &format!("/{id}")), String::new()).await;
    assert!(page.contains("conv-profile") && page.contains(&format!("/office/staff/{amina_staff}")), "{page}");
    let (_, body, _) = call(&router, api("GET", d, &format!("messages/recipients?ids={amina_staff},{me}"), &director), String::new()).await;
    let found: Value = serde_json::from_str(&body).unwrap();
    // Amina is a teacher and a guardian: one item per way to write to her, none for oneself.
    let items = found["items"].as_array().unwrap();
    assert!(!items.is_empty() && items.iter().all(|i| i["requestedId"] == amina_staff.to_string()), "{body}");
    let search = "spotlight?q=%D8%A3%D9%85%D9%8A%D9%86%D8%A9&all=1";
    let (_, body, _) = call(&router, api("GET", d, &format!("{search}&write=1"), &director), String::new()).await;
    assert!(body.contains("write_staff"), "{body}");
    let (_, body, _) = call(&router, api("GET", d, search, &director), String::new()).await;
    assert!(!body.contains("write_staff"), "installed apps never meet the new row: {body}");

    let form = format!("person_id={}&as=staff", amina.as_str().unwrap());
    let (status, body, location) = call(&router, web("POST", "/direct"), form).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "{body}");
    assert!(location.unwrap().ends_with(&id));
}
