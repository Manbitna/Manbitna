//! User story 1 of feature 002 over HTTP, against the real router, templates and migrations
//! (T028, T030, T038 to T043): enrol a student with guardians on web and API, the record, the
//! corrections, the add-guardian page, the conflict confirmations and who is refused.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::sync::Arc;

use access_tests::seed::{self, ids};
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::obs::{Environment, Level, Logger, MemorySink};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use seed::students::ids as sids;
use serde_json::{Value, json};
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
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> String {
        self.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
    }
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
    }
    /// The id of the student a redirect to the record names.
    fn student(&self) -> Uuid {
        let location = self.header("location");
        let id = location.split("/students/").nth(1).expect("a record URL").split(['?', '/']).next().unwrap();
        Uuid::parse_str(id).expect("a student id")
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, headers: parts.headers, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned() }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap()).await
    }

    async fn get_fragment(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).header("hx-request", "true").body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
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
        self.send(Request::builder().method(method).uri(uri).header("content-type", "application/json").header("authorization", format!("Bearer {token}")).body(body).unwrap()).await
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
        o.execute("INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)", &[&account, &email]).await.unwrap();
        db::persons::insert_person(o, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some("عضو"), name_latin: None, email: None }).await.unwrap();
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
        self.db.owner.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0)
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

const SIDR_DIRECTOR: &str = "/s/sidr/director/students";
const SIDR_ADMIN: &str = "/s/sidr/administrator/students";
const NOUR_ADMIN: &str = "/s/nour/administrator/students";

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

// ---------------------------------------------------------------------------------------------
// The form and the search

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_enrolment_form_is_arabic_and_rtl_with_the_search_first_and_a_phone_field_only_with_the_grant() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get(&format!("{SIDR_DIRECTOR}/new"), &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(r#"dir="rtl""#));
    let search = page.body.find("ابحث قبل الإضافة").expect("the search comes first");
    let form = page.body.find(r#"name="name_ar""#).expect("then the form");
    assert!(search < form);
    assert!(page.body.contains(r#"name="g0_phone""#) && page.body.contains(r#"name="g2_phone""#), "the director holds the grant");
    assert_eq!(page.body.matches(r#"data-guardian=""#).count(), 3, "three guardian sections");
    assert!(page.body.contains("cache-control") || page.header("cache-control").contains("no-store"));
    // A date picker, a radio group for the sex, and no JavaScript is needed to submit.
    assert!(page.body.contains("data-date-picker") && page.body.contains(r#"name="sex""#));

    // Sidr's desk administrator holds it too; Yusuf and Nour's administrator do not: the markup is absent.
    let desk = site.cookie_for(sids::MEMBERSHIP_SIDR_DESK).await;
    assert!(site.get(&format!("{SIDR_ADMIN}/new"), &desk).await.body.contains(r#"name="g0_phone""#));
    let yusuf = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let yusuf_page = site.get(&format!("{SIDR_ADMIN}/new"), &yusuf).await;
    assert_eq!(yusuf_page.status, StatusCode::OK);
    assert!(!yusuf_page.body.contains("g0_phone"));
    let nour = site.cookie_for(sids::MEMBERSHIP_NOUR_ADMIN).await;
    let nour_page = site.get(&format!("{NOUR_ADMIN}/new"), &nour).await;
    assert_eq!(nour_page.status, StatusCode::OK);
    assert!(!nour_page.body.contains("g0_phone") && !nour_page.body.contains("g1_phone"), "no phone markup without contact_visibility");
    assert!(nour_page.body.contains(r#"name="g0_name_ar""#), "names and links are there");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_before_add_finds_students_and_people_and_serves_a_fragment() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // Without diacritics and with the variants: ايمان finds إِيمَان.
    let page = site.get(&format!("{SIDR_DIRECTOR}/new?q={}", enc("ايمان")), &director).await;
    assert!(page.body.contains("إِيمَان"), "found without diacritics");
    let guardian = site.get(&format!("{SIDR_DIRECTOR}/new?q={}", enc("فاطمة")), &director).await;
    assert!(guardian.body.contains("فاطمة بن علي"));
    assert!(guardian.body.contains(&format!("guardian_id={}", sids::GUARDIAN_FATIMA)), "a guardian is offered for a new child");
    // A teacher who is not yet a guardian is offered as a person to reuse.
    let teacher = site.get(&format!("{SIDR_DIRECTOR}/new?q={}", enc("يوسف مراد")), &director).await;
    assert!(teacher.body.contains(&format!("person_id={}", ids::PERSON_SIDR_YUSUF)));
    assert!(teacher.body.contains("هل هي نفس الشخص؟"));
    // No email and no number in any of it.
    for page in [&page, &guardian, &teacher] {
        assert!(!page.body.contains("@example.test") && !page.body.contains("+213555") && !page.body.contains("0555 11"));
    }
    // The htmx fragment is the rows alone.
    let fragment = site.get_fragment(&format!("{SIDR_DIRECTOR}/new?q={}", enc("فاطمة")), &director).await;
    assert_eq!(fragment.status, StatusCode::OK);
    assert!(fragment.body.contains("فاطمة بن علي") && !fragment.body.contains("<html"));
    let none = site.get(&format!("{SIDR_DIRECTOR}/new?q={}", enc("لا أحد بهذا الاسم")), &director).await;
    assert!(none.body.contains("لا نتائج مطابقة"));
}

// ---------------------------------------------------------------------------------------------
// Enrolment

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn siblings_are_enrolled_with_a_shared_mother_and_the_record_shows_the_guardians_in_priority_order() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut first = child("مُحَمَّد أَمِينٌ الجَزَائِرِيّ", "2014-04-04", "هدى الجزائري");
    first.extend([
        ("g0_phone", "٠٥٥٥ ٧٠ ٠٠ ٠١"),
        ("g1_name_ar", "عمر الجزائري"),
        ("g1_relationship", "father"),
        ("g1_payer", "1"),
        ("g1_verify", "1"),
        ("g1_document", "id_card"),
    ]);
    let done = site.form(SIDR_DIRECTOR, &director, &first).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert!(done.header("location").contains("notice=students-created"));
    let student = done.student();

    // The record: the name with every diacritic, the school ID in a left-to-right isolate, the guardians in order.
    let record = site.get(&format!("{SIDR_DIRECTOR}/{student}?tab=guardians"), &director).await;
    assert_eq!(record.status, StatusCode::OK);
    assert!(record.body.contains("مُحَمَّد أَمِينٌ الجَزَائِرِيّ"));
    assert!(record.body.contains(r#"<bdi class="student-id">"#));
    assert!(record.body.contains("تم تسجيل الطالب") || done.header("location").contains("students-created"));
    let mother = record.body.find("هدى الجزائري").unwrap();
    let father = record.body.find("عمر الجزائري").unwrap();
    assert!(mother < father, "priority order");
    assert!(record.body.contains("الأم") && record.body.contains("الأب"));
    assert!(record.body.contains(r#"data-verified="true""#) && record.body.contains("بطاقة الهوية"), "the desk check is shown for the father");
    // The director holds contact_visibility, so the guardians tab offers the call sheet of user story 2: the
    // number is there only as the `tel:` target and in the sheet, never as text of the row (the no-grant
    // cases are in students_us2.rs).
    assert!(record.body.contains(r#"href="tel:+213555700001""#), "the call action for the grant holder");
    let overview = site.get(&format!("{SIDR_DIRECTOR}/{student}"), &director).await;
    assert!(overview.body.contains("4 أفريل 2014") && overview.body.contains("ذكر"), "the office sees date of birth and sex");
    assert!(!overview.body.contains(">2014-04-04<"), "009 FR-036: no ISO date in the text");
    // The Arabic-Indic digits were stored as E.164.
    let stored: String = site
        .db
        .owner
        .query_one(
            "SELECT n.number_e164 FROM contact_numbers n JOIN guardians g ON g.person_id = n.person_id JOIN guardian_links l ON l.guardian_id = g.id WHERE l.student_id = $1",
            &[&student],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, "+213555700001");

    // The second child links the existing mother (a hidden id), as the payer.
    let mother_id: Uuid = site
        .db
        .owner
        .query_one("SELECT l.guardian_id FROM guardian_links l WHERE l.student_id = $1 AND l.priority = 1", &[&student])
        .await
        .unwrap()
        .get(0);
    let mother_id = mother_id.to_string();
    let second = site
        .form(
            SIDR_DIRECTOR,
            &director,
            &[("name_ar", "جميلة الجزائري"), ("sex", "female"), ("date_of_birth", "2018-05-05"), ("status", "enrolled"), ("g0_guardian_id", &mother_id), ("g0_relationship", "mother"), ("g0_attendance", "1"), ("g0_payer", "1")],
        )
        .await;
    assert_eq!(second.status, StatusCode::SEE_OTHER, "{}", second.body);
    let guardians: i64 = site.db.owner.query_one("SELECT count(*) FROM guardians g JOIN persons p ON p.id = g.person_id WHERE p.name_ar = 'هدى الجزائري'", &[]).await.unwrap().get(0);
    assert_eq!(guardians, 1, "one record for the mother");
    let links: i64 = site.db.owner.query_one("SELECT count(*) FROM guardian_links WHERE guardian_id = $1::text::uuid", &[&mother_id]).await.unwrap().get(0);
    assert_eq!(links, 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_possible_duplicate_shows_the_banner_and_saves_only_after_the_confirmation() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let before = site.count("students").await;
    let fields = child("نور الدين", seed::students::NOUR_DIN_DOB, "ولي الثالث");
    let first = site.form(SIDR_DIRECTOR, &director, &fields).await;
    assert_eq!(first.status, StatusCode::CONFLICT);
    assert!(first.body.contains("يوجد طالب بالاسم نفسه") && first.body.contains(r#"name="confirm_distinct""#), "the banner and its box");
    assert!(first.body.contains(r#"value="ولي الثالث""#), "the same fields are sent back");
    assert_eq!(first.body.matches("S26-").count(), 2, "both seeded students are listed");
    assert_eq!(site.count("students").await, before, "nothing is saved on the first submit");

    let mut confirmed = fields.clone();
    confirmed.push(("confirm_distinct", "1"));
    let second = site.form(SIDR_DIRECTOR, &director, &confirmed).await;
    assert_eq!(second.status, StatusCode::SEE_OTHER, "{}", second.body);
    let pairs: i64 = site.db.owner.query_one("SELECT count(*) FROM duplicate_candidates WHERE reason = 'confirmed_distinct_at_enrolment'", &[]).await.unwrap().get(0);
    assert_eq!(pairs, 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shared_number_shows_the_banner_and_saves_only_after_the_confirmation() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut fields = child("طالب الرقم المشترك", "2014-02-02", "وليّ الرقم المشترك");
    fields.push(("g0_phone", "٠٥٥٥ ١١ ٢٢ ٣٣"));
    let first = site.form(SIDR_DIRECTOR, &director, &fields).await;
    assert_eq!(first.status, StatusCode::CONFLICT);
    assert!(first.body.contains("هذا الرقم مسجّل لوليّ أمر آخر") && first.body.contains("فاطمة بن علي"), "the other guardian is named");
    assert!(first.body.contains(r#"name="confirm_phone""#));
    assert!(!first.body.contains("+213555112233"), "the number is not echoed in canonical form");
    fields.push(("confirm_phone", "1"));
    let second = site.form(SIDR_DIRECTOR, &director, &fields).await;
    assert_eq!(second.status, StatusCode::SEE_OTHER, "{}", second.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_enrolment_leaves_what_was_sent_and_shown_in_the_log() {
    let Some(mut site) = site().await else { return };
    let sink = MemorySink::new();
    site.app = site.app.layer(axum::Extension(Logger::new(Arc::new(sink.clone()), Level::Info, Environment::Dev, "abc1234")));
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let invalid = || sink.lines().into_iter().map(|l| serde_json::from_str::<Value>(&l).unwrap()).filter(|l| l["ev"] == "invalid").collect::<Vec<_>>();

    // Web: a future date of birth.
    let web = site.form(SIDR_DIRECTOR, &director, &child("طالب من المستقبل", "2999-01-01", "وليّ")).await;
    assert_eq!(web.status, StatusCode::UNPROCESSABLE_ENTITY);
    let lines = invalid();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let entry = &lines[0];
    assert_eq!(entry["route"], "/s/{slug}/{role}/students");
    assert_eq!(entry["school"], ids::SIDR.to_string());
    assert_eq!(entry["membership"], ids::MEMBERSHIP_SIDR_DIRECTOR.to_string());
    assert_eq!(entry["role"], "director");
    assert_eq!(entry["body"]["name_ar"], "طالب من المستقبل");
    assert_eq!(entry["body"]["date_of_birth"], "2999-01-01");
    let answer = entry["answer"].to_string();
    assert!(answer.contains("يجب أن يكون تاريخ الميلاد بين عام 1930 واليوم") && answer.contains("date_of_birth"), "{answer}");

    // API: an empty body gets a problem document, logged as it was sent back.
    let api = site.api(Method::POST, &format!("/api/v1/m/{}/students", ids::MEMBERSHIP_SIDR_DIRECTOR), &token, Some(json!({}))).await;
    assert_eq!(api.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", api.body);
    let lines = invalid();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1]["answer"], api.json());

    // Neither credential that signed these requests is written.
    let all = sink.lines().join("\n");
    assert!(!all.contains(&token) && !all.contains(director.split_once('=').unwrap().1));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_refusals_come_back_with_the_form_a_message_and_nothing_written() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let before = (site.count("students").await, site.count("persons").await);

    // Missing name, sex and date of birth: a message per field, 422.
    let bad = site.form(SIDR_DIRECTOR, &director, &[("status", "enrolled"), ("g0_name_ar", "وليّ"), ("g0_relationship", "mother")]).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    for text in ["أدخل الاسم بالعربية أو بالحروف اللاتينية", "هذا الحقل مطلوب"] {
        assert!(bad.body.contains(text), "{text}");
    }
    assert!(bad.body.contains(r#"data-invalid="true""#) && bad.body.contains("aria-invalid"));

    // An enrolled minor without a guardian.
    let none = site.form(SIDR_DIRECTOR, &director, &[("name_ar", "طالب بلا وليّ"), ("sex", "male"), ("date_of_birth", "2014-01-01"), ("status", "enrolled")]).await;
    assert_eq!(none.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(none.body.contains("يحتاج الطالب إلى وليّ أمر واحد على الأقل"));

    // A date of birth in the future, and a school ID that is taken.
    let future = site.form(SIDR_DIRECTOR, &director, &child("طالب من المستقبل", "2999-01-01", "وليّ")).await;
    assert_eq!(future.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(future.body.contains("يجب أن يكون تاريخ الميلاد بين عام 1930 واليوم"));
    let mut taken = child("طالب برقم مأخوذ", "2014-01-02", "وليّ");
    taken.push(("school_number", "S26-001"));
    let taken = site.form(SIDR_DIRECTOR, &director, &taken).await;
    assert_eq!(taken.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(taken.body.contains("هذا الرقم المدرسي مستخدم لطالب آخر"));
    assert_eq!(before, (site.count("students").await, site.count("persons").await), "nothing was written");

    // An implausible age is only a warning, shown on the record.
    let odd = site.form(SIDR_DIRECTOR, &director, &child("طالب غير معتاد العمر", "2026-06-01", "وليّ")).await;
    assert_eq!(odd.status, StatusCode::SEE_OTHER);
    assert!(odd.header("location").contains("warn=dob_implausible"));
    let record = site.get(&odd.header("location"), &director).await;
    assert!(record.body.contains("عمر الطالب غير معتاد"));
}

// ---------------------------------------------------------------------------------------------
// Who is refused

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_director_and_administrator_enrol_and_the_number_step_needs_the_grant() {
    let Some(site) = site().await else { return };
    let fields = child("طالب محظور", "2014-01-02", "وليّ");

    // Teacher, guardian (both Amina's memberships), finance officer and student: 403 on the form and the post.
    let finance = site.member("finance_officer", "finance@example.test").await;
    let student = site.member("student", "student@example.test").await;
    let before = (site.count("students").await, site.count("persons").await);
    for (path, membership) in [
        ("/s/sidr/teacher/students", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        ("/s/sidr/guardian/students", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN),
        ("/s/sidr/finance_officer/students", finance),
        ("/s/sidr/student/students", student),
    ] {
        let cookie = site.cookie_for(membership).await;
        assert_eq!(site.get(&format!("{path}/new"), &cookie).await.status, StatusCode::FORBIDDEN, "{path} form");
        assert_eq!(site.form(path, &cookie, &fields).await.status, StatusCode::FORBIDDEN, "{path} post");
    }
    assert_eq!(before, (site.count("students").await, site.count("persons").await));

    // Nour's administrator may enrol names and links, but the number step is refused, and nothing is written.
    let nour = site.cookie_for(sids::MEMBERSHIP_NOUR_ADMIN).await;
    let mut with_number = child("تلميذ جديد", "2015-03-03", "وليّة التلميذ");
    with_number.push(("g0_phone", "06 12 34 56 78"));
    let refused = site.form(NOUR_ADMIN, &nour, &with_number).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(before, (site.count("students").await, site.count("persons").await), "the number step wrote nothing");
    let without = site.form(NOUR_ADMIN, &nour, &child("تلميذ جديد", "2015-03-03", "وليّة التلميذ")).await;
    assert_eq!(without.status, StatusCode::SEE_OTHER, "{}", without.body);

    // The record of the other school's student is a 404; one's own is there.
    let alien = site.get(&format!("{NOUR_ADMIN}/{}", sids::STUDENT_AMINE), &nour).await;
    assert_eq!(alien.status, StatusCode::NOT_FOUND);
    assert!(!alien.body.contains("أمين بن علي"), "no data of the page");
    assert_eq!(site.get(&format!("{NOUR_ADMIN}/{}", sids::STUDENT_NOUR_FIRST), &nour).await.status, StatusCode::OK);
    // A teacher outside reach and a guardian get the Arabic 403 with no record data.
    for (path, membership) in [("/s/sidr/teacher/students", ids::MEMBERSHIP_SIDR_AMINA_TEACHER), ("/s/sidr/guardian/students", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN)] {
        let cookie = site.cookie_for(membership).await;
        let r = site.get(&format!("{path}/{}", sids::STUDENT_SALMA), &cookie).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
        assert!(!r.body.contains("سلمى بوزيد"));
    }
    // A cross-origin post is refused before the handler.
    let sneaky = site
        .send(
            Request::builder()
                .method(Method::POST)
                .uri(SIDR_DIRECTOR)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "cross-site")
                .header("cookie", site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await)
                .body(Body::from("name_ar=x"))
                .unwrap(),
        )
        .await;
    assert_eq!(sneaky.status, StatusCode::FORBIDDEN);
}

// ---------------------------------------------------------------------------------------------
// Corrections and the add-guardian page

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_correction_is_audited_and_needs_a_reason_unless_only_the_name_changes() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let amine = sids::STUDENT_AMINE;
    let edit = format!("{SIDR_DIRECTOR}/{amine}/edit");
    let form = site.get(&edit, &director).await;
    assert_eq!(form.status, StatusCode::OK);
    assert!(form.body.contains(r#"value="أمين بن علي""#) && form.body.contains(r#"value="2015-03-02""#));

    let base = |name: &'static str, dob: &'static str, reason: &'static str| {
        vec![("name_ar", name), ("name_latin", "Amine Benali"), ("sex", "male"), ("date_of_birth", dob), ("school_number", "S26-001"), ("reason", reason)]
    };
    // Only the name: no reason needed, audited.
    let renamed = site.form(&edit, &director, &base("أمين بن علي الصغير", "2015-03-02", "")).await;
    assert_eq!(renamed.status, StatusCode::SEE_OTHER, "{}", renamed.body);
    // The date of birth without a reason: 422 and unchanged.
    let no_reason = site.form(&edit, &director, &base("أمين بن علي الصغير", "2015-03-03", "")).await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(no_reason.body.contains("اكتب السبب"));
    let dob: String = site.db.owner.query_one("SELECT date_of_birth::text FROM students WHERE id = $1", &[&amine]).await.unwrap().get(0);
    assert_eq!(dob, "2015-03-02");
    // With a reason it is saved, and the trail names the reason and the old and new values.
    let fixed = site.form(&edit, &director, &base("أمين بن علي الصغير", "2015-03-03", "خطأ في الإدخال")).await;
    assert_eq!(fixed.status, StatusCode::SEE_OTHER, "{}", fixed.body);
    let events = site
        .db
        .owner
        .query("SELECT reason, changes FROM audit_events WHERE action = 'student.updated' AND entity_id = $1 ORDER BY occurred_at", &[&amine])
        .await
        .unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].get::<_, Option<String>>(0), None);
    assert_eq!(events[1].get::<_, Option<String>>(0).as_deref(), Some("خطأ في الإدخال"));
    assert_eq!(events[1].get::<_, Value>(1)["date_of_birth"], json!(["2015-03-02", "2015-03-03"]));
    // A school ID of another student is refused on the field.
    let mut taken = base("أمين بن علي الصغير", "2015-03-03", "تصحيح");
    taken[4] = ("school_number", "S26-002");
    assert_eq!(site.form(&edit, &director, &taken).await.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_is_added_from_the_sheet_and_a_teacher_who_is_a_parent_is_reused_not_duplicated() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let leila = sids::STUDENT_LEILA;
    let add = format!("{SIDR_DIRECTOR}/{leila}/guardians/add");
    let post = format!("{SIDR_DIRECTOR}/{leila}/guardians");

    let page = site.get(&format!("{add}?q={}", enc("يوسف")), &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("هل هي نفس الشخص؟") && page.body.contains(&format!("person_id={}", ids::PERSON_SIDR_YUSUF)));
    let fragment = site.get_fragment(&format!("{add}?q={}", enc("يوسف")), &director).await;
    assert!(!fragment.body.contains("<html") && fragment.body.contains("يوسف مراد"));
    let chosen = site.get(&format!("{add}?person_id={}", ids::PERSON_SIDR_YUSUF), &director).await;
    assert!(chosen.body.contains("شخص مسجّل في المدرسة: يوسف مراد"));

    let persons = site.count("persons").await;
    let person = ids::PERSON_SIDR_YUSUF.to_string();
    let done = site.form(&post, &director, &[("g0_person_id", &person), ("g0_relationship", "uncle"), ("g0_attendance", "1")]).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert!(done.header("location").contains("notice=guardians-added"));
    assert_eq!(site.count("persons").await, persons, "the same person, no second record");
    let record = site.get(&done.header("location"), &director).await;
    assert!(record.body.contains("يوسف مراد") && record.body.contains("العم أو الخال"));
    // Added again: the periods would overlap.
    let again = site.form(&post, &director, &[("g0_person_id", &person), ("g0_relationship", "uncle")]).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert!(again.body.contains("توجد فترة أخرى لهذا الارتباط"));

    // A new guardian, first in the order: the others move down by new periods, nothing edited in place.
    let first = site.form(&post, &director, &[("g0_name_ar", "جدة ليلى"), ("g0_relationship", "grandmother")]).await;
    assert_eq!(first.status, StatusCode::SEE_OTHER);
    let rows: i64 = site.db.owner.query_one("SELECT count(*) FROM guardian_links WHERE student_id = $1", &[&leila]).await.unwrap().get(0);
    assert_eq!(rows, 3, "فاطمة, يوسف, the grandmother");
}

// ---------------------------------------------------------------------------------------------
// The API

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_enrols_reads_corrects_and_asks_for_confirmations_like_the_web() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let base = format!("/api/v1/m/{}/students", ids::MEMBERSHIP_SIDR_DIRECTOR);

    let body = json!({
        "name_ar": "مُحَمَّد أَمِين",
        "name_latin": "Mohamed Amine",
        "sex": "male",
        "date_of_birth": "2012-12-12",
        "status": "enrolled",
        "guardians": [
            {"new_guardian": {"name_ar": "وليّ الواجهة", "phone": "0555 80 00 01", "email": "api.guardian@example.test", "contact_language": "fr"},
             "link": {"relationship": "father", "is_payer": true}},
            {"guardian_id": sids::GUARDIAN_FATIMA, "link": {"relationship": "mother", "can_see_charges": true}}
        ]
    });
    let created = site.api(Method::POST, &base, &token, Some(body.clone())).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let detail = created.json();
    assert_eq!(detail["name_ar"], "مُحَمَّد أَمِين");
    assert_eq!(detail["status"], "enrolled");
    assert_eq!(detail["sex"], "male");
    assert_eq!(detail["permissions"], json!({"can_edit": true, "can_view_contacts": true, "can_verify": true, "can_call": true}));
    let guardians = detail["guardians"].as_array().unwrap();
    assert_eq!(guardians.len(), 2);
    assert_eq!(guardians[0]["priority"], 1);
    assert_eq!(guardians[0]["flags"]["is_payer"], true);
    assert_eq!(guardians[0]["contact"]["phone_e164"], "+213555800001", "the director holds contact_visibility");
    assert_eq!(guardians[0]["contact"]["phone_verified"], false);
    assert_eq!(guardians[0]["contact"]["contact_language"], "fr");
    assert_eq!(guardians[1]["relationship"], "mother");
    assert_eq!(guardians[1]["flags"], json!({"receives_attendance": true, "can_see_charges": true, "is_payer": false}));
    assert_eq!(detail["groups"], json!([]), "003 supplies the groups through the port");
    let student = detail["student_id"].as_str().unwrap().to_string();

    // The same name and date of birth again: 409 with `needs` and `matches`, nothing written.
    let before = site.count("students").await;
    let dup = site.api(Method::POST, &base, &token, Some(body.clone())).await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    assert_eq!(dup.header("content-type"), "application/problem+json");
    let problem = dup.json();
    assert_eq!(problem["code"], "possible_duplicate");
    assert_eq!(problem["needs"], json!(["distinct_from", "shared_phone"]), "the same guardian number is registered now too");
    assert_eq!(problem["matches"][0]["kind"], "student");
    assert_eq!(problem["matches"][0]["student"]["student_id"], student);
    assert_eq!(site.count("students").await, before);
    let mut confirmed = body.clone();
    confirmed["guardians"] = json!([{"new_guardian": {"name_ar": "وليّ ثان"}, "link": {"relationship": "father"}}]);
    confirmed["confirmations"] = json!({"distinct_from": [student]});
    let again = site.api(Method::POST, &base, &token, Some(confirmed)).await;
    assert_eq!(again.status, StatusCode::CREATED, "{}", again.body);

    // A shared number: 409 `phone_in_use` with the guardian named.
    let mut shared = json!({"name_ar": "طالب جديد", "sex": "female", "date_of_birth": "2015-05-05", "status": "enrolled",
        "guardians": [{"new_guardian": {"name_ar": "وليّ مشترك", "phone": "0555 11 22 33"}, "link": {"relationship": "father"}}]});
    let phone = site.api(Method::POST, &base, &token, Some(shared.clone())).await;
    assert_eq!(phone.status, StatusCode::CONFLICT);
    assert_eq!(phone.json()["code"], "phone_in_use");
    assert_eq!(phone.json()["needs"], json!(["shared_phone"]));
    assert_eq!(phone.json()["matches"][0]["guardian"]["name_ar"], "فاطمة بن علي");
    assert!(!phone.body.contains("213555112233"), "no number in the conflict");
    shared["confirmations"] = json!({"shared_phone": true});
    assert_eq!(site.api(Method::POST, &base, &token, Some(shared)).await.status, StatusCode::CREATED);

    // Codes of 422.
    let no_guardian = site.api(Method::POST, &base, &token, Some(json!({"name_ar": "طالب", "sex": "male", "date_of_birth": "2014-01-01", "status": "enrolled"}))).await;
    assert_eq!(no_guardian.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(no_guardian.json()["code"], "guardian_required");
    let invalid = site.api(Method::POST, &base, &token, Some(json!({"status": "enrolled", "guardians": [{"new_guardian": {"name_ar": "ولي", "phone": "12"}, "link": {"relationship": "mother"}}]}))).await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    let errors = &invalid.json()["errors"];
    assert!(errors["name_ar"].is_string() && errors["sex"].is_string() && errors["date_of_birth"].is_string() && errors["guardians.0.phone"].is_string(), "{errors}");

    // Read, the guardians, and the candidates.
    let read = site.api(Method::GET, &format!("{base}/{student}"), &token, None).await;
    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(read.json()["student_id"], student.as_str());
    let list = site.api(Method::GET, &format!("{base}/{student}/guardians"), &token, None).await;
    assert_eq!(list.json().as_array().unwrap().len(), 2);
    let candidates = site.api(Method::GET, &format!("/api/v1/m/{}/guardian-candidates?q={}", ids::MEMBERSHIP_SIDR_DIRECTOR, enc("امينة")), &token, None).await;
    assert_eq!(candidates.status, StatusCode::OK);
    let c = candidates.json();
    assert_eq!(c[0]["person_id"], ids::PERSON_SIDR_AMINA.to_string());
    assert_eq!(c[0]["already_guardian"], true);
    assert!(c[0]["roles"].as_array().unwrap().iter().any(|r| r == "teacher"));
    assert!(!candidates.body.contains('@') && !candidates.body.contains("+213"), "names and roles only");

    // PATCH: a name needs no reason; the date of birth does.
    let renamed = site.api(Method::PATCH, &format!("{base}/{student}"), &token, Some(json!({"name_latin": null, "name_ar": "محمد أمين"}))).await;
    assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.body);
    assert_eq!(renamed.json()["name_latin"], Value::Null);
    let dob = site.api(Method::PATCH, &format!("{base}/{student}"), &token, Some(json!({"date_of_birth": "2012-12-13"}))).await;
    assert_eq!(dob.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(dob.json()["errors"]["reason"].is_string());
    let ok = site.api(Method::PATCH, &format!("{base}/{student}"), &token, Some(json!({"date_of_birth": "2012-12-13", "reason": "تصحيح التاريخ"}))).await;
    assert_eq!(ok.json()["date_of_birth"], "2012-12-13");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_refuses_other_roles_hides_other_schools_and_never_shows_contact_without_the_grant() {
    let Some(site) = site().await else { return };
    access_tests::reach::clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let create = json!({"name_ar": "طالب", "sex": "male", "date_of_birth": "2014-01-01", "status": "enrolled"});
    let r = site.api(Method::POST, &format!("/api/v1/m/{}/students", ids::MEMBERSHIP_SIDR_AMINA_TEACHER), &teacher, Some(create)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["code"], "forbidden");
    let r = site.api(Method::GET, &format!("/api/v1/m/{}/guardian-candidates?q=a", ids::MEMBERSHIP_SIDR_AMINA_TEACHER), &teacher, None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // A teacher outside reach (the stub gives teachers no students): 403, no data.
    let r = site.api(Method::GET, &format!("/api/v1/m/{}/students/{}", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, sids::STUDENT_AMINE), &teacher, None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert!(!r.body.contains("أمين"));

    // Nour's administrator: the other school's student is 404; an own student has no `contact` key at all.
    let admin = site.token_for(sids::MEMBERSHIP_NOUR_ADMIN).await;
    let m = sids::MEMBERSHIP_NOUR_ADMIN;
    assert_eq!(site.api(Method::GET, &format!("/api/v1/m/{m}/students/{}", sids::STUDENT_AMINE), &admin, None).await.status, StatusCode::NOT_FOUND);
    let own = site.api(Method::GET, &format!("/api/v1/m/{m}/students/{}", sids::STUDENT_NOUR_FIRST), &admin, None).await;
    assert_eq!(own.status, StatusCode::OK);
    let detail = own.json();
    assert_eq!(detail["permissions"]["can_view_contacts"], false);
    for g in detail["guardians"].as_array().unwrap() {
        assert!(g.get("contact").is_none(), "the key is absent, never null: {g}");
    }
    assert!(!own.body.contains("\"phone") && !own.body.contains("+33") && !own.body.contains("+213"), "no number anywhere in the JSON");
    // And the number step is refused over the API too.
    let with_number = json!({"name_ar": "تلميذ", "sex": "male", "date_of_birth": "2015-01-01", "status": "enrolled",
        "guardians": [{"new_guardian": {"name_ar": "ولية", "phone": "06 12 34 56 99"}, "link": {"relationship": "mother"}}]});
    let before = site.count("students").await;
    let refused = site.api(Method::POST, &format!("/api/v1/m/{m}/students"), &admin, Some(with_number)).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(site.count("students").await, before);
    // A cookie never authenticates the API and a missing token is 401.
    let none = site.api(Method::GET, &format!("/api/v1/m/{m}/students/{}", sids::STUDENT_NOUR_FIRST), "not-a-token", None).await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);
}

// ---------------------------------------------------------------------------------------------
// 049 insurance status

// 056: the chosen columns.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_column_choice_is_kept_per_list_and_adds_nothing_a_role_may_not_see() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let headings = |body: &str| body.split("<thead").nth(1).unwrap().split("</thead>").next().unwrap().matches("scope=\"col\"").count();
    let usual = site.get(SIDR_DIRECTOR, &director).await;
    assert!(usual.body.contains("dv-cbtn") && !usual.body.contains("data-on=\"true\""));

    let fields = [("list", "students"), ("back", SIDR_DIRECTOR), ("known", "group"), ("known", "insurance"), ("rec", "group"), ("col", "insurance")];
    let saved = site.form(&format!("{SIDR_DIRECTOR}/columns"), &director, &fields).await;
    assert_eq!((saved.status, saved.header("location")), (StatusCode::SEE_OTHER, SIDR_DIRECTOR.to_string()));
    let set = saved.header("set-cookie");
    assert!(set.contains(&format!("Path={SIDR_DIRECTOR};")) && set.contains("HttpOnly"), "{set}");
    let choice = set.split(';').next().unwrap();
    let chosen = site.get(SIDR_DIRECTOR, &format!("{director}; {choice}")).await;
    // Group off and insurance on: as many headings, and the button says the list is not the usual one.
    assert_eq!(headings(&chosen.body), headings(&usual.body));
    assert!(chosen.body.contains("sort=insurance") && !chosen.body.contains("sort=group") && chosen.body.contains("data-on=\"true\""));

    // Another address is never the way back.
    let away = site.form(&format!("{SIDR_DIRECTOR}/columns"), &director, &[("list", "students"), ("back", "https://example.org/"), ("known", "group"), ("rec", "group")]).await;
    assert_eq!(away.header("location"), SIDR_DIRECTOR);

    // A teacher naming insurance still gets no such column.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = "/s/sidr/teacher/students";
    let forged = choice.replace(&ids::MEMBERSHIP_SIDR_DIRECTOR.simple().to_string(), &ids::MEMBERSHIP_SIDR_AMINA_TEACHER.simple().to_string()).replace("_director=", "_teacher=");
    assert!(!site.get(page, &format!("{teacher}; {forged}")).await.body.contains("sort=insurance"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_marks_filters_and_alone_sees_insurance() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let salma = sids::STUDENT_SALMA.to_string();
    let list = site.get(SIDR_DIRECTOR, &director).await;
    assert!(list.body.contains(r#"dir="rtl""#) && list.body.contains("غير مؤمَّن") && list.body.contains("تعيين كمؤمَّن"));
    assert_eq!(site.get(&format!("{SIDR_DIRECTOR}?insurance=insured"), &director).await.body.matches(&salma).count(), 0);

    let marked = site.form(&format!("{SIDR_DIRECTOR}/insurance?insured=true"), &director, &[("id", salma.as_str())]).await;
    assert_eq!(marked.status, StatusCode::SEE_OTHER);
    assert!(marked.header("location").contains("marked=1"), "{}", marked.header("location"));
    assert!(site.get(&format!("{SIDR_DIRECTOR}?insurance=insured"), &director).await.body.contains(&salma));
    // `all` follows the list's filter: everyone not yet insured, so Salma is not counted twice.
    let all = site.form(&format!("{SIDR_DIRECTOR}/insurance?insured=true"), &director, &[("all", "1"), ("insurance", "not-insured")]).await;
    assert!(!all.header("location").contains("marked=0"), "{}", all.header("location"));

    // Neither ids nor `all` marks nobody.
    let none = site.form(&format!("{SIDR_DIRECTOR}/insurance?insured=false"), &director, &[]).await;
    assert!(none.header("location").contains("marked=0"), "{}", none.header("location"));

    // People: the column took the place of form of address.
    let people = site.get("/s/sidr/director/admin/people?show=all", &director).await;
    assert!(people.body.contains("التأمين") && !people.body.contains("<th scope=\"col\">صيغة المخاطبة"));
    // 056 FR-020: the birth date is on by default, the access status is off until chosen.
    let ticked = |key: &str| {
        let tag = people.body.split(&format!(r#"name="col" value="{key}""#)).nth(1).expect(key);
        tag.split('>').next().unwrap().contains(" checked")
    };
    assert!(ticked("birth") && !ticked("access"));
    // Saving the choice is answered on every list that has the picker, not "page not found".
    for path in ["students", "office/staff", "admin/employees", "admin/people"] {
        let saved = site.form(&format!("/s/sidr/director/{path}/columns"), &director, &[("list", "people"), ("known", "access"), ("col", "access")]).await;
        assert_eq!(saved.status, 303, "{path}");
    }
    let staff = site.get("/s/sidr/director/office/staff", &director).await;
    assert!(staff.body.contains("التأمين"));
    assert!(site.get(&format!("{SIDR_DIRECTOR}/{salma}/edit"), &director).await.body.contains(r#"data-testid="insurance""#));
    assert!(!site.get(&format!("{SIDR_DIRECTOR}/{salma}"), &director).await.body.contains(r#"data-testid="insurance""#));

    // A teacher sees nothing of it and cannot mark.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = site.get("/s/sidr/teacher/students", &teacher).await;
    assert!(!page.body.contains("مؤمَّن") && !page.body.contains("التأمين"));
    let refused = site.form("/s/sidr/teacher/students/insurance?insured=false", &teacher, &[("one", salma.as_str())]).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);

    // The teacher's filter is ignored: the same rows with it and without.
    let count = |body: &str| body.matches("<tr").count();
    assert_eq!(count(&site.get("/s/sidr/teacher/students?insurance=insured", &teacher).await.body), count(&page.body));

    // Staff: `all` under the filter, and the mark shows under it.
    let before = site.count("insurance_marks").await;
    let marked = site.form("/s/sidr/director/office/staff/insurance?insured=true", &director, &[("all", "1")]).await;
    assert_eq!(marked.status, StatusCode::SEE_OTHER, "{}", marked.body);
    assert!(site.count("insurance_marks").await > before);
    assert_eq!(count(&site.get("/s/sidr/director/office/staff?insurance=not-insured", &director).await.body), 0);


    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let api = format!("/api/v1/m/{}/students", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let changed = site.api(Method::POST, &format!("{api}/insurance"), &token, Some(json!({"insured": false, "ids": [salma]}))).await;
    assert_eq!((changed.status, changed.json()["changed"].clone()), (StatusCode::OK, json!(1)), "{}", changed.body);
    let rows = site.api(Method::GET, &format!("{api}?insurance=not-insured"), &token, None).await.json();
    assert!(rows["items"].as_array().unwrap().iter().all(|i| i["insured"] == false) && rows["items"].to_string().contains(&salma));
}

// ---------------------------------------------------------------------------------------------
// A group at enrolment, the existing parent, and what a refused form keeps (FR-024, FR-025)

async fn groups_of(site: &Site, student: Uuid) -> Vec<Uuid> {
    let rows = site.db.owner.query("SELECT group_id FROM group_enrolments WHERE student_id = $1 AND ends_on IS NULL", &[&student]).await.unwrap();
    rows.iter().map(|r| r.get(0)).collect()
}

/// A Sidr group of `capacity` places, empty.
async fn small_group(site: &Site, label: &str, capacity: i32) -> Uuid {
    let id = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO groups (id, school_id, programme_id, academic_year_id, active_from, active_until, label, capacity, created_by) \
             SELECT $1, g.school_id, g.programme_id, g.academic_year_id, g.active_from, g.active_until, $2, $3, $4 FROM groups g WHERE g.school_id = $5 LIMIT 1",
            &[&id, &label, &capacity, &ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pupil_is_enrolled_into_a_group_and_a_refused_group_saves_nothing() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let group = small_group(&site, "مجموعة المكان الواحد", 1).await;
    let id = group.to_string();
    let form = site.get(&format!("{SIDR_DIRECTOR}/new"), &director).await;
    assert!(form.body.contains("المجموعة (اختياري)") && form.body.contains("بلا مجموعة لن يظهر في أي كشف حضور."));
    assert!(form.body.contains("مجموعة المكان الواحد · 0/1") && !form.body.contains("مجموعة المكان الواحد · 0/1 · ممتلئة"));
    // Only the first guardian is open.
    assert!(form.body.contains(r#"<details class="disclosure-card" data-testid="guardian-1">"#) && form.body.contains("إضافة وليّ أمر ثانٍ"));
    let mut fields = child("تلميذ المجموعة", "2014-03-03", "أم المجموعة");
    fields.push(("group_id", &id));
    let first = site.form(SIDR_DIRECTOR, &director, &fields).await;
    assert_eq!(first.status, StatusCode::SEE_OTHER, "{}", first.body);
    assert_eq!(groups_of(&site, first.student()).await, [group]);

    // Full now: the choice says so, the form comes back with the reason, and nobody was half enrolled.
    let before = (site.count("students").await, site.count("guardians").await);
    let mut second = child("تلميذ ثانٍ", "2014-03-04", "أم ثانية");
    second.push(("group_id", &id));
    let full = site.form(SIDR_DIRECTOR, &director, &second).await;
    assert_eq!(full.status, StatusCode::CONFLICT);
    assert!(full.body.contains("مجموعة المكان الواحد · 1/1 · ممتلئة") && full.body.contains(r#"name="capacity_override_reason""#) && full.body.contains(r#"value="أم ثانية""#));
    assert_eq!((site.count("students").await, site.count("guardians").await), before);
    second.push(("capacity_override_reason", "أخ في المجموعة"));
    let over = site.form(SIDR_DIRECTOR, &director, &second).await;
    assert_eq!(over.status, StatusCode::SEE_OTHER, "{}", over.body);

    // Over the API: 409 `capacity_exceeded`, then an archived group and another school's: 422, nothing saved.
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let url = format!("/api/v1/m/{}/students", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let body = |group: Uuid| json!({ "name_ar": "تلميذ الواجهة", "sex": "male", "date_of_birth": "2014-09-09", "status": "enrolled", "group_id": group, "guardians": [{ "new_guardian": { "name_ar": "أم الواجهة" }, "link": { "relationship": "mother" } }] });
    let before = site.count("students").await;
    let full = site.api(Method::POST, &url, &token, Some(body(group))).await;
    assert_eq!((full.status, full.json()["code"].as_str(), full.json()["can_override"].as_bool()), (StatusCode::CONFLICT, Some("capacity_exceeded"), Some(true)));
    let archived = small_group(&site, "مجموعة مؤرشفة", 9).await;
    site.db.owner.execute("UPDATE groups SET archived_at = now() WHERE id = $1", &[&archived]).await.unwrap();
    for refused in [archived, seed::scheduling::groups::ids::NOUR_FIRST] {
        let r = site.api(Method::POST, &url, &token, Some(body(refused))).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
        assert!(r.json()["errors"]["group_id"].is_string());
    }
    assert_eq!(site.count("students").await, before);
    // The teacher and the finance officer add nobody to a group.
    for (role, membership) in [("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER), ("finance_officer", site.member("finance_officer", "money@example.test").await)] {
        let cookie = site.cookie_for(membership).await;
        let r = site.form(&format!("/s/sidr/{role}/students/groups"), &cookie, &[("student_ids", &sids::STUDENT_AMINE.to_string()), ("group_id", &id)]).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{role}");
        let token = site.token_for(membership).await;
        let r = site.api(Method::POST, &format!("/api/v1/m/{membership}/students/groups"), &token, Some(json!({ "group_id": group, "student_ids": [sids::STUDENT_AMINE] }))).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{role}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_number_conflict_offers_to_link_the_existing_mother_and_one_button_does_it() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // The suggestion says who it is: the children, never a number.
    let hint = site.get_fragment(&format!("{SIDR_DIRECTOR}/new?g0_name_ar={}", enc("فاطمة بن علي")), &director).await;
    assert!(hint.body.contains("موجود في المدرسة") && hint.body.contains("الأبناء: ") && hint.body.contains("أمين بن علي") && !hint.body.contains("0555"), "{}", hint.body);

    let guardians = site.count("guardians").await;
    let mut fields = child("أخت أمين", "2019-02-02", "فاطمه بنعلي");
    fields.push(("g0_phone", "0555 11 22 33"));
    fields.push(("g0_email", "typed@example.test"));
    let asked = site.form(SIDR_DIRECTOR, &director, &fields).await;
    assert_eq!(asked.status, StatusCode::CONFLICT);
    let link = format!("0:{}", sids::GUARDIAN_FATIMA);
    assert!(asked.body.contains("هي نفس الشخص، اربطها") && asked.body.contains(&format!(r#"name="link_guardian" value="{link}""#)) && asked.body.contains("أمين بن علي"));
    assert!(asked.body.contains(r#"name="confirm_phone""#), "the confirmation of a truly shared number stays");
    fields.push(("link_guardian", &link));
    let done = site.form(SIDR_DIRECTOR, &director, &fields).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert_eq!(site.count("guardians").await, guardians, "one guardian, one more child");
    let linked: Uuid = site.db.owner.query_one("SELECT guardian_id FROM guardian_links WHERE student_id = $1", &[&done.student()]).await.unwrap().get(0);
    assert_eq!(linked, sids::GUARDIAN_FATIMA);
    let typed: i64 = site.db.owner.query_one("SELECT count(*) FROM persons WHERE email = 'typed@example.test'", &[]).await.unwrap().get(0);
    assert_eq!(typed, 0);
    // The API names the section and the children, so the phones can offer the same.
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let body = json!({ "name_ar": "طفل آخر", "sex": "male", "date_of_birth": "2015-02-02", "status": "enrolled", "guardians": [{ "new_guardian": { "name_ar": "فاطمة", "phone": "0555112233" }, "link": { "relationship": "mother" } }] });
    let conflict = site.api(Method::POST, &format!("/api/v1/m/{}/students", ids::MEMBERSHIP_SIDR_DIRECTOR), &token, Some(body)).await.json();
    assert_eq!((conflict["matches"][0]["guardian_index"].as_i64(), conflict["matches"][0]["guardian"]["children_names"].as_array().map(Vec::len)), (Some(0), Some(3)), "{conflict}");
}
