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
    site.db
        .owner
        .query_one("SELECT row_to_json(a)::text FROM audit_events a WHERE school_id = $1 AND action = 'directory.printed' ORDER BY occurred_at DESC LIMIT 1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0)
}

async fn today(site: &AttendanceSite) -> NaiveDate {
    site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0)
}

/// Half past the hour the test started in, so the hourly reminder limit never straddles two clock hours.
fn mid_hour_ms() -> u64 {
    static AT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *AT.get_or_init(|| (chrono::Utc::now().timestamp() as u64 / 3600 * 3600 + 1800) * 1000)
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
