//! Cover desk options, assignment, overrides, conflicts, cancel with has_marks, replacement/removal
//! and absence withdrawal/amendment superseding (feature 004 US2 T062; V4–V10).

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

fn next_sunday(from: NaiveDate) -> NaiveDate {
    let mut d = from + Duration::days(1);
    while d.weekday() != chrono::Weekday::Sun {
        d += Duration::days(1);
    }
    d
}

fn algiers_utc(d: NaiveDate, h: u32, m: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(d.year(), d.month(), d.day(), h, m, 0)
        .single()
        .unwrap()
        - Duration::hours(1)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_cover_options_assign_override_conflict_cancel_and_replace() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let sun = next_sunday(today + Duration::days(7));
    let (s1, s2) = site.seed_amina_sessions(sun).await;

    // Seed a concurrent 08:00 session for the second teacher (Hala / Busy) on the same Sunday.
    let busy_session = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
            &[&busy_session, &ids::SIDR, &gid::SIDR_SECOND_B, &sun, &staff::STAFF_SIDR_HIND],
        )
        .await
        .unwrap();

    // Report and confirm Amina's absence 07:30-11:00 on that Sunday.
    let rep = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({
                "starts_at": algiers_utc(sun, 7, 30).to_rfc3339(),
                "ends_at": algiers_utc(sun, 11, 0).to_rfc3339(),
            })),
        )
        .await;
    assert_eq!(rep.status, StatusCode::CREATED, "{}", rep.body);
    let abs_id = rep.json()["id"].as_str().unwrap().to_string();
    assert_eq!(
        site.api(Who::Coordinator, Method::POST, &format!("/absences/{abs_id}/confirm"), None)
            .await
            .status,
        StatusCode::OK
    );

    // V4: Cover options for 08:00 session.
    let opts = site
        .api(Who::Coordinator, Method::GET, &format!("/sessions/{s1}/cover-options"), None)
        .await;
    assert_eq!(opts.status, StatusCode::OK, "{}", opts.body);
    let oj = opts.json();
    let ids_in = |key: &str| -> Vec<String> {
        oj[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["staff_id"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(ids_in("free").contains(&staff::STAFF_SIDR_KHALED.to_string()), "morning teacher is free: {oj}");
    assert!(ids_in("override").contains(&staff::STAFF_SIDR_HIND.to_string()), "busy teacher needs override: {oj}");
    assert!(ids_in("override").contains(&staff::STAFF_SIDR_SAID.to_string()), "afternoon teacher needs override: {oj}");
    assert!(ids_in("blocked").contains(&staff::STAFF_SIDR_AMINA.to_string()), "absent teacher is blocked: {oj}");
    let rachida = oj["free"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["staff_id"] == staff::STAFF_SIDR_RACHIDA.to_string());
    assert!(rachida.is_some() && rachida.unwrap()["has_account"] == false, "external sub has no account");

    // V6: Assigning busy teacher without override_reason -> 422 override_reason_required.
    let no_ov = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "assigned",
                "substitute_staff_id": staff::STAFF_SIDR_HIND
            })),
        )
        .await;
    assert_eq!(no_ov.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", no_ov.body);
    assert_eq!(no_ov.json()["code"], "override_reason_required");

    // V5: Assign free teacher (Khaled); sessions.teacher_id stays Amina; teacher_of_record is Khaled (cover).
    let assigned = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "assigned",
                "substitute_staff_id": staff::STAFF_SIDR_KHALED
            })),
        )
        .await;
    assert_eq!(assigned.status, StatusCode::OK, "{}", assigned.body);
    let dec1_id = assigned.json()["id"].as_str().unwrap().to_string();

    let planned: uuid::Uuid = site
        .db
        .owner
        .query_one("SELECT teacher_id FROM sessions WHERE id = $1", &[&s1])
        .await
        .unwrap()
        .get(0);
    assert_eq!(planned, staff::STAFF_SIDR_AMINA, "sessions.teacher_id must never be overwritten");

    // V9: Concurrent user sending stale expected_decision_id: null -> 409 cover_conflict with current_decision.
    let conflict = site
        .api(
            Who::Director,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "assigned",
                "substitute_staff_id": staff::STAFF_SIDR_HIND,
                "override_reason": "دمج الفوجين"
            })),
        )
        .await;
    assert_eq!(conflict.status, StatusCode::CONFLICT, "{}", conflict.body);
    let cj = conflict.json();
    assert_eq!(cj["code"], "cover_conflict");
    assert_eq!(cj["current_decision"]["id"], dec1_id);

    // V6 + V10: Replace with busy teacher using override_reason + change_reason -> old assignment ends with replaced.
    let replaced = site
        .api(
            Who::Director,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": dec1_id,
                "kind": "assigned",
                "substitute_staff_id": staff::STAFF_SIDR_HIND,
                "override_reason": "دمج الفوجين مؤقتًا",
                "change_reason": "خالد انشغل بحصة أخرى"
            })),
        )
        .await;
    assert_eq!(replaced.status, StatusCode::OK, "{}", replaced.body);
    let rj = replaced.json();
    let dec2_id = rj["id"].as_str().unwrap().to_string();
    assert_eq!(rj["substitute"]["override_flags"], json!(["busy"]));

    // V10: Removing substitute is a new decision `uncovered` with note + change_reason.
    let removed = site
        .api(
            Who::Director,
            Method::PUT,
            &format!("/sessions/{s1}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": dec2_id,
                "kind": "uncovered",
                "note": "بانتظار بديل جديد",
                "change_reason": "تعذّر دمج الفوجين"
            })),
        )
        .await;
    assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
    let ended_causes: Vec<String> = site
        .db
        .owner
        .query("SELECT ended_cause::text FROM cover_assignments WHERE session_id = $1", &[&s1])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(ended_causes, vec!["replaced", "replaced"]);

    // V7 + V8: On s2, uncovered without note refused; cancel succeeds (session becomes cancelled with teacher_absence).
    let bad_unc = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s2}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "uncovered"
            })),
        )
        .await;
    assert_eq!(bad_unc.status, StatusCode::UNPROCESSABLE_ENTITY);

    let cancelled = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s2}/cover"),
            Some(json!({
                "absence_id": abs_id,
                "expected_decision_id": null,
                "kind": "cancelled",
                "note": "لا يوجد بديل متاح"
            })),
        )
        .await;
    assert_eq!(cancelled.status, StatusCode::OK, "{}", cancelled.body);
    let s2_status: String = site
        .db
        .owner
        .query_one("SELECT status::text FROM sessions WHERE id = $1", &[&s2])
        .await
        .unwrap()
        .get(0);
    assert_eq!(s2_status, "cancelled");

    // Withdrawing the absence supersedes decisions and reinstates the cancelled session s2!
    let withdrawn = site
        .api(
            Who::Director,
            Method::POST,
            &format!("/absences/{abs_id}/withdraw"),
            Some(json!({ "reason": "حضرت المعلّمة في الموعد" })),
        )
        .await;
    assert_eq!(withdrawn.status, StatusCode::OK, "{}", withdrawn.body);
    let s2_after: String = site
        .db
        .owner
        .query_one("SELECT status::text FROM sessions WHERE id = $1", &[&s2])
        .await
        .unwrap()
        .get(0);
    assert_eq!(s2_after, "scheduled", "withdrawing absence must reinstate cancelled session");

    // V8 (has_marks): cancelling a session that already has a register mark is refused with 409 session_has_marks.
    let rep2 = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({
                "starts_at": algiers_utc(sun, 7, 30).to_rfc3339(),
                "ends_at": algiers_utc(sun, 11, 0).to_rfc3339(),
            })),
        )
        .await;
    let abs2_id = rep2.json()["id"].as_str().unwrap().to_string();
    site.api(Who::Coordinator, Method::POST, &format!("/absences/{abs2_id}/confirm"), None).await;
    let reg_id = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
             VALUES ($1, $2, $3, $4, $5, 'session', $6, now())",
            &[&reg_id, &ids::SIDR, &s2, &gid::SIDR_THIRD_A, &sun, &Who::Director.membership()],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, batch_id) \
             VALUES ($1, $2, $3, $4, 'present', $5, now(), $6)",
            &[&new_id(), &ids::SIDR, &reg_id, &seed::students::ids::STUDENT_AMINE, &Who::Director.membership(), &new_id()],
        )
        .await
        .unwrap();

    let cancel_marked = site
        .api(
            Who::Coordinator,
            Method::PUT,
            &format!("/sessions/{s2}/cover"),
            Some(json!({
                "absence_id": abs2_id,
                "expected_decision_id": null,
                "kind": "cancelled"
            })),
        )
        .await;
    assert_eq!(cancel_marked.status, StatusCode::CONFLICT, "{}", cancel_marked.body);
    assert_eq!(cancel_marked.json()["code"], "session_has_marks");

    // History records every decision taken on s1.
    let hist = site
        .api(Who::Coordinator, Method::GET, &format!("/sessions/{s1}/cover"), None)
        .await;
    assert_eq!(hist.status, StatusCode::OK);
    assert_eq!(hist.json().as_array().unwrap().len(), 3);
}
