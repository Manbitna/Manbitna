//! The menu's counts (051 FR-015, FR-016): each role gets only its figures, each figure is the count of the list
//! it leads to, and nothing crosses schools.

use access_tests::attendance::Who;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::AttendanceSite;

async fn counts(site: &AttendanceSite, who: Who) -> Value {
    let reply = site.api(who, Method::GET, "/menu/counts", None).await;
    assert_eq!(reply.status, StatusCode::OK, "{who:?}: {}", reply.body);
    reply.json()
}

/// The count on the first view of a list's data view, which is the view it opens on.
async fn first_view(site: &AttendanceSite, path: &str) -> i64 {
    let reply = site.web(Who::Director, Method::GET, path, None).await;
    assert_eq!(reply.status, StatusCode::OK, "{path}");
    let views = &reply.body[reply.body.find("class=\"dv-views\"").unwrap_or_else(|| panic!("{path} has views"))..];
    let count = &views[views.find("<bdi>").expect("a count") + 5..];
    count[..count.find("</bdi>").expect("closed")].parse().expect("a number")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_role_gets_only_its_own_figures() {
    let Some(site) = AttendanceSite::start().await else { return };
    let director = counts(&site, Who::Director).await;
    for key in ["notifications", "today", "behaviourNotes", "messages"] {
        assert!(director.get(key).is_some(), "director lacks {key}: {director}");
    }
    assert!(director.get("myRegisters").is_none());
    let desk = counts(&site, Who::DeskAdmin).await;
    assert!(desk.get("behaviourNotes").is_none(), "behaviour notes are the director's: {desk}");
    let teacher = counts(&site, Who::Amina).await;
    assert!(teacher.get("myRegisters").is_some() && teacher.get("today").is_none() && teacher.get("notifications").is_none(), "{teacher}");
    for who in [Who::Fatima, Who::Omar] {
        let family = counts(&site, who).await;
        assert_eq!(family.as_object().map(|o| o.len()), Some(1), "{who:?}: {family}");
    }
    // The web answers the same as badges, and only to a signed-in person of this school.
    let web = site.web(Who::Director, Method::GET, "/s/sidr/director/menu/counts", None).await;
    assert_eq!(web.status, StatusCode::OK);
    let other = site.web(Who::NourDirector, Method::GET, "/s/sidr/director/menu/counts", None).await;
    assert_ne!(other.status, StatusCode::OK);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_figure_is_the_count_of_its_list() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today = counts(&site, Who::Director).await["today"].clone();
    let absent = first_view(&site, "/s/sidr/director/attendance/absent").await;
    assert_eq!(today["absentToCall"].as_i64(), Some(absent), "«للاتصال»");
    let cover = first_view(&site, "/s/sidr/director/cover").await;
    assert_eq!(today["uncovered"].as_i64().is_some_and(|n| n <= cover), true, "sessions still without a teacher are among those to decide: {today} {cover}");
}

/// The seeded rosters and assignments start today; the registers of earlier days need them too.
async fn roster_since(site: &AttendanceSite, today: NaiveDate) {
    for table in ["group_enrolments", "teaching_assignments"] {
        site.db.owner.execute(&format!("UPDATE {table} SET starts_on = $1"), &[&(today - Duration::days(20))]).await.unwrap();
    }
}

/// 004 FR-028: the window counts teaching days, so a register older than the usual six days can still be
/// written, and is still listed and counted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_register_older_than_six_days_is_to_do_while_its_window_is_open() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    roster_since(&site, today).await;
    let before = counts(&site, Who::Amina).await["myRegisters"].as_i64().unwrap();
    let day = today - Duration::days(8);
    let (old, _) = site.seed_amina_sessions(day).await;
    assert_eq!(counts(&site, Who::Amina).await["myRegisters"].as_i64(), Some(before), "the window closed the next teaching day");
    // Four teaching days a week and a window of five of them: more than a week, whatever today is.
    site.db.owner.execute("UPDATE schools SET weekend_days = '{5,6,7}'", &[]).await.unwrap();
    site.db.owner.execute("UPDATE attendance_settings SET correction_window_teaching_days = 5", &[]).await.unwrap();
    let list = site.api(Who::Amina, Method::GET, "/registers/mine", None).await.json();
    let item = list["items"].as_array().unwrap().iter().find(|i| i["session"]["id"] == old.to_string()).unwrap_or_else(|| panic!("{list}"));
    assert_eq!((&item["view"], &list["from"]), (&json!("todo"), &json!(day.to_string())));
    assert_eq!(counts(&site, Who::Amina).await["myRegisters"].as_i64(), Some(before + 2));
}

/// 004 FR-028: the badge, the web list and the apps' list hold the same registers to take: a past one still
/// inside the window is counted, a future one is not, and one past the window says who records it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn own_registers_count_what_can_be_taken_now() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    roster_since(&site, today).await;
    let mine = async || counts(&site, Who::Amina).await["myRegisters"].as_i64().expect("a count");
    let before = mine().await;
    let (late, _) = site.seed_amina_sessions(today - Duration::days(1)).await;
    assert_eq!(mine().await, before + 2, "yesterday's unsent registers are due");
    let (future, _) = site.seed_amina_sessions(today + Duration::days(1)).await;
    let (old, _) = site.seed_amina_sessions(today - Duration::days(6)).await;
    assert_eq!(mine().await, before + 2, "neither a future one nor one past the window is");

    let list = site.api(Who::Amina, Method::GET, "/registers/mine", None).await.json();
    let view = |id: Uuid| list["items"].as_array().unwrap().iter().find(|i| i["session"]["id"] == id.to_string()).map(|i| i["view"].clone());
    assert_eq!((view(late), view(future), view(old)), (Some("todo".into()), Some("upcoming".into()), Some("closed".into())), "{list}");
    assert_eq!(list["items"].as_array().unwrap().iter().filter(|i| i["view"] == "todo").count() as i64, before + 2);

    let row = |body: &str, id: Uuid| body.contains(&format!("/teacher/sessions/{id}/register"));
    let list_rows = async |view: &str| {
        let page = site.web_with(Who::Amina, Method::GET, &format!("/s/sidr/teacher/registers?view={view}"), &[("hx-request", "true")], None).await;
        assert_eq!(page.status, StatusCode::OK);
        page.body
    };
    assert!(row(&list_rows("todo").await, late));
    assert!(row(&list_rows("upcoming").await, future));
    let closed = list_rows("closed").await;
    assert!(row(&closed, old) && closed.contains("تسجّله الإدارة"), "{closed}");
    let page = site.web(Who::Amina, Method::GET, &format!("/s/sidr/teacher/sessions/{old}/register"), None).await;
    assert!(page.body.contains("data-testid=\"register-closed\""), "{}", page.body);

    // The apps ask for no range; an explicit one covers the same nine days and no more.
    let range = |from: i64, to: i64| format!("/registers/mine?from={}&to={}", today + Duration::days(from), today + Duration::days(to));
    assert_eq!(site.api(Who::Amina, Method::GET, &range(-6, 3), None).await.status, StatusCode::OK);
    assert_eq!(site.api(Who::Amina, Method::GET, &range(-7, 3), None).await.status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// 027 FR-008: a late row of Today reminds the teacher; one whose register is not late does not offer it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_late_row_of_today_offers_the_reminder() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    roster_since(&site, today).await;
    let (late, _) = site.seed_amina_sessions(today - Duration::days(1)).await;
    let (future, _) = site.seed_amina_sessions(today + Duration::days(1)).await;
    let remind = |id: Uuid| format!("/s/sidr/director/sessions/{id}/register/remind");
    for (id, days, offered) in [(late, -1, true), (future, 1, false)] {
        let date = today + Duration::days(days);
        let page = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/office/today?from={date}&from_to={date}"), None).await;
        assert!(page.body.contains(&id.to_string()), "{}", page.body);
        assert_eq!(page.body.contains(&remind(id)), offered);
        let rows = site.api(Who::Director, Method::GET, &format!("/today?view=all&date={date}&limit=100"), None).await.json();
        let row = rows["items"].as_array().unwrap().iter().find(|r| r["session"]["id"] == id.to_string()).unwrap();
        assert_eq!((&row["remindable"], &row["register_session_id"]), (&json!(offered), &json!(id)), "{row}");
    }
    let sent = site.web_with(Who::Director, Method::POST, &remind(late), &[("sec-fetch-site", "same-origin"), ("hx-request", "true")], Some("")).await;
    assert_eq!(sent.status, StatusCode::NO_CONTENT);
}
