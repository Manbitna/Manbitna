//! User stories 4 and 5 of feature 002 over HTTP, against the real router, templates and migrations
//! (T088 to T092 and T105 to T108, with the access suites; quickstart V13 to V16 and V18): the
//! guardians tab with its change, end and reorder, the guardian record with the number and the desk
//! verification, the history tab, the status dialogs, the archive and the return, the Groups tab
//! through the port of feature 003, the duplicates page and the API of all of it.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use access_tests::reach::{clear_fixture_reach, give_reach};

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

// ---------------------------------------------------------------------------------------------
// Helpers of these stories

const DIRECTOR: &str = "/s/sidr/director";

async fn today(site: &Site) -> chrono::NaiveDate {
    site.db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0)
}

fn iso(date: chrono::NaiveDate, days: i64) -> String {
    (date + chrono::Duration::days(days)).to_string()
}

/// An administrator of Sidr who reads Arabic and holds no grant (Yusuf reads French).
async fn plain_admin(site: &Site) -> Uuid {
    site.member("administrator", "plain.admin@example.test").await
}

fn record(student: Uuid) -> String {
    format!("{DIRECTOR}/students/{student}")
}

fn api(m: Uuid, path: &str) -> String {
    format!("/api/v1/m/{m}{path}")
}

async fn periods(site: &Site, guardian: Uuid, student: Uuid) -> i64 {
    site.db.owner.query_one("SELECT count(*) FROM guardian_links WHERE guardian_id = $1 AND student_id = $2", &[&guardian, &student]).await.unwrap().get(0)
}

// ---------------------------------------------------------------------------------------------
// User story 4: the guardians tab, the change and end of a link, the order

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_guardians_tab_offers_change_end_and_order_and_a_scheduled_change_shows_its_effect_line() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let tab = site.get(&format!("{}?tab=guardians", record(sids::STUDENT_AMINE)), &director).await;
    assert_eq!(tab.status, StatusCode::OK);
    // A dialog to change and one to end per guardian, up and down buttons, and the guardian's record.
    assert_eq!(tab.body.matches(r#"data-testid="link-change-dialog""#).count(), 2);
    assert_eq!(tab.body.matches(r#"data-testid="link-end-dialog""#).count(), 2);
    assert!(tab.body.contains(r#"data-testid="move-down""#) && tab.body.contains(r#"data-testid="move-up""#));
    assert!(tab.body.contains(&format!("/s/sidr/director/guardians/{}", sids::GUARDIAN_FATIMA)));
    assert!(tab.body.contains(r#"command="show-modal""#), "the buttons open the dialogs");
    // The reason box is gated by the same script as every dialog.
    assert!(tab.body.contains("data-reason") && tab.body.contains("data-confirm"));
    // Ids are unique per guardian: the dialogs of two guardians never share one.
    let first = format!("lc-{}-reason", sids::GUARDIAN_FATIMA.simple());
    let second = format!("lc-{}-reason", sids::GUARDIAN_KARIM.simple());
    assert!(tab.body.contains(&first) && tab.body.contains(&second));

    // V14: from next term the mother is the payer and the father is not.
    let on = today(&site).await;
    let from = iso(on, 30);
    let change = |guardian: Uuid, payer: bool, reason: &'static str, date: String| {
        let director = director.clone();
        let site = &site;
        async move {
            let mut f = vec![("relationship", "".to_string()), ("effective_on", date), ("reason", reason.to_string())];
            f.push(("attendance", "1".to_string()));
            if payer {
                f.push(("payer", "1".to_string()));
            }
            let fields: Vec<(&str, &str)> = f.iter().map(|(k, v)| (*k, v.as_str())).collect();
            site.form(&format!("{}/guardians/{guardian}/change", record(sids::STUDENT_AMINE)), &director, &fields).await
        }
    };
    // كريم: attendance off today; the dialog posts the whole state, so keep it off by leaving the box out.
    // He is the only payer: the form comes back asking who pays next (FR-028), with the mother and «لا
    // دافع حاليًا», and one answer moves the flag in one step.
    let url = format!("{}/guardians/{}/change", record(sids::STUDENT_AMINE), sids::GUARDIAN_KARIM);
    let fields = [("relationship", "father"), ("effective_on", from.as_str()), ("reason", "الأب لم يعد الدافع")];
    let asked = site.form(&url, &director, &fields).await;
    assert_eq!(asked.status, StatusCode::CONFLICT, "{}", asked.body);
    assert!(asked.body.contains(r#"name="new_payer""#) && asked.body.contains("لن يبقى دافع لهذا الطالب"));
    assert!(asked.body.contains(&format!(r#"<option value="{}""#, sids::GUARDIAN_FATIMA)) && asked.body.contains("لا دافع حاليًا"));
    let mother = sids::GUARDIAN_FATIMA.to_string();
    let karim = site.form(&url, &director, &[&fields[..], &[("new_payer", mother.as_str())]].concat()).await;
    assert_eq!(karim.status, StatusCode::SEE_OTHER, "{}", karim.body);
    assert!(karim.header("location").contains("notice=links-changed-scheduled"));

    let tab = site.get(&format!("{}?tab=guardians", record(sids::STUDENT_AMINE)), &director).await;
    assert!(tab.body.contains(r#"data-testid="scheduled-change""#));
    assert!(tab.body.contains("الأم دافعة"), "the effect line says what changes: {}", tab.body);
    assert!(tab.body.contains("الأب غير دافع"));
    assert!(tab.body.contains("من "), "from a date");
    // The banner of the redirect.
    let banner = site.get(karim.header("location").as_str(), &director).await;
    assert!(banner.body.contains("تمت جدولة التعديل"));
    // Nothing changed today: the father is still the payer and the record still lists both.
    assert_eq!(tab.body.matches(r#"class="guardian-row""#).count(), 2);

    // A past date is refused with its own message, and writes nothing.
    let before = periods(&site, sids::GUARDIAN_FATIMA, sids::STUDENT_AMINE).await;
    let yesterday = iso(on, -1);
    let past = change(sids::GUARDIAN_FATIMA, false, "تاريخ ماضٍ", yesterday).await;
    assert_eq!(past.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(past.body.contains("لا يمكن تغيير ما مضى") || past.body.contains("اليوم أو"), "{}", past.body);
    assert_eq!(periods(&site, sids::GUARDIAN_FATIMA, sids::STUDENT_AMINE).await, before);
    // A reason that is too short, and nothing to change.
    let short = change(sids::GUARDIAN_FATIMA, true, "ab", iso(on, 31)).await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY);
    let none = site
        .form(
            &format!("{}/guardians/{}/change", record(sids::STUDENT_AMINE), sids::GUARDIAN_KARIM),
            &director,
            &[("relationship", "father"), ("payer", "1"), ("effective_on", &iso(on, 0)), ("reason", "بلا تغيير"), ("attendance", "")],
        )
        .await;
    assert!([StatusCode::UNPROCESSABLE_ENTITY, StatusCode::SEE_OTHER].contains(&none.status));
    // The no-JavaScript pages exist.
    for page in ["change", "end"] {
        let r = site.get(&format!("{}/guardians/{}/{page}", record(sids::STUDENT_AMINE), sids::GUARDIAN_KARIM), &director).await;
        assert_eq!(r.status, StatusCode::OK, "{page}");
        assert!(r.body.contains(r#"name="reason""#) && r.body.contains(r#"name="effective_on""#) || r.body.contains(r#"name="ends_on""#));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reordering_ending_and_the_last_guardian_warning_work_through_the_pages() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let amine = record(sids::STUDENT_AMINE);

    // The guarded reorder compares the exact link snapshot before saving.
    let tab = site.get(&format!("{amine}?tab=guardians"), &director).await;
    assert!(tab.body.contains("data-guardian-order"));
    let links = site.db.owner.query(
        "SELECT id FROM guardian_links WHERE student_id = $1 AND starts_on <= CURRENT_DATE AND (ends_on IS NULL OR ends_on > CURRENT_DATE) ORDER BY priority, starts_on, id",
        &[&sids::STUDENT_AMINE],
    ).await.unwrap();
    let expected: Vec<String> = links.iter().map(|row| row.get::<_, uuid::Uuid>(0).to_string()).collect();
    assert_eq!(expected.len(), 2);
    let karim = sids::GUARDIAN_KARIM.to_string();
    let fatima = sids::GUARDIAN_FATIMA.to_string();
    let fields = [("guardian_id", karim.as_str()), ("guardian_id", fatima.as_str()),
        ("expected_link_id", expected[0].as_str()), ("expected_link_id", expected[1].as_str()), ("reason", "تصحيح ترتيب الاتصال")];
    let moved = site
        .form(&format!("{amine}/guardians/reorder"), &director, &fields)
        .await;
    assert_eq!(moved.status, StatusCode::SEE_OTHER, "{}", moved.body);
    let tab = site.get(&format!("{amine}?tab=guardians"), &director).await;
    let karim_at = tab.body.find(&format!(r#"id="guardian-{}""#, sids::GUARDIAN_KARIM)).unwrap();
    let fatima_at = tab.body.find(&format!(r#"id="guardian-{}""#, sids::GUARDIAN_FATIMA)).unwrap();
    assert!(karim_at < fatima_at, "the new order is on the record");
    let stale = site.form(&format!("{amine}/guardians/reorder"), &director, &fields).await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert!(stale.body.contains("الترتيب الحالي") && stale.body.contains("الترتيب الذي اقترحته"), "{}", stale.body);
    assert!(stale.body.contains("تصحيح ترتيب الاتصال"));
    let bad = site.form(&format!("{amine}/guardians/reorder"), &director, &[("guardian_id", "bad"), ("expected_link_id", expected[0].as_str()), ("reason", "تصحيح")]).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The last guardian of ليلى: a warning and a confirmation box, nothing written before it.
    let leila = record(sids::STUDENT_LEILA);
    let on = today(&site).await;
    let end = format!("{leila}/guardians/{}/end", sids::GUARDIAN_FATIMA);
    let before = periods(&site, sids::GUARDIAN_FATIMA, sids::STUDENT_LEILA).await;
    let asked = site.form(&end, &director, &[("ends_on", &iso(on, 0)), ("reason", "انتهت الوصاية")]).await;
    assert_eq!(asked.status, StatusCode::CONFLICT);
    assert!(asked.body.contains(r#"data-testid="last-guardian-warning""#) && asked.body.contains(r#"name="leave_without_guardian""#));
    assert!(asked.body.contains(r#"value="انتهت الوصاية""#) || asked.body.contains("انتهت الوصاية"), "what was typed is kept");
    assert_eq!(periods(&site, sids::GUARDIAN_FATIMA, sids::STUDENT_LEILA).await, before);
    let done = site.form(&end, &director, &[("ends_on", &iso(on, 0)), ("reason", "انتهت الوصاية"), ("leave_without_guardian", "1")]).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert!(done.header("location").contains("notice=links-ended"));
    // The child appears under the attention filter «بلا ولي».
    let flagged = site.get(&format!("{DIRECTOR}/students?attention=no_guardian"), &director).await;
    assert!(flagged.body.contains("ليلى سعدي"));
    // The guardian lost the child on the very next request: ليلى is gone from فاطمة's family home.
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let home = site.get("/s/sidr/guardian/", &fatima).await;
    assert!(!home.body.contains("ليلى سعدي") && home.body.contains("أمين بن علي"));

    // Only the office writes: a teacher and a guardian get 403.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let r = site.form(&format!("/s/sidr/teacher/students/{}/guardians/{}/change", sids::STUDENT_AMINE, sids::GUARDIAN_KARIM), &teacher, &[("effective_on", &iso(on, 1)), ("reason", "محاولة")]).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(site.get(&format!("/s/sidr/teacher/students/{}/guardians/{}/end", sids::STUDENT_AMINE, sids::GUARDIAN_KARIM), &teacher).await.status, StatusCode::FORBIDDEN);
}

// ---------------------------------------------------------------------------------------------
// The guardian record, the number and the desk verification

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_guardian_record_shows_children_and_the_number_only_with_the_grant() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get(&format!("{DIRECTOR}/guardians/{}", sids::GUARDIAN_FATIMA), &director).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains(r#"dir="rtl""#) && page.header("cache-control").contains("no-store"));
    assert!(page.body.contains("فاطمة بن علي"));
    assert!(page.body.contains("أمين بن علي") && page.body.contains("ليلى سعدي"), "both children, with their relationship and flags");
    assert!(page.body.contains(r#"data-testid="current-number""#) && page.body.contains(r#"data-testid="number-chip""#));
    assert!(page.body.contains("غير موثّق"));
    assert!(page.body.contains(r#"data-testid="invite-offer""#), "057: the invitation is offered or shown on the record itself");
    assert!(!page.body.contains("guardian-record-account"), "invite card removed in favour of header band");
    // The number sits in a left-to-right isolate.
    assert!(page.body.contains(r#"<bdi dir="ltr" class="student-number" data-testid="current-number">"#));

    // The administrator without contact_visibility: the guardian and the children, never a number or an email.
    let plain = plain_admin(&site).await;
    let cookie = site.cookie_for(plain).await;
    let page = site.get(&format!("/s/sidr/administrator/guardians/{}", sids::GUARDIAN_FATIMA), &cookie).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("أمين بن علي"));
    for needle in ["current-number", "number-chip", "guardian-number", "number-form", "0555", "+213", "fatima.benali@example.test", "tel:"] {
        assert!(!page.body.contains(needle), "`{needle}` is in the page without the grant");
    }
    // But the desk verification is there (identity and links), without the number tick.
    assert!(page.body.contains(r#"data-testid="guardian-verify""#) && !page.body.contains(r#"name="verify_number""#));

    // A teacher, a guardian and a stranger's id.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(site.get(&format!("/s/sidr/teacher/guardians/{}", sids::GUARDIAN_FATIMA), &teacher).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.get(&format!("{DIRECTOR}/guardians/{}", new_id()), &director).await.status, StatusCode::NOT_FOUND);
    // Another school's guardian is not found.
    assert_eq!(site.get(&format!("{DIRECTOR}/guardians/{}", sids::GUARDIAN_NOUR_SHARED_NUMBER), &director).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn changing_a_number_keeps_the_history_marks_the_new_one_unverified_and_asks_about_a_shared_one() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = format!("{DIRECTOR}/guardians/{}", sids::GUARDIAN_FATIMA);
    // Desk check first, so the change visibly resets the verification of the number.
    let verified = site.form(&format!("{page}/verify"), &director, &[("document", "family_booklet"), ("verify_number", "1")]).await;
    assert_eq!(verified.status, StatusCode::SEE_OTHER, "{}", verified.body);
    let shown = site.get(&page, &director).await;
    assert!(shown.body.contains("موثّق") && shown.body.contains("دفتر العائلة"), "who and the kind of document");
    assert!(!shown.body.contains(r#"data-testid="guardian-verify-trigger""#), "fully verified guardian hides the verify action");
    assert!(site.get(&verified.header("location"), &director).await.body.contains("تم تسجيل التحقّق"));

    // An unparseable number.
    let bad = site.form(&format!("{page}/number"), &director, &[("phone", "12"), ("reason", "رقم جديد")]).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bad.body.contains(r#"data-testid="number-form""#) && bad.body.contains(" open"), "the form stays open with the message");
    // A number another guardian holds: the confirmation box, nothing written.
    let before = site.count("contact_numbers").await;
    let shared = site.form(&format!("{page}/number"), &director, &[("phone", "0555 66 00 77"), ("reason", "رقم مشترك")]).await;
    assert_eq!(shared.status, StatusCode::CONFLICT);
    assert!(shared.body.contains(r#"name="confirm_phone""#) && shared.body.contains("حكيم بلعيد"));
    assert_eq!(site.count("contact_numbers").await, before);
    // A reason that is too short.
    let short = site.form(&format!("{page}/number"), &director, &[("phone", "0555 11 22 44"), ("reason", "x")]).await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY);
    // The change itself, and a correction the same day (an empty row).
    let changed = site.form(&format!("{page}/number"), &director, &[("phone", "0555 11 22 44"), ("reason", "رقم جديد")]).await;
    assert_eq!(changed.status, StatusCode::SEE_OTHER, "{}", changed.body);
    let corrected = site.form(&format!("{page}/number"), &director, &[("phone", "0555 11 22 55"), ("reason", "خطأ في الإدخال")]).await;
    assert_eq!(corrected.status, StatusCode::SEE_OTHER);
    let shown = site.get(&page, &director).await;
    assert!(shown.body.contains("غير موثّق"), "the new number starts unverified");
    assert!(!shown.body.contains(r#"data-testid="guardian-verify-trigger""#), "hero verify button stays hidden once identity is verified");
    assert!(shown.body.contains(r#"data-testid="guardian-verify""#), "verify sheet remains available for the unverified number");
    assert!(shown.body.contains("11 22 55") || shown.body.contains("1122 55") || shown.body.contains("0555"), "the current number");
    // The same number again changes nothing.
    let same = site.form(&format!("{page}/number"), &director, &[("phone", "0555 11 22 55"), ("reason", "لا شيء")]).await;
    assert_eq!(same.status, StatusCode::SEE_OTHER);
    assert!(same.header("location").contains("guardians-number-unchanged"));
    // Without contact_visibility: 403, and verifying the number is refused too.
    let plain = plain_admin(&site).await;
    let cookie = site.cookie_for(plain).await;
    let denied = site.form(&format!("/s/sidr/administrator/guardians/{}/number", sids::GUARDIAN_FATIMA), &cookie, &[("phone", "0555 99 99 99"), ("reason", "محاولة")]).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    // …but the identity and the links can be stamped without it.
    let stamped = site.form(&format!("/s/sidr/administrator/guardians/{}/verify", sids::GUARDIAN_AMINA), &cookie, &[("document", "id_card"), ("student_id", &sids::STUDENT_SALMA.to_string())]).await;
    assert_eq!(stamped.status, StatusCode::SEE_OTHER, "{}", stamped.body);
    let identity: bool = site.db.owner.query_one("SELECT identity_verified_at IS NOT NULL FROM guardians WHERE id = $1", &[&sids::GUARDIAN_AMINA]).await.unwrap().get(0);
    assert!(identity);
    // No field accepts a document number: an extra field is ignored and stored nowhere.
    let extra = site.form(&format!("{page}/verify"), &director, &[("document", "id_card"), ("document_number", "123456789012")]).await;
    assert_eq!(extra.status, StatusCode::SEE_OTHER);
    let dump: String = site.db.owner.query_one("SELECT string_agg(x::text, ' ') FROM (SELECT * FROM guardians UNION ALL SELECT NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL WHERE false) x", &[]).await.map(|r| r.get::<_, Option<String>>(0).unwrap_or_default()).unwrap_or_default();
    assert!(!dump.contains("123456789012"));
    // No document kind: refused.
    let none = site.form(&format!("{page}/verify"), &director, &[("document", "")]).await;
    assert_eq!(none.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_is_corrected_with_the_email_behind_the_grant() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = format!("{DIRECTOR}/guardians/{}", sids::GUARDIAN_KARIM);
    let saved = site.form(&page, &director, &[("name_ar", "كريم بن علي الجديد"), ("name_latin", "Karim Benali"), ("language", "fr"), ("email", "karim.new@example.test")]).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    let shown = site.get(&page, &director).await;
    assert!(shown.body.contains("كريم بن علي الجديد") && shown.body.contains("karim.new@example.test"));
    // The audit trail holds the email only as its domain.
    let events: Vec<String> = site.db.owner.query("SELECT changes::text FROM audit_events WHERE action = 'guardian.updated'", &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(events.len(), 1);
    assert!(events[0].contains("…@example.test") && !events[0].contains("karim.new@"), "{}", events[0]);
    // The name needs one language; an address of another person is refused; both are field messages.
    let empty = site.form(&page, &director, &[("name_ar", ""), ("name_latin", ""), ("language", "ar")]).await;
    assert_eq!(empty.status, StatusCode::UNPROCESSABLE_ENTITY);
    let taken = site.form(&page, &director, &[("name_ar", "كريم"), ("language", "ar"), ("email", "fatima.benali@example.test")]).await;
    assert_eq!(taken.status, StatusCode::CONFLICT);
    // Without the grant the email field is not on the page and an email is not accepted.
    let plain = plain_admin(&site).await;
    let cookie = site.cookie_for(plain).await;
    let r = site.form(&format!("/s/sidr/administrator/guardians/{}", sids::GUARDIAN_KARIM), &cookie, &[("name_ar", "كريم"), ("language", "ar"), ("email", "x@example.test")]).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "an email without the grant is simply not read: the name is saved");
    let page = site.get(&format!("/s/sidr/administrator/guardians/{}", sids::GUARDIAN_KARIM), &cookie).await;
    assert!(!page.body.contains(r#"name="email""#));
}

// ---------------------------------------------------------------------------------------------
// The history tab

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_history_tab_reads_in_words_newest_first_and_hides_flags_numbers_and_checks_from_a_teacher() {
    let Some(site) = site().await else { return };
    clear_fixture_reach(&site.db.owner, ids::SIDR).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let on = today(&site).await;
    // Make some history: a payer change, a number change and a desk check.
    let amine = record(sids::STUDENT_AMINE);
    site.form(&format!("{amine}/guardians/{}/change", sids::GUARDIAN_KARIM), &director, &[("relationship", "father"), ("attendance", "1"), ("effective_on", &iso(on, 10)), ("reason", "تعديل الدافع"), ("new_payer", "none")]).await;
    site.form(&format!("{DIRECTOR}/guardians/{}/number", sids::GUARDIAN_FATIMA), &director, &[("phone", "0555 11 22 44"), ("reason", "رقم جديد")]).await;
    site.form(&format!("{DIRECTOR}/guardians/{}/verify", sids::GUARDIAN_FATIMA), &director, &[("document", "id_card"), ("verify_number", "1")]).await;

    for url in [format!("{amine}/history"), format!("{amine}?tab=history")] {
        let page = site.get(&url, &director).await;
        assert_eq!(page.status, StatusCode::OK, "{url}: {}", page.body);
        assert!(page.body.contains(r#"data-testid="history-events""#) && page.body.contains(r#"data-testid="enrolment-periods""#));
        assert!(page.body.contains("تعديل الدافع"), "the reason");
        assert!(page.body.contains("بدأت فترة جديدة لارتباط") && page.body.contains("تحقّق المكتب"));
        assert!(page.body.contains("…2244") && !page.body.contains("0555 11 22 44") && !page.body.contains("+213555112244"));
        assert!(page.body.contains(r#"role="tab""#), "the tabs");
    }
    // A fragment for htmx.
    // The browser's Back after a tab change gets the whole page, not the panel alone.
    let back = Request::builder().uri(format!("{amine}?tab=history")).header("cookie", &director).header("hx-request", "true").header("hx-history-restore-request", "true");
    let back = site.send(back.body(Body::empty()).unwrap()).await;
    assert!(back.body.contains("<html") && back.body.contains(r#"id="record-panel""#), "the page on history restore");
    let fragment = site.get_fragment(&format!("{amine}?tab=history"), &director).await;
    assert!(!fragment.body.contains("<html") && fragment.body.contains("history-events"));
    // Paged by cursor.
    let api_token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let first = site.api(Method::GET, &api(m, &format!("/students/{}/history?limit=2", sids::STUDENT_AMINE)), &api_token, None).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.json()["items"].as_array().unwrap().len(), 2);
    let cursor = first.json()["next_cursor"].as_str().unwrap().to_string();
    let second = site.api(Method::GET, &api(m, &format!("/students/{}/history?limit=2&cursor={cursor}", sids::STUDENT_AMINE)), &api_token, None).await;
    assert_eq!(second.status, StatusCode::OK);
    assert_ne!(first.json()["items"][0]["occurred_at"], second.json()["items"][0]["occurred_at"]);
    let bad = site.api(Method::GET, &api(m, &format!("/students/{}/history?cursor=junk", sids::STUDENT_AMINE)), &api_token, None).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);

    // A teacher in reach: statuses and links in words, no flags, numbers or checks.
    give_reach(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &[sids::STUDENT_AMINE]).await;
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = site.get(&format!("/s/sidr/teacher/students/{}/history", sids::STUDENT_AMINE), &teacher).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("بدأت فترة جديدة لارتباط"));
    for needle in ["…2244", "تحقّق المكتب", "الدافع:", "يستلم إشعارات الحضور", "0555"] {
        assert!(!page.body.contains(needle), "a teacher's history holds `{needle}`");
    }
    // Outside reach: 403; a guardian: 403; a finance officer: 403.
    assert_eq!(site.get(&format!("/s/sidr/teacher/students/{}/history", sids::STUDENT_SALMA), &teacher).await.status, StatusCode::FORBIDDEN);
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(site.get(&format!("/s/sidr/guardian/students/{}/history", sids::STUDENT_AMINE), &fatima).await.status, StatusCode::FORBIDDEN);
}

// ---------------------------------------------------------------------------------------------
// User story 4 over the API

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_changes_ends_and_reorders_links_and_shows_the_scheduled_change() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(m).await;
    let on = today(&site).await;
    let amine = sids::STUDENT_AMINE;
    let url = |path: &str| api(m, path);

    // From next term the father no longer pays: with nobody else, the answer names what lifts it (FR-028).
    let alone = site
        .api(
            Method::POST,
            &url(&format!("/students/{amine}/guardians/{}/change", sids::GUARDIAN_KARIM)),
            &token,
            Some(serde_json::json!({ "effective_on": iso(on, 30), "reason": "الأب لم يعد الدافع", "is_payer": false })),
        )
        .await;
    assert_eq!((alone.status, alone.json()["code"].as_str().unwrap()), (StatusCode::CONFLICT, "no_payer_left"));
    assert_eq!(alone.json()["needs"], serde_json::json!(["new_payer_id", "leave_without_payer"]));
    let changed = site
        .api(
            Method::POST,
            &url(&format!("/students/{amine}/guardians/{}/change", sids::GUARDIAN_KARIM)),
            &token,
            Some(serde_json::json!({ "effective_on": iso(on, 30), "reason": "الأب لم يعد الدافع", "is_payer": false, "confirmations": { "leave_without_payer": true } })),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
    let karim = changed.json()["guardians"].as_array().unwrap().iter().find(|g| g["guardian_id"] == sids::GUARDIAN_KARIM.to_string()).unwrap().clone();
    assert_eq!(karim["flags"]["is_payer"], true, "today he is still the payer");
    assert_eq!(karim["scheduled_change"]["effective_on"], iso(on, 30));
    assert_eq!(karim["scheduled_change"]["flags"]["is_payer"], false);
    assert_eq!(karim["verification"]["verified"], false);
    // A past date, nothing to change, a bad relationship, a missing reason.
    let past = site.api(Method::POST, &url(&format!("/students/{amine}/guardians/{}/change", sids::GUARDIAN_KARIM)), &token, Some(serde_json::json!({ "effective_on": iso(on, -1), "reason": "ماضٍ", "is_payer": true }))).await;
    assert_eq!((past.status, past.json()["code"].as_str().unwrap()), (StatusCode::UNPROCESSABLE_ENTITY, "effective_date_in_past"));
    let nothing = site.api(Method::POST, &url(&format!("/students/{amine}/guardians/{}/change", sids::GUARDIAN_FATIMA)), &token, Some(serde_json::json!({ "effective_on": iso(on, 0), "reason": "بلا تغيير", "is_payer": false }))).await;
    assert_eq!((nothing.status, nothing.json()["code"].as_str().unwrap()), (StatusCode::UNPROCESSABLE_ENTITY, "nothing_to_change"));
    let invalid = site.api(Method::POST, &url(&format!("/students/{amine}/guardians/{}/change", sids::GUARDIAN_FATIMA)), &token, Some(serde_json::json!({ "effective_on": iso(on, 0), "reason": "x", "relationship": "self" }))).await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(invalid.json()["errors"]["reason"].is_string() && invalid.json()["errors"]["relationship"].is_string());
    let stranger = site.api(Method::POST, &url(&format!("/students/{}/guardians/{}/change", sids::STUDENT_LEILA, sids::GUARDIAN_KARIM)), &token, Some(serde_json::json!({ "effective_on": iso(on, 0), "reason": "ليس وليّها", "is_payer": true }))).await;
    assert_eq!(stranger.status, StatusCode::NOT_FOUND);

    // Reorder.
    let order = site
        .api(Method::POST, &url(&format!("/students/{amine}/guardians/reorder")), &token, Some(serde_json::json!({ "guardian_ids": [sids::GUARDIAN_KARIM, sids::GUARDIAN_FATIMA] })))
        .await;
    assert_eq!(order.status, StatusCode::OK, "{}", order.body);
    let names: Vec<String> = order.json()["guardians"].as_array().unwrap().iter().map(|g| g["guardian_id"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, [sids::GUARDIAN_KARIM.to_string(), sids::GUARDIAN_FATIMA.to_string()]);
    let list = site.api(Method::GET, &url(&format!("/students/{amine}/guardians")), &token, None).await.json();
    assert_eq!(list[0]["guardian_id"], sids::GUARDIAN_KARIM.to_string(), "GET …/guardians shows the new order");
    let mismatch = site.api(Method::POST, &url(&format!("/students/{amine}/guardians/reorder")), &token, Some(serde_json::json!({ "guardian_ids": [sids::GUARDIAN_KARIM] }))).await;
    assert_eq!(mismatch.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The last guardian: 409 `last_guardian` with `needs`, then the confirmation.
    let leila = sids::STUDENT_LEILA;
    let end = url(&format!("/students/{leila}/guardians/{}/end", sids::GUARDIAN_FATIMA));
    let asked = site.api(Method::POST, &end, &token, Some(serde_json::json!({ "ends_on": iso(on, 0), "reason": "انتهت الوصاية" }))).await;
    assert_eq!(asked.status, StatusCode::CONFLICT);
    assert_eq!(asked.json()["code"], "last_guardian");
    assert_eq!(asked.json()["needs"], serde_json::json!(["leave_without_guardian"]));
    let done = site
        .api(Method::POST, &end, &token, Some(serde_json::json!({ "ends_on": iso(on, 0), "reason": "انتهت الوصاية", "confirmations": { "leave_without_guardian": true } })))
        .await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    assert_eq!(done.json()["guardians"].as_array().unwrap().len(), 0);
    let flagged = site.api(Method::GET, &url("/students?attention=no_guardian"), &token, None).await.json();
    assert!(flagged["items"].as_array().unwrap().iter().any(|i| i["student_id"] == leila.to_string()));

    // A teacher and an administrator-less role are refused.
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let r = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &format!("/students/{amine}/guardians/reorder")), &teacher, Some(serde_json::json!({ "guardian_ids": [] }))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_guardian_record_number_verification_and_correction() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(m).await;
    let url = |path: &str| api(m, path);
    let fatima = sids::GUARDIAN_FATIMA;

    let detail = site.api(Method::GET, &url(&format!("/guardians/{fatima}")), &token, None).await;
    assert_eq!(detail.status, StatusCode::OK, "{}", detail.body);
    let body = detail.json();
    assert_eq!(body["children"].as_array().unwrap().len(), 2);
    assert_eq!(body["children"][0]["flags"].as_object().unwrap().len(), 3);
    assert_eq!(body["contact"]["phone_verified"], false);
    assert!(body["number_history"].as_array().unwrap().iter().all(|n| n["phone_masked"].as_str().unwrap().starts_with('…')));
    assert!(body["other_guardians_on_number"].as_array().unwrap().is_empty());

    // The number: invalid, shared (409 with needs), then changed.
    let bad = site.api(Method::POST, &url(&format!("/guardians/{fatima}/number")), &token, Some(serde_json::json!({ "phone": "12", "reason": "رقم جديد" }))).await;
    assert_eq!((bad.status, bad.json()["code"].as_str().unwrap()), (StatusCode::UNPROCESSABLE_ENTITY, "phone_invalid"));
    let shared = site.api(Method::POST, &url(&format!("/guardians/{fatima}/number")), &token, Some(serde_json::json!({ "phone": "0555 66 00 77", "reason": "مشترك" }))).await;
    assert_eq!((shared.status, shared.json()["code"].as_str().unwrap()), (StatusCode::CONFLICT, "phone_in_use"));
    assert_eq!(shared.json()["needs"], serde_json::json!(["shared_phone"]));
    let changed = site.api(Method::POST, &url(&format!("/guardians/{fatima}/number")), &token, Some(serde_json::json!({ "phone": "0555 66 00 77", "reason": "مشترك", "confirmations": { "shared_phone": true } }))).await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
    assert_eq!(changed.json()["contact"]["phone_verified"], false, "the new number is unverified");
    assert_eq!(changed.json()["other_guardians_on_number"].as_array().unwrap().len(), 2);
    assert_eq!(changed.json()["number_history"].as_array().unwrap().len(), 2);

    // The desk check, one call: identity, the number and the links.
    let verified = site.api(Method::POST, &url(&format!("/guardians/{fatima}/verify")), &token, Some(serde_json::json!({ "document": "family_booklet", "verify_number": true, "document_number": "999" }))).await;
    assert_eq!(verified.status, StatusCode::OK, "{}", verified.body);
    let v = verified.json();
    assert_eq!(v["identity_verification"]["document"], "family_booklet");
    assert_eq!(v["contact"]["phone_verified"], true);
    assert!(v["children"].as_array().unwrap().iter().all(|c| c["verification"]["verified"] == true));
    assert!(!verified.body.contains("999"), "no document number anywhere");
    let missing = site.api(Method::POST, &url(&format!("/guardians/{fatima}/verify")), &token, Some(serde_json::json!({}))).await;
    assert_eq!(missing.status, StatusCode::UNPROCESSABLE_ENTITY);

    // PATCH: name, language and the email.
    let patched = site.api(Method::PATCH, &url(&format!("/guardians/{fatima}")), &token, Some(serde_json::json!({ "name_ar": "فاطمة الزهراء بن علي", "contact_language": "fr", "email": "fatima.new@example.test" }))).await;
    assert_eq!(patched.status, StatusCode::OK, "{}", patched.body);
    assert_eq!(patched.json()["name_ar"], "فاطمة الزهراء بن علي");
    assert_eq!(patched.json()["contact"]["contact_language"], "fr");

    // The administrator without the grant: no contact key at all, 403 on the number and its stamp.
    let plain = plain_admin(&site).await;
    let t = site.token_for(plain).await;
    let g = site.api(Method::GET, &api(plain, &format!("/guardians/{fatima}")), &t, None).await.json();
    for key in ["contact", "number_history", "other_guardians_on_number", "phone_display", "phone_verified"] {
        assert!(g.get(key).is_none(), "`{key}` is present without contact_visibility");
    }
    assert_eq!(site.api(Method::POST, &api(plain, &format!("/guardians/{fatima}/number")), &t, Some(serde_json::json!({ "phone": "0555 99 99 99", "reason": "محاولة" }))).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.api(Method::POST, &api(plain, &format!("/guardians/{fatima}/verify")), &t, Some(serde_json::json!({ "document": "id_card", "verify_number": true }))).await.status, StatusCode::FORBIDDEN);
    let identity_only = site.api(Method::POST, &api(plain, &format!("/guardians/{fatima}/verify")), &t, Some(serde_json::json!({ "document": "id_card" }))).await;
    assert_eq!(identity_only.status, StatusCode::OK, "{}", identity_only.body);
    assert_eq!(site.api(Method::PATCH, &api(plain, &format!("/guardians/{fatima}")), &t, Some(serde_json::json!({ "email": "x@example.test" }))).await.status, StatusCode::FORBIDDEN);
    // A teacher is refused everywhere; an unknown or foreign id is 404.
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(site.api(Method::GET, &api(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &format!("/guardians/{fatima}")), &teacher, None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.api(Method::GET, &url(&format!("/guardians/{}", sids::GUARDIAN_NOUR_SHARED_NUMBER)), &token, None).await.status, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------------------------
// User story 5: status, archive, re-enrol, the Groups tab and the duplicates

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn withdrawing_archives_the_student_and_returning_reuses_the_record_through_the_dialogs() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let on = today(&site).await;
    let amine = record(sids::STUDENT_AMINE);
    let students_before = site.count("students").await;

    // The record offers the arrows of the diagram as dialogs; enrolled: withdraw and graduate only.
    let page = site.get(&amine, &director).await;
    assert!(page.body.contains(r#"data-testid="status-actions""#));
    assert_eq!(page.body.matches(r#"data-testid="status-dialog""#).count(), 2);
    assert!(page.body.contains(r#"data-status="withdrawn""#) && page.body.contains(r#"data-status="graduated""#) && !page.body.contains(r#"data-status="enrolled""#));
    assert!(page.body.contains("تسجيل الانسحاب") && page.body.contains("انسحاب الطالب أمين بن علي"), "gendered title: the student is a boy");
    // A teacher and a guardian have no such buttons.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    give_reach(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &[sids::STUDENT_AMINE]).await;
    assert!(!site.get(&format!("/s/sidr/teacher/students/{}", sids::STUDENT_AMINE), &teacher).await.body.contains("status-actions"));
    assert_eq!(site.form(&format!("/s/sidr/teacher/students/{}/status", sids::STUDENT_AMINE), &teacher, &[("to", "withdrawn"), ("reason", "محاولة")]).await.status, StatusCode::FORBIDDEN);

    // Refusals: a reason that is too short, a future date, an arrow the diagram lacks.
    let status = format!("{amine}/status");
    let short = site.form(&status, &director, &[("to", "withdrawn"), ("effective_on", &iso(on, 0)), ("reason", "x")]).await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(short.body.contains(r#"name="reason""#), "the page of the move, with the message");
    let future = site.form(&status, &director, &[("to", "withdrawn"), ("effective_on", &iso(on, 3)), ("reason", "غدًا")]).await;
    assert_eq!(future.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(future.body.contains("alert") || future.body.contains("banner"), "{}", future.body);
    let no_arrow = site.form(&status, &director, &[("to", "enrolled"), ("effective_on", &iso(on, 0)), ("reason", "لا سهم")]).await;
    assert_eq!(no_arrow.status, StatusCode::UNPROCESSABLE_ENTITY, "enrolled → enrolled is not in the diagram: {}", no_arrow.body);
    assert!(no_arrow.body.contains("banner") && no_arrow.body.contains(r#"name="reason""#), "the problem is shown on the form of that move");
    assert_eq!(site.get(&format!("{status}?to=enrolled"), &director).await.status, StatusCode::NOT_FOUND, "and no dialog page is offered for it");
    assert_eq!(site.form(&status, &director, &[("to", "applicant"), ("reason", "لا سهم")]).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Withdraw. The record shows «منسحب» and offers the return; the directory drops him.
    let done = site.form(&status, &director, &[("to", "withdrawn"), ("effective_on", &iso(on, 0)), ("reason", "انتقلت الأسرة")]).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert!(done.header("location").contains("notice=status-changed"));
    let page = site.get(&done.header("location"), &director).await;
    assert!(page.body.contains("تم تغيير الحالة") && page.body.contains("منسحب"));
    assert!(page.body.contains(r#"data-status="enrolled""#) && page.body.contains("إعادة تسجيل الطالب أمين بن علي"));
    let directory = site.get(&format!("{DIRECTOR}/students?q={}", enc("أمين بن علي")), &director).await;
    assert!(!directory.body.contains(&sids::STUDENT_AMINE.to_string()), "absent from the default directory");
    let archived = site.get(&format!("{DIRECTOR}/students?status=archived&q={}", enc("أمين بن علي")), &director).await;
    assert!(archived.body.contains(&sids::STUDENT_AMINE.to_string()), "present under the archived filter");
    // No add-guardian, change or end buttons on an archived record; their history stays.
    let tab = site.get(&format!("{amine}?tab=guardians"), &director).await;
    assert!(!tab.body.contains("link-change-dialog") && !tab.body.contains("link-end-dialog"), "no change or end on an archived record");
    assert!(tab.body.contains(r#"class="guardian-row""#), "the guardians stay listed");
    // His mother still reads his record from the family app, with the status «منسحب».
    let fatima = site.cookie_for(sids::MEMBERSHIP_SIDR_FATIMA).await;
    let home = site.get("/s/sidr/guardian/", &fatima).await;
    assert!(home.body.contains("أمين بن علي") && home.body.contains("غير مسجّل"), "{}", home.body);

    // The search before adding finds the archived student and offers «إعادة تسجيل».
    let search = site.get_fragment(&format!("{DIRECTOR}/students/new?q={}", enc("أمين بن علي")), &director).await;
    assert!(search.body.contains("إعادة تسجيل الطالب"), "{}", search.body);
    assert!(search.body.contains(&format!("{}/status?to=enrolled", amine)));
    // The link opens the page of the move, and the return reuses the record.
    let form = site.get(&format!("{amine}/status?to=enrolled"), &director).await;
    assert_eq!(form.status, StatusCode::OK);
    assert!(form.body.contains(r#"name="to" value="enrolled""#));
    let back = site.form(&status, &director, &[("to", "enrolled"), ("effective_on", &iso(on, 0)), ("reason", "عاد إلى المدرسة")]).await;
    assert_eq!(back.status, StatusCode::SEE_OTHER, "{}", back.body);
    let history = site.get(&format!("{amine}/history"), &director).await;
    assert!(history.body.matches("data-testid=\"enrolment-period\"").count() == 2, "two stays on one record: {}", history.body);
    assert_eq!(site.count("students").await, students_before, "the same record: no new students row");
    // The fragment of an htmx status change: the header and, out of band, the guardians panel.
    let hx = site
        .send(
            Request::builder()
                .method(Method::POST)
                .uri(&status)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .header("cookie", &director)
                .header("hx-request", "true")
                .body(Body::from(format!("to=graduated&effective_on={}&reason={}", iso(on, 0), enc("أتمّ المرحلة"))))
                .unwrap(),
        )
        .await;
    assert_eq!(hx.status, StatusCode::OK, "{}", hx.body);
    assert!(hx.body.contains(r#"id="record-header""#) && hx.body.contains(r#"hx-swap-oob="true""#) && !hx.body.contains("<html"));
    assert!(hx.body.contains("متخرّج"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_groups_tab_lists_every_membership_through_the_port_with_003s_transfer() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // أمين is in groups in the fixtures; the tab reads them through the port.
    let memberships: i64 = site.db.owner.query_one("SELECT count(*) FROM group_enrolments WHERE student_id = $1", &[&sids::STUDENT_AMINE]).await.unwrap().get(0);
    assert!(memberships >= 1);
    let page = site.get(&format!("{}?tab=groups", record(sids::STUDENT_AMINE)), &director).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.body.matches(r#"data-testid="student-group-row""#).count() as i64, memberships);
    assert!(page.body.contains(r#"data-testid="transfer-link""#) && page.body.contains("/office/enrolments/transfer?student="), "003's transfer");
    assert!(page.body.contains(r#"data-testid="groups-full-link""#));
    // An archived student has no transfer action.
    let huda = site.get(&format!("{}?tab=groups", record(sids::STUDENT_HUDA)), &director).await;
    assert_eq!(huda.status, StatusCode::OK);
    assert!(!huda.body.contains(r#"data-testid="transfer-link""#));
    // The fragment, and the API's groups.
    assert!(site.get_fragment(&format!("{}?tab=groups", record(sids::STUDENT_AMINE)), &director).await.body.contains("student-groups"));
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(m).await;
    let detail = site.api(Method::GET, &api(m, &format!("/students/{}", sids::STUDENT_AMINE)), &token, None).await.json();
    assert_eq!(detail["groups"].as_array().unwrap().len() as i64, memberships);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_changes_status_and_the_duplicates_page_and_api_review_pairs() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(m).await;
    let on = today(&site).await;
    let url = |path: &str| api(m, path);

    // Status over the API.
    let amine = sids::STUDENT_AMINE;
    let invalid = site.api(Method::POST, &url(&format!("/students/{amine}/status")), &token, Some(serde_json::json!({ "to": "enrolled", "effective_on": iso(on, 0), "reason": "لا سهم" }))).await;
    assert_eq!((invalid.status, invalid.json()["code"].as_str().unwrap()), (StatusCode::UNPROCESSABLE_ENTITY, "invalid_status_transition"));
    let future = site.api(Method::POST, &url(&format!("/students/{amine}/status")), &token, Some(serde_json::json!({ "to": "withdrawn", "effective_on": iso(on, 2), "reason": "غدًا" }))).await;
    assert_eq!(future.json()["code"], "status_date_invalid");
    let withdrawn = site.api(Method::POST, &url(&format!("/students/{amine}/status")), &token, Some(serde_json::json!({ "to": "withdrawn", "effective_on": iso(on, 0), "reason": "انتقل" }))).await;
    assert_eq!(withdrawn.status, StatusCode::OK, "{}", withdrawn.body);
    assert_eq!(withdrawn.json()["status"], "withdrawn");
    let open: i64 = site.db.owner.query_one("SELECT count(*) FROM group_enrolments WHERE student_id = $1 AND (ends_on IS NULL OR ends_on > current_date)", &[&amine]).await.unwrap().get(0);
    assert_eq!(open, 0, "003's memberships ended in the same transaction");
    assert_eq!(withdrawn.json()["groups"].as_array().unwrap().iter().filter(|g| g["ends_on"].is_null()).count(), 0);
    let applicant = sids::STUDENT_APPLICANT;
    let no_guardian = site.api(Method::POST, &url(&format!("/students/{applicant}/status")), &token, Some(serde_json::json!({ "to": "enrolled", "effective_on": iso(on, 0), "reason": "تفعيل" }))).await;
    assert_eq!(no_guardian.json()["code"], "guardian_required");
    let back = site.api(Method::POST, &url(&format!("/students/{amine}/status")), &token, Some(serde_json::json!({ "to": "enrolled", "effective_on": iso(on, 0), "reason": "عاد" }))).await;
    assert_eq!(back.status, StatusCode::OK);
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &format!("/students/{amine}/status")), &teacher, Some(serde_json::json!({ "to": "withdrawn", "reason": "محاولة" }))).await.status, StatusCode::FORBIDDEN);

    // The duplicates page lists the seeded pair side by side.
    let director = site.cookie_for(m).await;
    let page = site.get(&format!("{DIRECTOR}/students/duplicates"), &director).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(page.body.matches(r#"data-testid="duplicate-pair""#).count(), 1);
    assert!(page.body.contains("نور الدين") && page.body.contains("عبد القادر حمزة") && page.body.contains("سليم بوعزة"), "the pair and their guardians");
    assert!(page.body.contains("ليسا الشخص نفسه") && page.body.contains("نسخة مكررة"));
    assert!(page.body.contains(&format!("{DIRECTOR}/students/duplicates/resolve")));
    // The directory links to it for the office; a teacher cannot open it.
    assert!(site.get(&format!("{DIRECTOR}/students"), &director).await.body.contains(&format!("{DIRECTOR}/students/duplicates")));
    let t = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(site.get("/s/sidr/teacher/students/duplicates", &t).await.status, StatusCode::FORBIDDEN);

    // The API lists the same pair; a review needs a reason.
    let list = site.api(Method::GET, &url("/student-duplicates"), &token, None).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    let pair = list.json()["items"][0].clone();
    assert_eq!(pair["basis"], "name_dob");
    let (a, b) = (pair["student_a"]["student_id"].as_str().unwrap().to_string(), pair["student_b"]["student_id"].as_str().unwrap().to_string());
    let stored = site.count("duplicate_candidates").await;
    let no_reason = site.form(&format!("{DIRECTOR}/students/duplicates/resolve"), &director, &[("student_a_id", &a), ("student_b_id", &b), ("action", "distinct"), ("reason", "")]).await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(no_reason.body.contains(r#"data-testid="duplicate-pair""#), "the pair stays listed with the message");
    assert_eq!(site.count("duplicate_candidates").await, stored, "nothing was stored");
    let resolved = site.form(&format!("{DIRECTOR}/students/duplicates/resolve"), &director, &[("student_a_id", &a), ("student_b_id", &b), ("action", "distinct"), ("reason", "ولدان مختلفان")]).await;
    assert_eq!(resolved.status, StatusCode::SEE_OTHER, "{}", resolved.body);
    let after = site.get(&resolved.header("location"), &director).await;
    assert!(after.body.contains("تم تسجيل المراجعة") && after.body.matches(r#"data-testid="duplicate-pair""#).count() == 0);
    // Through the API: a new pair is archived as a duplicate, and the pair cannot be reviewed twice.
    let (x, y) = (new_id(), new_id());
    for (student, number) in [(x, "DUP-X"), (y, "DUP-Y")] {
        let person = new_id();
        db::persons::insert_person(&site.db.owner, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some("نسخة مكررة للاختبار"), name_latin: None, email: None }).await.unwrap();
        site.db
            .owner
            .execute(
                "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) VALUES ($1, $2, $3, $4, 'male', DATE '2013-03-03', 'enrolled', $5, $6)",
                &[&student, &ids::SIDR, &person, &number, &on, &m],
            )
            .await
            .unwrap();
        site.db
            .owner
            .execute("INSERT INTO student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) VALUES (app.uuid_v7(), $1, $2, NULL, 'enrolled', $3, 'enrolment', $4)", &[&ids::SIDR, &student, &on, &m])
            .await
            .unwrap();
    }
    let archived = site.api(Method::POST, &url("/student-duplicates/resolve"), &token, Some(serde_json::json!({ "student_a_id": x, "student_b_id": y, "resolution": "duplicate_archived", "archive_student_id": y, "reason": "أُدخلت مرتين" }))).await;
    assert_eq!(archived.status, StatusCode::NO_CONTENT, "{}", archived.body);
    let status: String = site.db.owner.query_one("SELECT status::text FROM students WHERE id = $1", &[&y]).await.unwrap().get(0);
    assert_eq!(status, "withdrawn");
    let reason: String = site.db.owner.query_one("SELECT reason FROM student_status_changes WHERE student_id = $1 ORDER BY created_at DESC LIMIT 1", &[&y]).await.unwrap().get(0);
    assert_eq!(reason, "duplicate");
    let twice = site.api(Method::POST, &url("/student-duplicates/resolve"), &token, Some(serde_json::json!({ "student_a_id": y, "student_b_id": x, "resolution": "distinct", "reason": "مرة ثانية" }))).await;
    assert_eq!((twice.status, twice.json()["code"].as_str().unwrap()), (StatusCode::CONFLICT, "duplicate_already_reviewed"));
    let bad = site.api(Method::POST, &url("/student-duplicates/resolve"), &token, Some(serde_json::json!({ "student_a_id": x, "student_b_id": y, "resolution": "merge", "reason": "دمج" }))).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY, "there is no merge");
    assert_eq!(site.api(Method::GET, &api(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "/student-duplicates"), &teacher, None).await.status, StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inline_permissions_require_all_flags_and_preserve_relationship() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let student = sids::STUDENT_AMINE;
    let guardian = sids::GUARDIAN_KARIM;
    let path = format!("{}/guardians/{guardian}/change", record(student));
    let date = iso(today(&site).await, 30);

    let page = site.get(&format!("{}?tab=guardians", record(student)), &director).await;
    assert!(page.body.contains("data-inline-permissions"));
    let guardian_page = site.get(&format!("{DIRECTOR}/guardians/{guardian}"), &director).await;
    assert!(guardian_page.body.contains("data-inline-permissions"));

    let invalid = site.form(&path, &director, &[("inline_permissions", "1"), ("attendance", "true"), ("charges", "false"), ("effective_on", &date), ("reason", "تصحيح")]).await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    let short = site.form(&path, &director, &[
        ("inline_permissions", "1"), ("guardian_page", "1"), ("attendance", "false"),
        ("charges", "true"), ("payer", "false"), ("effective_on", &date), ("reason", "ab"),
    ]).await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", short.body);
    assert!(short.body.contains(r#"name="guardian_page" value="1""#));
    assert!(short.body.contains("ab"));
    let response = site.form(&path, &director, &[
        ("inline_permissions", "1"), ("guardian_page", "1"), ("attendance", "false"),
        ("charges", "false"), ("payer", "false"), ("new_payer", "none"), ("effective_on", &date), ("reason", "تصحيح الصلاحيات"),
    ]).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    assert!(response.header("location").contains(&format!("/guardians/{guardian}?notice=links-changed-scheduled")));
    let updated = site.get(&format!("{DIRECTOR}/guardians/{guardian}"), &director).await;
    assert!(updated.body.contains("scheduled-change"), "{}", updated.body);
}

// ---------------------------------------------------------------------------------------------
// Applicants, groups on the record, the queue and the merge (FR-024, FR-026, FR-029, FR-032)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_applicant_is_approved_from_the_list_with_a_group_and_no_reason_and_declined_with_one() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut pupils = Vec::new();
    for (name, dob) in [("متقدّم أول", "2015-01-01"), ("متقدّم ثان", "2015-01-02")] {
        let r = site
            .form(&format!("{DIRECTOR}/students"), &director, &[("name_ar", name), ("sex", "male"), ("date_of_birth", dob), ("status", "applicant"), ("g0_name_ar", "وليّ المتقدّم"), ("g0_relationship", "father"), ("g0_attendance", "1")])
            .await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
        let location = r.header("location");
        pupils.push(Uuid::parse_str(location.split("/students/").nth(1).unwrap().split('?').next().unwrap()).unwrap());
    }
    let list = format!("{DIRECTOR}/students?view=applicant");
    let page = site.get(&list, &director).await;
    let status = |id: Uuid, to: &str| format!("{DIRECTOR}/students/{id}/status?to={to}&#38;ret=");
    assert!(page.body.contains(&status(pupils[0], "enrolled")) && page.body.contains(&status(pupils[0], "withdrawn")), "both answers on the row");
    assert!(page.body.contains("<span>قبول</span>") && page.body.contains("<span>رفض</span>"));
    // Enrolled rows have neither.
    assert!(!site.get(&format!("{DIRECTOR}/students"), &director).await.body.contains("status?to="));

    // The sheet over the list; the approval needs no reason, and comes back to the list.
    let group = seed::scheduling::groups::ids::SIDR_QURAN_CIRCLE.to_string();
    let ret = app::forms::url_encode(&list);
    let sheet = site.get_fragment(&format!("{DIRECTOR}/students/{}/status?to=enrolled&ret={ret}", pupils[0]), &director).await;
    assert!(sheet.body.contains(r#"id="invite-sheet""#) && !sheet.body.contains("<html") && sheet.body.contains("السبب (اختياري)") && sheet.body.contains(r#"name="group_id""#));
    let done = site.form(&format!("{DIRECTOR}/students/{}/status?ret={ret}", pupils[0]), &director, &[("to", "enrolled"), ("effective_on", ""), ("reason", ""), ("group_id", &group)]).await;
    assert_eq!((done.status, done.header("location")), (StatusCode::SEE_OTHER, format!("{list}&notice=status-changed")));
    let row = site
        .db
        .owner
        .query_one("SELECT c.reason, (SELECT count(*) FROM group_enrolments e WHERE e.student_id = c.student_id AND e.group_id = $2::text::uuid) FROM student_status_changes c WHERE c.student_id = $1 AND c.to_status = 'enrolled'", &[&pupils[0], &group])
        .await
        .unwrap();
    assert_eq!((row.get::<_, String>(0).as_str(), row.get::<_, i64>(1)), ("enrolment", 1));
    // Declining needs its reason, and takes no group.
    let bare = site.form(&format!("{DIRECTOR}/students/{}/status", pupils[1]), &director, &[("to", "withdrawn"), ("reason", "")]).await;
    assert_eq!(bare.status, StatusCode::UNPROCESSABLE_ENTITY);
    let declined = site.form(&format!("{DIRECTOR}/students/{}/status", pupils[1]), &director, &[("to", "withdrawn"), ("reason", "لا مكان")]).await;
    assert_eq!(declined.status, StatusCode::SEE_OTHER);
    // A return needs one too, and a refused group leaves the status as it was.
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let url = api(ids::MEMBERSHIP_SIDR_DIRECTOR, &format!("/students/{}/status", pupils[1]));
    let r = site.api(Method::POST, &url, &token, Some(serde_json::json!({ "to": "enrolled" }))).await;
    assert!(r.status == StatusCode::UNPROCESSABLE_ENTITY && r.json()["errors"]["reason"].is_string(), "{}", r.body);
    let theirs = seed::scheduling::groups::ids::NOUR_FIRST;
    let r = site.api(Method::POST, &url, &token, Some(serde_json::json!({ "to": "enrolled", "reason": "عاد", "group_id": theirs }))).await;
    assert!(r.status == StatusCode::UNPROCESSABLE_ENTITY && r.json()["errors"]["group_id"].is_string(), "{}", r.body);
    let status: String = site.db.owner.query_one("SELECT status::text FROM students WHERE id = $1", &[&pupils[1]]).await.unwrap().get(0);
    assert_eq!(status, "withdrawn");
    // The empty groups tab offers the way in, and returns to it.
    let tab = site.get(&format!("{DIRECTOR}/students/{}?tab=groups", sids::STUDENT_NOUR_DIN_1), &director).await;
    assert!(tab.body.contains(&format!("{DIRECTOR}/students/groups?id={}", sids::STUDENT_NOUR_DIN_1)) && tab.body.contains("إضافة إلى مجموعة"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_record_opens_with_the_first_guardian_and_leads_back_to_the_filtered_list() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let url = format!("{DIRECTOR}/students/{}", sids::STUDENT_AMINE);
    let page = site.get(&url, &director).await;
    let card = page.body.split(r#"data-testid="first-guardian""#).nth(1).expect("the guardian to call first").split("</section>").next().unwrap().to_string();
    assert!(card.contains("فاطمة بن علي") && card.contains("الأم") && card.contains("صلة غير موثّقة") && card.contains("tel:"), "{card}");
    // Without the contact permission: the name and the relationship, no number and no call.
    let plain = plain_admin(&site).await;
    let cookie = site.cookie_for(plain).await;
    let page = site.get(&format!("/s/sidr/administrator/students/{}", sids::STUDENT_AMINE), &cookie).await;
    assert!(page.body.contains(r#"data-testid="first-guardian""#) && !page.body.contains("tel:"));

    // Back: the students list, or the list the record was opened from; never another place.
    let back = |body: &str| body.split(r#"<a class="hdr-btn" href=""#).nth(1).unwrap().split('"').next().unwrap().replace("&#38;", "&");
    assert_eq!(back(&site.get(&url, &director).await.body), format!("{DIRECTOR}/students"));
    let list = format!("{DIRECTOR}/students?view=attention&sort=name");
    let row = site.get(&list, &director).await;
    assert!(row.body.contains("?ret=%2Fs%2Fsidr%2Fdirector%2Fstudents%3Fview%3Dattention"), "a row of a narrowed list carries it");
    let from = site.get(&format!("{url}?ret={}", app::forms::url_encode(&list)), &director).await;
    assert_eq!(back(&from.body), list);
    assert!(from.body.contains("tab=groups&#38;ret="), "kept from tab to tab");
    for foreign in ["https://example.test/", "//example.test", "/s/nour/director/students"] {
        let page = site.get(&format!("{url}?ret={}", app::forms::url_encode(foreign)), &director).await;
        assert_eq!(back(&page.body), format!("{DIRECTOR}/students"), "{foreign}");
    }
    // The presence request stays first; the invite sits in the student header band (057 FR-005, FR-006).
    let header = page_actions(&from.body);
    assert!(header.find("presence/new").unwrap() < header.find("/edit").unwrap_or(usize::MAX), "{header}");
    // The order buttons say what they do (embedded in the overview guardians card).
    assert!(from.body.contains("aria-label=\"تقديم في ترتيب الاتصال · "));
}

fn page_actions(body: &str) -> String {
    body.split(r#"class="page-actions band-actions""#).nth(1).unwrap().split("</header>").next().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_duplicate_guardian_is_merged_from_their_page_and_the_queue_leads_to_the_next_one() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // A second record of فاطمة, made by a shared number confirmed by mistake.
    let r = site
        .form(
            &format!("{DIRECTOR}/students"),
            &director,
            &[("name_ar", "طفل النسخة"), ("sex", "male"), ("date_of_birth", "2016-07-07"), ("status", "enrolled"), ("g0_name_ar", "فاطمة بن علي"), ("g0_relationship", "mother"), ("g0_attendance", "1"), ("g0_payer", "1"), ("g0_phone", "0555112233"), ("confirm_phone", "1")],
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let pupil = Uuid::parse_str(r.header("location").split("/students/").nth(1).unwrap().split('?').next().unwrap()).unwrap();
    let copy: Uuid = site.db.owner.query_one("SELECT guardian_id FROM guardian_links WHERE student_id = $1", &[&pupil]).await.unwrap().get(0);
    let merge = format!("{DIRECTOR}/guardians/{copy}/merge");
    assert!(site.get(&format!("{DIRECTOR}/guardians/{copy}"), &director).await.body.contains(&merge));
    let found = site.get(&format!("{merge}?q={}", app::forms::url_encode("فاطمة")), &director).await;
    assert!(found.body.contains(&format!("{merge}?into={}", sids::GUARDIAN_FATIMA)) && found.body.contains("الأبناء: ") && !found.body.contains("0555") && !found.body.contains(&format!("?into={copy}")));
    let review = site.get(&format!("{merge}?into={}", sids::GUARDIAN_FATIMA), &director).await;
    assert!(review.body.contains("طفل النسخة") && review.body.contains("لا يُحذف شيء") && !review.body.contains(r#"name="unite_flags""#), "{}", review.body);
    let into = sids::GUARDIAN_FATIMA.to_string();
    let bare = site.form(&merge, &director, &[("into_guardian_id", &into), ("reason", "")]).await;
    assert_eq!(bare.status, StatusCode::UNPROCESSABLE_ENTITY);
    let done = site.form(&merge, &director, &[("into_guardian_id", &into), ("reason", "سُجّلت مرتين")]).await;
    assert_eq!((done.status, done.header("location")), (StatusCode::SEE_OTHER, format!("{DIRECTOR}/guardians/{into}?notice=guardians-merged")));
    let current: Vec<Uuid> = site.db.owner.query("SELECT guardian_id FROM guardian_links WHERE student_id = $1 AND ends_on IS NULL", &[&pupil]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(current, [sids::GUARDIAN_FATIMA]);
    // The copy stays readable, says where the person is, and is gone from the list.
    let old = site.get(&format!("{DIRECTOR}/guardians/{copy}"), &director).await;
    assert!(old.status == StatusCode::OK && old.body.contains("هذا السجل مدموج مع وليّ أمر آخر.") && !old.body.contains(&merge));
    assert!(!site.get(&format!("{DIRECTOR}/guardians"), &director).await.body.contains(&copy.to_string()));
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let again = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, &format!("/guardians/{copy}/merge")), &token, Some(serde_json::json!({ "into_guardian_id": into, "reason": "مرة أخرى" }))).await;
    assert_eq!((again.status, again.json()["code"].as_str()), (StatusCode::CONFLICT, Some("guardian_merged")));
    // Not for a teacher.
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let r = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &format!("/guardians/{into}/merge")), &teacher, Some(serde_json::json!({}))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // Who cannot invite reads who can, on a teacher's page as on a guardian's, with no invitation state.
    let plain = plain_admin(&site).await;
    let cookie = site.cookie_for(plain).await;
    let hala = seed::scheduling::groups::ids::STAFF_SIDR_HALA;
    site.db.owner.execute("DELETE FROM memberships m USING staff s WHERE s.id = $1 AND m.person_id = s.person_id AND m.account_id IS NULL", &[&hala]).await.ok();
    let page = site.get(&format!("/s/sidr/administrator/office/staff/{hala}"), &cookie).await;
    let account: bool = site.db.owner.query_one("SELECT EXISTS (SELECT 1 FROM memberships m JOIN staff s ON s.person_id = m.person_id WHERE s.id = $1 AND m.account_id IS NOT NULL AND m.status <> 'ended')", &[&hala]).await.unwrap().get(0);
    assert_eq!(page.body.contains(r#"data-testid="staff-invite-ask""#), !account);
    assert!(!page.body.contains(r#"data-testid="invite-offer""#));

    // The queue: «توثيق والتالي» stamps this one and opens the next, with the same queue behind it.
    let queue = format!("{DIRECTOR}/guardians?view=identity");
    let list = site.get(&queue, &director).await;
    assert!(list.body.contains("الهوية غير موثّقة"));
    let ret = app::forms::url_encode(&queue);
    let page = site.get(&format!("{DIRECTOR}/guardians/{into}?ret={ret}"), &director).await;
    assert!(page.body.contains("توثيق والتالي"));
    let next = site.form(&format!("{DIRECTOR}/guardians/{into}/verify?ret={ret}"), &director, &[("document", "id_card"), ("next", "1")]).await;
    assert_eq!(next.status, StatusCode::SEE_OTHER);
    assert!(next.header("location").contains("notice=guardians-verified-next&ret=") && !next.header("location").contains(&into), "{}", next.header("location"));
}
