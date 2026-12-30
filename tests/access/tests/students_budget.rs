//! Statement and subrequest budget suite for feature 002 (T117; plan.md "Performance Goals";
//! quickstart V21; constitution Technology Constraints).
//!
//! Counts every PostgreSQL statement sent over the wire (`'Q'` simple queries and `'E'` extended
//! executes, including `BEGIN`, `app.begin_request` and `COMMIT`/`ROLLBACK`) through a small
//! in-process TCP proxy, and runs every endpoint with panicking non-database services so any
//! subrequest other than PostgreSQL (email, queue, R2, rate limiter, background job) fails at once.
//!
//! Budgets from `plan.md` "Performance Goals":
//! - Directory search: <= 5 (4 before 046, plus the one statement that counts the views)
//! - Student record: <= 5
//! - Enrol student with guardians: <= 6
//! - Change / end / verify a link: <= 5 (end and verify <= 5; change <= 6 because the
//!   non-deferrable GiST exclusion constraint `guardian_links_no_overlap` requires closing the
//!   replaced period in a separate statement before inserting the next one)
//! - Import chunk upload (50 rows): <= 5
//! - Import analyse: <= 5
//! - Import apply chunk (50 rows): <= 6
//! - Child profile (guardian): <= 4

use std::sync::{Arc, Mutex};
use std::time::Duration;

use access_tests::reach::{clear_fixture_reach, give_reach, today};
use access_tests::seed::ids;
use access_tests::seed::scheduling::groups::ids as gids;
use access_tests::seed::students::ids as sids;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{Email, EmailQueue, InvitationSender, MailError, Mailer, QueueError, QueuedInvitation, Quota};
use app::services::{Background, LogoStore, RateLimiter, Services, Settings, StoreError, StoredObject};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use chrono::Days;
use db::tokio_postgres::config::Host;
use db::tokio_postgres::{Client, NoTls};
use http_body_util::BodyExt;
use serde_json::{Value, json};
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wire_count_includes_late_rollbacks_but_no_close_for_a_standalone_query() {
    let Some(db) = TestDb::start().await else { return };
    let proxy = CountingProxy::start(&db).await;
    let client = proxy.connect().await;
    client.simple_query("SELECT 1").await.unwrap();
    drop(client);
    assert_eq!(proxy.take_statements().await, 1);

    let mut client = proxy.connect().await;
    let (statements, ()) = tokio::join!(proxy.take_statements(), async move {
        let tx = client.transaction().await.unwrap();
        tx.simple_query("SELECT 1").await.unwrap();
    });
    assert_eq!(statements, 3, "BEGIN, SELECT and the rollback on drop");
}

// ---------------------------------------------------------------------------------------------
// Panicking non-DB services: proves no subrequest other than PostgreSQL is ever made

struct NoMail;
impl Mailer for NoMail {
    fn send<'a>(&'a self, _email: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        panic!("002 endpoint must not send email");
    }
}

struct NoQueue;
impl EmailQueue for NoQueue {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        panic!("002 endpoint must not touch the email queue");
    }
}

struct NoLogos;
impl LogoStore for NoLogos {
    fn put<'a>(&'a self, _key: &'a str, _bytes: Vec<u8>, _content_type: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        panic!("002 endpoint must not write to R2");
    }
    fn get<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<Option<StoredObject>, StoreError>> {
        panic!("002 endpoint must not read from R2");
    }
    fn delete<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        panic!("002 endpoint must not delete from R2");
    }
}

struct NoLimiter;
impl RateLimiter for NoLimiter {
    fn allow<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, bool> {
        panic!("002 endpoint must not call the rate limiter");
    }
}

struct NoBackground;
impl Background for NoBackground {
    fn defer(&self, _task: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        panic!("002 endpoint must not spawn background subrequests");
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
        Self::start_with(Arc::new(NoQueue)).await
    }

    async fn start_with(queue: Arc<dyn EmailQueue>) -> Option<Self> {
        let db = TestDb::start().await?;
        let proxy = Arc::new(CountingProxy::start(&db).await);
        let services = Services {
            settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "budget-test".into(), check_in_secret: "fictional-check-in-secret".into() },
            mailer: Arc::new(NoMail),
            inbox: None,
            invitations: InvitationSender::new(queue, Quota::default()),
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

fn fifty_import_rows() -> Value {
    let rows: Vec<Value> = (1..=50)
        .map(|i| {
            let year = 2012 + (i / 12);
            let month = (i % 12) + 1;
            let day = (i % 27) + 1;
            json!({
                "row_no": i,
                "student": {
                    "name_ar": format!("تلميذ الميزانية {i}"),
                    "name_latin": format!("Budget Pupil {i}"),
                    "date_of_birth": format!("{year:04}-{month:02}-{day:02}"),
                    "sex": if i % 2 == 0 { "female" } else { "male" },
                },
                "guardians": [{
                    "name_ar": format!("ولي أمر الميزانية {i}"),
                    "relationship": "father",
                    "phone": format!("0551{:06}", 100_000 + i),
                    "is_payer": "true",
                }]
            })
        })
        .collect();
    json!({ "rows": rows })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_roster_batches_guardian_invitation_lookups() {
    let Some(h) = BudgetHarness::start().await else { return };
    let token = Token::generate();
    h.db.owner.execute(
        "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
         SELECT app.uuid_v7(), account_id, $2, 'web', now() + interval '1 day' FROM memberships WHERE id = $1",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &token.hash().to_vec()],
    ).await.unwrap();
    let roster_count: i64 = h.db.owner.query_one(
        "SELECT count(*) FROM group_enrolments WHERE group_id = $1 AND starts_on <= CURRENT_DATE AND (ends_on IS NULL OR ends_on > CURRENT_DATE)",
        &[&gids::SIDR_FIRST_A],
    ).await.unwrap().get(0);
    assert_eq!(roster_count, 25);
    let request = Request::builder()
        .uri(format!("/s/sidr/director/office/groups/{}", gids::SIDR_FIRST_A))
        .header("cookie", format!("__Host-mb_session={}", token.encode()))
        .body(Body::empty()).unwrap();
    let response = h.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = response.into_body().collect().await.unwrap().to_bytes();
    assert!(std::str::from_utf8(&html).unwrap().contains("data-testid=\"group-roster\""));
    let statements = h.proxy.take_statements().await;
    assert!(statements <= 20, "25-student office roster used {statements} statements (budget <= 20)");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_002_endpoint_stays_within_statement_budget_and_makes_no_other_subrequest() {
    let Some(h) = BudgetHarness::start().await else { return };
    let director_auth = h.bearer_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let fatima_auth = h.bearer_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let teacher_auth = h.bearer_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;

    // 1. Directory search (budget <= 7: 046 plan.md, one statement for all view counts; then the groups
    // on each row and the group filter's choices on a first page)
    let (status, body, stmts) = h
        .call(Method::GET, &format!("/api/v1/m/{}/students?q=محمد", ids::MEMBERSHIP_SIDR_DIRECTOR), &director_auth, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!body["items"].as_array().unwrap().is_empty());
    assert!(stmts <= 8, "directory search used {stmts} statements (budget <= 8 for an inviter: 7, and the guardians' account states of 057 FR-023)");
    let desk_auth = h.bearer_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let (status, _, stmts) = h.call(Method::GET, &format!("/api/v1/m/{}/students?q=%D9%84%D9%8A%D9%84%D9%89", sids::MEMBERSHIP_SIDR_DESK), &desk_auth, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(stmts <= 7, "directory search without the invitation right used {stmts} statements (budget <= 7)");

    // 2. Student record (budget <= 6: one of them the account states of 057) — director and teacher in reach
    let (status, body, stmts) = h
        .call(Method::GET, &format!("/api/v1/m/{}/students/{}", ids::MEMBERSHIP_SIDR_DIRECTOR, sids::STUDENT_AMINE), &director_auth, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["guardians"].as_array().unwrap().len(), 2);
    assert!(stmts <= 6, "student record (director) used {stmts} statements (budget <= 6)");

    clear_fixture_reach(&h.db.owner, ids::SIDR).await;
    give_reach(&h.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, sids::MEMBERSHIP_SIDR_TEACHER2, &[sids::STUDENT_AMINE]).await;
    let (status, body, stmts) = h
        .call(Method::GET, &format!("/api/v1/m/{}/students/{}", sids::MEMBERSHIP_SIDR_TEACHER2, sids::STUDENT_AMINE), &teacher_auth, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(stmts <= 5, "student record (teacher in reach) used {stmts} statements (budget <= 5)");

    // 3. Enrol student with guardians (budget <= 6)
    let enrol_body = json!({
        "name_ar": "ياسين الميزانية",
        "name_latin": "Yassine Budget",
        "sex": "male",
        "date_of_birth": "2017-06-15",
        "guardians": [
            {
                "new_guardian": { "name_ar": "رشيد الميزانية", "phone": "0552998877" },
                "link": { "relationship": "father", "is_payer": true, "receives_attendance": true }
            },
            {
                "new_guardian": { "name_ar": "نادية الميزانية", "phone": "0552998878" },
                "link": { "relationship": "mother", "is_payer": false, "receives_attendance": true }
            }
        ]
    });
    let (status, body, stmts) = h
        .call(Method::POST, &format!("/api/v1/m/{}/students", ids::MEMBERSHIP_SIDR_DIRECTOR), &director_auth, Some(enrol_body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let new_student_id = Uuid::parse_str(body["student_id"].as_str().unwrap()).unwrap();
    let new_guardian_id = Uuid::parse_str(body["guardians"][0]["guardian_id"].as_str().unwrap()).unwrap();
    assert!(stmts <= 6, "enrol student with 2 guardians used {stmts} statements (budget <= 6)");

    // 4. Change, end and verify a link (budget <= 5 on the db transaction; verify <= 5, end <= 5,
    //    change <= 6 due to non-deferrable GiST exclusion constraint requiring UPDATE before INSERT)
    let on = today(&h.db.owner).await;
    let next_month = on.checked_add_days(Days::new(30)).unwrap();

    // 4a. Verify (budget <= 5)
    {
        let mut conn = h.proxy.connect().await;
        let req = h.db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let v = db::guardians::verify(
            &req.tx,
            &req.actor,
            req.request_id,
            &db::guardians::DeskCheck {
                guardian_id: new_guardian_id,
                document: domain::students::VerificationDocument::IdCard,
                student_ids: None,
                verify_number: true,
                today: on,
            },
        )
        .await
        .unwrap();
        assert!(v.is_some());
        req.commit().await.unwrap();
        drop(conn);
        let stmts = h.proxy.take_statements().await;
        assert!(stmts <= 5, "verify link used {stmts} statements (budget <= 5)");
    }

    // 4b. Change a link (db transaction: BEGIN + begin_request + lock/periods + close + insert+audit + COMMIT = 6)
    {
        let mut conn = h.proxy.connect().await;
        let req = h.db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let mut id_gen = new_id;
        db::links::change_from(
            &req.tx,
            &req.actor,
            req.request_id,
            &db::links::ChangeLink {
                student_id: new_student_id,
                guardian_id: new_guardian_id,
                effective_on: next_month,
                reason: "تغيير الدافع للفصل القادم",
                edit: db::links::LinkEdit { is_payer: Some(false), ..db::links::LinkEdit::default() },
                payer: db::links::PayerChoice::Nobody,
                today: on,
            },
            &mut id_gen,
        )
        .await
        .unwrap();
        req.commit().await.unwrap();
        drop(conn);
        let stmts = h.proxy.take_statements().await;
        assert!(stmts <= 6, "change link used {stmts} statements (budget <= 6; 5 + 1 for non-deferrable GiST exclusion)");
    }

    // 4c. End a link (budget <= 5)
    {
        let mut conn = h.proxy.connect().await;
        let req = h.db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        db::links::end_at(
            &req.tx,
            &req.actor,
            req.request_id,
            &db::links::EndLink {
                student_id: new_student_id,
                guardian_id: new_guardian_id,
                ends_on: next_month,
                reason: "انتهاء الوصاية",
                leave_without_guardian: false,
                payer: db::links::PayerChoice::Nobody,
                today: on,
            },
            &mut new_id,
        )
        .await
        .unwrap();
        req.commit().await.unwrap();
        drop(conn);
        let stmts = h.proxy.take_statements().await;
        assert!(stmts <= 5, "end link used {stmts} statements (budget <= 5)");
    }

    // 5. Import chunk upload (50 rows, budget <= 5), analyse (budget <= 5), apply chunk (50 rows, budget <= 6)
    let base_import = format!("/api/v1/m/{}/student-imports", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let (status, batch, _) = h
        .call(
            Method::POST,
            &base_import,
            &director_auth,
            Some(json!({ "file_name": "budget-50.csv", "source_format": "csv", "date_format": "ymd", "rows_expected": 50 })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let batch_id = batch["batch_id"].as_str().unwrap();

    let (status, body, stmts) = h
        .call(Method::PUT, &format!("{base_import}/{batch_id}/chunks/0"), &director_auth, Some(fifty_import_rows()))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["rows_received"], 50);
    assert!(stmts <= 5, "import 50-row chunk upload used {stmts} statements (budget <= 5)");

    let (status, body, stmts) = h
        .call(Method::POST, &format!("{base_import}/{batch_id}/analyse"), &director_auth, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["rows_ready"], 50);
    assert!(stmts <= 5, "import analyse (50 rows) used {stmts} statements (budget <= 5)");

    let (status, body, _) = h
        .call(Method::POST, &format!("{base_import}/{batch_id}/confirm"), &director_auth, Some(json!({ "skip_errors": false })))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body, stmts) = h
        .call(Method::POST, &format!("{base_import}/{batch_id}/apply"), &director_auth, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["students_created"], 50);
    assert!(stmts <= 6, "import apply chunk (50 rows) used {stmts} statements (budget <= 6)");

    // 6. Child profile (guardian, budget <= 4)
    let (status, body, stmts) = h
        .call(Method::GET, &format!("/api/v1/m/{}/children/{}", sids::MEMBERSHIP_SIDR_FATIMA, sids::STUDENT_AMINE), &fatima_auth, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["student_id"], sids::STUDENT_AMINE.to_string());
    assert!(stmts <= 4, "child profile (guardian) used {stmts} statements (budget <= 4)");
}

/// Counts the sends: a batch is one Worker subrequest.
#[derive(Default)]
struct BatchQueue(std::sync::Mutex<Vec<usize>>);
impl EmailQueue for BatchQueue {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        panic!("a bulk invitation sends a batch, not one message at a time");
    }
    fn enqueue_many<'a>(&'a self, messages: &'a [QueuedInvitation], _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        self.0.lock().unwrap().push(messages.len());
        Box::pin(async { Ok(()) })
    }
}

/// 057 T024, research R3: inviting 50 guardians costs the same statements as inviting one, and fits the
/// 50 subrequests of a request with its transactions and queue sends.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bulk_invitation_costs_the_same_for_fifty() {
    let queue = Arc::new(BatchQueue::default());
    let Some(h) = BudgetHarness::start_with(queue.clone()).await else { return };
    let people: Vec<Uuid> = h.db.owner.query(
        "WITH p AS (INSERT INTO persons (id, school_id, name_ar, name_search, email) \
                    SELECT app.uuid_v7(), $1, 'وليّ ' || n, 'ولي ' || n, 'budget' || n || '@example.test' FROM generate_series(1, 51) n RETURNING id), \
              g AS (INSERT INTO guardians (id, school_id, person_id, created_by) SELECT app.uuid_v7(), $1, id, $2 FROM p) \
         SELECT id FROM p",
        &[&ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap().iter().map(|r| r.get(0)).collect();
    let auth = h.bearer_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let uri = format!("/api/v1/m/{}/admin/invitations/bulk", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let mut costs = Vec::new();
    for chosen in [&people[..1], &people[1..]] {
        let (status, body, stmts) = h.call(Method::POST, &uri, &auth, Some(json!({ "person_ids": chosen }))).await;
        assert_eq!((status, &body["invited"]), (StatusCode::OK, &json!(chosen.len())), "{body}");
        costs.push(stmts);
    }
    assert_eq!(costs[0], costs[1], "no statement per person");
    assert!(costs[1] < 40, "50 invitations used {} statements", costs[1]);
    assert_eq!(*queue.0.lock().unwrap(), [1, 50], "one batch each");
}
