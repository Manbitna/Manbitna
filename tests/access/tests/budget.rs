//! Budget checks for feature 003 (T119; research R14, R15; quickstart V25):
//!
//! 1. A 14-day reconcile on a 200-slot fixture stays at most 300 rows and 5 round trips (R14: 4).
//! 2. Each hot read (teacher home, teacher week, guardian/student family week, office today,
//!    timetable editor load) stays within the round-trip and row budgets of research R14.
//! 3. The timetable editor page stays at most 30 KB compressed JavaScript (and its island ≤ 4 KB).
//!
//! Round trips are measured on the PostgreSQL v3 wire through a local TCP proxy (`'Q'` simple query
//! and `'S'` sync messages sent by the client), so `BEGIN`, `begin_request`/`begin_job`, every query
//! and `COMMIT` are counted with zero mocking and no changes to production code.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use access_tests::{TestDb, new_id};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use db::context::{begin_job, begin_request};
use db::timetable::reads::{self, Reach};
use db::timetable::{reconcile, slots};
use db::tokio_postgres::config::{Host, SslMode};
use db::tokio_postgres::{Client, Config, NoTls};
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::staff::ids as staff;
use seed::students::ids as people;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

/// A local TCP proxy in front of PostgreSQL that counts frontend round-trip terminators (`'Q'`
/// simple query, `'S'` extended-query Sync) on the connection.
struct WireCounter {
    client: Client,
    trips: Arc<AtomicUsize>,
    _task: tokio::task::JoinHandle<()>,
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn people_013_directory_round_trips_are_constant_for_thirty_rows() {
    let Some(db) = TestDb::start().await else { return };
    let mut wire = WireCounter::connect(db.app_config()).await;
    let req = db.act_as(&mut wire.client, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut measured = Vec::new();
    for limit in [1, 30] {
        wire.trips.store(0, Ordering::SeqCst);
        let (rows, facets) = db::persons::list_people_with_facets(&req.tx, &db::persons::PeopleQuery { limit, ..Default::default() }).await.unwrap();
        assert_eq!(rows.len() as i64, limit);
        assert!(facets.all >= 30);
        measured.push(wire.trips.load(Ordering::SeqCst));
    }
    assert_eq!(measured, vec![3, 3], "counts/page, memberships, grants: no per-row read");
}

impl WireCounter {
    async fn connect(base: &Config) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind proxy");
        let addr = listener.local_addr().unwrap();
        let trips = Arc::new(AtomicUsize::new(0));
        let upstream = base.clone();
        let counter = trips.clone();

        let task = tokio::spawn(async move {
            let Ok((inbound, _)) = listener.accept().await else {
                return;
            };
            let host = upstream.get_hosts().first().cloned().expect("postgres host");
            let port = upstream.get_ports().first().copied().unwrap_or(5432);
            match host {
                Host::Tcp(h) => {
                    let out = TcpStream::connect((h.as_str(), port)).await.expect("connect upstream tcp");
                    pump(inbound, out, counter).await;
                }
                #[cfg(unix)]
                Host::Unix(dir) => {
                    let out = tokio::net::UnixStream::connect(dir.join(format!(".s.PGSQL.{port}"))).await.expect("connect upstream unix");
                    pump(inbound, out, counter).await;
                }
            }
        });

        let mut proxied = Config::new();
        proxied.host("127.0.0.1").port(addr.port()).ssl_mode(SslMode::Disable);
        if let Some(u) = base.get_user() {
            proxied.user(u);
        }
        if let Some(p) = base.get_password() {
            proxied.password(p);
        }
        if let Some(d) = base.get_dbname() {
            proxied.dbname(d);
        }
        let (client, conn) = proxied.connect(NoTls).await.expect("connect via wire counter");
        tokio::spawn(async move {
            let _ = conn.await;
        });
        Self { client, trips, _task: task }
    }

    fn reset(&self) {
        self.trips.store(0, Ordering::SeqCst);
    }

    fn count(&self) -> usize {
        self.trips.load(Ordering::SeqCst)
    }
}

async fn pump<U: AsyncRead + AsyncWrite + Unpin>(inbound: TcpStream, outbound: U, trips: Arc<AtomicUsize>) {
    let (mut c_read, mut c_write) = tokio::io::split(inbound);
    let (mut s_read, mut s_write) = tokio::io::split(outbound);

    let c2s = async {
        // Startup phase: one length-prefixed StartupMessage (possibly preceded by an 8-byte SSLRequest).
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
            let is_ssl_request = len == 8 && body == 80877103u32.to_be_bytes();
            if !is_ssl_request {
                break;
            }
        }
        // Regular v3 messages: 1-byte tag + 4-byte length (including the 4 length bytes) + payload.
        let mut hdr = [0u8; 5];
        while c_read.read_exact(&mut hdr).await.is_ok() {
            let tag = hdr[0];
            let len = u32::from_be_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
            let mut body = vec![0u8; len.saturating_sub(4)];
            if c_read.read_exact(&mut body).await.is_err() {
                return;
            }
            if tag == b'Q' || tag == b'S' {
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

struct PilotFixture {
    timetable_id: Uuid,
    today: NaiveDate,
    window_from: NaiveDate,
    window_to: NaiveDate,
    teaching_day: NaiveDate,
    student_membership: Uuid,
}

/// Builds a 200-slot published regular timetable on Sidr (pilot scale of plan.md / research R4:
/// 40 groups across Term 1 and Term 2, 150 active weekly slots in Term 1 + 50 in Term 2 = 200 slots
/// total, so a 14-day window inside Term 1 evaluates all 200 slots and produces 300 rows).
async fn seed_200_slot_fixture(db: &TestDb) -> PilotFixture {
    let o = &db.owner;
    let today: NaiveDate = o.query_one("SELECT (now() AT TIME ZONE timezone)::date FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let window_from = today + Duration::days(1);
    let window_to = window_from + Duration::days(14);

    // 15 rooms + 15 extra teachers (teacher 0 is Amina, who teaches group 0 only so her upcoming list stays ≤ 10).
    let mut room_ids = Vec::with_capacity(15);
    for i in 0..15 {
        let id = new_id();
        o.execute("INSERT INTO rooms (id, school_id, campus_id, name) VALUES ($1, $2, $3, $4)", &[&id, &ids::SIDR, &ids::CAMPUS_SIDR, &format!("قاعة ميزانية {i}")]).await.unwrap();
        room_ids.push(id);
    }

    let mut teacher_ids = vec![staff::STAFF_SIDR_AMINA];
    for i in 1..16 {
        let (person_id, staff_id) = (new_id(), new_id());
        let name = format!("أستاذ ميزانية {i}");
        db::persons::insert_person(o, ids::SIDR, &db::persons::NewPerson { id: person_id, name_ar: Some(&name), name_latin: None, email: None }).await.unwrap();
        o.execute("INSERT INTO staff (id, school_id, person_id, kind, starts_on, created_by) VALUES ($1, $2, $3, 'regular', $4, $5)", &[&staff_id, &ids::SIDR, &person_id, &(today - Duration::days(30)), &ids::MEMBERSHIP_SIDR_DIRECTOR])
            .await
            .unwrap();
        teacher_ids.push(staff_id);
    }

    // 40 groups: 30 in Term 1 (active during [window_from, window_to)), 10 in Term 2 (future term).
    let mut group_ids = Vec::with_capacity(40);
    for g in 0..40usize {
        let id = new_id();
        let term = if g < 30 { cal::SIDR_TERM_1 } else { cal::SIDR_TERM_2 };
        let teacher = if g == 0 { teacher_ids[0] } else { teacher_ids[1 + (g - 1) % 15] };
        o.execute(
            "INSERT INTO groups (id, school_id, term_id, programme_id, label, capacity, created_by) VALUES ($1, $2, $3, $4, $5, 30, $6)",
            &[&id, &ids::SIDR, &term, &cal::SIDR_FULL_TIME, &format!("مجموعة {g}"), &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        o.execute(
            "INSERT INTO teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&new_id(), &ids::SIDR, &id, &teacher, &(today - Duration::days(30)), &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        group_ids.push((id, teacher));
    }

    // Enrol Salma in group 0 (5 sessions/week) and give her a student membership for the student family-week read.
    o.execute(
        "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
        &[&new_id(), &ids::SIDR, &group_ids[0].0, &people::STUDENT_SALMA, &(today - Duration::days(30)), &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    let (student_account, student_membership) = (new_id(), new_id());
    o.execute("INSERT INTO accounts (id, email) VALUES ($1, 'salma.budget@example.test'::citext)", &[&student_account]).await.unwrap();
    o.execute(
        "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
         VALUES ($1, $2, $3, $4, 'student'::role, 'active', $5, $6)",
        &[&student_membership, &ids::SIDR, &people::PERSON_SALMA, &student_account, &(today - Duration::days(30)), &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();

    // One draft regular timetable with 200 non-clashing weekly slots (40 groups × 5 teaching days Sun–Thu),
    // then marked published (the slots guard forbids inserting slots after publish).
    let timetable_id = new_id();
    o.execute(
        "INSERT INTO timetables (id, school_id, kind, label, status, effective_from, created_by) \
         VALUES ($1, $2, 'regular', 'جدول الميزانية', 'draft', $3, $4)",
        &[&timetable_id, &ids::SIDR, &today, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();

    for (g, (group_id, teacher_id)) in group_ids.iter().enumerate() {
        let (room_id, hour) = if g == 0 {
            (room_ids[0], 11u32)
        } else {
            let slot_lane = (g - 1) % 15;
            let hour = 8 + ((g - 1) / 15) as u32;
            (room_ids[slot_lane], hour)
        };
        let start = NaiveTime::from_hms_opt(hour, 0, 0).unwrap();
        let end = NaiveTime::from_hms_opt(hour + 1, 0, 0).unwrap();
        for weekday in [7i16, 1, 2, 3, 4] {
            o.execute(
                "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11)",
                &[&new_id(), &ids::SIDR, &timetable_id, &new_id(), group_id, &weekday, &start, &end, teacher_id, &room_id, &ids::MEMBERSHIP_SIDR_DIRECTOR],
            )
            .await
            .unwrap();
        }
    }
    o.execute("UPDATE timetables SET status = 'published', published_at = now(), published_by = $2 WHERE id = $1", &[&timetable_id, &ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap();

    // First Sidr teaching day (Sun–Thu, ISO weekday 7 or 1..=4) inside the reconciled window.
    let mut teaching_day = window_from;
    while matches!(teaching_day.weekday().number_from_monday(), 5 | 6) {
        teaching_day += Duration::days(1);
    }

    PilotFixture { timetable_id, today, window_from, window_to, teaching_day, student_membership }
}

/// Starts a session token for `membership` via the owner connection (out-of-band, not counted).
async fn session_token(db: &TestDb, membership: Uuid) -> Vec<u8> {
    let raw = new_id().as_bytes().to_vec();
    let hash = {
        use sha2::{Digest, Sha256};
        Sha256::digest(&raw).to_vec()
    };
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '1 day' FROM memberships m WHERE m.id = $1",
            &[&membership, &hash],
        )
        .await
        .unwrap();
    hash
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconcile_and_hot_reads_stay_within_r14_budgets() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let fx = seed_200_slot_fixture(&db).await;

    let slot_count: i64 = db.owner.query_one("SELECT count(*) FROM timetable_slots WHERE timetable_id = $1 AND removed_at IS NULL", &[&fx.timetable_id]).await.unwrap().get(0);
    assert_eq!(slot_count, 200, "fixture must hold 200 weekly slots");

    let mut wire = WireCounter::connect(db.app_config()).await;

    // 1. 14-day reconcile on the 200-slot fixture: ≤ 300 rows and ≤ 5 round trips (R14: 4).
    wire.reset();
    let job = begin_job(&mut wire.client, ids::SIDR, new_id()).await.unwrap();
    let counts = reconcile::reconcile_window(&job.tx, fx.window_from, fx.window_to).await.unwrap();
    job.commit().await.unwrap();
    let trips = wire.count();
    let touched = counts.created + counts.updated + counts.withdrawn;
    assert_eq!(counts.created, 300, "150 active Term-1 slots × 2 weeks");
    assert!(touched <= 300, "14-day reconcile touched {touched} rows (budget ≤ 300)");
    assert!((1..=5).contains(&trips), "14-day reconcile used {trips} round trips (budget 1..=5)");

    // Idempotent second run on the same window: 0 rows touched, still ≤ 5 round trips.
    wire.reset();
    let job = begin_job(&mut wire.client, ids::SIDR, new_id()).await.unwrap();
    let again = reconcile::reconcile_window(&job.tx, fx.window_from, fx.window_to).await.unwrap();
    job.commit().await.unwrap();
    assert_eq!(again, reconcile::Counts::default());
    assert!((1..=5).contains(&wire.count()), "idempotent reconcile used {} round trips (budget 1..=5)", wire.count());

    // Pre-issue session hashes (not counted in request round trips).
    let director_hash = session_token(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher_hash = session_token(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let guardian_hash = session_token(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let student_hash = session_token(&db, fx.student_membership).await;

    // 2. Teacher home (next session & upcoming): R14 ≤ 4 round trips, ≤ 10 rows.
    wire.reset();
    let req = begin_request(&mut wire.client, &teacher_hash, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().unwrap();
    let upcoming = reads::teacher_upcoming(&req.tx, ids::PERSON_SIDR_AMINA, 8).await.unwrap();
    req.commit().await.unwrap();
    assert!(!upcoming.is_empty() && upcoming.len() <= 10, "teacher home returned {} rows (budget 1..=10)", upcoming.len());
    assert!((1..=4).contains(&wire.count()), "teacher home used {} round trips (budget 1..=4)", wire.count());

    // 3. Teacher week: R14 ≤ 4 round trips, ≤ 25 rows.
    wire.reset();
    let req = begin_request(&mut wire.client, &teacher_hash, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().unwrap();
    let week = reads::teacher_sessions(&req.tx, ids::PERSON_SIDR_AMINA, fx.window_from, fx.window_from + Duration::days(7)).await.unwrap();
    req.commit().await.unwrap();
    assert!(!week.is_empty() && week.len() <= 25, "teacher week returned {} rows (budget 1..=25)", week.len());
    assert!((1..=4).contains(&wire.count()), "teacher week used {} round trips (budget 1..=4)", wire.count());

    // 4. Family week (guardian): R14 ≤ 4 round trips, ≤ 30 rows.
    wire.reset();
    let req = begin_request(&mut wire.client, &guardian_hash, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, new_id()).await.unwrap().unwrap();
    let g_week = reads::family_week(&req.tx, ids::PERSON_SIDR_AMINA, Reach::Guardian, people::STUDENT_SALMA, fx.today, fx.window_from, fx.window_from + Duration::days(7)).await.unwrap().expect("guardian reaches Salma");
    req.commit().await.unwrap();
    assert!(!g_week.sessions.is_empty() && g_week.sessions.len() <= 30, "guardian week returned {} rows (budget 1..=30)", g_week.sessions.len());
    assert!((1..=4).contains(&wire.count()), "guardian week used {} round trips (budget 1..=4)", wire.count());

    // 5. Family week (student): R14 ≤ 4 round trips, ≤ 30 rows.
    wire.reset();
    let req = begin_request(&mut wire.client, &student_hash, fx.student_membership, new_id()).await.unwrap().unwrap();
    let s_week = reads::family_week(&req.tx, people::PERSON_SALMA, Reach::Student, people::STUDENT_SALMA, fx.today, fx.window_from, fx.window_from + Duration::days(7)).await.unwrap().expect("student reaches own week");
    req.commit().await.unwrap();
    assert!(!s_week.sessions.is_empty() && s_week.sessions.len() <= 30, "student week returned {} rows (budget 1..=30)", s_week.sessions.len());
    assert!((1..=4).contains(&wire.count()), "student week used {} round trips (budget 1..=4)", wire.count());

    // 6. Office "today": R14 ≤ 4 round trips, ≤ 60 rows.
    wire.reset();
    let req = begin_request(&mut wire.client, &director_hash, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let today_rows = reads::office_today(&req.tx, fx.teaching_day).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(today_rows.len(), 30, "30 active Term-1 slots on one teaching day");
    assert!(today_rows.len() <= 60, "office today returned {} rows (budget ≤ 60)", today_rows.len());
    assert!((1..=4).contains(&wire.count()), "office today used {} round trips (budget 1..=4)", wire.count());

    // 6b. Director home (012 T026, FR-040): every block in one statement, so BEGIN, begin_request,
    // the home and COMMIT stay within 4 round trips (the shell's context switcher adds the fifth).
    wire.reset();
    let req = begin_request(&mut wire.client, &director_hash, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let home = db::homes::office(&req, fx.teaching_day, chrono::Utc::now()).await.unwrap();
    req.commit().await.unwrap();
    assert!(home.groups.len() <= 8 && home.upcoming.len() <= 5 && home.contracts.len() <= 5, "home blocks stay summarised");
    assert!((1..=4).contains(&wire.count()), "director home used {} round trips (budget 1..=4)", wire.count());

    // 013 FR-025: batched previews and calendar metadata have constant query counts, not one per version.
    wire.reset();
    let req = begin_request(&mut wire.client, &director_hash, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let preview = slots::list_many(&req.tx, &[fx.timetable_id]).await.unwrap();
    let calendar = reads::week_calendar(&req, reads::CalendarViewer::Office, fx.window_from, fx.window_from + Duration::days(7), None).await.unwrap();
    assert_eq!(preview.len(), 200);
    assert_eq!(calendar.len(), 7);
    req.commit().await.unwrap();
    let baseline = wire.count();
    wire.reset();
    let req = begin_request(&mut wire.client, &director_hash, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let many_ids: Vec<_> = std::iter::once(fx.timetable_id).chain((0..100).map(|_| new_id())).collect();
    let new_ids: Vec<_> = many_ids.iter().skip(1).copied().collect();
    db.owner
        .execute(
            "INSERT INTO timetables (id, school_id, kind, label, effective_from, effective_to, created_by) \
         SELECT id, $2, 'special', 'مسودة اختبار 013', $4::date, $5::date, $3 FROM unnest($1::uuid[]) id",
            &[&new_ids, &ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR, &(fx.window_from + Duration::days(40)), &(fx.window_from + Duration::days(50))],
        )
        .await
        .unwrap();
    let preview = slots::list_many(&req.tx, &many_ids).await.unwrap();
    reads::week_calendar(&req, reads::CalendarViewer::Office, fx.window_from, fx.window_from + Duration::days(7), None).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(preview.len(), 200);
    assert_eq!(wire.count(), baseline, "the number of requested versions cannot add round trips");
    assert!(baseline <= 5, "two preview projections plus transaction context/commit: {baseline}");

    // 7. Timetable editor load (one version): R14 ≤ 4 round trips, ≤ 250 slots.
    wire.reset();
    let req = begin_request(&mut wire.client, &director_hash, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().unwrap();
    let editor_slots = slots::list(&req.tx, fx.timetable_id, fx.window_from).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(editor_slots.len(), 200, "editor loaded all 200 slots");
    assert!(editor_slots.len() <= 250, "editor load returned {} slots (budget ≤ 250)", editor_slots.len());
    assert!((1..=4).contains(&wire.count()), "editor load used {} round trips (budget 1..=4)", wire.count());
}

#[test]
fn editor_page_javascript_stays_within_30kb_compressed_budget() {
    let root = tokens::find_root(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("repo root");
    let report = tokens::budget::measure_shipped(&root).expect("budget measurement");

    let editor = report.lines.iter().find(|l| l.name.contains("/office/timetables/{id}")).expect("editor page JS budget line");
    assert!(editor.bytes <= tokens::budget::PAGE_JS_GZIP_MAX, "editor page JS is {} bytes compressed (budget ≤ {} bytes): {}", editor.bytes, tokens::budget::PAGE_JS_GZIP_MAX, editor.note);

    let island = report.lines.iter().find(|l| l.name.contains(tokens::budget::GRID_ISLAND)).expect("timetable-grid.js island budget line");
    assert!(island.bytes <= tokens::budget::GRID_ISLAND_GZIP_MAX, "timetable-grid.js is {} bytes compressed (budget ≤ {} bytes)", island.bytes, tokens::budget::GRID_ISLAND_GZIP_MAX);
}

/// 064 T015 (FR-052): a weekly swap reconciles its two slots to the end of the year in one statement.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_weekly_swap_reconciles_to_the_end_of_the_year_in_one_statement() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let fx = seed_200_slot_fixture(&db).await;
    let to = fx.window_from + Duration::days(365);
    // The fixture's term is short: the two lessons' groups run for a whole year. A group's period is fixed, so the
    // guard is off for this one write.
    db.owner.batch_execute("ALTER TABLE groups DISABLE TRIGGER USER").await.unwrap();
    db.owner
        .execute(
            "UPDATE groups SET active_until = $2 WHERE id IN (SELECT group_id FROM timetable_slots WHERE timetable_id = $1 AND weekday = 7 AND room_id = \
                 (SELECT room_id FROM timetable_slots WHERE timetable_id = $1 AND weekday = 7 AND start_time = '08:00' ORDER BY id LIMIT 1))",
            &[&fx.timetable_id, &to],
        )
        .await
        .unwrap();
    db.owner.batch_execute("ALTER TABLE groups ENABLE TRIGGER USER").await.unwrap();
    let mut wire = WireCounter::connect(db.app_config()).await;
    for (from, end) in domain::timetable::windows(fx.window_from, to) {
        let job = begin_job(&mut wire.client, ids::SIDR, new_id()).await.unwrap();
        reconcile::reconcile_window(&job.tx, from, end).await.unwrap();
        job.commit().await.unwrap();
    }

    // Two lessons of one teacher and room, 08:00 and 09:00, swap their times from the third week.
    let day = fx.window_from + Duration::days(14);
    let change = access_tests::timetable::owner_change(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let pair = db
        .owner
        .query(
            "SELECT a.id, b.id, a.slot_key, b.slot_key FROM timetable_slots a JOIN timetable_slots b \
                 ON b.timetable_id = a.timetable_id AND b.weekday = a.weekday AND b.room_id = a.room_id AND b.teacher_id = a.teacher_id \
              WHERE a.timetable_id = $1 AND a.weekday = 7 AND a.start_time = '08:00' AND b.start_time = '09:00' ORDER BY a.id LIMIT 1",
            &[&fx.timetable_id],
        )
        .await
        .unwrap();
    let (a, b): (Uuid, Uuid) = (pair[0].get(0), pair[0].get(1));
    let keys: [Uuid; 2] = [pair[0].get(2), pair[0].get(3)];
    db.owner.execute("UPDATE timetable_slots SET valid_to = $3, closed_by_change_id = $4 WHERE id IN ($1, $2)", &[&a, &b, &day, &change]).await.unwrap();
    for (of, times_of) in [(a, b), (b, a)] {
        db.owner
            .execute(
                "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by, valid_from, change_id) \
                 SELECT app.uuid_v7(), x.school_id, x.timetable_id, x.slot_key, x.group_id, x.weekday, y.start_time, y.end_time, x.teacher_id, x.room_id, x.created_by, x.updated_by, $3, $4 \
                   FROM timetable_slots x, timetable_slots y WHERE x.id = $1 AND y.id = $2",
                &[&of, &times_of, &day, &change],
            )
            .await
            .unwrap();
    }

    wire.reset();
    let job = begin_job(&mut wire.client, ids::SIDR, new_id()).await.unwrap();
    let started = std::time::Instant::now();
    let counts = reconcile::reconcile_slots(&job.tx, day, to, &keys).await.unwrap();
    let elapsed = started.elapsed();
    job.commit().await.unwrap();
    println!("weekly swap: {} sessions updated in {elapsed:?}, {} round trips", counts.updated, wire.count());
    assert!(counts.updated >= 90 && counts.created == 0 && counts.withdrawn == 0, "{counts:?}");
    assert!(wire.count() <= 5, "{} round trips", wire.count());
}

/// 064 T022 (FR-052): a confirmation is a handful of round trips whatever the number of weeks it reaches.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_confirmed_change_stays_within_its_round_trips() {
    use db::timetable_changes::apply::{self, Confirm};
    use db::timetable_changes::preview::{self, ChangeRequest};
    use db::timetable_changes::{Action, Scope};

    let Some(db) = TestDb::start().await else {
        return;
    };
    let (_, keys, sunday, _) = access_tests::timetable::published_sidr_week(&db, 7).await;
    let mut wire = WireCounter::connect(db.app_config()).await;
    let trips = wire.trips.clone();
    for (scope, start, end, budget) in [(Scope::Once, "12:00", "13:00", 15), (Scope::Weekly, "14:00", "15:00", 15)] {
        let lesson: Uuid = db
            .owner
            .query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday])
            .await
            .unwrap()
            .get(0);
        let time = |t: &str| chrono::NaiveTime::parse_from_str(t, "%H:%M").unwrap();
        let change = ChangeRequest { date: Some(sunday), start: Some(time(start)), end: Some(time(end)), ..ChangeRequest::new(Action::Move, lesson) };
        let req = db.act_as(&mut wire.client, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let shown = preview::preview(&req, &change).await.unwrap();
        trips.store(0, Ordering::SeqCst);
        let confirm = Confirm {
            client_id: new_id(),
            scope,
            notify_families: true,
            replace: false,
            fingerprints: shown.fingerprints,
            channel: "web",
            change_id: new_id(),
            publication_id: new_id(),
            assignment_id: new_id(),
        };
        apply::apply(&req, &change, &confirm).await.unwrap();
        let used = trips.load(Ordering::SeqCst);
        req.commit().await.unwrap();
        println!("{scope:?} confirmation: {used} round trips");
        assert!(used <= budget, "{scope:?}: {used} round trips (budget {budget})");
    }
}
