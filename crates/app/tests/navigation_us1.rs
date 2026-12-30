//! Each role sees its own navigation (feature 001, FR-012, bug fix after US1), over HTTP against the
//! real router, templates and migrations: the side navigation and the phone tab bar come from one list
//! (`app::nav`), every address in it answers 200 for that person, and no page of the product links to
//! an address that answers 403 for them.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::sync::Arc;

use access_tests::seed::{self, ids};
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Request, Response, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use seed::students::ids as sids;
use tower::ServiceExt;
use uuid::Uuid;

struct TestSource(Arc<TestDb>);
struct TestHolder(Client);

impl Holder for TestHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for TestSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestHolder(self.0.app().await))) })
    }
}

struct InlineQueue(DevMailer);

impl EmailQueue for InlineQueue {
    fn enqueue<'a>(&'a self, m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string())).map_err(|e| QueueError(e.to_string()))?;
            self.0.send(&email).await.map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    // Both schools opted in to chat, so the التواصل segment is one of the pages checked.
    let opted_in = db.owner
        .execute("INSERT INTO conversation_settings (school_id, group_chat_enabled, notice_discussions_enabled, updated_at) SELECT id, true, true, now() FROM schools", &[])
        .await
        .unwrap();
    assert_eq!(opted_in, 2);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    body: String,
    location: String,
}

impl Site {
    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        let req = Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap();
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        let location = parts.headers.get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        Reply { status: parts.status, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(), location }
    }

    async fn cookie_for(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' \
                   FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        format!("__Host-mb_session={}", token.encode())
    }

    /// A membership of `role` in Sidr for a new person with its own account.
    async fn member(&self, role: &str, email: &str, person: Option<Uuid>) -> Uuid {
        let (account, membership) = (new_id(), new_id());
        let o = &self.db.owner;
        o.execute("INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)", &[&account, &email]).await.unwrap();
        let person = match person {
            Some(p) => p,
            None => {
                let p = new_id();
                db::persons::insert_person(o, ids::SIDR, &db::persons::NewPerson { id: p, name_ar: Some("عضو"), name_latin: None, email: None }).await.unwrap();
                p
            }
        };
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, 'active', DATE '2025-09-01', $6)",
            &[&membership, &ids::SIDR, &person, &account, &role, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }

    async fn grant(&self, membership: Uuid, permission: &str) {
        self.db
            .owner
            .execute(
                "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) VALUES (app.uuid_v7(), $1, $2, $3::text::permission, $4, 'test')",
                &[&ids::SIDR, &membership, &permission, &ids::MEMBERSHIP_SIDR_DIRECTOR],
            )
            .await
            .unwrap();
    }
}

/// The text between `<nav class="{class}"` and its `</nav>` (empty when there is none).
fn nav_html<'a>(body: &'a str, class: &str) -> &'a str {
    let open = format!(r#"<nav class="{class}""#);
    let Some(start) = body.find(&open) else { return "" };
    let rest = &body[start..];
    &rest[..rest.find("</nav>").map_or(rest.len(), |e| e + 6)]
}

/// Every `href="…"` of a piece of HTML, entities undone, that goes to a page of a school.
fn school_hrefs(html: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = html;
    while let Some(at) = rest.find(" href=\"") {
        rest = &rest[at + 7..];
        let Some(end) = rest.find('"') else { break };
        let href = rest[..end].replace("&amp;", "&").replace("&#38;", "&");
        if href.starts_with("/s/") {
            out.insert(href);
        }
    }
    out
}

/// The addresses the side navigation lists, and the phone bar's.
fn nav_hrefs(body: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    (school_hrefs(nav_html(body, "side-nav")), school_hrefs(nav_html(body, "bottom-bar")))
}

struct Person {
    name: &'static str,
    cookie: String,
    home: &'static str,
}

/// One person per role of the fixtures, and the finance officers the fixtures lack.
async fn people(site: &Site) -> Vec<Person> {
    let o = |name, membership, home| (name, membership, home);
    let finance_t = site.member("finance_officer", "finance-tuition@example.test", None).await;
    site.grant(finance_t, "tuition").await;
    let finance_s = site.member("finance_officer", "finance-pay@example.test", None).await;
    site.grant(finance_s, "salary_visibility").await;
    let finance_none = site.member("finance_officer", "finance-none@example.test", None).await;
    let omar = site.member("student", "omar@example.test", Some(sids::PERSON_OMAR)).await;
    let rows = [
        o("director", ids::MEMBERSHIP_SIDR_DIRECTOR, "/s/sidr/director/"),
        o("administrator (desk)", sids::MEMBERSHIP_SIDR_DESK, "/s/sidr/administrator/"),
        o("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "/s/sidr/teacher/"),
        o("second teacher", sids::MEMBERSHIP_SIDR_TEACHER2, "/s/sidr/teacher/"),
        o("guardian with children", sids::MEMBERSHIP_SIDR_FATIMA, "/s/sidr/guardian/"),
        o("guardian", sids::MEMBERSHIP_SIDR_KARIM, "/s/sidr/guardian/"),
        o("student", omar, "/s/sidr/student/"),
        o("finance (tuition)", finance_t, "/s/sidr/finance_officer/"),
        o("finance (pay)", finance_s, "/s/sidr/finance_officer/"),
        o("finance (no grant)", finance_none, "/s/sidr/finance_officer/"),
    ];
    let mut out = Vec::new();
    for (name, membership, home) in rows {
        out.push(Person { name, cookie: site.cookie_for(membership).await, home });
    }
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_role_sees_a_navigation_whose_addresses_all_open_for_it() {
    // FR-012: a page is in the navigation only when it opens for this person.
    let Some(site) = site().await else { return };
    for p in people(&site).await {
        let home = site.get(p.home, &p.cookie).await;
        assert_eq!(home.status, StatusCode::OK, "{}: home", p.name);
        let (side, phone) = nav_hrefs(&home.body);
        assert!(home.body.contains("class=\"rail-person\"") && home.body.contains("class=\"switch-row\""), "{}", p.name);
        assert!(home.body.contains("href=\"/account/sign-out\""), "{}", p.name);
        assert!(home.body.contains(&format!("href=\"{}\"", p.home)), "{}", p.name);
        assert!(!home.body.contains("data-school-install"), "legacy main-site paths do not promote installation");
        // 051 FR-017, FR-018: on a phone every entry of the menu is in the bar, on «المدرسة», the home's bell
        // or, for the simple layout, a link on the home.
        let school = format!("{}school", p.home);
        let mut reach = phone.clone();
        if phone.contains(&school) {
            let page = site.get(&school, &p.cookie).await;
            assert_eq!(page.status, StatusCode::OK, "{}: the School page", p.name);
            let start = page.body.find(r#"class="school-hub""#).expect("the School page's list");
            let end = start + page.body[start..].find("</main>").unwrap_or(page.body.len() - start);
            for href in school_hrefs(&page.body[start..end]) {
                let status = site.get(&href, &p.cookie).await.status;
                assert_eq!(status, StatusCode::OK, "{}: the School page lists {href}", p.name);
                reach.insert(href);
            }
        } else {
            // 303 to the home for a teacher and a finance officer, 403 for everyone else.
            let answer = if p.home.contains("/teacher/") || p.home.contains("/finance_officer/") { StatusCode::SEE_OTHER } else { StatusCode::FORBIDDEN };
            assert_eq!(site.get(&school, &p.cookie).await.status, answer, "{}: no School page", p.name);
            reach.extend(school_hrefs(&home.body[home.body.find("<main").unwrap_or(0)..]));
        }
        // 051 FR-019: the notifications are a bell on the home.
        if let Some(at) = home.body.find("home-bell") {
            let from = home.body[..at].rfind('<').unwrap_or(0);
            reach.extend(school_hrefs(&home.body[from..at + 300.min(home.body.len() - at)]));
        }
        // The Messages destination also reaches the other tabs of the entry.
        if let Some(messages) = phone.iter().find(|h| h.ends_with("/conversations") || h.ends_with("/inbox")) {
            let page = site.get(messages, &p.cookie).await;
            if let Some(at) = page.body.find(r#"class="place-tabs""#) {
                reach.extend(school_hrefs(&page.body[at..at + page.body[at..].find("</nav>").unwrap_or(0)]));
            }
        }
        let lost: Vec<&String> = side.iter().filter(|h| *h != p.home && !reach.contains(*h)).collect();
        assert!(lost.is_empty(), "{}: no way in on a phone to {lost:?}", p.name);
        for href in &side {
            let mut page = site.get(href, &p.cookie).await;
            // 019 US4: the guardian's timetable entry sends them to their first child's week.
            if page.status == StatusCode::SEE_OTHER {
                page = site.get(&page.location, &p.cookie).await;
            }
            assert_eq!(page.status, StatusCode::OK, "{}: the navigation lists {href}", p.name);
            // The same navigation on every page of it.
            let (again, _) = nav_hrefs(&page.body);
            assert_eq!(&again, &side, "{}: the navigation on {href} is the home's", p.name);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_page_links_to_an_address_that_refuses_the_person() {
    // FR-012: the pages of the navigation, and the home, offer no door that answers 403.
    let Some(site) = site().await else { return };
    for p in people(&site).await {
        let home = site.get(p.home, &p.cookie).await;
        let (side, _) = nav_hrefs(&home.body);
        let mut pages: Vec<(String, String)> = vec![(p.home.to_string(), home.body.clone())];
        for href in &side {
            pages.push((href.clone(), site.get(href, &p.cookie).await.body));
        }
        let mut seen = BTreeSet::new();
        for (from, body) in &pages {
            for href in school_hrefs(body) {
                if !seen.insert(href.clone()) {
                    continue;
                }
                let status = site.get(&href, &p.cookie).await.status;
                assert_ne!(status, StatusCode::FORBIDDEN, "{}: {from} links to {href}, which answers 403", p.name);
            }
        }
    }
}

fn ids_of(body: &str) -> Vec<String> {
    nav_hrefs(body).0.into_iter().collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_items_of_each_role_and_the_current_page() {
    // FR-012: the director and the desk get the office, the teacher only their own pages, a guardian
    // their children, and the page being shown is marked.
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let home = site.get("/s/sidr/director/", &director).await;
    let side = nav_html(&home.body, "side-nav");
    for page in ["notifications", "office/today", "office/timetables", "students", "office/groups", "office/staff", "admin/employees", "conversations", "admin"] {
        assert!(side.contains(&format!(r#"href="/s/sidr/director/{page}""#)), "director: {page} in {side}");
    }
    assert!(side.contains(r#"aria-current="page""#) && side.contains(r#"href="/s/sidr/director/" aria-current="page""#), "the home is the current page of the home");
    let staff = site.get("/s/sidr/director/office/staff", &director).await;
    let side = nav_html(&staff.body, "side-nav");
    assert_eq!(side.matches(r#"aria-current="page""#).count(), 1);
    assert!(side.contains(r#"href="/s/sidr/director/office/staff" aria-current="page""#));
    assert!(nav_html(&staff.body, "bottom-bar").contains(r#"href="/s/sidr/director/school" aria-current="page""#));

    // A teacher: home, inbox, their week, their record, their groups, and not one office address.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let home = site.get("/s/sidr/teacher/", &teacher).await;
    let teacher_side = ids_of(&home.body);
    assert_eq!(teacher_side, ["/s/sidr/teacher/", "/s/sidr/teacher/conversations", "/s/sidr/teacher/groups", "/s/sidr/teacher/schedule"]);

    // A guardian: home, inbox, conversations and the children's timetable (019 US4, 031 FR-004); the children themselves are a switcher,
    // never entries (012 FR-017).
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let home = site.get("/s/sidr/guardian/", &fatima).await;
    assert_eq!(ids_of(&home.body), ["/s/sidr/guardian/", "/s/sidr/guardian/attendance", "/s/sidr/guardian/conversations", "/s/sidr/guardian/schedule"]);
    assert!(!nav_html(&home.body, "side-nav").contains("/child/") && !nav_html(&home.body, "bottom-bar").contains("/child/"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn office_homes_show_only_the_blocks_their_access_allows() {
    // 012 US1 scenario 4, FR-025, FR-027 (T028): the director and the administrator get the decision,
    // day summary and timeline blocks (027 view 1, 033 FR-026); a finance officer gets only the finance area its grant
    // opens, and not one student or attendance count.
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let body = site.get("/s/sidr/director/", &director).await.body;
    for block in ["decisions", "day-summary", "timeline"] {
        assert!(body.contains(&format!(r#"data-block="{block}""#)), "director home lacks {block}");
    }
    // FR-045: only rows with something to do; the fixtures leave applicants waiting.
    assert!(body.contains(r#"data-decision="enrolment""#));
    let desk = site.cookie_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let body = site.get("/s/sidr/administrator/", &desk).await.body;
    for block in ["decisions", "day-summary", "timeline"] {
        assert!(body.contains(&format!(r#"data-block="{block}""#)), "administrator home lacks {block}");
    }

    let finance = site.member("finance_officer", "finance-home@example.test", None).await;
    site.grant(finance, "tuition").await;
    let cookie = site.cookie_for(finance).await;
    let reply = site.get("/s/sidr/finance_officer/", &cookie).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(!reply.body.contains("data-area="), "no link to the unbuilt finance areas (FR-050)");
    for block in ["decisions", "attention", "day-summary", "timeline", "quick-tasks"] {
        assert!(!reply.body.contains(&format!(r#"data-block="{block}""#)), "finance home shows {block}");
    }
    assert!(!reply.body.contains("data-decision"), "no decision counts for finance");
}

/// A student's Arabic name and school ID, read by the owner.
async fn student_marks(site: &Site, student: Uuid) -> (String, String) {
    let row = site
        .db
        .owner
        .query_one(
            "SELECT p.name_ar, s.school_number FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.id = $1",
            &[&student],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_child_query_selects_only_a_linked_child() {
    // 012 T061, constitution II and III: `?child=` chooses among the guardian's linked children; an
    // unrelated child, a child of another school or a child the guardian is no longer linked to shows
    // nothing of that child, and the page falls back to the first linked child.
    let Some(site) = site().await else { return };
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let (amine, _) = student_marks(&site, sids::STUDENT_AMINE).await;
    let (leila, leila_no) = student_marks(&site, sids::STUDENT_LEILA).await;
    let home = site.get(&format!("/s/sidr/guardian/?child={}", sids::STUDENT_LEILA), &fatima).await;
    assert_eq!(home.status, StatusCode::OK);
    assert!(home.body.contains(&leila_no), "her own child is selected");
    for stranger in [sids::STUDENT_SALMA, sids::STUDENT_NOUR_FIRST, sids::STUDENT_OMAR] {
        let (name, number) = student_marks(&site, stranger).await;
        let page = site.get(&format!("/s/sidr/guardian/?child={stranger}"), &fatima).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(!page.body.contains(&number) && !page.body.contains(&name), "{stranger} leaked");
        assert!(page.body.contains(&amine) || page.body.contains(&leila), "falls back to a linked child");
    }
    // Karim is linked to Amine only: Leila stays hidden from him.
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let page = site.get(&format!("/s/sidr/guardian/?child={}", sids::STUDENT_LEILA), &karim).await;
    assert!(!page.body.contains(&leila_no) && !page.body.contains(&leila));
    // The switcher lists both of Fatima's children and is not navigation.
    assert!(home.body.contains(r#"class="kids""#) && !nav_html(&home.body, "bottom-bar").contains("child="));

    // An ex-guardian (Amine's grandmother, whose link ended a month ago) sees nothing of him.
    let former: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT g.person_id FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
              WHERE l.student_id = $1 AND l.relationship = 'grandmother' AND l.ends_on IS NOT NULL",
            &[&sids::STUDENT_AMINE],
        )
        .await
        .unwrap()
        .get(0);
    let grandmother = site.member("guardian", "former-grandmother@example.test", Some(former)).await;
    let page = site.get(&format!("/s/sidr/guardian/?child={}", sids::STUDENT_AMINE), &site.cookie_for(grandmother).await).await;
    assert_eq!(page.status, StatusCode::OK);
    let (_, amine_no) = student_marks(&site, sids::STUDENT_AMINE).await;
    assert!(!page.body.contains(&amine) && !page.body.contains(&amine_no), "an ended link shows nothing of the child");
}

/// The rows of the search page that open a record under `path`.
fn found(body: &str, path: &str) -> String {
    let results = body.split(r#"id="search-results""#).nth(1).unwrap_or_default();
    let results = results.split("spotlight-directories").next().unwrap_or_default();
    results.split(r#"class="spotlight-main""#).filter(|row| row.contains(&format!("/{path}/"))).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn global_search_lists_only_what_each_role_may_already_find() {
    // 044 FR-005, FR-019 (was 012 FR-016): each kind needs its own permission, nothing comes from
    // another school, and a phone number matches only for a holder of contact_visibility.
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let home = site.get("/s/sidr/director/", &director).await;
    assert!(home.body.contains(r#"href="/s/sidr/director/search" data-spotlight"#), "the search control");
    let q = app::forms::url_encode("أمين");
    let page = site.get(&format!("/s/sidr/director/search?all=true&q={q}"), &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(found(&page.body, "students").contains("أمين"), "a student by name");
    assert!(page.body.contains("/director/guardians?q="), "the route to the directory keeps the query");

    // A teacher gets the field, never guardians or staff; a finance officer no guardians.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let t = site.get(&format!("/s/sidr/teacher/search?all=true&q={q}"), &teacher).await.body;
    assert!(found(&t, "guardians").is_empty() && found(&t, "office/staff").is_empty());
    let finance = site.member("finance_officer", "finance-search@example.test", None).await;
    site.grant(finance, "tuition").await;
    let f = site.get(&format!("/s/sidr/finance_officer/search?all=true&q={q}"), &site.cookie_for(finance).await).await.body;
    assert!(!found(&f, "students").is_empty() && found(&f, "guardians").is_empty() && found(&f, "office/staff").is_empty());

    // Another school's director finds no Sidr student.
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let n = site.get(&format!("/s/nour/director/search?all=true&q={q}"), &nour).await.body;
    assert!(!n.contains("أمين بن علي"));

    // Fatima's number: the desk (contact_visibility) finds her by its last digits; Yusuf (no grant) does not.
    let desk = site.cookie_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let with = site.get("/s/sidr/administrator/search?all=true&q=112233", &desk).await.body;
    assert!(found(&with, "guardians").contains("فاطمة"), "{with}");
    let yusuf = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let without = site.get("/s/sidr/administrator/search?all=true&q=112233", &yusuf).await.body;
    assert!(!without.contains("فاطمة") && !without.contains("112233</"), "no phone match without the grant");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spotlight_page_renders_each_state_right_to_left() {
    // 044 T010, FR-001, FR-003: the field without JavaScript, and the fragment the palette shows.
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = |query: String| format!("/s/sidr/director/search{query}");

    let idle = site.get(&page(String::new()), &director).await;
    assert_eq!(idle.status, StatusCode::OK);
    assert!(idle.body.contains(r#"dir="rtl""#) && idle.body.contains(r#"role="search""#));
    assert!(idle.body.contains(r#"role="grid""#) && !idle.body.contains(r#"data-kind="record""#), "shortcuts, never names");

    let none = site.get(&page(format!("?q={}", app::forms::url_encode("زززز"))), &director).await.body;
    assert!(none.contains("spotlight-empty") && !none.contains(r#"role="grid""#));

    let step = site.get(&page("?task=attendance".into()), &director).await.body;
    assert!(step.contains("spotlight-back"), "a chosen task can be left");

    let request = Request::builder().uri(page("?q=".into())).header("cookie", &director).header("x-fragment", "1").body(Body::empty()).unwrap();
    let body = site.app.clone().oneshot(request).await.unwrap().into_body().collect().await.unwrap().to_bytes();
    let fragment = String::from_utf8_lossy(&body);
    assert!(fragment.contains(r#"id="search-results""#) && !fragment.contains("<html"), "the results alone");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn office_lists_open_with_summary_numbers() {
    // 012 FR-031 (T040): students, staff, groups and people open with their summary numbers.
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // Lists on the data view show them as views with counts instead (046 FR-003).
    for page in ["students", "office/staff", "admin/people"] {
        let body = site.get(&format!("/s/sidr/director/{page}"), &director).await.body;
        assert!(body.contains(r#"class="dv-views""#) && !body.contains(r#"<dl class="stats">"#), "{page}");
    }
    for page in ["office/groups"] {
        let body = site.get(&format!("/s/sidr/director/{page}"), &director).await.body;
        assert!(body.contains(r#"<dl class="stats">"#), "{page} has its summary numbers");
    }
    // A teacher's reach list has none (the office's numbers are school-wide).
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let body = site.get("/s/sidr/teacher/students", &teacher).await.body;
    assert!(!body.contains(r#"<dl class="stats">"#));
}

/// The tab row of a page (051): the links inside `<div class="place-tabs">`.
fn tab_hrefs(body: &str) -> BTreeSet<String> {
    let Some(start) = body.find(r#"<div class="place-tabs""#) else { return BTreeSet::new() };
    let rest = &body[start..];
    school_hrefs(&rest[..rest.find("</nav>").unwrap_or(rest.len())])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_tab_opens_for_the_person_who_sees_it() {
    // 051 FR-003, FR-021, FR-025: the menu leads to pages whose tabs never answer 403.
    let Some(site) = site().await else { return };
    let mut rows = 0;
    for p in people(&site).await {
        let home = site.get(p.home, &p.cookie).await;
        let (side, _) = nav_hrefs(&home.body);
        let mut queue: Vec<String> = side.into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(href) = queue.pop() {
            if !seen.insert(href.clone()) {
                continue;
            }
            let mut page = site.get(&href, &p.cookie).await;
            if page.status == StatusCode::SEE_OTHER {
                page = site.get(&page.location, &p.cookie).await;
            }
            assert_eq!(page.status, StatusCode::OK, "{}: {href}", p.name);
            let tabs = tab_hrefs(&page.body);
            rows += usize::from(!tabs.is_empty());
            queue.extend(tabs);
        }
    }
    assert!(rows > 10, "the pages of the navigation show their tabs");
    // The late registers have a tab at last, and the search of sessions is the day list.
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = site.get("/s/sidr/director/office/today", &director).await;
    assert!(tab_hrefs(&today.body).contains("/s/sidr/director/registers/outstanding"));
    let search = site.get("/s/sidr/director/office/sessions?from=2026-12-01&from_to=2026-12-05", &director).await;
    assert_eq!(search.status, StatusCode::OK);
    assert!(tab_hrefs(&search.body).contains("/s/sidr/director/office/today"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_administration_page_lists_what_each_office_role_may_open() {
    // 051 FR-003, FR-008, FR-025: every row opens, no group is empty, and only the office has the page.
    let Some(site) = site().await else { return };
    for p in people(&site).await {
        let page = site.get(&format!("{}admin", p.home), &p.cookie).await;
        let office = p.home.ends_with("/director/") || p.home.ends_with("/administrator/");
        if !office {
            assert_eq!(page.status, StatusCode::FORBIDDEN, "{}", p.name);
            continue;
        }
        assert_eq!(page.status, StatusCode::OK, "{}", p.name);
        let main = &page.body[page.body.find("<main").unwrap_or(0)..page.body.find("</main>").unwrap_or(page.body.len())];
        let rows = school_hrefs(main);
        assert!(rows.len() > 4, "{}: {rows:?}", p.name);
        for href in &rows {
            let opened = site.get(href, &p.cookie).await;
            assert_eq!(opened.status, StatusCode::OK, "{}: {href}", p.name);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_years_programmes_and_rooms_stay_two_clicks_from_the_menu() {
    // 051 research R11: the calendar lost its tabs, so «إدارة المدرسة» must be in the old menu already.
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let home = site.get("/s/sidr/director/", &director).await;
    assert!(nav_html(&home.body, "side-nav").contains(r#"href="/s/sidr/director/admin""#));
    let admin = site.get("/s/sidr/director/admin", &director).await;
    for tab in ["years", "programmes", "rooms"] {
        let href = format!("/s/sidr/director/office/calendar?tab={tab}");
        assert!(school_hrefs(&admin.body).contains(&href), "{tab}");
        assert!(site.get(&href, &director).await.body.contains(r#"href="/s/sidr/director/admin""#), "{tab} goes back");
    }
}
