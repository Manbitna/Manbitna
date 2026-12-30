//! Teacher correction window (Sidr 1 day vs closed past grace) and excuse-conversion role gating
//! (feature 004 US3 T085; V20, V21; FR-017, FR-025).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::AttendanceSite;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_corrections_enforce_window_and_excuse_conversion_roles() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (s_today, _) = site.seed_amina_sessions(today).await;

    // Submit today's register with student 0 absent.
    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{s_today}/register"), None).await;
    let roster: Vec<String> = reg.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    let now = Utc::now();
    let ops: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, sid)| {
            json!({
                "op_id": new_id(),
                "student_id": sid,
                "mark": if i == 0 { "absent" } else { "present" },
                "marked_at": now.to_rfc3339()
            })
        })
        .collect();
    let sub = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s_today}/register/sync"),
            Some(json!({
                "batch_id": new_id(),
                "ops": ops,
                "submit": { "submitted_at": now.to_rfc3339(), "student_ids": roster }
            })),
        )
        .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.body);

    // V21: Teacher tries to convert absent -> excused (not in excuse_conversion_roles) -> rejected `excuse_not_permitted`.
    let t_excuse = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{s_today}/register/corrections"),
            Some(json!({
                "batch_id": new_id(),
                "corrections": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "from_mark": "absent",
                    "to_mark": "excused",
                    "reason": "مكالمة ولي الأمر",
                    "marked_at": now.to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(t_excuse.status, StatusCode::OK, "{}", t_excuse.body);
    assert_eq!(t_excuse.json()["rejected"][0]["reason"], "excuse_not_permitted");

    // FR-029: so the choice is not offered to her, on the page or in the apps, and the refusal says who can.
    let can = async |who| site.api(who, Method::GET, &format!("/sessions/{s_today}/register"), None).await.json()["can"]["excuse"].clone();
    assert_eq!((can(Who::Amina).await, can(Who::DeskAdmin).await, can(Who::Director).await), (json!(false), json!(true), json!(true)));
    let path = format!("/s/sidr/teacher/sessions/{s_today}/register");
    let page = site.web(Who::Amina, Method::GET, &path, None).await.body;
    let sheet = &page[page.find(&format!("id=\"teacher-correct-{}\"", roster[0])).expect("her correction sheet")..];
    let choices = &sheet[..sheet.find("</select>").unwrap()];
    assert!(choices.contains("value=\"late\"") && !choices.contains("value=\"excused\""), "{choices}");
    let form = format!("student_id={}&from_mark=absent&to_mark=excused&reason=abcd", roster[0]);
    let refused = site.web_with(Who::Amina, Method::POST, &format!("{path}/corrections"), &[("sec-fetch-site", "same-origin")], Some(&form)).await;
    assert!(refused.body.contains("اطلب ذلك من الإدارة"), "{}", refused.body);

    // V21: Administrator converts absent -> excused -> accepted!
    let a_excuse = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/sessions/{s_today}/register/corrections"),
            Some(json!({
                "batch_id": new_id(),
                "corrections": [{
                    "op_id": new_id(),
                    "student_id": roster[0],
                    "from_mark": "absent",
                    "to_mark": "excused",
                    "reason": "اتصال ولي الأمر وتقديم العذر",
                    "marked_at": now.to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(a_excuse.status, StatusCode::OK, "{}", a_excuse.body);
    assert_eq!(a_excuse.json()["applied"][0]["effective_mark"], "excused");

    // V20: Old submitted session (10 days ago, past window + 3-day grace): teacher refused 423, admin allowed!
    let old_day = today - Duration::days(10);
    let old_sess = new_id();
    let old_reg = new_id();
    let student0: uuid::Uuid = roster[0].parse().unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source, locked_at, taught_at) \
             VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'taught', 'one_off', now() - interval '10 days', now() - interval '10 days')",
            &[&old_sess, &ids::SIDR, &gid::SIDR_FIRST_A, &old_day, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
             VALUES ($1, $2, $3, $4, $5, 'session', $6, now() - interval '10 days')",
            &[&old_reg, &ids::SIDR, &old_sess, &gid::SIDR_FIRST_A, &old_day, &Who::Amina.membership()],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, batch_id) \
             VALUES ($1, $2, $3, $4, 'absent', $5, now() - interval '10 days', $6)",
            &[&new_id(), &ids::SIDR, &old_reg, &student0, &Who::Amina.membership(), &new_id()],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute(
            "UPDATE registers SET status = 'submitted', revision = 2, roster_size = 1, \
                    submitted_at = now() - interval '10 days', submitted_by = $2 \
              WHERE id = $1",
            &[&old_reg, &Who::Amina.membership()],
        )
        .await
        .unwrap();

    let closed = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{old_sess}/register/corrections"),
            Some(json!({
                "batch_id": new_id(),
                "corrections": [{
                    "op_id": new_id(),
                    "student_id": student0,
                    "from_mark": "absent",
                    "to_mark": "present",
                    "reason": "محاولة تصحيح متأخرة",
                    "marked_at": now.to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(closed.status, StatusCode::LOCKED, "{}", closed.body);
    assert_eq!(closed.json()["code"], "correction_window_closed");

    let admin_ok = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/sessions/{old_sess}/register/corrections"),
            Some(json!({
                "batch_id": new_id(),
                "corrections": [{
                    "op_id": new_id(),
                    "student_id": student0,
                    "from_mark": "absent",
                    "to_mark": "present",
                    "reason": "تصحيح إداري بعد المراجعة",
                    "marked_at": now.to_rfc3339()
                }]
            })),
        )
        .await;
    assert_eq!(admin_ok.status, StatusCode::OK, "{}", admin_ok.body);
    assert_eq!(admin_ok.json()["applied"][0]["effective_mark"], "present");
}
