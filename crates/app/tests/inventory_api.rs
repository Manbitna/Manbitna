//! The inventory JSON API over HTTP (021 T011; contracts/openapi.yaml): every operation, its status
//! codes, the refused fields, the roles and the school boundary.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::seed::{self, ids};
use access_tests::{TestDb, new_id};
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
use serde_json::Value;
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
    Some(Site { app, db })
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
        self.send(
            Request::builder()
                .uri(uri)
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    async fn get_fragment(&self, uri: &str, cookie: &str) -> Reply {
        self.send(
            Request::builder()
                .uri(uri)
                .header("cookie", cookie)
                .header("hx-request", "true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    async fn form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields
            .iter()
            .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
            .collect::<Vec<_>>()
            .join("&");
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

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {token}"))
                .body(body)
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
        o.execute(
            "INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)",
            &[&account, &email],
        )
        .await
        .unwrap();
        db::persons::insert_person(
            o,
            ids::SIDR,
            &db::persons::NewPerson {
                id: person,
                name_ar: Some("عضو"),
                name_latin: None,
                email: None,
            },
        )
        .await
        .unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, 'active', DATE '2025-09-01', $6)",
            &[&membership, &ids::SIDR, &person, &account, &role, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }

    async fn count(&self, table: &str) -> i64 {
        self.db
            .owner
            .query_one(&format!("SELECT count(*) FROM {table}"), &[])
            .await
            .unwrap()
            .get(0)
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

impl Site {
    async fn call(&self, method: Method, path: &str, token: &str, body: Option<Value>) -> Reply {
        self.api(method, &format!("/api/v1/m/{path}"), token, body)
            .await
    }
}

// ---------------------------------------------------------------------------------------------
// Inventory API

impl Site {
    /// The item holding `number` in Sidr.
    async fn item(&self, number: i32) -> Uuid {
        self.db
            .owner
            .query_one(
                "SELECT id FROM inventory_items WHERE school_id = $1 AND number = $2",
                &[&ids::SIDR, &number],
            )
            .await
            .unwrap()
            .get(0)
    }
}

use axum::http::Method as M;
use serde_json::json;

async fn director(site: &Site) -> (String, String) {
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    (m.to_string(), site.token_for(m).await)
}

#[tokio::test]
async fn every_inventory_operation_answers_as_the_contract_says() {
    let Some(site) = site().await else { return };
    let (m, t) = director(&site).await;
    let at = |p: &str| format!("{m}/inventory{p}");

    // Options: the number proposed, the school's words and its open rooms.
    let o = site.call(M::GET, &at("/options"), &t, None).await;
    assert_eq!(o.status, StatusCode::OK, "{}", o.body);
    let o = o.json();
    assert_eq!(o["nextNumber"], 3);
    assert!(
        o["types"].is_array()
            && o["rooms"].as_array().is_some_and(|r| r
                .iter()
                .all(|r| r["id"].is_string() && r["name"].is_string())),
        "{o}"
    );
    let room = o["rooms"][0]["id"].clone();

    // A batch of three is numbered from the proposed number and answers 201 with its items.
    let added = site.call(M::POST, &at(""), &t, Some(json!({"type": "طاولة", "quantity": 3, "condition": "good", "roomId": room, "note": "جديدة"}))).await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    let added = added.json();
    assert_eq!(
        (added["firstNumber"].as_i64(), added["quantity"].as_i64()),
        (Some(3), Some(3))
    );
    let numbers: Vec<i64> = added["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["number"].as_i64().unwrap())
        .collect();
    assert_eq!(numbers, [3, 4, 5]);
    let first = &added["items"][0];
    for key in [
        "id",
        "number",
        "type",
        "roomId",
        "roomName",
        "condition",
        "note",
        "retired",
    ] {
        assert!(first.get(key).is_some(), "{key} in {first}");
    }
    let id = first["id"].as_str().unwrap().to_string();

    // A taken number refuses the whole batch (all or none) with a message on the field.
    let taken = site
        .call(
            M::POST,
            &at(""),
            &t,
            Some(json!({"type": "حاسوب", "quantity": 2, "number": 5, "condition": "good"})),
        )
        .await;
    assert_eq!(
        taken.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        taken.body
    );
    assert!(
        taken.json()["errors"]["number"].is_string(),
        "{}",
        taken.body
    );
    assert_eq!(
        site.count("inventory_items WHERE number IN (3, 4, 5)")
            .await,
        3,
        "the refused batch added nothing"
    );
    let bad = site
        .call(
            M::POST,
            &at(""),
            &t,
            Some(json!({"type": "", "quantity": 51, "condition": "broken", "note": "a@b.c"})),
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let errors = bad.json()["errors"].clone();
    for field in ["type", "quantity", "condition", "note"] {
        assert!(errors[field].is_string(), "{field} in {errors}");
    }

    // The list: filters, count and the default of items in service.
    let list = site
        .call(
            M::GET,
            &at("?type=%D8%B7%D8%A7%D9%88%D9%84%D8%A9"),
            &t,
            None,
        )
        .await
        .json();
    assert_eq!(list["total"], 4, "{list}");
    assert_eq!(list["nextCursor"], Value::Null);
    let one = site.call(M::GET, &at("?number=4"), &t, None).await.json();
    assert_eq!(one["items"].as_array().unwrap().len(), 1);
    let repair = site
        .call(M::GET, &at("?condition=repair"), &t, None)
        .await
        .json();
    assert_eq!(
        repair["total"],
        site.count(&format!(
            "inventory_items WHERE needs_repair AND retired_at IS NULL AND school_id = '{}'",
            ids::SIDR
        ))
        .await
    );
    assert_eq!(
        site.call(M::GET, &at("?condition=oops"), &t, None)
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // Move to no room and mark for repair: one history entry with each change.
    let moved = site.call(M::PUT, &at(&format!("/{id}")), &t, Some(json!({"number": 3, "type": "طاولة", "roomId": null, "condition": "repair", "note": null}))).await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
    assert_eq!(moved.json()["condition"], "repair");
    assert_eq!(moved.json()["roomId"], Value::Null);
    let page = site
        .call(M::GET, &at(&format!("/{id}")), &t, None)
        .await
        .json();
    assert_eq!(page["item"]["id"], id.as_str());
    let history = page["history"].as_array().unwrap();
    assert_eq!(history[0]["action"], "updated");
    let fields: Vec<&str> = history[0]["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["field"].as_str().unwrap())
        .collect();
    assert!(
        fields.contains(&"room") && fields.contains(&"condition") && fields.contains(&"note"),
        "{fields:?}"
    );
    assert_eq!(history.last().unwrap()["action"], "created");
    // A number held by another item is refused on update.
    let clash = site
        .call(
            M::PUT,
            &at(&format!("/{id}")),
            &t,
            Some(json!({"number": 4, "type": "طاولة", "condition": "good"})),
        )
        .await;
    assert_eq!(clash.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Retire needs a reason; a retired item cannot change; restore needs a reason too.
    assert_eq!(
        site.call(
            M::POST,
            &at(&format!("/{id}/retire")),
            &t,
            Some(json!({"reason": "ab"}))
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let retired = site
        .call(
            M::POST,
            &at(&format!("/{id}/retire")),
            &t,
            Some(json!({"reason": "انكسرت"})),
        )
        .await;
    assert_eq!(retired.status, StatusCode::OK, "{}", retired.body);
    assert_eq!(retired.json()["retired"], true);
    let edit = site
        .call(
            M::PUT,
            &at(&format!("/{id}")),
            &t,
            Some(json!({"number": 3, "type": "x", "condition": "good"})),
        )
        .await;
    assert_eq!(edit.status, StatusCode::FORBIDDEN);
    assert_eq!(
        site.call(
            M::POST,
            &at(&format!("/{id}/retire")),
            &t,
            Some(json!({"reason": "مرة أخرى"}))
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let gone = site
        .call(M::GET, &at("?retired=true"), &t, None)
        .await
        .json();
    assert_eq!(gone["total"], 1);
    let restored = site
        .call(
            M::POST,
            &at(&format!("/{id}/restore")),
            &t,
            Some(json!({"reason": "وُجدت"})),
        )
        .await;
    assert_eq!(restored.status, StatusCode::OK, "{}", restored.body);
    assert_eq!(restored.json()["retired"], false);
    assert_eq!(
        site.call(
            M::POST,
            &at(&format!("/{id}/restore")),
            &t,
            Some(json!({"reason": "مرة أخرى"}))
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    let page = site
        .call(M::GET, &at(&format!("/{id}")), &t, None)
        .await
        .json();
    let actions: Vec<&str> = page["history"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["action"].as_str().unwrap())
        .collect();
    assert_eq!(&actions[..2], ["restored", "retired"], "{actions:?}");
    assert_eq!(page["history"][0]["reason"], "وُجدت");
    assert!(page["history"][0]["actorName"].is_string());
}

#[tokio::test]
async fn only_the_school_office_reaches_the_inventory_api() {
    let Some(site) = site().await else { return };
    let item = site.item(1).await;
    let admin = site.token_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(
        site.api(
            Method::GET,
            &format!("/api/v1/m/{}/inventory", ids::MEMBERSHIP_SIDR_YUSUF),
            &admin,
            None
        )
        .await
        .status,
        StatusCode::OK
    );

    let finance = site.member("finance_officer", "finance@example.test").await;
    let student = site.member("student", "student@example.test").await;
    for (role, m) in [
        ("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN),
        ("finance_officer", finance),
        ("student", student),
    ] {
        let t = site.token_for(m).await;
        let base = format!("{m}/inventory");
        for (method, path, body) in [
            (M::GET, base.clone(), None),
            (M::GET, format!("{base}/options"), None),
            (M::GET, format!("{base}/{item}"), None),
            (
                M::POST,
                base.clone(),
                Some(json!({"type": "طاولة", "condition": "good"})),
            ),
            (
                M::PUT,
                format!("{base}/{item}"),
                Some(json!({"number": 9, "type": "x", "condition": "good"})),
            ),
            (
                M::POST,
                format!("{base}/{item}/retire"),
                Some(json!({"reason": "سبب"})),
            ),
        ] {
            let r = site.call(method.clone(), &path, &t, body).await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{role} {method} {path}: {}",
                r.body
            );
        }
    }
    let unsigned = site
        .call(
            M::GET,
            &format!("{}/inventory", ids::MEMBERSHIP_SIDR_DIRECTOR),
            "not-a-token",
            None,
        )
        .await;
    assert_eq!(unsigned.status, StatusCode::UNAUTHORIZED);

    // The other school sees its own two items and nothing of this one.
    let nm = ids::MEMBERSHIP_NOUR_DIRECTOR;
    let nt = site.token_for(nm).await;
    let list = site
        .call(M::GET, &format!("{nm}/inventory"), &nt, None)
        .await
        .json();
    assert_eq!(list["total"], 2, "{list}");
    assert!(!list.to_string().contains(&item.to_string()));
    assert_eq!(
        site.call(M::GET, &format!("{nm}/inventory/{item}"), &nt, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let put = site
        .call(
            M::PUT,
            &format!("{nm}/inventory/{item}"),
            &nt,
            Some(json!({"number": 9, "type": "x", "condition": "good"})),
        )
        .await;
    assert_eq!(put.status, StatusCode::NOT_FOUND);
    assert_eq!(
        site.count("inventory_items WHERE retired_at IS NOT NULL")
            .await,
        0
    );
}
