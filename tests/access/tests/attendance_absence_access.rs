//! Access matrix and tenant isolation for absences and cover coordinator (feature 004 US1 T043;
//! constitution II, III; research R10).

use crate::common;

use access_tests::attendance::Who;
use common::AttendanceSite;
use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use seed::scheduling::staff::ids as staff;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_absence_access_enforces_roles_coordinator_boundary_and_tenant_isolation() {
    let Some(site) = AttendanceSite::start().await else { return };
    let starts = Utc::now() + Duration::days(3);
    let ends = starts + Duration::hours(4);

    // Amina reports her own absence.
    let rep = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({ "starts_at": starts.to_rfc3339(), "ends_at": ends.to_rfc3339() })),
        )
        .await;
    assert_eq!(rep.status, StatusCode::CREATED, "{}", rep.body);
    let abs_id = rep.json()["id"].as_str().unwrap().to_string();

    // Another teacher cannot read Amina's absence or report on her behalf.
    assert_eq!(site.api(Who::Morning, Method::GET, &format!("/absences/{abs_id}"), None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        site.api(
            Who::Morning,
            Method::POST,
            "/absences",
            Some(json!({
                "staff_id": staff::STAFF_SIDR_AMINA,
                "starts_at": (starts + Duration::days(1)).to_rfc3339(),
                "ends_at": (ends + Duration::days(1)).to_rfc3339()
            })),
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    // Another teacher's list shows none of Amina's absences.
    let morning_list = site.api(Who::Morning, Method::GET, "/absences", None).await;
    assert_eq!(morning_list.status, StatusCode::OK);
    assert_eq!(morning_list.json()["items"].as_array().unwrap().len(), 0);

    // Guardian and student are refused everywhere on absences.
    for non_staff in [Who::Fatima, Who::AminaGuardian, Who::Omar] {
        assert_eq!(site.api(non_staff, Method::GET, "/absences", None).await.status, StatusCode::FORBIDDEN);
        assert_eq!(
            site.api(
                non_staff,
                Method::POST,
                "/absences",
                Some(json!({ "starts_at": starts.to_rfc3339(), "ends_at": ends.to_rfc3339() })),
            )
            .await
            .status,
            StatusCode::FORBIDDEN
        );
    }

    // Cover coordinator (teacher membership) sees absences & today summary & confirms,
    // but is refused office-only settings and amendments (research R10).
    assert_eq!(site.api(Who::Coordinator, Method::GET, "/absences", None).await.status, StatusCode::OK);
    assert_eq!(site.api(Who::Coordinator, Method::GET, "/attendance/today", None).await.status, StatusCode::OK);
    assert_eq!(site.api(Who::Coordinator, Method::GET, "/admin/attendance-settings", None).await.status, StatusCode::FORBIDDEN);
    let confirmed = site
        .api(Who::Coordinator, Method::POST, &format!("/absences/{abs_id}/confirm"), None)
        .await;
    assert_eq!(confirmed.status, StatusCode::OK);
    assert_eq!(
        site.api(
            Who::Coordinator,
            Method::POST,
            &format!("/absences/{abs_id}/amend"),
            Some(json!({
                "starts_at": starts.to_rfc3339(),
                "ends_at": (ends + Duration::hours(1)).to_rfc3339(),
                "change_reason": "تعديل غير مخوّل"
            })),
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // Director is backup: can read settings, confirm/amend absences, view today.
    assert_eq!(site.api(Who::Director, Method::GET, "/admin/attendance-settings", None).await.status, StatusCode::OK);
    assert_eq!(site.api(Who::Director, Method::GET, "/attendance/today", None).await.status, StatusCode::OK);
    assert_eq!(site.api(Who::Director, Method::GET, &format!("/absences/{abs_id}"), None).await.status, StatusCode::OK);

    // Tenant isolation: Nour director / admin get 404 for Sidr's absence id.
    assert_eq!(site.api(Who::NourDirector, Method::GET, &format!("/absences/{abs_id}"), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.api(Who::NourAdmin, Method::POST, &format!("/absences/{abs_id}/confirm"), None).await.status, StatusCode::NOT_FOUND);
}
