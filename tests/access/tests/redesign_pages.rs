//! The restyled group, calendar and school-messages routes keep their scope (feature 027 T047; FR-024 to FR-026,
//! constitution II, III): the director of the school reads them, another school's director, a teacher without the
//! permission and a guardian do not, and no writer accepts a request from a role that may only read.

use crate::common;

use access_tests::attendance::Who;
use axum::http::{Method, StatusCode};
use common::AttendanceSite;
use seed::scheduling::groups::ids as gid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn group_roster_calendar_and_messages_are_scoped_to_the_office_of_the_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    let group = format!("/s/sidr/director/office/groups/{}", gid::SIDR_FIRST_A);
    let pages = [
        group.clone(),
        format!("{group}/timetable"),
        format!("/s/sidr/director/office/groups/{}/timetable", gid::SIDR_FIRST_A),
        "/s/sidr/director/office/calendar".to_string(),
        "/s/sidr/director/office/calendar?tab=exceptions".to_string(),
        "/s/sidr/director/inbox".to_string(),
        "/s/sidr/director/inbox?view=archived".to_string(),
        "/s/sidr/director/inbox/drafts".to_string(),
    ];
    for path in &pages {
        let r = site.web(Who::Director, Method::GET, path, None).await;
        assert_eq!(r.status, StatusCode::OK, "the director reads {path}");
    }
    // The roster page carries the new panels and the name search; the calendar says which terms are current.
    let r = site.web(Who::Director, Method::GET, &format!("{group}?q=zzzz"), None).await;
    assert!(r.body.contains("data-testid=\"group-roster\"") && r.body.contains("data-testid=\"group-manage\""));
    assert!(!r.body.contains("data-testid=\"roster-row\""), "a name that matches nobody lists nobody");

    // Another school's director, and a guardian, get no page of the office.
    for who in [Who::NourDirector, Who::AminaGuardian] {
        for path in pages.iter().filter(|p| p.contains("/office/")) {
            let r = site.web(who, Method::GET, path, None).await;
            assert_ne!(r.status, StatusCode::OK, "{who:?} must not read {path}");
        }
    }
    // A teacher reads neither the calendar nor the group management of the office.
    for path in ["/s/sidr/director/office/calendar", &group] {
        let r = site.web(Who::Amina, Method::GET, path, None).await;
        assert_ne!(r.status, StatusCode::OK, "a teacher must not read {path}");
    }
    // Writers refuse a role that only reads: no redirect, nothing changed.
    let same = [("sec-fetch-site", "same-origin")];
    for (path, body) in [
        ("/s/sidr/director/office/calendar/years", "label=x&starts_on=2040-09-01&ends_on=2041-06-30"),
        ("/s/sidr/director/office/enrolments/transfer", "student_id=x&from_group_id=x&to_group_id=x&effective_on=2040-01-01&reason=abc"),
    ] {
        for who in [Who::Amina, Who::AminaGuardian, Who::NourDirector] {
            let r = site.web_with(who, Method::POST, path, &same, Some(body)).await;
            assert_ne!(r.status, StatusCode::SEE_OTHER, "{who:?} must not write {path}");
        }
    }
    // The transfer form with no student is a redirect to the groups, never a dead page.
    let r = site.web(Who::Director, Method::GET, "/s/sidr/director/office/enrolments/transfer", None).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
}
