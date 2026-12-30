//! User story 4 of feature 006 over HTTP (T029; quickstart scenario 7; FR-012, FR-013, FR-016): a
//! guardian sees their own money and nothing else.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::seed::{self, ids};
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
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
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
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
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

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(Request::builder().method(method).uri(uri).header("content-type", "application/json").header("authorization", format!("Bearer {token}")).body(body).unwrap()).await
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

    async fn count(&self, table: &str) -> i64 {
        self.db.owner.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0)
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}



// ---------------------------------------------------------------------------------------------
// Helpers of US2 and US3

use access_tests::tuition::member;
use seed::students::ids as sids;

const BASE: &str = "/s/sidr/finance_officer/finance/tuition";

fn fin(path: &str) -> String {
    format!("{BASE}{path}")
}

fn account_url(payer: Uuid) -> String {
    fin(&format!("/payers/{payer}"))
}

fn pay_url(payer: Uuid) -> String {
    fin(&format!("/payers/{payer}/payments/new"))
}

async fn finance_officer(site: &Site) -> String {
    let m = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    site.cookie_for(m).await
}

/// A charge for `student` billed to `payer`, through the web form; returns its id.
async fn charge(site: &Site, cookie: &str, student: Uuid, payer: Uuid, amount: &str) -> Uuid {
    let r = site
        .form(
            &fin("/charges/new"),
            cookie,
            &[
                ("student", &student.to_string()),
                ("payer", &payer.to_string()),
                ("kind", "tuition"),
                ("description", "رسوم شهر أكتوبر"),
                ("month", "2026-10"),
                ("amount", amount),
                ("due_on", "2026-10-05"),
            ],
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let loc = r.header("location");
    loc.split("/charges/").nth(1).unwrap().split('?').next().unwrap().parse().unwrap()
}

/// Records a payment through the desk form; `allocations` are (charge, amount typed).
async fn pay(site: &Site, cookie: &str, payer: Uuid, method: &str, amount: &str, allocations: &[(Uuid, &str)], extra: &[(&str, &str)]) -> Reply {
    let names: Vec<String> = allocations.iter().map(|(c, _)| format!("alloc_{c}")).collect();
    let mut fields: Vec<(&str, &str)> = vec![("received_on", "2026-10-03"), ("method", method), ("amount", amount)];
    fields.extend(names.iter().zip(allocations).map(|(n, (_, a))| (n.as_str(), *a)));
    fields.extend_from_slice(extra);
    site.form(&pay_url(payer), cookie, &fields).await
}

/// Adjusted amount and what is still owed (owner view).
async fn outstanding(site: &Site, charge: Uuid) -> i64 {
    site.db
        .owner
        .query_one(
            "SELECT (c.amount + coalesce((SELECT sum(a.amount) FROM charge_adjustments a WHERE a.charge_id = c.id), 0) \
                     - coalesce((SELECT sum(p.amount) FROM payment_allocations p WHERE p.charge_id = c.id), 0))::bigint \
               FROM charges c WHERE c.id = $1",
            &[&charge],
        )
        .await
        .unwrap()
        .get(0)
}

/// The payer's unapplied credit, as the finance officer's account page computes it.
async fn credit(site: &Site, payer: Uuid) -> i64 {
    site.db
        .owner
        .query_one(
            "SELECT coalesce((SELECT sum(CASE p.kind WHEN 'payment' THEN p.amount WHEN 'refund' THEN -p.amount \
                                             ELSE CASE (SELECT o.kind FROM payments o WHERE o.id = p.reverses_id) \
                                                  WHEN 'payment' THEN -p.amount ELSE p.amount END END) \
                                FROM payments p WHERE p.payer_guardian_id = $1), 0)::bigint \
                  - coalesce((SELECT sum(a.amount) FROM payment_allocations a JOIN payments p ON p.id = a.payment_id \
                               WHERE p.payer_guardian_id = $1), 0)::bigint",
            &[&payer],
        )
        .await
        .unwrap()
        .get(0)
}

/// The payer's payments, oldest first: (id, kind, amount).
async fn payments(site: &Site, payer: Uuid) -> Vec<(Uuid, String, i64)> {
    site.db
        .owner
        .query("SELECT id, kind::text, amount FROM payments WHERE payer_guardian_id = $1 ORDER BY created_at", &[&payer])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect()
}

const STATEMENT: &str = "/s/sidr/guardian/statement";

fn child_url(student: Uuid) -> String {
    format!("/s/sidr/guardian/child/{student}")
}

/// أمين's charge (billed to كريم, partly paid, then reversed and replaced) and ليلى's (billed to فاطمة).
async fn family(site: &Site) -> (String, Uuid, Uuid, Uuid) {
    let finance = finance_officer(site).await;
    let amine = charge(site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "10000").await;
    let leila = charge(site, &finance, sids::STUDENT_LEILA, sids::GUARDIAN_FATIMA, "8000").await;
    pay(site, &finance, sids::GUARDIAN_KARIM, "cash", "4000", &[(amine, "4000")], &[]).await;
    pay(site, &finance, sids::GUARDIAN_FATIMA, "transfer", "1000", &[(leila, "1000")], &[]).await;
    let first = payments(site, sids::GUARDIAN_KARIM).await[0].0;
    let r = site.form(&fin(&format!("/payments/{first}/reverse")), &finance, &[("reason", "خطأ في المبلغ"), ("then", "replace")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    pay(site, &finance, sids::GUARDIAN_KARIM, "cash", "3500", &[(amine, "3500")], &[("replaces", &first.to_string())]).await;
    (finance, amine, leila, first)
}

/// The distinct test ids starting with `prefix` (a table renders each row for wide and narrow screens).
fn testids(body: &str, prefix: &str) -> std::collections::BTreeSet<String> {
    body.split(&format!("data-testid=\"{prefix}")).skip(1).filter_map(|s| s.split('"').next()).map(str::to_string).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_payer_sees_their_own_charges_and_payments_and_no_one_elses() {
    let Some(site) = site().await else { return };
    let (_, amine, leila, first) = family(&site).await;
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;

    let page = site.get(&format!("{STATEMENT}?view=all"), &karim).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(&format!("charge-{amine}")));
    assert!(!page.body.contains(&leila.to_string()), "ليلى is billed to فاطمة");
    assert_eq!(testids(&page.body, "payment-").len(), 3, "payment, reversal, replacement; not فاطمة's");
    assert!(page.body.contains(&format!("data-testid=\"payment-{first}\" data-state=\"reversed\"")));
    assert!(page.body.contains("3\u{202F}500.00"), "the replacement is referenced");
    assert!(page.body.contains("6\u{202F}500.00"), "10,000 − 3,500 still owed");
    // The home leads to it.
    assert!(site.get("/s/sidr/guardian/", &karim).await.body.contains("/s/sidr/guardian/statement"));
    // The child page lists the child's charges.
    let child = site.get(&child_url(sids::STUDENT_AMINE), &karim).await;
    assert!(child.body.contains(&format!("charge-{amine}")), "{}", child.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_non_payer_sees_amounts_only_with_the_flag_and_only_for_that_child() {
    let Some(site) = site().await else { return };
    let (_, amine, leila, _) = family(&site).await;
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;

    // Without the flag: no amounts of أمين, and her statement holds only ليلى.
    let child = site.get(&child_url(sids::STUDENT_AMINE), &fatima).await;
    assert_eq!(child.status, StatusCode::OK, "{}", child.body);
    assert!(!child.body.contains("data-section=\"child-statement\""));
    let statement = site.get(STATEMENT, &fatima).await;
    assert!(statement.body.contains(&format!("charge-{leila}")) && !statement.body.contains(&amine.to_string()));

    // With the flag: أمين's charges and what was paid on them, never كريم's payments.
    site.db
        .owner
        .execute("UPDATE guardian_links SET can_see_charges = true WHERE guardian_id = $1 AND student_id = $2", &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE])
        .await
        .unwrap();
    let child = site.get(&child_url(sids::STUDENT_AMINE), &fatima).await;
    assert!(child.body.contains(&format!("charge-{amine}")), "{}", child.body);
    assert!(!child.body.contains("data-testid=\"payment-"));
    let statement = site.get(STATEMENT, &fatima).await;
    assert!(!statement.body.contains(&amine.to_string()), "seeing is not paying");

    // The link ends: nothing of أمين remains.
    site.db
        .owner
        .execute("UPDATE guardian_links SET ends_on = CURRENT_DATE - 1, starts_on = CURRENT_DATE - 30, ended_reason = 'انتهى' WHERE guardian_id = $1 AND student_id = $2", &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE])
        .await
        .unwrap();
    let child = site.get(&child_url(sids::STUDENT_AMINE), &fatima).await;
    assert_eq!(child.status, StatusCode::FORBIDDEN, "{}", child.status);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_who_pays_nothing_has_no_statement() {
    let Some(site) = site().await else { return };
    site.db
        .owner
        .execute("UPDATE guardian_links SET is_payer = false WHERE guardian_id = $1", &[&sids::GUARDIAN_KARIM])
        .await
        .unwrap();
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    assert_eq!(site.get(STATEMENT, &karim).await.status, StatusCode::NOT_FOUND);
    assert!(!site.get("/s/sidr/guardian/", &karim).await.body.contains("/s/sidr/guardian/statement"));
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let r = site.get("/s/sidr/teacher/statement", &teacher).await;
    assert!(r.status == StatusCode::FORBIDDEN || r.status == StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn someone_billed_who_no_longer_pays_still_reaches_what_they_owe() {
    let Some(site) = site().await else { return };
    let (_, amine, _, _) = family(&site).await;
    site.db
        .owner
        .execute("UPDATE guardian_links SET is_payer = false WHERE guardian_id = $1", &[&sids::GUARDIAN_KARIM])
        .await
        .unwrap();
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    assert!(site.get("/s/sidr/guardian/", &karim).await.body.contains("/s/sidr/guardian/statement"));
    assert!(site.get(STATEMENT, &karim).await.body.contains(&format!("charge-{amine}")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_statement_takes_views_and_filters_and_prints_only_what_the_guardian_reads() {
    let Some(site) = site().await else { return };
    let (_, amine, leila, _) = family(&site).await;
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let at = |query: &str| format!("{STATEMENT}?{query}");

    assert!(site.get(&at("view=paid"), &karim).await.body.find(&format!("charge-{amine}")).is_none(), "still owed");
    assert!(site.get(&at("view=all&month=2026-10"), &karim).await.body.contains(&format!("charge-{amine}")));
    assert!(!site.get(&at("view=all&month=2026-09"), &karim).await.body.contains(&format!("charge-{amine}")));
    // Another family's child matches nothing, and naming a child leaves the payer's payments out.
    let other = site.get(&at(&format!("view=all&child={}", sids::STUDENT_LEILA)), &karim).await.body;
    assert!(!other.contains(&format!("charge-{leila}")) && !other.contains("data-testid=\"payment-"));

    let printed = site.form(&format!("{STATEMENT}/print"), &karim, &[("view", "all"), ("id", &leila.to_string())]).await;
    assert_eq!(printed.status, StatusCode::OK, "{}", printed.body);
    assert!(!printed.body.contains("8\u{202F}000.00"), "ليلى's charge is not in Karim's document");
    let mine = site.form(&format!("{STATEMENT}/print"), &karim, &[("view", "all")]).await;
    assert!(mine.body.contains("6\u{202F}500.00") && !mine.body.contains("8\u{202F}000.00"), "{}", mine.body);
}

/// FR-012: what is still owed lists no payment, and the printed statement names the payer and the child.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_unpaid_view_holds_no_payment_and_the_print_says_whose_it_is() {
    let Some(site) = site().await else { return };
    let (_, amine, _, _) = family(&site).await;
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let unpaid = site.get(&format!("{STATEMENT}?view=outstanding"), &karim).await.body;
    assert!(unpaid.contains(&format!("charge-{amine}")) && !unpaid.contains("data-testid=\"payment-"), "{unpaid}");
    for view in ["paid", "all"] {
        assert!(site.get(&format!("{STATEMENT}?view={view}"), &karim).await.body.contains("data-testid=\"payment-"), "{view}");
    }
    let print = site.form(&format!("{STATEMENT}/print"), &karim, &[("view", "all")]).await.body;
    assert!(print.contains("كريم بن علي") && print.contains("الأبناء: أمين بن علي") && !print.contains("وثيقة داخلية"), "{print}");
}
