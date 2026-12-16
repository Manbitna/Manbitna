//! The tuition JSON API (006 T034; contracts/openapi.yaml): every operation, its status code and
//! required fields, integer amounts, and who is refused.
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

use serde_json::json;

/// The object has every field, and every field holding money is an integer.
fn shape(v: &Value, required: &[&str]) {
    for key in required {
        assert!(v.get(*key).is_some(), "{key} missing in {v}");
    }
    for (key, value) in v.as_object().unwrap() {
        if [
            "amount",
            "adjustedAmount",
            "paidAmount",
            "outstanding",
            "overdueAmount",
            "overdue",
            "credit",
            "charged",
            "paid",
            "unapplied",
            "total",
            "approvalLimit",
            "collectedThisMonth",
        ]
        .contains(&key.as_str())
        {
            assert!(value.is_i64(), "{key} is not an integer in {v}");
        }
    }
}

const ROW: &[&str] = &[
    "id",
    "studentId",
    "studentName",
    "payerId",
    "payerName",
    "description",
    "adjustedAmount",
    "paidAmount",
    "outstanding",
    "overdueAmount",
    "status",
];
const PAYMENT: &[&str] = &[
    "id",
    "kind",
    "payerId",
    "receivedOn",
    "method",
    "amount",
    "unapplied",
    "receiptId",
    "receiptNumber",
];
const RECEIPT: &[&str] = &[
    "id",
    "number",
    "paymentId",
    "issuedAt",
    "receivedOn",
    "method",
    "payerName",
    "amount",
    "creditAmount",
    "lines",
    "school",
    "backfilled",
];
const ACCOUNT: &[&str] = &[
    "payerId",
    "payerName",
    "charged",
    "paid",
    "outstanding",
    "overdue",
    "credit",
    "charges",
    "payments",
];

fn url(membership: Uuid, path: &str) -> String {
    format!("/api/v1/m/{membership}{path}")
}

struct Finance {
    membership: Uuid,
    token: String,
}

async fn finance(site: &Site) -> Finance {
    let membership = member(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        "finance_officer",
        &["tuition"],
    )
    .await;
    Finance {
        membership,
        token: site.token_for(membership).await,
    }
}

impl Finance {
    async fn call(&self, site: &Site, method: Method, path: &str, body: Option<Value>) -> Reply {
        site.api(
            method,
            &url(self.membership, &format!("/tuition{path}")),
            &self.token,
            body,
        )
        .await
    }
    async fn ok(&self, site: &Site, method: Method, path: &str, body: Option<Value>) -> Value {
        let expected = if method == Method::POST {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        };
        let r = self.call(site, method, path, body).await;
        assert_eq!(r.status, expected, "{path}: {}", r.body);
        r.json()
    }
}

fn new_charge(student: Uuid, payer: Uuid, amount: i64) -> Value {
    json!({"studentId": student, "payerId": payer, "kind": "tuition", "description": "رسوم", "periodMonth": "2026-10-01", "amount": amount, "dueOn": "2026-10-05"})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_finance_operation_answers_as_the_contract_says() {
    let Some(site) = site().await else { return };
    let f = finance(&site).await;
    let (karim, amine) = (sids::GUARDIAN_KARIM, sids::STUDENT_AMINE);

    let charge = f
        .ok(
            &site,
            Method::POST,
            "/charges",
            Some(new_charge(amine, karim, 1_000_000)),
        )
        .await;
    shape(&charge, ROW);
    let id = charge["id"].as_str().unwrap().to_string();
    shape(
        &f.ok(&site, Method::GET, &format!("/charges/{id}"), None)
            .await,
        ROW,
    );

    let list = f
        .ok(
            &site,
            Method::GET,
            &format!("/charges?payerId={karim}&status=overdue&month=2026-10-17"),
            None,
        )
        .await;
    assert_eq!(list["items"].as_array().unwrap().len(), 1, "{list}");
    shape(&list["items"][0], ROW);
    assert_eq!(list["nextCursor"], Value::Null);
    let summary = f.ok(&site, Method::GET, "/summary", None).await;
    shape(
        &summary,
        &[
            "outstanding",
            "overdue",
            "collectedThisMonth",
            "overdueCharges",
            "overduePayers",
        ],
    );
    assert_eq!(summary["overdue"], 1_000_000);

    // Payment, allocation of the rest, reversal, replacement-free refund.
    let payment = f
        .ok(&site, Method::POST, "/payments", Some(json!({"payerId": karim, "receivedOn": "2026-10-03", "method": "cash", "amount": 600_000, "allocations": [{"chargeId": id, "amount": 400_000}]})))
        .await;
    shape(&payment, PAYMENT);
    assert_eq!(payment["unapplied"], 200_000);
    let pid = payment["id"].as_str().unwrap().to_string();
    let allocated = f
        .ok(
            &site,
            Method::POST,
            &format!("/payments/{pid}/allocations"),
            Some(json!([{"chargeId": id, "amount": 100_000}])),
        )
        .await;
    assert_eq!(allocated["unapplied"], 100_000);
    let refund = f.ok(&site, Method::POST, "/refunds", Some(json!({"payerId": karim, "amount": 100_000, "method": "cash", "paidOn": "2026-10-04", "reason": "استرجاع"}))).await;
    shape(&refund, PAYMENT);

    let account = f
        .ok(&site, Method::GET, &format!("/payers/{karim}"), None)
        .await;
    shape(&account, ACCOUNT);
    assert_eq!(
        (account["outstanding"].as_i64(), account["credit"].as_i64()),
        (Some(500_000), Some(0)),
        "{account}"
    );

    let recon = f
        .ok(
            &site,
            Method::GET,
            "/reconciliation?from=2026-10-01&to=2026-10-31",
            None,
        )
        .await;
    assert_eq!(recon["cash"]["total"], 500_000, "{recon}");
    assert_eq!(recon["transfer"]["total"], 0);
    shape(
        &recon["cash"]["payments"][0],
        &[
            "id",
            "kind",
            "payerId",
            "payerName",
            "receivedOn",
            "method",
            "amount",
        ],
    );

    let spare = f.ok(&site, Method::POST, "/payments", Some(json!({"payerId": karim, "receivedOn": "2026-10-03", "method": "transfer", "amount": 5_000}))).await;
    let spare = spare["id"].as_str().unwrap().to_string();
    let reversal = f
        .ok(
            &site,
            Method::POST,
            &format!("/payments/{spare}/reversal"),
            Some(json!({"reason": "مكرر"})),
        )
        .await;
    assert_eq!(reversal["kind"], "reversal");
    let again = f
        .call(
            &site,
            Method::POST,
            &format!("/payments/{spare}/reversal"),
            Some(json!({"reason": "مكرر"})),
        )
        .await;
    assert_eq!(
        (again.status, again.json()["code"].as_str()),
        (StatusCode::CONFLICT, Some("already_reversed")),
        "{}",
        again.body
    );

    // The finance officer's limit is zero until set; they may set it.
    let discount = json!({"kind": "discount", "amount": 100_000, "reason": "خصم الإخوة"});
    let above = f
        .call(
            &site,
            Method::POST,
            &format!("/charges/{id}/adjustments"),
            Some(discount.clone()),
        )
        .await;
    assert_eq!(
        above.json()["code"],
        "above_approval_limit",
        "{}",
        above.body
    );
    let r = f
        .call(
            &site,
            Method::PUT,
            "/settings",
            Some(json!({"approvalLimit": 200_000})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        f.ok(&site, Method::GET, "/settings", None).await["approvalLimit"],
        200_000
    );
    let adjusted = f
        .ok(
            &site,
            Method::POST,
            &format!("/charges/{id}/adjustments"),
            Some(discount),
        )
        .await;
    assert_eq!(adjusted["adjustedAmount"], 900_000);

    // Fee schedule, preview, post, archive.
    let programme: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT id FROM programmes WHERE school_id = $1 AND enabled LIMIT 1",
            &[&ids::SIDR],
        )
        .await
        .unwrap()
        .get(0);
    let schedule = f
        .ok(
            &site,
            Method::POST,
            "/fee-schedules",
            Some(json!({"name": "شهري", "amount": 300_000, "dueDay": 5, "programmeId": programme})),
        )
        .await;
    shape(&schedule, &["id", "name", "amount", "dueDay"]);
    let sid = schedule["id"].as_str().unwrap().to_string();
    assert_eq!(
        f.ok(&site, Method::GET, "/fee-schedules", None)
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let preview = f
        .ok(
            &site,
            Method::GET,
            &format!("/generations/preview?scheduleId={sid}&month=2026-11-01"),
            None,
        )
        .await;
    let hash = preview["hash"].as_str().unwrap();
    let stale = f
        .call(
            &site,
            Method::POST,
            "/generations",
            Some(json!({"scheduleId": sid, "month": "2026-11-01", "hash": "x"})),
        )
        .await;
    assert_eq!(stale.json()["code"], "preview_changed", "{}", stale.body);
    if !preview["rows"].as_array().unwrap().is_empty() {
        assert!(
            f.ok(
                &site,
                Method::POST,
                "/generations",
                Some(json!({"scheduleId": sid, "month": "2026-11-01", "hash": hash}))
            )
            .await["posted"]
                .is_i64()
        );
    }
    let archived = f
        .call(
            &site,
            Method::POST,
            &format!("/fee-schedules/{sid}/archive"),
            None,
        )
        .await;
    assert_eq!(archived.status, StatusCode::NO_CONTENT, "{}", archived.body);

    // Bad input is a 422, never a 500.
    for (path, body) in [
        ("/charges", json!({"studentId": "x"})),
        (
            "/payments",
            json!({"payerId": karim, "receivedOn": "2999-01-01", "method": "cash", "amount": 1}),
        ),
        (
            "/payments",
            json!({"payerId": karim, "receivedOn": "2026-10-03", "method": "cheque", "amount": 1}),
        ),
        (
            "/fee-schedules",
            json!({"name": "x", "amount": 1, "dueDay": 5, "programmeId": Uuid::nil()}),
        ),
    ] {
        let r = f.call(&site, Method::POST, path, Some(body)).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{path}: {}",
            r.body
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_roles_are_refused_and_a_guardian_reads_only_their_own() {
    let Some(site) = site().await else { return };
    let f = finance(&site).await;
    let (karim, fatima) = (sids::GUARDIAN_KARIM, sids::GUARDIAN_FATIMA);
    let amine = f
        .ok(
            &site,
            Method::POST,
            "/charges",
            Some(new_charge(sids::STUDENT_AMINE, karim, 1_000)),
        )
        .await["id"]
        .clone();
    f.ok(
        &site,
        Method::POST,
        "/charges",
        Some(new_charge(sids::STUDENT_LEILA, fatima, 2_000)),
    )
    .await;

    // A teacher, a guardian and a finance officer without the grant: 403 on every kind of call.
    let ungranted = member(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        "finance_officer",
        &[],
    )
    .await;
    for m in [
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
        sids::MEMBERSHIP_SIDR_KARIM,
        ungranted,
    ] {
        let token = site.token_for(m).await;
        for (method, path) in [
            (Method::GET, "/summary"),
            (Method::GET, "/charges"),
            (Method::GET, "/reconciliation?from=2026-10-01&to=2026-10-31"),
            (Method::GET, "/settings"),
        ] {
            let r = site
                .api(method, &url(m, &format!("/tuition{path}")), &token, None)
                .await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}: {}", r.body);
        }
        let r = site
            .api(
                Method::POST,
                &url(m, "/tuition/charges"),
                &token,
                Some(new_charge(sids::STUDENT_AMINE, karim, 1)),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    }
    let unknown = f
        .call(
            &site,
            Method::GET,
            &format!("/charges/{}", Uuid::nil()),
            None,
        )
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{}", unknown.body);

    // The statement: own charges only; the child's charges: only with a link that may see money.
    let k = site.token_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let mine = site
        .api(
            Method::GET,
            &url(sids::MEMBERSHIP_SIDR_KARIM, "/statement"),
            &k,
            None,
        )
        .await;
    assert_eq!(mine.status, StatusCode::OK, "{}", mine.body);
    shape(&mine.json(), ACCOUNT);
    assert_eq!(mine.json()["charges"].as_array().unwrap().len(), 1);
    assert_eq!(mine.json()["charges"][0]["id"], amine);
    let fa = site.token_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let child = url(
        sids::MEMBERSHIP_SIDR_FATIMA,
        &format!("/children/{}/charges", sids::STUDENT_AMINE),
    );
    assert_eq!(
        site.api(Method::GET, &child, &fa, None).await.status,
        StatusCode::FORBIDDEN
    );
    site.db
        .owner
        .execute("UPDATE guardian_links SET can_see_charges = true WHERE guardian_id = $1 AND student_id = $2", &[&fatima, &sids::STUDENT_AMINE])
        .await
        .unwrap();
    let seen = site.api(Method::GET, &child, &fa, None).await;
    assert_eq!(seen.status, StatusCode::OK, "{}", seen.body);
    assert_eq!(seen.json()[0]["id"], amine);
    assert_eq!(
        (&seen.json()[0]["payerId"], &seen.json()[0]["payerName"]),
        (&Value::Null, &Value::Null),
        "the other payer is not named"
    );
    // A director has no statement.
    let d = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(
        site.api(
            Method::GET,
            &url(ids::MEMBERSHIP_SIDR_DIRECTOR, "/statement"),
            &d,
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_receipt_is_data_for_finance_and_for_its_payer_only() {
    let Some(site) = site().await else { return };
    let f = finance(&site).await;
    let (karim, amine) = (sids::GUARDIAN_KARIM, sids::STUDENT_AMINE);
    let charge = f
        .ok(
            &site,
            Method::POST,
            "/charges",
            Some(new_charge(amine, karim, 850_000)),
        )
        .await;
    let payment = f
        .ok(&site, Method::POST, "/payments", Some(json!({"payerId": karim, "receivedOn": "2026-10-03", "method": "cash", "amount": 850_000, "allocations": [{"chargeId": charge["id"], "amount": 850_000}]})))
        .await;
    shape(&payment, PAYMENT);
    assert_eq!(payment["receiptNumber"], 1, "{payment}");
    let rid = payment["receiptId"].as_str().unwrap().to_string();

    let r = f
        .ok(&site, Method::GET, &format!("/receipts/{rid}"), None)
        .await;
    shape(&r, RECEIPT);
    assert_eq!(r["amount"], 850_000);
    assert_eq!(r["amountInWords"], "ثمانية آلاف وخمسمائة دينار جزائري");
    assert_eq!(r["lines"].as_array().unwrap().len(), 1);
    assert_eq!(r["lines"][0]["periodMonth"], "2026-10-01");
    assert_eq!(r["reversal"], Value::Null);
    assert_eq!(r["school"]["currency"], "DZD");

    // The payer reads it (and it is audited); the other parent and an unknown id get a 404.
    let karim_token = site.token_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let own = site
        .api(
            Method::GET,
            &url(
                sids::MEMBERSHIP_SIDR_KARIM,
                &format!("/tuition/receipts/{rid}"),
            ),
            &karim_token,
            None,
        )
        .await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    let fatima_token = site.token_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let other = site
        .api(
            Method::GET,
            &url(
                sids::MEMBERSHIP_SIDR_FATIMA,
                &format!("/tuition/receipts/{rid}"),
            ),
            &fatima_token,
            None,
        )
        .await;
    assert_eq!(other.status, StatusCode::NOT_FOUND, "{}", other.body);
    let missing = f
        .call(&site, Method::GET, &format!("/receipts/{}", new_id()), None)
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    // A teacher is refused.
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let t = site
        .api(
            Method::GET,
            &url(
                ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
                &format!("/tuition/receipts/{rid}"),
            ),
            &teacher,
            None,
        )
        .await;
    assert_eq!(t.status, StatusCode::FORBIDDEN, "{}", t.body);
}
