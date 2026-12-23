//! Statement budget of feature 006 (T036): with 150 students billed for twelve months, the follow-up,
//! a payer account and the reconciliation each use at most five queries after `begin_request`, and
//! no subrequest but PostgreSQL. The proxy and harness are those of `students_budget.rs`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use access_tests::seed::ids;
use access_tests::seed::students::ids as sids;
use access_tests::tuition::member;
use access_tests::TestDb;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{Email, EmailQueue, InvitationSender, MailError, Mailer, QueueError, QueuedInvitation, Quota};
use app::services::{Background, LogoStore, RateLimiter, Services, Settings, StoreError, StoredObject};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use db::tokio_postgres::config::Host;
use db::tokio_postgres::{Client, NoTls};
use http_body_util::BodyExt;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tower::ServiceExt;
use uuid::Uuid;

// ---------------------------------------------------------------------------------------------
// Counting PostgreSQL wire proxy

/// Counts PostgreSQL v3 frontend `'Q'` and `'E'` messages as bytes stream from client to server.
#[derive(Default)]
struct FrontendParser {
    startup_done: bool,
    buf: Vec<u8>,
    statements: usize,
}

impl FrontendParser {
    fn feed(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
        loop {
            if !self.startup_done {
                if self.buf.len() < 8 {
                    return;
                }
                let len = u32::from_be_bytes(self.buf[0..4].try_into().unwrap()) as usize;
                let code = u32::from_be_bytes(self.buf[4..8].try_into().unwrap());
                if self.buf.len() < len {
                    return;
                }
                self.buf.drain(..len);
                // 80877103 is SSLRequest; 80877104 is GSSENCRequest; StartupMessage is 196608 (3.0).
                if code == 196608 {
                    self.startup_done = true;
                }
                continue;
            }
            if self.buf.len() < 5 {
                return;
            }
            let tag = self.buf[0];
            let len = u32::from_be_bytes(self.buf[1..5].try_into().unwrap()) as usize;
            let total = 1 + len;
            if self.buf.len() < total {
                return;
            }
            if tag == b'Q' || tag == b'E' {
                self.statements += 1;
            }
            self.buf.drain(..total);
        }
    }
}

struct CountingProxy {
    reports: Arc<Mutex<Vec<oneshot::Receiver<usize>>>>,
    app_config: db::tokio_postgres::Config,
}

impl CountingProxy {
    async fn start(db: &TestDb) -> Self {
        let base = db.app_config();
        let target_host = match base.get_hosts().first() {
            Some(Host::Tcp(h)) => h.clone(),
            _ => "127.0.0.1".to_string(),
        };
        let target_port = base.get_ports().first().copied().unwrap_or(5432);
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind proxy");
        let port = listener.local_addr().unwrap().port();
        let reports = Arc::new(Mutex::new(Vec::new()));
        let accepted = reports.clone();
        tokio::spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                let target = format!("{target_host}:{target_port}");
                let (done, report) = oneshot::channel();
                accepted.lock().unwrap().push(report);
                tokio::spawn(async move {
                    let Ok(server) = TcpStream::connect(&target).await else { return };
                    let (mut cr, mut cw) = client.into_split();
                    let (mut sr, mut sw) = server.into_split();
                    let c2s = async {
                        let mut parser = FrontendParser::default();
                        let mut buf = [0u8; 8192];
                        loop {
                            let n = cr.read(&mut buf).await.expect("read PostgreSQL client frame");
                            if n == 0 {
                                break;
                            }
                            sw.write_all(&buf[..n]).await.expect("forward PostgreSQL client frame");
                            parser.feed(&buf[..n]);
                        }
                        let _ = sw.shutdown().await;
                        parser.statements
                    };
                    let s2c = async {
                        let _ = tokio::io::copy(&mut sr, &mut cw).await;
                        let _ = cw.shutdown().await;
                    };
                    let (statements, ()) = tokio::join!(c2s, s2c);
                    let _ = done.send(statements);
                });
            }
        });

        let mut proxied = db::tokio_postgres::Config::new();
        proxied.host("127.0.0.1").port(port);
        if let Some(u) = base.get_user() {
            proxied.user(u);
        }
        if let Some(d) = base.get_dbname() {
            proxied.dbname(d);
        }
        Self { reports, app_config: proxied }
    }

    /// Requests run sequentially. Drain all their connections, including rollbacks queued on drop.
    async fn take_statements(&self) -> usize {
        let reports = std::mem::take(&mut *self.reports.lock().unwrap());
        let mut total = 0;
        for report in reports {
            total += tokio::time::timeout(Duration::from_secs(10), report).await
                .expect("drop the request's clients before measuring its statements")
                .expect("counting proxy stopped before reporting");
        }
        total
    }

    async fn connect(&self) -> Client {
        let (client, connection) = self.app_config.connect(NoTls).await.expect("connect via counting proxy");
        tokio::spawn(async move {
            let _ = connection.await;
        });
        client
    }
}

// ---------------------------------------------------------------------------------------------
// Panicking non-DB services: proves no subrequest other than PostgreSQL is ever made

struct NoMail;
impl Mailer for NoMail {
    fn send<'a>(&'a self, _email: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        panic!("006 endpoint must not send email");
    }
}

struct NoQueue;
impl EmailQueue for NoQueue {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        panic!("006 endpoint must not touch the email queue");
    }
}

struct NoLogos;
impl LogoStore for NoLogos {
    fn put<'a>(&'a self, _key: &'a str, _bytes: Vec<u8>, _content_type: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        panic!("006 endpoint must not write to R2");
    }
    fn get<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<Option<StoredObject>, StoreError>> {
        panic!("006 endpoint must not read from R2");
    }
    fn delete<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        panic!("006 endpoint must not delete from R2");
    }
}

struct NoLimiter;
impl RateLimiter for NoLimiter {
    fn allow<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, bool> {
        panic!("006 endpoint must not call the rate limiter");
    }
}

struct NoBackground;
impl Background for NoBackground {
    fn defer(&self, _task: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        panic!("006 endpoint must not spawn background subrequests");
    }
}

struct ProxySource(Arc<CountingProxy>);
struct ProxyHolder(Client);
impl Holder for ProxyHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}
impl Source for ProxySource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(ProxyHolder(self.0.connect().await))) })
    }
}

struct BudgetHarness {
    app: Router,
    db: TestDb,
    proxy: Arc<CountingProxy>,
}

impl BudgetHarness {
    async fn start() -> Option<Self> {
        let db = TestDb::start().await?;
        let proxy = Arc::new(CountingProxy::start(&db).await);
        let services = Services {
            settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "budget-test".into(), check_in_secret: "fictional-check-in-secret".into() },
            mailer: Arc::new(NoMail),
            inbox: None,
            invitations: InvitationSender::new(Arc::new(NoQueue), Quota::default()),
            profile_photos: None,
            logos: Arc::new(NoLogos),
            code_limiter: Arc::new(NoLimiter),
            background: Arc::new(NoBackground),
            pdf: std::sync::Arc::new(app::pdf::FakePdf),
        };
        let app = router(Config::default())
            .layer(axum::Extension(Db::new(ProxySource(proxy.clone()))))
            .layer(axum::Extension(services));
        Some(Self { app, db, proxy })
    }

    async fn bearer_for(&self, membership_id: Uuid) -> String {
        let account_id: Uuid = self
            .db
            .owner
            .query_one("SELECT account_id FROM memberships WHERE id = $1", &[&membership_id])
            .await
            .unwrap()
            .get(0);
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 VALUES (app.uuid_v7(), $1, $2, 'android', now() + interval '1 day')",
                &[&account_id, &token.hash().as_slice()],
            )
            .await
            .unwrap();
        format!("Bearer {}", token.encode())
    }

    async fn call(&self, method: Method, uri: &str, auth: &str, body: Option<Value>) -> (StatusCode, Value, usize) {
        let mut req = Request::builder().method(method).uri(uri).header("authorization", auth);
        let body = match body {
            Some(v) => {
                req = req.header("content-type", "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let res: Response<Body> = self.app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let statements = self.proxy.take_statements().await;
        (status, json, statements)
    }
}

/// BEGIN, `app.begin_request` and COMMIT, then the five queries of T036.
const BUDGET: usize = 3 + 5;

/// 150 more students, each with a payer billed 8,000 a month for a year and paying half of the first.
async fn a_year_of_charges(owner: &Client, finance: Uuid) {
    let sql = format!(
        "CREATE TEMP TABLE n AS SELECT g AS i, app.uuid_v7() AS person, app.uuid_v7() AS student, app.uuid_v7() AS payer_person, \
                app.uuid_v7() AS payer, app.uuid_v7() AS payment FROM generate_series(1, 150) g; \
         INSERT INTO persons (id, school_id, name_ar, name_search) SELECT person, '{school}'::uuid, 'تلميذ ' || i, 'تلميذ ' || i FROM n \
             UNION ALL SELECT payer_person, '{school}'::uuid, 'ولي ' || i, 'ولي ' || i FROM n; \
         INSERT INTO students SELECT (jsonb_populate_record(s, jsonb_build_object('id', n.student, 'person_id', n.person, \
                'school_number', 'B-' || n.i))).* FROM students s, n WHERE s.id = '{like_student}'; \
         INSERT INTO guardians SELECT (jsonb_populate_record(g, jsonb_build_object('id', n.payer, 'person_id', n.payer_person))).* \
           FROM guardians g, n WHERE g.id = '{like_guardian}'; \
         INSERT INTO charges (id, school_id, student_id, payer_guardian_id, kind, description, period_month, amount, created_by) \
             SELECT app.uuid_v7(), '{school}'::uuid, n.student, n.payer, 'tuition', 'رسوم', (DATE '2025-09-01' + make_interval(months => m))::date, 800000, '{finance}' \
               FROM n, generate_series(0, 11) m; \
         INSERT INTO charge_instalments (id, school_id, charge_id, seq, amount, due_on) \
             SELECT app.uuid_v7(), c.school_id, c.id, 1, c.amount, c.period_month + 4 FROM charges c; \
         INSERT INTO payments (id, school_id, payer_guardian_id, kind, received_on, method, amount, created_by) \
             SELECT payment, '{school}'::uuid, payer, 'payment', DATE '2025-09-03', 'cash', 400000, '{finance}' FROM n; \
         INSERT INTO payment_allocations (id, school_id, payment_id, charge_id, amount, created_by) \
             SELECT app.uuid_v7(), c.school_id, n.payment, c.id, 400000, '{finance}' FROM n JOIN charges c ON c.student_id = n.student \
              WHERE c.period_month = DATE '2025-09-01'",
        school = ids::SIDR,
        like_student = sids::STUDENT_AMINE,
        like_guardian = sids::GUARDIAN_KARIM,
    );
    owner.batch_execute(&sql).await.expect("a year of charges");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_follow_up_a_payer_account_and_the_reconciliation_stay_within_five_queries() {
    let Some(h) = BudgetHarness::start().await else { return };
    let finance = member(&h.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    a_year_of_charges(&h.db.owner, finance).await;
    let payer: Uuid = h.db.owner.query_one("SELECT payer FROM n WHERE i = 1", &[]).await.unwrap().get(0);
    let auth = h.bearer_for(finance).await;
    h.proxy.take_statements().await;

    let base = format!("/api/v1/m/{finance}/tuition");
    for (name, path) in [
        ("follow-up", "/charges?status=overdue".to_string()),
        ("payer account", format!("/payers/{payer}")),
        ("reconciliation", "/reconciliation?from=2025-09-01&to=2025-09-30".to_string()),
    ] {
        let (status, body, statements) = h.call(Method::GET, &format!("{base}{path}"), &auth, None).await;
        assert_eq!(status, StatusCode::OK, "{name}: {body}");
        assert!(statements <= BUDGET, "{name} used {statements} statements (budget {BUDGET})");
    }
}

/// The pages the office reads also draw the frame (memberships, filters): their own, wider bound.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_web_pages_do_not_grow_with_the_number_of_rows() {
    let Some(h) = BudgetHarness::start().await else { return };
    let finance = member(&h.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    a_year_of_charges(&h.db.owner, finance).await;
    let payer: Uuid = h.db.owner.query_one("SELECT payer FROM n WHERE i = 1", &[]).await.unwrap().get(0);
    let cookie = format!("__Host-mb_session={}", h.bearer_for(finance).await.trim_start_matches("Bearer "));
    h.proxy.take_statements().await;
    let base = "/s/sidr/finance_officer/finance/tuition";
    for path in [String::new(), format!("/payers/{payer}"), "/reconciliation?from=2025-09-01&to=2025-09-30".to_string()] {
        let req = Request::builder().uri(format!("{base}{path}")).header("cookie", &cookie).body(Body::empty()).unwrap();
        let status = h.app.clone().oneshot(req).await.unwrap().status();
        let statements = h.proxy.take_statements().await;
        assert_eq!(status, StatusCode::OK, "{path}");
        println!("web {path}: {statements} statements");
        assert!(statements <= 15, "{path} used {statements} statements");
    }
}
