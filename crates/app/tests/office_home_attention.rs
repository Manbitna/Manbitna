//! The office home's shared «يحتاج انتباهك» list, against the real router, templates and migrations
//! (027 FR-028 to FR-033, SC-006; Foundation 038–040, 2026-12-20): order, the cap of five and the
//! expand in place, who sees the block, a card leaving when its provider stops returning it, the web
//! page and the JSON summary listing the same cards, and what a screen reader and a keyboard meet.
//!
//! Production registers no provider yet, so every test brings its own test-only one. The database
//! suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::sync::{Arc, Mutex};

use access_tests::seed::ids;
use access_tests::tuition::member;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::homes::{AttentionAction, AttentionCard, AttentionProvider, AttentionProviders, Presentation};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota, render_invitation};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use chrono::{DateTime, Duration, TimeZone, Utc};
use db::tokio_postgres::Client;
use domain::{Permission, Role};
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
    fn enqueue<'a>(&'a self, m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            use app::mail::Mailer;
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string())).map_err(|e| QueueError(e.to_string()))?;
            self.0.send(&email).await.map_err(|e| QueueError(e.to_string()))
        })
    }
}

/// One card of the test provider and who may see it: the provider checks the actor's role and grant
/// itself, as a feature's provider does (FR-031).
struct Item {
    card: AttentionCard,
    roles: Vec<Role>,
    needs: Option<Permission>,
}

/// The test-only provider. Clones share the list, so a test changes it while the router holds one.
#[derive(Clone, Default)]
struct TestProvider(Arc<Mutex<Vec<Item>>>);

impl TestProvider {
    fn set(&self, items: Vec<Item>) {
        *self.0.lock().unwrap() = items;
    }
    fn remove(&self, id: &str) {
        self.0.lock().unwrap().retain(|i| i.card.id != id);
    }
}

impl AttentionProvider for TestProvider {
    fn cards<'a, 'b>(&'a self, req: &'a db::context::Request<'b>, _tr: i18n::Translator) -> BoxFuture<'a, db::Result<Vec<AttentionCard>>> {
        let actor = &req.actor;
        let cards: Vec<AttentionCard> = self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|i| i.roles.contains(&actor.role) && i.needs.is_none_or(|p| actor.has_permission(p)))
            .map(|i| i.card.clone())
            .collect();
        // A real provider awaits a query on the request's own transaction, inside the boxed future. This one
        // reads the school context set by the request (001's unforgeable one) and returns nothing if it is
        // not the viewer's school, so the cards below only appear when that query ran and saw Sidr.
        Box::pin(async move {
            let school: Uuid = req.tx.query_one("SELECT app.current_school_id()", &[]).await?.get(0);
            Ok(if school == ids::SIDR { cards } else { Vec::new() })
        })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
    provider: TestProvider,
}

/// `with_provider` false is the production wiring: no provider registered, no extension at all.
async fn site_with(with_provider: bool) -> Option<Site> {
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
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let provider = TestProvider::default();
    let mut app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services));
    if with_provider {
        app = app.layer(axum::Extension(AttentionProviders::new(vec![Arc::new(provider.clone())])));
    }
    Some(Site { app, db, provider })
}

async fn site() -> Option<Site> {
    site_with(true).await
}

struct Reply {
    status: StatusCode,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned() }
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

    /// The web home of `membership` (its role's own path).
    async fn web(&self, membership: Uuid, role: &str) -> Reply {
        let cookie = format!("__Host-mb_session={}", self.token_for(membership).await);
        self.send(Request::builder().uri(format!("/s/sidr/{role}/")).header("cookie", cookie).body(Body::empty()).unwrap()).await
    }

    /// The JSON summary of `membership`.
    async fn api(&self, membership: Uuid) -> Reply {
        let token = self.token_for(membership).await;
        self.send(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/m/{membership}/home/summary"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    /// An administrator of Sidr, with `grants`.
    async fn administrator(&self, grants: &[&str]) -> Uuid {
        member(&self.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "administrator", grants).await
    }
}

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

fn base() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 20, 10, 0, 0).unwrap()
}

/// A card that started needing attention `minutes` before the base time.
fn card(id: &str, urgent: bool, escalated: bool, minutes: i64, presentation: Presentation) -> AttentionCard {
    AttentionCard {
        id: id.into(),
        kind: "test_kind".into(),
        word: "تجربة".into(),
        title: format!("عنوان {id}"),
        status: format!("حالة {id}"),
        action: AttentionAction { label: "افتح".into(), route: "test_route".into(), id: Some(format!("item-{id}")), presentation, href: format!("/s/sidr/director/test/{id}") },
        urgent,
        escalated,
        since: base() - Duration::minutes(minutes),
    }
}

fn item(card: AttentionCard, roles: &[Role]) -> Item {
    Item { card, roles: roles.to_vec(), needs: None }
}

/// Seven cards in the order they are given to the provider; the right order is `SEVEN_ORDER`.
fn seven(roles: &[Role]) -> Vec<Item> {
    let p = Presentation::Page;
    [
        card("a", false, false, 10, p),
        card("b", false, false, 5, Presentation::Sheet),
        card("c", true, false, 60, p),
        card("d", true, true, 120, p),
        card("e", true, false, 30, p),
        card("f", false, false, 1, p),
        card("g", true, true, 20, p),
    ]
    .into_iter()
    .map(|c| item(c, roles))
    .collect()
}

/// Escalated urgent (newest first), other urgent, then the rest newest first.
const SEVEN_ORDER: [&str; 7] = ["g", "d", "e", "c", "f", "b", "a"];

const OFFICE: [Role; 2] = [Role::Director, Role::Administrator];

fn api_ids(summary: &Value) -> Vec<String> {
    summary["attention"]["cards"].as_array().map(|c| c.iter().map(|c| c["id"].as_str().unwrap().to_string()).collect()).unwrap_or_default()
}

/// The `data-card-id` values of a page, in document order.
fn web_ids(html: &str) -> Vec<String> {
    html.split("data-card-id=\"").skip(1).map(|s| s[..s.find('"').unwrap()].to_string()).collect()
}

fn ids_of(v: &[&str]) -> Vec<String> {
    v.iter().map(ToString::to_string).collect()
}

// ---------------------------------------------------------------------------------------------
// Order, cap, expand, web and JSON agreeing (FR-029, FR-030, SC-006)

#[tokio::test]
async fn cards_come_in_the_same_order_on_the_web_and_in_the_json_and_show_five() {
    let Some(site) = site().await else { return };
    site.provider.set(seven(&OFFICE));

    let summary = site.api(DIRECTOR).await;
    assert_eq!(summary.status, StatusCode::OK, "{}", summary.body);
    let json = summary.json();
    assert_eq!(api_ids(&json), ids_of(&SEVEN_ORDER), "escalated urgent, urgent, then newest first");

    let web = site.web(DIRECTOR, "director").await;
    assert_eq!(web.status, StatusCode::OK);
    assert_eq!(web_ids(&web.body), ids_of(&SEVEN_ORDER), "the web lists the JSON's cards in the JSON's order");

    // The contract shape of each card.
    let first = &json["attention"]["cards"][0];
    for key in ["id", "kind", "word", "title", "status", "action", "urgent", "escalated", "since"] {
        assert!(first.get(key).is_some(), "{key} in {first}");
    }
    assert_eq!(first["urgent"], true);
    assert_eq!(first["escalated"], true);
    assert_eq!(first["since"], "2026-12-20T09:40:00+00:00");
    assert_eq!(first["action"], serde_json::json!({ "label": "افتح", "route": "test_route", "id": "item-g", "presentation": "page" }));
    assert_eq!(json["attention"]["cards"][5]["action"]["presentation"], "sheet");

    // Five rows show, the other two are `hidden` until «عرض الكل (n)» opens them in place.
    let rows: Vec<&str> = web.body.split("<li class=\"attn-card\"").skip(1).collect();
    assert_eq!(rows.len(), 7);
    let hidden: Vec<bool> = rows.iter().map(|r| r[..r.find('>').unwrap()].contains("data-attention-extra hidden")).collect();
    assert_eq!(hidden, [false, false, false, false, false, true, true]);
    assert_eq!(web.body.matches("data-attention-toggle").count(), 1);
    assert!(web.body.contains("aria-expanded=\"false\""));
    assert!(web.body.contains("عرض الكل"), "the show-all label comes from the catalog");
    // Expanding is in place: a button, not a link.
    assert!(web.body.contains("<button type=\"button\" class=\"btn attn-more\""));
    // A sheet action reaches the page that opens the sheet, and says so; never a drawer.
    assert!(web.body.contains("data-presentation=\"sheet\" href=\"/s/sidr/director/test/b\""));
    assert!(!web.body.to_lowercase().contains("drawer"));

    // The block is the first block of the page, above the decision rows and the rest.
    let at = web.body.find("data-block=\"attention\"").unwrap();
    for later in ["data-block=\"decisions\"", "class=\"of-grid\"", "data-block=\"quick-tasks\""] {
        if let Some(i) = web.body.find(later) {
            assert!(at < i, "{later} comes after the block");
        }
    }
    // The block is inside the refreshed `#home-live` element.
    assert!(web.body.find("id=\"home-live\"").unwrap() < at);
}

#[tokio::test]
async fn up_to_five_cards_have_no_show_all_and_none_hides_the_block() {
    let Some(site) = site().await else { return };
    site.provider.set(seven(&OFFICE).into_iter().take(5).collect());
    let web = site.web(DIRECTOR, "director").await;
    assert_eq!(web_ids(&web.body).len(), 5);
    assert!(web.body.contains("data-block=\"attention\""));
    assert!(!web.body.contains("data-attention-toggle") && !web.body.contains("data-attention-extra"));

    site.provider.set(Vec::new());
    let web = site.web(DIRECTOR, "director").await;
    assert_eq!(web.status, StatusCode::OK);
    assert!(!web.body.contains("data-block=\"attention\""), "hidden when empty");
    assert!(site.api(DIRECTOR).await.json()["attention"].is_null(), "null when empty");
}

#[tokio::test]
async fn a_build_that_registers_no_provider_has_an_empty_block() {
    // The production wiring today: no provider, so nothing on the web and `null` in the JSON.
    let Some(site) = site_with(false).await else { return };
    let web = site.web(DIRECTOR, "director").await;
    assert_eq!(web.status, StatusCode::OK);
    assert!(!web.body.contains("data-block=\"attention\""));
    let json = site.api(DIRECTOR).await.json();
    assert!(json.get("attention").is_some_and(Value::is_null), "{json}");
}

// ---------------------------------------------------------------------------------------------
// Who sees the block (FR-028, FR-031)

#[tokio::test]
async fn each_role_sees_only_the_cards_its_feature_lets_it_open() {
    let Some(site) = site().await else { return };
    let tuition = Item { needs: Some(Permission::Tuition), ..item(card("fees", false, false, 3, Presentation::Page), &OFFICE) };
    site.provider.set(vec![
        item(card("both", false, false, 1, Presentation::Page), &OFFICE),
        item(card("director-only", true, false, 2, Presentation::Page), &[Role::Director]),
        tuition,
    ]);
    let admin = site.administrator(&[]).await;
    let admin_with_grant = site.administrator(&["tuition"]).await;

    let json = site.api(DIRECTOR).await.json();
    // The fixture director holds the tuition grant; the grantless administrator below does not.
    assert_eq!(api_ids(&json), ids_of(&["director-only", "both", "fees"]));
    assert_eq!(web_ids(&site.web(DIRECTOR, "director").await.body), ids_of(&["director-only", "both", "fees"]));

    for (m, expected) in [(admin, &["both"][..]), (admin_with_grant, &["both", "fees"][..])] {
        assert_eq!(api_ids(&site.api(m).await.json()), ids_of(expected));
        assert_eq!(web_ids(&site.web(m, "administrator").await.body), ids_of(expected));
    }
}

#[tokio::test]
async fn a_teacher_and_a_finance_officer_get_no_block_even_from_a_provider_that_ignores_roles() {
    let Some(site) = site().await else { return };
    // A careless provider that returns its cards for every role: the list itself asks for no one but
    // the office (027 FR-028), so nothing reaches a teacher or a finance officer.
    let everyone = [Role::Director, Role::Administrator, Role::Teacher, Role::Student, Role::Guardian, Role::FinanceOfficer];
    site.provider.set(seven(&everyone));

    let finance = member(&site.db.owner, ids::SIDR, DIRECTOR, "finance_officer", &["tuition"]).await;
    let json = site.api(finance).await.json();
    assert!(json["attention"].is_null(), "{json}");
    let web = site.web(finance, "finance_officer").await;
    assert_eq!(web.status, StatusCode::OK, "{}", web.body);
    assert!(!web.body.contains("data-block=\"attention\"") && web_ids(&web.body).is_empty());

    // The teacher has no office summary at all, and their web home has no such block.
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    assert_eq!(site.api(teacher).await.status, StatusCode::FORBIDDEN);
    let web = site.web(teacher, "teacher").await;
    assert_eq!(web.status, StatusCode::OK);
    assert!(!web.body.contains("data-block=\"attention\"") && web_ids(&web.body).is_empty());
}

// ---------------------------------------------------------------------------------------------
// A card leaves with its item (FR-032)

#[tokio::test]
async fn a_card_leaves_once_its_provider_stops_returning_it() {
    let Some(site) = site().await else { return };
    site.provider.set(seven(&OFFICE));
    assert_eq!(api_ids(&site.api(DIRECTOR).await.json()).len(), 7);

    // Handled: the provider no longer returns it; the next read has no trace of it, and the sixth card
    // moves up into the fifth place of the visible rows.
    site.provider.remove("g");
    let json = site.api(DIRECTOR).await.json();
    assert_eq!(api_ids(&json), ids_of(&["d", "e", "c", "f", "b", "a"]));
    let web = site.web(DIRECTOR, "director").await;
    assert_eq!(web_ids(&web.body), ids_of(&["d", "e", "c", "f", "b", "a"]));
    assert!(!web.body.contains("عنوان g"));
    assert_eq!(web.body.matches("data-attention-extra hidden").count(), 1);

    // The last cards go: the block disappears with them.
    for id in ["d", "e", "c", "f", "b", "a"] {
        site.provider.remove(id);
    }
    assert!(site.api(DIRECTOR).await.json()["attention"].is_null());
    assert!(!site.web(DIRECTOR, "director").await.body.contains("data-block=\"attention\""));
}

// ---------------------------------------------------------------------------------------------
// What a screen reader and a keyboard meet, and RTL (FR-001, FR-029; 027 validation.md)

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    Some(&tag[start..start + tag[start..].find('"')?])
}

#[tokio::test]
async fn the_block_is_labelled_and_keyboard_reachable_in_a_right_to_left_page() {
    let Some(site) = site().await else { return };
    site.provider.set(seven(&OFFICE));
    let html = site.web(DIRECTOR, "director").await.body;

    assert!(html.contains("dir=\"rtl\""), "Arabic first, right to left");
    // The block is a labelled region whose heading is the block title.
    let section = &html[html.find("<section class=\"of-panel attn\"").unwrap()..];
    let section = &section[..section.find("</section>").unwrap()];
    assert!(section.contains("aria-labelledby=\"home-attention\"") && section.contains("<h2 class=\"of-title\" id=\"home-attention\">"));
    assert!(section.contains("يحتاج انتباهك"));

    let defined = |id: &str| html.contains(&format!(" id=\"{id}\""));
    for (n, row) in section.split("<li class=\"attn-card\"").skip(1).enumerate() {
        let row = &row[..row.find("</li>").unwrap()];
        // An icon never stands alone: it is decorative and its word is text in the same paragraph.
        let kind = &row[row.find("<p class=\"attn-kind\">").unwrap()..];
        let kind = &kind[..kind.find("</p>").unwrap()];
        assert!(kind.contains("<svg class=\"icon icon-sm\" aria-hidden=\"true\">") && kind.contains("<span>تجربة</span>"), "card {n}: {kind}");
        // The title is a heading, the status one line, and the one action a link.
        assert!(row.contains("<h3 class=\"attn-title\"") && row.contains("<p class=\"attn-status\">"), "card {n}");
        assert_eq!(row.matches("<a ").count() + row.matches("<button").count(), 1, "one action per card, no secondary action");
        // The action is named by its label and its card's title, and both names exist on the page.
        let link = &row[row.find("<a ").unwrap()..row.find('>').map_or(row.len(), |_| row.find("</a>").unwrap())];
        for id in attribute(link, "aria-labelledby").unwrap().split(' ') {
            assert!(defined(id), "card {n}: {id} is on the page");
        }
        assert!(attribute(link, "href").is_some_and(|h| h.starts_with("/s/sidr/director/")), "card {n}");
    }

    // Focus order is the document order: the cards, each with its link, then the show-all button; no
    // positive tabindex anywhere in the block, and the cards past the fifth are `hidden` (not focusable).
    assert!(!section.contains("tabindex"));
    let toggle = section.find("data-attention-toggle").unwrap();
    assert!(section.rfind("<a ").unwrap() < toggle, "the button follows the last card");
    let button = &section[section[..toggle].rfind("<button").unwrap()..];
    let button = &button[..button.find('>').unwrap()];
    assert_eq!(attribute(button, "aria-expanded"), Some("false"));
    assert!(defined(attribute(button, "aria-controls").unwrap()), "aria-controls names the list");
    let hidden_links = section.split("<li class=\"attn-card\"").skip(6).all(|r| r[..r.find('>').unwrap()].contains(" hidden"));
    assert!(hidden_links);
}

// ---------------------------------------------------------------------------------------------
// Static checks that need no database

#[test]
fn the_block_styles_use_logical_properties_and_no_side_drawer() {
    // The block's own token source (the generated components.css strips comments).
    let block = &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../static/css/components/attention.css")).unwrap();
    for physical in ["left", "right", "margin-left", "margin-right", "padding-left", "padding-right", "text-align: left", "float"] {
        assert!(!block.contains(physical), "RTL: physical `{physical}` in the needs-attention styles");
    }
    for bad in ["#000", "black", "position: fixed", "drawer"] {
        assert!(!block.contains(bad), "`{bad}` in the needs-attention styles");
    }
    assert!(block.contains("block-size: 124px") && block.contains("block-size: 176px"), "one fixed height per card on wide and narrow screens");
    assert!(block.contains("aria-expanded=\"true\"") && block.contains("var(--mb-main)"), "the open toggle takes the school tint");
}

#[test]
fn the_toggle_script_flips_aria_expanded_and_the_hidden_rows() {
    let js = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../static/js/ui.js")).unwrap();
    assert!(js.contains("[data-attention-toggle]") && js.contains("aria-expanded") && js.contains("[data-attention-extra]") && js.contains("r.hidden = !open"));
}

// ---------------------------------------------------------------------------------------------
// 008 FR-011 to FR-012: the setup checklist and the forms that need a record that does not exist yet

const EMPTY: Uuid = Uuid::from_u128(0x0008_0011);

impl Site {
    /// A school with nothing in it but its director.
    async fn empty_school(&self) -> Uuid {
        let o = &self.db.owner;
        o.execute(
            "INSERT INTO schools (id, slug, name_ar, timezone, currency, currency_minor_units, palette_id, typeface, status) \
             VALUES ($1, 'jadida', 'مدرسة جديدة', 'Africa/Algiers', 'DZD', 2, 'sidr', 'readex_pro', 'provisioning')",
            &[&EMPTY],
        )
        .await
        .unwrap();
        let person = new_id();
        db::persons::insert_person(o, EMPTY, &db::persons::NewPerson { id: person, name_ar: Some("مديرة جديدة"), name_latin: None, email: None }).await.unwrap();
        let (account, director) = (new_id(), new_id());
        o.execute("INSERT INTO accounts (id, email) VALUES ($1, 'new-director@example.test')", &[&account]).await.unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on) VALUES ($1, $2, $3, $4, 'director', 'active', DATE '2025-09-01')",
            &[&director, &EMPTY, &person, &account],
        )
        .await
        .unwrap();
        for grant in ["manage_roles", "tuition", "contact_visibility"] {
            o.execute(
                "INSERT INTO permission_grants (id, school_id, membership_id, permission, reason) VALUES (app.uuid_v7(), $1, $2, $3::text::permission, 'role default')",
                &[&EMPTY, &director, &grant],
            )
            .await
            .unwrap();
        }
        self.run(&format!("UPDATE schools SET status = 'active' WHERE id = '{EMPTY}'")).await;
        director
    }

    async fn page(&self, membership: Uuid, path: &str) -> String {
        let cookie = format!("__Host-mb_session={}", self.token_for(membership).await);
        let reply = self.send(Request::builder().uri(path).header("cookie", cookie).body(Body::empty()).unwrap()).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}: {}", reply.body);
        reply.body
    }

    async fn run(&self, sql: &str) {
        self.db.owner.batch_execute(sql).await.unwrap_or_else(|e| panic!("{sql}: {e:?}"));
    }
}

/// `(id, done)` of the summary's steps.
fn steps(summary: &Value) -> Vec<(String, bool)> {
    summary["setup"].as_array().map(|s| s.iter().map(|s| (s["id"].as_str().unwrap().to_string(), s["done"].as_bool().unwrap())).collect()).unwrap_or_default()
}

#[tokio::test]
async fn a_new_school_is_led_through_its_setup_until_every_required_step_is_done() {
    let Some(site) = site().await else { return };
    let director = site.empty_school().await;
    let home = "/s/jadida/director/";
    let order = ["details", "year", "programme", "rooms", "teacher", "group", "students", "timetable", "fees"];

    // Another school's records tick nothing.
    let json = site.api(director).await.json();
    assert_eq!(steps(&json), order.map(|id| (id.to_string(), false)).to_vec(), "{}", json["setup"]);
    assert_eq!(json["setup"][0]["target"]["screen"], "school_settings");
    assert_eq!(json["setup"][1]["target"]["webPath"], "/s/jadida/director/office/calendar?tab=years");
    assert_eq!((&json["setup"][8]["webOnly"], &json["setup"][8]["target"]), (&Value::Bool(true), &Value::Null));
    let web = site.page(director, home).await;
    let block = web.split("data-block=\"setup\"").nth(1).expect("the block").split("</section>").next().unwrap().to_string();
    let shown: Vec<&str> = block.split("data-step=\"").skip(1).map(|s| s.split('"').next().unwrap()).collect();
    assert_eq!(shown, order);
    assert!(block.contains("إعداد المدرسة") && block.contains("0 من 7"), "{block}");
    for href in ["admin/settings", "office/calendar?tab=years#new-year", "office/staff/new", "office/groups#new-group", "students/new", "students/import", "office/timetables"] {
        assert!(block.contains(&format!("href=\"/s/jadida/director/{href}\"")), "{href}: {block}");
    }
    assert!(!web.contains("home-overdue"), "a school with no fees is not told that none is overdue");
    let first = web.find("data-block=\"setup\"").unwrap();
    assert!(first < web.find("class=\"of-grid\"").unwrap());

    // A step ticks as its record appears. Contact details alone are not enough: the weekend is a choice.
    site.run(&format!("UPDATE schools SET contact_phone = '021 00 00 00' WHERE id = '{EMPTY}'")).await;
    assert!(!steps(&site.api(director).await.json())[0].1);
    let (year, programme, group, person) = (new_id(), new_id(), new_id(), new_id());
    site.run(&format!(
        "UPDATE schools SET weekend_days = '{{5,6}}' WHERE id = '{EMPTY}';
         INSERT INTO academic_years (id, school_id, label, starts_on, ends_on, created_by) VALUES ('{year}', '{EMPTY}', '2026-2027', '2026-09-01', '2027-07-01', '{director}');"
    ))
    .await;
    let json = site.api(director).await.json();
    assert_eq!(steps(&json).iter().filter(|(_, done)| *done).map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["details", "year"]);
    assert!(site.page(director, home).await.contains("2 من 7"));

    // An administrator without the grants sees the steps, and links only where they may go.
    let plain = member(&site.db.owner, EMPTY, director, "administrator", &[]).await;
    let json = site.api(plain).await.json();
    let step = |id: &str| json["setup"].as_array().unwrap().iter().find(|s| s["id"] == id).cloned();
    assert!(step("details").unwrap()["target"].is_null() && step("group").unwrap()["target"].is_object());
    assert!(step("fees").is_none(), "the fees are for whoever may view tuition");
    // A finance officer has no checklist.
    let finance = member(&site.db.owner, EMPTY, director, "finance_officer", &["tuition"]).await;
    assert!(site.api(finance).await.json().get("setup").is_none());
    assert!(!site.page(finance, "/s/jadida/finance_officer/").await.contains("data-block=\"setup\""));

    db::persons::insert_person(&site.db.owner, EMPTY, &db::persons::NewPerson { id: person, name_ar: Some("معلّمة"), name_latin: None, email: None }).await.unwrap();
    site.run(&format!(
        "INSERT INTO programmes (id, school_id, name, enabled) VALUES ('{programme}', '{EMPTY}', 'تحفيظ', true);
         INSERT INTO staff (id, school_id, person_id, kind, starts_on, teaching, created_by) VALUES (app.uuid_v7(), '{EMPTY}', '{person}', 'regular', '2024-09-01', true, '{director}');
         INSERT INTO groups (id, school_id, programme_id, academic_year_id, label, created_by) VALUES ('{group}', '{EMPTY}', '{programme}', '{year}', 'الأولى', '{director}');
         INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) VALUES (app.uuid_v7(), '{EMPTY}', '{person}', '20260001', 'female', '2015-01-01', 'enrolled', '2026-09-01', '{director}');"
    ))
    .await;
    let left: Vec<String> = steps(&site.api(director).await.json()).into_iter().filter(|(_, done)| !done).map(|(id, _)| id).collect();
    assert_eq!(left, ["rooms", "timetable", "fees"]);
    site.run(&format!("INSERT INTO timetables (id, school_id, kind, label, status, effective_from, created_by, published_by, published_at) VALUES (app.uuid_v7(), '{EMPTY}', 'regular', 'الجدول', 'published', '2026-09-01', '{director}', '{director}', now())")).await;
    assert!(site.api(director).await.json().get("setup").is_none(), "optional steps do not keep it");
    assert!(!site.page(director, home).await.contains("data-block=\"setup\""));
}

#[tokio::test]
async fn a_form_names_the_record_it_needs_and_leads_to_it() {
    let Some(site) = site().await else { return };
    let director = site.empty_school().await;
    let root = "/s/jadida/director";
    let expect = [
        ("office/groups", "لا توجد سنة دراسية بعد.", "office/calendar?tab=years#new-year"),
        ("office/sessions/new", "لا توجد مجموعة بعد.", "office/groups#new-group"),
        ("finance/tuition/schedules", "لا يوجد برنامج بعد.", "office/calendar?tab=programmes#new-programme"),
        ("finance/tuition/generate", "لا يوجد جدول رسوم بعد.", "finance/tuition/schedules#new-schedule"),
    ];
    for (path, text, to) in expect {
        let page = site.page(director, &format!("{root}/{path}")).await;
        assert!(page.contains(text) && page.contains(&format!("href=\"{root}/{to}\"")), "{path}");
    }
    // The year exists: the next missing record is named.
    site.run(&format!("INSERT INTO academic_years (id, school_id, label, starts_on, ends_on, created_by) VALUES (app.uuid_v7(), '{EMPTY}', '2026-2027', '2026-09-01', '2027-07-01', '{director}')")).await;
    let page = site.page(director, &format!("{root}/office/groups")).await;
    assert!(page.contains("لا يوجد برنامج بعد.") && !page.contains("data-testid=\"group-create\""));
    // Who may not create it reads the message only.
    let finance = member(&site.db.owner, EMPTY, director, "finance_officer", &["tuition"]).await;
    let page = site.page(finance, "/s/jadida/finance_officer/finance/tuition/schedules").await;
    assert!(page.contains("لا يوجد برنامج بعد.") && !page.contains("tab=programmes"));
}
