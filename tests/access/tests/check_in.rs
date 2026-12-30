//! Student attendance cards (020 FR-001, FR-004a, FR-005, FR-006 and FR-014).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use seed::ids;
use seed::scheduling::groups::ids as groups;
use uuid::Uuid;
use seed::scheduling::staff::ids as staff;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::AttendanceSite;
use serde_json::{Value, json};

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

fn card(school: Uuid, student: Uuid) -> String {
    app::check_in::card_code(SECRET, school, student)
}

fn scan_body(session: Uuid, code: &str) -> Value {
    json!({"scan_id": new_id(), "session_id": session, "code": code})
}

async fn scan(site: &AttendanceSite, operator: Who, session: Uuid, code: &str) -> String {
    let reply = site.api(operator, Method::POST, "/check-ins", Some(scan_body(session, code))).await;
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

    let code = card(ids::SIDR, student);
    let body = scan_body(session, &code);
    for who in [Who::Omar, Who::AminaGuardian, Who::NourDirector] {
        let reply = site.api(who, Method::POST, "/check-ins", Some(body.clone())).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{who:?}: {}", reply.body);
    }
    let unrelated = site.api(Who::Afternoon, Method::POST, "/check-ins", Some(body.clone())).await;
    assert_eq!(unrelated.status, StatusCode::FORBIDDEN, "{}", unrelated.body);

    let path = format!("/sessions/{session}/register");
    for who in [Who::Amina, Who::Director] {
        let reg = site.api(who, Method::GET, &path, None).await.json();
        assert_eq!(reg["can_scan_cards"], true, "{reg}");
        assert!(reg.get("check_in").is_none());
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
    assert_eq!(scan(&site, Who::Amina, session, "MB1.T.legacy").await, "invalid");
    assert_eq!(scan(&site, Who::Director, session, &card(ids::NOUR, student)).await, "invalid");
    let elsewhere = open_session_of(&site, other, today, staff::STAFF_SIDR_SAID).await;
    assert_eq!(scan(&site, Who::Director, elsewhere, &code).await, "not_on_roster");
    // Past the teacher's correction window (028 FR-027: before it, a late scan is still taken).
    let past = open_session(&site, group, today - Duration::days(30)).await;
    assert_eq!(scan(&site, Who::Amina, past, &code).await, "closed");
    site.db.owner.batch_execute("UPDATE attendance_settings SET self_check_in = false").await.unwrap();
    assert_eq!(scan(&site, Who::Amina, session, &code).await, "disabled");
    site.db.owner.batch_execute("UPDATE attendance_settings SET self_check_in = true").await.unwrap();
    let registers = format!("SELECT count(*) FROM registers WHERE session_id = '{session}'");
    assert_eq!(count(&site, &registers).await, 0);

    let first = site.api(Who::Director, Method::POST, "/check-ins", Some(body.clone())).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.json()["outcome"], "accepted", "{}", first.body);
    assert!(first.json()["student_name"].is_string());
    let replay = site.api(Who::Director, Method::POST, "/check-ins", Some(body.clone())).await;
    assert_eq!(replay.json(), first.json(), "a replay answers the same");
    let attempts = format!("SELECT count(*) FROM check_in_attempts WHERE session_id = '{session}' AND outcome = 'accepted' AND membership_id = '{}'", Who::Director.membership());
    assert_eq!(count(&site, &attempts).await, 1);
    let mut changed = body;
    changed["code"] = json!("MB1.T.legacy");
    let reused = site.api(Who::Director, Method::POST, "/check-ins", Some(changed)).await;
    assert_eq!(reused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", reused.body);
    assert_eq!(reused.json()["code"], "scan_id_reused");
    assert_eq!(scan(&site, Who::Amina, session, &code).await, "already_recorded");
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
    assert_eq!(entry(&reg, &student.to_string())["source"], "check_in_card", "{reg}");

    // The teacher decides: later scans write nothing.
    let now = Utc::now().to_rfc3339();
    let op = json!({"op_id": new_id(), "student_id": student, "mark": "absent", "marked_at": now});
    let sent = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(json!({"batch_id": new_id(), "ops": [op]}))).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert_eq!(scan(&site, Who::Amina, session, &code).await, "already_taken");

    let roster: Vec<Value> = reg["roster"].as_array().unwrap().iter().map(|r| r["student_id"].clone()).collect();
    // 004 FR-026: changing her own absence names it; the scanned marks of the others need nothing.
    let ops: Vec<_> = roster.iter().map(|s| json!({"op_id": new_id(), "student_id": s, "mark": "present", "from_mark": (*s == json!(student)).then_some("absent"), "marked_at": now})).collect();
    let submit = json!({"batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now, "student_ids": roster}});
    let sent = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(submit)).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert_eq!(scan(&site, Who::Amina, session, &code).await, "closed", "submitted");
    site.db
        .owner
        .execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'holiday' WHERE id = $1", &[&elsewhere])
        .await
        .unwrap();
    assert_eq!(scan(&site, Who::Director, elsewhere, &code).await, "closed", "cancelled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_current_cover_can_scan() {
    let Some((site, today, student, group, _)) = omar().await else { return };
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
    let code = card(ids::SIDR, student);
    let body = scan_body(session, &code);
    let path = format!("/sessions/{session}/register");
    assert_eq!(site.api(Who::Morning, Method::GET, &path, None).await.json()["can_scan_cards"], true);
    let next = assign(staff::STAFF_SIDR_SAID, first.json()["id"].clone());
    let replaced = site.api(Who::Coordinator, Method::PUT, &cover, Some(next)).await;
    assert_eq!(replaced.status, StatusCode::OK, "{}", replaced.body);

    for who in [Who::Morning, Who::Amina] {
        let refused = site.api(who, Method::POST, "/check-ins", Some(body.clone())).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    }
    assert_eq!(scan(&site, Who::Afternoon, session, &code).await, "accepted");
}

/// Moves a session to half an hour ending `minutes` ago (time of day), so its scan window is over.
async fn end_ago(site: &AttendanceSite, session: Uuid, minutes: i32) {
    site.db
        .owner
        .execute(
            "UPDATE sessions SET start_time = e - interval '30 minutes', end_time = e \
               FROM (SELECT date_trunc('second', (now() - make_interval(mins => $2)) AT TIME ZONE 'Africa/Algiers')::time AS e) n \
              WHERE id = $1",
            &[&session, &minutes],
        )
        .await
        .unwrap();
}

/// The quickstart's late-scan table (028 FR-027, research R2). Submitted, cancelled, cover-ended, grant-only
/// and other-school rows are asserted by the tests above and in `entrance_scan`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_late_scan_follows_the_hand_marking_rule_and_the_alert_leeway() {
    let Some((site, today, _, group, other)) = omar().await else { return };
    // shortcut: the ended sessions must fit in today; skipped in the first 2.5 hours after midnight in Algiers.
    let early: bool = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::time < TIME '02:30'", &[]).await.unwrap().get(0);
    if early {
        return;
    }
    // The window closes at the end, not at a later daily cutoff.
    site.db.owner.batch_execute("UPDATE attendance_settings SET daily_cutoff_time = TIME '00:00'").await.unwrap();
    // The seed enrols from today; the week-old session needs its roster.
    site.db.owner.execute("UPDATE group_enrolments SET starts_on = $1 WHERE group_id = $2", &[&(today - Duration::days(30)), &group]).await.unwrap();
    let pupil_of = |g: Uuid, on: NaiveDate| {
        let db = &site.db;
        async move {
            let row = db
                .owner
                .query_one(
                    "SELECT st.id FROM group_enrolments ge JOIN students st ON st.id = ge.student_id AND st.status = 'enrolled' \
                      WHERE ge.group_id = $1 AND ge.starts_on <= $2 AND (ge.ends_on IS NULL OR $2 < ge.ends_on) ORDER BY st.id LIMIT 1",
                    &[&g, &on],
                )
                .await
                .unwrap();
            card(ids::SIDR, row.get(0))
        }
    };
    let alerts = "SELECT count(*) FROM attendance_outbox WHERE kind = 'attendance.arrived'";
    // Times are set before any scan: a session with a register is locked. One session per group and day
    // (daily mode), so the two ended-today rows use two groups, both taught by Amina here.
    let ten = open_session(&site, group, today).await;
    end_ago(&site, ten, 10).await;
    let two_hours = open_session(&site, other, today).await;
    end_ago(&site, two_hours, 120).await;
    let week = open_session(&site, group, today - Duration::days(7)).await;
    end_ago(&site, week, 10).await;

    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{ten}/register"), None).await.json();
    assert_eq!(reg["can_scan_cards"], true, "a late scan while she may mark by hand: {reg}");
    let until = chrono::DateTime::parse_from_rfc3339(reg["arrival_alert_until"].as_str().unwrap()).unwrap();
    assert!(until - Duration::minutes(30) < Utc::now() && Utc::now() < until, "{reg}");

    // Teacher, 2 hours after the end: accepted, no alert.
    assert_eq!(scan(&site, Who::Amina, two_hours, &pupil_of(other, today).await).await, "accepted");
    assert_eq!(count(&site, alerts).await, 0);
    // Teacher, 10 minutes after the end: accepted, one alert.
    assert_eq!(scan(&site, Who::Amina, ten, &pupil_of(group, today).await).await, "accepted");
    assert_eq!(count(&site, alerts).await, 1);

    // A week later, unsubmitted: the teacher's correction window is over, the director is accepted without an alert.
    let code = pupil_of(group, today - Duration::days(7)).await;
    assert_eq!(scan(&site, Who::Amina, week, &code).await, "closed", "after the correction window");
    let reg = site.api(Who::Director, Method::GET, &format!("/sessions/{week}/register"), None).await.json();
    assert_eq!(reg["can_scan_cards"], true, "{reg}");
    assert_eq!(scan(&site, Who::Director, week, &code).await, "accepted");
    assert_eq!(count(&site, alerts).await, 1);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn student_cards_are_private_audited_and_printable_by_the_office() {
    let Some(site) = AttendanceSite::start().await else { return };
    let name = "عمر الشريف";
    let revision = new_id();
    let photos = site.db.owner.execute(
        "INSERT INTO public.profile_photo_revisions (school_id, person_id, id, present, actor_id, reason)
         SELECT school_id, person_id, $1, true, $2, 'profile_update'
         FROM public.students WHERE school_id = $3 AND id = $4",
        &[&revision, &Who::Director.membership(), &ids::SIDR, &seed::students::ids::STUDENT_OMAR],
    ).await.unwrap();
    assert_eq!(photos, 1);
    let person: uuid::Uuid = site.db.owner.query_one("SELECT person_id FROM students WHERE id = $1", &[&seed::students::ids::STUDENT_OMAR]).await.unwrap().get(0);
    app::services::LogoStore::put(site.photos.as_ref(), &format!("{}_{person}_{revision}.jpg", ids::SIDR), vec![0xff, 0xd8, 0xff, 0xd9], "image/jpeg").await.unwrap();
    let query = format!("q={}", app::forms::url_encode(name));
    let same_origin = [("sec-fetch-site", "same-origin")];
    let printed = site.web_with(Who::Director, Method::POST, "/s/sidr/director/students/print-cards", &same_origin, Some(&query)).await;
    assert_eq!(printed.status, StatusCode::OK, "{}", printed.body);
    assert!(printed.body.contains("dir=\"rtl\""));
    assert!(printed.body.contains(name));
    assert!(printed.body.contains("data:image/svg+xml;base64,"));
    assert!(printed.body.contains("<img class=\"ph\" src=\"data:image/jpeg;base64,"), "the photo travels inside the document");
    assert!(printed.body.contains("style=\"--main:#0F5A50;"), "a boy's card is in the Sidr colours");
    assert_eq!(printed.headers["cache-control"], "no-store");
    let girl_query = format!("q={}", app::forms::url_encode("ليلى سعدي"));
    let girl_printed = site.web_with(Who::Director, Method::POST, "/s/sidr/director/students/print-cards", &same_origin, Some(&girl_query)).await;
    assert_eq!(girl_printed.status, StatusCode::OK, "{}", girl_printed.body);
    assert!(girl_printed.body.contains("<article class=\"card\"") && !girl_printed.body.contains("style=\"--main:#0F5A50;"), "a girl's card is in the Rumman colours");
    let records = format!(
        "SELECT count(*) FROM audit_events WHERE school_id = '{}' AND actor_membership_id = '{}' AND action = 'directory.printed'",
        ids::SIDR, Who::Director.membership(),
    );
    assert_eq!(count(&site, &records).await, 2);

    let refused = site.web_with(Who::Amina, Method::POST, "/s/sidr/teacher/students/print-cards", &same_origin, Some(&query)).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    let elsewhere = site.web_with(Who::NourDirector, Method::POST, "/s/nour/director/students/print-cards", &same_origin, Some(&query)).await;
    assert_eq!(elsewhere.status, StatusCode::OK, "{}", elsewhere.body);
    assert!(!elsewhere.body.contains("data:image/svg+xml;base64,"));
    assert!(!elsewhere.body.contains(&revision.to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_enrolled_pupil_without_an_account_can_use_a_card() {
    let Some((site, today, _, group, _)) = omar().await else { return };
    let student: Uuid = site.db.owner.query_one(
        "SELECT st.id FROM group_enrolments ge JOIN students st
             ON st.school_id = ge.school_id AND st.id = ge.student_id AND st.status = 'enrolled'
          WHERE ge.school_id = $1 AND ge.group_id = $2 AND ge.starts_on <= $3
            AND (ge.ends_on IS NULL OR ge.ends_on > $3)
            AND NOT EXISTS (SELECT 1 FROM memberships m WHERE m.school_id = st.school_id
                            AND m.person_id = st.person_id AND m.role = 'student')
          ORDER BY st.id LIMIT 1",
        &[&ids::SIDR, &group, &today],
    ).await.unwrap().get(0);
    let session = open_session(&site, group, today).await;
    assert_eq!(scan(&site, Who::Amina, session, &card(ids::SIDR, student)).await, "accepted");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pupil_can_display_only_own_attendance_card_without_checking_in() {
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    let Some((site, today, student, group, _)) = omar().await else { return };
    let path = "/me/attendance-card";
    let response = site.api(Who::Omar, Method::GET, path, None).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.headers["cache-control"], "no-store");
    let result = response.json();
    assert_eq!(result["student_name"], "عمر الشريف");
    let code = card(ids::SIDR, student);
    let qr = app::check_in::card_qr(&code).unwrap();
    let expected: Vec<String> = (0..qr.size()).map(|y| {
        (0..qr.size()).map(|x| if qr.get_module(x, y) { '1' } else { '0' }).collect()
    }).collect();
    assert_eq!(result["qr_rows"], json!(expected));

    for who in [Who::Amina, Who::AminaGuardian, Who::Director] {
        assert_eq!(site.api(who, Method::GET, path, None).await.status, StatusCode::NOT_FOUND);
    }

    let token = site.token_for(Who::Omar).await;
    let wrong_context = Request::builder()
        .uri(format!("/api/v1/m/{}{path}", Who::NourDirector.membership()))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty()).unwrap();
    let refused = site.app.clone().oneshot(wrong_context).await.unwrap();
    assert!(matches!(refused.status(), StatusCode::FORBIDDEN | StatusCode::NOT_FOUND));

    assert_eq!(count(&site, "SELECT count(*) FROM check_in_attempts").await, 0);
    let session = open_session(&site, group, today).await;
    assert_eq!(scan(&site, Who::Amina, session, &code).await, "accepted");

    site.db.owner.execute(
        "UPDATE attendance_settings SET self_check_in = false WHERE school_id = $1", &[&ids::SIDR],
    ).await.unwrap();
    assert_eq!(site.api(Who::Omar, Method::GET, path, None).await.status, StatusCode::NOT_FOUND);
}
