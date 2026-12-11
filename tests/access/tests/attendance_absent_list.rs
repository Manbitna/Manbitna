//! Absent-pupils list returns only effective marks absent/late/excused from submitted registers of
//! non-cancelled sessions with follow-up status; office only (feature 004 US6 T134).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{NaiveDate, Utc};
use common::AttendanceSite;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_absent_list_returns_only_submitted_non_present_effective_marks_for_office() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s1, s2) = site.seed_amina_sessions(today).await;

    // Non-office refused.
    assert_eq!(site.api(Who::Amina, Method::GET, "/attendance/absent-pupils", None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.api(Who::Fatima, Method::GET, "/attendance/absent-pupils", None).await.status, StatusCode::FORBIDDEN);

    // Leave s2 in-progress with an absent draft -> must NOT appear!
    let r2 = site.api(Who::Amina, Method::GET, &format!("/sessions/{s2}/register"), None).await;
    let st2 = r2.json()["roster"][0]["student_id"].as_str().unwrap().to_string();
    let now = Utc::now();
    site.api(
        Who::Amina,
        Method::POST,
        &format!("/sessions/{s2}/register/sync"),
        Some(json!({ "batch_id": new_id(), "ops": [{ "op_id": new_id(), "student_id": st2, "mark": "absent", "marked_at": now.to_rfc3339() }] })),
    )
    .await;

    // Submit s1 with 1 absent and 1 late (rest present) -> exactly 2 items appear!
    let r1 = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await;
    let roster: Vec<String> = r1.json()["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let ops: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, sid)| {
            let mk = match i { 0 => "absent", 1 => "late", _ => "present" };
            json!({ "op_id": new_id(), "student_id": sid, "mark": mk, "marked_at": now.to_rfc3339() })
        })
        .collect();
    let sub = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({ "batch_id": new_id(), "ops": ops, "submit": { "submitted_at": now.to_rfc3339(), "student_ids": roster } })),
        )
        .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.body);

    let list = site
        .api(Who::DeskAdmin, Method::GET, &format!("/attendance/absent-pupils?date={today}"), None)
        .await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    let items = list.json()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["contact"]["attempts"], 0);
}
