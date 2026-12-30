//! User story 5 of feature 006 over HTTP (T024; quickstart scenarios 5 and 6; FR-014, FR-015): who has
//! not paid, filtered and by student, cash against transfers, and the same figures on the home.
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

// ---------------------------------------------------------------------------------------------

fn today_str(site_today: chrono::NaiveDate) -> String {
    site_today.format("%Y-%m-%d").to_string()
}

async fn school_today(site: &Site) -> chrono::NaiveDate {
    site.db
        .owner
        .query_one("SELECT (now() AT TIME ZONE timezone)::date FROM schools WHERE id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0)
}

/// A charge due on `due`, billed to `payer`.
async fn due(site: &Site, cookie: &str, student: Uuid, payer: Uuid, amount: &str, month: &str, due: &str) -> Uuid {
    let r = site
        .form(
            &fin("/charges/new"),
            cookie,
            &[("student", &student.to_string()), ("payer", &payer.to_string()), ("kind", "tuition"), ("description", "رسوم"), ("month", month), ("amount", amount), ("due_on", due)],
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    r.header("location").split("/charges/").nth(1).unwrap().split('?').next().unwrap().parse().unwrap()
}

/// The distinct test ids starting with `prefix` (a table renders each row for wide and narrow screens).
fn testids(body: &str, prefix: &str) -> std::collections::BTreeSet<String> {
    body.split(&format!("data-testid=\"{prefix}")).skip(1).filter_map(|s| s.split('"').next()).map(str::to_string).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_follow_up_opens_on_overdue_with_filters_and_a_by_student_view() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let today = school_today(&site).await;
    let past = today_str(today - chrono::Duration::days(20));
    let future = today_str(today + chrono::Duration::days(20));
    let month = past[..7].to_string();
    let late_amine = due(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "10000", &month, &past).await;
    let later_amine = due(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "5000", &future[..7], &future).await;
    let late_leila = due(&site, &finance, sids::STUDENT_LEILA, sids::GUARDIAN_FATIMA, "8000", &month, &past).await;
    let has = |body: &str, id: Uuid| body.contains(&format!("name=\"id\" value=\"{id}\""));

    let page = site.get(&fin(""), &finance).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(has(&page.body, late_amine) && has(&page.body, late_leila) && !has(&page.body, later_amine), "opens on overdue");
    assert!(page.body.contains(&format!("/payers/{}", sids::GUARDIAN_KARIM)), "each row links its payer");
    assert!(page.body.contains("18\u{202F}000.00"), "10,000 + 8,000 overdue");

    let all = site.get(&fin("?status=all"), &finance).await;
    assert!(has(&all.body, later_amine) && has(&all.body, late_amine));
    let month_only = site.get(&fin(&format!("?status=all&month={}", &future[..7])), &finance).await;
    assert!(has(&month_only.body, later_amine) && !has(&month_only.body, late_leila));

    // An Arabic name, typed without diacritics, finds the payer.
    let karim_name: String = site
        .db
        .owner
        .query_one("SELECT p.name_ar FROM guardians g JOIN persons p ON p.id = g.person_id WHERE g.id = $1", &[&sids::GUARDIAN_KARIM])
        .await
        .unwrap()
        .get(0);
    let first = karim_name.split_whitespace().next().unwrap();
    let found = site.get(&fin(&format!("?status=all&q={}", urlencode(first))), &finance).await;
    assert!(has(&found.body, late_amine) && !has(&found.body, late_leila), "{karim_name}");

    // By student: أمين's two charges are one row.
    let by = site.get(&fin("?status=all&by=student"), &finance).await;
    assert_eq!(by.body.matches(&format!("name=\"id\" value=\"{}\"", sids::STUDENT_AMINE)).count(), 1);
    assert!(by.body.contains("15\u{202F}000.00"));

    // A teacher sees none of it.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let r = site.get("/s/sidr/teacher/finance/tuition", &teacher).await;
    assert!(r.status == StatusCode::FORBIDDEN || r.status == StatusCode::NOT_FOUND, "{}", r.status);
}

fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cash_and_transfers_reconcile_with_the_reversal_negative_and_the_home_agrees() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let today = school_today(&site).await;
    let yesterday = today_str(today - chrono::Duration::days(1));
    let past = today_str(today - chrono::Duration::days(20));
    let late = due(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "10000", &past[..7], &past).await;

    // Five cash payments and two transfers over two days, then one cash payment reversed today.
    let t = today_str(today);
    for (on, method, amount) in [
        (&yesterday, "cash", "100"),
        (&yesterday, "cash", "200"),
        (&yesterday, "transfer", "1000"),
        (&t, "cash", "300"),
        (&t, "cash", "400"),
        (&t, "cash", "500"),
        (&t, "transfer", "2000"),
    ] {
        let r = site.form(&pay_url(sids::GUARDIAN_KARIM), &finance, &[("received_on", on), ("method", method), ("amount", amount), ("keep_credit", "1")]).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    }
    let first_cash: Uuid = site
        .db
        .owner
        .query_one("SELECT id FROM payments WHERE amount = 10000 AND method = 'cash'", &[])
        .await
        .unwrap()
        .get(0);
    let r = site.form(&fin(&format!("/payments/{first_cash}/reverse")), &finance, &[("reason", "دفعة مسجلة خطأ")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);

    // Today: cash 300 + 400 + 500 − 100 (the reversal, today) = 1,100; transfers 2,000.
    let page = site.get(&fin("/reconciliation"), &finance).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("1\u{202F}100.00") && page.body.contains("2\u{202F}000.00"), "{}", page.body);
    // Both days: cash 100+200+300+400+500−100 = 1,400; transfers 3,000.
    let both = site.get(&fin(&format!("/reconciliation?from={yesterday}&to={t}")), &finance).await;
    assert!(both.body.contains("1\u{202F}400.00") && both.body.contains("3\u{202F}000.00"));
    assert_eq!(testids(&both.body, "recon-").into_iter().filter(|id| id != "range").count(), 8, "seven payments and the reversal");

    // The home shows the follow-up's figures: 10,000 overdue.
    let list = site.get(&fin(""), &finance).await;
    let home = site.get("/s/sidr/finance_officer/", &finance).await;
    assert_eq!(home.status, StatusCode::OK, "{}", home.body);
    assert!(home.body.contains("data-block=\"tuition\""));
    // Collected this month: yesterday's 1,300 counts only when yesterday is in this month.
    use chrono::Datelike;
    let collected = if (today - chrono::Duration::days(1)).month() == today.month() { "4\u{202F}400.00" } else { "3\u{202F}100.00" };
    assert!(list.body.contains("10\u{202F}000.00"));
    for figure in ["10\u{202F}000.00", collected] {
        assert!(home.body.contains(figure), "{figure}");
    }
    assert!(home.body.contains("data-testid=\"home-recent\""));
    let _ = late;
}

/// FR-014: a paid row shows what was paid; one row per family with its overdue months; the number only
/// with the contact permission; the draft only fills a field.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overdue_families_are_one_row_each_with_a_way_to_reach_them() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let contact = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition", "contact_visibility"]).await;
    let contact = site.cookie_for(contact).await;
    let karim = sids::GUARDIAN_KARIM;
    let first = due(&site, &finance, sids::STUDENT_AMINE, karim, "3000", "2026-09", "2026-09-05").await;
    due(&site, &finance, sids::STUDENT_AMINE, karim, "4000", "2026-10", "2026-10-05").await;
    due(&site, &finance, sids::STUDENT_LEILA, sids::GUARDIAN_FATIMA, "8000", "2026-10", "2026-10-05").await;
    let phone: String = site
        .db
        .owner
        .query_one("SELECT n.number_e164 FROM contact_numbers n JOIN guardians g ON g.person_id = n.person_id WHERE g.id = $1 AND n.ends_on IS NULL", &[&karim])
        .await
        .unwrap()
        .get(0);

    let page = site.get(&fin("?by=family"), &finance).await.body;
    assert_eq!(page.matches(&format!("name=\"id\" value=\"{karim}\"")).count(), 1, "one row per payer: {page}");
    assert!(page.contains("7\u{202F}000.00"), "3,000 + 4,000");
    let words = urlencode("سبتمبر 2026، أكتوبر 2026").replace("%20", "+");
    assert!(page.contains("&#38;draft=") && page.contains(&words), "the draft names the months");
    assert!(!page.contains(&phone) && !page.contains("tel:"), "no number without the grant");
    let seen = site.get(&fin("?by=family"), &contact).await.body;
    assert!(seen.contains(&format!("tel:{phone}")));
    let print = site.form(&fin("/print"), &contact, &[("by", "family")]).await.body;
    assert!(print.contains("الأشهر") && print.contains("15\u{202F}000.00"), "{print}");
    // A child's name finds the whole family.
    let found = site.get(&fin(&format!("?by=family&q={}", urlencode("أمين"))), &finance).await.body;
    assert!(found.contains(&format!("value=\"{karim}\"")) && !found.contains(&format!("value=\"{}\"", sids::GUARDIAN_FATIMA)), "{found}");

    // The charge offers the same, and nothing was sent.
    let charge = site.get(&fin(&format!("/charges/{first}")), &contact).await.body;
    assert!(charge.contains("مراسلة وليّ الأمر") && charge.contains(&format!("tel:{phone}")));
    assert_eq!(site.count("conversation_posts").await, 0);

    // A paid row reads what was paid, under «المدفوع».
    let r = site.form(&pay_url(karim), &finance, &[("received_on", "2026-10-03"), ("method", "cash"), ("amount", "3000"), (&format!("alloc_{first}"), "3000")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let paid = site.get(&fin("?view=paid"), &finance).await.body;
    assert!(paid.contains(&format!("value=\"{first}\"")) && paid.contains("3\u{202F}000.00") && !paid.contains(">0.00"), "{paid}");
}

/// FR-014: the payer picker finds a family by child, number and, with the grant, phone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_payer_is_found_by_child_number_and_phone() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let contact = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition", "contact_visibility"]).await;
    let contact = site.cookie_for(contact).await;
    let row = site
        .db
        .owner
        .query_one(
            "SELECT s.school_number, (SELECT n.number_e164 FROM contact_numbers n JOIN guardians g ON g.person_id = n.person_id WHERE g.id = $2 AND n.ends_on IS NULL) \
               FROM students s WHERE s.id = $1",
            &[&sids::STUDENT_AMINE, &sids::GUARDIAN_KARIM],
        )
        .await
        .unwrap();
    let (number, phone): (String, String) = (row.get(0), row.get(1));
    let find = |q: &str, cookie: &str| {
        let (site, url, cookie) = (&site, fin(&format!("/payers?view=all&q={}", urlencode(q))), cookie.to_string());
        async move { site.get(&url, &cookie).await.body }
    };
    let link = format!("/payers/{}\"", sids::GUARDIAN_KARIM);
    for q in ["كريم", "امين", number.as_str()] {
        assert!(find(q, &finance).await.contains(&link), "{q}");
    }
    let last = phone[phone.len() - 6..].to_string();
    let arabic: String = last.chars().map(|c| char::from_u32(0x0660 + c.to_digit(10).unwrap()).unwrap()).collect();
    assert!(!find(&last, &finance).await.contains(&link), "a phone finds nobody without the grant");
    for q in [&last, &arabic] {
        let page = find(q, &contact).await;
        assert!(page.contains(&link) && page.contains(&format!("tel:{phone}")), "{q}");
    }
    assert!(!find("كريم", &finance).await.contains("tel:"), "nor is it shown");
}

/// FR-019: a tuition holder sees what is owed on the pupil's record; nobody else sees a trace.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_pupils_record_shows_the_balance_to_a_tuition_holder_only() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let record = |role: &str| format!("/s/sidr/{role}/students/{}", sids::STUDENT_AMINE);
    let none = site.get(&record("finance_officer"), &finance).await;
    assert_eq!(none.status, StatusCode::OK, "{}", none.body);
    assert!(none.body.contains("لا شيء مستحق على هذا التلميذ."));
    due(&site, &finance, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, "9000", "2026-10", "2026-10-05").await;
    let page = site.get(&record("finance_officer"), &finance).await.body;
    let block = page.split("data-testid=\"student-money\"").nth(1).unwrap().split("</section>").next().unwrap();
    assert!(block.contains("9\u{202F}000.00") && block.contains(&account_url(sids::GUARDIAN_KARIM)) && block.contains(&pay_url(sids::GUARDIAN_KARIM)), "{block}");

    let admin = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "administrator", &[]).await;
    let admin = site.cookie_for(admin).await;
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    for (role, cookie) in [("administrator", &admin), ("teacher", &teacher)] {
        let r = site.get(&record(role), cookie).await;
        assert!(!r.body.contains("student-money") && !r.body.contains("9\u{202F}000.00"), "{role}");
    }
}

/// FR-015: the drawer's figures for the range, with today and this month one tap away.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cash_up_adds_up_to_the_drawer() {
    let Some(site) = site().await else { return };
    let finance = finance_officer(&site).await;
    let t = today_str(school_today(&site).await);
    // Five cash and two transfer payments, one of them reversed, and one refund.
    for (method, amount) in [("cash", "100"), ("cash", "200"), ("cash", "300"), ("cash", "400"), ("cash", "500"), ("transfer", "1000"), ("transfer", "2000")] {
        let r = site.form(&pay_url(sids::GUARDIAN_KARIM), &finance, &[("received_on", &t), ("method", method), ("amount", amount)]).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    }
    let wrong: Uuid = site.db.owner.query_one("SELECT id FROM payments WHERE amount = 10000", &[]).await.unwrap().get(0);
    site.form(&fin(&format!("/payments/{wrong}/reverse")), &finance, &[("reason", "دفعة مسجلة خطأ")]).await;
    let refund = [("received_on", t.as_str()), ("method", "cash"), ("amount", "50"), ("reason", "إرجاع جزء")];
    assert_eq!(site.form(&fin(&format!("/payers/{}/refunds/new", sids::GUARDIAN_KARIM)), &finance, &refund).await.status, StatusCode::SEE_OTHER);
    let page = site.get(&fin("/reconciliation"), &finance).await.body;
    let totals = page.split("class=\"dv-totals\"").nth(1).unwrap().split("</p>").next().unwrap();
    for (label, amount) in [("المقبوض", "4\u{202F}500.00"), ("المُرجَع", "-50.00"), ("الملغى", "-100.00"), ("الصافي", "4\u{202F}350.00")] {
        let after = totals.split(label).nth(1).unwrap_or_else(|| panic!("{label}: {totals}"));
        assert!(after.split("</span>").next().unwrap().contains(amount), "{label} {amount}: {totals}");
    }
    assert!(page.contains(&format!("?from={}-01&#38;to={t}", &t[..7])), "this month is one tap away");
    let print = site.form(&fin("/reconciliation/print"), &finance, &[]).await.body;
    assert!(print.contains("الصافي: "), "{print}");
    let empty = site.get(&fin("/reconciliation?from=2020-01-01&to=2020-01-01"), &finance).await.body;
    assert!(empty.contains("الصافي") && empty.contains("0.00"));
    // 009 FR-036: the chosen days read as the school writes them.
    assert!(empty.contains("<bdi>1 جانفي 2020 ·") && !empty.contains("<bdi>2020-01-01</bdi>"), "{empty}");
}
