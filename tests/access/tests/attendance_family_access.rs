//! Family & student attendance access boundaries: linked guardian only, ended link refused,
//! unlinked child refused, teacher-who-is-a-parent (AminaGuardian), student own only, never exposes
//! unreleased marks, reasons or teachers (feature 004 US5 T123; V25, V27; constitution II, III).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{NaiveDate, Utc};
use common::AttendanceSite;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use seed::students::ids as st;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_family_access_enforces_links_released_only_and_student_self() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s1, _) = site.seed_amina_sessions(today).await;

    // Submit s1 («الأولى أ», contains Amine): Sidr auto-releases on submission.
    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await;
    let roster: Vec<String> = reg.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    let now = Utc::now();
    site.api(Who::Amina, Method::POST, &format!("/sessions/{s1}/register/sync"), Some(json!({
        "batch_id": new_id(), "ops": [{"op_id": new_id(), "student_id": st::STUDENT_AMINE, "mark": "absent", "marked_at": now.to_rfc3339()}]
    }))).await;
    let unreleased = site.web(Who::Fatima, Method::GET, &format!("/s/sidr/guardian/child/{}/attendance", st::STUDENT_AMINE), None).await;
    assert_eq!(unreleased.status, StatusCode::OK);
    assert!(!unreleased.body.contains("data-testid=\"family-attendance-row\""), "013 FR-015: draft marks never reach the family table");
    let ops: Vec<_> = roster
        .iter()
        .map(|sid| {
            json!({
                "op_id": new_id(),
                "student_id": sid,
                "mark": if sid == &st::STUDENT_AMINE.to_string() { "absent" } else { "present" },
                "marked_at": now.to_rfc3339()
            })
        })
        .collect();
    let sub = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": ops,
                "submit": { "submitted_at": now.to_rfc3339(), "student_ids": roster }
            })),
        )
        .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.body);

    // Fatima (linked guardian of Amine) sees Amine's released mark; response has NO reason or teacher.
    let fatima = site
        .api(Who::Fatima, Method::GET, &format!("/children/{}/attendance", st::STUDENT_AMINE), None)
        .await;
    assert_eq!(fatima.status, StatusCode::OK, "{}", fatima.body);
    let fj = fatima.json();
    assert_eq!(fj["entries"].as_array().unwrap().len(), 1);
    assert_eq!(fj["entries"][0]["mark"], "absent");
    assert!(fj["entries"][0].get("reason").is_none());
    assert!(fj["entries"][0].get("teacher").is_none());
    let family = site.web(Who::Fatima, Method::GET, &format!("/s/sidr/guardian/child/{}/attendance", st::STUDENT_AMINE), None).await;
    assert!(family.body.contains("data-record-layout=\"state\""));
    assert!(family.body.contains("data-kind=\"absent\""));
    assert!(!family.body.contains("register-submitter"));

    // Khadija (guardian whose link to Amine ended) -> 403 forbidden!
    assert_eq!(
        site.api(Who::Khadija, Method::GET, &format!("/children/{}/attendance", st::STUDENT_AMINE), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Amina in guardian context cannot view Amine (unrelated child) -> 403; CAN view Salma (her child) -> 200!
    assert_eq!(
        site.api(Who::AminaGuardian, Method::GET, &format!("/children/{}/attendance", st::STUDENT_AMINE), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.api(Who::AminaGuardian, Method::GET, &format!("/children/{}/attendance", st::STUDENT_SALMA), None)
            .await
            .status,
        StatusCode::OK
    );

    // Omar (student) sees ONLY his own attendance at /me/attendance and is 403 on /children/{id}/attendance.
    assert_eq!(site.api(Who::Omar, Method::GET, "/me/attendance", None).await.status, StatusCode::OK);
    assert_eq!(
        site.api(Who::Omar, Method::GET, &format!("/children/{}/attendance", st::STUDENT_AMINE), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Nour (per-session): two sessions for one student produce two distinct entries after release.
    let nour_today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Europe/Paris')::date", &[])
        .await
        .unwrap()
        .get(0);
    let ns1 = new_id();
    let ns2 = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $3, $4, $5, TIME '09:00', TIME '10:00', $6, 'scheduled', 'one_off'), \
                    ($2, $3, $4, $5, TIME '11:00', TIME '12:00', $6, 'scheduled', 'one_off')",
            &[&ns1, &ns2, &ids::NOUR, &gid::NOUR_FIRST, &nour_today, &staff::STAFF_NOUR_YUSUF],
        )
        .await
        .unwrap();
    for (sess, mk) in [(ns1, "present"), (ns2, "absent")] {
        let nr = site.api(Who::NourYusuf, Method::GET, &format!("/sessions/{sess}/register"), None).await;
        let ids_r: Vec<String> = nr.json()["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
        let ops_r: Vec<_> = ids_r.iter().map(|sid| json!({ "op_id": new_id(), "student_id": sid, "mark": mk, "marked_at": now.to_rfc3339() })).collect();
        site.api(Who::NourYusuf, Method::POST, &format!("/sessions/{sess}/register/sync"), Some(json!({ "batch_id": new_id(), "ops": ops_r, "submit": { "submitted_at": now.to_rfc3339(), "student_ids": ids_r } }))).await;
        site.api(Who::NourDirector, Method::POST, &format!("/sessions/{sess}/register/release"), None).await;
    }
    let nour_st: uuid::Uuid = site
        .db
        .owner
        .query_one("SELECT student_id FROM group_enrolments WHERE school_id = $1 AND group_id = $2 LIMIT 1", &[&ids::NOUR, &gid::NOUR_FIRST])
        .await
        .unwrap()
        .get(0);
    let st_att = site
        .api(Who::NourDirector, Method::GET, &format!("/students/{nour_st}/attendance"), None)
        .await;
    assert_eq!(st_att.status, StatusCode::OK, "{}", st_att.body);
    assert_eq!(st_att.json()["entries"].as_array().unwrap().len(), 2, "per-session school records two distinct marks on one day");
}
