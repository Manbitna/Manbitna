//! Register access matrix: teacher of record, teaching-assignment read-only, covered absent teacher,
//! teacher-who-is-a-parent (Amina cannot read her child's group register as teacher), and tenant
//! isolation (feature 004 US3 T084; constitution II, III; research R7, R17).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Datelike, Duration, NaiveDate, TimeZone, Utc};
use common::AttendanceSite;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use serde_json::json;

fn algiers_utc(d: NaiveDate, h: u32, m: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(d.year(), d.month(), d.day(), h, m, 0)
        .single()
        .unwrap()
        - Duration::hours(1)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_register_access_enforces_teacher_of_record_parent_isolation_and_tenant_wall() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s1, _s2) = site.seed_amina_sessions(today).await;

    // Seed a session for «الثانية ب» (where Amina's child سلمى sits), taught by Hala (Busy).
    let salma_session = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
            &[&salma_session, &ids::SIDR, &gid::SIDR_SECOND_B, &today, &staff::STAFF_SIDR_HIND],
        )
        .await
        .unwrap();

    // Amina in teacher context CANNOT open her own child's group register (not her group).
    assert_eq!(
        site.api(Who::Amina, Method::GET, &format!("/sessions/{salma_session}/register"), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Another teacher (Morning/Khaled) cannot open Amina's session before cover is assigned.
    assert_eq!(
        site.api(Who::Morning, Method::GET, &format!("/sessions/{s1}/register"), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Nour director gets 404 on Sidr's session.
    assert_eq!(
        site.api(Who::NourDirector, Method::GET, &format!("/sessions/{s1}/register"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // Cover s1 with Khaled: Khaled can now write, Amina can NO LONGER write (only read via teaching_assignment).
    let rep = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({
                "starts_at": algiers_utc(today, 7, 30).to_rfc3339(),
                "ends_at": algiers_utc(today, 11, 0).to_rfc3339(),
            })),
        )
        .await;
    let abs_id = rep.json()["id"].as_str().unwrap().to_string();
    site.api(Who::Coordinator, Method::POST, &format!("/absences/{abs_id}/confirm"), None).await;
    let cov = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "assigned",
                "substitute_staff_id": staff::STAFF_SIDR_KHALED,
                "override_reason": "تغطية عاجلة",
                "change_reason": "تعويض بعد بداية الحصة"
            })),
        )
        .await;
    assert_eq!(cov.status, StatusCode::OK, "{}", cov.body);

    // Khaled opens s1 with can.write = true.
    let k_view = site.api(Who::Morning, Method::GET, &format!("/sessions/{s1}/register"), None).await;
    assert_eq!(k_view.status, StatusCode::OK, "{}", k_view.body);
    assert_eq!(k_view.json()["can"]["write"], true);

    // Amina tries to sync s1 -> 403 forbidden!
    let a_sync = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({ "batch_id": new_id(), "ops": [] })),
        )
        .await;
    assert_eq!(a_sync.status, StatusCode::FORBIDDEN, "{}", a_sync.body);
}
