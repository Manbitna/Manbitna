//! User stories 4 and 5 over HTTP, against the real router, templates and migrations (feature 001
//! T064 to T073, feature 009 T073 web half): the context chooser and the header switcher, `GET`
//! and `PATCH /me`, the account page (language, appearance, sessions, sign-out of every device),
//! ending a role and its sessions on web and API, the last-manager refusal, and the audit trail.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

// The harness below is shared in shape with us1.rs; each test file uses part of it.
#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use access_tests::TestDb;
use access_tests::seed::{self, ids};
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

/// Sends an invitation at once through the dev mailer (no queue, no quota), like the devserver.
struct InlineQueue(DevMailer, Arc<AtomicU8>);

impl EmailQueue for InlineQueue {
    fn enqueue<'a>(
        &'a self,
        m: &'a QueuedInvitation,
        _delay: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let failure = self.1.swap(0, Ordering::Relaxed);
            if failure == 1 {
                return Err(QueueError("fixture queue rejected the message".into()));
            }
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string()))
                .map_err(|e| QueueError(e.to_string()))?;
            self.0
                .send(&email)
                .await
                .map_err(|e| QueueError(e.to_string()))?;
            if failure == 2 {
                return Err(QueueError(
                    "fixture queue accepted the message but lost its response".into(),
                ));
            }
            Ok(())
        })
    }
}

struct Site {
    app: Router,
    mailer: DevMailer,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    site_with_queue(false, Arc::default()).await
}

async fn site_with_queue(single: bool, failure: Arc<AtomicU8>) -> Option<Site> {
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
        invitations: InvitationSender::new(
            Arc::new(InlineQueue(mailer.clone(), failure)),
            Quota::default(),
        ),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let source = if single {
        let test_db = db.clone();
        Db::single(move || Box::pin(async move { Ok(test_db.app().await) }))
    } else {
        Db::new(TestSource(db.clone()))
    };
    let app = router(Config::default())
        .layer(axum::Extension(source))
        .layer(axum::Extension(services));
    Some(Site { app, mailer, db })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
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
    /// The `name=value` pair of a `Set-Cookie` header.
    fn cookie(&self) -> String {
        self.header("set-cookie")
            .split(';')
            .next()
            .unwrap_or_default()
            .to_string()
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
        }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        let mut b = Request::builder().uri(uri);
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, body: &str) -> Reply {
        let mut b = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin");
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        self.send(b.body(Body::from(body.to_string())).unwrap())
            .await
    }

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        if !token.is_empty() {
            b = b.header("authorization", format!("Bearer {token}"));
        }
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(b.body(body).unwrap()).await
    }

    /// A live web session of the membership's account (as sign-in leaves it); returns the cookie.
    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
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

    /// The six-digit code in the last email to `to`.
    fn last_code(&self, to: &str) -> String {
        let mail = self
            .mailer
            .outbox()
            .into_iter()
            .rev()
            .find(|e| e.to == to)
            .expect("a code email");
        let text = mail.text;
        let digits: Vec<char> = text.chars().collect();
        (0..digits.len().saturating_sub(5))
            .map(|i| digits[i..i + 6].iter().collect::<String>())
            .find(|w| w.chars().all(|c| c.is_ascii_digit()))
            .expect("six digits in the email")
    }

    /// The invitation token in the last invitation email to `to`.
    fn last_link_token(&self, to: &str) -> String {
        let mail = self
            .mailer
            .outbox()
            .into_iter()
            .rev()
            .find(|e| e.to == to)
            .expect("an invitation email");
        let at = mail.text.find("/i/").expect("a link") + 3;
        mail.text[at..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect()
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

#[tokio::test]
async fn staff_onboarding_recovers_without_recreating_or_requeuing_on_a_single_connection() {
    let failure = Arc::new(AtomicU8::new(0));
    let Some(site) = site_with_queue(true, failure.clone()).await else {
        return;
    };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let administrator = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let today: chrono::NaiveDate = site
        .db
        .owner
        .query_one("SELECT current_date + 1", &[])
        .await
        .unwrap()
        .get(0);
    let staff = "/s/sidr/director/office/staff";
    let page = site.get(&format!("{staff}/new"), &director).await;
    assert!(page.body.contains("إضافة دون تسجيل الدخول"));
    let key = page
        .body
        .split(r#"name="submission_id" value=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let body = format!("submission_id={key}&name_ar=Test+Clerk&kind=regular&starts_on={today}");
    let invalid = site
        .form(staff, &director, &format!("{body}&access_role=teacher"))
        .await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        invalid.body.contains(key),
        "field refusal preserves the submission key"
    );
    let admin_staff = "/s/sidr/administrator/office/staff";
    assert!(
        !site
            .get(&format!("{admin_staff}/new"), &administrator)
            .await
            .body
            .contains("name=\"access_role\"")
    );
    assert_eq!(
        site.form(
            admin_staff,
            &administrator,
            &format!("{body}&access_role=teacher")
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    for mode in [1, 2] {
        let email = format!("staff-retry-{mode}@example.test");
        let key = if mode == 1 {
            key.to_string()
        } else {
            app::http::uuid_v7(1).to_string()
        };
        let body = format!(
            "submission_id={key}&name_ar=Test+Clerk&kind=regular&starts_on={today}&email={email}&access_role=teacher"
        );
        failure.store(mode, Ordering::Relaxed);
        let before = site.mailer.outbox().len();
        let added = site.form(staff, &director, &body).await;
        assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
        let href = added.header("location");
        assert!(href.ends_with("notice=invite-unconfirmed"), "{href}");
        let replay = site.form(staff, &director, &body).await;
        assert_eq!(
            replay.header("location"),
            href.replace("invite-unconfirmed", "invite-replayed")
        );
        assert_eq!(site.mailer.outbox().len(), before + usize::from(mode == 2));
        let row = site
            .db
            .owner
            .query_one(
                "SELECT p.id, i.id FROM persons p JOIN staff s ON s.person_id=p.id \
             JOIN memberships m ON m.person_id=p.id AND m.role='teacher' AND m.status='invited' \
             JOIN invitations i ON i.membership_id=m.id WHERE p.email::text=$1",
                &[&email],
            )
            .await
            .unwrap();
        let person: Uuid = row.get(0);
        let invitation: Uuid = row.get(1);
        let recover = format!("/s/sidr/director/admin/people/{person}/edit");
        assert!(site.get(&href, &director).await.body.contains(&recover));
        let resend = format!("/s/sidr/director/admin/invitations/{invitation}/resend");
        assert!(site.get(&recover, &director).await.body.contains(&resend));
        if mode == 1 {
            let foreign = format!(
                "submission_id={key}&person_id={person}&kind=regular&starts_on={today}&access_role=teacher"
            );
            let response = site
                .form("/s/nour/director/office/staff", &nour, &foreign)
                .await;
            assert!(
                !response.status.is_success() && !response.status.is_redirection(),
                "foreign person must be refused"
            );
        }
        let sent = site.form(&resend, &director, "").await;
        assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
        assert!(sent.header("location").ends_with("notice=invite-resent"));
        assert_eq!(
            site.mailer.outbox().len(),
            before + usize::from(mode == 2) + 1
        );
    }
    assert_eq!(
        site.db
            .owner
            .query_one(
                "SELECT count(*) FROM persons WHERE name_ar='Test Clerk'",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        2
    );

    let people = "/s/nour/director/admin/people";
    assert_eq!(
        site.form(
            people,
            &nour,
            "name_ar=Existing+Employee&email=nour-staff@example.test"
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    let existing: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT id FROM persons WHERE email::text='nour-staff@example.test'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let existing_body = format!(
        "submission_id={key}&person_id={existing}&kind=regular&starts_on={today}&access_role=finance_officer"
    );
    let saved = site
        .form("/s/nour/director/office/staff", &nour, &existing_body)
        .await;
    assert!(
        saved
            .header("location")
            .ends_with("notice=invite-submitted"),
        "{}",
        saved.body
    );
    assert_eq!(
        site.mailer.outbox().last().unwrap().to,
        "nour-staff@example.test"
    );
    let count: i64 = site.db.owner.query_one(
        "SELECT count(*) FROM staff s JOIN memberships m ON s.person_id=m.person_id AND s.school_id=m.school_id \
         WHERE s.person_id=$1 AND s.school_id=$2 AND m.role='finance_officer' AND m.status='invited'",
        &[&existing, &ids::NOUR],
    ).await.unwrap().get(0);
    assert_eq!(count, 1);
}

#[tokio::test]
async fn standalone_invite_and_resend_keep_working_with_one_connection_on_web_and_api() {
    let Some(site) = site_with_queue(true, Arc::default()).await else {
        return;
    };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let web = "/s/sidr/director/admin/invitations";
    let api = format!(
        "/api/v1/m/{}/admin/invitations",
        ids::MEMBERSHIP_SIDR_DIRECTOR
    );
    let person = ids::PERSON_SIDR_DIRECTOR;
    let added = site
        .form(web, &cookie, &format!("person_id={person}&role=teacher"))
        .await;
    assert!(
        added.header("location").ends_with("notice=invite-sent"),
        "{}",
        added.body
    );
    let web_id: Uuid = site.db.owner.query_one(
        "SELECT i.id FROM invitations i JOIN memberships m ON m.id=i.membership_id WHERE m.person_id=$1 AND m.role='teacher'",
        &[&person],
    ).await.unwrap().get(0);
    assert!(
        site.form(&format!("{web}/{web_id}/resend"), &cookie, "")
            .await
            .header("location")
            .ends_with("notice=invite-resent")
    );
    let added = site
        .api(
            Method::POST,
            &api,
            &token,
            Some(json!({"person_id": person, "role": "finance_officer"})),
        )
        .await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    let api_id: Uuid = site.db.owner.query_one(
        "SELECT i.id FROM invitations i JOIN memberships m ON m.id=i.membership_id WHERE m.person_id=$1 AND m.role='finance_officer'",
        &[&person],
    ).await.unwrap().get(0);
    let resent = site
        .api(
            Method::POST,
            &format!("{api}/{api_id}/resend"),
            &token,
            None,
        )
        .await;
    assert_eq!(resent.status, StatusCode::CREATED, "{}", resent.body);
    assert_eq!(site.mailer.outbox().len(), 4);
}

const MEMBERSHIP_BODY: &str =
    "reason=%D8%A7%D9%86%D8%AA%D9%87%D8%A7%D8%A1+%D8%A7%D9%84%D8%B9%D9%82%D8%AF";

#[tokio::test]
async fn people_013_edit_is_atomic_scoped_and_never_changes_sign_in_or_sends_mail() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let base = format!(
        "/s/sidr/director/admin/people/{}",
        ids::PERSON_SIDR_DIRECTOR
    );
    let before = site
        .db
        .owner
        .query_one(
            "SELECT email::text, form_of_address FROM persons WHERE id=$1",
            &[&ids::PERSON_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let email: Option<String> = before.get(0);
    let address: Option<String> = before.get(1);
    let account_email: String = site.db.owner.query_one("SELECT a.email::text FROM accounts a JOIN memberships m ON m.account_id=a.id WHERE m.id=$1", &[&ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap().get(0);
    let edit = site.get(&format!("{base}/edit?show=all&filter=address-unset&cursor=30&q=abc&return_to=https://evil.invalid"), &cookie).await;
    assert_eq!(edit.status, StatusCode::OK);
    assert!(edit.body.contains("عنوان الدخول") && !edit.body.contains("evil.invalid"));
    for fields in [
        "email=office.updated%40example.test&form_of_address=invalid",
        "email=broken&form_of_address=f",
    ] {
        let refused = site.form(&base, &cookie, fields).await;
        assert_eq!(
            refused.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            refused.body
        );
        let after = site
            .db
            .owner
            .query_one(
                "SELECT email::text, form_of_address FROM persons WHERE id=$1",
                &[&ids::PERSON_SIDR_DIRECTOR],
            )
            .await
            .unwrap();
        assert_eq!(after.get::<_, Option<String>>(0), email);
        assert_eq!(after.get::<_, Option<String>>(1), address);
        assert!(refused.body.contains("aria-invalid=\"true\""));
    }
    let saved = site.form(&base, &cookie, "email=office.updated%40example.test&form_of_address=f&show=all&filter=address-unset&cursor=30&q=abc&return_to=https://evil.invalid").await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    assert!(
        saved.header("location").contains("show=all")
            && saved.header("location").contains("cursor=30")
            && saved
                .header("location")
                .ends_with(&format!("#person-{}", ids::PERSON_SIDR_DIRECTOR))
    );
    assert!(!saved.header("location").contains("evil.invalid"));
    let returned = site
        .get(saved.header("location").split('#').next().unwrap(), &cookie)
        .await;
    let confirmation = returned
        .body
        .split(r#"class="banner" data-kind="success""#)
        .nth(1)
        .unwrap()
        .split("</div>")
        .next()
        .unwrap();
    assert!(
        confirmation.contains("حُفظت بيانات") && confirmation.contains("ليلى بن علي"),
        "the saved confirmation names a person filtered out of the list"
    );
    assert!(
        returned.body.contains(&format!("{base}/edit")),
        "the confirmation keeps the guarded row editor reachable"
    );
    let after = site
        .db
        .owner
        .query_one(
            "SELECT email::text, form_of_address FROM persons WHERE id=$1",
            &[&ids::PERSON_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert_eq!(after.get::<_, String>(0), "office.updated@example.test");
    assert_eq!(after.get::<_, String>(1), "f");
    assert_eq!(site.db.owner.query_one("SELECT a.email::text FROM accounts a JOIN memberships m ON m.account_id=a.id WHERE m.id=$1", &[&ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap().get::<_, String>(0), account_email);
    assert!(site.mailer.outbox().is_empty());
    let audits: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE action='person.updated' AND entity_id=$1",
            &[&ids::PERSON_SIDR_DIRECTOR],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(audits, 2, "both changes retain their audit event");
    let other = format!(
        "/s/sidr/director/admin/people/{}",
        ids::PERSON_NOUR_DIRECTOR
    );
    assert_eq!(
        site.get(&format!("{other}/edit"), &cookie).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        site.form(&other, &cookie, "email=&form_of_address=f")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

fn end_path(school_role: &str, membership: Uuid) -> String {
    format!("/s/sidr/{school_role}/admin/memberships/{membership}/end")
}

fn bare(cookie: &str) -> String {
    cookie.replace("__Host-mb_session=", "")
}

// ---------------------------------------------------------------------------------------------
// US4: the chooser, the header switcher and GET /me

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_chooser_lists_every_context_and_the_header_switches_in_one_more_tap() {
    let Some(site) = site().await else { return };
    // Amina: a teacher and a guardian at Sidr.
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let choose = site.get("/choose", &amina).await;
    assert_eq!(choose.status, StatusCode::OK);
    assert!(choose.body.contains(r#"dir="rtl""#) && choose.body.contains("اختيار المدرسة والدور"));
    assert!(
        choose.body.contains(r#"href="/s/sidr/teacher/""#)
            && choose.body.contains(r#"href="/s/sidr/guardian/""#)
    );
    assert!(
        choose.body.contains("المعلّم · أمينة بوزيد")
            && choose.body.contains("وليّ الأمر · أمينة بوزيد")
    );
    assert!(
        choose.body.contains(r#"href="/account""#),
        "the account page is one link away"
    );
    assert_eq!(choose.header("cache-control"), "no-store");

    // The header of her teacher home carries the same list: the second tap is a link.
    let home = site.get("/s/sidr/teacher/", &amina).await;
    assert_eq!(home.status, StatusCode::OK);
    assert!(
        home.body.contains(r#"class="school-trigger""#),
        "the header opens the switcher"
    );
    assert!(
        home.body.contains(r#"href="/s/sidr/guardian/""#),
        "and offers her other context"
    );
    assert!(
        home.body.contains(r#"aria-current="true""#),
        "marking the current one"
    );
    assert!(home.body.contains(r#"href="/account""#));

    // Yusuf: Sidr administrator and Nour teacher; each home shows only its own school.
    let yusuf = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let sidr = site.get("/s/sidr/administrator/", &yusuf).await;
    assert_eq!(sidr.status, StatusCode::OK);
    assert!(sidr.body.contains(r#"data-palette="sidr""#));
    assert!(
        sidr.body.contains(r#"href="/s/nour/teacher/""#),
        "the Nour context is in the switcher"
    );
    let nour = site.get("/s/nour/teacher/", &yusuf).await;
    assert_eq!(nour.status, StatusCode::OK);
    assert!(
        nour.body.contains(r#"data-palette="nour""#)
            && !nour.body.contains(r#"data-palette="sidr""#)
    );
    assert!(
        nour.body
            .contains(r#"<span class="school-name">مدرسة النور</span>"#)
    );
    assert!(
        !nour
            .body
            .contains(r#"<span class="school-name">مدرسة السدر</span>"#),
        "no trace of the other school's header"
    );
    // Yusuf's preferred language is French: the page follows it, left to right.
    assert!(nour.body.contains(r#"lang="fr""#) && nour.body.contains(r#"dir="ltr""#));

    // A person with one context is sent to it; a stranger is sent to sign in.
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let single = site.get("/choose", &director).await;
    assert_eq!(
        (single.status, single.header("location").as_str()),
        (StatusCode::SEE_OTHER, "/s/sidr/director/")
    );
    let nobody = site.get("/choose", "").await;
    assert_eq!(
        (nobody.status, nobody.header("location").as_str()),
        (StatusCode::SEE_OTHER, "/sign-in")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn me_lists_the_accounts_contexts_and_a_context_is_one_request() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let me = site.api(Method::GET, "/api/v1/me", &token, None).await;
    assert_eq!(me.status, StatusCode::OK);
    let body = me.json();
    assert_eq!(body["account_id"], ids::ACCOUNT_YUSUF.to_string());
    assert_eq!(body["email"], seed::YUSUF_EMAIL);
    assert_eq!(body["preferred_language"], "fr");
    assert_eq!(body["appearance"], "system");
    let mut contexts: Vec<(String, String)> = body["memberships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["school"]["slug"].as_str().unwrap().to_string(),
                m["role"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    contexts.sort();
    assert_eq!(
        contexts,
        [
            ("nour".to_string(), "teacher".to_string()),
            ("sidr".to_string(), "administrator".to_string())
        ]
    );

    // Each context is read separately with its own membership id; nothing crosses.
    for m in body["memberships"].as_array().unwrap() {
        let id = m["membership_id"].as_str().unwrap();
        let context = site
            .api(
                Method::GET,
                &format!("/api/v1/m/{id}/context"),
                &token,
                None,
            )
            .await
            .json();
        assert_eq!(context["school"]["slug"], m["school"]["slug"]);
        assert_eq!(context["role"], m["role"]);
    }
    // No token, no list.
    assert_eq!(
        site.api(Method::GET, "/api/v1/me", "", None).await.status,
        StatusCode::UNAUTHORIZED
    );
}

// ---------------------------------------------------------------------------------------------
// US5 and 009: the account page, preferences, appearance, sign-out of every device

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_account_page_saves_language_and_appearance_and_the_layout_follows() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get("/account", &cookie).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(seed::SIDR_DIRECTOR_EMAIL));
    assert!(page.body.contains("الجلسات النشطة") && page.body.contains("جلسة نشطة واحدة"));
    assert!(page.body.contains(r#"name="appearance""#) && page.body.contains(r#"name="language""#));
    assert!(
        !page.body.contains(r#"value="en""#),
        "English is not enabled by the school, so it is not offered"
    );
    assert!(page.body.contains(r#"value="fr""#));

    // Dark: the home of the school gets data-theme, the account page too.
    let saved = site
        .form("/account/preferences", &cookie, "language=&appearance=dark")
        .await;
    assert_eq!(
        (saved.status, saved.header("location").as_str()),
        (StatusCode::SEE_OTHER, "/account?notice=saved")
    );
    let home = site.get("/s/sidr/director/", &cookie).await;
    assert!(home.body.contains(r#"data-theme="dark""#));
    assert!(
        home.body.contains(r#"data-palette="sidr""#),
        "the school's palette stays"
    );
    let again = site.get("/account?notice=saved", &cookie).await;
    assert!(again.body.contains("data-theme=\"dark\"") && again.body.contains("تم حفظ التفضيلات"));
    // The device decides again: no data-theme.
    site.form("/account/preferences", &cookie, "appearance=system")
        .await;
    assert!(
        !site
            .get("/s/sidr/director/", &cookie)
            .await
            .body
            .contains("data-theme=")
    );
    site.form("/account/preferences", &cookie, "appearance=light")
        .await;
    assert!(
        site.get("/s/sidr/director/", &cookie)
            .await
            .body
            .contains(r#"data-theme="light""#)
    );

    // The language: French, then the default again. The page and the next home follow.
    site.form("/account/preferences", &cookie, "language=fr")
        .await;
    let fr = site.get("/s/sidr/director/", &cookie).await;
    assert!(fr.body.contains(r#"lang="fr""#) && fr.body.contains(r#"dir="ltr""#));
    site.form("/account/preferences", &cookie, "language=")
        .await;
    assert!(
        site.get("/s/sidr/director/", &cookie)
            .await
            .body
            .contains(r#"lang="ar""#)
    );

    // A language the school does not enable, and an unknown appearance, are refused with a message.
    let refused = site
        .form("/account/preferences", &cookie, "language=en")
        .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains("هذه اللغة غير متاحة في مدارسك"));
    let refused = site
        .form("/account/preferences", &cookie, "appearance=sepia")
        .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains("اختر مظهرًا من القائمة"));
    // A form from another site is refused before anything changes.
    let cross = Request::builder()
        .method(Method::POST)
        .uri("/account/preferences")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "cross-site")
        .header("cookie", &cookie)
        .body(Body::from("appearance=dark"))
        .unwrap();
    assert_eq!(site.send(cross).await.status, StatusCode::FORBIDDEN);
    // Signed out, the page sends the person to sign in.
    let anon = site.get("/account", "").await;
    assert_eq!(
        (anon.status, anon.header("location").as_str()),
        (StatusCode::SEE_OTHER, "/sign-in")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn patch_me_changes_only_what_is_sent_and_refuses_what_a_school_does_not_enable() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let patch = |body: Value| site.api(Method::PATCH, "/api/v1/me", &token, Some(body));

    let r = patch(json!({"appearance": "dark"})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["appearance"], "dark");
    assert_eq!(
        r.json()["preferred_language"],
        Value::Null,
        "the language is untouched"
    );
    let r = patch(json!({"preferred_language": "fr"})).await;
    assert_eq!(
        (
            r.json()["preferred_language"].clone(),
            r.json()["appearance"].clone()
        ),
        (json!("fr"), json!("dark"))
    );
    let r = patch(json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "nothing to change is fine");
    assert_eq!(r.json()["preferred_language"], "fr");
    let r = patch(json!({"preferred_language": null})).await;
    assert_eq!(
        r.json()["preferred_language"],
        Value::Null,
        "null returns to the school default"
    );

    let r = patch(json!({"preferred_language": "en"})).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.json()["code"], "validation_failed");
    assert!(
        r.json()["errors"]["preferred_language"]
            .as_str()
            .unwrap()
            .contains("غير متاحة")
    );
    let r = patch(json!({"preferred_language": "de"})).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = patch(json!({"appearance": "sepia"})).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.json()["errors"]["appearance"].is_string());
    // Nothing was half-applied.
    assert_eq!(
        site.api(Method::GET, "/api/v1/me", &token, None)
            .await
            .json()["appearance"],
        "dark"
    );
    let anon = site
        .api(
            Method::PATCH,
            "/api/v1/me",
            "",
            Some(json!({"appearance": "light"})),
        )
        .await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_out_of_every_device_ends_all_sessions_clears_the_cookie_and_is_audited() {
    let Some(site) = site().await else { return };
    let phone = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let laptop = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let someone_else = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let account = site.get("/account", &phone).await;
    assert!(
        account.body.contains("جلستان نشطتان"),
        "two live sessions are listed"
    );
    assert!(account.body.contains("هذا الجهاز"), "this one is marked");

    let out = site.form("/account/sign-out-all", &phone, "").await;
    assert_eq!(
        (out.status, out.header("location").as_str()),
        (StatusCode::SEE_OTHER, "/sign-in")
    );
    assert!(
        out.header("set-cookie").contains("Max-Age=0"),
        "this browser's cookie is cleared"
    );
    for cookie in [&phone, &laptop] {
        let r = site.get("/s/sidr/teacher/", cookie).await;
        assert_eq!(
            (r.status, r.header("location").as_str()),
            (StatusCode::SEE_OTHER, "/sign-in"),
            "refused on the next request"
        );
    }
    assert_eq!(
        site.get("/s/sidr/director/", &someone_else).await.status,
        StatusCode::OK,
        "other people are untouched"
    );
    let audited: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'sessions.revoked' AND reason = 'sign out all'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1);
}

// ---------------------------------------------------------------------------------------------
// US5: ending a role (web)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ending_a_role_refuses_it_on_the_next_request_keeps_the_others_and_is_audited() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let amina_teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(
        site.get("/s/sidr/teacher/", &amina_teacher).await.status,
        StatusCode::OK
    );

    // The row's editor offers the membership dialog, with its reason field and Arabic warning.
    let people = site
        .get(
            &format!(
                "/s/sidr/director/admin/people/{}/edit",
                ids::PERSON_SIDR_AMINA
            ),
            &director,
        )
        .await;
    assert_eq!(people.status, StatusCode::OK);
    assert!(
        people
            .body
            .contains(&format!("end-{}", ids::MEMBERSHIP_SIDR_AMINA_TEACHER))
    );
    assert!(
        people.body.contains("إنهاء الدور")
            && people
                .body
                .contains("سيفقد الشخص الوصول المرتبط بهذا الدور")
    );
    assert!(
        people.body.contains("data-reason"),
        "the reason field the dialog requires"
    );

    // Without a reason: refused, nothing changes.
    let blank = site
        .form(
            &end_path("director", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
            &director,
            "reason=+",
        )
        .await;
    assert_eq!(blank.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(blank.body.contains("اكتب السبب"));
    assert_eq!(
        site.get("/s/sidr/teacher/", &amina_teacher).await.status,
        StatusCode::OK
    );

    let ended = site
        .form(
            &end_path("director", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
            &director,
            MEMBERSHIP_BODY,
        )
        .await;
    assert_eq!(ended.status, StatusCode::SEE_OTHER, "{}", ended.body);
    assert!(
        ended
            .header("location")
            .ends_with("admin/people?notice=membership-ended")
    );
    let after = site.get(&ended.header("location"), &director).await;
    assert!(after.body.contains("انتهى الدور."));

    // The teacher's next request is refused with the Arabic page and nothing of the home.
    let refused = site.get("/s/sidr/teacher/", &amina_teacher).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(
        refused.body.contains("تعذّر فتح هذه الصفحة") && !refused.body.contains("الحصة القادمة")
    );
    assert!(
        refused.body.contains(r#"href="/choose""#),
        "and a way back to what remains"
    );
    // The same person's guardian context still works, and the chooser sends her straight to it.
    let token = bare(&amina_teacher);
    let me = site.api(Method::GET, "/api/v1/me", &token, None).await;
    let contexts: Vec<String> = me.json()["memberships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["role"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(contexts, ["guardian"]);
    let choose = site.get("/choose", &amina_teacher).await;
    assert_eq!(
        (choose.status, choose.header("location").as_str()),
        (StatusCode::SEE_OTHER, "/s/sidr/guardian/")
    );
    let guardian_context = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{}/context", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN),
            &token,
            None,
        )
        .await;
    assert_eq!(guardian_context.status, StatusCode::OK);

    // One audit event with actor, reason and time; ending again is refused.
    let row = site
        .db
        .owner
        .query_one(
            "SELECT count(*), min(reason), min(actor_membership_id::text) FROM audit_events WHERE action = 'membership.ended'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(
        row.get::<_, Option<String>>(1).as_deref(),
        Some("انتهاء العقد")
    );
    assert_eq!(
        row.get::<_, Option<String>>(2),
        Some(ids::MEMBERSHIP_SIDR_DIRECTOR.to_string())
    );
    let twice = site
        .form(
            &end_path("director", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
            &director,
            MEMBERSHIP_BODY,
        )
        .await;
    assert_eq!(twice.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(twice.body.contains("ليس نشِطًا"));

    // Only people who manage roles may end one; another school's membership is not found.
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let denied = site
        .form(
            &end_path("guardian", ids::MEMBERSHIP_SIDR_YUSUF),
            &guardian,
            MEMBERSHIP_BODY,
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    let foreign = site
        .form(
            &end_path("director", ids::MEMBERSHIP_NOUR_YUSUF),
            &director,
            MEMBERSHIP_BODY,
        )
        .await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_last_manager_cannot_be_removed_and_the_page_explains_why_in_arabic() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let refused = site
        .form(
            &end_path("director", ids::MEMBERSHIP_SIDR_DIRECTOR),
            &director,
            MEMBERSHIP_BODY,
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert!(
        refused
            .body
            .contains("لا يمكن إنهاء هذا الدور لأن المدرسة تحتاج دائمًا إلى من يدير الأدوار")
    );
    // Nothing changed: the director still has the school, and no event was written.
    assert_eq!(
        site.get("/s/sidr/director/", &director).await.status,
        StatusCode::OK
    );
    let events: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE action = 'membership.ended'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(events, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ending_all_sessions_of_a_person_signs_them_out_everywhere() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let phone = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let laptop = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let path = format!(
        "/s/sidr/director/admin/memberships/{}/end-sessions",
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER
    );

    let no_reason = site.form(&path, &director, "reason=").await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        site.get("/s/sidr/teacher/", &phone).await.status,
        StatusCode::OK
    );

    let done = site
        .form(
            &path,
            &director,
            "reason=%D9%81%D9%82%D8%AF%D8%A7%D9%86+%D8%A7%D9%84%D9%87%D8%A7%D8%AA%D9%81",
        )
        .await;
    assert_eq!(done.status, StatusCode::SEE_OTHER);
    assert!(done.header("location").ends_with("?notice=sessions-ended"));
    assert!(
        site.get(&done.header("location"), &director)
            .await
            .body
            .contains("أُنهيت جلسات الشخص")
    );
    for cookie in [&phone, &laptop] {
        assert_eq!(
            site.get("/s/sidr/teacher/", cookie).await.status,
            StatusCode::SEE_OTHER,
            "sent to sign in"
        );
    }
    assert_eq!(
        site.get("/s/sidr/director/", &director).await.status,
        StatusCode::OK,
        "the director is untouched"
    );
    // A teacher may not do it.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let denied_path = format!(
        "/s/sidr/teacher/admin/memberships/{}/end-sessions",
        ids::MEMBERSHIP_SIDR_YUSUF
    );
    assert_eq!(
        site.form(&denied_path, &teacher, "reason=abc").await.status,
        StatusCode::FORBIDDEN
    );
}

// ---------------------------------------------------------------------------------------------
// US5: ending a role and sessions (API), and the audit trail (web and API)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_ends_a_role_with_the_same_rules_and_maps_the_last_manager_to_409() {
    let Some(site) = site().await else { return };
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let amina = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let base = format!(
        "/api/v1/m/{}/admin/memberships",
        ids::MEMBERSHIP_SIDR_DIRECTOR
    );
    let reason = json!({"reason": "انتهاء العقد"});

    // The last manager: 409 with the stable code and the Arabic explanation; nothing changes.
    let refused = site
        .api(
            Method::POST,
            &format!("{base}/{}/end", ids::MEMBERSHIP_SIDR_DIRECTOR),
            &director,
            Some(reason.clone()),
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(refused.json()["code"], "last_manager");
    assert!(
        refused.json()["title"]
            .as_str()
            .unwrap()
            .contains("من يدير الأدوار")
    );
    assert_eq!(refused.header("content-type"), "application/problem+json");

    // A reason is required (422), a role of another school does not exist (404), a teacher may not (403).
    let target = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let r = site
        .api(
            Method::POST,
            &format!("{base}/{target}/end"),
            &director,
            Some(json!({"reason": "x"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.json()["errors"]["reason"].is_string());
    let future = json!({"reason": "انتهاء العقد", "ends_on": "2999-01-01"});
    let r = site
        .api(
            Method::POST,
            &format!("{base}/{target}/end"),
            &director,
            Some(future),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.json()["errors"]["ends_on"].is_string());
    let foreign = format!("{base}/{}/end", ids::MEMBERSHIP_NOUR_YUSUF);
    assert_eq!(
        site.api(Method::POST, &foreign, &director, Some(reason.clone()))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let teacher_path = format!(
        "/api/v1/m/{target}/admin/memberships/{}/end",
        ids::MEMBERSHIP_SIDR_YUSUF
    );
    assert_eq!(
        site.api(Method::POST, &teacher_path, &amina, Some(reason.clone()))
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    let ok = site
        .api(
            Method::POST,
            &format!("{base}/{target}/end"),
            &director,
            Some(reason),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
    let m = ok.json();
    assert_eq!(m["membership_id"], json!(target));
    assert_eq!(
        (m["status"].as_str().unwrap(), m["role"].as_str().unwrap()),
        ("ended", "teacher")
    );
    assert!(m["ends_on"].is_string());
    // Her token still works for what remains, and refuses the ended role.
    let ended_home = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{target}/home"),
            &amina,
            None,
        )
        .await;
    assert_eq!(ended_home.status, StatusCode::FORBIDDEN);
    let guardian_path = format!("/api/v1/m/{}/context", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN);
    assert_eq!(
        site.api(Method::GET, &guardian_path, &amina, None)
            .await
            .status,
        StatusCode::OK
    );

    // End all sessions: 204, and the token is refused at once (401).
    let end_sessions = format!(
        "{base}/{}/end-sessions",
        ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN
    );
    let blank = site
        .api(
            Method::POST,
            &end_sessions,
            &director,
            Some(json!({"reason": ""})),
        )
        .await;
    assert_eq!(blank.status, StatusCode::UNPROCESSABLE_ENTITY);
    let done = site
        .api(
            Method::POST,
            &end_sessions,
            &director,
            Some(json!({"reason": "فقدان الهاتف"})),
        )
        .await;
    assert_eq!(done.status, StatusCode::NO_CONTENT);
    assert_eq!(
        site.api(Method::GET, "/api/v1/me", &amina, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_audit_trail_lists_who_when_and_why_and_filters_on_web_and_api() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    site.form(
        &end_path("director", ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        &director,
        MEMBERSHIP_BODY,
    )
    .await;

    let page = site.get("/s/sidr/director/admin/audit", &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("سجلّ التدقيق"));
    assert!(page.body.contains("إنهاء دور"), "the action in words");
    assert!(page.body.contains("ليلى بن علي"), "who did it");
    assert!(page.body.contains("أمينة بوزيد"), "to whom");
    assert!(page.body.contains("انتهاء العقد"), "why");

    // Filters: by action, by person, by date; an impossible one finds nothing and says so.
    let by_action = site
        .get(
            "/s/sidr/director/admin/audit?action=membership.ended",
            &director,
        )
        .await;
    let (_, rows) = by_action
        .body
        .split_once("data-testid=\"audit-rows\"")
        .expect("filtered results");
    assert!(rows.contains("انتهاء العقد") && !rows.contains("تهيئة فضاء المدرسة"));
    let by_person = site
        .get(
            &format!(
                "/s/sidr/director/admin/audit?person_id={}",
                ids::PERSON_SIDR_AMINA
            ),
            &director,
        )
        .await;
    assert!(by_person.body.contains("انتهاء العقد"));
    let other = site
        .get(
            &format!(
                "/s/sidr/director/admin/audit?person_id={}",
                ids::PERSON_SIDR_YUSUF
            ),
            &director,
        )
        .await;
    assert!(!other.body.contains("انتهاء العقد"));
    let future = site
        .get("/s/sidr/director/admin/audit?from=2999-01-01", &director)
        .await;
    assert!(future.body.contains("لا توجد أحداث مطابقة"));
    let bad_date = site
        .get("/s/sidr/director/admin/audit?from=yesterday", &director)
        .await;
    assert_eq!(bad_date.status, StatusCode::OK);
    assert!(bad_date.body.contains("أدخل تاريخًا صحيحًا"));

    // Who may read it: the people who manage roles, nobody else, and never another school's rows.
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert_eq!(
        site.get("/s/sidr/guardian/admin/audit", &guardian)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let yusuf = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let plain_admin = site.get("/s/sidr/administrator/admin/audit", &yusuf).await;
    assert_eq!(
        plain_admin.status,
        StatusCode::FORBIDDEN,
        "an administrator needs manage_roles"
    );
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let nour_trail = site.get("/s/nour/director/admin/audit", &nour).await;
    assert_eq!(nour_trail.status, StatusCode::OK);
    assert!(
        !nour_trail.body.contains("انتهاء العقد"),
        "the other school's trail never shows Sidr's events"
    );

    // The API: the same rows as JSON, newest first, with the filters and a cursor.
    let base = format!("/api/v1/m/{}/admin/audit", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let all = site.api(Method::GET, &base, &token, None).await;
    assert_eq!(all.status, StatusCode::OK);
    let items = all.json()["items"].as_array().unwrap().clone();
    assert_eq!(items[0]["action"], "membership.ended", "newest first");
    assert_eq!(items[0]["actor_name"], "ليلى بن علي");
    assert_eq!(items[0]["reason"], "انتهاء العقد");
    assert_eq!(items[0]["changes"]["status"], json!(["active", "ended"]));
    assert!(items[0]["occurred_at"].is_string() && items[0]["entity_id"].is_string());
    assert!(all.json()["next_cursor"].is_null());
    let filter = format!(
        "{base}?action=membership.ended&person_id={}",
        ids::PERSON_SIDR_AMINA
    );
    let filtered = site.api(Method::GET, &filter, &token, None).await;
    assert_eq!(filtered.json()["items"].as_array().unwrap().len(), 1);
    let none = site
        .api(
            Method::GET,
            &format!("{base}?from=2999-01-01"),
            &token,
            None,
        )
        .await;
    assert_eq!(none.json()["items"], json!([]));
    let bad = site
        .api(Method::GET, &format!("{base}?from=nope"), &token, None)
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        site.api(Method::GET, &base, "", None).await.status,
        StatusCode::UNAUTHORIZED
    );
    let guardian_token = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let guardian_path = format!(
        "/api/v1/m/{}/admin/audit",
        ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN
    );
    assert_eq!(
        site.api(Method::GET, &guardian_path, &guardian_token, None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}
