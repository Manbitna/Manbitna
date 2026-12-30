//! 044 stage 2 on the web (T027 to T031): the pages a Spotlight row opens with a typed value, against the
//! real router, templates and migrations. Opening them writes nothing. Skips without `DATABASE_URL_OWNER`
//! unless `MANBITNA_REQUIRE_DB=1`. Fictional data only.

#![cfg(not(feature = "demo"))]

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::attendance::Who;
use access_tests::seed::ids;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use i18n::{Lang, Translator};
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

struct Site {
    app: Router,
    db: Arc<TestDb>,
    sidr: access_tests::attendance::School004,
}

struct Reply {
    status: StatusCode,
    location: String,
    cache: String,
    body: String,
}

async fn site() -> Option<Site> {
    let db = access_tests::attendance::start().await?;
    let (sidr, _nour) = access_tests::attendance::seed_both_schools(&db.owner).await;
    let db = Arc::new(db);
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone()))));
    Some(Site { app, db, sidr })
}

fn ar() -> Translator {
    Translator::new(Lang::Ar, arabic::DigitSystem::Latn)
}

impl Site {
    async fn request(&self, method: Method, membership: Uuid, uri: &str, form: Option<String>) -> Reply {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at)
                 SELECT app.uuid_v7(), account_id, $2, 'web', now() + interval '1 day' FROM memberships WHERE id = $1",
                &[&membership, &token.hash().as_slice()],
            )
            .await
            .unwrap();
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header("cookie", format!("__Host-mb_session={}", token.encode()))
            .header("sec-fetch-site", "same-origin");
        if form.is_some() {
            req = req.header("content-type", "application/x-www-form-urlencoded");
        }
        let res = self.app.clone().oneshot(req.body(form.map_or_else(Body::empty, Body::from)).unwrap()).await.unwrap();
        let header = |n: &str| res.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
        let (status, location, cache) = (res.status(), header("location"), header("cache-control"));
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Reply { status, location, cache, body: String::from_utf8_lossy(&bytes).into_owned() }
    }

    async fn get(&self, m: Uuid, uri: &str) -> Reply {
        self.request(Method::GET, m, uri, None).await
    }

    async fn post(&self, m: Uuid, uri: &str, form: &str) -> Reply {
        self.request(Method::POST, m, uri, Some(form.to_owned())).await
    }

    async fn count(&self, table: &str) -> i64 {
        self.db.owner.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_register_highlights_the_pupil_and_records_nothing() {
    // T027, FR-014, FR-018: the pupil's row is marked and «غائب» suggested; opening saves no mark, on an
    // open register as on a submitted one.
    let Some(site) = site().await else { return };
    let tr = ar();
    let (session, student) = (site.sidr.rows.session, site.sidr.rows.student);
    let before = (site.count("attendance_marks").await, site.count("registers").await);

    let page = site.get(Who::Morning.membership(), &format!("/s/sidr/teacher/sessions/{session}/register?student={student}&mark=absent")).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(&format!(r#"data-student-id="{student}" data-suggested="absent""#)), "the row is marked");
    assert!(page.body.contains(&tr.t("spotlight-register-suggest-hint")), "the suggestion is announced, nothing is recorded yet");
    assert!(page.body.contains(r#"data-status="absent" data-suggested"#), "«غائب» is the suggested mark");

    // Another pupil's id or another mark highlights nothing.
    let other = site.get(Who::Morning.membership(), &format!("/s/sidr/teacher/sessions/{session}/register?student={}&mark=absent", Uuid::nil())).await;
    assert!(!other.body.contains("data-suggested"));
    let late = site.get(Who::Morning.membership(), &format!("/s/sidr/teacher/sessions/{session}/register?student={student}&mark=late")).await;
    assert!(!late.body.contains("data-suggested"));

    // The office's view of yesterday's taught session (read-only or submitted): highlighted, never written.
    let taught = site.sidr.rows.taught_session;
    let office = site.get(Who::Director.membership(), &format!("/s/sidr/director/sessions/{taught}/register?student={student}&mark=absent")).await;
    assert_eq!(office.status, StatusCode::OK, "{}", office.body);
    assert!(office.body.contains("data-suggested"), "the office view marks the row too");

    assert_eq!((site.count("attendance_marks").await, site.count("registers").await), before, "opening writes nothing");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dated_destinations_open_on_the_typed_day() {
    // T028, FR-013: a timetable opens on the week holding the date with that day selected, the absence
    // form with the teacher and the day.
    let Some(site) = site().await else { return };
    let director = Who::Director.membership();
    let student = site.sidr.rows.student;
    // 2026-12-23 is a Wednesday, day 3 from Monday.
    let dated = site.get(director, &format!("/s/sidr/director/students/{student}/timetable?date=2026-12-23")).await;
    let explicit = site.get(director, &format!("/s/sidr/director/students/{student}/timetable?week=2026-12-23&day=3")).await;
    assert_eq!(dated.status, StatusCode::OK, "{}", dated.body);
    let unnonced = |body: &str| body.split("nonce=\"").map(|part| part.split_once('"').map_or(part, |(_, rest)| rest)).collect::<String>();
    assert_eq!(unnonced(&dated.body), unnonced(&explicit.body), "?date= is the same page as its week and day");

    let staff = site.sidr.rows.staff;
    // The whole of the typed day: its midnight to the next (004 FR-041).
    let form = site.get(director, &format!("/s/sidr/director/cover/absences/new?staff={staff}&date=2026-12-23")).await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body);
    assert!(form.body.contains(&format!(r#"value="{staff}" selected"#)), "the teacher is chosen");
    assert!(form.body.contains(r#"name="starts_at" type="date" value="2026-12-23""#) && form.body.contains(r#"name="ends_at" type="date" value="2026-12-24""#));
    assert!(form.body.contains(r#"name="starts_at_time" value="00:00""#), "the whole day until the person says otherwise");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_payment_form_opens_with_the_amount_and_is_not_stored() {
    // T029, FR-016, FR-020: the amount is filled and spread, the page is never cached, and the form sends once.
    let Some(site) = site().await else { return };
    let payer: Uuid = site
        .db
        .owner
        .query_one("SELECT guardian_id FROM guardian_links WHERE student_id = $1 LIMIT 1", &[&site.sidr.rows.student])
        .await
        .unwrap()
        .get(0);
    let before = site.count("payments").await;
    let page = site.get(Who::Director.membership(), &format!("/s/sidr/director/finance/tuition/payers/{payer}/payments/new?amount=5000&request={}", Uuid::from_u128(5))).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(r#"name="amount""#) && page.body.contains(r#"value="5000""#), "the typed amount");
    assert!(page.body.contains("data-once"), "a second press waits for the first answer");
    assert!(page.cache.contains("no-store"), "an amount is never cached: {}", page.cache);
    assert_eq!(site.count("payments").await, before, "opening records nothing");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_composer_opens_without_a_draft_and_the_first_save_makes_one() {
    // T030, FR-017, FR-018: groups and recipient type prefilled, nothing saved on open; saving twice with
    // the same command makes one draft.
    let Some(site) = site().await else { return };
    let director = Who::Director.membership();
    let group = site.sidr.rows.group;
    let before = site.count("inbox_drafts").await;

    let page = site.get(director, &format!("/s/sidr/director/inbox/compose?groups={group}&recipients=students")).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(r#"dir="rtl""#));
    assert!(page.body.contains(&format!(r#"name="group" value="{group}" checked"#)), "the group is selected");
    assert!(page.body.contains(r#"<option value="students" selected>"#), "and the recipient type");
    assert!(page.body.contains(r#"action="/s/sidr/director/inbox/compose""#) && page.body.contains(r#"data-key="""#), "no draft, no autosave");
    assert_eq!(site.count("inbox_drafts").await, before, "opening saves nothing");

    let pupil = site.sidr.rows.student;
    let one = site.get(director, &format!("/s/sidr/director/inbox/compose?student={pupil}&recipients=guardians")).await;
    assert!(one.body.contains(&format!(r#"name="pupil" value="{pupil}" checked"#)), "a pupil's message selects the pupil");
    assert!(one.body.contains(r#"<option value="pupils" selected>"#));

    let command = access_tests::new_id();
    let form = format!("command={command}&revision=0&body=%D8%A5%D8%B9%D9%84%D8%A7%D9%86&mode=groups&group={group}&group_recipients=students&intent=save");
    let first = site.post(director, "/s/sidr/director/inbox/compose", &form).await;
    assert_eq!(first.status, StatusCode::SEE_OTHER, "{}", first.body);
    assert!(first.location.contains("/s/sidr/director/inbox/drafts/"), "{}", first.location);
    let again = site.post(director, "/s/sidr/director/inbox/compose", &form).await;
    assert_eq!(again.location, first.location, "the same save opens the same draft");
    assert_eq!(site.count("inbox_drafts").await, before + 1, "one draft");

    // A guardian cannot compose.
    let guardian = site.get(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "/s/sidr/guardian/inbox/compose").await;
    assert_ne!(guardian.status, StatusCode::OK);
}

/// 044 FR-011: the web shows receipts, so it keeps their task.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_web_search_keeps_the_receipts_task() {
    let Some(site) = site().await else { return };
    let sidr = access_tests::seed::ids::SIDR;
    let director = access_tests::seed::ids::MEMBERSHIP_SIDR_DIRECTOR;
    let finance = access_tests::tuition::member(&site.db.owner, sidr, director, "finance_officer", &["tuition"]).await;
    let page = site.get(finance, "/s/sidr/finance_officer/search").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(&ar().t("spotlight-task-receipts")), "{}", page.body);
}

/// 061 FR-051: the office finds the paper actions; finance, which may not use them, does not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_finds_the_paper_actions() {
    let Some(site) = site().await else { return };
    let sidr = access_tests::seed::ids::SIDR;
    let director = access_tests::seed::ids::MEMBERSHIP_SIDR_DIRECTOR;
    let page = site.get(director, "/s/sidr/director/search?q=print").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("/s/sidr/director/office/sheets#print"), "{}", page.body);
    let finance = access_tests::tuition::member(&site.db.owner, sidr, director, "finance_officer", &["tuition"]).await;
    let page = site.get(finance, "/s/sidr/finance_officer/search?q=print").await;
    assert!(!page.body.contains("office/sheets"), "{}", page.body);
}
