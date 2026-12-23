//! Outstanding registers, overdue ordering, cancelled exclusion, hourly remind rate limit and
//! tenant isolation (feature 004 US4 T110; V22; FR-018, SC-001).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use common::AttendanceSite;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use serde_json::{json, Value};

/// Half past the hour the test started in, so the hourly reminder limit never straddles two clock hours.
fn mid_hour_ms() -> u64 {
    static AT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *AT.get_or_init(|| (Utc::now().timestamp() as u64 / 3600 * 3600 + 1800) * 1000)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_outstanding_lists_missing_excludes_cancelled_and_rate_limits_remind() {
    let config = app::Config { now_ms: mid_hour_ms, ..app::Config::default() };
    let Some(site) = AttendanceSite::start_with_config(config).await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let day = today;
    let s1 = new_id(); // «الأولى أ» — will be submitted
    let s2 = new_id(); // «الثالثة أ» — left unsubmitted (outstanding!)
    let s3 = new_id(); // «الثانية ب» — cancelled (never listed!)
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, cancel_reason, source) \
             VALUES ($1, $4, $5, $8, TIME '08:00', TIME '09:00', $9, 'scheduled', NULL, 'one_off'), \
                    ($2, $4, $6, $8, TIME '10:00', TIME '11:00', $9, 'scheduled', NULL, 'one_off'), \
                    ($3, $4, $7, $8, TIME '08:00', TIME '09:00', $10, 'cancelled', 'office', 'one_off')",
            &[&s1, &s2, &s3, &ids::SIDR, &gid::SIDR_FIRST_A, &gid::SIDR_THIRD_A, &gid::SIDR_SECOND_B, &day, &staff::STAFF_SIDR_AMINA, &staff::STAFF_SIDR_HIND],
        )
        .await
        .unwrap();

    // Submit s1 as DeskAdmin.
    let reg1 = site.api(Who::DeskAdmin, Method::GET, &format!("/sessions/{s1}/register"), None).await;
    let roster1: Vec<String> = reg1.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    assert!(!roster1.is_empty());
    let now = DateTime::from_timestamp_millis(mid_hour_ms() as i64).unwrap();
    let ops1: Vec<_> = roster1
        .iter()
        .map(|sid| json!({ "op_id": new_id(), "student_id": sid, "mark": "present", "marked_at": now.to_rfc3339() }))
        .collect();
    let sub1 = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": ops1,
                "submit": { "submitted_at": now.to_rfc3339(), "student_ids": roster1 }
            })),
        )
        .await;
    assert_eq!(sub1.status, StatusCode::OK, "{}", sub1.body);

    // Non-office roles refused on outstanding & remind.
    let q = format!("/registers/outstanding?from={day}&to={}", day + Duration::days(1));
    assert_eq!(site.api(Who::Amina, Method::GET, &q, None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.api(Who::Amina, Method::POST, &format!("/sessions/{s2}/register/remind"), None).await.status, StatusCode::FORBIDDEN);

    // Office lists outstanding: s2 is listed, s1 (submitted) and s3 (cancelled) are NOT.
    let out = site.api(Who::DeskAdmin, Method::GET, &q, None).await;
    assert_eq!(out.status, StatusCode::OK, "{}", out.body);
    let oj = out.json();
    let ids_out: Vec<String> = oj["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["session"]["id"].as_str().unwrap().to_string())
        .collect();
    assert!(ids_out.contains(&s2.to_string()), "unsubmitted s2 must be listed: {oj}");
    assert!(!ids_out.contains(&s1.to_string()), "submitted s1 must not be listed");
    assert!(!ids_out.contains(&s3.to_string()), "cancelled s3 must never be listed");
    assert!(oj["totals"]["expected"].as_i64().unwrap() >= 2);

    // Remind s2 once -> 202 Accepted; second remind in the same UTC clock hour -> 429 rate_limited.
    let rem1 = site.api(Who::DeskAdmin, Method::POST, &format!("/sessions/{s2}/register/remind"), None).await;
    assert_eq!(rem1.status, StatusCode::ACCEPTED, "{}", rem1.body);
    let rem2 = site.api(Who::DeskAdmin, Method::POST, &format!("/sessions/{s2}/register/remind"), None).await;
    assert_eq!(rem2.status, StatusCode::TOO_MANY_REQUESTS, "{}", rem2.body);
    assert_eq!(rem2.json()["code"], "rate_limited");

    // 012 FR-048: the director home posts the same route with htmx and gets a toast, not a redirect:
    // the hourly limit, a register sent meanwhile, and a first reminder, which is audited.
    let s4 = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '12:00', TIME '13:00', $5, 'scheduled', 'one_off')",
            &[&s4, &ids::SIDR, &gid::SIDR_THIRD_A, &day, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    for (session, told, code) in [(s2, "rate", Some("rate_limited")), (s1, "submitted", Some("register_submitted")), (s4, "sent", None)] {
        let path = format!("/s/sidr/administrator/sessions/{session}/register/remind");
        let reply = site.web_with(Who::DeskAdmin, Method::POST, &path, &[("hx-request", "true"), ("sec-fetch-site", "same-origin")], None).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{told}: {}", reply.body);
        let trigger: Value = serde_json::from_str(reply.headers["hx-trigger"].to_str().unwrap()).unwrap();
        assert!(trigger["toast"]["message"].as_str().is_some_and(|m| !m.is_empty()), "{told}: {trigger}");
        assert_eq!(trigger["toast"]["errorCode"].as_str(), code, "{told}: {trigger}");
    }
    let audited: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE entity_id = $1", &[&s4]).await.unwrap().get(0);
    assert_eq!(audited, 1, "the reminder from the home is audited like any other");

    // Other school (Nour) gets 404 when reminding Sidr's session.
    assert_eq!(
        site.api(Who::NourDirector, Method::POST, &format!("/sessions/{s2}/register/remind"), None).await.status,
        StatusCode::NOT_FOUND
    );
}
