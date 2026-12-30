//! Offline sync protocol suite replaying the shared fixture `tests/fixtures/attendance/offline-scenario.json`
//! (feature 004 US3 T083; V16, V17, V18; research R3, R17).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::AttendanceSite;
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_sync_replays_shared_offline_scenario_and_handles_conflicts_and_incomplete() {
    let scenario: Value = serde_json::from_str(include_str!("../../fixtures/attendance/offline-scenario.json")).unwrap();
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s1, _s2) = site.seed_amina_sessions(today).await;

    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await;
    assert_eq!(reg.status, StatusCode::OK, "{}", reg.body);
    let roster: Vec<String> = reg.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    assert!(roster.len() >= 2);
    let base_now = Utc::now() - Duration::minutes(30);

    // V18: Submitting with an unmarked pupil returns 422 roster_incomplete with missing list.
    let inc = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "mark": "present",
                    "marked_at": (base_now - Duration::minutes(1)).to_rfc3339()
                }],
                "submit": {
                    "submitted_at": base_now.to_rfc3339(),
                    "student_ids": [roster[0]]
                }
            })),
        )
        .await;
    assert_eq!(inc.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", inc.body);
    let inc_j = inc.json();
    assert_eq!(inc_j["code"], "roster_incomplete");
    assert!(!inc_j["missing"].as_array().unwrap().is_empty());

    // Step 1: mark_draft_online + off-roster pupil rejected.
    let steps = scenario["steps"].as_array().unwrap();
    let step1 = &steps[0];
    let off_roster_id = new_id();
    let s1_ops: Vec<Value> = step1["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| {
            let slot = op["student_slot"].as_u64().unwrap() as usize;
            json!({
                "op_id": op["op_id"],
                "student_id": roster[slot],
                "mark": op["mark"],
                "marked_at": (base_now + Duration::minutes(op["offset_minutes"].as_i64().unwrap())).to_rfc3339()
            })
        })
        .chain(std::iter::once(json!({
            "op_id": new_id(),
            "student_id": off_roster_id,
            "mark": "present",
            "marked_at": (base_now + Duration::minutes(5)).to_rfc3339()
        })))
        .collect();
    let r1 = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({ "batch_id": step1["batch_id"], "ops": s1_ops })),
        )
        .await;
    assert_eq!(r1.status, StatusCode::OK, "{}", r1.body);
    let r1j = r1.json();
    assert_eq!(r1j["register"]["status"], "in_progress");
    assert_eq!(r1j["replayed"], false);
    assert_eq!(r1j["rejected"].as_array().unwrap().len(), 1);
    assert_eq!(r1j["rejected"][0]["reason"], "not_on_roster");

    // Stale draft op for slot 0 (earlier timestamp) reports a conflict and does not overwrite `absent`.
    let stale = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "mark": "present",
                    "marked_at": (base_now + Duration::minutes(1)).to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(stale.status, StatusCode::OK, "{}", stale.body);
    let sj = stale.json();
    assert_eq!(sj["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(sj["conflicts"][0]["server_mark"], "absent");

    // Step 2: offline_submit_all (mark remaining present + submit).
    let step2 = &steps[1];
    let sub_batch_id = step2["batch_id"].as_str().unwrap();
    let sub_ops: Vec<Value> = roster
        .iter()
        .enumerate()
        .skip(2)
        .map(|(i, sid)| {
            json!({
                "op_id": uuid::Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_000f_5000 + i as u128),
                "student_id": sid,
                "mark": "present",
                "marked_at": (base_now + Duration::minutes(10)).to_rfc3339()
            })
        })
        .collect();
    let submit_payload = json!({
        "batch_id": sub_batch_id,
        "ops": sub_ops,
        "submit": {
            "submitted_at": (base_now + Duration::minutes(10)).to_rfc3339(),
            "student_ids": roster
        }
    });
    let r2 = site
        .api(Who::Amina, Method::POST, &format!("/sessions/{s1}/register/sync"), Some(submit_payload.clone()))
        .await;
    assert_eq!(r2.status, StatusCode::OK, "{}", r2.body);
    assert_eq!(r2.json()["register"]["status"], "submitted");
    assert_eq!(r2.json()["replayed"], false);

    // Step 3 (V16): replay_lost_response -> returns stored response with replayed: true & single audit event.
    let r3 = site
        .api(Who::Amina, Method::POST, &format!("/sessions/{s1}/register/sync"), Some(submit_payload))
        .await;
    assert_eq!(r3.status, StatusCode::OK, "{}", r3.body);
    assert_eq!(r3.json()["replayed"], true);
    assert_eq!(r3.json()["register"]["status"], "submitted");
    let audit_sub_count: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'register.submitted'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audit_sub_count, 1, "replayed submit must emit only one audit event");

    // Step 4: reuse_batch_id_different_body -> 422 batch_id_reused.
    let r4 = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": sub_batch_id,
                "ops": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "mark": "present",
                    "marked_at": (base_now + Duration::minutes(11)).to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(r4.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r4.body);
    assert_eq!(r4.json()["code"], "batch_id_reused");

    // Step 5 (V17): second_device_submit_conflict -> 409 register_submitted, nothing overwritten.
    let step5 = &steps[4];
    let r5 = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/sync"),
            Some(json!({
                "batch_id": step5["batch_id"],
                "ops": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "mark": "present",
                    "marked_at": (base_now + Duration::minutes(12)).to_rfc3339()
                }],
                "submit": {
                    "submitted_at": (base_now + Duration::minutes(12)).to_rfc3339(),
                    "student_ids": roster
                }
            })),
        )
        .await;
    assert_eq!(r5.status, StatusCode::CONFLICT, "{}", r5.body);
    assert_eq!(r5.json()["code"], "register_submitted");

    // Step 6: correct_inside_window + compare-and-set mark_changed on stale correction.
    let step6 = &steps[5];
    let corr_op = &step6["corrections"][0];
    let r6 = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/corrections"),
            Some(json!({
                "batch_id": step6["batch_id"],
                "corrections": [{
                    "op_id": corr_op["op_id"],
                    "student_id": roster[0],
                    "from_mark": corr_op["from_mark"],
                    "to_mark": corr_op["to_mark"],
                    "reason": corr_op["reason"],
                    "marked_at": (base_now + Duration::minutes(15)).to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(r6.status, StatusCode::OK, "{}", r6.body);
    assert_eq!(r6.json()["applied"].as_array().unwrap().len(), 1);
    assert_eq!(r6.json()["applied"][0]["effective_mark"], "late");

    // Stale correction expecting `absent` now gets rejected with `mark_changed` and `current_mark: "late"`.
    let stale_corr = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s1}/register/corrections"),
            Some(json!({
                "batch_id": new_id(),
                "corrections": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "from_mark": "absent",
                    "to_mark": "present",
                    "reason": "تصحيح قديم متعارض",
                    "marked_at": (base_now + Duration::minutes(16)).to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(stale_corr.status, StatusCode::OK, "{}", stale_corr.body);
    assert_eq!(stale_corr.json()["rejected"][0]["reason"], "mark_changed");
    assert_eq!(stale_corr.json()["rejected"][0]["current_mark"], "late");
}

/// FR-026: a fill from a device that never saw the absence keeps it and does not submit; the same send
/// after the person has seen it submits. The first fill is what an installed app sends: no `from_mark`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stale_fill_never_replaces_an_absence_and_never_submits() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (s1, _) = site.seed_amina_sessions(today).await;
    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await.json();
    let roster: Vec<String> = reg["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let sync = async |ops: Vec<Value>, submit: bool| {
        let mut body = json!({ "batch_id": new_id(), "ops": ops });
        if submit {
            body["submit"] = json!({ "submitted_at": Utc::now().to_rfc3339(), "student_ids": roster });
        }
        let r = site.api(Who::Amina, Method::POST, &format!("/sessions/{s1}/register/sync"), Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        r.json()
    };
    let op = |sid: &str, mark: &str| json!({ "op_id": new_id(), "student_id": sid, "mark": mark, "marked_at": Utc::now().to_rfc3339() });

    sync(vec![op(&roster[0], "absent")], false).await;
    let filled = sync(roster.iter().map(|id| op(id, "present")).collect(), true).await;
    assert_eq!(filled["register"]["status"], "in_progress", "{filled}");
    assert_eq!(filled["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!((filled["conflicts"][0]["student_id"].as_str(), filled["conflicts"][0]["server_mark"].as_str()), (Some(roster[0].as_str()), Some("absent")));
    assert_eq!(filled["applied"].as_array().unwrap().len(), roster.len() - 1, "the other marks are kept");

    // Naming the mark changes it; the second send submits.
    let mut named = op(&roster[1], "late");
    named["from_mark"] = json!("present");
    assert_eq!(sync(vec![named], false).await["conflicts"], json!([]));
    assert_eq!(sync(vec![], true).await["register"]["status"], "submitted");
    let marks = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await.json();
    let mark = |id: &str| marks["roster"].as_array().unwrap().iter().find(|r| r["student_id"] == *id).unwrap()["mark"].clone();
    assert_eq!((mark(&roster[0]), mark(&roster[1])), (json!("absent"), json!("late")));
}

/// FR-026 without JavaScript: a page left open while another device marks an absence.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stale_form_shows_the_pupil_instead_of_submitting() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (s1, _) = site.seed_amina_sessions(today).await;
    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await.json();
    let roster: Vec<(String, String)> = reg["roster"].as_array().unwrap().iter().map(|r| (r["student_id"].as_str().unwrap().into(), r["name"].as_str().unwrap().into())).collect();
    let path = format!("/s/sidr/teacher/sessions/{s1}/register");
    let page = site.web(Who::Amina, Method::GET, &path, None).await;
    assert!(page.body.contains(&format!("name=\"was_{}\" value=\"\"", roster[0].0)), "the page says what it showed");

    let absent = json!({ "batch_id": new_id(), "ops": [{ "op_id": new_id(), "student_id": roster[0].0, "mark": "absent", "marked_at": Utc::now().to_rfc3339() }] });
    assert_eq!(site.api(Who::Amina, Method::POST, &format!("/sessions/{s1}/register/sync"), Some(absent)).await.status, StatusCode::OK);
    let form = |was: &str| {
        let mut f: Vec<String> = roster.iter().map(|(id, _)| format!("mark_{id}=present&was_{id}=")).collect();
        f[0] = format!("mark_{0}=present&was_{0}={was}", roster[0].0);
        format!("{}&submit=1", f.join("&"))
    };
    let stale = site.web_with(Who::Amina, Method::POST, &path, &[("sec-fetch-site", "same-origin")], Some(&form(""))).await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    assert!(stale.body.contains("أبقت المدرسة علامة مختلفة") && stale.body.contains(&roster[0].1));
    let status = site.api(Who::Amina, Method::GET, &format!("/sessions/{s1}/register"), None).await.json()["status"].clone();
    assert_eq!(status, "in_progress");
    // The page just shown names the absence, so changing it is now a decision, and the register goes.
    let seen = site.web_with(Who::Amina, Method::POST, &path, &[("sec-fetch-site", "same-origin")], Some(&form("absent"))).await;
    assert_eq!(seen.status, StatusCode::SEE_OTHER, "{}", seen.body);
}
