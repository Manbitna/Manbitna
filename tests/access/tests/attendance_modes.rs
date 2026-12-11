//! Daily vs per-session attendance modes, effective-dated mode changes never rewriting past days,
//! anchor session movement vs locked-anchor `session_has_marks`, and DST `due_at`
//! (feature 004 US7 T144; V23; FR-019, FR-021; research R1, R14).

use crate::common;

use access_tests::attendance::{Who, act_as};
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::AttendanceSite;
use db::registers::RegisterMarks;
use db::sessions::{CancelReason, cancel as cancel_session};
use db::timetable::Refusal as TtRefusal;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_modes_compare_daily_and_per_session_anchor_rules_and_next_day_change() {
    let Some(site) = AttendanceSite::start().await else { return };

    // 1. Same timetable shape (2 sessions for one group on one day):
    //    Sidr (daily) expects 1 register anchored on the first non-cancelled session;
    //    Nour (per_session) expects 2 registers.
    let sidr_today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let sa1 = new_id();
    let sa2 = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $3, $4, $5, TIME '08:00', TIME '09:00', $6, 'scheduled', 'one_off'), \
                    ($2, $3, $4, $5, TIME '10:00', TIME '11:00', $6, 'scheduled', 'one_off')",
            &[&sa1, &sa2, &ids::SIDR, &gid::SIDR_FIRST_A, &sidr_today, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();

    // Non-anchor session sa2 in daily mode returns 404 no_register_for_session with anchor_session_id = sa1!
    let non_anchor = site.api(Who::Amina, Method::GET, &format!("/sessions/{sa2}/register"), None).await;
    assert_eq!(non_anchor.status, StatusCode::NOT_FOUND, "{}", non_anchor.body);
    assert_eq!(non_anchor.json()["code"], "no_register_for_session");
    assert_eq!(non_anchor.json()["anchor_session_id"], sa1.to_string());

    // Cancelling sa1 BEFORE any register row exists moves the anchor to sa2!
    {
        let mut conn = site.db.app().await;
        let req = act_as(&site.db, &mut conn, Who::Director).await;
        let marks = RegisterMarks::new(&req.tx);
        cancel_session(&req, &marks, sa1, CancelReason::Office, Some("إلغاء قبل التسجيل"))
            .await
            .unwrap();
        req.commit().await.unwrap();
    }
    let moved_anchor = site.api(Who::Amina, Method::GET, &format!("/sessions/{sa2}/register"), None).await;
    assert_eq!(moved_anchor.status, StatusCode::OK, "{}", moved_anchor.body);
    assert_eq!(moved_anchor.json()["scope"], "day");

    // Once a day register row exists on sa2 (even with 1 draft mark), cancelling sa2 is refused with session_has_marks!
    let st0 = moved_anchor.json()["roster"][0]["student_id"].as_str().unwrap().to_string();
    let draft = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{sa2}/register/sync"),
            Some(json!({ "batch_id": new_id(), "ops": [{ "op_id": new_id(), "student_id": st0, "mark": "present", "marked_at": Utc::now().to_rfc3339() }] })),
        )
        .await;
    assert_eq!(draft.status, StatusCode::OK, "{}", draft.body);
    {
        let mut conn = site.db.app().await;
        let req = act_as(&site.db, &mut conn, Who::Director).await;
        let marks = RegisterMarks::new(&req.tx);
        let err = cancel_session(&req, &marks, sa2, CancelReason::Office, Some("محاولة إلغاء"))
            .await
            .unwrap_err();
        assert!(matches!(err, TtRefusal::SessionHasMarks), "daily anchor with register row cannot be cancelled: {err:?}");
    }

    // 2. Changing Sidr's mode to `per_session` applies from tomorrow (next school-local day); today stays `daily`!
    site.db
        .owner
        .execute("UPDATE schools SET attendance_mode = 'per_session' WHERE id = $1", &[&ids::SIDR])
        .await
        .unwrap();
    {
        let mut conn = site.db.app().await;
        let req = act_as(&site.db, &mut conn, Who::Director).await;
        let mode_today = db::attendance_settings::mode_on(&req.tx, sidr_today).await.unwrap();
        let mode_tomorrow = db::attendance_settings::mode_on(&req.tx, sidr_today + Duration::days(1)).await.unwrap();
        assert_eq!(mode_today, Some(domain::attendance::Mode::Daily), "today keeps its old expectation");
        assert_eq!(mode_tomorrow, Some(domain::attendance::Mode::PerSession), "change applies from next school-local day");
    }

    // 3. Nour (per_session): two sessions for one group on one day both expect registers (scope = `session`).
    let nour_today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Europe/Paris')::date", &[])
        .await
        .unwrap()
        .get(0);
    let na1 = new_id();
    let na2 = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $3, $4, $5, TIME '09:00', TIME '10:00', $6, 'scheduled', 'one_off'), \
                    ($2, $3, $4, $5, TIME '11:00', TIME '12:00', $6, 'scheduled', 'one_off')",
            &[&na1, &na2, &ids::NOUR, &gid::NOUR_FIRST, &nour_today, &staff::STAFF_NOUR_YUSUF],
        )
        .await
        .unwrap();
    let nout = site
        .api(Who::NourDirector, Method::GET, &format!("/registers/outstanding?from={nour_today}&to={}", nour_today + Duration::days(1)), None)
        .await;
    assert_eq!(nout.status, StatusCode::OK, "{}", nout.body);
    let n_items = nout.json()["items"].as_array().unwrap().clone();
    assert!(n_items.iter().any(|x| x["session"]["id"] == na1.to_string() && x["scope"] == "session"));
    assert!(n_items.iter().any(|x| x["session"]["id"] == na2.to_string() && x["scope"] == "session"));
}
