//! Teacher absence lifecycle, overlap, on-behalf late reason, amendment, affected sessions and
//! audit trail (feature 004 US1 T042; FR-001, FR-002, FR-004, FR-011; quickstart V1, V2, V3).

use crate::common;

use access_tests::attendance::{Who, act_as, start};
use access_tests::new_id;
use common::AttendanceSite;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, TimeZone, Utc};
use db::absences::{self, AmendAbsence, NewAbsence, Refusal};
use db::attendance_settings;
use domain::absence::{AbsenceError, AbsenceStatus, DeskState};
use seed::ids;
use seed::scheduling::staff::ids as staff;
use serde_json::json;

fn algiers_utc(d: NaiveDate, h: u32, m: u32) -> chrono::DateTime<Utc> {
    // Africa/Algiers is UTC+1 year-round.
    Utc.with_ymd_and_hms(d.year(), d.month(), d.day(), h, m, 0)
        .single()
        .unwrap()
        - Duration::hours(1)
}

use chrono::Datelike;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_absence_report_confirm_edit_amend_and_overlap() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let test_day = today + Duration::days(2);
    let (s1, s2) = site.seed_amina_sessions(test_day).await;

    let starts = algiers_utc(test_day, 7, 30);
    let ends = algiers_utc(test_day, 11, 0);

    // V1: Amina reports 07:30-11:00; affected sessions are pending_confirmation before confirmation.
    let rep = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({
                "starts_at": starts.to_rfc3339(),
                "ends_at": ends.to_rfc3339(),
                "reason": "ظرف عائلي"
            })),
        )
        .await;
    assert_eq!(rep.status, StatusCode::CREATED, "{}", rep.body);
    let body = rep.json();
    let abs_id: uuid::Uuid = body["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(body["status"], "reported");
    assert_eq!(body["on_behalf"], false);
    let affected = body["affected_sessions"].as_array().unwrap();
    assert_eq!(affected.len(), 2);
    assert_eq!(affected[0]["session"]["id"], s1.to_string());
    assert_eq!(affected[1]["session"]["id"], s2.to_string());
    assert_eq!(affected[0]["state"], "pending_confirmation");
    assert_eq!(affected[1]["state"], "pending_confirmation");

    // V3: Overlapping report is refused with 409 absence_overlaps and existing_absence_id.
    let dup = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({
                "starts_at": algiers_utc(test_day, 9, 0).to_rfc3339(),
                "ends_at": algiers_utc(test_day, 12, 0).to_rfc3339(),
            })),
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT, "{}", dup.body);
    let dup_j = dup.json();
    assert_eq!(dup_j["code"], "absence_overlaps");
    assert_eq!(dup_j["existing_absence_id"], abs_id.to_string());

    // Edit while reported succeeds and records absence.updated audit event.
    let edited = site
        .api(
            Who::Amina,
            Method::PATCH,
            &format!("/absences/{abs_id}"),
            Some(json!({ "reason": "ظرف عائلي طارئ" })),
        )
        .await;
    assert_eq!(edited.status, StatusCode::OK, "{}", edited.body);
    assert_eq!(edited.json()["reason"], "ظرف عائلي طارئ");

    // Cover coordinator confirms; both sessions move to `pending`.
    let conf = site
        .api(Who::Coordinator, Method::POST, &format!("/absences/{abs_id}/confirm"), None)
        .await;
    assert_eq!(conf.status, StatusCode::OK, "{}", conf.body);
    let conf_j = conf.json();
    assert_eq!(conf_j["status"], "confirmed");
    let aff_after = conf_j["affected_sessions"].as_array().unwrap();
    assert_eq!(aff_after.len(), 2);
    assert_eq!(aff_after[0]["state"], "pending");
    assert_eq!(aff_after[1]["state"], "pending");

    // Editing once confirmed is refused (409 absence_status_invalid).
    let bad_edit = site
        .api(
            Who::Director,
            Method::PATCH,
            &format!("/absences/{abs_id}"),
            Some(json!({ "reason": "محاولة تعديل" })),
        )
        .await;
    assert_eq!(bad_edit.status, StatusCode::CONFLICT, "{}", bad_edit.body);
    assert_eq!(bad_edit.json()["code"], "absence_status_invalid");

    // Amendment by administrator creates a linked confirmed replacement and withdraws the original.
    let new_ends = algiers_utc(test_day, 12, 30);
    let amended = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/absences/{abs_id}/amend"),
            Some(json!({
                "starts_at": starts.to_rfc3339(),
                "ends_at": new_ends.to_rfc3339(),
                "reason": "تمديد الغياب",
                "change_reason": "تحديث وقت العودة بناءً على اتصال"
            })),
        )
        .await;
    assert_eq!(amended.status, StatusCode::OK, "{}", amended.body);
    let am_j = amended.json();
    assert_eq!(am_j["status"], "confirmed");
    assert_eq!(am_j["replaces_absence_id"], abs_id.to_string());

    // Original is now withdrawn.
    let orig = site.api(Who::Director, Method::GET, &format!("/absences/{abs_id}"), None).await;
    assert_eq!(orig.status, StatusCode::OK);
    assert_eq!(orig.json()["status"], "withdrawn");

    // Audit trail carries reported, updated, confirmed, withdrawn, amended.
    let actions: Vec<String> = site
        .db
        .owner
        .query(
            "SELECT action FROM audit_events WHERE school_id = $1 AND entity_type = 'teacher_absence' ORDER BY id",
            &[&ids::SIDR],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    for expected in ["absence.reported", "absence.updated", "absence.confirmed", "absence.withdrawn", "absence.amended"] {
        assert!(actions.iter().any(|a| a == expected), "missing audit action `{expected}` in {actions:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_absence_on_behalf_late_reason_and_report_audience() {
    let Some(db) = start().await else { return };
    let mut app = db.app().await;
    // FR-011 (2026-12-29): late means that a lesson the absence affects has started, not that its range has.
    let day = Utc::now().date_naive() + Duration::days(3);
    let now = day.and_hms_opt(7, 30, 0).unwrap().and_utc();
    let started_ago = now - Duration::hours(1);
    let ends_later = now + Duration::hours(2);
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
            &[&new_id(), &ids::SIDR, &seed::scheduling::groups::ids::SIDR_FIRST_A, &day, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();

    // V2: On behalf after a lesson has started (08:00 in Algiers is 07:00 UTC) without late_reason is refused.
    {
        let req = act_as(&db, &mut app, Who::DeskAdmin).await;
        let err = absences::report(
            &req,
            &NewAbsence {
                id: new_id(),
                outbox_id: new_id(),
                staff_id: staff::STAFF_SIDR_AMINA,
                starts_at: started_ago,
                ends_at: ends_later,
                reason: None,
                on_behalf: true,
                late_reason: None,
                reported_at: now,
                confirm: None,
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, Refusal::Invalid(AbsenceError::LateReasonRequired)));
        req.tx.rollback().await.unwrap();
    }

    // With late_reason succeeds and records reporter, absent person, on_behalf, entered_after_start.
    let abs_id = new_id();
    let req = act_as(&db, &mut app, Who::DeskAdmin).await;
    let created = absences::report(
        &req,
        &NewAbsence {
            id: abs_id,
            outbox_id: new_id(),
            staff_id: staff::STAFF_SIDR_AMINA,
            starts_at: started_ago,
            ends_at: ends_later,
            reason: None,
            on_behalf: true,
            late_reason: Some("اتصلت بعد بداية الحصة"),
            reported_at: now,
            confirm: None,
        },
    )
    .await
    .unwrap();
    assert!(created.on_behalf);
    assert!(created.entered_after_start);
    assert_eq!(created.reported_by, Who::DeskAdmin.membership());
    assert_eq!(created.staff_id, staff::STAFF_SIDR_AMINA);
    assert_eq!(created.status, AbsenceStatus::Reported);

    // report_audience with coordinator designated: coordinator + director (NOT desk admin / yusuf).
    let aud_with_coord = absences::report_audience(&req.tx, abs_id).await.unwrap();
    assert!(aud_with_coord.contains(&Who::Coordinator.membership()));
    assert!(aud_with_coord.contains(&Who::Director.membership()));
    assert!(!aud_with_coord.contains(&Who::DeskAdmin.membership()));
    req.commit().await.unwrap();

    // End the coordinator designation -> report_audience falls back to administrators + director.
    let today: NaiveDate = db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let req = act_as(&db, &mut app, Who::Director).await;
    attendance_settings::end_coordinator(&req, today, "إجازة المنسّقة").await.unwrap();
    let aud_no_coord = absences::report_audience(&req.tx, abs_id).await.unwrap();
    assert!(!aud_no_coord.contains(&Who::Coordinator.membership()));
    assert!(aud_no_coord.contains(&Who::Director.membership()));
    assert!(aud_no_coord.contains(&Who::DeskAdmin.membership()));
    req.commit().await.unwrap();

    // Verify unused imports aren't flagged (DeskState, AmendAbsence).
    let _ = DeskState::Pending;
    let _ = std::mem::size_of::<AmendAbsence<'_>>();
}
