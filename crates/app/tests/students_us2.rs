//! User story 2 of feature 002 over HTTP, against the real router, templates and migrations
//! (T049, T050, T051, T057 to T063; quickstart V6 to V9 and V17): the directory and its search, the
//! guardian search, the call sheet, the record's contact data and its tiered fields, a teacher's
//! reach (feature 003's real `app.student_ids_in_reach`), the API, the family views and the homes.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use access_tests::reach::{clear_fixture_reach, give_reach};

use std::sync::Arc;

use access_tests::seed::{self, ids};
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{
    DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota,
    render_invitation,
};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use seed::students::ids as sids;
use serde_json::Value;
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
    fn enqueue<'a>(
        &'a self,
        m: &'a QueuedInvitation,
        _delay: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string()))
                .map_err(|e| QueueError(e.to_string()))?;
            self.0
                .send(&email)
                .await
                .map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
    services: Services,
}

#[tokio::test]
async fn profile_photo_access_tracks_the_current_relationship_and_revision() {
    let Some(site) = site().await else { return };
    clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    let student = sids::STUDENT_AMINE;
    let membership = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let desk = site.token_for(membership).await;
    let target = |member| format!("/api/v1/m/{member}/profile-photos/student/{student}");
    let put = Request::builder()
        .method(Method::PUT)
        .uri(target(membership))
        .header("content-type", "image/jpeg")
        .header("authorization", format!("Bearer {desk}"))
        .body(Body::from(
            &include_bytes!("../../../tools/seed/src/demo/profile_portrait.jpg")[..],
        ))
        .unwrap();
    assert_eq!(site.send(put).await.status, StatusCode::NO_CONTENT);
    let profile = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{membership}/students/{student}"),
            &desk,
            None,
        )
        .await
        .json();
    let revision = profile["photo_revision"].as_str().unwrap();
    let image = |member| format!("{}?revision={revision}", target(member));
    let response = site.api(Method::GET, &image(membership), &desk, None).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.header("content-type"), "image/jpeg");
    assert_eq!(response.header("cache-control"), "private, no-store");
    assert_eq!(
        response.header("cross-origin-resource-policy"),
        "same-origin"
    );
    assert_eq!(
        site.api(Method::GET, &image(membership), "", None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    let guardian = site.token_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    assert_eq!(
        site.api(
            Method::GET,
            &image(sids::MEMBERSHIP_SIDR_KARIM),
            &guardian,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    site.db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $3, verification_document = 'id_card'
         WHERE guardian_id = $1 AND student_id = $2",
        &[&sids::GUARDIAN_KARIM, &student, &membership],
    ).await.unwrap();
    assert_eq!(
        site.api(
            Method::GET,
            &image(sids::MEMBERSHIP_SIDR_KARIM),
            &guardian,
            None
        )
        .await
        .status,
        StatusCode::OK
    );
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET ends_on = current_date - 1, ended_reason = 'test'
         WHERE guardian_id = $1 AND student_id = $2",
            &[&sids::GUARDIAN_KARIM, &student],
        )
        .await
        .unwrap();
    assert_eq!(
        site.api(
            Method::GET,
            &image(sids::MEMBERSHIP_SIDR_KARIM),
            &guardian,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );

    let teacher_id = sids::MEMBERSHIP_SIDR_TEACHER2;
    let teacher = site.token_for(teacher_id).await;
    assert_eq!(
        site.api(Method::GET, &image(teacher_id), &teacher, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    give_reach(
        &site.db.owner,
        ids::SIDR,
        membership,
        teacher_id,
        &[student],
    )
    .await;
    assert_eq!(
        site.api(Method::GET, &image(teacher_id), &teacher, None)
            .await
            .status,
        StatusCode::OK
    );
    clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    assert_eq!(
        site.api(Method::GET, &image(teacher_id), &teacher, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let nour_id = ids::MEMBERSHIP_NOUR_DIRECTOR;
    let nour = site.token_for(nour_id).await;
    assert_eq!(
        site.api(Method::GET, &image(nour_id), &nour, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        site.api(Method::DELETE, &target(membership), &desk, None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        site.api(Method::GET, &image(membership), &desk, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn profile_photos_can_be_omitted_or_committed_with_enrolment_staff_and_invitations() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use serde_json::json;

    let Some(site) = site().await else { return };
    let membership = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let desk = site.token_for(membership).await;
    let base = format!("/api/v1/m/{membership}");
    let photo = STANDARD.encode(include_bytes!(
        "../../../tools/seed/src/demo/profile_portrait.jpg"
    ));
    let today: chrono::NaiveDate = site
        .db
        .owner
        .query_one("SELECT current_date", &[])
        .await
        .unwrap()
        .get(0);
    for (index, pictured) in [false, true].into_iter().enumerate() {
        let add_photo = |mut body: Value| {
            if pictured {
                body["photo"] = json!(photo);
            }
            body
        };
        let enrol = add_photo(json!({
            "name_ar": (["علي البستان", "بلال القلم"][index]),
            "sex": "male",
            "date_of_birth": "2017-06-15",
            "guardians": [{
                "new_guardian": { "name_ar": (["سامي البستان", "فاروق القلم"][index]) },
                "link": { "relationship": "father", "is_payer": true }
            }]
        }));
        let enrolled = site
            .api(
                Method::POST,
                &format!("{base}/students"),
                &desk,
                Some(enrol),
            )
            .await;
        assert_eq!(enrolled.status, StatusCode::CREATED, "{}", enrolled.body);
        assert_eq!(enrolled.json()["photo_revision"].is_string(), pictured);

        let staff = add_photo(json!({
            "person": { "name_ar": (["سمير الكرمة", "حكيم الروضة"][index]) },
            "kind": "regular",
            "starts_on": today.to_string(),
            "teaching": true,
        }));
        let created = site
            .api(Method::POST, &format!("{base}/staff"), &desk, Some(staff))
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        assert_eq!(created.json()["photo_revision"].is_string(), pictured);

        let person = site
            .api(
                Method::POST,
                &format!("{base}/admin/people"),
                &desk,
                Some(json!({
                    "name_ar": (["سلمى الزهراء", "رجاء الخزامى"][index]),
                    "email": format!("portrait-{index}@example.test"),
                })),
            )
            .await;
        assert_eq!(person.status, StatusCode::CREATED, "{}", person.body);
        let person_id: Uuid = person.json()["person_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        let invitation = add_photo(json!({ "person_id": person_id, "role": "teacher" }));
        let sent = site
            .api(
                Method::POST,
                &format!("{base}/admin/invitations"),
                &desk,
                Some(invitation),
            )
            .await;
        assert_eq!(sent.status, StatusCode::CREATED, "{}", sent.body);
        assert!(sent.json().get("photo").is_none());
        let count: i64 = site.db.owner.query_one(
            "SELECT count(*) FROM profile_photo_revisions WHERE person_id = $1 AND reason = 'invitation'",
            &[&person_id],
        ).await.unwrap().get(0);
        assert_eq!(count, i64::from(pictured));
    }
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings {
            app_origin: "http://localhost:8787".into(),
            otp_pepper: "test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let app = router(Config::default())
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services.clone()));
    Some(Site { app, db, services })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
    extensions: axum::http::Extensions,
}

impl Reply {
    fn header(&self, name: &str) -> String {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
            extensions: parts.extensions,
        }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(
            Request::builder()
                .uri(uri)
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    async fn get_fragment(&self, uri: &str, cookie: &str) -> Reply {
        self.send(
            Request::builder()
                .uri(uri)
                .header("cookie", cookie)
                .header("hx-request", "true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    async fn form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields
            .iter()
            .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
            .collect::<Vec<_>>()
            .join("&");
        self.send(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .header("cookie", cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
    }

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {token}"))
                .body(body)
                .unwrap(),
        )
        .await
    }

    async fn token_for(&self, membership: Uuid) -> String {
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
        token.encode()
    }

    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
    }

    /// A membership of `role` in Sidr for the matrix (the fixtures hold no finance officer or student).
    async fn member(&self, role: &str, email: &str) -> Uuid {
        let (account, person, membership) = (new_id(), new_id(), new_id());
        let o = &self.db.owner;
        o.execute(
            "INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)",
            &[&account, &email],
        )
        .await
        .unwrap();
        db::persons::insert_person(
            o,
            ids::SIDR,
            &db::persons::NewPerson {
                id: person,
                name_ar: Some("عضو"),
                name_latin: None,
                email: None,
            },
        )
        .await
        .unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, 'active', DATE '2025-09-01', $6)",
            &[&membership, &ids::SIDR, &person, &account, &role, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }

    async fn count(&self, table: &str) -> i64 {
        self.db
            .owner
            .query_one(&format!("SELECT count(*) FROM {table}"), &[])
            .await
            .unwrap()
            .get(0)
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

// ---------------------------------------------------------------------------------------------
// Helpers of this story

const SIDR_DIRECTOR: &str = "/s/sidr/director/students";
const SIDR_ADMIN: &str = "/s/sidr/administrator/students";
const NOUR_ADMIN: &str = "/s/nour/administrator/students";
const SIDR_TEACHER: &str = "/s/sidr/teacher/students";
const SIDR_GUARDIAN: &str = "/s/sidr/guardian";
const NOUR_DIRECTOR: &str = "/s/nour/director/students";

/// An administrator of Sidr who reads Arabic and holds no grant (Yusuf, 001's administrator, reads
/// French, so wording assertions would not match).
async fn plain_admin(site: &Site) -> Uuid {
    site.member("administrator", "plain.admin@example.test")
        .await
}

/// The fields of a child with one new mother, as the form posts them.
fn child<'a>(name: &'a str, dob: &'a str, mother: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("name_ar", name),
        ("sex", "male"),
        ("date_of_birth", dob),
        ("status", "enrolled"),
        ("g0_name_ar", mother),
        ("g0_relationship", "mother"),
        ("g0_attendance", "1"),
        ("g0_payer", "1"),
    ]
}

/// A `student` membership for an existing person (the fixtures hold none), with its own account.
async fn student_membership(site: &Site, person: Uuid, email: &str) -> Uuid {
    let (account, membership) = (new_id(), new_id());
    let o = &site.db.owner;
    o.execute(
        "INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)",
        &[&account, &email],
    )
    .await
    .unwrap();
    o.execute(
        "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
         VALUES ($1, $2, $3, $4, 'student', 'active', DATE '2025-09-01', $5)",
        &[&membership, &ids::SIDR, &person, &account, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    membership
}

async fn grant(site: &Site, membership: Uuid, permission: &str) {
    site.db
        .owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) VALUES (app.uuid_v7(), $1, $2, $3::text::permission, $4, 'test')",
            &[&ids::SIDR, &membership, &permission, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
}

fn rows(body: &str) -> usize {
    body.matches(r#"<li class="row""#).count()
}

fn no_number(body: &str, what: &str) {
    for needle in [
        "+2135",
        "0555 11",
        "0555 44",
        "٠٥٥٥",
        "tel:",
        "fatima.benali@example.test",
        "karim.benali@example.test",
    ] {
        assert!(!body.contains(needle), "{what}: `{needle}` is in the page");
    }
}

async fn student_named(site: &Site, name: &str) -> Uuid {
    site.db
        .owner
        .query_one("SELECT s.id FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.school_id = $1 AND p.name_ar = $2", &[&ids::SIDR, &name])
        .await
        .unwrap()
        .get(0)
}

// ---------------------------------------------------------------------------------------------
// The directory

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_directory_is_arabic_and_rtl_pages_by_25_finds_by_every_spelling_and_shows_no_number() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get(SIDR_DIRECTOR, &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(r#"dir="rtl""#));
    assert!(page.header("cache-control").contains("no-store"));
    // A plain GET form enhanced with htmx, the status filter and (for the office) the attention filter.
    assert!(
        page.body
            .contains(r#"hx-trigger="input changed delay:250ms"#)
            && page.body.contains(r#"method="get""#)
    );
    assert!(page.body.contains(r#"name="status""#) && page.body.contains(r#"name="attention""#));
    assert_eq!(rows(&page.body), 25, "one page is 25 rows");
    assert!(
        page.body.contains("عرض المزيد") && page.body.contains("cursor="),
        "the next page is a plain link"
    );
    no_number(&page.body, "directory");

    // The fragment: only the rows, with or without vowel marks, and the Latin spelling.
    for query in ["ايمان", "إيمان", "إِيمَان", "محمد", "Mohamed", "mohamed"] {
        let r = site
            .get_fragment(&format!("{SIDR_DIRECTOR}?q={}", enc(query)), &director)
            .await;
        assert_eq!(r.status, StatusCode::OK);
        assert!(
            !r.body.contains("<html") && !r.body.contains("<form"),
            "{query}: a fragment"
        );
        assert!(
            r.body.contains("إِيمَان") || r.body.contains("مُحَمَّد أَمِين"),
            "{query}: {}",
            r.body
        );
        no_number(&r.body, query);
    }
    // The second page continues where the first stopped: 33 students in all (32 enrolled and the seeded applicant).
    let next = page
        .body
        .split("href=\"")
        .find(|h| h.starts_with("/s/sidr/director/students?q="))
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .replace("&#38;", "&");
    let second = site.get(&next, &director).await;
    assert_eq!(rows(&second.body), 8, "{next}");

    // A guardian's name: the row says through whom.
    let by_guardian = site
        .get(
            &format!("{SIDR_DIRECTOR}?q={}", enc("فاطمة بن علي")),
            &director,
        )
        .await;
    assert!(
        by_guardian.body.contains("عبر: الأم فاطمة بن علي"),
        "{}",
        by_guardian.body
    );
    // The primary guardian is on every row without a query.
    assert!(page.body.contains("الأب: ") || page.body.contains("الأم: "));

    // The empty state names the query and gives a hint.
    let none = site
        .get(
            &format!("{SIDR_DIRECTOR}?q={}", enc("لا يوجد أحد")),
            &director,
        )
        .await;
    assert_eq!(rows(&none.body), 0);
    assert!(none.body.contains("لا نتائج مطابقة") && none.body.contains("من غير تشكيل"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_number_finds_the_children_for_the_grant_and_a_filter_lists_archived_and_attention() {
    let Some(site) = site().await else { return };
    let yusuf_m = plain_admin(&site).await;
    let desk = site.cookie_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let yusuf = site.cookie_for(yusuf_m).await;
    let url = format!("{SIDR_ADMIN}?q={}", enc("0555 11 22 33"));
    let found = site.get(&url, &desk).await;
    assert!(
        found.body.contains("عبر رقم: الأم فاطمة بن علي"),
        "{}",
        found.body
    );
    assert_eq!(rows(&found.body), 2, "أمين and ليلى");
    let fragment = site.get_fragment(&url, &desk).await;
    assert!(
        !fragment.body.contains("0555") && !fragment.body.contains("112233"),
        "the number is not in the rows"
    );
    // The page of the grant holder says the number may be searched; the one without the grant does not offer it.
    assert!(found.body.contains("رقم هاتفه"));
    let blind = site.get(&url, &yusuf).await;
    assert_eq!(rows(&blind.body), 0);
    assert!(!blind.body.contains("رقم هاتفه"));
    assert!(blind.body.contains("لا نتائج مطابقة"));
    // And the unrelated guardians who share one number are two hits, one child each.
    assert_eq!(
        rows(
            &site
                .get(&format!("{SIDR_ADMIN}?q=660077"), &desk)
                .await
                .body
        ),
        2
    );

    // Archived is a status filter; withdrawing a student moves them there.
    site.db
        .owner
        .execute(
            "UPDATE students SET status = 'withdrawn' WHERE id = $1",
            &[&sids::STUDENT_AMINE],
        )
        .await
        .unwrap();
    let current = site
        .get(&format!("{SIDR_ADMIN}?q={}", enc("أمين بن علي")), &yusuf)
        .await;
    assert_eq!(rows(&current.body), 0);
    let archived = site
        .get(
            &format!("{SIDR_ADMIN}?q={}&status=archived", enc("أمين بن علي")),
            &yusuf,
        )
        .await;
    assert_eq!(rows(&archived.body), 1);
    assert!(archived.body.contains("منسحب"));
    let empty_archive = site
        .get(&format!("{SIDR_ADMIN}?status=graduated"), &yusuf)
        .await;
    assert_eq!(
        empty_archive.status,
        StatusCode::OK,
        "an unknown filter value falls back to the current students"
    );

    // The attention filter (office): a student with no guardian is listed under it, with the reason in words.
    let (person, student) = (new_id(), new_id());
    db::persons::insert_person(
        &site.db.owner,
        ids::SIDR,
        &db::persons::NewPerson {
            id: person,
            name_ar: Some("طالب بلا ولي"),
            name_latin: None,
            email: None,
        },
    )
    .await
    .unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) VALUES ($1, $2, $3, 'S26-901', 'male', DATE '2015-05-05', 'enrolled', current_date, $4)",
            &[&student, &ids::SIDR, &person, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let flagged = site
        .get(&format!("{SIDR_ADMIN}?attention=no_guardian"), &yusuf)
        .await;
    // The seeded applicant has no guardian either (002 US5 fixtures).
    assert_eq!(rows(&flagged.body), 2);
    assert!(
        flagged.body.contains("طالب بلا ولي")
            && flagged.body.contains("بلا وليّ أمر")
            && flagged.body.contains("بلا رقم")
            && flagged.body.contains("بلا دافع")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_lists_only_the_students_in_reach_and_the_roles_without_a_directory_are_refused()
{
    let Some(site) = site().await else { return };
    clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    // No assignment yet: an empty directory in Arabic, and no work lists for the office.
    let empty = site.get(SIDR_TEACHER, &teacher).await;
    assert_eq!(empty.status, StatusCode::OK);
    assert_eq!(rows(&empty.body), 0);
    assert!(empty.body.contains("لا طلاب في مجموعاتك بعد"));
    assert!(!empty.body.contains(r#"name="attention""#) && !empty.body.contains("تسجيل طالب"));

    let mohamed = student_named(&site, "مُحَمَّد أَمِين").await;
    give_reach(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        sids::MEMBERSHIP_SIDR_TEACHER2,
        &[mohamed, sids::STUDENT_AMINE],
    )
    .await;
    let page = site.get(SIDR_TEACHER, &teacher).await;
    assert_eq!(rows(&page.body), 2);
    assert!(page.body.contains("أمين بن علي") && !page.body.contains("إِيمَان"));
    no_number(&page.body, "teacher directory");
    // A student outside the group is not found by name.
    assert_eq!(
        rows(
            &site
                .get(&format!("{SIDR_TEACHER}?q={}", enc("ايمان")), &teacher)
                .await
                .body
        ),
        0
    );

    // Refused: guardian, student, finance officer without tuition, and a teacher on the guardian search.
    let finance = site.member("finance_officer", "finance@example.test").await;
    let student = student_membership(&site, sids::PERSON_OMAR, "omar@example.test").await;
    for (path, membership) in [
        (
            "/s/sidr/guardian/students",
            ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
        ),
        ("/s/sidr/student/students", student),
        ("/s/sidr/finance_officer/students", finance),
        ("/s/sidr/teacher/guardians", sids::MEMBERSHIP_SIDR_TEACHER2),
        (
            "/s/sidr/guardian/guardians",
            ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
        ),
        ("/s/sidr/finance_officer/guardians", finance),
    ] {
        let cookie = site.cookie_for(membership).await;
        let r = site.get(path, &cookie).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
        assert!(!r.body.contains("أمين بن علي"));
    }
    // With `tuition` the finance officer lists students (names only, no guardian).
    grant(&site, finance, "tuition").await;
    let cookie = site.cookie_for(finance).await;
    let listed = site
        .get(
            &format!("/s/sidr/finance_officer/students?q={}", enc("فاطمة بن علي")),
            &cookie,
        )
        .await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(
        rows(&listed.body),
        0,
        "no guardian is searched or shown for finance"
    );
    let by_name = site
        .get(
            &format!("/s/sidr/finance_officer/students?q={}", enc("أمين بن علي")),
            &cookie,
        )
        .await;
    assert_eq!(rows(&by_name.body), 1);
    assert!(!by_name.body.contains("الأم:") && !by_name.body.contains("فاطمة"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_guardian_search_page_shows_numbers_only_with_the_grant() {
    let Some(site) = site().await else { return };
    let yusuf_m = plain_admin(&site).await;
    let desk = site.cookie_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let yusuf = site.cookie_for(yusuf_m).await;
    let with = site
        .get(
            &format!("/s/sidr/administrator/guardians?q={}", enc("فاطمة")),
            &desk,
        )
        .await;
    assert_eq!(with.status, StatusCode::OK);
    assert!(with.body.contains("فاطمة بن علي") && with.body.contains("طالبان"));
    assert!(
        with.body.contains("0555 11 22 33"),
        "the number, with the grant"
    );
    assert!(
        with.body
            .contains(r#"<bdi class="student-number" dir="ltr">"#)
    );
    let without = site
        .get(
            &format!("/s/sidr/administrator/guardians?q={}", enc("فاطمة")),
            &yusuf,
        )
        .await;
    assert!(
        without.body.contains("فاطمة بن علي") && without.body.contains("طالبان"),
        "{}",
        &without.body[without.body.find("directory-form").unwrap_or(0)..]
    );
    no_number(&without.body, "guardian search without the grant");
    assert!(!without.body.contains("0555"));
    // By number: only with the grant.
    assert_eq!(
        rows(
            &site
                .get("/s/sidr/administrator/guardians?q=112233", &desk)
                .await
                .body
        ),
        1
    );
    assert_eq!(
        rows(
            &site
                .get("/s/sidr/administrator/guardians?q=112233", &yusuf)
                .await
                .body
        ),
        0
    );
    // A fragment for htmx.
    let fragment = site
        .get_fragment("/s/sidr/administrator/guardians?q=Karim", &yusuf)
        .await;
    assert!(fragment.body.contains("كريم بن علي") && !fragment.body.contains("<html"));
    // The shared number: two guardians, each with their own child count.
    assert_eq!(
        rows(
            &site
                .get("/s/sidr/administrator/guardians?q=660077", &desk)
                .await
                .body
        ),
        2
    );
}

// ---------------------------------------------------------------------------------------------
// The call sheet and the record's contact data

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_record_offers_the_call_sheet_with_the_name_first_and_a_tel_link_and_records_nothing() {
    let Some(site) = site().await else { return };
    let desk = site.cookie_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let url = format!("{SIDR_ADMIN}/{}?tab=guardians", sids::STUDENT_AMINE);
    let audit_before = site.count("audit_events").await;
    let page = site.get(&url, &desk).await;
    assert_eq!(page.status, StatusCode::OK);
    // Tap one: the row's call action opens the sheet; tap two: the `tel:` link, the only link out.
    assert!(
        page.body.contains(r#"data-call-open="call-"#)
            && page.body.contains(r#"<dialog class="sheet""#)
    );
    assert!(
        page.body.contains(r#"href="tel:+213555112233""#)
            && page.body.contains(r#"href="tel:+213555445566""#)
    );
    // The name and the relationship come before the number, and the number is a left-to-right isolate.
    let who = page
        .body
        .find("الأم — فاطمة بن علي")
        .expect("the name and the relationship");
    let number = page
        .body
        .find(r#"<bdi dir="ltr">0555 11 22 33</bdi>"#)
        .expect("the number");
    let dial = page.body.find(r#"href="tel:+213555112233""#).unwrap();
    assert!(who < number && number < dial, "name, number, then the link");
    assert!(page.body.contains("الأب — كريم بن علي"));
    // The unverified chip shows, and the sheet closes with a link back to the row for browsers without JavaScript.
    assert!(
        page.body
            .contains(r#"class="verified-chip" data-verified="false""#)
            && page.body.contains("غير موثّق")
    );
    assert!(page.body.contains("data-sheet-close") && page.body.contains(r##"href="#guardian-"##));
    // Only `tel:` goes out: the server places no call and writes nothing, not even an audit event.
    assert_eq!(page.body.matches(r##"href="tel:"##).count(), 2);
    assert_eq!(
        audit_before,
        site.count("audit_events").await,
        "reading a number is not audited (research R6)"
    );
    // A fragment of the tab carries the sheets too.
    assert!(
        site.get_fragment(&url, &desk)
            .await
            .body
            .contains("tel:+213555112233")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_contact_visibility_the_record_has_no_number_no_email_and_no_call_markup() {
    let Some(site) = site().await else { return };
    let yusuf_m = plain_admin(&site).await;
    // Yusuf (administrator without the grant) and Nour's administrator.
    let yusuf = site.cookie_for(yusuf_m).await;
    let record = site
        .get(
            &format!("{SIDR_ADMIN}/{}?tab=guardians", sids::STUDENT_AMINE),
            &yusuf,
        )
        .await;
    assert_eq!(record.status, StatusCode::OK);
    assert!(
        record.body.contains("فاطمة بن علي") && record.body.contains("الأم"),
        "names and relationships are there: {}",
        &record.body[record.body.find("record-panel").unwrap_or(0)..]
    );
    no_number(&record.body, "administrator without the grant");
    assert!(
        !record.body.contains("call-sheet")
            && !record.body.contains("data-call-open")
            && !record.body.contains(r#"id="call-"#),
        "no markup for the action"
    );
    // The overview carries none either.
    no_number(
        &site
            .get(&format!("{SIDR_ADMIN}/{}", sids::STUDENT_AMINE), &yusuf)
            .await
            .body,
        "overview",
    );
    let nour = site.cookie_for(sids::MEMBERSHIP_NOUR_ADMIN).await;
    let nour_record = site
        .get(
            &format!("{NOUR_ADMIN}/{}?tab=guardians", sids::STUDENT_NOUR_FIRST),
            &nour,
        )
        .await;
    assert_eq!(nour_record.status, StatusCode::OK);
    assert!(!nour_record.body.contains("tel:") && !nour_record.body.contains("data-call-open"));

    // The same for the grant revoked a moment ago: the next request has none.
    let desk = site.cookie_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let url = format!("{SIDR_ADMIN}/{}?tab=guardians", sids::STUDENT_AMINE);
    assert!(
        site.get(&url, &desk)
            .await
            .body
            .contains("tel:+213555112233")
    );
    access_tests::family::revoke_desk_grant(&site.db.owner).await;
    no_number(
        &site.get(&url, &desk).await.body,
        "after the grant was revoked",
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teachers_contact_data_needs_the_grant_and_the_reach_and_the_record_is_refused_outside_it()
 {
    let Some(site) = site().await else { return };
    clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    let teacher_id = sids::MEMBERSHIP_SIDR_TEACHER2;
    let teacher = site.cookie_for(teacher_id).await;
    let record = format!("{SIDR_TEACHER}/{}", sids::STUDENT_AMINE);
    // Outside the reach: 403 with no data, though the id exists in the school; another school's id: 404.
    let outside = site.get(&format!("{record}?tab=guardians"), &teacher).await;
    assert_eq!(outside.status, StatusCode::FORBIDDEN);
    assert!(!outside.body.contains("أمين بن علي") && !outside.body.contains("فاطمة"));
    let alien = site
        .get(
            &format!("{SIDR_TEACHER}/{}", sids::STUDENT_NOUR_FIRST),
            &teacher,
        )
        .await;
    assert_eq!(alien.status, StatusCode::NOT_FOUND);

    // With the grant but no reach: still nothing. A teacher with the grant and no reach sees nothing.
    grant(&site, teacher_id, "contact_visibility").await;
    assert_eq!(
        site.get(&format!("{record}?tab=guardians"), &teacher)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // In reach with the grant: the names, the relationship and the call action; never the date of birth or the flags.
    let group = give_reach(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        teacher_id,
        &[sids::STUDENT_AMINE],
    )
    .await;
    let page = site.get(&format!("{record}?tab=guardians"), &teacher).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("tel:+213555112233") && page.body.contains("فاطمة بن علي"));
    assert!(
        !page.body.contains("يستلم إشعارات الحضور") && !page.body.contains("الدافع"),
        "no link flags for a teacher"
    );
    let overview = site.get(&record, &teacher).await;
    assert!(
        !overview.body.contains("2015-03-02") && !overview.body.contains("تاريخ الميلاد"),
        "no date of birth for a teacher"
    );

    // Without the grant (revoked), in reach: names and relationships, nothing to call.
    site.db.owner.execute("UPDATE permission_grants SET revoked_at = now(), revoked_by = $2, revoked_reason = 'test' WHERE membership_id = $1", &[&teacher_id, &ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap();
    let quiet = site.get(&format!("{record}?tab=guardians"), &teacher).await;
    assert!(quiet.body.contains("فاطمة بن علي"));
    no_number(&quiet.body, "teacher without the grant");

    // Ending the teaching assignment ends the reach on the next request.
    site.db.owner.execute("UPDATE teaching_assignments SET ends_on = current_date, ended_reason = 'test' WHERE group_id = $1", &[&group]).await.unwrap();
    assert_eq!(
        site.get(&record, &teacher).await.status,
        StatusCode::FORBIDDEN
    );

    // Amina in her teacher context has no reach to her daughter; in her guardian context she is not
    // offered the office record at all.
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(
        site.get(&format!("{SIDR_TEACHER}/{}", sids::STUDENT_SALMA), &amina)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let amina_guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert_eq!(
        site.get(
            &format!("/s/sidr/guardian/students/{}", sids::STUDENT_SALMA),
            &amina_guardian
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
}

// ---------------------------------------------------------------------------------------------
// The API

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_searches_pages_and_never_returns_a_number_or_a_null_contact() {
    let Some(site) = site().await else { return };
    let yusuf_m = plain_admin(&site).await;
    let desk = site.token_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let yusuf = site.token_for(yusuf_m).await;
    let base = |m: Uuid| format!("/api/v1/m/{m}/students");

    // `matched_via` and the guardian the hit went through.
    let by_name = site
        .api(
            Method::GET,
            &format!("{}?q={}", base(sids::MEMBERSHIP_SIDR_DESK), enc("إيمان")),
            &desk,
            None,
        )
        .await;
    assert_eq!(by_name.status, StatusCode::OK, "{}", by_name.body);
    let items = by_name.json()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["matched_via"], "student");
    assert_eq!(items[0]["name_ar"], "إِيمَان", "exactly as entered");
    assert!(
        items[0]["date_of_birth"].is_string(),
        "the office sees the date of birth"
    );
    assert!(items[0]["attention"].is_array());

    let by_phone = site
        .api(
            Method::GET,
            &format!("{}?q=112233", base(sids::MEMBERSHIP_SIDR_DESK)),
            &desk,
            None,
        )
        .await;
    let hits = by_phone.json()["items"].as_array().unwrap().clone();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(
        |h| h["matched_via"] == "guardian_phone" && h["via_guardian"]["name"] == "فاطمة بن علي"
    ));
    assert!(
        !by_phone.body.contains("112233") && !by_phone.body.contains("+2135"),
        "the hit carries no number"
    );
    let blind = site
        .api(
            Method::GET,
            &format!("{}?q=112233", base(yusuf_m)),
            &yusuf,
            None,
        )
        .await;
    assert!(blind.json()["items"].as_array().unwrap().is_empty());

    // Cursor paging: 25 by default, `limit` up to 100, stable and complete.
    let mut seen = Vec::new();
    let mut cursor = String::new();
    loop {
        let r = site
            .api(
                Method::GET,
                &format!("{}?limit=10&cursor={cursor}", base(yusuf_m)),
                &yusuf,
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        let body = r.json();
        seen.extend(
            body["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["student_id"].as_str().unwrap().to_string()),
        );
        match body["next_cursor"].as_str() {
            Some(c) => cursor = c.to_string(),
            None => break,
        }
    }
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        (seen.len(), unique.len()),
        (33, 33),
        "every student once (32 enrolled and the seeded applicant)"
    );
    let default = site.api(Method::GET, &base(yusuf_m), &yusuf, None).await;
    assert_eq!(default.json()["items"].as_array().unwrap().len(), 25);
    assert!(default.json()["next_cursor"].is_string());
    // Bad values are 422 with a code, not a 500.
    for query in [
        "status=nonsense",
        "attention=other",
        "cursor=%25",
        "limit=abc",
    ] {
        let r = site
            .api(
                Method::GET,
                &format!("{}?{query}", base(yusuf_m)),
                &yusuf,
                None,
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{query}: {}",
            r.body
        );
    }
    // The statuses ask for archived students: the seeded هدى (withdrawn) and the one graduated here.
    site.db
        .owner
        .execute(
            "UPDATE students SET status = 'graduated' WHERE id = $1",
            &[&sids::STUDENT_LEILA],
        )
        .await
        .unwrap();
    let archived = site
        .api(
            Method::GET,
            &format!("{}?status=withdrawn,graduated", base(yusuf_m)),
            &yusuf,
            None,
        )
        .await;
    assert_eq!(archived.json()["items"].as_array().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_record_has_no_contact_key_without_the_grant_and_a_teacher_needs_reach() {
    let Some(site) = site().await else { return };
    clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    let yusuf_m = plain_admin(&site).await;
    let get = |m: Uuid, s: Uuid| format!("/api/v1/m/{m}/students/{s}");
    let yusuf = site.token_for(yusuf_m).await;
    let desk = site.token_for(sids::MEMBERSHIP_SIDR_DESK).await;
    let without = site
        .api(
            Method::GET,
            &get(yusuf_m, sids::STUDENT_AMINE),
            &yusuf,
            None,
        )
        .await;
    assert_eq!(without.status, StatusCode::OK);
    for guardian in without.json()["guardians"].as_array().unwrap() {
        assert!(
            guardian.get("contact").is_none(),
            "absent, never null: {guardian}"
        );
    }
    assert!(!without.body.contains("+2135") && !without.body.contains("fatima.benali"));
    let with = site
        .api(
            Method::GET,
            &get(sids::MEMBERSHIP_SIDR_DESK, sids::STUDENT_AMINE),
            &desk,
            None,
        )
        .await;
    let first = &with.json()["guardians"][0];
    assert_eq!(first["contact"]["phone_e164"], "+213555112233");
    assert_eq!(first["contact"]["phone_verified"], false);
    assert_eq!(with.json()["permissions"]["can_call"], true);
    assert_eq!(without.json()["permissions"]["can_call"], false);

    // A teacher: 403 outside the reach, 404 for another school's id, names only in reach.
    let teacher = site.token_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let m = sids::MEMBERSHIP_SIDR_TEACHER2;
    assert_eq!(
        site.api(Method::GET, &get(m, sids::STUDENT_AMINE), &teacher, None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.api(
            Method::GET,
            &get(m, sids::STUDENT_NOUR_FIRST),
            &teacher,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    give_reach(
        &site.db.owner,
        ids::SIDR,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        m,
        &[sids::STUDENT_AMINE],
    )
    .await;
    let in_reach = site
        .api(Method::GET, &get(m, sids::STUDENT_AMINE), &teacher, None)
        .await;
    assert_eq!(in_reach.status, StatusCode::OK);
    let body = in_reach.json();
    assert!(
        body.get("date_of_birth").is_none() && body.get("sex").is_none(),
        "tiered fields"
    );
    let guardian = &body["guardians"][0];
    assert_eq!(guardian["relationship"], "mother");
    assert!(
        guardian.get("flags").is_none()
            && guardian.get("contact").is_none()
            && guardian.get("verification").is_none()
    );
    // The list for the teacher is the group, and the guardians' endpoint is the office's.
    let listed = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{m}/students"),
            &teacher,
            None,
        )
        .await;
    assert_eq!(listed.json()["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        site.api(
            Method::GET,
            &format!("/api/v1/m/{m}/guardians"),
            &teacher,
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    // The guardian search: numbers only with the grant (keys absent, never null).
    let g_desk = site
        .api(
            Method::GET,
            &format!(
                "/api/v1/m/{}/guardians?q=Fatima",
                sids::MEMBERSHIP_SIDR_DESK
            ),
            &desk,
            None,
        )
        .await;
    assert_eq!(g_desk.json()["items"][0]["phone_display"], "0555 11 22 33");
    assert_eq!(g_desk.json()["items"][0]["children_count"], 2);
    let g_yusuf = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{}/guardians?q=Fatima", yusuf_m),
            &yusuf,
            None,
        )
        .await;
    let item = &g_yusuf.json()["items"][0];
    assert!(item.get("phone_display").is_none() && item.get("phone_verified").is_none());
    assert!(!g_yusuf.body.contains("0555"));
}

// ---------------------------------------------------------------------------------------------
// Family isolation, the profile and the homes

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_family_reaches_only_its_own_children_through_a_current_link_and_never_sees_a_co_guardian_or_a_number()
 {
    let Some(site) = site().await else { return };
    let karim = site.cookie_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;

    // Karim is linked to أمين only: ليلى (a half-sister under another payer, sharing a mother) is refused.
    let own = site
        .get(
            &format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_AMINE),
            &karim,
        )
        .await;
    assert_eq!(own.status, StatusCode::OK);
    assert!(own.body.contains("أمين بن علي") && own.body.contains("الأب"));
    assert!(!own.body.contains("فاطمة"), "no other guardian is named");
    no_number(&own.body, "a child's profile");
    let sibling = site
        .get(
            &format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_LEILA),
            &karim,
        )
        .await;
    assert_eq!(sibling.status, StatusCode::FORBIDDEN);
    assert!(!sibling.body.contains("ليلى"));
    // Fatima reaches both children; on أمين she is not a payer and her link cannot see charges.
    for child in [sids::STUDENT_AMINE, sids::STUDENT_LEILA] {
        assert_eq!(
            site.get(&format!("{SIDR_GUARDIAN}/child/{child}"), &fatima)
                .await
                .status,
            StatusCode::OK
        );
    }
    assert!(
        !site
            .get(
                &format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_AMINE),
                &fatima
            )
            .await
            .body
            .contains("كشف الحساب"),
        "no statement for a non-payer"
    );
    assert!(
        site.get(
            &format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_LEILA),
            &fatima
        )
        .await
        .body
        .contains("كشف الحساب")
    );
    // Amina (guardian context) sees only سلمى, and the other school's child is a 403 as well.
    let chooser = site.get(&format!("{SIDR_GUARDIAN}/"), &amina).await;
    assert!(
        chooser.body.contains("سلمى بوزيد")
            && !chooser.body.contains("أمين بن علي")
            && !chooser.body.contains("ليلى")
    );
    assert_eq!(
        site.get(
            &format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_AMINE),
            &amina
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get(
            &format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_NOUR_FIRST),
            &amina
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // A shared number or surname grants nothing: Karim and Fatima share the family name, and a link that ended yesterday is gone.
    site.db
        .owner
        .execute("UPDATE guardian_links SET ends_on = current_date - 1, ended_reason = 'test' WHERE guardian_id = $1 AND student_id = $2", &[&sids::GUARDIAN_KARIM, &sids::STUDENT_AMINE])
        .await
        .unwrap();
    assert_eq!(
        site.get(
            &format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_AMINE),
            &karim
        )
        .await
        .status,
        StatusCode::FORBIDDEN,
        "ended yesterday"
    );

    // The guardian never reaches the office pages with the same ids.
    for path in [
        format!("/s/sidr/guardian/students/{}", sids::STUDENT_LEILA),
        "/s/sidr/guardian/students".to_string(),
        "/s/sidr/guardian/guardians".to_string(),
    ] {
        assert_eq!(
            site.get(&path, &fatima).await.status,
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_child_profile_is_the_family_view_and_the_student_sees_only_their_own_record() {
    let Some(site) = site().await else { return };
    let karim = site.token_for(sids::MEMBERSHIP_SIDR_KARIM).await;
    let k = sids::MEMBERSHIP_SIDR_KARIM;
    let profile = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{k}/children/{}", sids::STUDENT_AMINE),
            &karim,
            None,
        )
        .await;
    assert_eq!(profile.status, StatusCode::OK, "{}", profile.body);
    let body = profile.json();
    assert_eq!(
        body["school_number"]
            .as_str()
            .map(|s| s.starts_with("S26-")),
        Some(true)
    );
    assert_eq!(body["relationship"], "father");
    assert_eq!(body["date_of_birth"], "2015-03-02");
    for key in ["guardians", "contact", "flags", "primary_guardian"] {
        assert!(
            body.get(key).is_none(),
            "`{key}` is not in a child's profile"
        );
    }
    assert!(!profile.body.contains("+2135") && !profile.body.contains("فاطمة"));
    assert!(body["groups"].is_array());
    // Another family's child, the half-sister and an unknown id are all 403: nothing is discoverable.
    for child in [sids::STUDENT_LEILA, sids::STUDENT_SALMA, new_id()] {
        let r = site
            .api(
                Method::GET,
                &format!("/api/v1/m/{k}/children/{child}"),
                &karim,
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{child}");
    }
    // The chooser carries the status and the payer flag.
    let chooser = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{k}/children"),
            &karim,
            None,
        )
        .await
        .json();
    assert_eq!(chooser[0]["status"], "enrolled");
    assert_eq!(chooser[0]["is_payer"], true);
    // A guardian membership is not a student's, and the office has no `children`.
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let d = ids::MEMBERSHIP_SIDR_DIRECTOR;
    assert_eq!(
        site.api(
            Method::GET,
            &format!("/api/v1/m/{d}/children/{}", sids::STUDENT_AMINE),
            &director,
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.api(
            Method::GET,
            &format!("/api/v1/m/{k}/me/student"),
            &karim,
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // The student (عمر, an adult learner with his own account): his record and no guardian information.
    let omar_membership = student_membership(&site, sids::PERSON_OMAR, "omar@example.test").await;
    let omar = site.token_for(omar_membership).await;
    let own = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{omar_membership}/me/student"),
            &omar,
            None,
        )
        .await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    assert_eq!(own.json()["student_id"], sids::STUDENT_OMAR.to_string());
    assert_eq!(own.json()["date_of_birth"], "1998-04-10");
    assert!(own.json().get("guardians").is_none() && own.json().get("relationship").is_none());
    // The web page of the same record.
    let cookie = site.cookie_for(omar_membership).await;
    let page = site.get("/s/sidr/student/profile", &cookie).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("عمر الشريف") && page.body.contains("1998-04-10"));
    assert!(!page.body.contains("عمر الشريف") || !page.body.contains("tel:"));
    // Another role on that path: 403.
    let director_cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(
        site.get("/s/sidr/director/profile", &director_cookie)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withdrawn_child_is_shown_with_the_not_enrolled_chip_and_history_only() {
    let Some(site) = site().await else { return };
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let child = format!("{SIDR_GUARDIAN}/child/{}", sids::STUDENT_LEILA);
    let before = site.get(&child, &fatima).await;
    assert!(before.body.contains("الإشعارات") && before.body.contains("كشف الحساب"));
    site.db
        .owner
        .execute(
            "UPDATE students SET status = 'withdrawn' WHERE id = $1",
            &[&sids::STUDENT_LEILA],
        )
        .await
        .unwrap();
    let after = site.get(&child, &fatima).await;
    assert_eq!(
        after.status,
        StatusCode::OK,
        "she still reaches the child's history"
    );
    assert!(
        after.body.contains("غير مسجّل") && after.body.contains("يظهر سجلّه التاريخي فقط")
            || after.body.contains("سجلّه التاريخي")
    );
    assert!(
        !after.body.contains("الإشعارات"),
        "nothing current for a child no longer enrolled"
    );
    let chooser = site.get(&format!("{SIDR_GUARDIAN}/"), &fatima).await;
    assert!(chooser.body.contains("غير مسجّل"), "the chooser says so");
    let token = site.token_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let f = sids::MEMBERSHIP_SIDR_FATIMA;
    let json = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{f}/children/{}", sids::STUDENT_LEILA),
            &token,
            None,
        )
        .await;
    assert_eq!(json.json()["status"], "withdrawn");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_homes_list_the_enrolment_queue_at_most_twenty_with_the_reason_in_words() {
    let Some(site) = site().await else { return };
    let yusuf_m = plain_admin(&site).await;
    let yusuf = site.cookie_for(yusuf_m).await;
    let home = site.get("/s/sidr/administrator/", &yusuf).await;
    assert_eq!(home.status, StatusCode::OK);
    // 012 FR-021, FR-026: the queue becomes one decision with its count and the first names, the
    // rest one tap away in the directory.
    assert!(
        home.body.contains(r#"data-decision="enrolment""#),
        "the enrolment decision"
    );
    no_number(&home.body, "the administrator home");
    assert!(
        home.body
            .contains(r#"href="/s/sidr/administrator/students""#)
    );
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(
        site.get("/s/sidr/director/", &director)
            .await
            .body
            .contains(r#"data-decision="enrolment""#)
    );
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(
        !site
            .get("/s/sidr/teacher/", &teacher)
            .await
            .body
            .contains("data-decision")
    );
    let applicants = |body: &str| -> u32 {
        let tile = body
            .split(r#"data-decision="enrolment""#)
            .nth(1)
            .unwrap()
            .split("decision-count")
            .nth(1)
            .unwrap();
        tile.split("</svg>")
            .nth(1)
            .unwrap()
            .split('<')
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    };
    let before = applicants(&home.body);
    // A new applicant is counted at once.
    let applicant = site
        .form(SIDR_DIRECTOR, &director, &{
            let mut f = child("متقدّم جديد", "2016-06-06", "وليّ المتقدّم");
            f.retain(|(k, _)| *k != "status");
            f.push(("status", "applicant"));
            f
        })
        .await;
    assert_eq!(
        applicant.status,
        StatusCode::SEE_OTHER,
        "{}",
        applicant.body
    );
    let again = site.get("/s/sidr/administrator/", &yusuf).await;
    assert_eq!(applicants(&again.body), before + 1);
    // The API fills the same section.
    let token = site.token_for(yusuf_m).await;
    let y = yusuf_m;
    let api = site
        .api(Method::GET, &format!("/api/v1/m/{y}/home"), &token, None)
        .await
        .json();
    let section = api["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "enrolment_queue")
        .unwrap()
        .clone();
    assert_eq!(section["items"].as_array().unwrap().len(), 20);
    assert!(section.get("empty_state").is_none());
}

// ---------------------------------------------------------------------------------------------
// Two schools

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_second_school_finds_its_own_students_with_its_digits_and_no_call_action_without_the_grant()
 {
    let Some(site) = site().await else { return };
    let nour = site.cookie_for(sids::MEMBERSHIP_NOUR_ADMIN).await;
    let page = site.get("/s/nour/administrator/students", &nour).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(rows(&page.body), 12);
    assert!(
        page.body.contains("تلميذ ٠١"),
        "the school's Arabic-Indic digits"
    );
    assert!(!page.body.contains("أمين بن علي"), "nothing from Sidr");
    // Fatima's number is a Nour guardian's too; the administrator has no grant, so it finds nobody.
    assert_eq!(
        rows(
            &site
                .get("/s/nour/administrator/students?q=112233", &nour)
                .await
                .body
        ),
        0
    );
    let record = site
        .get(
            &format!(
                "/s/nour/administrator/students/{}?tab=guardians",
                sids::STUDENT_NOUR_FIRST
            ),
            &nour,
        )
        .await;
    assert!(record.body.contains("جميلة بن سالم"));
    assert!(
        !record.body.contains("tel:")
            && !record.body.contains("data-call-open")
            && !record.body.contains("+213555112233")
    );
    // The Nour director holds the grant: the call sheet shows the number in the school's digits.
    let director = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let with = site
        .get(
            &format!("{NOUR_DIRECTOR}/{}?tab=guardians", sids::STUDENT_NOUR_FIRST),
            &director,
        )
        .await;
    assert!(with.body.contains("tel:+213555112233"));
    assert!(
        with.body.contains("+٢١٣ ٥٥٥ ١١٢ ٢٣٣"),
        "a number outside the school's region is shown internationally, in the school's digits"
    );
    // And the number finds only Nour's own child.
    assert_eq!(
        rows(
            &site
                .get(&format!("{NOUR_DIRECTOR}?q=112233"), &director)
                .await
                .body
        ),
        2,
        "the Nour guardian's two children"
    );
    assert!(
        !site
            .get(&format!("{NOUR_DIRECTOR}?q=112233"), &director)
            .await
            .body
            .contains("أمين بن علي")
    );
    // A Sidr student id in Nour is a 404.
    assert_eq!(
        site.get(
            &format!("{NOUR_DIRECTOR}/{}", sids::STUDENT_AMINE),
            &director
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
}

// ---------------------------------------------------------------------------------------------
// The people page (T051, T062): a guardian's email needs contact_visibility

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_people_page_omits_a_guardians_email_without_contact_visibility() {
    let Some(site) = site().await else { return };
    let yusuf_m = plain_admin(&site).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    grant(&site, yusuf_m, "manage_roles").await;
    let yusuf = site.cookie_for(yusuf_m).await;
    let url = |role: &str| format!("/s/sidr/{role}/admin/people?show=guardians&q=Benali");
    let with = site.get(&url("director"), &director).await;
    assert_eq!(with.status, StatusCode::OK);
    assert!(
        with.body.contains("fatima.benali@example.test"),
        "the director holds contact_visibility"
    );
    let without = site.get(&url("administrator"), &yusuf).await;
    assert_eq!(without.status, StatusCode::OK, "{}", without.body);
    assert!(
        without.body.contains("فاطمة بن علي"),
        "the person is listed"
    );
    assert!(
        !without.body.contains("fatima.benali@example.test")
            && !without.body.contains("karim.benali@example.test")
    );
    // A guardian who has only a record (enrolment made it, no account) is a guardian too: the same rule,
    // for the page and for the search by address.
    site.db
        .owner
        .execute(
            "UPDATE persons SET email = 'hakim.belaid@example.test' WHERE name_ar = 'حكيم بلعيد'",
            &[],
        )
        .await
        .unwrap();
    let record_only = format!(
        "/s/sidr/administrator/admin/people?show=guardians&q={}",
        enc("hakim")
    );
    let hidden = site.get(&record_only, &yusuf).await;
    assert!(
        hidden.body.contains("حكيم بلعيد") && !hidden.body.contains("hakim.belaid@example.test")
    );
    assert!(
        !hidden.body.contains("email-"),
        "no form to add an address either: an address is contact data"
    );
    let by_address = site
        .get(
            &format!(
                "/s/sidr/administrator/admin/people?show=guardians&q={}",
                enc("hakim.belaid@")
            ),
            &yusuf,
        )
        .await;
    assert!(
        !by_address.body.contains("حكيم بلعيد"),
        "the address cannot be searched without the grant"
    );
    let shown = site
        .get(
            &format!(
                "/s/sidr/director/admin/people?show=guardians&q={}",
                enc("hakim.belaid@")
            ),
            &director,
        )
        .await;
    assert!(shown.body.contains("حكيم بلعيد") && shown.body.contains("hakim.belaid@example.test"));
    // The API says the same: the key is absent, not null.
    let d = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let y = yusuf_m;
    let director_token = site.token_for(d).await;
    let yusuf_token = site.token_for(y).await;
    let api_with = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{d}/admin/people?show=guardians&q=Fatima"),
            &director_token,
            None,
        )
        .await;
    assert!(
        api_with.body.contains("fatima.benali@example.test"),
        "{} {}",
        api_with.status,
        api_with.body
    );
    let api_without = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{y}/admin/people?show=guardians&q=Fatima"),
            &yusuf_token,
            None,
        )
        .await;
    assert_eq!(api_without.status, StatusCode::OK, "{}", api_without.body);
    assert!(
        !api_without.body.contains("fatima.benali") && !api_without.body.contains(r#""email""#)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staff_save_refusal_and_commit_failure_do_not_leave_partial_records() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let route = "/s/sidr/director/office/staff";
    let name = "معلّمة تجريبية";
    let page = site.get(&format!("{route}/new"), &director).await;
    let submission = page
        .body
        .split(r#"name="submission_id" value=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let starts = |date| {
        [
            ("submission_id", submission),
            ("name_ar", name),
            ("kind", "regular"),
            ("starts_on", date),
        ]
    };
    let refused = site.form(route, &director, &starts("2000-01-01")).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        refused
            .body
            .contains("يجب أن يكون تاريخ السريان اليوم أو بعده.")
    );
    assert!(refused.body.contains(name));

    let dead = site.db.app().await;
    let terminated = dead
        .simple_query("SELECT pg_terminate_backend(pg_backend_pid())")
        .await
        .unwrap_err();
    assert_eq!(terminated.code().map(|code| code.code()), Some("57P01"));
    let dead_site = Site {
        app: router(Config::default())
            .layer(axum::Extension(Db::single(move || {
                Box::pin(async { Ok(dead) })
            })))
            .layer(axum::Extension(site.services.clone())),
        db: site.db.clone(),
        services: site.services.clone(),
    };
    let closed = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        dead_site.form(route, &director, &starts("2000-01-01")),
    )
    .await
    .expect("a terminated connection must fail promptly");
    assert_eq!(closed.status, StatusCode::INTERNAL_SERVER_ERROR);
    let phases = |reply: &Reply| {
        reply
            .extensions
            .get::<app::web::office::staff::StaffSaveTiming>()
            .unwrap()
            .0
            .clone()
    };
    assert_eq!(
        phases(&closed)
            .iter()
            .map(|(phase, _)| *phase)
            .collect::<Vec<_>>(),
        ["lease", "begin"]
    );
    assert!(!closed.body.contains("لم نتمكّن من تأكيد الحفظ."));

    site.db
        .owner
        .batch_execute(
            "CREATE SEQUENCE staff_commit_attempts; \
         GRANT USAGE ON SEQUENCE staff_commit_attempts TO manbitna_app; \
         CREATE FUNCTION fail_staff_commit() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN \
             IF NEW.title = 'Fail commit' THEN \
                 PERFORM nextval('staff_commit_attempts'); \
                 PERFORM pg_sleep(0.15); \
                 RAISE SQLSTATE '58000' USING MESSAGE = 'injected commit fault'; \
             END IF; \
             PERFORM pg_sleep(1.05); \
             RETURN NULL; \
         END; $$; \
         CREATE CONSTRAINT TRIGGER fail_staff_commit AFTER INSERT ON staff \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION fail_staff_commit();",
        )
        .await
        .unwrap();
    let tomorrow: chrono::NaiveDate = site
        .db
        .owner
        .query_one("SELECT current_date + 1", &[])
        .await
        .unwrap()
        .get(0);
    let tomorrow = tomorrow.to_string();
    let mut fail = starts(&tomorrow).to_vec();
    fail.push(("title", "Fail commit"));
    let failed = site.form(route, &director, &fail).await;
    assert_eq!(failed.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        failed
            .body
            .contains("تحقّق من دليل الموظفين قبل المحاولة مجددًا.")
    );
    assert!(!failed.body.contains("injected commit fault"));
    let timing = phases(&failed);
    assert_eq!(
        timing.iter().map(|(phase, _)| *phase).collect::<Vec<_>>(),
        ["lease", "begin", "save", "commit"]
    );
    assert!(
        timing[3].1 >= 100,
        "the injected delay belongs to commit: {timing:?}"
    );
    let row = site.db.owner.query_one(
        "SELECT last_value, is_called, (SELECT count(*) FROM persons WHERE name_ar = $1) FROM staff_commit_attempts",
        &[&name],
    ).await.unwrap();
    assert_eq!(
        row.get::<_, i64>(0),
        1,
        "the failed submission was not replayed"
    );
    assert!(row.get::<_, bool>(1));
    assert_eq!(
        row.get::<_, i64>(2),
        0,
        "the person rolled back with the stint"
    );

    let slow = site.form(route, &director, &starts(&tomorrow)).await;
    assert_eq!(slow.status, StatusCode::SEE_OTHER);
    assert!(matches!(phases(&slow).last(), Some(("commit", ms)) if *ms >= 1_000));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_staff_and_people_forms_record_the_form_of_address() {
    // 012 T041, FR-019: adding a staff member or a person stores the form of address chosen in the
    // form; the form shows the field in a titled section with a sticky footer (FR-033).
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site
        .get("/s/sidr/director/office/staff/new", &director)
        .await;
    assert!(
        page.body.contains(r#"name="form_of_address""#)
            && page.body.contains("form-section")
            && page.body.contains("task-foot")
    );
    let submission = page
        .body
        .split(r#"name="submission_id" value=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let tomorrow: chrono::NaiveDate = site
        .db
        .owner
        .query_one("SELECT current_date + 1", &[])
        .await
        .unwrap()
        .get(0);
    let added = site
        .form(
            "/s/sidr/director/office/staff",
            &director,
            &[
                ("submission_id", submission),
                ("person_id", ""),
                ("name_ar", "مريم المعلّمة الجديدة"),
                ("kind", "regular"),
                ("starts_on", &tomorrow.to_string()),
                ("form_of_address", "f"),
            ],
        )
        .await;
    assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
    let stored: Option<String> = site
        .db
        .owner
        .query_one(
            "SELECT form_of_address FROM persons WHERE name_ar = 'مريم المعلّمة الجديدة'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored.as_deref(), Some("f"));

    let people = site.get("/s/sidr/director/admin/people", &director).await;
    assert!(people.body.contains(r#"name="form_of_address""#));
    let added = site
        .form(
            "/s/sidr/director/admin/people",
            &director,
            &[("name_ar", "سمير الإداري"), ("form_of_address", "m")],
        )
        .await;
    assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
    let stored: Option<String> = site
        .db
        .owner
        .query_one(
            "SELECT form_of_address FROM persons WHERE name_ar = 'سمير الإداري'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored.as_deref(), Some("m"));

    // An existing person is edited from their row: the director becomes «المديرة» (FR-019).
    let path = format!(
        "/s/sidr/director/admin/people/{}/form-of-address",
        ids::PERSON_SIDR_DIRECTOR
    );
    let edit_path = format!(
        "/s/sidr/director/admin/people/{}/edit",
        ids::PERSON_SIDR_DIRECTOR
    );
    assert!(
        people.body.contains(&edit_path),
        "each row offers the combined editor"
    );
    assert!(
        site.get(&edit_path, &director)
            .await
            .body
            .contains(r#"name="form_of_address""#)
    );
    assert_eq!(
        site.form(&path, &director, &[("form_of_address", "f")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    assert!(
        site.get("/s/sidr/director/", &director)
            .await
            .body
            .contains("المديرة")
    );
    // A teacher cannot edit a person (403), and a value outside f/m is refused.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let refused = site
        .form(
            &format!(
                "/s/sidr/teacher/admin/people/{}/form-of-address",
                ids::PERSON_SIDR_DIRECTOR
            ),
            &teacher,
            &[("form_of_address", "m")],
        )
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_ne!(
        site.form(&path, &director, &[("form_of_address", "x")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    let stored: Option<String> = site
        .db
        .owner
        .query_one(
            "SELECT form_of_address FROM persons WHERE id = $1",
            &[&ids::PERSON_SIDR_DIRECTOR],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored.as_deref(), Some("f"));
}
