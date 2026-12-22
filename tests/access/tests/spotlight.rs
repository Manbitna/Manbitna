//! Spotlight (042, SC-004): `GET /spotlight` returns only what the membership may open. Hidden
//! pupils change nothing: no row, no count, no spelling suggestion.

use std::collections::BTreeSet;

use access_tests::attendance::Who;
use access_tests::seed::ids;
use axum::http::{Method, StatusCode};
use serde_json::Value;
use uuid::Uuid;

use crate::common::AttendanceSite;

async fn spotlight(site: &AttendanceSite, who: Who, query: &str) -> Value {
    let reply = site.api(who, Method::GET, &format!("/spotlight?{query}"), None).await;
    assert_eq!(reply.status, StatusCode::OK, "{who:?} {query}: {}", reply.body);
    reply.json()
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| format!("%{b:02X}")).collect()
}

/// Every pupil of a school with the name stored.
async fn pupils(site: &AttendanceSite, school: Uuid) -> Vec<(Uuid, String)> {
    site.db
        .owner
        .query(
            "SELECT s.id, p.name_ar FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = $1 AND s.status = 'enrolled' AND p.name_ar IS NOT NULL ORDER BY s.school_number",
            &[&school],
        )
        .await
        .expect("pupils")
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// The pupils `who` gets for a name, among records and task targets.
async fn seen(site: &AttendanceSite, who: Who, name: &str) -> BTreeSet<String> {
    let answer = spotlight(site, who, &format!("all=true&q={}", encode(name))).await;
    answer["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|r| r["kind"] == "student")
        .map(|r| r["id"].as_str().expect("id").rsplit(':').next().expect("uuid").to_string())
        .collect()
}

#[tokio::test]
async fn results_stop_at_the_memberships_reach() {
    let Some(site) = AttendanceSite::start().await else { return };
    let sidr = pupils(&site, ids::SIDR).await;
    assert!(!sidr.is_empty());

    for (id, name) in &sidr {
        let id = id.to_string();
        assert!(seen(&site, Who::Director, name).await.contains(&id), "the director finds {name}");
        // Another school never sees this pupil.
        assert!(!seen(&site, Who::NourDirector, name).await.contains(&id), "al-nour sees {name}");
    }

    // A guardian and a teacher see fewer pupils than the director, and nothing about the others.
    for who in [Who::AminaGuardian, Who::Morning] {
        let mut hidden = 0;
        for (id, name) in &sidr {
            let answer = spotlight(&site, who, &format!("all=true&q={}", encode(name))).await;
            if !seen(&site, who, name).await.contains(&id.to_string()) {
                hidden += 1;
                let text = answer.to_string();
                assert!(!text.contains(&id.to_string()), "{who:?} learns of {name}");
                assert!(answer["suggestion"].as_str().is_none_or(|s| !s.contains(name.as_str())), "{who:?} is offered {name}");
            }
        }
        assert!(hidden > 0, "{who:?} must not reach the whole school");
    }
}

#[tokio::test]
async fn tasks_follow_the_role() {
    let Some(site) = AttendanceSite::start().await else { return };
    let tasks = |answer: &Value| -> BTreeSet<String> {
        answer["rows"].as_array().expect("rows").iter().filter_map(|r| r["task"].as_str().map(str::to_string)).collect()
    };
    let director = tasks(&spotlight(&site, Who::Director, "all=true").await);
    let teacher = tasks(&spotlight(&site, Who::Morning, "all=true").await);
    let guardian = tasks(&spotlight(&site, Who::AminaGuardian, "all=true").await);
    assert!(director.contains("enrol"), "{director:?}");
    assert!(!teacher.contains("enrol") && !teacher.contains("pay"), "{teacher:?}");
    assert!(guardian.iter().all(|t| t.starts_with("child-")), "{guardian:?}");

    // A record the membership cannot open gives no task list.
    let (other, _) = pupils(&site, ids::SIDR).await.into_iter().next().expect("a pupil");
    let foreign = spotlight(&site, Who::NourDirector, &format!("record=student:{other}")).await;
    assert_eq!(foreign["rows"].as_array().expect("rows").len(), 0);

    let anonymous = site.web(Who::Director, Method::GET, "/api/v1/m/00000000-0000-0000-0000-000000000000/spotlight", None).await;
    assert_ne!(anonymous.status, StatusCode::OK);
}
