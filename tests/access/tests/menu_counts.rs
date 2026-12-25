//! The menu's counts (050 FR-015, FR-016): each role gets only its figures, each figure is the count of the list
//! it leads to, and nothing crosses schools.

use access_tests::attendance::Who;
use axum::http::{Method, StatusCode};
use serde_json::Value;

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
