//! User story 2 of feature 006 over HTTP (T019; quickstart scenario 3; FR-006, FR-007): a payment at
//! the desk, allocated across siblings' charges, with the rest held as credit and allocated later.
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
    let m = member(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        "finance_officer",
        &["tuition"],
    )
    .await;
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
    loc.split("/charges/")
        .nth(1)
        .unwrap()
        .split('?')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// Records a payment through the desk form; `allocations` are (charge, amount typed).
async fn pay(
    site: &Site,
    cookie: &str,
    payer: Uuid,
    method: &str,
    amount: &str,
    allocations: &[(Uuid, &str)],
    extra: &[(&str, &str)],
) -> Reply {
    let names: Vec<String> = allocations
        .iter()
        .map(|(c, _)| format!("alloc_{c}"))
        .collect();
    let mut fields: Vec<(&str, &str)> = vec![
        ("received_on", "2026-10-03"),
        ("method", method),
        ("amount", amount),
    ];
    fields.extend(
        names
            .iter()
            .zip(allocations)
            .map(|(n, (_, a))| (n.as_str(), *a)),
    );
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

// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_partial_payment_leaves_the_rest_outstanding() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(
        &site,
        &finance,
        sids::STUDENT_AMINE,
        sids::GUARDIAN_KARIM,
        "10000",
    )
    .await;

    // The form lists the open charge; "fill" spreads 4,000 DA on it.
    let r = site
        .get(
            &format!("{}?amount=4000", pay_url(sids::GUARDIAN_KARIM)),
            &finance,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(
        r.body.contains(&format!("name=\"alloc_{amine}\"")),
        "the open charge is a line"
    );
    assert!(
        r.body.contains("value=\"4000.00\""),
        "the amount is spread on it"
    );

    let r = pay(
        &site,
        &finance,
        sids::GUARDIAN_KARIM,
        "cash",
        "4000",
        &[(amine, "4000")],
        &[],
    )
    .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    // The redirect also names the receipt just issued (FR-008), for the "print receipt" button.
    assert!(r.header("location").contains(&format!(
        "/payers/{}?notice=payment&receipt=",
        sids::GUARDIAN_KARIM
    )));
    assert_eq!(
        outstanding(&site, amine).await,
        600_000,
        "10,000 − 4,000 = 6,000 DA"
    );

    let page = site.get(&account_url(sids::GUARDIAN_KARIM), &finance).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(
        page.body
            .contains(&format!("data-testid=\"charge-{amine}\""))
    );
    assert!(
        page.body.contains("6\u{202F}000.00"),
        "what is still owed is shown"
    );
    assert_eq!(payments(&site, sids::GUARDIAN_KARIM).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_payment_covers_two_siblings_and_the_rest_is_credit_then_allocated() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    // فاطمة pays ليلى and, as a second payer of أمين, may pay his charge billed to كريم.
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET is_payer = true WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_FATIMA, &sids::STUDENT_AMINE],
        )
        .await
        .unwrap();
    let amine = charge(
        &site,
        &finance,
        sids::STUDENT_AMINE,
        sids::GUARDIAN_KARIM,
        "10000",
    )
    .await;
    let leila = charge(
        &site,
        &finance,
        sids::STUDENT_LEILA,
        sids::GUARDIAN_FATIMA,
        "8000",
    )
    .await;

    let form = site.get(&pay_url(sids::GUARDIAN_FATIMA), &finance).await;
    assert!(
        form.body.contains(&format!("alloc_{amine}"))
            && form.body.contains(&format!("alloc_{leila}")),
        "both siblings are lines"
    );

    let r = pay(
        &site,
        &finance,
        sids::GUARDIAN_FATIMA,
        "transfer",
        "15000",
        &[(leila, "8000"), (amine, "4000")],
        &[("reference", "VIR-2026-118")],
    )
    .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(
        (
            outstanding(&site, leila).await,
            outstanding(&site, amine).await
        ),
        (0, 600_000)
    );
    assert_eq!(
        credit(&site, sids::GUARDIAN_FATIMA).await,
        300_000,
        "the 3,000 DA left is credit"
    );
    let page = site
        .get(&account_url(sids::GUARDIAN_FATIMA), &finance)
        .await;
    assert!(
        page.body.contains("data-testid=\"allocate-form\""),
        "credit can be allocated"
    );

    // Allocating more than the credit is refused; the credit then goes to أمين.
    let r = site
        .form(
            &fin(&format!("/payers/{}/allocations", sids::GUARDIAN_FATIMA)),
            &finance,
            &[(&format!("alloc_{amine}"), "3500")],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    let r = site
        .form(
            &fin(&format!("/payers/{}/allocations", sids::GUARDIAN_FATIMA)),
            &finance,
            &[(&format!("alloc_{amine}"), "3000")],
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(
        (
            outstanding(&site, amine).await,
            credit(&site, sids::GUARDIAN_FATIMA).await
        ),
        (300_000, 0)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_overpayment_becomes_credit_never_a_negative_charge() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(
        &site,
        &finance,
        sids::STUDENT_AMINE,
        sids::GUARDIAN_KARIM,
        "10000",
    )
    .await;
    let r = pay(
        &site,
        &finance,
        sids::GUARDIAN_KARIM,
        "cash",
        "12000",
        &[(amine, "12000")],
        &[],
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "allocating past what is owed is refused"
    );
    assert!(
        payments(&site, sids::GUARDIAN_KARIM).await.is_empty(),
        "nothing is written"
    );
    let r = pay(
        &site,
        &finance,
        sids::GUARDIAN_KARIM,
        "cash",
        "12000",
        &[(amine, "10000")],
        &[],
    )
    .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(
        (
            outstanding(&site, amine).await,
            credit(&site, sids::GUARDIAN_KARIM).await
        ),
        (0, 200_000)
    );
    let page = site.get(&account_url(sids::GUARDIAN_KARIM), &finance).await;
    assert!(page.body.contains(&format!(
        "data-testid=\"charge-{amine}\" data-state=\"paid\""
    )));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_payers_account_never_lists_another_payers_charges() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let amine = charge(
        &site,
        &finance,
        sids::STUDENT_AMINE,
        sids::GUARDIAN_KARIM,
        "10000",
    )
    .await;
    let leila = charge(
        &site,
        &finance,
        sids::STUDENT_LEILA,
        sids::GUARDIAN_FATIMA,
        "8000",
    )
    .await;
    let page = site.get(&account_url(sids::GUARDIAN_KARIM), &finance).await;
    assert!(
        page.body.contains(&format!("charge-{amine}")) && !page.body.contains(&leila.to_string())
    );
    let form = site.get(&pay_url(sids::GUARDIAN_KARIM), &finance).await;
    assert!(
        !form.body.contains(&leila.to_string()),
        "كريم is no payer of ليلى"
    );
    // A forged line for ليلى's charge is refused.
    let r = pay(
        &site,
        &finance,
        sids::GUARDIAN_KARIM,
        "cash",
        "1000",
        &[(leila, "1000")],
        &[],
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(outstanding(&site, leila).await, 800_000);
    // An unknown payer is not found; a teacher reaches no account.
    assert_eq!(
        site.get(&account_url(new_id()), &finance).await.status,
        StatusCode::NOT_FOUND
    );
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let r = site
        .get(
            &format!(
                "/s/sidr/teacher/finance/tuition/payers/{}",
                sids::GUARDIAN_KARIM
            ),
            &teacher,
        )
        .await;
    assert!(
        r.status == StatusCode::FORBIDDEN || r.status == StatusCode::NOT_FOUND,
        "{}",
        r.status
    );
}
