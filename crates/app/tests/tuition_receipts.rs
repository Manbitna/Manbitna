//! Receipts milestone of feature 006 over HTTP (quickstart scenarios 10-13; FR-008, FR-009): the receipt
//! page, the print that records the original, and who may open it.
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

// ---------------------------------------------------------------------------------------------


/// The receipt id of the payer's only payment (owner view).
async fn receipt_of(site: &Site, payer: Uuid) -> Uuid {
    site.db.owner.query_one("SELECT r.id FROM receipts r JOIN payments p ON p.id = r.payment_id WHERE p.payer_guardian_id = $1", &[&payer]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_payment_issues_a_receipt_the_desk_prints_once_as_the_original() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "8500").await;
    let r = pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "8500", &[(amine, "8500")], &[]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let receipt = receipt_of(&site, sids::GUARDIAN_KARIM).await;
    assert!(r.header("location").contains(&format!("receipt={receipt}")), "the redirect names the new receipt");

    // The account lists the number, linking to the receipt, and offers to print the new one.
    let page = site.get(&r.header("location"), &finance).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(&format!("/receipts/{receipt}")), "the payment links its receipt");
    assert!(page.body.contains("data-testid=\"print-new-receipt\""));

    // Viewing records no print and carries no copy badge.
    let url = fin(&format!("/receipts/{receipt}"));
    let prints = site.count("receipt_prints").await;
    let view = site.get(&url, &finance).await;
    assert_eq!(view.status, StatusCode::OK, "{}", view.body);
    assert!(view.body.contains("data-testid=\"receipt\"") && !view.body.contains("data-testid=\"receipt-mark\""));
    assert!(view.body.contains("حقوق التمدرس لشهر") && view.body.contains("أكتوبر 2026"), "{}", view.body);
    assert!(view.body.contains("ثمانية آلاف وخمسمائة دينار جزائري"));
    assert_eq!(site.count("receipt_prints").await, prints, "a view records no print");
    let before = prints;

    // Desk print records the print in receipt_prints and answers the PDF: the guardian's sheet and the school's copy (045).
    let first = site.form(&format!("{url}/print"), &finance, &[]).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert!(first.body.starts_with("%PDF"), "{}", first.body);
    assert_eq!(first.body.matches("<article class=\"rc\">").count(), 2);
    assert!(first.body.contains("نسخة للمدرسة") && first.body.contains("ثمانية آلاف وخمسمائة دينار جزائري"));
    let second = site.form(&format!("{url}/print"), &finance, &[]).await;
    assert!(second.body.starts_with("%PDF"), "{}", second.body);
    assert_eq!(site.count("receipt_prints").await, before + 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reversed_payment_shows_its_mark_and_the_receipt_is_not_open_to_others() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "5000").await;
    let r = pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "5000", &[(amine, "5000")], &[]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let receipt = receipt_of(&site, sids::GUARDIAN_KARIM).await;
    let payment = payments(&site, sids::GUARDIAN_KARIM).await[0].0;
    let rev = site.form(&fin(&format!("/payments/{payment}/reverse")), &finance, &[("reason", "خطأ في المبلغ")]).await;
    assert!(rev.status == StatusCode::SEE_OTHER || rev.status == StatusCode::OK, "{}", rev.body);

    let view = site.get(&fin(&format!("/receipts/{receipt}")), &finance).await;
    assert_eq!(view.status, StatusCode::OK, "{}", view.body);
    assert!(view.body.contains("ملغى"), "a reversed payment's receipt carries the mark");

    // An unknown receipt is a 404, and a teacher gets no receipt page.
    let none = site.get(&fin(&format!("/receipts/{}", new_id())), &finance).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    let teacher = site.member("teacher", "t-receipt@example.test").await;
    let cookie = site.cookie_for(teacher).await;
    let r = site.get(&format!("/s/sidr/teacher/finance/tuition/receipts/{receipt}"), &cookie).await;
    assert!(r.status == StatusCode::FORBIDDEN || r.status == StatusCode::NOT_FOUND, "{}", r.status);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_payer_opens_a_receipt_from_the_statement_and_the_open_is_audited() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "8500").await;
    let r = pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "8500", &[(amine, "8500")], &[]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let receipt = receipt_of(&site, sids::GUARDIAN_KARIM).await;
    let url = format!("/s/sidr/guardian/statement/receipts/{receipt}");

    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let statement = site.get("/s/sidr/guardian/statement?view=paid", &karim).await;
    assert!(statement.body.contains(&url), "the payment links its receipt: {}", statement.body);
    let before: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'tuition.receipt.downloaded'", &[]).await.unwrap().get(0);
    let page = site.get(&url, &karim).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("data-testid=\"receipt\"") && !page.body.contains("data-testid=\"receipt-mark\""));
    assert!(!page.body.contains("/print\""), "no desk print form for a guardian");
    let after: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'tuition.receipt.downloaded'", &[]).await.unwrap().get(0);
    assert_eq!(after, before + 1);
    let pdf = site.get(&format!("{url}/pdf"), &karim).await;
    assert_eq!(pdf.status, StatusCode::OK, "{}", pdf.body);
    assert_eq!(pdf.body.matches("<article class=\"rc\">").count(), 1, "a guardian gets one copy");

    // The other parent, even with "can see charges", gets nothing.
    site.db
        .owner
        .execute("UPDATE guardian_links SET can_see_charges = true WHERE guardian_id = $1 AND student_id = $2", &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE])
        .await
        .unwrap();
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(site.get(&url, &fatima).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn legal_identifiers_are_set_by_the_director_and_frozen_on_issued_receipts() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let finance = finance_officer(&site).await;
    let settings = "/s/sidr/director/admin/settings/tuition/legal";
    let ok = site.form(settings, &director, &[("legal_label_0", "الرقم الجبائي"), ("legal_value_0", "000123456789012")]).await;
    assert_eq!(ok.status, StatusCode::SEE_OTHER, "{}", ok.body);
    // A label without a value is refused.
    let bad = site.form(settings, &director, &[("legal_label_0", "الرقم الجبائي"), ("legal_value_0", "")]).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", bad.body);

    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "8500").await;
    pay(&site, &finance, sids::GUARDIAN_KARIM, "cash", "8500", &[(amine, "8500")], &[]).await;
    let receipt = receipt_of(&site, sids::GUARDIAN_KARIM).await;
    let frozen: serde_json::Value = site
        .db
        .owner
        .query_one("SELECT identity->'legal_identifiers' FROM receipts WHERE id = $1", &[&receipt])
        .await
        .unwrap()
        .get(0);
    assert_eq!(frozen, serde_json::json!([{"label": "الرقم الجبائي", "value": "000123456789012"}]));

    // Changing it later leaves the issued receipt's frozen snapshot as it was.
    site.form(settings, &director, &[("legal_label_0", "السجل التجاري"), ("legal_value_0", "99")]).await;
    let again: serde_json::Value = site
        .db
        .owner
        .query_one("SELECT identity->'legal_identifiers' FROM receipts WHERE id = $1", &[&receipt])
        .await
        .unwrap()
        .get(0);
    assert_eq!(again, frozen);
}

/// FR-008, FR-012: a payment for two children has two receipts, and one link opens both.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_two_child_payment_opens_every_receipt_for_its_payer_only() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let fatima = sids::GUARDIAN_FATIMA;
    site.db.owner.execute("UPDATE guardian_links SET is_payer = true WHERE guardian_id = $1 AND student_id = $2", &[&fatima, &sids::STUDENT_AMINE]).await.unwrap();
    let amine = charge(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "3000").await;
    let leila = charge(&site, &finance, sids::STUDENT_LEILA, fatima, "4000").await;
    let r = pay(&site, &finance, fatima, "cash", "7000", &[(amine, "3000"), (leila, "4000")], &[]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let rows = site.db.owner.query("SELECT id, lpad(number::text, 4, '0') FROM receipts ORDER BY number", &[]).await.unwrap();
    assert_eq!(rows.len(), 2);
    let (first, numbers): (Uuid, Vec<String>) = (rows[0].get(0), rows.iter().map(|r| r.get(1)).collect());
    let downloads = || async { site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'tuition.receipt.downloaded'", &[]).await.unwrap().get::<_, i64>(0) };

    let account = site.get(&account_url(fatima), &finance).await.body;
    assert!(account.contains(&format!("/receipts/{first}?all=1")), "the desk opens the whole payment");
    let desk = site.get(&fin(&format!("/receipts/{first}?all=1")), &finance).await.body;
    assert!(desk.contains("data-testid=\"receipt-two-copies\""));

    let mother = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let url = format!("/s/sidr/guardian/statement/receipts/{first}");
    let page = site.get(&url, &mother).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let pdf = site.get(&format!("{url}/pdf"), &mother).await;
    assert_eq!(pdf.status, StatusCode::OK, "{}", pdf.body);
    for n in &numbers {
        assert!(page.body.contains(n.as_str()) && pdf.body.contains(n.as_str()), "{n}");
    }
    assert_eq!(pdf.body.matches("<article class=\"rc\">").count(), 2);
    assert!(pdf.body.contains("viewBox=\"7 13 50 45\""), "the print draws the mark of the screen");
    assert_eq!(downloads().await, 4, "each receipt read is audited, on the page and in the file");
    assert!(!page.body.contains("receipt-two-copies"), "a guardian prints one copy");

    let father = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    assert_eq!(site.get(&url, &father).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get(&format!("{url}/pdf"), &father).await.status, StatusCode::NOT_FOUND);
    assert_eq!(downloads().await, 4);
}
