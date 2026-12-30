//! The data view's lists answer through their own query (046 FR-010, FR-011, FR-029): counts, rows,
//! selected ids and prints never reach past the school or a teacher's reach, and the audit entry of a
//! print holds filter names only. Students is the reference list; each converted list adds its case.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use access_tests::reach::{clear_fixture_reach, give_reach};
use app::forms::url_encode;
use axum::http::{Method, StatusCode};
use common::AttendanceSite;
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const SIDR: &str = "/s/sidr/director/students";
const NOUR: &str = "/s/nour/director/students";

async fn name_of(site: &AttendanceSite, student: Uuid) -> String {
    site.db
        .owner
        .query_one("SELECT p.name_ar FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.id = $1", &[&student])
        .await
        .unwrap()
        .get(0)
}

/// A day as Sidr writes it.
fn written(day: chrono::NaiveDate) -> String {
    let tr = i18n::Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
    app::render::SchoolFormat::of(tr, "maghreb", "gregorian", "Africa/Algiers").date(day)
}

/// The rows of a list page.
fn table(body: &str) -> &str {
    body.split("<tbody").nth(1).and_then(|t| t.split("</tbody>").next()).unwrap_or("")
}

async fn post(site: &AttendanceSite, who: Who, path: &str, form: &str) -> common::HttpReply {
    site.web_with(who, Method::POST, path, &[("sec-fetch-site", "same-origin")], Some(form)).await
}

/// The names printed, from the fake PDF (the document's HTML).
fn printed(body: &str) -> &str {
    assert!(body.starts_with("%PDF-fake"), "{body}");
    table(body)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn view_counts_and_rows_are_the_callers_own_school() {
    let Some(site) = AttendanceSite::start().await else { return };
    let amine = name_of(&site, sids::STUDENT_AMINE).await;
    let nour_first = name_of(&site, sids::STUDENT_NOUR_FIRST).await;

    let reply = site.api(Who::Director, Method::GET, "/students?view=enrolled&limit=100", None).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let json = reply.json();
    let enrolled: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM students WHERE school_id = $1 AND status = 'enrolled'", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    let view = json["views"].as_array().unwrap().iter().find(|v| v["key"] == "enrolled").unwrap();
    assert_eq!(view["count"].as_i64(), Some(enrolled), "{json}");
    assert_eq!(json["total"].as_i64(), Some(enrolled));
    assert!(!reply.body.contains(&nour_first));

    let nour = site.web(Who::NourDirector, Method::GET, NOUR, None).await;
    assert_eq!(nour.status, StatusCode::OK);
    assert!(table(&nour.body).contains(&nour_first) && !table(&nour.body).contains(&amine));
    // Another school's pages are not there for this membership.
    let across = site.web(Who::NourDirector, Method::GET, SIDR, None).await;
    assert!(!across.body.contains(&amine), "{}", across.status);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_printed_selection_holds_the_selected_rows_and_no_forged_or_unreachable_id() {
    let Some(site) = AttendanceSite::start().await else { return };
    let amine = name_of(&site, sids::STUDENT_AMINE).await;
    let leila = name_of(&site, sids::STUDENT_LEILA).await;
    let nour_first = name_of(&site, sids::STUDENT_NOUR_FIRST).await;
    let print = format!("{SIDR}/print");

    let one = post(&site, Who::Director, &print, &format!("view=enrolled&id={}", sids::STUDENT_AMINE)).await;
    assert_eq!(one.status, StatusCode::OK, "{}", one.body);
    assert!(printed(&one.body).contains(&amine) && !printed(&one.body).contains(&leila));

    // Another school's id, an id that does not exist and text that is no id: a selection of nothing.
    for id in [sids::STUDENT_NOUR_FIRST.to_string(), new_id().to_string(), "x".to_string()] {
        let forged = post(&site, Who::Director, &print, &format!("view=enrolled&id={id}")).await;
        assert_eq!(forged.status, StatusCode::OK, "{}", forged.body);
        let rows = printed(&forged.body);
        assert!(!rows.contains(&nour_first) && !rows.contains(&amine) && !rows.contains(&leila), "{id}: {rows}");
    }
    let nour = post(&site, Who::NourDirector, &format!("{NOUR}/print"), &format!("id={}", sids::STUDENT_AMINE)).await;
    assert_eq!(nour.status, StatusCode::OK, "{}", nour.body);
    assert!(!printed(&nour.body).contains(&amine));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_lists_counts_and_prints_only_their_reach() {
    let Some(site) = AttendanceSite::start().await else { return };
    clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    give_reach(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, Who::Busy.membership(), &[sids::STUDENT_AMINE]).await;
    let amine = name_of(&site, sids::STUDENT_AMINE).await;
    let leila = name_of(&site, sids::STUDENT_LEILA).await;

    let page = site.web(Who::Busy, Method::GET, "/s/sidr/teacher/students", None).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(table(&page.body).contains(&amine) && !table(&page.body).contains(&leila));
    let json = site.api(Who::Busy, Method::GET, "/students?view=enrolled", None).await.json();
    assert_eq!(json["total"].as_i64(), Some(1), "{json}");
    assert!(json["views"].as_array().unwrap().iter().all(|v| v["key"] != "attention"), "{json}");
    // Office narrowing in the address changes nothing for a teacher.
    let narrowed = site.api(Who::Busy, Method::GET, "/students?view=enrolled&guardian=none", None).await.json();
    assert_eq!(narrowed["total"].as_i64(), Some(1), "{narrowed}");

    let print = "/s/sidr/teacher/students/print";
    let born: chrono::NaiveDate = site.db.owner.query_one("SELECT date_of_birth FROM students WHERE id = $1", &[&sids::STUDENT_AMINE]).await.unwrap().get(0);
    // As the school writes it (009 FR-036).
    let written = written(born);
    for form in ["", "all=1", &format!("id={}", sids::STUDENT_AMINE)] {
        let own = post(&site, Who::Busy, print, form).await;
        assert_eq!(own.status, StatusCode::OK, "{}", own.body);
        assert!(printed(&own.body).contains(&amine) && !printed(&own.body).contains(&leila), "{form}");
        // The screen has no birth date, so neither has the paper.
        assert!(!own.body.contains(&born.to_string()) && !own.body.contains(&written), "{form}");
    }
    for id in [sids::STUDENT_LEILA.to_string(), sids::STUDENT_NOUR_FIRST.to_string(), new_id().to_string(), "x".to_string()] {
        let forged = post(&site, Who::Busy, print, &format!("id={id}")).await;
        assert_eq!(forged.status, StatusCode::OK, "{}", forged.body);
        assert!(!printed(&forged.body).contains(&amine) && !printed(&forged.body).contains(&leila), "{id}");
    }
    let office = post(&site, Who::Director, &format!("{SIDR}/print"), &format!("id={}", sids::STUDENT_AMINE)).await;
    assert!(printed(&office.body).contains(&written), "the office keeps the 045 columns");
    // Cards, and the print address of 018, stay the office's.
    let cards = post(&site, Who::Busy, "/s/sidr/teacher/students/print-cards", "all=1").await;
    assert_eq!(cards.status, StatusCode::FORBIDDEN, "{}", cards.body);
    let old = site.api(Who::Busy, Method::GET, "/students/print", None).await;
    assert_eq!(old.status, StatusCode::FORBIDDEN, "{}", old.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_audit_entry_of_a_print_names_the_filters_and_nothing_typed() {
    let Some(site) = AttendanceSite::start().await else { return };
    let amine = name_of(&site, sids::STUDENT_AMINE).await;
    let form = format!("view=enrolled&q={}&guardian=unverified&id={}", url_encode(&amine), sids::STUDENT_AMINE);
    let reply = post(&site, Who::Director, &format!("{SIDR}/print"), &form).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let entry: String = site
        .db
        .owner
        .query_one("SELECT row_to_json(a)::text FROM audit_events a WHERE school_id = $1 AND action = 'directory.printed'", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert!(entry.contains("guardian") && entry.contains("students"), "{entry}");
    let first_name = amine.split_whitespace().next().unwrap();
    assert!(!entry.contains(first_name) && !entry.contains("unverified") && !entry.contains(&sids::STUDENT_AMINE.to_string()), "{entry}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_finance_officer_prints_what_their_screen_shows_without_birth_date_or_guardian() {
    let Some(site) = AttendanceSite::start().await else { return };
    // The fixtures hold no finance officer: the second teacher takes the role and the `tuition` grant.
    let finance = Who::Busy.membership();
    let o = &site.db.owner;
    o.execute("UPDATE memberships SET role = 'finance_officer' WHERE id = $1", &[&finance]).await.unwrap();
    o.execute(
        "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) VALUES (app.uuid_v7(), $1, $2, 'tuition', $3, 'test')",
        &[&ids::SIDR, &finance, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    let amine = name_of(&site, sids::STUDENT_AMINE).await;
    let born: chrono::NaiveDate = o.query_one("SELECT date_of_birth FROM students WHERE id = $1", &[&sids::STUDENT_AMINE]).await.unwrap().get(0);
    let guardians: Vec<String> = o
        .query(
            "SELECT p.name_ar FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
             JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id WHERE l.student_id = $1",
            &[&sids::STUDENT_AMINE],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(!guardians.is_empty());

    let own = post(&site, Who::Busy, "/s/sidr/finance_officer/students/print", &format!("id={}", sids::STUDENT_AMINE)).await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    let rows = printed(&own.body);
    assert!(rows.contains(&amine), "{rows}");
    assert!(!own.body.contains(&born.to_string()) && !own.body.contains(&written(born)), "no birth date");
    assert!(guardians.iter().all(|g| !own.body.contains(g.as_str())), "no guardian");
    let forged = post(&site, Who::Busy, "/s/sidr/finance_officer/students/print", &format!("id={}", sids::STUDENT_NOUR_FIRST)).await;
    assert!(!printed(&forged.body).contains(&name_of(&site, sids::STUDENT_NOUR_FIRST).await));
    let cards = post(&site, Who::Busy, "/s/sidr/finance_officer/students/print-cards", "all=1").await;
    assert_eq!(cards.status, StatusCode::FORBIDDEN, "{}", cards.body);
}
