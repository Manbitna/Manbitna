//! The office's session page and its management step on the redesigned routes (feature 027 T025; FR-008, FR-009,
//! constitution II, III): cancelled and upcoming sessions keep a page with no attendance action, a stale
//! management page is refused, and another school or a non-office role reaches neither.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate};
use common::AttendanceSite;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_page_states_and_management_are_scoped_to_the_office_of_the_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (future, cancelled) = (new_id(), new_id());
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
            &[&future, &ids::SIDR, &gid::SIDR_FIRST_A, &(today + Duration::days(1)), &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, cancel_reason, source) \
             VALUES ($1, $2, $3, $4, TIME '14:00', TIME '15:00', $5, 'cancelled', 'office', 'one_off')",
            &[&cancelled, &ids::SIDR, &gid::SIDR_THIRD_A, &today, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();

    // The office reads both states on one page, with no register form to write in.
    let up = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/sessions/{future}/register"), None).await;
    assert_eq!(up.status, StatusCode::OK);
    assert!(up.body.contains("data-testid=\"session-upcoming\"") && !up.body.contains("data-testid=\"register-form\""));
    let off = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/sessions/{cancelled}/register"), None).await;
    assert_eq!(off.status, StatusCode::OK);
    assert!(off.body.contains("data-testid=\"session-cancelled\"") && !off.body.contains("data-testid=\"register-form\""));

    // Another school's office, and a teacher or a guardian on the office path, get no page.
    for who in [Who::NourDirector] {
        let r = site.web(who, Method::GET, &format!("/s/sidr/director/sessions/{future}/register"), None).await;
        assert_ne!(r.status, StatusCode::OK, "{who:?} must not read it");
    }
    for who in [Who::Amina, Who::AminaGuardian] {
        let r = site.web(who, Method::GET, &format!("/s/sidr/director/sessions/{future}/register"), None).await;
        assert_ne!(r.status, StatusCode::OK, "{who:?} must not read the office page");
        let w = site.web_with(who, Method::POST, &format!("/s/sidr/director/office/sessions/{future}/apply"), &[("sec-fetch-site", "same-origin")], Some("kind=cancel&reason=abc&seen=x")).await;
        assert_ne!(w.status, StatusCode::SEE_OTHER, "{who:?} must not change a session");
    }

    // A management page opened before another change is refused and nothing is written.
    let stale = site.web_with(Who::Director, Method::POST, &format!("/s/sidr/director/office/sessions/{future}/apply"), &[("sec-fetch-site", "same-origin")], Some("kind=cancel&reason=%D8%AA%D8%AC%D8%B1%D8%A8%D8%A9&seen=older")).await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body.split("<h1").nth(1).unwrap_or("").chars().take(200).collect::<String>());
    let status: String = site.db.owner.query_one("SELECT status::text FROM sessions WHERE id = $1", &[&future]).await.unwrap().get(0);
    assert_eq!(status, "scheduled");
    let other = site.web_with(Who::NourDirector, Method::POST, &format!("/s/sidr/director/office/sessions/{future}/apply"), &[("sec-fetch-site", "same-origin")], Some("kind=cancel&reason=abc&seen=older")).await;
    assert_ne!(other.status, StatusCode::SEE_OTHER);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn today_and_the_timetable_pages_open_complete() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today = site.web(Who::Director, Method::GET, "/s/sidr/director/office/today", None).await;
    assert_eq!(today.status, StatusCode::OK);
    // The entrances panel has its title and its empty line before any refresh.
    assert!(today.body.contains("id=\"scan-recent-h\"") && today.body.contains("data-testid=\"scan-recent-empty\""));
    // The title bar of every page (009): full width on a phone.
    for path in ["office/timetables", "office/timetables/versions"] {
        let page = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/{path}"), None).await;
        assert!(page.body.contains("<header class=\"page-header band lattice\">"), "{path}");
        assert_eq!(page.body.contains("href=\"#prepare-sheet\""), path.ends_with("versions"), "{path}");
    }
}
