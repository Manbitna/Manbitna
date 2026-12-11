//! Self check-in (feature 020). A mark recorded by a scan is a draft the teacher always overrides
//! (T025, T026; research R5), whatever the clocks say, and the register read tells where it came from
//! (T010).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use domain::attendance::check_in::{Code, CodeKind, format_code, step_of};
use seed::ids;
use seed::scheduling::groups::ids as groups;
use uuid::Uuid;
use seed::scheduling::staff::ids as staff;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::AttendanceSite;
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_teacher_of_record_gets_a_key_and_only_while_the_register_is_open() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let path = format!("/sessions/{session}/register");

    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    let key = &reg["check_in"];
    assert_eq!(key["phone_key"].as_str().map(str::len), Some(44), "{reg}");
    assert!(key["window_opens_at"].as_str() < key["window_closes_at"].as_str());

    let office = site.api(Who::Director, Method::GET, &path, None).await;
    assert_eq!(office.status, StatusCode::OK, "{}", office.body);
    assert!(office.json().get("check_in").is_none(), "the office gets no key");

    let set = |on: bool| format!("UPDATE attendance_settings SET self_check_in = {on}");
    site.db.owner.batch_execute(&set(false)).await.unwrap();
    assert!(site.api(Who::Amina, Method::GET, &path, None).await.json().get("check_in").is_none(), "turned off");
    site.db.owner.batch_execute(&set(true)).await.unwrap();

    let roster: Vec<String> =
        reg["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let now = Utc::now().to_rfc3339();
    let ops: Vec<_> =
        roster.iter().map(|s| json!({"op_id": new_id(), "student_id": s, "mark": "present", "marked_at": now})).collect();
    let body = json!({"batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now, "student_ids": roster}});
    let sent = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(body)).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert!(site.api(Who::Amina, Method::GET, &path, None).await.json().get("check_in").is_none(), "submitted");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_key_follows_the_cover_and_never_leaves_the_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let path = format!("/sessions/{session}/register");
    let key_for = |who: Who| {
        let (site, path) = (&site, path.clone());
        async move {
            let reply = site.api(who, Method::GET, &path, None).await;
            (reply.status, reply.json().get("check_in").map(|k| k["teacher_membership_id"].clone()))
        }
    };
    let mine = |who: Who| Some(json!(who.membership()));

    assert_eq!(key_for(Who::Amina).await.1, mine(Who::Amina));
    assert!(key_for(Who::Afternoon).await.1.is_none(), "another teacher");
    assert_eq!(key_for(Who::NourDirector).await, (StatusCode::NOT_FOUND, None), "a second school");
    // Daily mode: only the day's first session carries the group's register, so only it carries a key.
    let later = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             SELECT $1, school_id, group_id, session_date, TIME '13:00', TIME '14:00', teacher_id, status, source \
               FROM sessions WHERE id = $2",
            &[&later, &session],
        )
        .await
        .unwrap();
    let reply = site.api(Who::Amina, Method::GET, &format!("/sessions/{later}/register"), None).await;
    assert!(reply.json().get("check_in").is_none(), "not the anchor: {}", reply.body);

    let absence = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({
                "starts_at": format!("{today}T00:00:00+01:00"),
                "ends_at": format!("{today}T23:59:00+01:00"),
            })),
        )
        .await;
    assert_eq!(absence.status, StatusCode::CREATED, "{}", absence.body);
    let absence = absence.json()["id"].as_str().unwrap().to_string();
    let confirmed = site.api(Who::Coordinator, Method::POST, &format!("/absences/{absence}/confirm"), None).await;
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.body);
    let assign = |substitute: Uuid, previous: Value| {
        json!({
            "absence_id": absence, "expected_decision_id": previous, "kind": "assigned",
            "substitute_staff_id": substitute, "override_reason": "تغطية للاختبار", "change_reason": "تبديل المعلم"
        })
    };

    let cover = format!("/sessions/{session}/cover");
    let first = site.api(Who::Coordinator, Method::PUT, &cover, Some(assign(staff::STAFF_SIDR_KHALED, Value::Null))).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(key_for(Who::Morning).await.1, mine(Who::Morning), "the current substitute");
    assert!(key_for(Who::Amina).await.1.is_none(), "the covered teacher");

    let next = assign(staff::STAFF_SIDR_SAID, first.json()["id"].clone());
    let replaced = site.api(Who::Coordinator, Method::PUT, &cover, Some(next)).await;
    assert_eq!(replaced.status, StatusCode::OK, "{}", replaced.body);
    assert_eq!(key_for(Who::Afternoon).await.1, mine(Who::Afternoon));
    assert!(key_for(Who::Morning).await.1.is_none(), "an ended cover");

    site.db.owner.execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'holiday' WHERE id = $1", &[&session]).await.unwrap();
    assert!(key_for(Who::Afternoon).await.1.is_none(), "a cancelled session");
}

/// A session today whose scan window is open now, in daily mode the group's only one.
async fn open_session(site: &AttendanceSite, group: Uuid, date: NaiveDate) -> Uuid {
    open_session_of(site, group, date, staff::STAFF_SIDR_AMINA).await
}

async fn open_session_of(site: &AttendanceSite, group: Uuid, date: NaiveDate, teacher: Uuid) -> Uuid {
    let id = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             SELECT $1, $2, $3, $4, \
                    CASE WHEN n.t < TIME '00:05' THEN TIME '00:00' ELSE n.t - interval '5 minutes' END, \
                    CASE WHEN n.t > TIME '22:59' THEN TIME '23:59' ELSE n.t + interval '1 hour' END, $5, 'scheduled', 'one_off' \
               FROM (SELECT date_trunc('minute', now() AT TIME ZONE 'Africa/Algiers')::time AS t) n",
            &[&id, &ids::SIDR, &group, &date, &teacher],
        )
        .await
        .unwrap();
    id
}

/// The text of a phone code as `teacher`'s phone would show it `offset` steps from now.
fn phone_code(session: Uuid, teacher: Who, step: i64) -> String {
    let key = app::check_in::phone_key(SECRET, ids::SIDR, session, teacher.membership());
    let mac = app::check_in::mac(&key, CodeKind::Phone, session, Some(step));
    format_code(&Code { kind: CodeKind::Phone, session, teacher: Some(teacher.membership()), step: Some(step), mac })
}

fn print_code(school: Uuid, session: Uuid) -> String {
    let key = app::check_in::print_key(SECRET, school, session);
    let mac = app::check_in::mac(&key, CodeKind::Print, session, None);
    format_code(&Code { kind: CodeKind::Print, session, teacher: None, step: None, mac })
}

fn now_step() -> i64 {
    step_of(Utc::now())
}

async fn scan(site: &AttendanceSite, code: &str) -> String {
    let body = json!({"scan_id": new_id(), "code": code, "scanned_at": Utc::now().to_rfc3339()});
    let reply = site.api(Who::Omar, Method::POST, "/check-ins", Some(body)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    reply.json()["outcome"].as_str().unwrap().to_string()
}

async fn count(site: &AttendanceSite, sql: &str) -> i64 {
    site.db.owner.query_one(sql, &[]).await.unwrap().get(0)
}

/// The site, today, Omar's pupil id, his group and a group he is not in.
async fn omar() -> Option<(AttendanceSite, NaiveDate, Uuid, Uuid, Uuid)> {
    let site = AttendanceSite::start().await?;
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let row = site
        .db
        .owner
        .query_one(
            "SELECT st.id, ge.group_id FROM memberships m \
               JOIN students st ON st.school_id = m.school_id AND st.person_id = m.person_id \
               JOIN group_enrolments ge ON ge.school_id = st.school_id AND ge.student_id = st.id \
                AND ge.starts_on <= $2 AND (ge.ends_on IS NULL OR $2 < ge.ends_on) \
              WHERE m.id = $1 LIMIT 1",
            &[&Who::Omar.membership(), &today],
        )
        .await
        .expect("Omar is enrolled");
    let (student, group): (Uuid, Uuid) = (row.get(0), row.get(1));
    let other = [groups::SIDR_FIRST_A, groups::SIDR_THIRD_A].into_iter().find(|g| *g != group).unwrap();
    Some((site, today, student, group, other))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scan_records_presence_once_and_never_over_the_teacher() {
    let Some((site, today, student, group, other)) = omar().await else { return };
    let session = open_session(&site, group, today).await;

    let body = json!({"scan_id": new_id(), "code": phone_code(session, Who::Amina, now_step()), "scanned_at": Utc::now().to_rfc3339()});
    for who in [Who::Amina, Who::AminaGuardian, Who::Director] {
        let reply = site.api(who, Method::POST, "/check-ins", Some(body.clone())).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{who:?}: {}", reply.body);
    }

    // A verified guardian of Omar who receives attendance updates.
    let (person, guardian) = (new_id(), new_id());
    site.db
        .owner
        .batch_execute(&format!(
            "INSERT INTO persons (id, school_id, name_ar, name_search) VALUES ('{person}', '{s}', 'ولي', 'ولي'); \
             INSERT INTO guardians (id, school_id, person_id, contact_language, created_by) \
               SELECT '{guardian}', '{s}', '{person}', 'ar', created_by FROM students WHERE id = '{student}'; \
             INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                                         can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, \
                                         verification_document, created_by) \
               SELECT '{link}', '{s}', '{guardian}', '{student}', 'uncle', 8, true, false, false, \
                      DATE '2020-01-01', 'test', now(), created_by, 'id_card', created_by FROM students WHERE id = '{student}';",
            s = ids::SIDR,
            link = new_id(),
        ))
        .await
        .unwrap();

    // Refusals open no register.
    assert_eq!(scan(&site, "MB1.T.nonsense").await, "invalid");
    assert_eq!(scan(&site, &print_code(ids::NOUR, session)).await, "invalid", "made for another school");
    assert_eq!(scan(&site, &phone_code(session, Who::Amina, now_step() - 12)).await, "expired", "a forwarded photo");
    assert_eq!(scan(&site, &phone_code(session, Who::Afternoon, now_step())).await, "not_in_charge");
    let elsewhere = open_session_of(&site, other, today, staff::STAFF_SIDR_SAID).await;
    assert_eq!(scan(&site, &print_code(ids::SIDR, elsewhere)).await, "not_on_roster");
    let ahead = json!({"scan_id": new_id(), "code": print_code(ids::SIDR, session), "scanned_at": (Utc::now() + Duration::minutes(5)).to_rfc3339()});
    assert_eq!(site.api(Who::Omar, Method::POST, "/check-ins", Some(ahead)).await.json()["outcome"], "invalid", "from the future");
    let past = open_session(&site, group, today - Duration::days(1)).await;
    assert_eq!(scan(&site, &print_code(ids::SIDR, past)).await, "expired", "after the grace");
    site.db.owner.batch_execute("UPDATE attendance_settings SET self_check_in = false").await.unwrap();
    assert_eq!(scan(&site, &print_code(ids::SIDR, session)).await, "disabled");
    site.db.owner.batch_execute("UPDATE attendance_settings SET self_check_in = true").await.unwrap();
    let registers = format!("SELECT count(*) FROM registers WHERE session_id = '{session}'");
    assert_eq!(count(&site, &registers).await, 0);

    let first = site.api(Who::Omar, Method::POST, "/check-ins", Some(body.clone())).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.json()["outcome"], "accepted", "{}", first.body);
    assert!(first.json()["session"]["group_label"].is_string());
    let replay = site.api(Who::Omar, Method::POST, "/check-ins", Some(body.clone())).await;
    assert_eq!(replay.json(), first.json(), "a replay answers the same");
    let attempts = format!("SELECT count(*) FROM check_in_attempts WHERE session_id = '{session}' AND outcome = 'accepted'");
    assert_eq!(count(&site, &attempts).await, 1);
    let mut changed = body.clone();
    changed["code"] = json!(print_code(ids::SIDR, session));
    let reused = site.api(Who::Omar, Method::POST, "/check-ins", Some(changed)).await;
    assert_eq!(reused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", reused.body);
    assert_eq!(reused.json()["code"], "scan_id_reused");
    assert_eq!(scan(&site, &print_code(ids::SIDR, session)).await, "already_recorded");
    assert_eq!(count(&site, "SELECT count(*) FROM attendance_outbox WHERE kind = 'attendance.arrived'").await, 1);
    // The daily purge keeps attempts for 120 days.
    let rows = "SELECT count(*) FROM check_in_attempts";
    let before = count(&site, rows).await;
    site.db
        .owner
        .batch_execute(
            "INSERT INTO check_in_attempts SELECT (jsonb_populate_record(a, jsonb_build_object( \
                    'id', app.uuid_v7(), 'scan_id', app.uuid_v7(), 'received_at', now() - interval '121 days'))).* \
               FROM check_in_attempts a LIMIT 1",
        )
        .await
        .unwrap();
    app::jobs::purge_register_syncs(&site.jobs_db(), Utc::now().timestamp_millis() as u64).await.unwrap();
    assert_eq!(count(&site, rows).await, before, "only the old row is gone");
    // The arrival reaches the flagged guardians' inbox, once however often it is consumed.
    let event: Uuid = site.db.owner.query_one("SELECT id FROM attendance_outbox WHERE kind = 'attendance.arrived'", &[]).await.unwrap().get(0);
    let message = app::jobs::EventsMessage { school_id: ids::SIDR, outbox_ids: vec![event] };
    let now_ms = Utc::now().timestamp_millis() as u64;
    for _ in 0..2 {
        app::inbox::attendance::project(&site.jobs_db(), &message, now_ms).await.unwrap();
    }
    let flagged = format!(
        "SELECT count(DISTINCT g.person_id) FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
          WHERE l.student_id = '{student}' AND l.verified_at IS NOT NULL AND l.receives_attendance \
            AND daterange(l.starts_on, l.ends_on) @> current_date"
    );
    let told = format!(
        "SELECT count(*) FROM inbox_recipients r JOIN inbox_notices n ON n.id = r.notice_id WHERE n.attendance_event_id = '{event}'"
    );
    let guardians = count(&site, &flagged).await;
    assert!(guardians > 0);
    assert_eq!(count(&site, &told).await, guardians);
    let row = site
        .db
        .owner
        .query_one(
            "SELECT v.body, g.label FROM inbox_notices n \
               JOIN inbox_notice_revisions v ON v.notice_id = n.id \
               JOIN sessions s ON s.id = $2 JOIN groups g ON g.id = s.group_id \
              WHERE n.attendance_event_id = $1",
            &[&event, &session],
        )
        .await
        .unwrap();
    let (text, label): (String, String) = (row.get(0), row.get(1));
    assert!(text.contains(&label), "{text}");
    assert!(!text.contains(", ,") && !text.contains("، يوم  "), "an empty fact: {text}");
    eprintln!("arrival notice: {text}");

    let path = format!("/sessions/{session}/register");
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    assert_eq!(entry(&reg, &student.to_string())["source"], "check_in_phone", "{reg}");

    // The teacher decides: later scans write nothing.
    let now = Utc::now().to_rfc3339();
    let op = json!({"op_id": new_id(), "student_id": student, "mark": "absent", "marked_at": now});
    let sent = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(json!({"batch_id": new_id(), "ops": [op]}))).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert_eq!(scan(&site, &print_code(ids::SIDR, session)).await, "already_taken");

    let roster: Vec<Value> = reg["roster"].as_array().unwrap().iter().map(|r| r["student_id"].clone()).collect();
    let ops: Vec<_> = roster.iter().map(|s| json!({"op_id": new_id(), "student_id": s, "mark": "present", "marked_at": now})).collect();
    let submit = json!({"batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now, "student_ids": roster}});
    let sent = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(submit)).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert_eq!(scan(&site, &print_code(ids::SIDR, session)).await, "closed", "submitted");
    site.db
        .owner
        .execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'holiday' WHERE id = $1", &[&elsewhere])
        .await
        .unwrap();
    assert_eq!(scan(&site, &print_code(ids::SIDR, elsewhere)).await, "closed", "cancelled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_substitutes_code_counts_only_for_the_time_they_were_in_charge() {
    let Some((site, today, _, group, _)) = omar().await else { return };
    let session = open_session(&site, group, today).await;
    let absence = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({"starts_at": format!("{today}T00:00:00+01:00"), "ends_at": format!("{today}T23:59:00+01:00")})),
        )
        .await;
    assert_eq!(absence.status, StatusCode::CREATED, "{}", absence.body);
    let absence = absence.json()["id"].as_str().unwrap().to_string();
    let confirmed = site.api(Who::Coordinator, Method::POST, &format!("/absences/{absence}/confirm"), None).await;
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.body);
    let assign = |substitute: Uuid, previous: Value| {
        json!({"absence_id": absence, "expected_decision_id": previous, "kind": "assigned",
               "substitute_staff_id": substitute, "override_reason": "تغطية للاختبار", "change_reason": "تبديل المعلم"})
    };
    let cover = format!("/sessions/{session}/cover");
    let first = site.api(Who::Coordinator, Method::PUT, &cover, Some(assign(staff::STAFF_SIDR_KHALED, Value::Null))).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let shown_while_in_charge = phone_code(session, Who::Morning, now_step());
    let next = assign(staff::STAFF_SIDR_SAID, first.json()["id"].clone());
    let replaced = site.api(Who::Coordinator, Method::PUT, &cover, Some(next)).await;
    assert_eq!(replaced.status, StatusCode::OK, "{}", replaced.body);

    // Two steps ahead: shown after the replacement, still within the 60 s tolerance.
    assert_eq!(scan(&site, &phone_code(session, Who::Morning, now_step() + 2)).await, "not_in_charge");
    assert_eq!(scan(&site, &phone_code(session, Who::Amina, now_step() + 2)).await, "not_in_charge");
    // A scan queued offline while they were in charge still counts.
    assert_eq!(scan(&site, &shown_while_in_charge).await, "accepted");
}

const SECRET: &str = "fictional-check-in-secret";

fn entry(register: &Value, student: &str) -> Value {
    register["roster"].as_array().unwrap().iter().find(|r| r["student_id"] == student).unwrap().clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teachers_mark_beats_a_self_recorded_one_even_when_it_is_older() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let path = format!("/sessions/{session}/register");
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    let student = reg["roster"][0]["student_id"].as_str().unwrap().to_string();
    assert_eq!(entry(&reg, &student)["source"], Value::Null);

    // The teacher marks one pupil, which creates the register; then that row becomes a scan's.
    let sync = |mark: &str, at: chrono::DateTime<Utc>| {
        json!({"batch_id": new_id(), "ops": [{"op_id": new_id(), "student_id": student, "mark": mark, "marked_at": at.to_rfc3339()}]})
    };
    let first = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(sync("late", Utc::now()))).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    assert_eq!(entry(&reg, &student)["source"], "teacher");
    // A scan's row, inserted as the owner (the source of a teacher's row cannot go back).
    site.db
        .owner
        .batch_execute(&format!(
            "BEGIN; SELECT app.begin_school_maintenance(school_id) FROM attendance_marks WHERE student_id = '{student}' LIMIT 1; \
             UPDATE attendance_marks SET mark = 'present', source = 'check_in_phone', marked_at = now(), received_at = now() \
              WHERE student_id = '{student}'; COMMIT;"
        ))
        .await
        .unwrap();
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    assert_eq!(entry(&reg, &student)["source"], "check_in_phone");

    // The teacher's offline mark was tapped an hour before the scan and still wins.
    let older = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(sync("absent", Utc::now() - Duration::hours(1)))).await;
    assert_eq!(older.status, StatusCode::OK, "{}", older.body);
    assert!(older.json()["conflicts"].as_array().is_none_or(Vec::is_empty), "{}", older.body);
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    assert_eq!((&entry(&reg, &student)["mark"], &entry(&reg, &student)["source"]), (&json!("absent"), &json!("teacher")));
}
