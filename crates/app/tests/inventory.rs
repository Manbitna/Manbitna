//! Feature 021 over HTTP: numbering, batches, filters, moves, retirement and their history, the roles
//! and the school boundary, through the real router, templates and migrations.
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

// ---------------------------------------------------------------------------------------------
// Inventory

use seed::scheduling::calendar::ids as cal;

const BASE: &str = "/s/sidr/director/office/inventory";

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

/// The fixtures hold numbers 1 and 2 in each school.
#[tokio::test]
async fn numbers_are_proposed_typed_and_never_shared() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    let added = site
        .form(BASE, &director, &[("type", "طاولة"), ("quantity", "30")])
        .await;
    assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
    assert_eq!(
        site.count("inventory_items WHERE number BETWEEN 3 AND 32")
            .await,
        30
    );
    assert_eq!(
        site.count("audit_events WHERE action = 'inventory_item.created'")
            .await,
        30
    );

    // A typed number is kept, Arabic-Indic digits included, and the next one follows the highest.
    let typed = site
        .form(BASE, &director, &[("type", "حاسوب"), ("number", "١٠٠")])
        .await;
    assert_eq!(typed.status, StatusCode::SEE_OTHER, "{}", typed.body);
    site.form(BASE, &director, &[("type", "سبورة")]).await;
    assert_eq!(site.count("inventory_items WHERE number = 101").await, 1);

    // All or none: 99 is free but 100 is not.
    let before = site.count("inventory_items").await;
    let taken = site
        .form(
            BASE,
            &director,
            &[("type", "حاسوب"), ("number", "99"), ("quantity", "2")],
        )
        .await;
    assert_eq!(taken.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(taken.body.contains("هذا الرقم مستعمل"), "{}", taken.body);
    assert_eq!(site.count("inventory_items").await, before);

    for bad in [
        &[("type", "")][..],
        &[("type", "طاولة"), ("quantity", "51")],
        &[("type", "طاولة"), ("note", "a@b.test")],
    ] {
        assert_eq!(
            site.form(BASE, &director, bad).await.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad:?}"
        );
    }
    assert_eq!(site.count("inventory_items").await, before);

    // Limits are written in the school's digits.
    site.db
        .owner
        .execute(
            "UPDATE schools SET digit_system = 'latn' WHERE id = $1",
            &[&ids::SIDR],
        )
        .await
        .unwrap();
    let latin = site
        .form(BASE, &director, &[("type", "طاولة"), ("quantity", "51")])
        .await;
    assert!(
        latin.body.contains("50") && !latin.body.contains("٥٠"),
        "{}",
        latin.body
    );
}

#[tokio::test]
async fn moves_are_filtered_and_remembered() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let item = site.item(1).await;
    let room_1 = cal::SIDR_ROOM_1.to_string();

    let list = site.get(&format!("{BASE}?room={room_1}"), &director).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert!(list.body.contains("dir=\"rtl\""));
    assert!(list.body.contains("item-1\"") && !list.body.contains("item-2\""));
    let spare = site.get(&format!("{BASE}?room=none"), &director).await;
    assert!(spare.body.contains("item-2\"") && !spare.body.contains("item-1\""));
    let repair = site.get(&format!("{BASE}?state=repair"), &director).await;
    assert!(repair.body.contains("item-2\"") && !repair.body.contains("item-1\""));
    let one = site.get(&format!("{BASE}?number=2"), &director).await;
    assert!(one.body.contains("item-2\"") && !one.body.contains("item-1\""));

    let room_2 = cal::SIDR_ROOM_2.to_string();
    let moved = site
        .form(
            &format!("{BASE}/{item}"),
            &director,
            &[
                ("number", "1"),
                ("type", "طاولة"),
                ("room", &room_2),
                ("condition", "good"),
            ],
        )
        .await;
    assert_eq!(moved.status, StatusCode::SEE_OTHER, "{}", moved.body);
    let page = site.get(&format!("{BASE}/{item}"), &director).await;
    assert!(
        page.body.contains("غرفة ١") && page.body.contains("غرفة ٢"),
        "history names both rooms: {}",
        page.body
    );

    // Another item's number, and another school's room, are refused.
    let clash = site
        .form(
            &format!("{BASE}/{item}"),
            &director,
            &[("number", "2"), ("type", "طاولة")],
        )
        .await;
    assert_eq!(clash.status, StatusCode::UNPROCESSABLE_ENTITY);
    let foreign = cal::NOUR_ROOM.to_string();
    let abroad = site
        .form(
            &format!("{BASE}/{item}"),
            &director,
            &[("number", "1"), ("type", "طاولة"), ("room", &foreign)],
        )
        .await;
    assert_eq!(
        abroad.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        abroad.body
    );

    // An archived room keeps what it holds and takes nothing new.
    site.db
        .owner
        .execute(
            "UPDATE rooms SET archived_at = now() WHERE id = $1",
            &[&cal::SIDR_ROOM_2],
        )
        .await
        .unwrap();
    let kept = site
        .form(
            &format!("{BASE}/{item}"),
            &director,
            &[
                ("number", "1"),
                ("type", "طاولة"),
                ("room", &room_2),
                ("condition", "repair"),
            ],
        )
        .await;
    assert_eq!(kept.status, StatusCode::SEE_OTHER, "{}", kept.body);
    let into = site
        .form(BASE, &director, &[("type", "طاولة"), ("room", &room_2)])
        .await;
    assert_eq!(into.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn retiring_needs_a_reason_and_can_be_undone() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let item = site.item(1).await;
    let at = |path: &str| format!("{BASE}/{item}{path}");

    assert_eq!(
        site.form(&at("/retire"), &director, &[("reason", " ")])
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let retired = site
        .form(&at("/retire"), &director, &[("reason", "انكسرت")])
        .await;
    assert_eq!(retired.status, StatusCode::SEE_OTHER, "{}", retired.body);
    assert!(!site.get(BASE, &director).await.body.contains("item-1\""));
    assert!(
        site.get(&format!("{BASE}?state=retired"), &director)
            .await
            .body
            .contains("item-1\"")
    );
    assert!(site.get(&at(""), &director).await.body.contains("انكسرت"));
    // A retired item cannot change, and keeps its number.
    let edit = site
        .form(&at(""), &director, &[("number", "1"), ("type", "كرسي")])
        .await;
    assert_eq!(edit.status, StatusCode::FORBIDDEN);
    let reuse = site
        .form(BASE, &director, &[("type", "طاولة"), ("number", "1")])
        .await;
    assert_eq!(reuse.status, StatusCode::UNPROCESSABLE_ENTITY);

    let restored = site
        .form(&at("/restore"), &director, &[("reason", "أُصلحت")])
        .await;
    assert_eq!(restored.status, StatusCode::SEE_OTHER, "{}", restored.body);
    assert!(site.get(BASE, &director).await.body.contains("item-1\""));
    assert_eq!(site.count("audit_events WHERE action IN ('inventory_item.retired', 'inventory_item.restored') AND reason IS NOT NULL").await, 2);
}

#[tokio::test]
async fn only_the_school_office_reaches_it() {
    let Some(site) = site().await else { return };
    let item = site.item(1).await;
    let administrator = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(
        site.get(
            BASE.replace("director", "administrator").as_str(),
            &administrator
        )
        .await
        .status,
        StatusCode::OK
    );

    let finance = site.member("finance_officer", "finance@example.test").await;
    let student = site.member("student", "student@example.test").await;
    for (role, membership) in [
        ("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN),
        ("finance_officer", finance),
        ("student", student),
    ] {
        let cookie = site.cookie_for(membership).await;
        let base = BASE.replace("director", role);
        assert_eq!(
            site.get(&base, &cookie).await.status,
            StatusCode::FORBIDDEN,
            "{role}"
        );
        assert_eq!(
            site.get(&format!("{base}/{item}"), &cookie).await.status,
            StatusCode::FORBIDDEN,
            "{role}"
        );
        assert_eq!(
            site.form(&base, &cookie, &[("type", "طاولة")]).await.status,
            StatusCode::FORBIDDEN,
            "{role}"
        );
        let retire = site
            .form(
                &format!("{base}/{item}/retire"),
                &cookie,
                &[("reason", "سبب")],
            )
            .await;
        assert_eq!(retire.status, StatusCode::FORBIDDEN, "{role}");
    }

    // The other school sees its own two items and nothing of this one.
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let theirs = "/s/nour/director/office/inventory";
    let list = site.get(theirs, &nour).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert!(!list.body.contains(&item.to_string()) && !list.body.contains("غرفة ١"));
    assert_eq!(
        site.get(&format!("{theirs}/{item}"), &nour).await.status,
        StatusCode::NOT_FOUND
    );
    let edit = site
        .form(
            &format!("{theirs}/{item}"),
            &nour,
            &[("number", "9"), ("type", "x")],
        )
        .await;
    assert_eq!(edit.status, StatusCode::NOT_FOUND, "{}", edit.body);
    let retire = site
        .form(
            &format!("{theirs}/{item}/retire"),
            &nour,
            &[("reason", "سبب")],
        )
        .await;
    assert_eq!(retire.status, StatusCode::NOT_FOUND);
    assert_eq!(
        site.count("inventory_items WHERE retired_at IS NOT NULL")
            .await,
        0
    );
}
