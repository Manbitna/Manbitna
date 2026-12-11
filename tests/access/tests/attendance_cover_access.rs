//! Cover access boundaries and immediate revocation on removal (feature 004 US2 T063;
//! constitution II, III; SC-006; research R7, R17).

use crate::common;

use access_tests::attendance::{Who, act_as};
use axum::http::{Method, StatusCode};
use chrono::{Datelike, Duration, NaiveDate, TimeZone, Utc};
use common::AttendanceSite;
use seed::scheduling::staff::ids as staff;
use serde_json::json;

fn algiers_utc(d: NaiveDate, h: u32, m: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(d.year(), d.month(), d.day(), h, m, 0)
        .single()
        .unwrap()
        - Duration::hours(1)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_cover_access_revokes_removed_substitute_and_absent_teacher() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s1, _s2) = site.seed_amina_sessions(today).await;

    // Non-coordinator teacher is refused cover desk and options.
    assert_eq!(site.api(Who::Morning, Method::GET, "/cover/desk", None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        site.api(Who::Morning, Method::GET, &format!("/sessions/{s1}/cover-options"), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // Other school (Nour) gets 404 on Sidr's session.
    assert_eq!(
        site.api(Who::NourDirector, Method::GET, &format!("/sessions/{s1}/cover-options"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // Report and confirm Amina's absence; assign Khaled.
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
    let dec = site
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
                "change_reason": "تعويض عاجل للحصة"
            })),
        )
        .await;
    assert_eq!(dec.status, StatusCode::OK, "{}", dec.body);
    let dec_id = dec.json()["id"].as_str().unwrap().to_string();

    // Check register_access: Khaled is teacher_of_record & can_write; Amina is NOT teacher_of_record and cannot write.
    {
        let mut conn = site.db.app().await;
        let req = act_as(&site.db, &mut conn, Who::Morning).await;
        let khaled_acc = db::relationships::cover::register_access(&req.tx, Who::Morning.membership(), s1, None)
            .await
            .unwrap();
        assert!(khaled_acc.teacher_of_record && khaled_acc.can_write());
        let amina_acc = db::relationships::cover::register_access(&req.tx, Who::Amina.membership(), s1, None)
            .await
            .unwrap();
        assert!(!amina_acc.teacher_of_record && !amina_acc.can_write(), "absent teacher loses write access once covered");
    }

    // Remove Khaled (new decision: uncovered with note + change_reason) -> Khaled loses access immediately.
    let rem = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": dec_id,
                "kind": "uncovered",
                "note": "بانتظار بديل آخر",
                "change_reason": "اعتذر المعلّم البديل"
            })),
        )
        .await;
    assert_eq!(rem.status, StatusCode::OK, "{}", rem.body);

    {
        let mut conn = site.db.app().await;
        let req = act_as(&site.db, &mut conn, Who::Morning).await;
        let khaled_after = db::relationships::cover::register_access(&req.tx, Who::Morning.membership(), s1, None)
            .await
            .unwrap();
        assert!(!khaled_after.teacher_of_record && !khaled_after.can_write() && !khaled_after.can_read());
    }
}
