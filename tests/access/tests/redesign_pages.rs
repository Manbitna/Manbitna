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

    // Another school's director reaches nothing of this school's, office or inbox.
    for path in &pages {
        let r = site.web(Who::NourDirector, Method::GET, path, None).await;
        assert_ne!(r.status, StatusCode::OK, "another school's director must not read {path}");
    }
    // A teacher and a guardian on their own role's path find no office page there (the office routes are not theirs).
    for (who, role) in [(Who::Amina, "teacher"), (Who::AminaGuardian, "guardian")] {
        // The calendar is read-only for a teacher by design (003 US1), so only the guardian is refused it.
        let mut tails = vec![format!("office/groups/{}", gid::SIDR_FIRST_A)];
        if role == "guardian" {
            tails.push("office/calendar".to_string());
        }
        for tail in tails {
            let r = site.web(who, Method::GET, &format!("/s/sidr/{role}/{tail}"), None).await;
            assert_ne!(r.status, StatusCode::OK, "{who:?} must not read {tail} as {role}");
        }
    }
    // Writers refuse every role but the office: no redirect, nothing changed.
    let same = [("sec-fetch-site", "same-origin")];
    for (tail, body) in [
        ("office/calendar/years", "label=x&starts_on=2040-09-01&ends_on=2041-06-30"),
        ("office/enrolments/transfer", "student_id=x&from_group_id=x&to_group_id=x&effective_on=2040-01-01&reason=abc"),
        ("inbox/drafts", "command=00000000-0000-7000-8000-000000000001"),
    ] {
        for (who, role) in [(Who::Amina, "teacher"), (Who::AminaGuardian, "guardian")] {
            if tail.starts_with("inbox") && role == "teacher" {
                continue; // a teacher may write notices to her own groups: the inbox rules are 005's
            }
            let r = site.web_with(who, Method::POST, &format!("/s/sidr/{role}/{tail}"), &same, Some(body)).await;
            assert_ne!(r.status, StatusCode::SEE_OTHER, "{who:?} must not write {tail} as {role}");
        }
        let r = site.web_with(Who::NourDirector, Method::POST, &format!("/s/sidr/director/{tail}"), &same, Some(body)).await;
        assert_ne!(r.status, StatusCode::SEE_OTHER, "another school's director must not write {tail}");
    }
    // The transfer form with no student is a redirect to the groups, never a dead page.
    let r = site.web(Who::Director, Method::GET, "/s/sidr/director/office/enrolments/transfer", None).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
}

/// 027 FR-024: a complete transfer or end-membership post without `confirmed` shows the review and changes nothing;
/// the same post with `confirmed=1` is the write.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn transfer_and_end_show_a_review_before_anything_is_written() {
    let Some(site) = AttendanceSite::start().await else { return };
    let group = format!("/s/sidr/director/office/groups/{}", gid::SIDR_FIRST_A);
    let page = site.web(Who::Director, Method::GET, &group, None).await;
    let student = page.body.split("_student_id\"").nth(1).and_then(|t| t.split("value=\"").nth(1)).and_then(|t| t.split('"').next()).expect("a transfer sheet with its student").to_string();
    let same = [("sec-fetch-site", "same-origin")];
    let body = format!("student_id={student}&from_group_id={}&to_group_id={}&effective_on=2040-01-01&reason=review", gid::SIDR_FIRST_A, gid::SIDR_SECOND_B);
    let path = "/s/sidr/director/office/enrolments/transfer";
    let r = site.web_with(Who::Director, Method::POST, path, &same, Some(&body)).await;
    assert_eq!(r.status, StatusCode::OK, "no write without the review");
    assert!(r.body.contains("data-testid=\"enrolment-review\"") && r.body.contains("review-confirm"), "the review is shown");
    let r = site.web_with(Who::Director, Method::POST, path, &same, Some(&format!("{body}&confirmed=1"))).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "confirm writes");
    // A complete form naming a student who is not in the group never reaches the write.
    let ghost = format!("student_id=00000000-0000-7000-8000-00000000dead&from_group_id={}&to_group_id={}&effective_on=2040-01-01&reason=review", gid::SIDR_FIRST_A, gid::SIDR_SECOND_B);
    let r = site.web_with(Who::Director, Method::POST, path, &same, Some(&ghost)).await;
    assert_ne!(r.status, StatusCode::SEE_OTHER, "no review, no write");
}
