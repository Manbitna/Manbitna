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
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    body: String,
}

impl Site {
    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        let req = Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap();
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned() }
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

/// The addresses the side navigation lists, and the bar and the sheet with them.
fn nav_hrefs(body: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let side = school_hrefs(nav_html(body, "side-nav"));
    let mut phone = school_hrefs(nav_html(body, "bottom-bar"));
    if let Some(at) = body.find(r#"<dialog class="sheet more-sheet""#) {
        let sheet = &body[at..];
        phone.extend(school_hrefs(&sheet[..sheet.find("</dialog>").unwrap_or(sheet.len())]));
    }
    (side, phone)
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
        // The phone bar and its sheet reach every page of the side navigation (the sheet is how the
        // bar folds more than five), and nothing else.
        let mut reach = phone.clone();
        reach.insert(p.home.to_string());
        assert_eq!(side.iter().filter(|h| h.as_str() != p.home).cloned().collect::<BTreeSet<_>>(), reach.iter().filter(|h| h.as_str() != p.home).cloned().collect::<BTreeSet<_>>(), "{}: bar and side navigation list the same pages", p.name);
        for href in &side {
            let page = site.get(href, &p.cookie).await;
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
    for page in ["office/today", "students", "office/staff", "office/groups", "office/timetables", "office/calendar", "admin/people", "admin/settings"] {
        assert!(side.contains(&format!(r#"href="/s/sidr/director/{page}""#)), "director: {page} in {side}");
    }
    assert!(side.contains(r#"aria-current="page""#) && side.contains(r#"href="/s/sidr/director/" aria-current="page""#), "the home is the current page of the home");
    let staff = site.get("/s/sidr/director/office/staff", &director).await;
    let side = nav_html(&staff.body, "side-nav");
    assert_eq!(side.matches(r#"aria-current="page""#).count(), 1);
    assert!(side.contains(r#"href="/s/sidr/director/office/staff" aria-current="page""#));
    assert!(nav_html(&staff.body, "bottom-bar").contains(r#"aria-current="page""#) || nav_html(&staff.body, "bottom-bar").contains("المزيد"));

    // A teacher: home, inbox, their week, their record, their groups, and not one office address.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let home = site.get("/s/sidr/teacher/", &teacher).await;
    let teacher_side = ids_of(&home.body);
    assert_eq!(teacher_side, ["/s/sidr/teacher/", "/s/sidr/teacher/groups", "/s/sidr/teacher/inbox", "/s/sidr/teacher/me", "/s/sidr/teacher/schedule"]);

    // A guardian: home, inbox, and the children they are linked to, and nobody else's.
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let home = site.get("/s/sidr/guardian/", &fatima).await;
    let kids = ids_of(&home.body);
    assert!(kids.len() >= 4, "home, inbox and two children: {kids:?}");
    assert!(kids.iter().all(|h| h == "/s/sidr/guardian/" || h == "/s/sidr/guardian/inbox" || h.starts_with("/s/sidr/guardian/child/")), "{kids:?}");
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let karim_kids = ids_of(&site.get("/s/sidr/guardian/", &karim).await.body);
    assert!(karim_kids.len() < kids.len(), "Karim is linked to fewer children: {karim_kids:?} against {kids:?}");
    // A child's page keeps the siblings in the navigation and marks the child.
    let child = kids.iter().find(|h| h.contains("/child/")).unwrap();
    let page = site.get(child, &fatima).await;
    let side = nav_html(&page.body, "side-nav");
    assert!(side.contains(&format!(r#"href="{child}" aria-current="page""#)), "{side}");
    assert_eq!(ids_of(&page.body), kids);
}
