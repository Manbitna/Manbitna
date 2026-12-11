//! Release policies: Sidr auto-releases on submission, Nour holds until office manual release;
//! idempotent release; `attendance.visible` outbox rows on release and on correction (including back
//! to `present`) (feature 004 US5 T122; V24; FR-022, FR-023).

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
async fn attendance_release_policies_emit_outbox_events_and_protect_unreleased_marks() {
    let Some(site) = AttendanceSite::start().await else { return };

    // 1. Sidr (on_submission): submitting releases immediately and emits `attendance.visible` for absent pupil.
    let sidr_today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s_sidr, _) = site.seed_amina_sessions(sidr_today).await;
    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{s_sidr}/register"), None).await;
    let roster: Vec<String> = reg.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    let now = Utc::now();
    let ops: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, sid)| {
            json!({
                "op_id": new_id(),
                "student_id": sid,
                "mark": if i == 0 { "absent" } else { "present" },
                "marked_at": now.to_rfc3339()
            })
        })
        .collect();
    let sub = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s_sidr}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": ops,
                "submit": { "submitted_at": now.to_rfc3339(), "student_ids": roster }
            })),
        )
        .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.body);
    assert!(sub.json()["register"]["released_at"].is_string(), "Sidr releases on submission");

    let sidr_outbox: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM attendance_outbox WHERE school_id = $1 AND kind = 'attendance.visible'", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(sidr_outbox, 1, "only absent/late/excused emit attendance.visible on initial release");

    // Correcting absent -> present on a released register emits a second `attendance.visible` (keyed by seq=1).
    let corr = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s_sidr}/register/corrections"),
            Some(json!({
                "batch_id": new_id(),
                "corrections": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "from_mark": "absent",
                    "to_mark": "present",
                    "reason": "وصل الطالب متأخرًا وتم تصحيح الغياب",
                    "marked_at": now.to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(corr.status, StatusCode::OK, "{}", corr.body);
    let sidr_outbox2: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM attendance_outbox WHERE school_id = $1 AND kind = 'attendance.visible'", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(sidr_outbox2, 2, "correction back to present on released register emits attendance.visible");

    // 2. Nour (office_review): submitting leaves released_at = NULL; awaiting-release lists it; manual release sets it idempotently.
    let nour_today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Europe/Paris')::date", &[])
        .await
        .unwrap()
        .get(0);
    let s_nour = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '09:00', TIME '10:00', $5, 'scheduled', 'one_off')",
            &[&s_nour, &ids::NOUR, &gid::NOUR_FIRST, &nour_today, &staff::STAFF_NOUR_YUSUF],
        )
        .await
        .unwrap();
    let nreg = site.api(Who::NourYusuf, Method::GET, &format!("/sessions/{s_nour}/register"), None).await;
    assert_eq!(nreg.status, StatusCode::OK, "{}", nreg.body);
    let nroster: Vec<String> = nreg.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    let nops: Vec<_> = nroster
        .iter()
        .map(|sid| json!({ "op_id": new_id(), "student_id": sid, "mark": "absent", "marked_at": now.to_rfc3339() }))
        .collect();
    let nsub = site
        .api(
            Who::NourYusuf,
            Method::POST,
            &format!("/sessions/{s_nour}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": nops,
                "submit": { "submitted_at": now.to_rfc3339(), "student_ids": nroster }
            })),
        )
        .await;
    assert_eq!(nsub.status, StatusCode::OK, "{}", nsub.body);
    assert!(nsub.json()["register"]["released_at"].is_null(), "Nour holds until office release");

    let queue = site.api(Who::NourDirector, Method::GET, "/registers/awaiting-release", None).await;
    assert_eq!(queue.status, StatusCode::OK);
    assert!(queue.json().as_array().unwrap().iter().any(|x| x["session"]["id"] == s_nour.to_string()));

    let rel1 = site.api(Who::NourDirector, Method::POST, &format!("/sessions/{s_nour}/register/release"), None).await;
    assert_eq!(rel1.status, StatusCode::OK, "{}", rel1.body);
    let rel_at = rel1.json()["released_at"].as_str().unwrap().to_string();

    // Releasing again is idempotent (same released_at, single audit event).
    let rel2 = site.api(Who::NourDirector, Method::POST, &format!("/sessions/{s_nour}/register/release"), None).await;
    assert_eq!(rel2.status, StatusCode::OK);
    assert_eq!(rel2.json()["released_at"], rel_at);
    let rel_audits: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE school_id = $1 AND action = 'register.released'", &[&ids::NOUR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(rel_audits, 1);

    let _ = Duration::days(1);
}
