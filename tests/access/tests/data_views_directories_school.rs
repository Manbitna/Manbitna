//! The `directories-school` lists on the data view (046 FR-010, FR-011, FR-029): counts, rows and prints
//! stay in the caller's school, a forged id prints nothing, only the roles of the page reach it, and a
//! print leaves an audit entry without what was typed.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use common::AttendanceSite;
use seed::ids;

/// Page under `/s/{slug}/{role}/`, its API list and the query that asks for every row the print holds.
const LISTS: [(&str, &str, &str); 6] = [
    ("guardians", "/guardians", "view=all"),
    ("office/staff", "/staff?directory=teachers", "view=current"),
    ("admin/employees", "/staff?directory=employees", "view=current"),
    ("admin/people", "/admin/people?show=staff", ""),
    ("office/groups", "/groups", "view=active"),
    ("office/inventory", "/inventory", "view=service"),
];

/// The rows of a list page or of a printed document (the fake PDF is its HTML).
fn rows(body: &str) -> usize {
    body.split("<tbody").nth(1).and_then(|t| t.split("</tbody>").next()).map_or(0, |t| t.matches("<tr").count())
}

/// The ids a page offers to select.
fn selectable(body: &str) -> Vec<&str> {
    body.split("name=\"id\" value=\"").skip(1).filter_map(|p| p.split('"').next()).collect()
}

async fn print(site: &AttendanceSite, who: Who, path: &str, form: &str) -> common::HttpReply {
    site.web_with(who, Method::POST, &format!("{path}/print"), &[("sec-fetch-site", "same-origin")], Some(form)).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_list_counts_shows_and_prints_only_its_own_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    for (page, api, view) in LISTS {
        let path = format!("/s/sidr/director/{page}");
        let shown = site.web(Who::Director, Method::GET, &path, None).await;
        assert_eq!(shown.status, StatusCode::OK, "{page}: {}", shown.body);
        let own = selectable(&shown.body);
        assert!(!own.is_empty(), "{page} has rows");
        let nour = site.web(Who::NourDirector, Method::GET, &format!("/s/nour/director/{page}"), None).await;
        assert_eq!(nour.status, StatusCode::OK, "{page}: {}", nour.body);
        let theirs = selectable(&nour.body);
        assert!(own.iter().all(|id| !theirs.contains(id)), "{page}: no row is in both schools");

        // The API's total of the view is what printing all of the view holds.
        let join = if api.contains('?') { '&' } else { '?' };
        let listed = site.api(Who::Director, Method::GET, &format!("{api}{join}{view}"), None).await;
        assert_eq!(listed.status, StatusCode::OK, "{page}: {}", listed.body);
        let all = print(&site, Who::Director, &path, &format!("{view}&all=1")).await;
        assert_eq!(all.status, StatusCode::OK, "{page}: {}", all.body);
        assert!(all.body.starts_with("%PDF-fake"), "{page}");
        if let Some(total) = listed.json()["total"].as_i64() {
            assert_eq!(rows(&all.body) as i64, total, "{page}: {}", listed.body);
        }

        let one = print(&site, Who::Director, &path, &format!("{view}&id={}", own[0])).await;
        assert_eq!(rows(&one.body), 1, "{page}: {}", one.body);
        let mut forged: Vec<String> = vec![new_id().to_string(), "x".into()];
        forged.extend(theirs.first().map(|id| (*id).to_string()));
        for id in forged {
            let none = print(&site, Who::Director, &path, &format!("{view}&id={id}")).await;
            assert_eq!(none.status, StatusCode::OK, "{page}: {}", none.body);
            assert!(!own.iter().any(|o| none.body.contains(o)) && (id == "x" || !none.body.contains(&id)), "{page} {id}");
            assert_eq!(rows(&none.body), 0, "{page} {id}: {}", none.body);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_and_a_guardian_reach_none_of_these_lists() {
    let Some(site) = AttendanceSite::start().await else { return };
    for (page, api, _) in LISTS {
        for (who, role) in [(Who::Busy, "teacher"), (Who::Fatima, "guardian")] {
            let path = format!("/s/sidr/{role}/{page}");
            let shown = site.web(who, Method::GET, &path, None).await;
            assert_ne!(shown.status, StatusCode::OK, "{role} {page}");
            let printed = print(&site, who, &path, "all=1").await;
            assert!(!printed.body.starts_with("%PDF"), "{role} {page}");
            // A teacher may read the groups and the colleagues their own screens name; the rest is closed.
            if role == "guardian" {
                let listed = site.api(who, Method::GET, api, None).await;
                assert_ne!(listed.status, StatusCode::OK, "{role} {api}: {}", listed.body);
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_print_leaves_an_audit_entry_without_the_search_text() {
    let Some(site) = AttendanceSite::start().await else { return };
    for (page, _, view) in LISTS {
        let path = format!("/s/sidr/director/{page}");
        let before: i64 = count(&site).await;
        let reply = print(&site, Who::Director, &path, &format!("{view}&q=zzqx&all=1")).await;
        assert_eq!(reply.status, StatusCode::OK, "{page}: {}", reply.body);
        assert_eq!(count(&site).await, before + 1, "{page}");
    }
    let typed: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM audit_events a WHERE action = 'directory.printed' AND row_to_json(a)::text LIKE '%zzqx%'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(typed, 0);
}

async fn count(site: &AttendanceSite) -> i64 {
    site.db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE school_id = $1 AND action = 'directory.printed'", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn old_addresses_open_the_same_view_and_search_and_order_apply() {
    let Some(site) = AttendanceSite::start().await else { return };
    let ids_at = async |path: String| {
        let page = site.web(Who::Director, Method::GET, &path, None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}: {}", page.body);
        selectable(&page.body).into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    let at = |page: &str, query: &str| format!("/s/sidr/director/{page}?{query}");
    for (page, old, new) in [
        ("office/staff", "contractsEnding=1", "view=ending"),
        ("office/groups", "archived=1", "view=archived"),
        ("office/inventory", "state=repair", "view=repair"),
        ("office/inventory", "state=retired", "view=retired"),
    ] {
        assert_eq!(ids_at(at(page, old)).await, ids_at(at(page, new)).await, "{page}?{old}");
    }
    for (page, _, _) in LISTS {
        assert!(ids_at(at(page, "q=zzqx")).await.is_empty(), "{page}");
    }
    for page in ["guardians", "office/groups"] {
        let mut down = ids_at(at(page, "sort=-name")).await;
        let up = ids_at(at(page, "sort=name")).await;
        down.reverse();
        assert_eq!(up, down, "{page}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_roster_counts_prints_and_stays_in_its_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    let group = seed::scheduling::groups::ids::SIDR_FIRST_A;
    let path = format!("/s/sidr/director/office/groups/{group}");
    let shown = site.web(Who::Director, Method::GET, &path, None).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
    let first = selectable(&shown.body)[0].to_string();
    let listed = site.api(Who::Director, Method::GET, &format!("/groups/{group}/roster?view=current"), None).await;
    let total = listed.json()["total"].as_i64().unwrap();
    assert!(total > 0, "{}", listed.body);
    let all = print(&site, Who::Director, &path, "view=current&all=1").await;
    assert_eq!(rows(&all.body) as i64, total, "{}", all.body);
    assert_eq!(rows(&print(&site, Who::Director, &path, &format!("id={first}")).await.body), 1);
    assert_eq!(rows(&print(&site, Who::Director, &path, &format!("id={}", new_id())).await.body), 0);

    // Another school's director finds no such group, on the page, the print or the API.
    let theirs = format!("/s/nour/director/office/groups/{group}");
    assert_eq!(site.web(Who::NourDirector, Method::GET, &theirs, None).await.status, StatusCode::NOT_FOUND);
    assert!(!print(&site, Who::NourDirector, &theirs, "all=1").await.body.starts_with("%PDF"));
    assert_ne!(site.api(Who::NourDirector, Method::GET, &format!("/groups/{group}/roster"), None).await.status, StatusCode::OK);
    // A guardian reads nothing of it.
    assert_ne!(site.api(Who::Fatima, Method::GET, &format!("/groups/{group}/roster"), None).await.status, StatusCode::OK);
    assert!(!print(&site, Who::Fatima, &format!("/s/sidr/guardian/office/groups/{group}"), "all=1").await.body.starts_with("%PDF"));

    let entry: String = site
        .db
        .owner
        .query_one("SELECT row_to_json(a)::text FROM audit_events a WHERE school_id = $1 AND action = 'directory.printed' LIMIT 1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert!(entry.contains("roster"), "{entry}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_register_view_counts_prints_and_stays_in_its_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: chrono::NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let api = format!("/sessions/{session}/register");
    let listed = site.api(Who::Director, Method::GET, &format!("{api}?view=all"), None).await;
    let total = listed.json()["total"].as_i64().unwrap();
    assert!(total > 0, "{}", listed.body);
    assert_eq!(listed.json()["views"][1]["count"], 0, "{}", listed.body);
    assert!(site.api(Who::Director, Method::GET, &api, None).await.json()["views"].is_null());
    let first = listed.json()["roster"][0]["student_id"].as_str().unwrap().to_string();

    let path = format!("/s/sidr/director/sessions/{session}/register");
    assert_eq!(rows(&print(&site, Who::Director, &path, "view=all&all=1").await.body) as i64, total);
    assert_eq!(rows(&print(&site, Who::Director, &path, &format!("id={first}")).await.body), 1);
    assert_eq!(rows(&print(&site, Who::Director, &path, &format!("id={}", new_id())).await.body), 0);
    assert_eq!(rows(&print(&site, Who::Director, &path, "view=late&all=1").await.body), 0);

    // Another school's director finds no such session; a guardian and a teacher print nothing here.
    let theirs = format!("/s/nour/director/sessions/{session}/register");
    assert!(!print(&site, Who::NourDirector, &theirs, "all=1").await.body.starts_with("%PDF"));
    assert_ne!(site.api(Who::NourDirector, Method::GET, &format!("{api}?view=all"), None).await.status, StatusCode::OK);
    for (who, seg) in [(Who::Fatima, "guardian"), (Who::Amina, "teacher")] {
        let path = format!("/s/sidr/{seg}/sessions/{session}/register");
        assert!(!print(&site, who, &path, "all=1").await.body.starts_with("%PDF"), "{seg}");
    }

    let entry: String = site
        .db
        .owner
        .query_one("SELECT row_to_json(a)::text FROM audit_events a WHERE school_id = $1 AND action = 'directory.printed' LIMIT 1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert!(entry.contains("register"), "{entry}");
}
