//! Feature 004 T003: the budget spike of research R16 (quickstart V31).
//!
//! Runs the three hot statements of feature 004 against the 001 to 004 fixtures on a scratch database
//! (`DATABASE_URL_OWNER`), through the real request context (`app.begin_request`), and prints, per
//! statement group: the round trips (`begin_request` counts one, every statement one; BEGIN and COMMIT are
//! pipelined with the first and last statement and are listed apart) and the CPU of the client side in
//! microseconds (the thread's on-CPU time from `/proc/thread-self/schedstat`, which covers parameter
//! encoding, row decoding and the JSON the handler builds; the database's own time is not the Worker's).
//!
//! Exit status 1 when a figure is above the budget (5 round trips, 5 ms CPU), so it can gate CI.
//!
//! Run: `DATABASE_URL_OWNER=postgres://postgres@localhost:54329/postgres cargo run -p register-budget`

use std::cell::Cell;
use std::fs;

use access_tests::attendance::{Who, act_as, enrol_pupils, seed_both_schools, start};
use access_tests::new_id;
use chrono::{DateTime, Utc};
use db::tokio_postgres::types::{ToSql, Type};
use db::tokio_postgres::{Row, Transaction};
use uuid::Uuid;

/// The counting wrapper: every statement of a request goes through it.
struct Counting<'a> {
    tx: &'a Transaction<'a>,
    trips: Cell<usize>,
}

impl<'a> Counting<'a> {
    fn new(tx: &'a Transaction<'a>) -> Self {
        Counting { tx, trips: Cell::new(0) }
    }
    async fn query(&self, sql: &str, params: &[(&(dyn ToSql + Sync), Type)]) -> Vec<Row> {
        self.trips.set(self.trips.get() + 1);
        self.tx.query_typed(sql, params).await.unwrap_or_else(|e| panic!("{e}: {:?}\n{sql}", e.as_db_error()))
    }
}

/// On-CPU nanoseconds of this thread.
fn cpu_ns() -> u64 {
    fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split_whitespace().next().and_then(|n| n.parse().ok())).unwrap_or(0)
}

struct Figure {
    name: &'static str,
    trips: usize,
    cpu_us: u64,
}

const MAX_TRIPS: usize = 5;
const MAX_CPU_US: u64 = 5_000;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let Some(db) = start().await else {
        eprintln!("register-budget: DATABASE_URL_OWNER is not set");
        std::process::exit(2);
    };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let school = seed::ids::SIDR;

    // A roster of 25 on the covered group: 24 more pupils beside the fixture's one.
    let mut roster = vec![sidr.rows.student];
    roster.extend(enrol_pupils(&db.owner, school, sidr.rows.group, sidr.rows.created_by, 24).await);

    let mut figures = Vec::new();

    // 1. The register fetch (teacher of record = Amina): context, one query for the session, register, access,
    //    settings and teacher of record, one for the roster and the marks of 25 pupils.
    {
        let mut app = db.app().await;
        let start = cpu_ns();
        let request = act_as(&db, &mut app, Who::Amina).await;
        let c = Counting::new(&request.tx);
        let head = c
            .query(
                "SELECT s.id, s.group_id, s.session_date, s.status::text, tor.staff_id, tor.source, r.id, r.status::text, r.revision, r.due_at, \
                        a.release_policy::text, a.correction_window_teaching_days, a.session_grace_minutes, \
                        (tor.staff_id IN (SELECT st.id FROM staff st JOIN memberships m ON m.school_id = st.school_id AND m.person_id = st.person_id \
                                           WHERE m.id = $2)) AS mine \
                   FROM sessions s \
                   JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id \
                   LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
                   CROSS JOIN attendance_settings a \
                  WHERE s.id = $1",
                &[(&sidr.rows.session, Type::UUID), (&Who::Amina.membership(), Type::UUID)],
            )
            .await;
        assert_eq!(head.len(), 1);
        let body = c
            .query(
                "SELECT coalesce(jsonb_agg(jsonb_build_object('id', e.student_id, 'name', coalesce(p.name_ar, p.name_latin), 'mark', m.mark) ORDER BY p.name_ar), '[]'::jsonb) \
                   FROM sessions s \
                   JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on) \
                   JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
                   JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
                   LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
                   LEFT JOIN attendance_marks m ON m.school_id = r.school_id AND m.register_id = r.id AND m.student_id = st.id \
                  WHERE s.id = $1",
                &[(&sidr.rows.session, Type::UUID)],
            )
            .await;
        let json: serde_json::Value = body[0].get(0);
        assert_eq!(json.as_array().map(Vec::len), Some(25));
        let _ = serde_json::to_string(&json).unwrap();
        let trips = c.trips.get() + 1; // begin_request
        let cpu_us = (cpu_ns() - start) / 1_000;
        figures.push(Figure { name: "register fetch (25 pupils)", trips, cpu_us });
    }

    // 2. A sync that submits: context, one CTE that creates the register and upserts 25 marks, one CTE that
    //    submits it and writes the audit row, the receipt and the outbox rows.
    {
        let mut app = db.app().await;
        let start = cpu_ns();
        let request = act_as(&db, &mut app, Who::Amina).await;
        let c = Counting::new(&request.tx);
        let (register, batch, now): (Uuid, Uuid, DateTime<Utc>) = (new_id(), new_id(), Utc::now());
        let marks: Vec<&str> = (0..25).map(|i| if i % 9 == 0 { "absent" } else { "present" }).collect();
        let ids: Vec<Uuid> = (0..25).map(|_| new_id()).collect();
        let times: Vec<DateTime<Utc>> = vec![now; 25];
        let written = c
            .query(
                "WITH reg AS ( \
                     INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
                     SELECT $1, app.current_school_id(), s.id, s.group_id, s.session_date, 'session', $4, now() + interval '1 hour' \
                       FROM sessions s WHERE s.id = $2 \
                     ON CONFLICT (school_id, session_id) DO UPDATE SET revision = registers.revision + 1 \
                     RETURNING id, revision), \
                 mk AS ( \
                     INSERT INTO attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, batch_id) \
                     SELECT u.id, app.current_school_id(), reg.id, u.student, u.mark::attendance_mark, $4, u.at, $3 \
                       FROM reg, unnest($5::uuid[], $6::uuid[], $7::text[], $8::timestamptz[]) AS u (id, student, mark, at) \
                     ON CONFLICT (school_id, register_id, student_id) DO UPDATE SET mark = EXCLUDED.mark, marked_at = EXCLUDED.marked_at, batch_id = EXCLUDED.batch_id \
                     RETURNING id) \
                 SELECT reg.id, reg.revision, (SELECT count(*) FROM mk) FROM reg",
                &[
                    (&register, Type::UUID),
                    (&sidr.rows.session, Type::UUID),
                    (&batch, Type::UUID),
                    (&Who::Amina.membership(), Type::UUID),
                    (&ids, Type::UUID_ARRAY),
                    (&roster, Type::UUID_ARRAY),
                    (&marks, Type::TEXT_ARRAY),
                    (&times, Type::TIMESTAMPTZ_ARRAY),
                ],
            )
            .await;
        assert_eq!(written[0].get::<_, i64>(2), 25);
        let submitted = c
            .query(
                "WITH sub AS ( \
                     UPDATE registers SET status = 'submitted', roster_size = 25, submitted_at = now(), submitted_by = $2, submitted_batch_id = $3, \
                                          released_at = now(), release_kind = 'automatic', revision = revision + 1 \
                      WHERE school_id = app.current_school_id() AND session_id = $1 AND status = 'in_progress' \
                      RETURNING id), \
                 rc AS ( \
                     INSERT INTO register_syncs (school_id, batch_id, session_id, kind, request_hash, response, received_by) \
                     SELECT app.current_school_id(), $3, $1, 'marks', decode(repeat('ab', 32), 'hex'), '{}'::jsonb, $2 FROM sub RETURNING batch_id), \
                 au AS ( \
                     INSERT INTO audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action, entity_type, entity_id, changes, request_id) \
                     SELECT app.current_school_id(), 'user', $4, $2, 'register.submit', 'register', sub.id, '{}'::jsonb, $5 FROM sub RETURNING id), \
                 ob AS ( \
                     INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) \
                     SELECT app.uuid_v7(), app.current_school_id(), 'attendance.visible', 'attendance.visible:' || sub.id || ':' || $3, \
                            jsonb_build_object('register_id', sub.id::text) FROM sub RETURNING id) \
                 SELECT (SELECT count(*) FROM sub), (SELECT count(*) FROM rc), (SELECT count(*) FROM au), (SELECT count(*) FROM ob)",
                &[
                    (&sidr.rows.session, Type::UUID),
                    (&Who::Amina.membership(), Type::UUID),
                    (&batch, Type::UUID),
                    (&request.actor.account_id, Type::UUID),
                    (&request.request_id, Type::UUID),
                ],
            )
            .await;
        let counts: Vec<i64> = (0..4).map(|i| submitted[0].get(i)).collect();
        assert_eq!(counts, vec![1, 1, 1, 1], "the submit CTE wrote its rows");
        let trips = c.trips.get() + 1;
        let cpu_us = (cpu_ns() - start) / 1_000;
        request.commit().await.expect("commit");
        figures.push(Figure { name: "sync with submit (25 marks)", trips, cpu_us });
    }

    // 3. A cover decision that changes an assignment: context, one CTE that supersedes the decision, ends its
    //    assignment, inserts the new decision and assignment, the audit row and the outbox row.
    {
        let mut app = db.app().await;
        let start = cpu_ns();
        let request = act_as(&db, &mut app, Who::Coordinator).await;
        let c = Counting::new(&request.tx);
        let (decision, assignment) = (new_id(), new_id());
        let done = c
            .query(
                "WITH old AS ( \
                     UPDATE cover_decisions SET superseded_at = now(), end_cause = 'replaced' \
                      WHERE school_id = app.current_school_id() AND id = $1 AND superseded_at IS NULL RETURNING id, session_id, absence_id), \
                 ended AS ( \
                     UPDATE cover_assignments a SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' \
                       FROM old WHERE a.school_id = app.current_school_id() AND a.decision_id = old.id AND a.ended_at IS NULL RETURNING a.id), \
                 dec AS ( \
                     INSERT INTO cover_decisions (id, school_id, session_id, absence_id, kind, change_reason, decided_by, supersedes_id) \
                     SELECT $3, app.current_school_id(), old.session_id, old.absence_id, 'assigned', 'تغيير', $2, old.id FROM old RETURNING id, session_id, absence_id), \
                 asg AS ( \
                     INSERT INTO cover_assignments (id, school_id, decision_id, session_id, substitute_staff_id) \
                     SELECT $4, app.current_school_id(), dec.id, dec.session_id, $5 FROM dec RETURNING id), \
                 au AS ( \
                     INSERT INTO audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action, entity_type, entity_id, changes, request_id) \
                     SELECT app.current_school_id(), 'user', $6, $2, 'cover.decide', 'cover_decision', dec.id, '{}'::jsonb, $7 FROM dec RETURNING id), \
                 ob AS ( \
                     INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) \
                     SELECT app.uuid_v7(), app.current_school_id(), 'cover.decided', 'cover.decided:' || dec.id, \
                            jsonb_build_object('decision_id', dec.id::text, 'session_id', dec.session_id::text, 'absence_id', dec.absence_id::text) FROM dec RETURNING id) \
                 SELECT (SELECT count(*) FROM old), (SELECT count(*) FROM ended), (SELECT count(*) FROM dec), (SELECT count(*) FROM asg), (SELECT count(*) FROM au), (SELECT count(*) FROM ob)",
                &[
                    (&sidr.decision, Type::UUID),
                    (&Who::Coordinator.membership(), Type::UUID),
                    (&decision, Type::UUID),
                    (&assignment, Type::UUID),
                    (&seed::scheduling::staff::ids::STAFF_SIDR_SAID, Type::UUID),
                    (&request.actor.account_id, Type::UUID),
                    (&request.request_id, Type::UUID),
                ],
            )
            .await;
        let counts: Vec<i64> = (0..6).map(|i| done[0].get(i)).collect();
        assert_eq!(counts, vec![1, 1, 1, 1, 1, 1], "the decision CTE wrote its rows");
        let trips = c.trips.get() + 1;
        let cpu_us = (cpu_ns() - start) / 1_000;
        figures.push(Figure { name: "cover decision (change)", trips, cpu_us });
    }

    println!("{:<34} {:>12} {:>10}", "statement group", "round trips", "CPU us");
    let mut over = false;
    for f in &figures {
        println!("{:<34} {:>12} {:>10}", f.name, f.trips, f.cpu_us);
        over |= f.trips > MAX_TRIPS || f.cpu_us > MAX_CPU_US;
    }
    println!("budget: at most {MAX_TRIPS} round trips (begin_request included, BEGIN and COMMIT pipelined) and {MAX_CPU_US} us of CPU");
    // Drop TestDb on a blocking thread so this current_thread runtime keeps driving spawned
    // tokio_postgres connection tasks to close their sockets cleanly (even before exit(1)).
    let _ = tokio::task::spawn_blocking(move || drop(db)).await;
    if over {
        eprintln!("register-budget: a figure is over the budget");
        std::process::exit(1);
    }
}
