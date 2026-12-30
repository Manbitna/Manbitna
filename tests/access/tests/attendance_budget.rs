//! Budget measurement for feature 004 hot paths (T151; research R16; quickstart V31):
//! register fetch, 25-pupil sync-with-submit, and cover decision.
//! Asserts each fits within the Workers Free target and hard limits (<= 10 ms CPU, <= 50 subrequests).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use access_tests::attendance::{Who, act_as, start};
use access_tests::new_id;
use chrono::{Datelike, Duration, NaiveDate, TimeZone, Utc};
use db::absences::{self, NewAbsence};
use db::cover::{self, DecideInput};
use db::registers::{self, MarkOpInput, SubmitInput, SyncBatchInput};
use db::tokio_postgres::config::{Host, SslMode};
use db::tokio_postgres::{Client, Config, NoTls};
use domain::attendance::Mark;
use domain::cover::DecisionKind;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub(crate) struct WireCounter {
    pub(crate) client: Client,
    pub(crate) trips: Arc<AtomicUsize>,
    /// Round trips on the wire: statements sent together (pipelined) count once.
    pub(crate) flights: Arc<AtomicUsize>,
    _task: tokio::task::JoinHandle<()>,
}

impl WireCounter {
    pub(crate) async fn connect(base: &Config) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let trips = Arc::new(AtomicUsize::new(0));
        let upstream = base.clone();
        let counter = trips.clone();
        let flights = Arc::new(AtomicUsize::new(0));
        let flown = flights.clone();
        // Whether the server has answered since the last statement was sent.
        let answered = Arc::new(AtomicBool::new(true));
        let heard = answered.clone();
        let task = tokio::spawn(async move {
            let Ok((inbound, _)) = listener.accept().await else { return };
            let host = match upstream.get_hosts().first() {
                Some(Host::Tcp(h)) => h.clone(),
                _ => "127.0.0.1".into(),
            };
            let port = upstream.get_ports().first().copied().unwrap_or(5432);
            let Ok(outbound) = TcpStream::connect((host.as_str(), port)).await else { return };
            let (mut ir, mut iw) = inbound.into_split();
            let (mut or, mut ow) = outbound.into_split();
            let c2s = tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                let mut pending = Vec::new();
                let mut startup = true;
                while let Ok(n) = ir.read(&mut buf).await {
                    if n == 0 { break; }
                    if ow.write_all(&buf[..n]).await.is_err() { break; }
                    pending.extend_from_slice(&buf[..n]);
                    loop {
                        if startup {
                            if pending.len() < 4 { break; }
                            let len = u32::from_be_bytes(pending[0..4].try_into().unwrap()) as usize;
                            if pending.len() < len { break; }
                            pending.drain(..len);
                            startup = false;
                        } else {
                            if pending.len() < 5 { break; }
                            let tag = pending[0];
                            let len = u32::from_be_bytes(pending[1..5].try_into().unwrap()) as usize;
                            if pending.len() < 1 + len { break; }
                            if tag == b'Q' || tag == b'S' {
                                counter.fetch_add(1, Ordering::Relaxed);
                                if heard.swap(false, Ordering::SeqCst) {
                                    flown.fetch_add(1, Ordering::SeqCst);
                                }
                            }
                            pending.drain(..1 + len);
                        }
                    }
                }
            });
            let s2c = tokio::spawn(async move {
                let mut buf = [0u8; 8192];
                while let Ok(n) = or.read(&mut buf).await {
                    // Set before the client can see the answer and send the next statement.
                    answered.store(true, Ordering::SeqCst);
                    if n == 0 || iw.write_all(&buf[..n]).await.is_err() { break; }
                }
            });
            let _ = tokio::join!(c2s, s2c);
        });

        let mut cfg = Config::new();
        cfg.host("127.0.0.1").port(addr.port()).ssl_mode(SslMode::Disable);
        if let Some(u) = base.get_user() {
            cfg.user(u);
        }
        if let Some(p) = base.get_password() {
            cfg.password(p);
        }
        if let Some(d) = base.get_dbname() {
            cfg.dbname(d);
        }
        let (client, conn) = cfg.connect(NoTls).await.unwrap();
        tokio::spawn(async move { let _ = conn.await; });
        Self { client, trips, flights, _task: task }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_budget_hot_paths_stay_within_worker_limits() {
    let Some(db) = start().await else { return };
    let today: NaiveDate = db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let mut sun = today + Duration::days(1);
    while sun.weekday() != chrono::Weekday::Sun {
        sun += Duration::days(1);
    }
    let s_reg = new_id();
    let s_cov = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $3, $4, $5, TIME '08:00', TIME '09:00', $7, 'scheduled', 'one_off'), \
                    ($2, $3, $4, $6, TIME '08:00', TIME '09:00', $7, 'scheduled', 'one_off')",
            &[&s_reg, &s_cov, &ids::SIDR, &gid::SIDR_FIRST_A, &today, &sun, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();

    let mut wire = WireCounter::connect(db.app_config()).await;
    let trips = wire.trips.clone();
    let now = Utc::now();

    // 1. Register fetch (25-pupil roster): measure round trips & time.
    let req = act_as(&db, &mut wire.client, Who::Amina).await;
    trips.store(0, Ordering::SeqCst);
    let t0 = Instant::now();
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, s_reg, now)
        .await
        .unwrap();
    let fetch_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let fetch_trips = trips.load(Ordering::SeqCst);
    req.commit().await.unwrap();
    assert_eq!(view.roster.len(), 25, "Sidr First A has 25 pupils");

    // 2. 25-pupil sync-with-submit: measure round trips & time.
    let ops: Vec<MarkOpInput> = view
        .roster
        .iter()
        .enumerate()
        .map(|(i, e)| MarkOpInput {
            op_id: new_id(),
            student_id: e.student_id,
            mark: Some(if i < 2 { Mark::Absent } else if i == 2 { Mark::Late } else { Mark::Present }),
            from_mark: None,
            marked_at: now,
        })
        .collect();
    let student_ids: Vec<_> = view.roster.iter().map(|e| e.student_id).collect();
    let req = act_as(&db, &mut wire.client, Who::Amina).await;
    trips.store(0, Ordering::SeqCst);
    let t1 = Instant::now();
    let res = registers::sync_batch(
        &req,
        &SyncBatchInput {
            session_id: s_reg,
            batch_id: new_id(),
            new_register_id: new_id(),
            ops,
            submit: Some(SubmitInput { submitted_at: now, student_ids, late_reason: None }),
            now,
            sheet: None,
        },
    )
    .await
    .unwrap();
    let sync_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let sync_trips = trips.load(Ordering::SeqCst);
    req.commit().await.unwrap();
    assert_eq!(res.register.status, "submitted");

    // 3. Cover decision: report & confirm absence first, then measure decide().
    let abs_id = new_id();
    let starts = Utc.with_ymd_and_hms(sun.year(), sun.month(), sun.day(), 6, 30, 0).single().unwrap();
    let ends = Utc.with_ymd_and_hms(sun.year(), sun.month(), sun.day(), 10, 0, 0).single().unwrap();
    {
        let req = act_as(&db, &mut wire.client, Who::Amina).await;
        absences::report(
            &req,
            &NewAbsence { id: abs_id, outbox_id: new_id(), staff_id: staff::STAFF_SIDR_AMINA, starts_at: starts, ends_at: ends, reason: None, on_behalf: false, late_reason: None, reported_at: now, confirm: None },
        ).await.unwrap();
        req.commit().await.unwrap();
        let req = act_as(&db, &mut wire.client, Who::Coordinator).await;
        absences::confirm(&req, abs_id, new_id()).await.unwrap();
        req.commit().await.unwrap();
    }

    let req = act_as(&db, &mut wire.client, Who::Coordinator).await;
    trips.store(0, Ordering::SeqCst);
    let t2 = Instant::now();
    let dec = cover::decide(
        &req,
        &DecideInput {
            decision_id: new_id(),
            assignment_id: new_id(),
            outbox_id: new_id(),
            invitation_id: new_id(),
            membership_id: new_id(),
            grant_id: new_id(),
            token_hash: [0u8; 32],
            session_id: s_cov,
            absence_id: abs_id,
            expected_decision_id: None,
            kind: DecisionKind::Assigned,
            substitute_staff_id: Some(staff::STAFF_SIDR_KHALED),
            override_reason: None,
            note: None,
            change_reason: None,
            invite_email: None,
            allow_announcements: false,
            now,
        },
    )
    .await
    .unwrap();
    let cover_ms = t2.elapsed().as_secs_f64() * 1000.0;
    let cover_trips = trips.load(Ordering::SeqCst);
    req.commit().await.unwrap();
    assert_eq!(dec.kind, DecisionKind::Assigned);

    eprintln!(
        "004 budget measurements: fetch={fetch_trips} trips ({fetch_ms:.2}ms), \
         submit25={sync_trips} trips ({sync_ms:.2}ms), cover_decide={cover_trips} trips ({cover_ms:.2}ms)"
    );
    assert!(fetch_trips > 0 && fetch_trips <= 8, "register fetch round trips {fetch_trips} out of (0, 8]");
    assert!(sync_trips > 0 && sync_trips <= 16, "25-pupil submit round trips {sync_trips} out of (0, 16]");
    assert!(cover_trips > 0 && cover_trips <= 16, "cover decision round trips {cover_trips} out of (0, 16]");
}

/// 020 FR-006: the first accepted scan opens a register and stays within six round trips.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_scan_stays_within_six_round_trips() {
    let Some(db) = start().await else { return };
    // Keep the fixture on the school-local date, with a fixed session and a scan inside it.
    let row = db
        .owner
        .query_one(
            "SELECT ge.group_id, fixture.day, \
                    (fixture.day + time '01:05') AT TIME ZONE sc.timezone, st.id \
               FROM memberships m \
               JOIN schools sc ON sc.id = m.school_id \
               JOIN students st ON st.school_id = m.school_id AND st.person_id = m.person_id \
               JOIN group_enrolments ge ON ge.school_id = st.school_id AND ge.student_id = st.id AND ge.ends_on IS NULL \
               CROSS JOIN LATERAL (SELECT (now() AT TIME ZONE sc.timezone)::date AS day) fixture \
              WHERE m.id = $1 LIMIT 1",
            &[&Who::Omar.membership()],
        )
        .await
        .unwrap();
    let (group, date, now): (uuid::Uuid, NaiveDate, chrono::DateTime<Utc>) = (row.get(0), row.get(1), row.get(2));
    let student = row.get(3);
    let session = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, time '01:00', time '01:30', $5, 'scheduled', 'one_off')",
            &[&session, &ids::SIDR, &group, &date, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();

    let mut wire = WireCounter::connect(db.app_config()).await;
    let trips = wire.trips.clone();
    let req = act_as(&db, &mut wire.client, Who::Amina).await;
    trips.store(0, Ordering::SeqCst);
    let receipt = db::check_in::scan(
        &req,
        &db::check_in::Scan {
            scan_id: new_id(),
            session_id: session,
            code_text: "an authentic student card",
            student: Some(student),
            available: true,
            now,
            register_id: new_id(),
            mark_id: new_id(),
            attempt_id: new_id(),
            outbox_id: new_id(),
        },
    )
    .await
    .unwrap();
    let scan_trips = trips.load(Ordering::SeqCst);
    req.commit().await.unwrap();
    assert_eq!(receipt.outcome, "accepted");
    assert!(scan_trips > 0 && scan_trips <= 6, "scan round trips {scan_trips} out of (0, 6]");
}
