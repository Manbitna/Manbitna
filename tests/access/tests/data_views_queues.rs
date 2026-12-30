//! The queue lists of the data view (046 T014 to T020): counts, rows, forged ids, a second school,
//! each role's reach, bulk actions, old addresses and the print's audit entry, through the handlers.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate};
use common::{AttendanceSite, HttpReply};
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use serde_json::json;
use uuid::Uuid;

/// The rows of a list page.
fn table(body: &str) -> &str {
    body.split("<tbody").nth(1).and_then(|t| t.split("</tbody>").next()).unwrap_or("")
}

async fn post(site: &AttendanceSite, who: Who, path: &str, form: &str) -> HttpReply {
    site.web_with(who, Method::POST, path, &[("sec-fetch-site", "same-origin")], Some(form)).await
}

/// The rows printed, from the fake PDF (the document's HTML).
fn printed(reply: &HttpReply) -> &str {
    assert!(reply.body.starts_with("%PDF-fake"), "{}", reply.body);
    table(&reply.body)
}

async fn audit_of_print(site: &AttendanceSite) -> String {
    audit_of_print_of(site, ids::SIDR).await
}

async fn audit_of_print_of(site: &AttendanceSite, school: Uuid) -> String {
    site.db
        .owner
        .query_one("SELECT row_to_json(a)::text FROM audit_events a WHERE school_id = $1 AND action = 'directory.printed' ORDER BY occurred_at DESC LIMIT 1", &[&school])
        .await
        .unwrap()
        .get(0)
}

async fn today(site: &AttendanceSite) -> NaiveDate {
    site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0)
}

/// Half past the hour the test started in, so the hourly reminder limit never straddles two clock hours.
/// In the school's first hour of the day nothing of today is late yet, so the test takes the hour after.
fn mid_hour_ms() -> u64 {
    static AT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *AT.get_or_init(|| {
        let hour = chrono::Utc::now().timestamp() as u64 / 3600;
        // Algiers is one hour ahead of UTC all year.
        let first_hour = (hour + 1) % 24 == 0;
        ((hour + u64::from(first_hour)) * 3600 + 1800) * 1000
    })
}

async fn late_session(site: &AttendanceSite, group: Uuid, day: NaiveDate, teacher: Uuid) -> Uuid {
    let id = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '00:00', TIME '00:05', $5, 'scheduled', 'one_off')",
            &[&id, &ids::SIDR, &group, &day, &teacher],
        )
        .await
        .unwrap();
    id
}

async fn reminders(site: &AttendanceSite, session: Uuid) -> i64 {
    site.db
        .owner
        .query_one("SELECT count(*) FROM attendance_outbox WHERE kind = 'register.reminder' AND payload ->> 'session_id' = $1", &[&session.to_string()])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn late_registers_count_filter_print_and_remind_only_what_the_office_may_see() {
    let config = app::Config { now_ms: mid_hour_ms, ..app::Config::default() };
    let Some(site) = AttendanceSite::start_with_config(config).await else { return };
    let today = today(&site).await;
    // The fixtures' pupils joined recently; a past session is expected only for pupils already in.
    site.db.owner.execute("UPDATE group_enrolments SET starts_on = starts_on - 30 WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
    // A day's register is late after the school's cutoff (10:00 by default): not a matter of when the suite runs.
    site.db.owner.execute("UPDATE attendance_settings SET daily_cutoff_time = TIME '00:10' WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
    let earlier = late_session(&site, gid::SIDR_THIRD_A, today - Duration::days(2), staff::STAFF_SIDR_AMINA).await;
    let now = late_session(&site, gid::SIDR_THIRD_A, today, staff::STAFF_SIDR_AMINA).await;
    let base = "/s/sidr/director/registers/outstanding";
    let row = |id: Uuid| format!("value=\"{id}\"");

    let week = site.web(Who::Director, Method::GET, &format!("{base}?view=week&sort=-date"), None).await;
    assert_eq!(week.status, StatusCode::OK, "{}", week.body);
    let rows = table(&week.body);
    assert!(rows.find(&row(now)).unwrap() < rows.find(&row(earlier)).unwrap(), "latest first");
    // The default view is today, and an older address with a period opens the week view of it.
    let default = site.web(Who::Director, Method::GET, base, None).await;
    assert!(table(&default.body).contains(&row(now)) && !table(&default.body).contains(&row(earlier)));
    let old = site.web(Who::Director, Method::GET, &format!("{base}?from={0}&to={1}", today - Duration::days(2), today - Duration::days(1)), None).await;
    assert!(table(&old.body).contains(&row(earlier)) && !table(&old.body).contains(&row(now)));

    let api = site.api(Who::Director, Method::GET, "/registers/outstanding?view=week", None).await.json();
    let count = |key: &str| api["views"].as_array().unwrap().iter().find(|v| v["key"] == key).unwrap()["count"].as_i64().unwrap();
    assert_eq!(api["total"].as_i64(), Some(count("week")), "{api}");
    assert!(count("today") < count("week"));

    // Other roles and the other school get nothing of it.
    assert_eq!(site.web(Who::Amina, Method::GET, "/s/sidr/teacher/registers/outstanding", None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(post(&site, Who::Amina, "/s/sidr/teacher/registers/outstanding/remind", "all=1").await.status, StatusCode::FORBIDDEN);
    let nour = site.web(Who::NourDirector, Method::GET, "/s/nour/director/registers/outstanding?view=week", None).await;
    assert!(!nour.body.contains(&earlier.to_string()));
    let forged = post(&site, Who::NourDirector, "/s/nour/director/registers/outstanding/remind", &format!("view=week&id={earlier}")).await;
    assert_eq!(forged.status, StatusCode::SEE_OTHER, "{}", forged.body);
    assert_eq!(reminders(&site, earlier).await, 0);

    // Print: the selection, and nothing for a forged or unreadable id.
    let print = format!("{base}/print");
    let one = post(&site, Who::Director, &print, &format!("view=week&teacher={}&id={now}", staff::STAFF_SIDR_AMINA)).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let entry = audit_of_print(&site).await;
    assert!(entry.contains("outstanding") && entry.contains("teacher") && !entry.contains(&now.to_string()) && !entry.contains(&staff::STAFF_SIDR_AMINA.to_string()), "{entry}");
    for id in [new_id().to_string(), "x".into()] {
        let none = post(&site, Who::Director, &print, &format!("view=week&id={id}")).await;
        assert!(!printed(&none).contains("08:") && !printed(&none).contains("00:00"), "{}", none.body);
    }
    let all = site.api(Who::Director, Method::POST, "/registers/outstanding/print", Some(json!({ "view": "week" }))).await;
    assert_eq!(printed(&all).matches("<tr").count() as i64, count("week"));

    // Remind: the chosen one, once; a forged id reminds nobody.
    // Nothing chosen reminds nobody: an empty or unreadable body, and a form with no ticked row.
    for body in [None, Some(json!({})), Some(json!("not a selection")), Some(json!({ "view": "week", "ids": [] })), Some(json!({ "ids": ["junk"] }))] {
        let refused = site.api(Who::Director, Method::POST, "/registers/outstanding/remind", body.clone()).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{body:?}: {}", refused.body);
    }
    let base = "/s/sidr/director/registers/outstanding";
    for form in ["", "view=week&all=", "%%%"] {
        let back = post(&site, Who::Director, &format!("{base}/remind"), form).await;
        assert_eq!(back.status, StatusCode::SEE_OTHER, "{form:?}: {}", back.body);
        let location = back.headers["location"].to_str().unwrap().to_string();
        assert!(location.contains("problem=dv-nothing-selected"), "{location}");
        assert!(site.web(Who::Director, Method::GET, &location, None).await.body.contains("لم يُحدَّد أي سطر"), "{location}");
    }
    let queued: i64 = site.db.owner.query_one("SELECT count(*) FROM attendance_outbox WHERE kind = 'register.reminder'", &[]).await.unwrap().get(0);
    assert_eq!(queued, 0);

    let sent = site.api(Who::Director, Method::POST, "/registers/outstanding/remind", Some(json!({ "view": "week", "ids": [new_id()] }))).await;
    assert_eq!(sent.json()["reminded"], 0, "{}", sent.body);
    let sent = post(&site, Who::Director, &format!("{base}/remind"), &format!("view=week&id={now}")).await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
    assert_eq!((reminders(&site, now).await, reminders(&site, earlier).await), (1, 0));
    let again = site.api(Who::Director, Method::POST, "/registers/outstanding/remind", Some(json!({ "view": "week", "ids": [now] }))).await;
    assert_eq!(again.json()["reminded"], 0, "{}", again.body);
    let left = site.web(Who::Director, Method::GET, &format!("{base}?view=unreminded"), None).await;
    assert!(table(&left.body).contains(&row(earlier)) && !table(&left.body).contains(&row(now)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn absent_pupils_and_register_release_stay_inside_the_school_and_the_office() {
    let Some(site) = AttendanceSite::start().await else { return };
    let day: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Europe/Paris')::date", &[]).await.unwrap().get(0);
    let session = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '09:00', TIME '10:00', $5, 'scheduled', 'one_off')",
            &[&session, &ids::NOUR, &gid::NOUR_FIRST, &day, &staff::STAFF_NOUR_YUSUF],
        )
        .await
        .unwrap();
    let register = site.api(Who::NourYusuf, Method::GET, &format!("/sessions/{session}/register"), None).await.json();
    let roster: Vec<String> = register["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let now = chrono::Utc::now().to_rfc3339();
    let ops: Vec<_> = roster.iter().map(|s| json!({ "op_id": new_id(), "student_id": s, "mark": "absent", "marked_at": now })).collect();
    let sent = site
        .api(
            Who::NourYusuf,
            Method::POST,
            &format!("/sessions/{session}/register/sync"),
            Some(json!({ "batch_id": new_id(), "ops": ops, "submit": { "submitted_at": now, "student_ids": roster } })),
        )
        .await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    let all = roster.len() as i64;

    // Absent pupils: the views count, the print is the selection, nothing leaves the school.
    let base = "/s/nour/director/attendance/absent";
    let api = site.api(Who::NourDirector, Method::GET, "/attendance/absent-pupils?view=tocall", None).await.json();
    assert_eq!(api["total"].as_i64(), Some(all), "{api}");
    let mark = api["items"][0]["mark_id"].as_str().unwrap().to_string();
    let page = site.web(Who::NourDirector, Method::GET, base, None).await;
    assert_eq!(table(&page.body).matches("<tr").count() as i64, all, "{}", page.body);
    let called = site.web(Who::NourDirector, Method::GET, &format!("{base}?view=called"), None).await;
    assert!(!table(&called.body).contains(&mark));
    let one = post(&site, Who::NourDirector, &format!("{base}/print"), &format!("view=all&id={mark}")).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let other = site.api(Who::Director, Method::GET, "/attendance/absent-pupils?view=all", None).await;
    assert!(!other.body.contains(&mark), "{}", other.body);
    let forged = post(&site, Who::Director, "/s/sidr/director/attendance/absent/print", &format!("view=all&id={mark}")).await;
    assert_eq!(printed(&forged).matches("<td").count(), 0, "{}", forged.body);

    // Register release: the same, then the row's release.
    let base = "/s/nour/director/registers/release";
    let queue = site.web(Who::NourDirector, Method::GET, base, None).await;
    assert!(table(&queue.body).contains(&session.to_string()), "{}", queue.body);
    let view = site.api(Who::NourDirector, Method::GET, "/registers/awaiting-release/view", None).await.json();
    assert_eq!(view["total"], 1, "{view}");
    let one = site.api(Who::NourDirector, Method::POST, "/registers/awaiting-release/print", Some(json!({ "ids": [session] }))).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let entry = audit_of_print_of(&site, ids::NOUR).await;
    assert!(entry.contains("release") && !entry.contains(&session.to_string()), "{entry}");
    let forged = post(&site, Who::Director, "/s/sidr/director/registers/release/print", &format!("id={session}")).await;
    assert_eq!(printed(&forged).matches("<td").count(), 0, "{}", forged.body);
    let theirs = site.api(Who::Director, Method::POST, &format!("/sessions/{session}/register/release"), None).await;
    assert_ne!(theirs.status, StatusCode::OK, "{}", theirs.body);
    assert_eq!(site.web(Who::NourYusuf, Method::GET, "/s/nour/teacher/registers/release", None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.api(Who::NourYusuf, Method::GET, "/registers/awaiting-release/view", None).await.status, StatusCode::FORBIDDEN);
    let done = post(&site, Who::NourDirector, &format!("/s/nour/director/sessions/{session}/register/release"), "").await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    let left = site.api(Who::NourDirector, Method::GET, "/registers/awaiting-release/view", None).await.json();
    assert_eq!(left["total"], 0, "{left}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cover_lists_count_filter_and_print_only_what_the_desk_may_see() {
    let Some(site) = AttendanceSite::start().await else { return };
    let day = today(&site).await + Duration::days(7);
    let (first, second) = site.seed_amina_sessions(day).await;
    let reported = site
        .api(Who::Amina, Method::POST, "/absences", Some(json!({ "starts_at": format!("{day}T06:00:00Z"), "ends_at": format!("{day}T12:00:00Z") })))
        .await;
    assert_eq!(reported.status, StatusCode::CREATED, "{}", reported.body);
    let absence = reported.json()["id"].as_str().unwrap().to_string();
    let row = |id: &str| format!("value=\"{id}\"");
    let desk = "/s/sidr/director/cover";
    let list = "/s/sidr/director/absences";

    // Reported: waiting in its view, not yet in the past.
    let page = site.web(Who::Director, Method::GET, list, None).await;
    assert!(table(&page.body).contains(&row(&absence)), "{}", page.body);
    let past = site.web(Who::Director, Method::GET, &format!("{list}?view=past"), None).await;
    assert!(!table(&past.body).contains(&row(&absence)));
    let api = site.api(Who::Director, Method::GET, &format!("/absences?view=reported&staff_id={}", staff::STAFF_SIDR_AMINA), None).await.json();
    assert_eq!(api["total"], 1, "{api}");
    let one = post(&site, Who::Director, &format!("{list}/print"), &format!("view=reported&id={absence}")).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let entry = audit_of_print(&site).await;
    assert!(entry.contains("absences") && !entry.contains(&absence), "{entry}");
    assert_eq!(site.api(Who::Coordinator, Method::POST, &format!("/absences/{absence}/confirm"), None).await.status, StatusCode::OK);

    // Both sessions wait for a decision, on the desk and under the absence.
    let api = site.api(Who::Director, Method::GET, &format!("/cover/desk?view=todecide&date={day}"), None).await.json();
    assert_eq!(api["total"], 2, "{api}");
    let page = site.web(Who::Director, Method::GET, &format!("{desk}?date={day}"), None).await;
    assert!(table(&page.body).contains(&row(&first.to_string())) && table(&page.body).contains(&row(&second.to_string())), "{}", page.body);
    let decided = site.web(Who::Director, Method::GET, &format!("{desk}?date={day}&view=decided"), None).await;
    assert!(!table(&decided.body).contains(&first.to_string()));
    let hit = site.api(Who::Director, Method::GET, &format!("/absences/{absence}/sessions?view=todecide"), None).await.json();
    assert_eq!(hit["total"], 2, "{hit}");
    let one = post(&site, Who::Director, &format!("{list}/{absence}/print"), &format!("view=todecide&id={first}")).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let one = site.api(Who::Director, Method::POST, "/cover/desk/print", Some(json!({ "view": "todecide", "filters": { "date": day.to_string() }, "ids": [second] }))).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);

    // A teacher without the desk, and the other school, get none of it.
    for path in [format!("/cover/desk?view=todecide&date={day}"), format!("/absences/{absence}/sessions?view=todecide")] {
        assert_eq!(site.api(Who::Amina, Method::GET, &path, None).await.status, StatusCode::FORBIDDEN, "{path}");
    }
    assert_eq!(site.api(Who::Amina, Method::GET, "/absences?view=reported", None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(post(&site, Who::Amina, "/s/sidr/teacher/cover/print", "all=1").await.status, StatusCode::FORBIDDEN);
    let theirs = site.api(Who::NourDirector, Method::GET, &format!("/cover/desk?view=todecide&date={day}"), None).await;
    assert!(!theirs.body.contains(&first.to_string()), "{}", theirs.body);
    let forged = post(&site, Who::NourDirector, "/s/nour/director/cover/print", &format!("view=todecide&date={day}&id={first}")).await;
    assert_eq!(printed(&forged).matches("<td").count(), 0, "{}", forged.body);
    let forged = post(&site, Who::NourDirector, "/s/nour/director/absences/print", &format!("view=confirmed&id={absence}")).await;
    assert_eq!(printed(&forged).matches("<td").count(), 0, "{}", forged.body);
    assert_eq!(site.web(Who::NourDirector, Method::GET, &format!("/s/nour/director/absences/{absence}"), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(post(&site, Who::NourDirector, &format!("/s/nour/director/absences/{absence}/print"), "all=1").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn presence_requests_count_filter_and_print_only_for_those_who_handle_them() {
    let Some(site) = AttendanceSite::start().await else { return };
    access_tests::inbox::verify_sidr_guardians(&site.db).await;
    let sent = site
        .api(
            Who::Director,
            Method::POST,
            &format!("/students/{}/presence-requests", seed::students::ids::STUDENT_AMINE),
            Some(json!({ "urgency": "urgent", "reason": "medicalEmergency", "recipientGuardianIds": [seed::students::ids::GUARDIAN_FATIMA] })),
        )
        .await;
    assert!(sent.status.is_success(), "{} {}", sent.status, sent.body);
    let list = site.api(Who::Director, Method::GET, "/presence-requests?view=noanswer", None).await.json();
    assert_eq!(list["total"], 1, "{list}");
    let request = list["items"][0]["requestId"].as_str().unwrap().to_string();
    let base = "/s/sidr/director/presence";
    let page = site.web(Who::Director, Method::GET, base, None).await;
    assert!(table(&page.body).contains(&request), "{}", page.body);
    let past = site.web(Who::Director, Method::GET, &format!("{base}?state=closed"), None).await;
    assert!(!table(&past.body).contains(&request), "an old address opens the past view");
    let one = post(&site, Who::Director, &format!("{base}/print"), &format!("view=noanswer&id={request}")).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let entry = audit_of_print(&site).await;
    assert!(entry.contains("presence") && !entry.contains(&request), "{entry}");

    assert_eq!(site.web(Who::Amina, Method::GET, "/s/sidr/teacher/presence", None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(post(&site, Who::Amina, "/s/sidr/teacher/presence/print", "all=1").await.status, StatusCode::NOT_FOUND);
    assert!(!site.api(Who::Amina, Method::GET, "/presence-requests?view=noanswer", None).await.status.is_success());
    let theirs = site.api(Who::NourDirector, Method::GET, "/presence-requests?view=noanswer", None).await;
    assert!(!theirs.body.contains(&request), "{}", theirs.body);
    let forged = post(&site, Who::NourDirector, "/s/nour/director/presence/print", &format!("view=noanswer&id={request}")).await;
    assert_eq!(printed(&forged).matches("<td").count(), 0, "{}", forged.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn drafts_are_the_senders_own_and_bulk_publish_rechecks_every_one() {
    let Some(site) = AttendanceSite::start().await else { return };
    access_tests::inbox::verify_sidr_guardians(&site.db).await;
    let base = "/s/sidr/director/inbox/drafts";
    let made = post(&site, Who::Director, "/s/sidr/director/inbox/compose", &format!("command={}&mode=", "0190f000-0000-7000-8000-0000000000aa")).await;
    assert_eq!(made.status, StatusCode::SEE_OTHER, "{}", made.body);
    let page = site.web(Who::Director, Method::GET, base, None).await;
    let list = table(&page.body);
    let draft = list.split("name=\"id\" value=\"").nth(1).expect("a draft row").split('"').next().unwrap().to_string();
    let save = site.web(Who::Director, Method::GET, &format!("{base}/{draft}"), None).await;
    assert_eq!(save.status, StatusCode::OK);

    // No ticked row publishes nothing and says so.
    let none = post(&site, Who::Director, &format!("{base}/publish-selected"), "").await;
    assert_eq!(none.status, StatusCode::SEE_OTHER, "{}", none.body);
    assert_eq!(none.headers["location"].to_str().unwrap(), format!("{base}?none=1"));
    assert!(site.web(Who::Director, Method::GET, &format!("{base}?none=1"), None).await.body.contains("لم يُحدَّد أي سطر"));

    // Nothing to say yet: the confirmation names it and offers nothing to send.
    let empty = post(&site, Who::Director, &format!("{base}/publish-selected"), &format!("id={draft}")).await;
    assert!(empty.body.contains("data-testid=\"drafts-confirm\"") && !empty.body.contains("name=\"draft\""), "{}", empty.body);

    let other = site.web(Who::NourDirector, Method::GET, "/s/nour/director/inbox/drafts", None).await;
    assert!(!other.body.contains(&draft), "{}", other.body);
    let forged = post(&site, Who::NourDirector, "/s/nour/director/inbox/drafts/publish-selected", &format!("id={draft}")).await;
    assert!(!forged.body.contains("name=\"draft\""), "{}", forged.body);
    let digest = "0".repeat(64);
    let sent = post(&site, Who::NourDirector, "/s/nour/director/inbox/drafts/publish-confirmed",
        &format!("draft={draft}:1:{digest}:{}", "0190f000-0000-7000-8000-0000000000aa")).await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
    assert!(table(&site.web(Who::Director, Method::GET, base, None).await.body).contains(&draft), "a forged publish sent nothing");

    let one = post(&site, Who::Director, &format!("{base}/print"), &format!("id={draft}")).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let rows = site.api(Who::Director, Method::GET, "/inbox/drafts/rows", None).await.json();
    assert_eq!(rows["items"][0]["id"], draft.as_str(), "{rows}");
    let theirs = site.api(Who::NourDirector, Method::GET, "/inbox/drafts/rows", None).await;
    assert!(!theirs.body.contains(&draft), "{}", theirs.body);
    let entry = audit_of_print(&site).await;
    assert!(entry.contains("drafts") && !entry.contains(&draft), "{entry}");
    let none = post(&site, Who::NourDirector, "/s/nour/director/inbox/drafts/print", &format!("id={draft}")).await;
    assert_eq!(printed(&none).matches("<td").count(), 0, "{}", none.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fee_follow_up_totals_only_what_the_caller_may_see() {
    let Some(site) = AttendanceSite::start().await else { return };
    let base = "/s/sidr/director/finance/tuition";
    let made = site
        .api(
            Who::Director,
            Method::POST,
            "/tuition/charges",
            Some(json!({ "studentId": seed::students::ids::STUDENT_AMINE, "payerId": seed::students::ids::GUARDIAN_KARIM, "kind": "tuition", "description": "fictional", "periodMonth": "2020-01-01", "amount": 123_400, "dueOn": "2020-01-05" })),
        )
        .await;
    assert!(made.status.is_success(), "{} {}", made.status, made.body);
    let list = site.api(Who::Director, Method::GET, "/tuition/charges?view=overdue", None).await.json();
    let charge = list["items"][0]["id"].as_str().expect("a row").to_string();
    let sum: i64 = list["items"].as_array().unwrap().iter().map(|r| r["outstanding"].as_i64().unwrap()).sum();
    assert_eq!(list["totals"][0]["amount"].as_i64(), Some(sum), "{list}");
    let page = site.web(Who::Director, Method::GET, base, None).await;
    assert!(table(&page.body).contains(&charge) && page.body.contains("dv-totals"), "{}", page.body);
    let paid = site.web(Who::Director, Method::GET, &format!("{base}?status=paid"), None).await;
    assert!(!table(&paid.body).contains(&charge), "an old address opens the paid view");
    let one = post(&site, Who::Director, &format!("{base}/print"), &format!("view=overdue&id={charge}")).await;
    assert_eq!(printed(&one).matches("<tr").count(), 2, "the row and the total: {}", one.body);
    let entry = audit_of_print(&site).await;
    assert!(entry.contains("followup") && !entry.contains(&charge), "{entry}");

    assert!(!site.web(Who::Amina, Method::GET, "/s/sidr/teacher/finance/tuition", None).await.status.is_success());
    assert!(!post(&site, Who::Amina, "/s/sidr/teacher/finance/tuition/print", "all=1").await.status.is_success());
    assert!(!site.api(Who::Amina, Method::GET, "/tuition/charges?view=overdue", None).await.status.is_success());
    let theirs = site.api(Who::NourDirector, Method::GET, "/tuition/charges?view=all", None).await;
    assert!(!theirs.body.contains(&charge), "{}", theirs.body);
    let forged = post(&site, Who::NourDirector, "/s/nour/director/finance/tuition/print", &format!("view=all&id={charge}")).await;
    assert!(!printed(&forged).contains("1\u{202F}234"), "{}", forged.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn suggestions_show_each_person_only_what_they_already_see() {
    let Some(site) = AttendanceSite::start().await else { return };
    let id = "0190f000-0000-7000-8000-0000000000bb";
    let sent = site.api(Who::Amina, Method::POST, "/suggestions", Some(json!({ "id": id, "text": "fictional: water fountain" }))).await;
    assert!(sent.status.is_success(), "{} {}", sent.status, sent.body);
    let queue = site.api(Who::Director, Method::GET, "/suggestions?view=open", None).await.json();
    assert_eq!(queue["items"][0]["id"], id, "{queue}");
    let base = "/s/sidr/director/suggestions";
    assert!(table(&site.web(Who::Director, Method::GET, base, None).await.body).contains(id));
    assert!(!table(&site.web(Who::Director, Method::GET, &format!("{base}?state=answered"), None).await.body).contains(id));
    let own = site.web(Who::Amina, Method::GET, "/s/sidr/teacher/suggestions", None).await;
    assert!(table(&own.body).contains(id), "{}", own.body);
    let one = post(&site, Who::Director, &format!("{base}/print"), &format!("view=open&id={id}")).await;
    assert_eq!(printed(&one).matches("<tr").count(), 1, "{}", one.body);
    let entry = audit_of_print(&site).await;
    assert!(entry.contains("suggestions") && !entry.contains(id), "{entry}");

    let theirs = site.api(Who::NourDirector, Method::GET, "/suggestions?view=all", None).await;
    assert!(!theirs.body.contains(id), "{}", theirs.body);
    let forged = post(&site, Who::NourDirector, "/s/nour/director/suggestions/print", &format!("view=all&id={id}")).await;
    assert!(!forged.body.contains("water fountain"), "{}", forged.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn possible_duplicates_show_their_footer_to_those_who_review_them_only() {
    let Some(site) = AttendanceSite::start().await else { return };
    let page = site.web(Who::Director, Method::GET, "/s/sidr/director/students/duplicates", None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let api = site.api(Who::Director, Method::GET, "/student-duplicates", None).await.json();
    let total = api["total"].as_u64().unwrap();
    assert_eq!(page.body.contains("class=\"dv-foot\""), total > 0, "{api}");
    assert!(!site.web(Who::Amina, Method::GET, "/s/sidr/teacher/students/duplicates", None).await.status.is_success());
    assert!(!site.api(Who::Amina, Method::GET, "/student-duplicates", None).await.status.is_success());
}

/// Every queue's views, filters and order through its handler, and the addresses from before 046.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn old_addresses_open_their_view_and_filters_and_order_narrow_the_rows() {
    let Some(site) = AttendanceSite::start().await else { return };
    let shown = |body: &str| body.split("name=\"view\" value=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
    // (address, the view it opens; "" is the list's first view)
    for (path, view) in [
        ("registers/outstanding?range=today", ""),
        ("registers/outstanding?from=2026-01-01", "week"),
        ("registers/outstanding", ""),
        ("cover?date=2026-01-05", ""),
        ("absences?view=past&from=2026-01-01&to=2026-01-31", "past"),
        ("absences?view=nonsense", ""),
        ("presence?state=closed", "closed"),
        ("finance/tuition?status=due", "month"),
        ("finance/tuition?status=paid", "paid"),
        ("finance/tuition?status=waived", "all"),
        ("finance/tuition?status=overdue", ""),
        ("suggestions?state=answered", "answered"),
        ("inbox/drafts?sort=text", ""),
    ] {
        let page = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/{path}"), None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}: {}", page.body);
        assert!(page.body.contains("data-testid=\"data-view\""), "{path}");
        assert_eq!(shown(&page.body), view, "{path}");
    }

    let mut ids = Vec::new();
    for (amount, month) in [(1_000, "2020-01-01"), (9_000, "2020-02-01")] {
        let made = site
            .api(
                Who::Director,
                Method::POST,
                "/tuition/charges",
                Some(json!({ "studentId": seed::students::ids::STUDENT_AMINE, "payerId": seed::students::ids::GUARDIAN_KARIM, "kind": "tuition", "description": "fictional", "periodMonth": month, "amount": amount, "dueOn": month })),
            )
            .await;
        assert!(made.status.is_success(), "{} {}", made.status, made.body);
        ids.push(made.json()["id"].as_str().unwrap().to_string());
    }
    let order = |query: &'static str| {
        let site = &site;
        async move { site.api(Who::Director, Method::GET, &format!("/tuition/charges?{query}"), None).await.json() }
    };
    let first = |list: &serde_json::Value| list["items"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(first(&order("view=all&sort=amount").await), ids[0]);
    assert_eq!(first(&order("view=all&sort=-amount").await), ids[1]);
    let january = order("view=all&month=2020-01").await;
    assert_eq!(january["total"], 1, "{january}");
    assert_eq!(first(&january), ids[0]);
    assert_eq!(january["views"].as_array().unwrap().len(), 4, "{january}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn import_rows_views_count_the_batch_and_refuse_others() {
    let Some(site) = AttendanceSite::start().await else { return };
    let made = site
        .api(Who::Director, Method::POST, "/student-imports", Some(json!({ "file_name": "fictional.csv", "source_format": "csv", "date_format": "ymd", "rows_expected": 2 })))
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let batch = made.json()["batch_id"].as_str().unwrap().to_string();
    let row = |n: i32, name: &str, born: &str| json!({ "row_no": n, "student": { "name_ar": name, "date_of_birth": born, "sex": "male" }, "guardians": [{ "name_ar": "ولي أمر خيالي", "relationship": "father", "phone": "0551000001", "is_payer": "true" }] });
    let rows = json!({ "first_row_no": 1, "rows": [row(1, "تلميذ خيالي", "2014-01-01"), row(2, "تلميذة خيالية", "nonsense")] });
    let put = site.api(Who::Director, Method::PUT, &format!("/student-imports/{batch}/chunks/0"), Some(rows)).await;
    assert_eq!(put.status, StatusCode::OK, "{}", put.body);
    let analysed = site.api(Who::Director, Method::POST, &format!("/student-imports/{batch}/analyse"), None).await;
    assert_eq!(analysed.status, StatusCode::OK, "{}", analysed.body);

    let page = format!("/s/sidr/director/students/import/{batch}/rows");
    // The rows are a fragment of the batch page; a plain visit is sent there.
    let htmx = [("hx-request", "true")];
    let shown = site.web_with(Who::Director, Method::GET, &format!("{page}?filter=error"), &htmx, None).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
    assert!(shown.body.contains("class=\"dv-views\"") && shown.body.contains("تلميذة خيالية"), "{}", shown.body);
    assert!(!table(&shown.body).contains("تلميذ خيالي<"), "the ready row is not under errors");
    assert_eq!(site.web_with(Who::Amina, Method::GET, &format!("/s/sidr/teacher/students/import/{batch}/rows"), &htmx, None).await.status, StatusCode::FORBIDDEN);
    let other = site.web_with(Who::Director, Method::GET, &format!("/s/sidr/director/students/import/{}/rows", new_id()), &htmx, None).await;
    assert_eq!(other.status, StatusCode::NOT_FOUND, "{}", other.body);
}

/// More charges than one page: the counts, the sums and the second page cover every one of them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fee_follow_up_counts_and_sums_every_charge_not_the_page() {
    let Some(site) = AttendanceSite::start().await else { return };
    let before = site.api(Who::Director, Method::GET, "/tuition/charges?view=all&limit=1", None).await.json();
    let before_total = before["total"].as_i64().unwrap();
    let before_sum = before["totals"][0]["amount"].as_i64().unwrap();
    for n in 0..60_i64 {
        let month = format!("{}-{:02}-01", 2015 + n / 12, n % 12 + 1);
        let made = site
            .api(
                Who::Director,
                Method::POST,
                "/tuition/charges",
                Some(json!({ "studentId": seed::students::ids::STUDENT_AMINE, "payerId": seed::students::ids::GUARDIAN_KARIM, "kind": "tuition", "description": "fictional", "periodMonth": month, "amount": 100 + n, "dueOn": month })),
            )
            .await;
        assert!(made.status.is_success(), "{} {}", made.status, made.body);
    }
    let (total, sum) = (before_total + 60, before_sum + (0..60).map(|n| 100 + n).sum::<i64>());
    let first = site.api(Who::Director, Method::GET, "/tuition/charges?view=all&limit=50&sort=amount", None).await.json();
    assert_eq!(first["total"], total, "{first}");
    assert_eq!(first["totals"][0]["amount"], sum, "{first}");
    let all = first["views"].as_array().unwrap().iter().find(|v| v["key"] == "all").unwrap();
    assert_eq!(all["count"], total);
    let cursor = first["nextCursor"].as_str().unwrap();
    let second = site.api(Who::Director, Method::GET, &format!("/tuition/charges?view=all&limit=50&sort=amount&cursor={cursor}"), None).await.json();
    assert_eq!(second["items"].as_array().unwrap().len() as i64, total - 50, "{second}");
    assert_eq!(second["totals"][0]["amount"], sum, "the second page shows the same total");
    assert!(second["nextCursor"].is_null());
    let ids: std::collections::HashSet<&str> = first["items"].as_array().unwrap().iter().chain(second["items"].as_array().unwrap()).map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len() as i64, total, "no row twice, none missing");

    let base = "/s/sidr/director/finance/tuition";
    let page = site.web(Who::Director, Method::GET, &format!("{base}?view=all&cursor=o:50"), None).await;
    assert_eq!(table(&page.body).matches("data-testid=\"row\"").count() as i64, total - 50);
    let print = post(&site, Who::Director, &format!("{base}/print"), "view=all").await;
    assert_eq!(printed(&print).matches("<tr").count() as i64, total + 1, "every row and the total line");
}
