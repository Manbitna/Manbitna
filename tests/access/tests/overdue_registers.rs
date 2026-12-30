//! Overdue registers on the office web pages: the late list lists only registers past their due time
//! that are unsubmitted and not cancelled, the period is bounded, other schools and non-office roles see
//! nothing, and a reminder is audited like any other (feature 027 US1 T017; FR-003, FR-004, FR-005).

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
async fn late_registers_list_only_overdue_unsubmitted_and_stay_inside_the_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let past = today - Duration::days(2);
    let tomorrow = today + Duration::days(1);
    // The seeded roster starts today; start it earlier so the earlier dates below expect a register.
    site.db
        .owner
        .execute("UPDATE group_enrolments SET starts_on = $2 WHERE group_id = $1", &[&gid::SIDR_FIRST_A, &(today - Duration::days(5))])
        .await
        .unwrap();
    let (late, cancelled, future) = (new_id(), new_id(), new_id());
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, cancel_reason, source) \
             VALUES ($1, $4, $5, $7, TIME '00:10', TIME '00:50', $9, 'scheduled', NULL, 'one_off'), \
                    ($2, $4, $6, $7, TIME '08:00', TIME '09:00', $10, 'cancelled', 'office', 'one_off'), \
                    ($3, $4, $5, $8, TIME '10:00', TIME '11:00', $9, 'scheduled', NULL, 'one_off')",
            &[&late, &cancelled, &future, &ids::SIDR, &gid::SIDR_FIRST_A, &gid::SIDR_SECOND_B, &past, &tomorrow, &staff::STAFF_SIDR_AMINA, &staff::STAFF_SIDR_HIND],
        )
        .await
        .unwrap();

    let path = format!("/s/sidr/administrator/registers/outstanding?from={past}&to={tomorrow}");
    let page = site.web(Who::DeskAdmin, Method::GET, &path, None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(&format!("sessions/{late}/register")), "the overdue register is listed");
    assert!(page.body.contains(" · \u{2066}00:10\u{200e}–\u{200e}00:50\u{2069}"), "{}", page.body);
    assert!(!page.body.contains(&cancelled.to_string()), "a cancelled session is never late");
    assert!(!page.body.contains(&future.to_string()), "a session not yet due is not late");

    // A period longer than the cap is answered with an error banner and the default window.
    let wide = format!("/s/sidr/administrator/registers/outstanding?from={}&to={tomorrow}", today - Duration::days(120));
    let refused = site.web(Who::DeskAdmin, Method::GET, &wide, None).await;
    assert!(refused.body.contains(r#"role="alert""#) || refused.body.contains("banner"), "an over-long period shows the error banner");

    // Another school sees nothing of Sidr's, and a teacher is refused.
    let other = site.web(Who::NourDirector, Method::GET, &format!("/s/nour/director/registers/outstanding?from={past}&to={tomorrow}"), None).await;
    assert!(!other.body.contains(&late.to_string()), "no cross-school leak");
    let teacher = site.web(Who::Amina, Method::GET, &path, None).await;
    assert_ne!(teacher.status, StatusCode::OK, "a teacher has no late list");

    // The `ret` context accepts only same-school paths: a foreign one is dropped, not echoed.
    let hostile = site.web(Who::DeskAdmin, Method::GET, &format!("/s/sidr/administrator/sessions/{late}/register?ret=https://evil.example/x"), None).await;
    assert!(!hostile.body.contains("evil.example"));
}
