//! External substitute invitation window and optional `cover_announcements` grant lifecycle
//! (feature 004 US2 T064; V11, V12; FR-007, FR-009, FR-010; research R11).

use crate::common;

use access_tests::attendance::Who;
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
async fn attendance_cover_external_substitute_invite_and_announcements_grant() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let mut session_day = today + Duration::days(1);
    while session_day.weekday() != chrono::Weekday::Sun {
        session_day += Duration::days(1);
    }
    let (s1, s2) = site.seed_amina_sessions(session_day).await;

    let rep = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({
                "starts_at": algiers_utc(session_day, 7, 30).to_rfc3339(),
                "ends_at": algiers_utc(session_day, 11, 0).to_rfc3339(),
            })),
        )
        .await;
    let abs_id = rep.json()["id"].as_str().unwrap().to_string();
    site.api(Who::Coordinator, Method::POST, &format!("/absences/{abs_id}/confirm"), None).await;

    // V11 + V12: Assign external substitute (Rachida, no account) with invite_email and allow_announcements = true.
    let dec = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "assigned",
                "substitute_staff_id": staff::STAFF_SIDR_RACHIDA,
                "invite_email": "rachida.sub@example.test",
                "allow_announcements": true
            })),
        )
        .await;
    assert_eq!(dec.status, StatusCode::OK, "{}", dec.body);
    let dj = dec.json();
    let dec_id = dj["id"].as_str().unwrap().to_string();
    assert_eq!(dj["substitute"]["invited"], true);

    // Check invitation + window-bounded teacher membership (ends_on > session_day, no teaching assignments).
    let inv_row = site
        .db
        .owner
        .query_one(
            "SELECT ca.invitation_id, ca.announcements_grant_id, m.role::text, m.starts_on, m.ends_on \
               FROM cover_assignments ca \
               JOIN invitations i ON i.id = ca.invitation_id \
               JOIN memberships m ON m.id = i.membership_id \
              WHERE ca.session_id = $1 AND ca.ended_at IS NULL",
            &[&s1],
        )
        .await
        .unwrap();
    let grant_id: uuid::Uuid = inv_row.get(1);
    let role: String = inv_row.get(2);
    let starts_on: NaiveDate = inv_row.get(3);
    let ends_on: Option<NaiveDate> = inv_row.get(4);
    assert_eq!(role, "teacher");
    assert_eq!(starts_on, session_day);
    assert!(ends_on.is_some_and(|e| e > session_day), "half-open ends_on must cover session_day");

    // Grant is cover_announcements scoped to group_id with ends_at set.
    let gr = site
        .db
        .owner
        .query_one(
            "SELECT permission::text, scope ->> 'group_id', ends_at IS NOT NULL, revoked_at IS NULL \
               FROM permission_grants WHERE id = $1",
            &[&grant_id],
        )
        .await
        .unwrap();
    assert_eq!(gr.get::<_, String>(0), "cover_announcements");
    assert_eq!(gr.get::<_, Option<String>>(1).as_deref(), Some(gid::SIDR_FIRST_A.to_string().as_str()));
    assert!(gr.get::<_, bool>(2), "ends_at must be set");
    assert!(gr.get::<_, bool>(3), "grant is active while assignment is active");

    // Removing the substitute revokes the grant automatically and audits grant.revoked.
    let rem = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": dec_id,
                "kind": "uncovered",
                "note": "انتهى التكليف",
                "change_reason": "تعديل الخطة"
            })),
        )
        .await;
    assert_eq!(rem.status, StatusCode::OK, "{}", rem.body);
    let revoked: bool = site
        .db
        .owner
        .query_one("SELECT revoked_at IS NOT NULL FROM permission_grants WHERE id = $1", &[&grant_id])
        .await
        .unwrap()
        .get(0);
    assert!(revoked, "ending cover assignment must revoke its cover_announcements grant");

    // Default allow_announcements = false creates NO grant on s2.
    let dec2 = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s2}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "assigned",
                "substitute_staff_id": staff::STAFF_SIDR_KHALED
            })),
        )
        .await;
    assert_eq!(dec2.status, StatusCode::OK, "{}", dec2.body);
    let no_grant: Option<uuid::Uuid> = site
        .db
        .owner
        .query_one("SELECT announcements_grant_id FROM cover_assignments WHERE session_id = $1 AND ended_at IS NULL", &[&s2])
        .await
        .unwrap()
        .get(0);
    assert!(no_grant.is_none(), "no announcements grant by default");

    // Audit trail carries grant.created and grant.revoked.
    let actions: Vec<String> = site
        .db
        .owner
        .query("SELECT action FROM audit_events WHERE school_id = $1 AND action IN ('grant.created', 'grant.revoked')", &[&ids::SIDR])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(actions.contains(&"grant.created".to_string()));
    assert!(actions.contains(&"grant.revoked".to_string()));
}
