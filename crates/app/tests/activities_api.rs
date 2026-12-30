//! The activities JSON API over HTTP (047 T010, T019; contracts/openapi.yaml): every operation of
//! milestone 1 with the bodies the phones send, and the properties they require of each answer.
//!
//! The database suite skips without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::seed::ids;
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

impl Site {
    async fn call(&self, method: Method, path: &str, token: &str, body: Option<Value>) -> Reply {
        self.api(method, &format!("/api/v1/m/{path}"), token, body).await
    }
}

use axum::http::Method as M;
use serde_json::json;

/// The required properties of a contract schema, as `name:kind`, the kind being the JSON type. The
/// phones decode strictly: a missing or null required property is a screen that does not load.
fn has(value: &Value, fields: &str) {
    for field in fields.split_whitespace() {
        let (name, kind) = field.split_once(':').unwrap();
        let v = &value[name];
        let ok = match kind {
            "s" => v.is_string(),
            "i" => v.is_i64(),
            "b" => v.is_boolean(),
            "a" => v.is_array(),
            _ => unreachable!("{kind}"),
        };
        assert!(ok, "{name} ({kind}) in {value}");
    }
}

const SUMMARY: &str = "id:s name:s place:s day:s state:s invited:i";
const ACTIVITY: &str = "id:s name:s place:s day:s state:s invited:i starts:s ends:s consent_required:b declined:i students:a supervisors:a can_record:b";

#[tokio::test]
async fn every_activity_operation_answers_as_the_contract_says() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(m).await;
    let at = |p: &str| format!("{m}/activities{p}");

    let o = site.call(M::GET, &at("/options"), &t, None).await;
    assert_eq!(o.status, StatusCode::OK, "{}", o.body);
    let o = o.json();
    has(&o, "groups:a students:a supervisors:a");
    has(&o["groups"][0], "id:s label:s students:i");
    has(&o["students"][0], "id:s name:s group:s");
    has(&o["supervisors"][0], "person_id:s name:s kind:s kind_label:s");
    let day: String = site.db.owner.query_one("SELECT (current_date + 7)::text", &[]).await.unwrap().get(0);

    // What the phones send: empty optional texts, no deadline when no approval is asked.
    for consent in [true, false] {
        let mut input = json!({
            "client_id": new_id(), "name": "زيارة", "place": "الحديقة", "day": day, "starts": "09:00", "ends": "11:00",
            "description": "", "bring": "", "consent_required": consent,
            "group_ids": [o["groups"][0]["id"]], "student_ids": [], "supervisors": [{"person_id": o["supervisors"][0]["person_id"]}],
        });
        if consent {
            input["reply_by"] = json!(day);
        }
        let made = site.call(M::POST, &at(""), &t, Some(input.clone())).await;
        assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
        let made = made.json();
        has(&made, ACTIVITY);
        has(&made["supervisors"][0], "id:s person_id:s name:s kind:s kind_label:s reply:s clashing_sessions:a clash_labels:a");
        let id = made["id"].as_str().unwrap().to_string();
        let changed = site.call(M::PUT, &at(&format!("/{id}")), &t, Some(input)).await;
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);

        let published = site.call(M::POST, &at(&format!("/{id}/publish")), &t, None).await;
        assert_eq!(published.status, StatusCode::OK, "{}", published.body);
        has(&published.json(), ACTIVITY);
        let page = site.call(M::GET, &at(&format!("/{id}")), &t, None).await.json();
        has(&page, ACTIVITY);
        let pupil = page["students"][0].clone();
        has(&pupil, "student_id:s name:s birth_date:s group:s answer:s guardians:a no_guardian:b adult:b");
        assert_eq!(pupil["answer"], if consent { "none" } else { "not_asked" });

        let mut answer = json!({"client_id": new_id(), "student_id": pupil["student_id"], "answer": "agree", "note": "", "channel": "phone"});
        if let Some(g) = pupil["guardians"][0]["id"].as_str() {
            answer["guardian_id"] = json!(g);
        }
        let recorded = site.call(M::POST, &at(&format!("/{id}/answers")), &t, Some(answer)).await;
        if consent {
            assert_eq!(recorded.status, StatusCode::OK, "{}", recorded.body);
            has(&recorded.json(), ACTIVITY);
        } else {
            assert_eq!(recorded.status, StatusCode::CONFLICT, "{}", recorded.body);
        }
        // A published activity is not discarded.
        assert_eq!(site.call(M::DELETE, &at(&format!("/{id}")), &t, None).await.status, StatusCode::CONFLICT);
        let pdf = site.call(M::POST, &at(&format!("/{id}/print")), &t, Some(json!({"scope": "invited", "phones": true}))).await;
        assert_eq!((pdf.status, pdf.header("content-type").as_str()), (StatusCode::OK, "application/pdf"), "{}", pdf.body);
    }

    let list = site.call(M::GET, &at("?view=upcoming"), &t, None).await.json();
    has(&list, "items:a views:a total:i");
    has(&list["items"][0], SUMMARY);
    has(&list["views"][0], "key:s count:i");
    let print = json!({"view": "upcoming", "filters": {}, "ids": [], "all": false});
    let pdf = site.call(M::POST, &at("/print"), &t, Some(print)).await;
    assert_eq!((pdf.status, pdf.header("content-type").as_str()), (StatusCode::OK, "application/pdf"), "{}", pdf.body);

    let draft = json!({"client_id": new_id(), "name": "مسودة", "place": "القاعة", "day": day, "starts": "09:00", "ends": "10:00",
        "consent_required": false, "group_ids": [], "student_ids": [], "supervisors": []});
    let draft = site.call(M::POST, &at(""), &t, Some(draft)).await.json();

    // The page's own «publish» on a draft with nobody says so on its form.
    let slug: String = site.db.owner.query_one("SELECT slug::text FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let page = format!("/s/{slug}/director/office/activities/{}/publish", draft["id"].as_str().unwrap());
    let refused = site.form(&page, &site.cookie_for(m).await, &[]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    assert!(refused.body.contains("data-kind=\"error\""), "{}", refused.body);

    let gone = site.call(M::DELETE, &at(&format!("/{}", draft["id"].as_str().unwrap())), &t, None).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);

    let bad = json!({"client_id": new_id(), "name": "", "place": "", "day": "", "starts": "", "ends": "",
        "consent_required": false, "group_ids": [], "student_ids": [], "supervisors": []});
    let bad = site.call(M::POST, &at(""), &t, Some(bad)).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", bad.body);
    assert!(bad.json()["errors"]["name"].is_string(), "{}", bad.body);

    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let tt = site.token_for(teacher).await;
    assert_eq!(site.call(M::GET, &format!("{teacher}/activities"), &tt, None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.call(M::GET, &at(""), "not-a-token", None).await.status, StatusCode::UNAUTHORIZED);
}

const FAMILY: &str = "notice_id:s student_id:s child_name:s activity_id:s title:s name:s place:s day:s starts:s ends:s consent_required:b state:s can_answer:b";

/// US2 over HTTP: the direction invites once and reminds; the guardian finds the invitation on Home,
/// the child's page and the API, never in الرسائل, and answers it.
#[tokio::test]
async fn a_family_is_invited_and_answers_on_the_web_and_in_the_app() {
    let Some(site) = site().await else { return };
    // 002's fixtures verify no link; only a verified link is a recipient.
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE school_id = $2 AND verified_at IS NULL AND ends_on IS NULL",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    let (director, mother) = (ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN);
    let (dt, gt) = (site.token_for(director).await, site.token_for(mother).await);
    let salma = access_tests::seed::students::ids::STUDENT_SALMA;
    let day: String = site.db.owner.query_one("SELECT (current_date + 7)::text", &[]).await.unwrap().get(0);
    let input = json!({
        "client_id": new_id(), "name": "زيارة الحديقة", "place": "الحامة", "day": day, "starts": "09:00", "ends": "11:00",
        "consent_required": true, "reply_by": day, "group_ids": [], "student_ids": [salma], "supervisors": [],
    });
    let made = site.call(M::POST, &format!("{director}/activities"), &dt, Some(input)).await.json();
    let id = made["id"].as_str().unwrap().to_string();
    let at = |p: &str| format!("{director}/activities/{id}{p}");
    assert_eq!(site.call(M::POST, &at("/publish"), &dt, None).await.status, StatusCode::OK);

    let invited = site.call(M::POST, &at("/invitations"), &dt, None).await;
    assert_eq!(invited.status, StatusCode::OK, "{}", invited.body);
    let invited = invited.json();
    has(&invited, "sent:i can_invite:b can_remind:b");
    assert_eq!((invited["sent"].as_i64(), invited["can_invite"].as_bool(), invited["can_remind"].as_bool()), (Some(1), Some(false), Some(true)));
    assert_eq!(site.call(M::POST, &at("/invitations"), &dt, None).await.json()["sent"], 0);
    assert_eq!(site.call(M::POST, &at("/reminders"), &dt, None).await.json()["sent"], 1);
    assert_eq!(site.count("inbox_reminders").await, 1);

    let slug: String = site.db.owner.query_one("SELECT slug::text FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let cookie = site.cookie_for(mother).await;
    let home = site.get(&format!("/s/{slug}/guardian/"), &cookie).await;
    assert!(home.body.contains("activity-cards") && home.body.contains("زيارة الحديقة"), "{}", home.body);
    // 005 FR-033, 012 FR-023: what waits for an answer comes under the child's day.
    let at = ["data-block=\"today\"", "class=\"fam-acts\"", "data-block=\"activities\"", "data-block=\"next-day\""].map(|b| home.body.find(b).unwrap_or_else(|| panic!("{b}")));
    assert!(at.is_sorted(), "{at:?}");
    let child = site.get(&format!("/s/{slug}/guardian/child/{salma}"), &cookie).await;
    assert!(child.body.contains("child-activities"), "{}", child.body);
    let inbox = site.get(&format!("/s/{slug}/guardian/inbox"), &cookie).await;
    assert!(!inbox.body.contains("زيارة الحديقة"), "an invitation is never in the messages");

    let list = site.call(M::GET, &format!("{mother}/activities/invitations?state=open"), &gt, None).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    let item = list.json()["items"][0].clone();
    has(&item, FAMILY);
    let notice = item["notice_id"].as_str().unwrap().to_string();

    let said = json!({"client_id": new_id(), "answer": "agree", "note": "سآتي لأخذها"});
    let answered = site.call(M::POST, &format!("{mother}/activities/invitations/{notice}/answer"), &gt, Some(said.clone())).await;
    assert_eq!(answered.status, StatusCode::OK, "{}", answered.body);
    has(&answered.json(), "answer:s note:s");

    let page = format!("/s/{slug}/guardian/activities/{notice}");
    let shown = site.get(&page, &cookie).await;
    assert!(shown.body.contains("سآتي لأخذها"), "{}", shown.body);
    // FR-032: the answer and one action to change it; the question is folded in it.
    let folded = shown.body.find("<details class=\"stack\" data-testid=\"activity-change\">").expect("closed until asked");
    assert!(shown.body.contains("تغيير الردّ") && shown.body.find("هل توافق على مشاركة").expect("the question") > folded, "{}", shown.body);
    // A card's button carries no note: the written one stays.
    let posted = site.form(&format!("{page}/answer"), &cookie, &[("client_id", &new_id().to_string()), ("answer", "decline")]).await;
    assert_eq!(posted.status, StatusCode::SEE_OTHER, "{}", posted.body);
    let kept: String = site.db.owner.query_one("SELECT note FROM activity_answers ORDER BY at DESC, id DESC LIMIT 1", &[]).await.unwrap().get(0);
    assert_eq!(kept, "سآتي لأخذها");
    let home = site.get(&format!("/s/{slug}/guardian/"), &cookie).await;
    assert!(home.body.contains("activity-answered") && !home.body.contains("activity-cards"), "an answered invitation is one line: {}", home.body);

    // The direction has no family page, and a guardian none of the direction's operations.
    assert_eq!(site.get(&format!("/s/{slug}/director/activities/{notice}"), &site.cookie_for(director).await).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.call(M::POST, &format!("{mother}/activities/{id}/invitations"), &gt, None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.call(M::GET, &format!("{director}/activities/invitations"), &dt, None).await.status, StatusCode::FORBIDDEN);
    let shown = site.get(&format!("/s/{slug}/director/office/activities/{id}?notice=invited&count=1"), &site.cookie_for(director).await).await;
    assert!(shown.body.contains("دعوة") && shown.status == StatusCode::OK, "{}", shown.body);
}

/// US5 over HTTP: reading the next steps sends nothing; running them invites, asks and creates the
/// groups once, however often they are run.
#[tokio::test]
async fn the_next_steps_are_proposed_and_run_once() {
    let Some(site) = site().await else { return };
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE school_id = $2 AND verified_at IS NULL AND ends_on IS NULL",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute("INSERT INTO conversation_settings (school_id, group_chat_enabled, notice_discussions_enabled) VALUES ($1, true, false)", &[&ids::SIDR])
        .await
        .unwrap();
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(director).await;
    let day: String = site.db.owner.query_one("SELECT (current_date + 7)::text", &[]).await.unwrap().get(0);
    let input = json!({
        "client_id": new_id(), "name": "زيارة الحديقة", "place": "الحامة", "day": day, "starts": "09:00", "ends": "11:00",
        "consent_required": true, "reply_by": day, "group_ids": [], "student_ids": [access_tests::seed::students::ids::STUDENT_SALMA],
        "supervisors": [{"person_id": ids::PERSON_SIDR_AMINA}],
    });
    let id = site.call(M::POST, &format!("{director}/activities"), &t, Some(input)).await.json()["id"].as_str().unwrap().to_string();
    let at = |p: &str| format!("{director}/activities/{id}{p}");
    let slug: String = site.db.owner.query_one("SELECT slug::text FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let cookie = site.cookie_for(director).await;
    let web = format!("/s/{slug}/director/office/activities/{id}");

    // Publishing from the page leads to the proposed steps.
    let published = site.form(&format!("{web}/publish"), &cookie, &[]).await;
    assert_eq!(published.status, StatusCode::SEE_OTHER, "{}", published.body);
    let page = site.get(&format!("{web}/next"), &cookie).await;
    assert!(page.status == StatusCode::OK && page.body.contains("activity-next"), "{}", page.body);

    let steps = site.call(M::GET, &at("/next"), &t, None).await;
    assert_eq!(steps.status, StatusCode::OK, "{}", steps.body);
    has(&steps.json(), "invite:i invite_unreachable:i ask:i ask_unreachable:i supervisors_group:b families_group:b");
    assert_eq!((steps.json()["invite"].as_i64(), steps.json()["ask"].as_i64()), (Some(1), Some(1)));
    assert_eq!(site.count("inbox_child_items").await, 0, "reading sends nothing");

    let all = json!({"invite": true, "ask": true, "supervisors_group": true, "families_group": true});
    for _ in 0..2 {
        let done = site.call(M::POST, &at("/next"), &t, Some(all.clone())).await;
        assert_eq!(done.status, StatusCode::OK, "{}", done.body);
        let done = done.json();
        assert_eq!(done["groups"].as_array().unwrap().len(), 2, "{done}");
        assert_eq!(done["new_groups"], json!([]));
    }
    assert_eq!(site.count("inbox_child_items").await, 1);
    let groups = site.get(&format!("{web}?tab=conversation"), &cookie).await;
    assert!(groups.body.contains("activity-groups") && groups.body.contains("/conversations/"), "{}", groups.body);
}

/// FR-033 on the web: an answer in one post from the list, back to the same view and search; the sheet has the
/// numbers with the contact permission only; a pupil whose guardians are unverified says so and leads to them.
#[tokio::test]
async fn the_direction_records_an_answer_from_the_list() {
    let Some(site) = site().await else { return };
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(director).await;
    let salma = access_tests::seed::students::ids::STUDENT_SALMA;
    let amine = access_tests::seed::students::ids::STUDENT_AMINE;
    // Amine's guardians are verified, Salma's are not.
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE school_id = $2 AND student_id = $3 AND verified_at IS NULL AND ends_on IS NULL",
            &[&director, &ids::SIDR, &amine],
        )
        .await
        .unwrap();
    let day: String = site.db.owner.query_one("SELECT (current_date + 7)::text", &[]).await.unwrap().get(0);
    let input = json!({
        "client_id": new_id(), "name": "زيارة المتحف", "place": "الحامة", "day": day, "starts": "09:00", "ends": "11:00",
        "consent_required": true, "reply_by": day, "group_ids": [], "student_ids": [salma, amine], "supervisors": [],
    });
    let id = site.call(M::POST, &format!("{director}/activities"), &t, Some(input)).await.json()["id"].as_str().unwrap().to_string();
    assert_eq!(site.call(M::POST, &format!("{director}/activities/{id}/publish"), &t, None).await.status, StatusCode::OK);
    let slug: String = site.db.owner.query_one("SELECT slug::text FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let cookie = site.cookie_for(director).await;
    let page = format!("/s/{slug}/director/office/activities/{id}");
    let list = format!("{page}?view=unanswered");

    let shown = site.get(&list, &cookie).await;
    let action = format!("{page}/students/{amine}/answer?view=unanswered");
    let body = shown.body.replace("&#38;", "&");
    let forms: Vec<&str> = body.split("<form method=\"post\" action=\"").skip(1).filter(|f| f.starts_with(&action)).collect();
    assert_eq!(forms.len(), 2, "approval and refusal: {body}");
    assert!(body.contains("سجّل موافقة") && body.contains("سجّل رفضًا"));
    assert!(body.contains("لا وليّ أمر موثّق") && body.contains(&format!("/students/{salma}?tab=guardians")));
    let field = |form: &str, name: &str| -> String {
        let from = form.find(&format!("name=\"{name}\" value=\"")).unwrap() + name.len() + 15;
        form[from..][..form[from..].find('"').unwrap()].to_string()
    };
    let agree = forms.iter().find(|f| field(f, "answer") == "agree").expect("approval");
    let fields = ["client_id", "answer", "guardian", "channel"].map(|name| (name, field(agree, name)));
    let sent: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
    for _ in 0..2 {
        // A double tap is one answer.
        let saved = site.form(&action, &cookie, &sent).await;
        assert_eq!((saved.status, saved.header("location")), (StatusCode::SEE_OTHER, format!("{list}&notice=answered")), "{}", saved.body);
    }
    let rows = site.db.owner.query("SELECT answer, channel FROM activity_answers WHERE student_id = $1 AND activity_id = $2", &[&amine, &id.parse::<Uuid>().unwrap()]).await.unwrap();
    let saved: Vec<(String, String)> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
    assert_eq!(saved, vec![("agree".to_string(), "phone".to_string())]);
    let after = site.get(&list, &cookie).await.body;
    assert!(!after.contains(&format!("/students/{amine}/answer")), "answered: no longer in the view");

    // The sheet shows the numbers to those who may read them, and goes back to the view.
    let sheet = site.get(&action, &cookie).await.body;
    assert!(sheet.contains("activity-calls") && sheet.contains("href=\"tel:+") && sheet.contains(&format!("href=\"{list}\"")), "{sheet}");
    let yusuf = site.get(&action.replace("/director/", "/administrator/"), &site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await).await;
    assert_eq!(yusuf.status, StatusCode::OK);
    assert!(!yusuf.body.contains("tel:") && !yusuf.body.contains("activity-calls"));
}
