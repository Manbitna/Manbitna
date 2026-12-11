//! Office late submit (`late_reason` + `register.submitted_late` audit), adding a pupil after
//! submission (`from_mark: null`, `added_after_submit = true`), history and `mark_changed`
//! (feature 004 US4 T111; V20, V21; FR-017, FR-025).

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
async fn attendance_office_corrections_late_submit_and_add_pupil_after_submit() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let old_day = today - Duration::days(6);
    let s1 = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
            &[&s1, &ids::SIDR, &gid::SIDR_FIRST_A, &old_day, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();

    let reg = site.api(Who::DeskAdmin, Method::GET, &format!("/sessions/{s1}/register"), None).await;
    assert_eq!(reg.status, StatusCode::OK, "{}", reg.body);
    let roster: Vec<String> = reg.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    let now = Utc::now();
    let ops: Vec<_> = roster
        .iter()
        .map(|sid| json!({ "op_id": new_id(), "student_id": sid, "mark": "present", "marked_at": now.to_rfc3339() }))
        .collect();

    // Late submit without late_reason -> 422 reason_required.
    let no_reason = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": ops,
                "submit": { "submitted_at": now.to_rfc3339(), "student_ids": roster }
            })),
        )
        .await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", no_reason.body);
    assert_eq!(no_reason.json()["code"], "reason_required");

    // Late submit with late_reason -> 200 OK & audits `register.submitted_late`.
    let late_ok = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": ops,
                "submit": { "submitted_at": now.to_rfc3339(), "student_ids": roster, "late_reason": "انقطاع الشبكة في القاعة" }
            })),
        )
        .await;
    assert_eq!(late_ok.status, StatusCode::OK, "{}", late_ok.body);
    let late_audits: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'register.submitted_late'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(late_audits, 1);

    // Add a pupil (Salma, who is in Second B, not First A) after submission via correction `from_mark: null`.
    let added = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/sessions/{s1}/register/corrections"),
            Some(json!({
                "batch_id": new_id(),
                "corrections": [{
                    "op_id": new_id(),
                    "student_id": seed::students::ids::STUDENT_SALMA,
                    "from_mark": null,
                    "to_mark": "present",
                    "reason": "تأخر تسجيل الطالبة في الفوج",
                    "marked_at": now.to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    assert_eq!(added.json()["applied"].as_array().unwrap().len(), 1);
    let added_flag: bool = site
        .db
        .owner
        .query_one(
            "SELECT m.added_after_submit FROM attendance_marks m JOIN registers r ON r.id = m.register_id \
              WHERE r.session_id = $1 AND m.student_id = $2",
            &[&s1, &seed::students::ids::STUDENT_SALMA],
        )
        .await
        .unwrap()
        .get(0);
    assert!(added_flag);

    // Register history lists the correction with actor, time and reason.
    let hist = site.api(Who::Director, Method::GET, &format!("/sessions/{s1}/register/history"), None).await;
    assert_eq!(hist.status, StatusCode::OK);
    assert_eq!(hist.json().as_array().unwrap().len(), 1);
    // 013 FR-013: submitter is school-scoped, distinct from teacher, and retained after membership ends.
    let submitter_name: String = site.db.owner.query_one(
        "SELECT coalesce(p.name_ar, p.name_latin) FROM persons p JOIN memberships m ON m.person_id = p.id AND m.school_id = p.school_id WHERE m.id = $1",
        &[&Who::DeskAdmin.membership()],
    ).await.unwrap().get(0);
    site.db.owner.execute(
        "UPDATE memberships SET status = 'ended', ends_on = current_date, ended_reason = 'نهاية التكليف' WHERE id = $1",
        &[&Who::DeskAdmin.membership()],
    ).await.unwrap();
    let office = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/sessions/{s1}/register"), None).await;
    assert_eq!(office.status, StatusCode::OK, "{}", office.body);
    let banner = office.body.split("data-testid=\"register-submitter\"").nth(1).unwrap().split("</span>").next().unwrap();
    assert!(banner.contains(&submitter_name));
    let other_school = site.web(Who::NourDirector, Method::GET, &format!("/s/nour/director/sessions/{s1}/register"), None).await;
    assert_eq!(other_school.status, StatusCode::NOT_FOUND);
    assert!(!other_school.body.contains(&submitter_name));
}
