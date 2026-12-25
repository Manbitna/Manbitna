//! The day, record and settings lists of 046 (FR-013, FR-026): every page draws the one data view,
//! its print answers the same reader, and neither reaches another school or another person's records.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use common::AttendanceSite;
use seed::students::ids as sids;

async fn post(site: &AttendanceSite, who: Who, path: &str, form: &str) -> common::HttpReply {
    site.web_with(who, Method::POST, path, &[("sec-fetch-site", "same-origin")], Some(form)).await
}

/// The rows of the fake PDF (the document's HTML).
fn printed(reply: &common::HttpReply) -> String {
    assert!(reply.body.starts_with("%PDF-fake"), "{} {}", reply.status, reply.body);
    reply.body.split("<tbody").skip(1).map(|t| t.split("</tbody>").next().unwrap_or("")).collect()
}

/// The addresses of the print forms on a page.
fn prints(body: &str) -> Vec<String> {
    body.split("<form class=\"dv-bulk\"")
        .skip(1)
        .filter_map(|f| f.split("action=\"").nth(1)?.split('"').next().map(str::to_string))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_list_page_is_a_data_view_that_prints_for_its_reader_only() {
    let Some(site) = AttendanceSite::start().await else { return };
    let child = sids::STUDENT_AMINE;
    let own_child = sids::STUDENT_SALMA;
    let d = |path: &str| (Who::Director, format!("/s/sidr/director/{path}"));
    let pages = vec![
        d("admin/audit"),
        d("admin/campuses"),
        d("admin/grants"),
        d("admin/support"),
        d("students/import"),
        d("behaviour-notes"),
        d("inbox"),
        d("inbox?view=archived"),
        d("inbox/threads"),
        d("notifications"),
        d("office/publications"),
        d("office/timetables/versions"),
        d("office/calendar"),
        d("office/calendar?tab=exceptions"),
        d("office/calendar?tab=programmes"),
        d("office/calendar?tab=rooms"),
        (Who::Amina, "/s/sidr/teacher/registers".into()),
        (Who::Amina, "/s/sidr/teacher/absences".into()),
        (Who::Amina, "/s/sidr/teacher/inbox".into()),
        (Who::Fatima, format!("/s/sidr/guardian/child/{child}/attendance")),
        (Who::AminaGuardian, format!("/s/sidr/guardian/child/{own_child}/attendance")),
        (Who::Fatima, format!("/s/sidr/guardian/family/progress/{child}")),
        (Who::Fatima, format!("/s/sidr/guardian/family/progress/{child}/absences")),
        (Who::Omar, "/s/sidr/student/attendance".into()),
    ];
    for (who, path) in pages {
        let page = site.web(who, Method::GET, &path, None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert!(page.body.contains("data-testid=\"data-view\""), "{path} has no data view");
        let forms = prints(&page.body);
        assert!(!forms.is_empty(), "{path} cannot be printed");
        for form in forms {
            let reply = post(&site, who, &form, "").await;
            assert_eq!(reply.status, StatusCode::OK, "{form}");
            printed(&reply);
            // A selection that is not in the list prints no row.
            let forged = post(&site, who, &form, &format!("id={}", new_id())).await;
            assert!(!printed(&forged).contains("<tr"), "{form} printed a forged id");
            // Another school's member is refused, whatever their role there.
            for other in [Who::NourDirector, Who::NourYusuf] {
                let refused = post(&site, other, &form, "").await;
                assert!(refused.status.is_client_error() || refused.status.is_redirection(), "{form} {}", refused.status);
                assert!(!refused.body.starts_with("%PDF"), "{form}");
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn personal_lists_and_a_childs_records_stay_with_their_reader() {
    let Some(site) = AttendanceSite::start().await else { return };
    let child = sids::STUDENT_AMINE;
    // Khadija's link to Amine ended; Amina's own child is another pupil; Omar is a pupil.
    for (who, role) in [(Who::Khadija, "guardian"), (Who::AminaGuardian, "guardian"), (Who::Omar, "student")] {
        for path in [
            format!("child/{child}/attendance/print"),
            format!("family/progress/{child}/lessons/print"),
            format!("family/progress/{child}/absences/print"),
        ] {
            let reply = post(&site, who, &format!("/s/sidr/{role}/{path}"), "").await;
            assert!(!reply.body.starts_with("%PDF"), "{role} {path} {}", reply.status);
        }
        let api = site.api(who, Method::POST, &format!("/children/{child}/attendance/print"), Some(serde_json::json!({}))).await;
        assert_eq!(api.status, StatusCode::FORBIDDEN);
        for path in ["registers/mine/print", "absences/mine/print"] {
            let api = site.api(who, Method::POST, &format!("/{path}"), Some(serde_json::json!({}))).await;
            assert!(api.status.is_client_error(), "{path} {}", api.status);
        }
    }
    // A sibling chosen in the filter opens the sibling's page, which checks the link itself.
    let to = site.web(Who::Fatima, Method::GET, &format!("/s/sidr/guardian/child/{child}/attendance?child={}", sids::STUDENT_SALMA), None).await;
    assert_eq!(to.status, StatusCode::SEE_OTHER);
    let refused = site.web(Who::Fatima, Method::GET, &format!("/s/sidr/guardian/child/{}/attendance", sids::STUDENT_SALMA), None).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    // The same prints for the readers who may.
    for (who, path) in [(Who::Amina, "/registers/mine/print".to_string()), (Who::Amina, "/absences/mine/print".into()), (Who::Fatima, format!("/children/{child}/attendance/print")), (Who::Omar, "/me/attendance/print".into())] {
        let reply = site.api(who, Method::POST, &path, Some(serde_json::json!({ "view": "all" }))).await;
        assert_eq!(reply.status, StatusCode::OK, "{path} {}", reply.body);
        printed(&reply);
    }
}

/// The apps read the same lists as rows, under the same rules (openapi `ListRows`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_apps_read_the_same_lists_as_rows() {
    let Some(site) = AttendanceSite::start().await else { return };
    let child = sids::STUDENT_AMINE;
    let lists = [
        (Who::Director, "audit".to_string()),
        (Who::Director, "imports".into()),
        (Who::Director, "notices".into()),
        (Who::Director, "threads".into()),
        (Who::Director, "notifications".into()),
        (Who::Director, "behaviour-notes".into()),
        (Who::Director, format!("students/{child}/lessons")),
        (Who::Director, format!("students/{child}/absences")),
        (Who::Amina, "my-absences".into()),
        (Who::Fatima, format!("children/{child}/attendance")),
        (Who::Fatima, format!("students/{child}/lessons")),
        (Who::Fatima, format!("students/{child}/absences")),
        (Who::Omar, "my-attendance".into()),
    ];
    for (who, list) in lists {
        let reply = site.api(who, Method::GET, &format!("/lists/{list}"), None).await;
        assert_eq!(reply.status, StatusCode::OK, "{list} {}", reply.body);
        let page: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
        let total = page["total"].as_i64().unwrap();
        assert!(page["items"].as_array().unwrap().len() as i64 <= total, "{list}");
        let views = page["views"].as_array().unwrap();
        assert!(views.is_empty() || views.iter().filter(|v| v["key"] == "").count() == 1, "{list}: only the default view has no key");
        assert!(page["filters"].as_array().unwrap().iter().all(|f| !f["label"].as_str().unwrap().is_empty()), "{list}");
    }
    let audit = site.api(Who::Director, Method::GET, "/lists/audit", None).await;
    let audit: serde_json::Value = serde_json::from_str(&audit.body).unwrap();
    assert!(!audit["items"][0]["title"].as_str().unwrap().is_empty());
    for (who, list) in [
        (Who::Amina, "audit".to_string()),
        (Who::Amina, "imports".into()),
        (Who::Amina, "notifications".into()),
        (Who::Omar, "my-absences".into()),
        (Who::Khadija, format!("children/{child}/attendance")),
        (Who::Khadija, format!("students/{child}/lessons")),
        (Who::AminaGuardian, format!("students/{child}/absences")),
        (Who::NourDirector, format!("students/{child}/lessons")),
        (Who::Fatima, format!("sessions/{}/cover", new_id())),
    ] {
        let reply = site.api(who, Method::GET, &format!("/lists/{list}"), None).await;
        assert!(reply.status.is_client_error(), "{list} {}", reply.status);
    }
}
