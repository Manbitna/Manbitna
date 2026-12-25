//! The data view's lists of 046 `directories-rest` (FR-026): counts, rows, selected ids and prints
//! never reach past the school or the role's reach, and a print's audit entry holds names only.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use common::AttendanceSite;
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

/// The rows of a list page or of the fake PDF (the document's HTML).
fn table(body: &str) -> String {
    body.split("<tbody").skip(1).map(|t| t.split("</tbody>").next().unwrap_or("")).collect()
}

fn printed(body: &str) -> String {
    assert!(body.starts_with("%PDF-fake"), "{body}");
    table(body)
}

async fn post(site: &AttendanceSite, who: Who, path: &str, form: &str) -> common::HttpReply {
    site.web_with(who, Method::POST, path, &[("sec-fetch-site", "same-origin")], Some(form)).await
}

async fn audit_of(site: &AttendanceSite, list: &str) -> String {
    site.db
        .owner
        .query_one("SELECT row_to_json(a)::text FROM audit_events a WHERE school_id = $1 AND action = 'directory.printed' AND row_to_json(a)::text LIKE $2 ORDER BY a.id DESC LIMIT 1", &[&ids::SIDR, &format!("%\"{list}\"%")])
        .await
        .unwrap()
        .get(0)
}

/// The fixtures hold no finance officer: the second teacher takes the role and the `tuition` grant.
async fn finance(site: &AttendanceSite) -> Who {
    let membership = Who::Busy.membership();
    let o = &site.db.owner;
    o.execute("UPDATE memberships SET role = 'finance_officer' WHERE id = $1", &[&membership]).await.unwrap();
    o.execute(
        "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) VALUES (app.uuid_v7(), $1, $2, 'tuition', $3, 'test')",
        &[&ids::SIDR, &membership, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    Who::Busy
}

const FIN: &str = "/s/sidr/finance_officer/finance/tuition";

/// A charge made at the desk; returns its id.
async fn charge(site: &AttendanceSite, who: Who, description: &str) -> Uuid {
    let form = format!(
        "student={}&payer={}&kind=tuition&description={}&month=2026-10&amount=10000&due_on=2026-10-05",
        sids::STUDENT_AMINE,
        sids::GUARDIAN_KARIM,
        app::forms::url_encode(description)
    );
    let reply = post(site, who, &format!("{FIN}/charges/new"), &form).await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
    site.db.owner.query_one("SELECT id FROM charges WHERE description = $1", &[&description]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_payer_lists_stay_in_the_school_and_with_finance() {
    let Some(site) = AttendanceSite::start().await else { return };
    let finance = finance(&site).await;
    let first = charge(&site, finance, "رسوم أولى").await;
    let karim: String = site
        .db
        .owner
        .query_one("SELECT p.name_ar FROM guardians g JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id WHERE g.id = $1", &[&sids::GUARDIAN_KARIM])
        .await
        .unwrap()
        .get(0);

    // Views and rows.
    let page = site.web(finance, Method::GET, &format!("{FIN}/payers"), None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(table(&page.body).contains(&karim));
    // The selection, a forged id and the other school.
    let print = format!("{FIN}/payers/print");
    let one = post(&site, finance, &print, &format!("id={}", sids::GUARDIAN_KARIM)).await;
    assert!(printed(&one.body).contains(&karim), "{}", one.body);
    for id in [new_id().to_string(), "x".to_string()] {
        let forged = post(&site, finance, &print, &format!("id={id}&q={}", app::forms::url_encode(&karim))).await;
        assert!(!printed(&forged.body).contains(&karim), "{id}");
    }
    let entry = audit_of(&site, "payers").await;
    assert!(!entry.contains(karim.split_whitespace().next().unwrap()) && !entry.contains(&sids::GUARDIAN_KARIM.to_string()), "{entry}");

    let account = format!("{FIN}/payers/{}/print", sids::GUARDIAN_KARIM);
    let own = post(&site, finance, &account, "month=2026-10").await;
    assert!(printed(&own.body).contains("رسوم أولى"), "{}", own.body);
    let entry = audit_of(&site, "payer_account").await;
    assert!(entry.contains("month") && !entry.contains("2026-10\""), "{entry}");
    let none = post(&site, finance, &account, &format!("id={}", new_id())).await;
    assert!(!printed(&none.body).contains("رسوم أولى"));

    let detail = post(&site, finance, &format!("{FIN}/charges/{first}/print"), "").await;
    assert_eq!(detail.status, StatusCode::OK, "{}", detail.body);
    audit_of(&site, "charge").await;

    // A teacher, and another school's director, get none of it.
    for who in [Who::Morning, Who::Karim, Who::NourDirector] {
        for path in [print.clone(), account.clone(), format!("{FIN}/charges/{first}/print")] {
            let refused = post(&site, who, &path, "").await;
            assert!(!refused.body.contains("رسوم أولى") && !refused.body.contains(&karim), "{path} {}", refused.status);
        }
    }
    let nour = post(&site, Who::NourDirector, "/s/nour/director/finance/tuition/payers/print", &format!("id={}", sids::GUARDIAN_KARIM)).await;
    assert!(!nour.body.contains(&karim), "{}", nour.body);
    let across = site.web(Who::NourDirector, Method::GET, &format!("/s/nour/director/finance/tuition/charges/{first}"), None).await;
    assert!(!across.body.contains("رسوم أولى"), "{}", across.status);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_statement_lists_and_prints_only_what_they_pay() {
    let Some(site) = AttendanceSite::start().await else { return };
    let finance = finance(&site).await;
    let mine = charge(&site, finance, "رسوم أولى").await;
    let other = format!(
        "student={}&payer={}&kind=tuition&description={}&month=2026-10&amount=8000&due_on=2026-10-05",
        sids::STUDENT_LEILA,
        sids::GUARDIAN_FATIMA,
        app::forms::url_encode("رسوم ليلى")
    );
    assert_eq!(post(&site, finance, &format!("{FIN}/charges/new"), &other).await.status, StatusCode::SEE_OTHER);
    let other: Uuid = site.db.owner.query_one("SELECT id FROM charges WHERE description = 'رسوم ليلى'", &[]).await.unwrap().get(0);

    let page = site.web(Who::Karim, Method::GET, "/s/sidr/guardian/statement", None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(table(&page.body).contains("رسوم أولى") && !page.body.contains("رسوم ليلى"), "{}", page.body);

    let print = "/s/sidr/guardian/statement/print";
    let own = post(&site, Who::Karim, print, &format!("id={mine}")).await;
    assert!(printed(&own.body).contains("رسوم أولى"), "{}", own.body);
    let entry = audit_of(&site, "statement").await;
    assert!(!entry.contains(&mine.to_string()), "{entry}");
    for form in [format!("id={other}"), format!("id={}", new_id()), format!("child={}&view=all", sids::STUDENT_LEILA)] {
        let forged = post(&site, Who::Karim, print, &form).await;
        assert!(!forged.body.contains("رسوم ليلى") && !printed(&forged.body).contains("رسوم أولى"), "{form} {}", forged.body);
    }
    for who in [finance, Who::Morning, Who::NourDirector] {
        let refused = post(&site, who, print, "").await;
        assert!(!refused.body.contains("رسوم أولى"), "{}", refused.status);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn drafts_stay_with_their_author_and_recipients_with_the_sender() {
    use access_tests::inbox as fixtures;
    use domain::inbox::{Flags, Selection};

    let Some(site) = AttendanceSite::start().await else { return };
    fixtures::verify_sidr_guardians(&site.db).await;
    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    let content = domain::inbox::Content { title: None, body: "مسودة المدير".into(), flags: Flags::default(), selection: Selection::AllStaff };
    let draft = db::inbox::create_draft(&req, new_id(), &content).await.unwrap().id;
    req.commit().await.unwrap();

    let drafts = "/s/sidr/director/inbox/drafts";
    let page = site.web(Who::Director, Method::GET, drafts, None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(table(&page.body).contains("مسودة المدير"));
    let print = format!("{drafts}/print");
    let own = post(&site, Who::Director, &print, &format!("id={draft}")).await;
    assert!(printed(&own.body).contains("مسودة المدير"), "{}", own.body);
    audit_of(&site, "drafts").await;
    let forged = post(&site, Who::Director, &print, &format!("id={}", new_id())).await;
    assert!(!printed(&forged.body).contains("مسودة المدير"));
    // Another author, a guardian and another school read none of it.
    for (who, path) in [(Who::DeskAdmin, print.clone()), (Who::Karim, "/s/sidr/guardian/inbox/drafts/print".into()), (Who::NourDirector, print.clone())] {
        let reply = post(&site, who, &path, &format!("id={draft}")).await;
        assert!(!reply.body.contains("مسودة المدير"), "{who:?} {}", reply.status);
    }

    let at = format!("/s/sidr/director/inbox/notices/{}/recipients", notice.id);
    let karim = fixtures::notice_recipient(&site.db, notice.id, Who::Karim.membership()).await;
    let name: String = site.db.owner.query_one("SELECT coalesce(p.name_ar, p.name_latin) FROM inbox_recipients r JOIN persons p ON p.school_id = r.school_id AND p.id = r.person_id WHERE r.id = $1", &[&karim]).await.unwrap().get(0);
    let page = site.web(Who::Director, Method::GET, &at, None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(table(&page.body).contains(&name));
    let empty = site.web(Who::Director, Method::GET, &format!("{at}?view=opened"), None).await;
    assert!(!table(&empty.body).contains(&name), "nobody has opened it");
    let print = format!("{at}/print");
    let one = post(&site, Who::Director, &print, &format!("id={karim}")).await;
    assert!(printed(&one.body).contains(&name), "{}", one.body);
    let entry = audit_of(&site, "notice_recipients").await;
    assert!(!entry.contains(&karim.to_string()) && !entry.contains(&notice.id.to_string()), "{entry}");
    let forged = post(&site, Who::Director, &print, &format!("id={}", new_id())).await;
    assert!(!printed(&forged.body).contains(&name));
    for who in [Who::Karim, Who::Morning, Who::NourDirector] {
        let refused = post(&site, who, &print, "view=all").await;
        assert!(!refused.body.contains(&name), "{who:?} {}", refused.status);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_lists_prints_and_writes_about_their_own_classes_only() {
    let Some(site) = AttendanceSite::start().await else { return };
    let taught: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT a.group_id FROM teaching_assignments a JOIN staff s ON s.school_id = a.school_id AND s.id = a.staff_id
               JOIN memberships m ON m.school_id = s.school_id AND m.person_id = s.person_id
              WHERE m.id = $1 AND a.starts_on <= (now() AT TIME ZONE 'Africa/Algiers')::date AND (a.ends_on IS NULL OR a.ends_on >= current_date) ORDER BY a.group_id LIMIT 1",
            &[&Who::Amina.membership()],
        )
        .await
        .expect("a class Amina teaches")
        .get(0);
    let pupils = |sql: &'static str| {
        let site = &site;
        async move {
            let row = site
                .db
                .owner
                .query_one(sql, &[&ids::SIDR, &taught])
                .await
                .unwrap();
            (row.get::<_, Uuid>(0), row.get::<_, String>(1))
        }
    };
    let (own, own_name) = pupils("SELECT s.id, coalesce(p.name_ar, p.name_latin) FROM group_enrolments e JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE e.school_id = $1 AND e.group_id = $2 AND (e.ends_on IS NULL OR e.ends_on >= current_date) ORDER BY 2 LIMIT 1").await;
    let (other, other_name) = pupils("SELECT s.id, coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.school_id = $1 AND NOT EXISTS (SELECT 1 FROM group_enrolments e WHERE e.student_id = s.id AND e.group_id = $2) ORDER BY 2 LIMIT 1").await;

    let groups = "/s/sidr/teacher/groups";
    let roster = format!("{groups}/{taught}");
    let list = site.web(Who::Amina, Method::GET, groups, None).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert!(table(&list.body).contains(&taught.to_string()));
    let paper = post(&site, Who::Amina, &format!("{groups}/print"), &format!("id={taught}&id={}", new_id())).await;
    assert!(paper.body.starts_with("%PDF-fake"), "{}", paper.body);
    audit_of(&site, "my_groups").await;

    let page = site.web(Who::Amina, Method::GET, &roster, None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(table(&page.body).contains(&own_name) && !table(&page.body).contains(&other_name));
    let print = format!("{roster}/print");
    let paper = post(&site, Who::Amina, &print, &format!("id={own}&id={other}")).await;
    let rows = printed(&paper.body);
    assert!(rows.contains(&own_name) && !rows.contains(&other_name), "{rows}");
    let entry = audit_of(&site, "class_roster").await;
    assert!(!entry.contains(&own.to_string()) && !entry.contains(&taught.to_string()), "{entry}");

    // The behaviour note opens the compose page with the pupils of this class only.
    let note = format!("{roster}/behaviour-note");
    let compose = post(&site, Who::Amina, &note, &format!("id={own}&id={other}")).await;
    assert_eq!(compose.status, StatusCode::SEE_OTHER, "{}", compose.body);
    let location = compose.headers.get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    assert!(location.contains(&own.to_string()) && !location.contains(&other.to_string()), "{location}");

    let progress = format!("{roster}/progress");
    let paper = post(&site, Who::Director, &format!("/s/sidr/director/groups/{taught}/progress/print"), &format!("id={own}&id={other}")).await;
    let rows = printed(&paper.body);
    assert!(rows.contains(&own_name) && !rows.contains(&other_name), "{rows}");
    audit_of(&site, "class_progress").await;

    // Another teacher, a guardian, the office on the teacher's route and another school read none of it.
    for who in [Who::Busy, Who::Karim, Who::Director, Who::NourDirector] {
        for path in [&print, &note] {
            let reply = post(&site, who, path, &format!("id={own}")).await;
            assert!(!reply.body.contains(&own_name) && reply.status != StatusCode::SEE_OTHER, "{who:?} {path} {}", reply.status);
        }
        let reply = site.web(who, Method::GET, &roster, None).await;
        assert!(!reply.body.contains(&own_name), "{who:?} {}", reply.status);
    }
    for who in [Who::Karim, Who::NourDirector] {
        let reply = site.web(who, Method::GET, &progress.replace("/teacher/", "/director/"), None).await;
        assert!(!reply.body.contains(&own_name), "{who:?} {}", reply.status);
    }
}

/// One request of the platform operator, who is nobody's member.
async fn operator(site: &AttendanceSite, method: Method, path: &str, form: &str) -> common::HttpReply {
    let token = app::auth::Token::generate();
    site.db
        .owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
            &[&ids::ACCOUNT_OPERATOR, &token.hash().to_vec()],
        )
        .await
        .unwrap();
    let request = axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header("cookie", format!("__Host-mb_session={}", token.encode()))
        .header("sec-fetch-site", "same-origin")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(axum::body::Body::from(form.to_string()))
        .unwrap();
    let response = tower::ServiceExt::oneshot(site.app.clone(), request).await.unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let bytes = http_body_util::BodyExt::collect(response.into_body()).await.unwrap().to_bytes();
    common::HttpReply { status, body: String::from_utf8_lossy(&bytes).into_owned(), headers }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_operator_lists_hold_metadata_and_one_granted_school_only() {
    use db::support::{NewSupportGrant, create};

    let Some(site) = AttendanceSite::start().await else { return };
    let person = |school: Uuid| {
        let site = &site;
        async move {
            let row = site
                .db
                .owner
                .query_one("SELECT s.person_id, coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.school_id = $1 ORDER BY 2 LIMIT 1", &[&school])
                .await
                .unwrap();
            (row.get::<_, Uuid>(0), row.get::<_, String>(1))
        }
    };
    let (own, own_name) = person(ids::SIDR).await;
    let (other, _) = person(ids::NOUR).await;

    // Schools and usage: metadata of the platform, no record; a school's member reads neither.
    let page = operator(&site, Method::GET, "/ops/", "").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(table(&page.body).contains(&ids::NOUR.to_string()) && !page.body.contains(&own_name));
    let one = operator(&site, Method::POST, "/ops/print", &format!("id={}", ids::SIDR)).await;
    let rows = printed(&one.body);
    assert!(rows.contains("sidr") && !rows.contains("nour"), "{rows}");
    assert!(one.body.contains("Manbitna"));
    let forged = operator(&site, Method::POST, "/ops/print", &format!("id={}", new_id())).await;
    assert!(!printed(&forged.body).contains("sidr"));
    let usage = operator(&site, Method::POST, "/ops/usage/print", "all=1").await;
    assert!(usage.body.starts_with("%PDF-fake"), "{}", usage.body);
    for path in ["/ops/print", "/ops/usage/print"] {
        assert_eq!(post(&site, Who::Director, path, "all=1").await.status, StatusCode::FORBIDDEN);
    }

    // People: refused without a grant, and nothing printed.
    let people = format!("/ops/schools/{}/people", ids::SIDR);
    let print = format!("{people}/print");
    assert_eq!(operator(&site, Method::GET, &people, "").await.status, StatusCode::FORBIDDEN);
    assert_eq!(operator(&site, Method::POST, &print, "all=1").await.status, StatusCode::FORBIDDEN);

    let mut conn = site.db.app().await;
    let director = site.db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let now = chrono::Utc::now();
    let grant = NewSupportGrant {
        id: new_id(),
        operator_account_id: ids::ACCOUNT_OPERATOR,
        purpose: "مساعدة",
        starts_at: now - chrono::Duration::minutes(1),
        ends_at: now + chrono::Duration::minutes(60),
    };
    create(&director, &grant).await.unwrap();
    director.commit().await.unwrap();

    let search = operator(&site, Method::GET, &format!("{people}?q={}", urlencode(&own_name)), "").await;
    assert!(table(&search.body).contains(&own_name), "{}", search.body);
    let accesses = "SELECT count(*) FROM audit_events WHERE action = 'support.access' AND school_id = $1 AND actor_kind = 'operator'";
    let before: i64 = site.db.owner.query_one(accesses, &[&ids::SIDR]).await.unwrap().get(0);
    let paper = operator(&site, Method::POST, &print, &format!("id={own}&id={other}")).await;
    let rows = printed(&paper.body);
    assert!(rows.contains(&own_name) && !rows.contains(&other.to_string()), "{rows}");
    // The print is one more support access in the school's trail.
    let after: i64 = site.db.owner.query_one(accesses, &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(after, before + 1);
    assert_eq!(operator(&site, Method::GET, &format!("/ops/schools/{}/people", ids::NOUR), "").await.status, StatusCode::FORBIDDEN);
    let elsewhere = operator(&site, Method::GET, &format!("{people}?school={}", ids::NOUR), "").await;
    assert_eq!(elsewhere.status, StatusCode::SEE_OTHER, "the filter opens that school's own page");
}

fn urlencode(text: &str) -> String {
    text.bytes().map(|b| format!("%{b:02X}")).collect()
}
