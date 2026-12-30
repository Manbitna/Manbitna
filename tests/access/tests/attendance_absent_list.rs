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

async fn school_today(site: &AttendanceSite) -> NaiveDate {
    site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0)
}

/// Amina submits the first session of `day` with its first two pupils absent.
async fn submit_two_absences(site: &AttendanceSite, day: NaiveDate) {
    let (session, _) = site.seed_amina_sessions(day).await;
    let register = site.api(Who::Amina, Method::GET, &format!("/sessions/{session}/register"), None).await;
    let roster: Vec<String> = register.json()["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let now = Utc::now().to_rfc3339();
    let ops: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, student)| json!({ "op_id": new_id(), "student_id": student, "mark": if i < 2 { "absent" } else { "present" }, "marked_at": now }))
        .collect();
    let body = json!({ "batch_id": new_id(), "ops": ops, "submit": { "submitted_at": now, "student_ids": roster } });
    let sent = site.api(Who::Amina, Method::POST, &format!("/sessions/{session}/register/sync"), Some(body)).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    let stored: i64 = site.db.owner.query_one("SELECT count(*) FROM student_attendance_effective WHERE session_id = $1 AND effective_mark = 'absent'", &[&session]).await.unwrap().get(0);
    assert_eq!(stored, 2, "{}", sent.body);
}

/// The entries of a view of `day`, by pupil.
async fn view(site: &AttendanceSite, day: NaiveDate, view: &str) -> Vec<serde_json::Value> {
    let list = site.api(Who::Director, Method::GET, &format!("/attendance/absent-pupils?date={day}&view={view}"), None).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    list.json()["items"].as_array().unwrap().clone()
}

async fn menu_to_call(site: &AttendanceSite) -> i64 {
    site.api(Who::Director, Method::GET, "/menu/counts", None).await.json()["today"]["absentToCall"].as_i64().unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_entry_stays_to_call_until_the_family_is_reached() {
    // 004 FR-031: only «تم الرد» and «تُركت رسالة» take the family off the list and out of the menu count.
    let Some(site) = AttendanceSite::start().await else { return };
    let today = school_today(&site).await;
    submit_two_absences(&site, today).await;
    let entries = view(&site, today, "tocall").await;
    assert_eq!((entries.len() as i64, menu_to_call(&site).await), (2, 2));

    let (last, first) = (&entries[1], &entries[0]);
    for (entry, outcome, left) in [
        (first, None, 2),
        (first, Some("no_answer"), 2),
        (first, Some("wrong_number"), 2),
        (first, Some("left_message"), 1),
        (last, Some("no_answer"), 1),
        (last, Some("reached"), 0),
        // A later unanswered call does not undo the one that reached the family.
        (last, Some("no_answer"), 0),
    ] {
        let calls = format!("/students/{}/contact-attempts", entry["student"]["id"].as_str().unwrap());
        let options = site.api(Who::Director, Method::GET, &calls, None).await.json();
        let mut call = json!({
            "client_id": new_id(), "guardian_id": options["guardians"][0]["guardian_id"],
            "purpose": "absence_follow_up", "attendance_mark_id": entry["mark_id"],
        });
        if let Some(outcome) = outcome {
            call["outcome"] = json!(outcome);
        }
        let saved = site.api(Who::Director, Method::POST, &calls, Some(call)).await;
        assert_eq!(saved.status, StatusCode::CREATED, "{}", saved.body);
        assert_eq!(view(&site, today, "tocall").await.len(), left, "after {outcome:?}");
        assert_eq!(menu_to_call(&site).await, left as i64, "the menu follows the list after {outcome:?}");
        let now = view(&site, today, "all").await.into_iter().find(|i| i["mark_id"] == entry["mark_id"]).unwrap();
        assert_eq!(now["contact"]["last_outcome"], json!(outcome), "the latest outcome is shown");
    }
    assert_eq!(view(&site, today, "called").await.len(), 2);
    assert!(view(&site, today, "called").await.iter().all(|i| i["contact"]["concluded"] == true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_from_a_past_day_is_about_that_day() {
    // 004 FR-031: from the web, through the links of the page itself.
    let Some(site) = AttendanceSite::start().await else { return };
    let today = school_today(&site).await;
    let yesterday = today - chrono::Duration::days(1);
    // The fixture's pupils join their groups today.
    site.db.owner.execute("UPDATE group_enrolments SET starts_on = starts_on - 7", &[]).await.unwrap();
    submit_two_absences(&site, yesterday).await;
    submit_two_absences(&site, today).await;
    let web = async |method: Method, path: &str, body: Option<&str>| {
        let reply = site.web_with(Who::Director, method, path, &[("sec-fetch-site", "same-origin")], body).await;
        assert!(reply.status == StatusCode::OK || reply.status == StatusCode::SEE_OTHER, "{path}: {} {}", reply.status, reply.body);
        reply
    };
    let attr = |text: &str, before: &str| -> String {
        let from = text.find(before).unwrap_or_else(|| panic!("{before} is on the page")) + before.len();
        text[from..][..text[from..].find('"').unwrap()].replace("&amp;", "&").replace("&#38;", "&")
    };
    let sheet_of = async |day: NaiveDate| {
        let list = web(Method::GET, &format!("/s/sidr/director/attendance/absent?date={day}"), None).await;
        let at = list.body.find("/contact?date=").unwrap_or_else(|| panic!("no call link on {day}: {}", list.body));
        attr(&list.body[list.body[..at].rfind('"').unwrap()..], "\"")
    };
    let (old, new) = (sheet_of(yesterday).await, sheet_of(today).await);
    let student = &old["/s/sidr/director/students/".len()..][..36];
    assert!(new.contains(student), "the same pupil on both days");
    let log = format!("/s/sidr/director/students/{student}/contact-attempts");
    let fields = |body: &str, outcome: &str| {
        let mark = attr(body, r#"name="attendance_mark_id" value=""#);
        assert_eq!(attr(body, r#"data-mark=""#), mark, "the dial and the form name the same entry");
        let (call, guardian) = (attr(body, r#"data-client=""#), attr(body, r#"data-guardian=""#));
        (call.clone(), format!("client_id={call}&guardian_id={guardian}&purpose=absence_follow_up&attendance_mark_id={mark}{outcome}"))
    };

    // A dial about today's entry, still open, is not the call of yesterday's sheet.
    let (dialled, dial) = fields(&web(Method::GET, &new, None).await.body, "");
    web(Method::POST, &log, Some(&dial)).await;
    let (call, reached) = fields(&web(Method::GET, &old, None).await.body, &format!("&date={yesterday}&outcome=reached"));
    assert_ne!(call, dialled);
    let saved = web(Method::POST, &log, Some(&reached)).await;
    let back = saved.headers["location"].to_str().unwrap().to_string();
    assert!(back.contains(&format!("date={yesterday}&mark=")), "the sheet keeps the day and the entry: {back}");

    let entry = async |day: NaiveDate| view(&site, day, "all").await.into_iter().find(|i| i["student"]["id"] == student).unwrap();
    let (past, present) = (entry(yesterday).await, entry(today).await);
    assert_eq!((&past["contact"]["concluded"], &past["contact"]["last_outcome"]), (&json!(true), &json!("reached")), "yesterday is followed up");
    assert_eq!((&present["contact"]["concluded"], &present["contact"]["last_outcome"]), (&json!(false), &json!(null)), "today is not");
    assert_eq!((view(&site, yesterday, "tocall").await.len(), menu_to_call(&site).await), (1, 2));

    // The id of a call never moves to another entry.
    let stolen = reached.replace(&call, &dialled);
    let refused = site.web_with(Who::Director, Method::POST, &log, &[("sec-fetch-site", "same-origin")], Some(&stolen)).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
}
