//! User story 1 of feature 006 over HTTP (T014; quickstart scenarios 1 to 3; FR-001 to FR-005): charges,
//! adjustments within the approval limit, fee schedules and a month generated from its preview, through
//! the real router, templates and migrations.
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
// Helpers of this story

use access_tests::tuition::{member, seed_both_schools};
use chrono::{Datelike, Months, NaiveDate};
use seed::students::ids as sids;

const BASE: &str = "/s/sidr/director/finance/tuition";

fn fin(path: &str) -> String {
    format!("/s/sidr/finance_officer/finance/tuition{path}")
}

fn dir(path: &str) -> String {
    format!("{BASE}{path}")
}

fn location(r: &Reply) -> String {
    r.header("location")
}

/// The charge id at the end of a `…/charges/{id}?notice=…` redirect.
fn charge_of(r: &Reply) -> Uuid {
    let loc = location(r);
    let tail = loc
        .split("/charges/")
        .nth(1)
        .unwrap_or_else(|| panic!("not a charge redirect: {} {}", r.status, r.body));
    tail.split('?').next().unwrap().parse().unwrap()
}

async fn finance_officer(site: &Site) -> (Uuid, String) {
    let m = member(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        "finance_officer",
        &["tuition"],
    )
    .await;
    (m, site.cookie_for(m).await)
}

async fn new_charge(
    site: &Site,
    cookie: &str,
    url: &str,
    amount: &str,
    month: &str,
    due_on: &str,
) -> Reply {
    site.form(
        url,
        cookie,
        &[
            ("student", &sids::STUDENT_AMINE.to_string()),
            ("payer", &sids::GUARDIAN_KARIM.to_string()),
            ("kind", "tuition"),
            ("description", "رسوم شهر أكتوبر"),
            ("month", month),
            ("amount", amount),
            ("due_on", due_on),
        ],
    )
    .await
}

/// The charge's amount after adjustments, and what is still owed (owner view, every row).
async fn outstanding(site: &Site, charge: Uuid) -> (i64, i64) {
    let r = site
        .db
        .owner
        .query_one(
            "SELECT c.amount + coalesce((SELECT sum(a.amount) FROM charge_adjustments a WHERE a.charge_id = c.id), 0)::bigint, \
                    coalesce((SELECT sum(p.amount) FROM payment_allocations p WHERE p.charge_id = c.id), 0)::bigint \
               FROM charges c WHERE c.id = $1",
            &[&charge],
        )
        .await
        .unwrap();
    let (adjusted, paid): (i64, i64) = (r.get::<_, i64>(0), r.get::<_, i64>(1));
    (adjusted, adjusted - paid)
}

/// The Sidr group with the most open enrolments, and the first month after its latest enrolment.
async fn busy_group(site: &Site) -> (Uuid, NaiveDate) {
    let row = site
        .db
        .owner
        .query_one(
            "SELECT group_id, (date_trunc('month', max(starts_on)) + interval '1 month')::date FROM group_enrolments \
              WHERE school_id = $1 AND ends_on IS NULL GROUP BY group_id ORDER BY count(*) DESC, group_id LIMIT 1",
            &[&ids::SIDR],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}

async fn add_schedule(site: &Site, cookie: &str, group: Uuid) -> Uuid {
    let r = site
        .form(
            &fin("/schedules"),
            cookie,
            &[
                ("name", "رسوم الفوج"),
                ("target", &format!("g:{group}")),
                ("amount", "12000"),
                ("due_day", "5"),
            ],
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    site.db
        .owner
        .query_one("SELECT id FROM fee_schedules WHERE school_id = $1 AND group_id = $2 ORDER BY created_at DESC LIMIT 1", &[&ids::SIDR, &group])
        .await
        .unwrap()
        .get(0)
}

/// The hidden hash of the preview form.
fn hash_of(body: &str) -> String {
    let at =
        body.find("name=\"hash\" value=\"").expect("a hash field") + "name=\"hash\" value=\"".len();
    body[at..].split('"').next().unwrap().to_string()
}

fn month_str(d: NaiveDate) -> String {
    d.format("%Y-%m").to_string()
}

// ---------------------------------------------------------------------------------------------
// Scenario 1: a charge, a discount within the limit, and the approver

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_discounted_charge_is_due_net_with_its_approver_and_reason() {
    let Some(site) = site().await else { return };
    let (_, finance) = finance_officer(&site).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // The form finds the student, then offers his payer.
    let r = site.get(&fin("/charges/new?q=أمين"), &finance).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains(&format!("student={}", sids::STUDENT_AMINE)));
    let r = site
        .get(
            &fin(&format!("/charges/new?student={}", sids::STUDENT_AMINE)),
            &finance,
        )
        .await;
    assert!(
        r.body.contains(&sids::GUARDIAN_KARIM.to_string()),
        "the payer is offered"
    );

    // Instalments that do not add up are refused on their field; nothing is written.
    let r = site
        .form(
            &fin("/charges/new"),
            &finance,
            &[
                ("student", &sids::STUDENT_AMINE.to_string()),
                ("payer", &sids::GUARDIAN_KARIM.to_string()),
                ("kind", "tuition"),
                ("description", "رسوم شهر أكتوبر"),
                ("month", "2026-10"),
                ("amount", "12000"),
                ("inst_amount_1", "5000"),
                ("inst_due_1", "2026-10-05"),
                ("inst_amount_2", "5000"),
                ("inst_due_2", "2026-11-05"),
            ],
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.count("charges").await, 0);

    let r = new_charge(
        &site,
        &finance,
        &fin("/charges/new"),
        "12000",
        "2026-10",
        "2026-10-05",
    )
    .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let charge = charge_of(&r);

    // The limit starts at zero: the finance officer may not discount, the director may.
    let discount = [
        ("kind", "discount"),
        ("amount", "2000"),
        ("reason", "خصم الأخوة"),
    ];
    let r = site
        .form(
            &fin(&format!("/charges/{charge}/adjustments")),
            &finance,
            &discount,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let r = site
        .form(
            &dir(&format!("/charges/{charge}/adjustments")),
            &director,
            &discount,
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);

    assert_eq!(
        outstanding(&site, charge).await.1,
        1_000_000,
        "12,000 − 2,000 = 10,000 DA due"
    );
    let page = site
        .get(&fin(&format!("/charges/{charge}")), &finance)
        .await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("خصم الأخوة"), "the reason is shown");
    assert!(
        page.body.contains("10\u{202F}000.00"),
        "the net amount is shown"
    );
    let approver: String = site
        .db
        .owner
        .query_one(
            "SELECT approver_role::text FROM charge_adjustments WHERE charge_id = $1",
            &[&charge],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(approver, "director");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_director_sets_the_limit_and_above_it_only_the_director_adjusts() {
    let Some(site) = site().await else { return };
    let (_, finance) = finance_officer(&site).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let settings = "/s/sidr/director/admin/settings/tuition";
    assert_eq!(site.get(settings, &director).await.status, StatusCode::OK);
    // The finance officer sets it too; the administrator does not.
    assert_eq!(
        site.get("/s/sidr/finance_officer/admin/settings/tuition", &finance)
            .await
            .status,
        StatusCode::OK
    );
    let admin = member(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        "administrator",
        &["tuition"],
    )
    .await;
    let admin_cookie = site.cookie_for(admin).await;
    assert_eq!(
        site.get(
            "/s/sidr/administrator/admin/settings/tuition",
            &admin_cookie
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let r = site.form(settings, &director, &[("limit", "1000")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let limit: i64 = site
        .db
        .owner
        .query_one(
            "SELECT approval_limit FROM tuition_settings WHERE school_id = $1",
            &[&ids::SIDR],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(limit, 100_000);
    let audited: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE action = 'tuition.settings.updated'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1);

    let charge = charge_of(
        &new_charge(
            &site,
            &finance,
            &fin("/charges/new"),
            "12000",
            "2026-10",
            "2026-10-05",
        )
        .await,
    );
    let page = site
        .get(&fin(&format!("/charges/{charge}")), &finance)
        .await;
    assert!(
        page.body.contains("1\u{202F}000.00"),
        "the form states the limit"
    );
    let over = [
        ("kind", "discount"),
        ("amount", "2000"),
        ("reason", "خصم الأخوة"),
    ];
    let r = site
        .form(
            &fin(&format!("/charges/{charge}/adjustments")),
            &finance,
            &over,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let within = [
        ("kind", "discount"),
        ("amount", "500"),
        ("reason", "خصم التسجيل المبكر"),
    ];
    assert_eq!(
        site.form(
            &fin(&format!("/charges/{charge}/adjustments")),
            &finance,
            &within
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    // The administrator with the grant adjusts within the limit, like the finance officer.
    let admin_url = format!("/s/sidr/administrator/finance/tuition/charges/{charge}/adjustments");
    assert_eq!(
        site.form(&admin_url, &admin_cookie, &over).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(
            &admin_url,
            &admin_cookie,
            &[
                ("kind", "discount"),
                ("amount", "300"),
                ("reason", "خصم إداري")
            ]
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        site.form(
            &dir(&format!("/charges/{charge}/adjustments")),
            &director,
            &over
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(outstanding(&site, charge).await.1, 920_000);
}

// ---------------------------------------------------------------------------------------------
// Scenarios 2 and 3: a month from its preview

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_month_is_previewed_posted_once_and_a_changed_preview_is_refused() {
    let Some(site) = site().await else { return };
    let (_, finance) = finance_officer(&site).await;
    let (group, month) = busy_group(&site).await;
    let schedule = add_schedule(&site, &finance, group).await;
    let listing = site.get(&fin("/schedules"), &finance).await;
    assert!(listing.body.contains("رسوم الفوج"));

    // One enrolled child loses every payer link: the preview marks them.
    let orphan: Uuid = site
        .db
        .owner
        .query_one("SELECT student_id FROM group_enrolments WHERE group_id = $1 AND ends_on IS NULL ORDER BY student_id LIMIT 1", &[&group])
        .await
        .unwrap()
        .get(0);
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET ends_on = starts_on, ended_reason = 'نقل الكفالة', ended_by = $2 WHERE student_id = $1 AND is_payer",
            &[&orphan, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();

    let url = fin(&format!(
        "/generate?schedule={schedule}&month={}",
        month_str(month)
    ));
    let preview = site.get(&url, &finance).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert!(
        preview.body.contains(&format!(
            "data-testid=\"preview-{orphan}\" data-state=\"no_payer\""
        )),
        "the child without a payer is marked"
    );
    assert!(preview.body.contains("data-state=\"new\""));
    assert!(preview.body.contains("12\u{202F}000.00"));
    let hash = hash_of(&preview.body);

    // A stale hash is refused, and the page shows the preview again with a notice.
    let post = |hash: String| {
        let finance = finance.clone();
        let site = &site;
        async move {
            site.form(
                &fin("/generate"),
                &finance,
                &[
                    ("schedule", &schedule.to_string()),
                    ("month", &month_str(month)),
                    ("hash", &hash),
                ],
            )
            .await
        }
    };
    let stale = post("0".repeat(32)).await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert!(stale.body.contains("data-state=\"new\""));
    assert_eq!(site.count("charges").await, 0);

    let r = post(hash.clone()).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let posted: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM charges WHERE fee_schedule_id = $1",
            &[&schedule],
        )
        .await
        .unwrap()
        .get(0);
    assert!(posted > 0);
    // Posting the same preview again charges nobody twice.
    assert_eq!(post(hash).await.status, StatusCode::CONFLICT);
    let again: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM charges WHERE fee_schedule_id = $1",
            &[&schedule],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(again, posted);
    let after = site.get(&url, &finance).await;
    assert!(
        !after.body.contains("data-state=\"new\""),
        "every child is now already charged"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_payer_change_from_next_month_moves_only_the_later_charges() {
    let Some(site) = site().await else { return };
    let (_, finance) = finance_officer(&site).await;
    let (group, month) = busy_group(&site).await;
    let next = month.checked_add_months(Months::new(1)).unwrap();
    let schedule = add_schedule(&site, &finance, group).await;
    // A child of the group with a payer, and another guardian of the school who will take over.
    let (child, old_payer): (Uuid, Uuid) = {
        let r = site
            .db
            .owner
            .query_one(
                "SELECT e.student_id, l.guardian_id FROM group_enrolments e JOIN guardian_links l ON l.student_id = e.student_id AND l.is_payer \
                  WHERE e.group_id = $1 AND e.ends_on IS NULL AND l.ends_on IS NULL ORDER BY e.student_id LIMIT 1",
                &[&group],
            )
            .await
            .unwrap();
        (r.get(0), r.get(1))
    };
    let new_payer: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT id FROM guardians WHERE school_id = $1 AND id <> $2 \
                AND NOT EXISTS (SELECT 1 FROM guardian_links l WHERE l.guardian_id = guardians.id AND l.student_id = $3) ORDER BY id LIMIT 1",
            &[&ids::SIDR, &old_payer, &child],
        )
        .await
        .unwrap()
        .get(0);
    let o = &site.db.owner;
    o.execute(
        "UPDATE guardian_links SET ends_on = $3, ended_reason = 'تغيير الدافع', ended_by = $4 WHERE student_id = $1 AND guardian_id = $2 AND ends_on IS NULL",
        &[&child, &old_payer, &next, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    o.execute(
        "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, is_payer, starts_on, reason, created_by) \
         SELECT app.uuid_v7(), school_id, $2, student_id, relationship, priority, true, $3, 'تغيير الدافع', $4 \
           FROM guardian_links WHERE student_id = $1 AND guardian_id = $5 ORDER BY starts_on DESC LIMIT 1",
        &[&child, &new_payer, &next, &ids::MEMBERSHIP_SIDR_DIRECTOR, &old_payer],
    )
    .await
    .unwrap();

    for m in [month, next] {
        let url = fin(&format!(
            "/generate?schedule={schedule}&month={}",
            month_str(m)
        ));
        let hash = hash_of(&site.get(&url, &finance).await.body);
        let r = site
            .form(
                &fin("/generate"),
                &finance,
                &[
                    ("schedule", &schedule.to_string()),
                    ("month", &month_str(m)),
                    ("hash", &hash),
                ],
            )
            .await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    }
    let payers: Vec<(NaiveDate, Uuid)> = o
        .query("SELECT period_month, payer_guardian_id FROM charges WHERE student_id = $1 AND fee_schedule_id = $2 ORDER BY period_month", &[&child, &schedule])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert_eq!(payers, vec![(month, old_payer), (next, new_payer)]);
}

// ---------------------------------------------------------------------------------------------
// Edge case: a child withdraws mid-term

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withdrawn_childs_remaining_months_are_cancelled_and_past_payments_stay() {
    let Some(site) = site().await else { return };
    let (sidr, _) = seed_both_schools(&site.db.owner).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = site
        .db
        .owner
        .query_one(
            "SELECT (now() AT TIME ZONE timezone)::date FROM schools WHERE id = $1",
            &[&ids::SIDR],
        )
        .await
        .unwrap()
        .get::<_, NaiveDate>(0);
    let later = today
        .checked_add_months(Months::new(2))
        .unwrap()
        .with_day(1)
        .unwrap();
    let r = new_charge(
        &site,
        &director,
        &dir("/charges/new"),
        "12000",
        &month_str(later),
        &later.with_day(5).unwrap().to_string(),
    )
    .await;
    let future = charge_of(&r);
    let before = outstanding(&site, sidr.charge).await;
    let r = site
        .form(
            &dir(&format!("/charges/{future}/adjustments")),
            &director,
            &[
                ("kind", "cancellation"),
                ("amount", "12000"),
                ("reason", "انسحاب التلميذ"),
            ],
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(outstanding(&site, future).await.1, 0);
    assert_eq!(
        outstanding(&site, sidr.charge).await,
        before,
        "the paid month keeps its payment"
    );
    let page = site
        .get(&dir(&format!("/charges/{future}")), &director)
        .await;
    assert!(page.body.contains("انسحاب التلميذ"));
}

// ---------------------------------------------------------------------------------------------
// Access

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_the_tuition_grant_every_page_is_forbidden() {
    let Some(site) = site().await else { return };
    let admin = site.member("administrator", "admin-006@example.test").await;
    let cookie = site.cookie_for(admin).await;
    for path in ["/schedules", "/charges/new", "/generate"] {
        let r = site
            .get(
                &format!("/s/sidr/administrator/finance/tuition{path}"),
                &cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
    }
    let r = site
        .form(
            "/s/sidr/administrator/finance/tuition/schedules",
            &cookie,
            &[("name", "x")],
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_three_decimal_school_with_arabic_digits_stores_and_shows_its_own_amounts() {
    // Quickstart scenario 9 (no fixture school has three decimals, so Sidr is given them here).
    let Some(site) = site().await else { return };
    site.db
        .owner
        .execute(
            "UPDATE schools SET currency_minor_units = 3, digit_system = 'arab' WHERE id = $1",
            &[&ids::SIDR],
        )
        .await
        .unwrap();
    let (_, finance) = finance_officer(&site).await;
    let r = new_charge(
        &site,
        &finance,
        &fin("/charges/new"),
        "1250.5",
        "2026-10",
        "2026-10-05",
    )
    .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let charge = charge_of(&r);
    assert_eq!(outstanding(&site, charge).await, (1_250_500, 1_250_500));
    let page = site
        .get(&fin(&format!("/charges/{charge}")), &finance)
        .await;
    assert!(
        page.body.contains('٥') && page.body.contains("١\u{202F}٢٥٠")
            || page.body.contains("١٬٢٥٠"),
        "{}",
        page.body
    );
}
