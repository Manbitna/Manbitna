//! User story 3 of feature 006 over HTTP (T022; quickstart scenario 4; FR-010): corrections are linked
//! reversals and replacements, refunds come from credit, and each leaves an audit row with its reason.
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

fn reverse_url(payment: Uuid) -> String {
    fin(&format!("/payments/{payment}/reverse"))
}

/// The audited tuition actions with their reasons, oldest first.
async fn audit(site: &Site) -> Vec<(String, Option<String>, Option<Uuid>)> {
    site.db
        .owner
        .query(
            "SELECT action, reason, actor_membership_id FROM audit_events WHERE school_id = $1 AND action LIKE 'tuition.%' ORDER BY occurred_at, id",
            &[&ids::SIDR],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect()
}

// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wrong_amount_is_reversed_and_replaced_and_both_stay_visible() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "10000").await;
    pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "4000", &[(amine, "4000")], &[]).await;
    let original = payments(&site, sids::GUARDIAN_KARIM).await[0].0;

    // Without a reason, nothing is reversed (scenario 2).
    let r = site.form(&reverse_url(original), &finance, &[("reason", "")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(payments(&site, sids::GUARDIAN_KARIM).await.len(), 1);

    // Reverse and go on to the payment form, filled from the original.
    let r = site.form(&reverse_url(original), &finance, &[("reason", "خطأ في المبلغ"), ("then", "replace")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let next = r.header("location");
    assert!(next.ends_with(&format!("payments/new?replaces={original}")), "only the id travels: {next}");
    assert_eq!(outstanding(&site, amine).await, 1_000_000, "the reversal undoes the allocation");
    let form = open_form(&site, &next, &finance).await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body);
    assert!(form.body.contains(&format!("value=\"{original}\"")), "the form carries what it replaces");
    assert!(form.body.contains("value=\"4000.00\""), "the amount is filled from the original");

    let r = pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "3500", &[(amine, "3500")], &[("replaces", &original.to_string())]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(outstanding(&site, amine).await, 650_000, "10,000 − 3,500 = 6,500 DA (scenario 1)");
    let kinds: Vec<String> = payments(&site, sids::GUARDIAN_KARIM).await.into_iter().map(|p| p.1).collect();
    assert_eq!(kinds, ["payment", "reversal", "payment"]);
    let replaced: Option<Uuid> = site
        .db
        .owner
        .query_one("SELECT replaces_id FROM payments WHERE kind = 'payment' AND payer_guardian_id = $1 ORDER BY created_at DESC LIMIT 1", &[&sids::GUARDIAN_KARIM])
        .await
        .unwrap()
        .get(0);
    assert_eq!(replaced, Some(original));
    // A reversed payment is replaced once.
    let r = pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "100", &[], &[("replaces", &original.to_string()), ("keep_credit", "1")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    let page = site.get(&account_url(sids::GUARDIAN_KARIM), &finance).await;
    assert!(page.body.contains(&format!("data-testid=\"payment-{original}\" data-state=\"reversed\"")), "the original stays, marked");
    assert!(page.body.contains("خطأ في المبلغ"), "the reason is shown");
    // A reversed payment cannot be reversed twice.
    assert_eq!(site.form(&reverse_url(original), &finance, &[("reason", "مرة ثانية")]).await.status, StatusCode::CONFLICT);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bounced_transfer_is_reversed() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "10000").await;
    pay(&site, &finance, sids::GUARDIAN_KARIM, "transfer", "10000", &[(amine, "10000")], &[("reference", "VIR-77")]).await;
    assert_eq!(outstanding(&site, amine).await, 0);
    let transfer = payments(&site, sids::GUARDIAN_KARIM).await[0].0;
    assert_eq!(site.get(&reverse_url(transfer), &finance).await.status, StatusCode::OK);
    let r = site.form(&reverse_url(transfer), &finance, &[("reason", "تحويل مرفوض من البنك")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert!(r.header("location").ends_with("?notice=reversed"));
    assert_eq!(outstanding(&site, amine).await, 1_000_000, "the charge is owed again");
    assert_eq!(credit(&site, sids::GUARDIAN_KARIM).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn credit_is_refunded_with_a_reason_and_every_correction_is_audited() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "10000").await;
    pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "10500", &[(amine, "10000")], &[]).await;
    assert_eq!(credit(&site, sids::GUARDIAN_KARIM).await, 50_000);
    let url = fin(&format!("/payers/{}/refunds/new", sids::GUARDIAN_KARIM));
    assert_eq!(site.get(&url, &finance).await.status, StatusCode::OK);
    let refund = |amount: &'static str, reason: &'static str| [("received_on", "2026-10-04"), ("method", "cash"), ("amount", amount), ("reason", reason)];
    assert_eq!(site.form(&url, &finance, &refund("600", "فائض")).await.status, StatusCode::UNPROCESSABLE_ENTITY, "more than the credit");
    assert_eq!(site.form(&url, &finance, &refund("500", "")).await.status, StatusCode::UNPROCESSABLE_ENTITY, "no reason");
    let r = site.form(&url, &finance, &refund("500", "إرجاع الفائض للأب")).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(credit(&site, sids::GUARDIAN_KARIM).await, 0);

    let original = payments(&site, sids::GUARDIAN_KARIM).await[0].0;
    let r = site.form(&reverse_url(original), &finance, &[("reason", "دفعة مكررة")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);

    let events = audit(&site).await;
    let reasons: Vec<(&str, Option<&str>)> = events
        .iter()
        .filter(|e| e.0 == "tuition.refund.recorded" || e.0 == "tuition.payment.reversed")
        .map(|e| (e.0.as_str(), e.1.as_deref()))
        .collect();
    assert_eq!(reasons, [("tuition.refund.recorded", Some("إرجاع الفائض للأب")), ("tuition.payment.reversed", Some("دفعة مكررة"))]);
    assert!(events.iter().all(|e| e.2.is_some()), "every row names its actor");
}

/// GET a payment form: without a request id it answers one redirect that adds it (FR-018).
async fn open_form(site: &Site, url: &str, cookie: &str) -> Reply {
    let r = site.get(url, cookie).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert!(r.header("location").contains("request="), "{}", r.header("location"));
    site.get(&r.header("location"), cookie).await
}

/// FR-010, FR-015: a refund and a reversal carry a minus, a reversed refund does not, and the money in is
/// not called what was applied to charges.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_account_shows_corrections_with_their_sign() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let karim = sids::GUARDIAN_KARIM;
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, karim, "10000").await;
    pay(&site, &finance, karim, "cash", "4000", &[(amine, "4000")], &[]).await;
    let wrong = payments(&site, karim).await[0].0;
    site.form(&reverse_url(wrong), &finance, &[("reason", "خطأ في المبلغ")]).await;
    pay(&site, &finance, karim, "cash", "3500", &[(amine, "3000")], &[("keep_credit", "1")]).await;
    let refund = [("received_on", "2026-10-04"), ("method", "cash"), ("amount", "200"), ("reason", "إرجاع جزء")];
    let url = fin(&format!("/payers/{karim}/refunds/new"));
    assert_eq!(site.form(&url, &finance, &refund).await.status, StatusCode::SEE_OTHER);

    let page = site.get(&account_url(karim), &finance).await.body;
    let row = |id: Uuid| page.split(&format!("data-testid=\"payment-{id}\"")).nth(1).unwrap().split("data-testid=\"payment-").next().unwrap().to_string();
    let list = payments(&site, karim).await;
    let of = |kind: &str| row(list.iter().find(|p| p.1 == kind).unwrap().0);
    assert!(of("reversal").contains("-4\u{202F}000.00"), "{}", of("reversal"));
    assert!(of("refund").contains("-200.00") && !row(wrong).contains("-4\u{202F}000.00"));
    let totals = page.split("class=\"dv-totals\"").nth(1).unwrap().split("</p>").next().unwrap();
    assert!(totals.contains("المقبوض") && totals.contains("3\u{202F}300.00"), "3,500 - 200: {totals}");
    assert!(page.contains("المدفوع") && page.contains("3\u{202F}000.00"), "applied to charges");

    let paid_back = list.iter().find(|p| p.1 == "refund").unwrap().0;
    site.form(&reverse_url(paid_back), &finance, &[("reason", "إرجاع ملغى")]).await;
    let page = site.get(&account_url(karim), &finance).await.body;
    let last = payments(&site, karim).await.last().unwrap().0;
    let row = page.split(&format!("data-testid=\"payment-{last}\"")).nth(1).unwrap().split("data-testid=\"payment-").next().unwrap();
    assert!(row.contains("200.00") && !row.contains("-200.00"), "money back in");
}
