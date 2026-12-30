//! Register lifecycle, locking, untouched/in-progress/submitted semantics, future enrolment,
//! cancelled session exclusion and per-session multi-mark (feature 004 US3 T082; V13, V14, V19;
//! FR-012, FR-015, FR-020, FR-021, SC-005).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::AttendanceSite;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_register_lifecycle_locking_future_and_cancelled() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s1, _s2) = site.seed_amina_sessions(today).await;

    // Seed a future session (tomorrow) -> 422 session_in_future.
    let future_s = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
            &[&future_s, &ids::SIDR, &gid::SIDR_FIRST_A, &(today + Duration::days(1)), &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    let fut_res = site.api(Who::Amina, Method::GET, &format!("/sessions/{future_s}/register"), None).await;
    assert_eq!(fut_res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", fut_res.body);
    assert_eq!(fut_res.json()["code"], "session_in_future");

    // Seed a cancelled session -> 409 session_cancelled.
    let cancel_s = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, cancel_reason, source) \
             VALUES ($1, $2, $3, $4, TIME '14:00', TIME '15:00', $5, 'cancelled', 'office', 'one_off')",
            &[&cancel_s, &ids::SIDR, &gid::SIDR_THIRD_A, &today, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    let canc_res = site.api(Who::Amina, Method::GET, &format!("/sessions/{cancel_s}/register"), None).await;
    assert_eq!(canc_res.status, StatusCode::CONFLICT, "{}", canc_res.body);
    assert_eq!(canc_res.json()["code"], "session_cancelled");

    // V19: A pupil enrolled starting tomorrow is NOT on today's roster.
    let tomorrow_student = seed::students::ids::STUDENT_SALMA;
    site.db
        .owner
        .execute(
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[&new_id(), &ids::SIDR, &gid::SIDR_FIRST_A, &tomorrow_student, &(today + Duration::days(1)), &Who::Director.membership()],
        )
        .await
        .unwrap();

    // V14: Plain read creates NO register row, status is `untouched`, no effective absence rows.
    let get1 = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await;
    assert_eq!(get1.status, StatusCode::OK, "{}", get1.body);
    let gj = get1.json();
    assert_eq!(gj["status"], "untouched");
    assert_eq!(gj["revision"], 0);
    let roster = gj["roster"].as_array().unwrap();
    assert!(!roster.is_empty());
    assert!(
        !roster.iter().any(|r| r["student_id"] == tomorrow_student.to_string()),
        "future enrolment must not appear on today's roster"
    );
    let reg_count: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM registers WHERE session_id = $1", &[&s1])
        .await
        .unwrap()
        .get(0);
    assert_eq!(reg_count, 0, "plain GET must not create a register row");
    let office = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/sessions/{s1}/register"), None).await;
    assert_eq!(office.status, StatusCode::OK);
    assert!(office.body.contains("data-count=\"absent\" data-value=\"0\""), "013 FR-011: unmarked is not absent");

    // First draft sync (marks 1 pupil absent): register becomes in_progress, session is locked (not taught),
    // and student_attendance_effective STILL has 0 rows (no unsubmitted absence counts!).
    let first_student = roster[0]["student_id"].as_str().unwrap().to_string();
    let now = Utc::now();
    let draft = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": [{
                    "op_id": new_id(),
                    "student_id": first_student,
                    "mark": "absent",
                    "marked_at": now.to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(draft.status, StatusCode::OK, "{}", draft.body);
    assert_eq!(draft.json()["register"]["status"], "in_progress");

    let (locked, s_status): (bool, String) = {
        let r = site
            .db
            .owner
            .query_one("SELECT locked_at IS NOT NULL, status::text FROM sessions WHERE id = $1", &[&s1])
            .await
            .unwrap();
        (r.get(0), r.get(1))
    };
    assert!(locked, "first sync must call app.lock_session(session_id, false)");
    assert_ne!(s_status, "taught");

    let eff_before: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM student_attendance_effective WHERE session_id = $1", &[&s1])
        .await
        .unwrap()
        .get(0);
    assert_eq!(eff_before, 0, "in-progress register never counts as an absence (SC-005)");

    // V13: Mark remaining present and submit -> session becomes `taught` and effective marks appear.
    let mut ops = Vec::new();
    let mut all_ids = Vec::new();
    for (idx, r) in roster.iter().enumerate() {
        let sid = r["student_id"].as_str().unwrap();
        all_ids.push(sid.to_string());
        if idx > 0 {
            ops.push(json!({
                "op_id": new_id(),
                "student_id": sid,
                "mark": "present",
                "marked_at": (now + Duration::seconds(10)).to_rfc3339()
            }));
        }
    }
    let sub = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": ops,
                "submit": {
                    "submitted_at": (now + Duration::seconds(15)).to_rfc3339(),
                    "student_ids": all_ids
                }
            })),
        )
        .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.body);
    assert_eq!(sub.json()["register"]["status"], "submitted");
    let taught_status: String = site
        .db
        .owner
        .query_one("SELECT status::text FROM sessions WHERE id = $1", &[&s1])
        .await
        .unwrap()
        .get(0);
    assert_eq!(taught_status, "taught", "submit must call app.lock_session(session_id, true)");

    let eff_after: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM student_attendance_effective WHERE session_id = $1 AND effective_mark = 'absent'", &[&s1])
        .await
        .unwrap()
        .get(0);
    assert_eq!(eff_after, 1);
}

/// A register nobody has opened says so once, and says why it cannot be cancelled only in the header's menu
/// (038 FR-052). Every count of the page carries the hook register.js writes (012 FR-028).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_untouched_register_has_one_status() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today - Duration::days(1)).await;
    // The seeded roster starts today.
    site.db.owner.execute("UPDATE group_enrolments SET starts_on = $1", &[&(today - Duration::days(5))]).await.unwrap();
    let page = site.web(Who::Amina, Method::GET, &format!("/s/sidr/teacher/sessions/{session}/register"), None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.body.matches("لم يبدأ").count(), 1, "{}", page.body);
    assert!(!page.body.contains("session-cancel-why-not"));
    assert!(page.body.contains("data-count-rest") && page.body.contains("data-rendered-at=\""));
}
