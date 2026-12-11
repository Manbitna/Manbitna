//! Self check-in (feature 020). A mark recorded by a scan is a draft the teacher always overrides
//! (T025, T026; research R5), whatever the clocks say, and the register read tells where it came from
//! (T010).

mod common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::AttendanceSite;
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_teacher_of_record_gets_a_key_and_only_while_the_register_is_open() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let path = format!("/sessions/{session}/register");

    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    let key = &reg["check_in"];
    assert_eq!(key["phone_key"].as_str().map(str::len), Some(44), "{reg}");
    assert!(key["window_opens_at"].as_str() < key["window_closes_at"].as_str());

    let office = site.api(Who::Director, Method::GET, &path, None).await;
    assert_eq!(office.status, StatusCode::OK, "{}", office.body);
    assert!(office.json().get("check_in").is_none(), "the office gets no key");

    let set = |on: bool| format!("UPDATE attendance_settings SET self_check_in = {on}");
    site.db.owner.batch_execute(&set(false)).await.unwrap();
    assert!(site.api(Who::Amina, Method::GET, &path, None).await.json().get("check_in").is_none(), "turned off");
    site.db.owner.batch_execute(&set(true)).await.unwrap();

    let roster: Vec<String> =
        reg["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let now = Utc::now().to_rfc3339();
    let ops: Vec<_> =
        roster.iter().map(|s| json!({"op_id": new_id(), "student_id": s, "mark": "present", "marked_at": now})).collect();
    let body = json!({"batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now, "student_ids": roster}});
    let sent = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(body)).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert!(site.api(Who::Amina, Method::GET, &path, None).await.json().get("check_in").is_none(), "submitted");
}

fn entry(register: &Value, student: &str) -> Value {
    register["roster"].as_array().unwrap().iter().find(|r| r["student_id"] == student).unwrap().clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teachers_mark_beats_a_self_recorded_one_even_when_it_is_older() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let path = format!("/sessions/{session}/register");
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    let student = reg["roster"][0]["student_id"].as_str().unwrap().to_string();
    assert_eq!(entry(&reg, &student)["source"], Value::Null);

    // The teacher marks one pupil, which creates the register; then that row becomes a scan's.
    let sync = |mark: &str, at: chrono::DateTime<Utc>| {
        json!({"batch_id": new_id(), "ops": [{"op_id": new_id(), "student_id": student, "mark": mark, "marked_at": at.to_rfc3339()}]})
    };
    let first = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(sync("late", Utc::now()))).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    assert_eq!(entry(&reg, &student)["source"], "teacher");
    // A scan's row, inserted as the owner (the source of a teacher's row cannot go back).
    site.db
        .owner
        .batch_execute(&format!(
            "BEGIN; SELECT app.begin_school_maintenance(school_id) FROM attendance_marks WHERE student_id = '{student}' LIMIT 1; \
             UPDATE attendance_marks SET mark = 'present', source = 'check_in_phone', marked_at = now(), received_at = now() \
              WHERE student_id = '{student}'; COMMIT;"
        ))
        .await
        .unwrap();
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    assert_eq!(entry(&reg, &student)["source"], "check_in_phone");

    // The teacher's offline mark was tapped an hour before the scan and still wins.
    let older = site.api(Who::Amina, Method::POST, &format!("{path}/sync"), Some(sync("absent", Utc::now() - Duration::hours(1)))).await;
    assert_eq!(older.status, StatusCode::OK, "{}", older.body);
    assert!(older.json()["conflicts"].as_array().is_none_or(Vec::is_empty), "{}", older.body);
    let reg = site.api(Who::Amina, Method::GET, &path, None).await.json();
    assert_eq!((&entry(&reg, &student)["mark"], &entry(&reg, &student)["source"]), (&json!("absent"), &json!("teacher")));
}
