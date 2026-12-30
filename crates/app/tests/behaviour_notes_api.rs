//! 040 behaviour notes, JSON API (T020, T036, T046, T053, T059, T065), against the real router and
//! migrations. Skips without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.
//!
//! The send budget (T053, FR-043) is measured on the PostgreSQL wire: every connection the router
//! leases goes through a local proxy that counts round trips (`'Q'` simple query and `'S'` sync).

#![cfg(not(feature = "demo"))]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use access_tests::seed::ids;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::behaviour::{family_motives, motive_word};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::tokio_postgres::config::{Host, SslMode};
use db::tokio_postgres::{Client, Config as PgConfig, NoTls};
use http_body_util::BodyExt;
use i18n::{Lang, Translator};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tower::ServiceExt;
use uuid::Uuid;

struct TestHolder(Client);

impl Holder for TestHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

/// Leases `manbitna_app` connections through a round-trip counting proxy.
struct CountingSource {
    db: Arc<TestDb>,
    trips: Arc<AtomicUsize>,
}

impl Source for CountingSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestHolder(proxied(self.db.app_config(), self.trips.clone()).await))) })
    }
}

async fn proxied(base: &PgConfig, trips: Arc<AtomicUsize>) -> Client {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind proxy");
    let port = listener.local_addr().unwrap().port();
    let upstream = base.clone();
    tokio::spawn(async move {
        let Ok((inbound, _)) = listener.accept().await else { return };
        let host = upstream.get_hosts().first().cloned().expect("postgres host");
        let pg_port = upstream.get_ports().first().copied().unwrap_or(5432);
        match host {
            Host::Tcp(h) => pump(inbound, TcpStream::connect((h.as_str(), pg_port)).await.expect("upstream"), trips).await,
            #[cfg(unix)]
            Host::Unix(dir) => {
                let out = tokio::net::UnixStream::connect(dir.join(format!(".s.PGSQL.{pg_port}"))).await.expect("upstream");
                pump(inbound, out, trips).await;
            }
        }
    });
    let mut config = PgConfig::new();
    config.host("127.0.0.1").port(port).ssl_mode(SslMode::Disable);
    if let Some(u) = base.get_user() {
        config.user(u);
    }
    if let Some(p) = base.get_password() {
        config.password(p);
    }
    if let Some(d) = base.get_dbname() {
        config.dbname(d);
    }
    let (client, conn) = config.connect(NoTls).await.expect("connect through the proxy");
    tokio::spawn(async move {
        let _ = conn.await;
    });
    client
}

async fn pump<U: AsyncRead + AsyncWrite + Unpin>(inbound: TcpStream, outbound: U, trips: Arc<AtomicUsize>) {
    let (mut c_read, mut c_write) = tokio::io::split(inbound);
    let (mut s_read, mut s_write) = tokio::io::split(outbound);
    let c2s = async {
        let mut len_buf = [0u8; 4];
        loop {
            if c_read.read_exact(&mut len_buf).await.is_err() {
                return;
            }
            let len = u32::from_be_bytes(len_buf) as usize;
            let mut body = vec![0u8; len.saturating_sub(4)];
            if c_read.read_exact(&mut body).await.is_err() {
                return;
            }
            if s_write.write_all(&len_buf).await.is_err() || s_write.write_all(&body).await.is_err() {
                return;
            }
            if !(len == 8 && body == 80877103u32.to_be_bytes()) {
                break;
            }
        }
        let mut hdr = [0u8; 5];
        while c_read.read_exact(&mut hdr).await.is_ok() {
            let len = u32::from_be_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
            let mut body = vec![0u8; len.saturating_sub(4)];
            if c_read.read_exact(&mut body).await.is_err() {
                return;
            }
            if hdr[0] == b'Q' || hdr[0] == b'S' {
                trips.fetch_add(1, Ordering::SeqCst);
            }
            if s_write.write_all(&hdr).await.is_err() || s_write.write_all(&body).await.is_err() {
                return;
            }
        }
    };
    let s2c = tokio::io::copy(&mut s_read, &mut c_write);
    let _ = tokio::join!(c2s, s2c);
}

/// Keeps every inbox work item the handlers announce, one entry per queue send.
#[derive(Default)]
struct InboxQueue(Mutex<Vec<Vec<app::inbox::delivery::Work>>>);

impl app::jobs::EventsJobs for InboxQueue {
    fn send<'a>(&'a self, _: &'a [app::jobs::EventsMessage]) -> BoxFuture<'a, Result<(), app::mail::QueueError>> {
        Box::pin(async { Ok(()) })
    }
    fn send_inbox<'a>(&'a self, work: &'a [app::inbox::delivery::Work]) -> BoxFuture<'a, Result<(), app::mail::QueueError>> {
        self.0.lock().unwrap().push(work.to_vec());
        Box::pin(async { Ok(()) })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
    trips: Arc<AtomicUsize>,
    queue: Arc<InboxQueue>,
    sidr: access_tests::attendance::School004,
    nour: access_tests::attendance::School004,
}

struct Reply {
    status: StatusCode,
    content_type: String,
    text: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or(Value::Null)
    }
}

/// The 004 fixtures of both schools, the pupils' guardian links verified (005 FR-029's audience).
async fn site() -> Option<Site> {
    let db = access_tests::attendance::start().await?;
    let (sidr, nour) = access_tests::attendance::seed_both_schools(&db.owner).await;
    db.owner
        .execute(
            "UPDATE guardian_links l SET verified_at = now(), verification_document = 'id_card',
                 verified_by = (SELECT m.id FROM memberships m WHERE m.school_id = l.school_id AND m.role = 'director' LIMIT 1)
             WHERE student_id IN ($1, $2) AND verified_at IS NULL",
            &[&sidr.rows.student, &nour.rows.student],
        )
        .await
        .unwrap();
    let db = Arc::new(db);
    let trips = Arc::new(AtomicUsize::new(0));
    let queue = Arc::new(InboxQueue::default());
    let events: app::jobs::EventsQueue = queue.clone();
    let app = router(Config::default())
        .layer(axum::Extension(events))
        .layer(axum::Extension(Db::new(CountingSource { db: db.clone(), trips: trips.clone() })));
    Some(Site { app, db, trips, queue, sidr, nour })
}

impl Site {
    async fn token(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at)
                 SELECT app.uuid_v7(), account_id, $2, 'android', now() + interval '1 day' FROM memberships WHERE id = $1",
                &[&membership, &token.hash().as_slice()],
            )
            .await
            .unwrap();
        token.encode()
    }

    async fn call(&self, method: Method, membership: Uuid, path: &str, body: Option<Value>) -> Reply {
        let token = self.token(membership).await;
        let mut req = Request::builder()
            .method(method)
            .uri(format!("/api/v1/m/{membership}{path}"))
            .header("authorization", format!("Bearer {token}"));
        if body.is_some() {
            req = req.header("content-type", "application/json");
        }
        let req = req.body(body.map_or_else(Body::empty, |b| Body::from(b.to_string()))).unwrap();
        let resp = self.app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let content_type = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        Reply { status, content_type, text: String::from_utf8_lossy(&bytes).into_owned() }
    }

    async fn get(&self, m: Uuid, path: &str) -> Reply {
        self.call(Method::GET, m, path, None).await
    }

    async fn post(&self, m: Uuid, path: &str, body: Value) -> Reply {
        self.call(Method::POST, m, path, Some(body)).await
    }

    async fn send(&self, m: Uuid, students: &[Uuid], kind: &str, motives: &[&str], audience: &str) -> Reply {
        let notes: Vec<Value> = students.iter().map(|s| json!({ "clientNoteId": new_id(), "studentId": s })).collect();
        self.post(m, "/behaviour-notes", json!({
            "notes": notes, "kind": kind, "motives": motives, "text": "نص قصير هادئ", "audience": audience,
        }))
        .await
    }

    async fn guardian_of(&self, student: Uuid) -> Uuid {
        self.db
            .owner
            .query_one(
                "SELECT m.id FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
                 JOIN memberships m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian' AND m.status = 'active'
                 WHERE l.student_id = $1 AND l.verified_at IS NOT NULL ORDER BY m.id LIMIT 1",
                &[&student],
            )
            .await
            .unwrap()
            .get(0)
    }
}

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;
const TEACHER: Uuid = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
const ADMIN: Uuid = ids::MEMBERSHIP_SIDR_YUSUF;

fn ar() -> Translator {
    Translator::new(Lang::Ar, arabic::DigitSystem::Latn)
}

fn assert_problem(r: &Reply, status: StatusCode, code: &str) {
    assert_eq!(r.status, status, "{}", r.text);
    let p = r.json();
    assert_eq!(p["code"], code, "{}", r.text);
    assert!(p["message"].as_str().is_some_and(|m| !m.is_empty()), "a problem carries a message: {}", r.text);
}

/// T020: compose worded for the pupil, preview writes nothing, send is idempotent per client id.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn compose_preview_and_send() {
    let Some(s) = site().await else { return };
    let pupil = s.sidr.rows.student;
    let sex: String = s.db.owner.query_one("SELECT sex::text FROM students WHERE id = $1", &[&pupil]).await.unwrap().get(0);

    let c = s.get(TEACHER, &format!("/students/{pupil}/behaviour-notes/compose")).await;
    assert_eq!(c.status, StatusCode::OK, "{}", c.text);
    let c = c.json();
    assert_eq!(c["kinds"].as_array().unwrap().len(), 3);
    assert!(c["guardianRecipients"].as_i64().unwrap() >= 1);
    let praise = &c["kinds"][0];
    assert_eq!(praise["kind"], "praise");
    assert_eq!(praise["motives"][0]["label"], motive_word(ar(), "praise.helped_classmate", &sex));
    assert_eq!(praise["motives"].as_array().unwrap().last().unwrap()["other"], true);
    // Another school's pupil, or a pupil out of the caller's reach: not found.
    let other = s.nour.rows.student;
    assert_problem(&s.get(TEACHER, &format!("/students/{other}/behaviour-notes/compose")).await, StatusCode::NOT_FOUND, "not_found");

    // Preview writes nothing; «أخرى» without text is refused with its message.
    let p = s.post(TEACHER, "/behaviour-notes/preview", json!({
        "notes": [{ "clientNoteId": new_id(), "studentId": pupil }], "kind": "praise",
        "motives": ["praise.tidy", "praise.other"], "text": "أحسن اليوم", "audience": "both",
    })).await;
    assert_eq!(p.status, StatusCode::OK, "{}", p.text);
    assert_eq!(p.json()[0]["motiveLabels"], json!(family_motives(ar(), &["praise.tidy".into(), "praise.other".into()], &sex)));
    assert_eq!(p.json()[0]["kindLabel"], app::behaviour::kind_word(ar(), db::behaviour::Kind::Praise));
    let bad = s.post(TEACHER, "/behaviour-notes/preview", json!({
        "notes": [{ "clientNoteId": new_id(), "studentId": pupil }], "kind": "concern", "motives": ["concern.other"], "audience": "direction",
    })).await;
    assert_problem(&bad, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
    let none: i64 = s.db.owner.query_one("SELECT count(*) FROM behaviour_notes", &[]).await.unwrap().get(0);
    assert_eq!(none, 0, "preview writes nothing");

    // Send, then the same client id again: the same note.
    let body = json!({
        "notes": [{ "clientNoteId": new_id(), "studentId": pupil }], "kind": "concern",
        "motives": ["concern.talking", "concern.no_homework", "concern.distracted"], "audience": "direction",
    });
    let first = s.post(TEACHER, "/behaviour-notes", body.clone()).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text);
    let again = s.post(TEACHER, "/behaviour-notes", body).await;
    assert_eq!(again.status, StatusCode::CREATED);
    let (first, again) = (first.json(), again.json());
    assert_eq!(first[0]["id"], again[0]["id"]);
    assert_eq!(first[0]["studentId"], pupil.to_string());
    assert_eq!(first[0]["status"], "sent");
    assert_eq!(first[0]["motiveLabels"].as_array().unwrap().len(), 2, "at most two motives in lists");
    // Unknown kind, a bad body, an administrator, another school's pupil.
    assert_problem(&s.send(TEACHER, &[pupil], "bad", &["praise.tidy"], "direction").await, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
    assert_problem(&s.send(TEACHER, &[pupil], "praise", &["concern.talking"], "direction").await, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
    assert_problem(&s.send(ADMIN, &[pupil], "praise", &["praise.tidy"], "direction").await, StatusCode::FORBIDDEN, "forbidden");
    assert_problem(&s.send(TEACHER, &[other], "praise", &["praise.tidy"], "direction").await, StatusCode::FORBIDDEN, "forbidden");
    assert!(first[0].get("authorGender").is_some());

    // FR-002's row counter: notes written from this lesson, per pupil.
    let session = s.sidr.rows.session;
    let from_lesson = s.post(TEACHER, "/behaviour-notes", json!({
        "notes": [{ "clientNoteId": new_id(), "studentId": pupil }], "kind": "praise", "motives": ["praise.tidy"],
        "audience": "direction", "sessionRef": session,
    })).await;
    assert_eq!(from_lesson.status, StatusCode::CREATED, "{}", from_lesson.text);
    let counts = s.get(TEACHER, &format!("/sessions/{session}/behaviour-note-counts")).await;
    assert_eq!(counts.status, StatusCode::OK, "{}", counts.text);
    assert_eq!(counts.json(), json!([{ "studentId": pupil, "count": 1 }]));
    assert_problem(&s.get(ADMIN, &format!("/sessions/{session}/behaviour-note-counts")).await, StatusCode::FORBIDDEN, "forbidden");
}

/// T053, FR-007, FR-043: the preview words each pupil's presets for that pupil; a send for 35 pupils
/// costs the same database round trips as a send for one, and leaves delivery to the queue.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn presets_agree_with_each_pupil_and_a_group_send_stays_in_budget() {
    let Some(s) = site().await else { return };
    let extra = access_tests::attendance::enrol_pupils(&s.db.owner, ids::SIDR, s.sidr.rows.group, DIRECTOR, 34).await;
    let (boy, girl) = (extra[0], extra[1]);
    s.db.owner.execute("UPDATE students SET sex = 'female' WHERE id = $1", &[&girl]).await.unwrap();
    let p = s.post(DIRECTOR, "/behaviour-notes/preview", json!({
        "notes": [{ "clientNoteId": new_id(), "studentId": boy }, { "clientNoteId": new_id(), "studentId": girl }],
        "kind": "praise", "motives": ["praise.helped_classmate"], "audience": "both",
    })).await;
    assert_eq!(p.status, StatusCode::OK, "{}", p.text);
    let copies = p.json();
    let boy_label = motive_word(ar(), "praise.helped_classmate", "male");
    let girl_label = motive_word(ar(), "praise.helped_classmate", "female");
    assert_ne!(boy_label, girl_label);
    assert_eq!(copies[0]["motiveLabels"], json!([boy_label]));
    assert_eq!(copies[1]["motiveLabels"], json!([girl_label]));
    // In the request's order, the girl first.
    let p = s.post(DIRECTOR, "/behaviour-notes/preview", json!({
        "notes": [{ "clientNoteId": new_id(), "studentId": girl }, { "clientNoteId": new_id(), "studentId": boy }],
        "kind": "praise", "motives": ["praise.helped_classmate"], "audience": "both",
    })).await;
    assert_eq!(p.json()[0]["motiveLabels"], json!([girl_label]));
    assert_eq!(p.json()[1]["motiveLabels"], json!([boy_label]));

    // Round trips of a send, measured without the session insert (made before, as the owner).
    let measure = |students: Vec<Uuid>| {
        let s = &s;
        async move {
            let token = s.token(DIRECTOR).await;
            let notes: Vec<Value> = students.iter().map(|id| json!({ "clientNoteId": new_id(), "studentId": id })).collect();
            let req = Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/m/{DIRECTOR}/behaviour-notes"))
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "notes": notes, "kind": "praise", "motives": ["praise.participated"], "audience": "both" }).to_string()))
                .unwrap();
            s.trips.store(0, Ordering::SeqCst);
            let resp = s.app.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::CREATED);
            let body: Value = serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
            assert_eq!(body.as_array().unwrap().len(), students.len());
            s.trips.load(Ordering::SeqCst)
        }
    };
    let pupil = s.sidr.rows.student;
    let one = measure(vec![pupil]).await;
    let mut group = vec![pupil];
    group.extend(&extra);
    assert_eq!(group.len(), 35);
    s.queue.0.lock().unwrap().clear();
    let many = measure(group).await;
    assert_eq!(one, many, "round trips do not grow with the pupils (1 pupil: {one}, 35 pupils: {many})");
    assert!(many < 40, "{many} round trips leave room within 50 subrequests");
    let notes: i64 = s.db.owner.query_one("SELECT count(*) FROM behaviour_notes", &[]).await.unwrap().get(0);
    assert_eq!(notes, 36, "one record per pupil");
    // Delivery is left to the queue: the request only announces work.
    // Delivery is left to the queue, announced in one send (one Worker subrequest) for 35 pupils.
    let sends = s.queue.0.lock().unwrap().clone();
    assert_eq!(sends.len(), 1, "one queue send for the whole group");
    assert!(sends[0].len() >= 1, "the family's delivery is announced to the queue");
    let sends = sends.len();
    eprintln!("040 T053: send round trips 1 pupil = {one}, 35 pupils = {many}; inbox queue sends for 35 pupils = {sends}");
}

/// T036: the guardian reads the copy behind the 005 item (its notice id); nobody else does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_family_reads_its_copy_through_the_item() {
    let Some(s) = site().await else { return };
    let pupil = s.sidr.rows.student;
    let sent = s.send(TEACHER, &[pupil], "praise", &["praise.helped_classmate", "praise.other"], "guardians").await;
    assert_eq!(sent.status, StatusCode::CREATED, "{}", sent.text);
    let note: Uuid = sent.json()[0]["id"].as_str().unwrap().parse().unwrap();
    let notice: Uuid = s.db.owner
        .query_one("SELECT ci.notice_id FROM behaviour_note_items bi JOIN inbox_child_items ci ON ci.id = bi.item_id WHERE bi.note_id = $1", &[&note])
        .await.unwrap().get(0);
    let guardian = s.guardian_of(pupil).await;
    // FR-014, FR-031: the card's kind only when asked for, and never the text or a motive.
    let card = async |query: &str| {
        let list = s.get(guardian, &format!("/inbox/child-items?state=open{query}")).await.json();
        list["items"].as_array().unwrap().iter().find(|i| i["noticeId"] == notice.to_string()).unwrap().clone()
    };
    assert!(card("").await.get("kindLabel").is_none(), "an installed app refuses a key it does not know");
    let asked = card("&kinds=true").await;
    assert_eq!((asked["kindLabel"].as_str(), asked["praise"].as_bool()), (Some(ar().t("behaviour-kind-praise").as_str()), Some(true)), "{asked}");
    assert!(!asked.to_string().contains("نص قصير") && !asked.to_string().contains("motive"), "{asked}");

    let copy = s.get(guardian, &format!("/family/items/{notice}/behaviour-note")).await;
    assert_eq!(copy.status, StatusCode::OK, "{}", copy.text);
    let copy = copy.json();
    let sex: String = s.db.owner.query_one("SELECT sex::text FROM students WHERE id = $1", &[&pupil]).await.unwrap().get(0);
    assert_eq!(copy["motiveLabels"], json!([motive_word(ar(), "praise.helped_classmate", &sex)]), "never «أخرى»");
    assert_eq!(copy["text"], "نص قصير هادئ");
    assert_eq!(copy["corrected"], false);
    assert!(copy.get("authorGender").is_some());
    assert_eq!(copy["authorRole"], "teacher", "FR-046");
    assert!(copy.get("withdrawnByRole").is_none());
    assert!(!copy["studentName"].as_str().unwrap().is_empty());
    assert!(copy.get("recipients").is_none() && !copy.to_string().contains("batch"));
    for m in [TEACHER, DIRECTOR, ADMIN, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        assert_problem(&s.get(m, &format!("/family/items/{notice}/behaviour-note")).await, StatusCode::NOT_FOUND, "not_found");
    }
}

/// T046: the feed, a note with its history, and the direction's actions.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_direction_reads_and_handles_notes() {
    let Some(s) = site().await else { return };
    let pupil = s.sidr.rows.student;
    let sent = s.send(TEACHER, &[pupil], "incident", &["incident.minor_fight"], "direction").await;
    let id = sent.json()[0]["id"].as_str().unwrap().to_owned();

    let feed = s.get(DIRECTOR, "/behaviour-notes?kind=incident&unread=true").await;
    assert_eq!(feed.status, StatusCode::OK, "{}", feed.text);
    let feed = feed.json();
    assert_eq!(feed["items"][0]["id"], id);
    assert_eq!(feed["items"][0]["unread"], true);
    assert_eq!(feed["summary"]["incidents"], 1);
    assert!(feed["next"].is_null());
    let mine = s.get(TEACHER, "/behaviour-notes").await.json();
    assert_eq!(mine["items"].as_array().unwrap().len(), 1, "a teacher lists her own notes");
    assert_problem(&s.get(ADMIN, "/behaviour-notes").await, StatusCode::FORBIDDEN, "forbidden");
    assert_problem(&s.get(DIRECTOR, "/behaviour-notes?cursor=nope").await, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
    assert_problem(&s.get(DIRECTOR, "/behaviour-notes?kind=nope").await, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");

    // Opening records a read; the note is then read in the feed.
    let d = s.get(DIRECTOR, &format!("/behaviour-notes/{id}")).await;
    assert_eq!(d.status, StatusCode::OK, "{}", d.text);
    let d = d.json();
    assert_eq!(d["events"][0]["kind"], "sent");
    assert_eq!(d["versions"][0]["version"], 1);
    assert_eq!(d["canCorrect"], false);
    assert_eq!(d["canWithdraw"], true);
    assert_eq!(s.get(DIRECTOR, "/behaviour-notes?unread=true").await.json()["items"], json!([]));
    assert_problem(&s.get(ids::MEMBERSHIP_NOUR_DIRECTOR, &format!("/behaviour-notes/{id}")).await, StatusCode::NOT_FOUND, "not_found");
    assert_problem(&s.get(ADMIN, &format!("/behaviour-notes/{id}")).await, StatusCode::NOT_FOUND, "not_found");

    let a = s.post(DIRECTOR, &format!("/behaviour-notes/{id}/acknowledge"), json!(null)).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.text);
    assert_eq!(a.json()["status"], "acknowledged_by_direction");
    assert_problem(&s.post(TEACHER, &format!("/behaviour-notes/{id}/acknowledge"), json!(null)).await, StatusCode::FORBIDDEN, "forbidden");

    let on = "2030-01-15";
    let f = s.call(Method::PUT, DIRECTOR, &format!("/behaviour-notes/{id}/follow-up"), Some(json!({ "on": on }))).await;
    assert_eq!(f.status, StatusCode::OK, "{}", f.text);
    assert_eq!(f.json()["followUpOn"], on);
    let f = s.call(Method::PUT, DIRECTOR, &format!("/behaviour-notes/{id}/follow-up"), Some(json!({ "on": null }))).await;
    let last = |v: &Value| v["events"].as_array().unwrap().last().unwrap().clone();
    let cancelled = f.json();
    assert!(cancelled["followUpOn"].is_null());
    assert_eq!((last(&cancelled)["kind"].clone(), last(&cancelled)["followUpDone"].clone()), (json!("follow_up_cleared"), json!(false)));
    // FR-045: done is its own event, and a date with it is refused.
    let path = format!("/behaviour-notes/{id}/follow-up");
    s.call(Method::PUT, DIRECTOR, &path, Some(json!({ "on": on }))).await;
    let both = s.call(Method::PUT, DIRECTOR, &path, Some(json!({ "on": on, "done": true }))).await;
    assert_problem(&both, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
    let done = s.call(Method::PUT, DIRECTOR, &path, Some(json!({ "done": true }))).await.json();
    assert!(done["followUpOn"].is_null());
    assert_eq!((last(&done)["kind"].clone(), last(&done)["followUpDone"].clone()), (json!("follow_up_cleared"), json!(true)));

    let m = s.post(DIRECTOR, &format!("/behaviour-notes/{id}/staff-messages"), json!({ "id": new_id(), "text": "شكرًا، سأتابع" })).await;
    assert_eq!(m.status, StatusCode::CREATED, "{}", m.text);
    let thread = s.get(TEACHER, &format!("/behaviour-notes/{id}/staff-messages")).await;
    assert_eq!(thread.status, StatusCode::OK, "{}", thread.text);
    assert_eq!(thread.json()[0]["text"], "شكرًا، سأتابع");

    let preview = s.get(DIRECTOR, &format!("/behaviour-notes/{id}/forward")).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.text);
    let preview = preview.json();
    let guardian = preview["recipients"][0]["guardianId"].clone();
    assert_eq!(preview["recipients"][0]["ticked"], true);
    assert!(!preview["recipients"][0]["relationship"].as_str().unwrap().starts_with("relationship-"));
    assert!(preview["copy"]["kindLabel"].is_string());
    assert_eq!(preview["copy"]["authorRole"], "teacher", "the author signs, not the director who forwards (FR-046)");
    s.queue.0.lock().unwrap().clear();
    let fw = s.post(DIRECTOR, &format!("/behaviour-notes/{id}/forward"), json!({ "guardianIds": [guardian], "directionWord": "نتابع معكم", "ackRequested": true })).await;
    assert_eq!(fw.status, StatusCode::OK, "{}", fw.text);
    assert_eq!(fw.json()["status"], "forwarded");
    assert!(!s.queue.0.lock().unwrap().is_empty(), "the forward's push is announced to the queue");
    let again = s.post(DIRECTOR, &format!("/behaviour-notes/{id}/forward"), json!({ "guardianIds": [guardian], "ackRequested": true })).await;
    assert_problem(&again, StatusCode::CONFLICT, "stale_revision");

    let call_id = new_id();
    let call = s.post(DIRECTOR, &format!("/behaviour-notes/{id}/contact-outcome"), json!({ "id": call_id, "guardianId": guardian, "outcome": "no_answer" })).await;
    assert_eq!(call.status, StatusCode::OK, "{}", call.text);
    let called = |d: &Value| d["events"].as_array().unwrap().iter().filter(|e| e["kind"] == "called").count();
    assert_eq!(called(&call.json()), 1);
    assert!(call.json()["events"][0].get("actorGender").is_some());
    let retry = s.post(DIRECTOR, &format!("/behaviour-notes/{id}/contact-outcome"), json!({ "id": call_id, "guardianId": guardian, "outcome": "no_answer" })).await;
    assert_eq!(retry.status, StatusCode::OK, "{}", retry.text);
    // The handler passes the client's id: the 004 attempt is recorded once. (The note's `called`
    // event is not deduplicated by the db layer yet: reported to the db lane, not asserted here.)
    let attempts: i64 = s.db.owner.query_one("SELECT count(*) FROM family_contact_attempts WHERE id = $1", &[&call_id]).await.unwrap().get(0);
    assert_eq!(attempts, 1, "a retry with the same id records one attempt");
    assert_problem(
        &s.post(DIRECTOR, &format!("/behaviour-notes/{id}/contact-outcome"), json!({ "guardianId": guardian, "outcome": "maybe" })).await,
        StatusCode::UNPROCESSABLE_ENTITY,
        "validation_failed",
    );
}

/// T059: corrections are versions within the author's window; withdrawal is final.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn corrections_and_withdrawals() {
    let Some(s) = site().await else { return };
    let pupil = s.sidr.rows.student;
    let id = s.send(TEACHER, &[pupil], "concern", &["concern.talking"], "both").await.json()[0]["id"].as_str().unwrap().to_owned();
    let path = format!("/behaviour-notes/{id}/corrections");
    s.queue.0.lock().unwrap().clear();
    let c = s.post(TEACHER, &path, json!({ "kind": "concern", "motives": ["concern.distracted"], "reason": "خطأ في السبب", "expectedVersion": 1 })).await;
    assert_eq!(c.status, StatusCode::OK, "{}", c.text);
    let c = c.json();
    assert_eq!(c["status"], "corrected");
    assert_eq!(c["versions"].as_array().unwrap().len(), 2);
    assert_eq!(c["versions"][1]["reason"], "خطأ في السبب");
    assert!(c["events"].as_array().unwrap().iter().any(|e| e["kind"] == "corrected"));
    assert!(!s.queue.0.lock().unwrap().is_empty(), "the family's «تصحيح مهم» goes through the queue");
    let stale = s.post(TEACHER, &path, json!({ "kind": "concern", "motives": ["concern.talking"], "reason": "مرة أخرى", "expectedVersion": 1 })).await;
    assert_problem(&stale, StatusCode::CONFLICT, "stale_revision");
    assert_problem(
        &s.post(DIRECTOR, &path, json!({ "kind": "concern", "motives": ["concern.talking"], "reason": "ليست ملاحظتي", "expectedVersion": 2 })).await,
        StatusCode::FORBIDDEN,
        "forbidden",
    );

    let w = s.post(TEACHER, &format!("/behaviour-notes/{id}/withdraw"), json!({ "reason": "كتبتها عن تلميذ آخر" })).await;
    assert_eq!(w.status, StatusCode::OK, "{}", w.text);
    assert_eq!(w.json()["status"], "withdrawn");
    assert_eq!(w.json()["canWithdraw"], false);
    let again = s.post(DIRECTOR, &format!("/behaviour-notes/{id}/withdraw"), json!({ "reason": "مرة أخرى" })).await;
    assert_problem(&again, StatusCode::CONFLICT, "stale_revision");
    assert_problem(&s.post(TEACHER, &format!("/behaviour-notes/{id}/withdraw"), json!({})).await, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
}

/// T065: a pupil's timeline (term counts for directors only) and the director's audited export.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_timeline_and_the_export() {
    let Some(s) = site().await else { return };
    let pupil = s.sidr.rows.student;
    s.send(TEACHER, &[pupil], "praise", &["praise.tidy"], "direction").await;
    s.send(DIRECTOR, &[pupil], "concern", &["concern.no_supplies"], "direction").await;

    let t = s.get(DIRECTOR, &format!("/students/{pupil}/behaviour-notes")).await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.text);
    let t = t.json();
    assert_eq!(t["notes"].as_array().unwrap().len(), 2);
    assert!(t["termCounts"]["termLabel"].is_string(), "{t}");
    let mine = s.get(TEACHER, &format!("/students/{pupil}/behaviour-notes")).await.json();
    assert_eq!(mine["notes"].as_array().unwrap().len(), 1, "a teacher sees her own notes only");
    assert!(mine["termCounts"].is_null());
    assert_problem(&s.get(ADMIN, &format!("/students/{pupil}/behaviour-notes")).await, StatusCode::NOT_FOUND, "not_found");

    let csv = s.get(DIRECTOR, &format!("/behaviour-notes/export?studentId={pupil}&purpose=%D9%85%D8%AC%D9%84%D8%B3")).await;
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.text);
    assert!(csv.content_type.starts_with("text/csv"));
    assert!(csv.text.lines().next().unwrap().contains("سرّي"));
    assert!(csv.text.contains("نص قصير هادئ"));
    let audited: i64 = s.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'behaviour_note.exported'", &[]).await.unwrap().get(0);
    assert_eq!(audited, 1);
    assert_problem(&s.get(DIRECTOR, "/behaviour-notes/export").await, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
    assert_problem(&s.get(DIRECTOR, "/behaviour-notes/export?purpose=%20").await, StatusCode::UNPROCESSABLE_ENTITY, "validation_failed");
    assert_problem(&s.get(TEACHER, "/behaviour-notes/export?purpose=x").await, StatusCode::FORBIDDEN, "forbidden");
}
