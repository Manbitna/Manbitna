//! User story 3 of feature 003 over HTTP, against the real router, templates and migrations (T059, T060;
//! quickstart V6, V7): groups, rosters, teaching assignments, memberships and transfers on the JSON API and
//! on the pages, for the office, a teacher and the roles that get nothing.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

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
        .layer(axum::Extension(services));
    Some(Site { app, db })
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

use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use serde_json::json;

const DIRECTOR: &str = "/s/sidr/director/office/groups";
const TEACHER: &str = "/s/sidr/teacher/groups";

fn api(membership: Uuid, path: &str) -> String {
    format!("/api/v1/m/{membership}{path}")
}

/// Sidr students (`enrolled`) in none of the given groups, by school number.
async fn free_students(site: &Site, not_in: &[Uuid], n: i64) -> Vec<Uuid> {
    site.db
        .owner
        .query(
            "SELECT s.id FROM students s WHERE s.school_id = $1 AND s.status = 'enrolled' \
               AND NOT EXISTS (SELECT 1 FROM group_enrolments e WHERE e.student_id = s.id AND e.group_id = ANY ($2)) \
             ORDER BY s.school_number LIMIT $3",
            &[&ids::SIDR, &not_in, &n],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

fn iso(offset: i64) -> String {
    (chrono::Utc::now().date_naive() + chrono::Duration::days(offset)).to_string()
}

fn problem_code(reply: &Reply) -> String {
    reply.json()["code"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

// ---------------------------------------------------------------------------------------------
// The API

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_academic_year_group_can_schedule_in_two_terms_with_the_same_id() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(m).await;
    let groups_path = api(m, "/groups");
    let create = |year| json!({"programme_id": cal::SIDR_ARABIC, "academic_year_id": year, "label": "مجموعة السنة"});

    let foreign = site
        .api(
            Method::POST,
            &groups_path,
            &token,
            Some(create(cal::NOUR_YEAR)),
        )
        .await;
    assert_eq!(foreign.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(foreign.json()["errors"]["academic_year_id"].is_string());

    let created = site
        .api(
            Method::POST,
            &groups_path,
            &token,
            Some(create(cal::SIDR_YEAR)),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let group = created.json();
    assert_eq!(group["academic_year_id"], cal::SIDR_YEAR.to_string());
    assert!(group["term_id"].is_null());

    let legacy = site
        .api(
            Method::GET,
            &api(m, &format!("/groups/{}", gid::SIDR_ARABIC_BEGINNERS)),
            &token,
            None,
        )
        .await;
    assert_eq!(legacy.status, StatusCode::OK, "{}", legacy.body);
    let legacy = legacy.json();
    assert_eq!(legacy["term_id"], cal::SIDR_TERM_1.to_string());
    assert_ne!(legacy["active_until"], group["active_until"]);

    let changes_path = api(m, "/session-changes");
    let change = |date| {
        json!({
            "kind": "add", "reason": "حصة إضافية للمجموعة", "group_id": group["id"], "session_date": date,
            "start_time": "10:00", "end_time": "10:30"
        })
    };
    for day in [iso(2), legacy["active_until"].as_str().unwrap().to_owned()] {
        let draft = site
            .api(Method::POST, &changes_path, &token, Some(change(day)))
            .await;
        assert_eq!(draft.status, StatusCode::CREATED, "{}", draft.body);
    }

    let outside = site
        .api(
            Method::POST,
            &changes_path,
            &token,
            Some(change(group["active_until"].as_str().unwrap().to_owned())),
        )
        .await;
    assert_eq!(outside.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(outside.json()["errors"]["session_date"].is_string());

    let mut invalid_dates = create(cal::SIDR_YEAR);
    invalid_dates["active_from"] = json!(iso(12));
    invalid_dates["active_until"] = json!(iso(11));
    let invalid = site
        .api(Method::POST, &groups_path, &token, Some(invalid_dates))
        .await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(invalid.json()["errors"]["active_until"].is_string());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_runs_a_group_through_the_api_with_the_capacity_override_a_transfer_and_an_archive()
 {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(m).await;
    let free = free_students(
        &site,
        &[gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_QURAN_CIRCLE],
        3,
    )
    .await;

    // Create: 201 with the contract's Group, no student yet.
    let created = site
        .api(Method::POST, &api(m, "/groups"), &token, Some(json!({"programme_id": cal::SIDR_ARABIC, "term_id": cal::SIDR_TERM_1, "label": "مجموعة الواجهة", "capacity": 1})))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let group = created.json();
    let gid_new = group["id"].as_str().unwrap().to_string();
    assert_eq!(
        (
            group["label"].as_str(),
            group["capacity"].as_i64(),
            group["student_count"].as_i64(),
            group["archived"].as_bool()
        ),
        (Some("مجموعة الواجهة"), Some(1), Some(0), Some(false))
    );
    assert_eq!(group["programme_name"], "العربية");
    // A duplicate label in the same term and programme is a validation error on the field.
    let dup = site
        .api(Method::POST, &api(m, "/groups"), &token, Some(json!({"programme_id": cal::SIDR_ARABIC, "term_id": cal::SIDR_TERM_1, "label": "مجموعة الواجهة"})))
        .await;
    assert_eq!(
        (dup.status, problem_code(&dup).as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, "validation_failed")
    );
    assert!(dup.json()["errors"]["label"].is_string());

    // Add: the first fits, the second is 409 capacity_exceeded with can_override, then goes through with a reason.
    let add = |student: Uuid, on: String, reason: Option<&str>| {
        let mut body = json!({"student_id": student, "starts_on": on});
        if let Some(r) = reason {
            body["capacity_override_reason"] = json!(r);
        }
        (api(m, &format!("/groups/{gid_new}/enrolments")), body)
    };
    let (path, body) = add(free[0], iso(0), None);
    let first = site.api(Method::POST, &path, &token, Some(body)).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let first = first.json();
    assert_eq!(
        (first["group_label"].as_str(), first["student_id"].as_str()),
        (Some("مجموعة الواجهة"), Some(free[0].to_string().as_str()))
    );
    assert!(first["capacity_override_reason"].is_null());
    let (path, body) = add(free[1], iso(0), None);
    let full = site.api(Method::POST, &path, &token, Some(body)).await;
    assert_eq!(
        (full.status, problem_code(&full).as_str()),
        (StatusCode::CONFLICT, "capacity_exceeded")
    );
    assert_eq!(full.json()["can_override"], true);
    let (path, body) = add(free[1], iso(0), Some("ab"));
    let short = site.api(Method::POST, &path, &token, Some(body)).await;
    assert_eq!(
        short.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "a reason that is too short is a validation error: {}",
        short.body
    );
    let (path, body) = add(free[1], iso(0), Some("طلب خاص من الإدارة"));
    let over = site.api(Method::POST, &path, &token, Some(body)).await;
    assert_eq!(over.status, StatusCode::CREATED, "{}", over.body);
    assert_eq!(over.json()["capacity_override_reason"], "طلب خاص من الإدارة");
    // A start in the past: 422 effective_date_in_past, nothing written.
    let (path, body) = add(free[2], iso(-1), None);
    let past = site.api(Method::POST, &path, &token, Some(body)).await;
    assert_eq!(
        (past.status, problem_code(&past).as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, "effective_date_in_past")
    );
    assert!(past.json()["errors"]["starts_on"].is_string());
    // The same student twice over the same dates: 409 enrolment_overlap.
    let (path, body) = add(free[0], iso(2), Some("سبب كافٍ"));
    let twice = site.api(Method::POST, &path, &token, Some(body)).await;
    assert_eq!(
        (twice.status, problem_code(&twice).as_str()),
        (StatusCode::CONFLICT, "enrolment_overlap")
    );

    // The roster: names only, exactly the two fields of the contract, for today and for another date.
    let roster = site
        .api(
            Method::GET,
            &api(m, &format!("/groups/{gid_new}/roster")),
            &token,
            None,
        )
        .await;
    assert_eq!(roster.status, StatusCode::OK, "{}", roster.body);
    let entries = roster.json()["entries"].as_array().unwrap().clone();
    assert_eq!(entries.len(), 2);
    for e in &entries {
        assert_eq!(
            e.as_object().unwrap().keys().cloned().collect::<Vec<_>>(),
            ["name", "student_id"]
        );
    }
    let yesterday = site
        .api(
            Method::GET,
            &api(m, &format!("/groups/{gid_new}/roster?on={}", iso(-3))),
            &token,
            None,
        )
        .await;
    assert!(
        yesterday.json()["entries"].as_array().unwrap().is_empty(),
        "no past roster is rewritten"
    );
    let bad = site
        .api(
            Method::GET,
            &api(m, &format!("/groups/{gid_new}/roster?on=soon")),
            &token,
            None,
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Transfer the first student to the Qur'an circle from next week: past roster unchanged, one row each.
    let transfer = |student: Uuid, from: &str, to: Uuid, on: String, reason: &str| json!({"student_id": student, "from_group_id": from, "to_group_id": to, "effective_on": on, "reason": reason});
    let moved = site
        .api(
            Method::POST,
            &api(m, "/group-enrolments/transfer"),
            &token,
            Some(transfer(
                free[0],
                &gid_new,
                gid::SIDR_QURAN_CIRCLE,
                iso(7),
                "نقل إلى حلقة القرآن",
            )),
        )
        .await;
    assert_eq!(moved.status, StatusCode::CREATED, "{}", moved.body);
    assert_eq!(moved.json()["group_id"], gid::SIDR_QURAN_CIRCLE.to_string());
    assert!(moved.json()["transferred_from_id"].is_string());
    let history = site
        .api(
            Method::GET,
            &api(m, &format!("/students/{}/enrolments", free[0])),
            &token,
            None,
        )
        .await;
    let rows = history.json();
    let rows = rows.as_array().unwrap();
    let old = rows.iter().find(|r| r["group_id"] == gid_new).unwrap();
    assert_eq!(
        old["ends_on"],
        iso(7),
        "the old row ends on the transfer day (exclusive)"
    );
    assert_eq!(old["ended_reason"], "نقل إلى حلقة القرآن");
    assert!(
        rows.iter().any(
            |r| r["group_id"] == gid::SIDR_QURAN_CIRCLE.to_string() && r["starts_on"] == iso(7)
        )
    );
    // A transfer in the past, to the same group, and out of a group the student is not in.
    let r = site
        .api(
            Method::POST,
            &api(m, "/group-enrolments/transfer"),
            &token,
            Some(transfer(
                free[1],
                &gid_new,
                gid::SIDR_QURAN_CIRCLE,
                iso(-1),
                "سبب",
            )),
        )
        .await;
    assert_eq!(problem_code(&r), "effective_date_in_past");
    let r = site
        .api(
            Method::POST,
            &api(m, "/group-enrolments/transfer"),
            &token,
            Some(transfer(
                free[1],
                &gid_new,
                gid_new.parse().unwrap(),
                iso(1),
                "سبب",
            )),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = site
        .api(
            Method::POST,
            &api(m, "/group-enrolments/transfer"),
            &token,
            Some(transfer(
                free[2],
                &gid_new,
                gid::SIDR_QURAN_CIRCLE,
                iso(1),
                "سبب",
            )),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "not in the group: {}",
        r.body
    );

    // End the second membership from next week with a reason; later than the end is refused.
    let enrolments = site
        .api(
            Method::GET,
            &api(
                m,
                &format!("/groups/{gid_new}/enrolments?include_ended=true"),
            ),
            &token,
            None,
        )
        .await;
    let second = enrolments
        .json()
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["student_id"] == free[1].to_string())
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let end = site
        .api(
            Method::POST,
            &api(m, &format!("/group-enrolments/{second}/end")),
            &token,
            Some(json!({"effective_on": iso(10), "reason": "انتهت المدة"})),
        )
        .await;
    assert_eq!(end.status, StatusCode::OK, "{}", end.body);
    assert_eq!(end.json()["ends_on"], iso(10));
    let later = site
        .api(
            Method::POST,
            &api(m, &format!("/group-enrolments/{second}/end")),
            &token,
            Some(json!({"effective_on": iso(20), "reason": "أبعد"})),
        )
        .await;
    assert_eq!(later.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Teachers: assign Hind from today and Khaled from two days ago, then end Hind from next week.
    let hind = seed::scheduling::staff::ids::STAFF_SIDR_HIND;
    let assigned = site
        .api(
            Method::POST,
            &api(m, &format!("/groups/{gid_new}/teachers")),
            &token,
            Some(json!({"staff_id": hind, "starts_on": iso(0)})),
        )
        .await;
    assert_eq!(assigned.status, StatusCode::CREATED, "{}", assigned.body);
    assert_eq!(assigned.json()["staff_name"], "هند الراشدي");
    let assignment = assigned.json()["id"].as_str().unwrap().to_string();
    let past = site.api(Method::POST, &api(m, &format!("/groups/{gid_new}/teachers")), &token, Some(json!({"staff_id": seed::scheduling::staff::ids::STAFF_SIDR_KHALED, "starts_on": iso(-2)}))).await;
    assert_eq!(past.status, StatusCode::CREATED, "{}", past.body);
    assert_eq!(past.json()["starts_on"], iso(-2));
    let nadia = site
        .api(Method::POST, &api(m, &format!("/groups/{gid_new}/teachers")), &token, Some(json!({"staff_id": seed::scheduling::staff::ids::STAFF_SIDR_NADIA, "starts_on": iso(40)})))
        .await;
    assert_eq!(
        (nadia.status, problem_code(&nadia).as_str()),
        (StatusCode::CONFLICT, "teacher_inactive")
    );
    let ended = site
        .api(
            Method::POST,
            &api(m, &format!("/teaching-assignments/{assignment}/end")),
            &token,
            Some(json!({"effective_on": iso(7), "reason": "تغيير التوزيع"})),
        )
        .await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.body);
    let listed = site
        .api(
            Method::GET,
            &api(m, &format!("/groups/{gid_new}/teachers")),
            &token,
            None,
        )
        .await;
    assert_eq!(listed.json().as_array().unwrap().len(), 2);

    // Change and archive: a group with no sessions archives; it is then listed only on request.
    let patched = site
        .api(
            Method::PATCH,
            &api(m, &format!("/groups/{gid_new}")),
            &token,
            Some(json!({"label": "مجموعة الواجهة ٢", "capacity": null})),
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK, "{}", patched.body);
    assert!(patched.json()["capacity"].is_null());
    let no_reason = site
        .api(
            Method::POST,
            &api(m, &format!("/groups/{gid_new}/archive")),
            &token,
            Some(json!({"reason": ""})),
        )
        .await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    let archived = site
        .api(
            Method::POST,
            &api(m, &format!("/groups/{gid_new}/archive")),
            &token,
            Some(json!({"reason": "لم تعد مطلوبة"})),
        )
        .await;
    assert_eq!(
        (archived.status, archived.json()["archived"].as_bool()),
        (StatusCode::OK, Some(true))
    );
    let visible = site
        .api(Method::GET, &api(m, "/groups"), &token, None)
        .await
        .json();
    assert!(
        visible["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|g| g["id"] != gid_new.as_str())
    );
    let with = site
        .api(
            Method::GET,
            &api(m, "/groups?include_archived=true"),
            &token,
            None,
        )
        .await
        .json();
    assert!(
        with["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["id"] == gid_new.as_str())
    );
    // A group with a session from today is in use.
    site.db
        .owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, source) VALUES (app.uuid_v7(), $1, $2, current_date + 1, '08:00', '09:00', 'one_off')",
            &[&ids::SIDR, &gid::SIDR_FIRST_A],
        )
        .await
        .unwrap();
    let in_use = site
        .api(
            Method::POST,
            &api(m, &format!("/groups/{}/archive", gid::SIDR_FIRST_A)),
            &token,
            Some(json!({"reason": "محاولة"})),
        )
        .await;
    assert_eq!(
        (in_use.status, problem_code(&in_use).as_str()),
        (StatusCode::CONFLICT, "group_in_use")
    );

    // No response of this story carries a phone number or a pay field.
    for body in [
        &roster.body,
        &history.body,
        &listed.body,
        &visible.to_string(),
    ] {
        assert!(
            !body.contains("+213") && !body.contains("salary") && !body.contains("phone"),
            "{body}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_reads_her_groups_and_their_rosters_only_and_the_other_roles_read_none() {
    let Some(site) = site().await else { return };
    let amina_m = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let amina = site.token_for(amina_m).await;

    // Her list: the two groups she teaches today, nothing of the second teacher's group.
    let mine = site
        .api(Method::GET, &api(amina_m, "/groups"), &amina, None)
        .await;
    assert_eq!(mine.status, StatusCode::OK, "{}", mine.body);
    let mut labels: Vec<String> = mine.json()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["label"].as_str().unwrap().to_string())
        .collect();
    labels.sort();
    let mut want = vec!["الأولى أ".to_string(), "الثالثة أ".to_string()];
    want.sort();
    assert_eq!(labels, want);
    assert_eq!(
        mine.json()["items"][0]["teachers"][0]["name"],
        "أمينة بوزيد"
    );

    // A roster of an assigned group: names only. Another group's roster, group page and memberships: 403.
    let roster = site
        .api(
            Method::GET,
            &api(amina_m, &format!("/groups/{}/roster", gid::SIDR_FIRST_A)),
            &amina,
            None,
        )
        .await;
    assert_eq!(roster.status, StatusCode::OK);
    assert_eq!(roster.json()["entries"].as_array().unwrap().len(), 25);
    assert!(!roster.body.contains("+213") && !roster.body.contains("guardian"));
    for path in [
        format!("/groups/{}/roster", gid::SIDR_SECOND_B),
        format!("/groups/{}", gid::SIDR_SECOND_B),
    ] {
        let r = site
            .api(Method::GET, &api(amina_m, &path), &amina, None)
            .await;
        assert_eq!(
            (r.status, problem_code(&r).as_str()),
            (StatusCode::FORBIDDEN, "forbidden"),
            "{path}"
        );
    }
    let own = site
        .api(
            Method::GET,
            &api(amina_m, &format!("/groups/{}", gid::SIDR_FIRST_A)),
            &amina,
            None,
        )
        .await;
    assert_eq!(own.status, StatusCode::OK);
    // A date before her assignment: no reach then.
    let before = site
        .api(
            Method::GET,
            &api(
                amina_m,
                &format!("/groups/{}/roster?on={}", gid::SIDR_FIRST_A, iso(-5)),
            ),
            &amina,
            None,
        )
        .await;
    assert_eq!(
        before.status,
        StatusCode::FORBIDDEN,
        "reach is read against the date asked"
    );
    // Teachers manage nothing and read no membership list.
    let create =
        json!({"programme_id": cal::SIDR_ARABIC, "term_id": cal::SIDR_TERM_1, "label": "ممنوعة"});
    assert_eq!(
        site.api(Method::POST, &api(amina_m, "/groups"), &amina, Some(create))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.api(
            Method::GET,
            &api(
                amina_m,
                &format!("/groups/{}/enrolments", gid::SIDR_FIRST_A)
            ),
            &amina,
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.api(
            Method::GET,
            &api(amina_m, &format!("/groups/{}/teachers", gid::SIDR_FIRST_A)),
            &amina,
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let student = free_students(&site, &[gid::SIDR_FIRST_A], 1).await[0];
    let add = json!({"student_id": student, "starts_on": iso(0)});
    assert_eq!(
        site.api(
            Method::POST,
            &api(
                amina_m,
                &format!("/groups/{}/enrolments", gid::SIDR_FIRST_A)
            ),
            &amina,
            Some(add)
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // A student's history: a student she teaches yes (without the override reason), her own daughter no.
    let taught = site
        .api(
            Method::GET,
            &api(
                amina_m,
                &format!(
                    "/students/{}/enrolments",
                    roster.json()["entries"][0]["student_id"].as_str().unwrap()
                ),
            ),
            &amina,
            None,
        )
        .await;
    assert_eq!(taught.status, StatusCode::OK, "{}", taught.body);
    assert!(
        !taught.body.contains("capacity_override_reason"),
        "the override reason is the office's"
    );
    let daughter = site
        .api(
            Method::GET,
            &api(
                amina_m,
                &format!(
                    "/students/{}/enrolments",
                    seed::students::ids::STUDENT_SALMA
                ),
            ),
            &amina,
            None,
        )
        .await;
    assert_eq!(
        daughter.status,
        StatusCode::FORBIDDEN,
        "her daughter is not her student"
    );

    // The same person as a guardian gets no group read at all.
    let guardian_m = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
    let guardian = site.token_for(guardian_m).await;
    for path in [
        "/groups".to_string(),
        format!("/groups/{}", gid::SIDR_FIRST_A),
        format!("/groups/{}/roster", gid::SIDR_FIRST_A),
    ] {
        assert_eq!(
            site.api(Method::GET, &api(guardian_m, &path), &guardian, None)
                .await
                .status,
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }
    // The second teacher reads her own group and her student's history, not Amina's.
    let hala_m = seed::students::ids::MEMBERSHIP_SIDR_TEACHER2;
    let hala = site.token_for(hala_m).await;
    assert_eq!(
        site.api(
            Method::GET,
            &api(hala_m, &format!("/groups/{}/roster", gid::SIDR_SECOND_B)),
            &hala,
            None
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        site.api(
            Method::GET,
            &api(hala_m, &format!("/groups/{}/roster", gid::SIDR_FIRST_A)),
            &hala,
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.api(
            Method::GET,
            &api(
                hala_m,
                &format!(
                    "/students/{}/enrolments",
                    seed::students::ids::STUDENT_SALMA
                )
            ),
            &hala,
            None
        )
        .await
        .status,
        StatusCode::OK
    );

    // No token: 401. Nour's director never sees a Sidr group.
    let nour_m = ids::MEMBERSHIP_NOUR_DIRECTOR;
    let nour = site.token_for(nour_m).await;
    assert_eq!(
        site.api(
            Method::GET,
            &api(nour_m, &format!("/groups/{}", gid::SIDR_FIRST_A)),
            &nour,
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    let own_list = site
        .api(Method::GET, &api(nour_m, "/groups"), &nour, None)
        .await
        .json();
    assert_eq!(
        own_list["items"].as_array().unwrap().len(),
        2,
        "Nour has its two groups"
    );
}

// ---------------------------------------------------------------------------------------------
// The pages

fn id_in(location: &str) -> String {
    location
        .rsplit('/')
        .next()
        .unwrap()
        .split('?')
        .next()
        .unwrap()
        .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_pages_list_create_fill_over_capacity_and_transfer_with_forms_that_work_without_javascript()
 {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // The list: Arabic and right to left, the count against the capacity, the teachers, no number.
    let list = site.get(DIRECTOR, &cookie).await;
    assert_eq!(list.status, StatusCode::OK);
    assert!(list.body.contains(r#"dir="rtl""#) && list.body.contains(r#"lang="ar""#));
    assert_eq!(
        list.body.matches(r#"<tr data-testid="group-row""#).count(),
        5
    );
    assert!(
        list.body.contains("الأولى أ")
            && list.body.contains("25 من 30")
            && list.body.contains("أمينة بوزيد"),
        "{}",
        list.body
    );
    assert!(!list.body.contains("+213"));
    assert!(list.body.contains(r##"href="#new-group" data-sheet-open"##));
    let archived_filter = site
        .get(&format!("{DIRECTOR}?q={}", enc("القرآن")), &cookie)
        .await;
    assert_eq!(
        archived_filter
            .body
            .matches(r#"<tr data-testid="group-row""#)
            .count(),
        1
    );

    // Create through the form (prefixed names, as the page posts them); a refused form comes back with its message.
    let created = site
        .form(
            DIRECTOR,
            &cookie,
            &[
                ("create_programme_id", &cal::SIDR_QURAN.to_string()),
                ("create_academic_year_id", &cal::SIDR_YEAR.to_string()),
                ("create_label", "حلقة المساء"),
                ("create_capacity", "2"),
            ],
        )
        .await;
    assert_eq!(created.status, StatusCode::SEE_OTHER, "{}", created.body);
    let location = created.header("location");
    assert!(location.contains("?notice=created"), "{location}");
    let group = id_in(&location);
    let again = site
        .form(
            DIRECTOR,
            &cookie,
            &[
                ("create_programme_id", &cal::SIDR_QURAN.to_string()),
                ("create_academic_year_id", &cal::SIDR_YEAR.to_string()),
                ("create_label", "حلقة المساء"),
                ("create_capacity", "abc"),
            ],
        )
        .await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        again
            .body
            .contains(r#"id="new-group" aria-labelledby="new-group-title" open"#)
    );
    assert!(
        again.body.contains("أدخل عددًا صحيحًا موجبًا") && again.body.contains("حلقة المساء"),
        "the typed value and the message are shown"
    );

    // The group page; add two students (capacity 2), then the third needs a reason.
    let page = site
        .get(&format!("{DIRECTOR}/{group}?notice=created"), &cookie)
        .await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(r##"href="#add-pupil" data-sheet-open"##));
    assert!(
        page.body.find(r##"href="#add-pupil""##) < page.body.find(r#"data-testid="group-roster""#)
    );
    assert!(
        page.body.contains("أُضيفت المجموعة") && page.body.contains(r#"data-testid="group-roster""#)
    );
    let free = free_students(&site, &[gid::SIDR_QURAN_CIRCLE], 4).await;
    let today = iso(0);
    for student in &free[..2] {
        let r = site
            .form(
                &format!("{DIRECTOR}/{group}/enrolments"),
                &cookie,
                &[
                    ("add_student_id", &student.to_string()),
                    ("add_starts_on", &today),
                ],
            )
            .await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
        assert!(r.header("location").contains("notice=added"));
    }
    let third = free[2].to_string();
    let refused = site
        .form(
            &format!("{DIRECTOR}/{group}/enrolments"),
            &cookie,
            &[("add_student_id", &third), ("add_starts_on", &today)],
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert!(
        refused
            .body
            .contains(r#"id="add-pupil" aria-labelledby="add-pupil-title" open"#)
    );
    assert!(
        refused.body.contains("المجموعة ممتلئة")
            && refused.body.contains("add_capacity_override_reason"),
        "warning banner and the required reason field"
    );
    assert!(
        refused.body.contains(&third),
        "the chosen student stays an option"
    );
    let overridden = site
        .form(
            &format!("{DIRECTOR}/{group}/enrolments"),
            &cookie,
            &[
                ("add_student_id", &third),
                ("add_starts_on", &today),
                ("add_capacity_override_reason", "ضيف الإدارة"),
            ],
        )
        .await;
    assert_eq!(
        overridden.status,
        StatusCode::SEE_OTHER,
        "{}",
        overridden.body
    );
    // A start in the past is refused in the field.
    let past = site
        .form(
            &format!("{DIRECTOR}/{group}/enrolments"),
            &cookie,
            &[
                ("add_student_id", &free[3].to_string()),
                ("add_starts_on", &iso(-1)),
            ],
        )
        .await;
    assert_eq!(past.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The roster by date over htmx: the fragment alone, names only; the full page for a plain request.
    let fragment = site
        .get_fragment(&format!("{DIRECTOR}/{group}?on={today}"), &cookie)
        .await;
    assert_eq!(fragment.status, StatusCode::OK);
    assert!(
        fragment.body.trim_start().starts_with("<div id=\"roster\"")
            && !fragment.body.contains("<html"),
        "{}",
        &fragment.body[..80.min(fragment.body.len())]
    );
    assert_eq!(
        fragment.body.matches(r#"data-testid="roster-row""#).count(),
        3
    );
    let earlier = site
        .get_fragment(&format!("{DIRECTOR}/{group}?on={}", iso(-3)), &cookie)
        .await;
    assert_eq!(
        earlier.body.matches(r#"data-testid="roster-row""#).count(),
        0
    );
    assert!(page.body.contains("hx-get=") && page.body.contains(r##"hx-target="#roster""##));

    // Transfer: the form names the student and what stays; a past date is refused in the field; then it goes through.
    let from = group.clone();
    let transfer_page = site
        .get(
            &format!(
                "/s/sidr/director/office/enrolments/transfer?student={}&from={from}",
                free[0]
            ),
            &cookie,
        )
        .await;
    assert_eq!(
        transfer_page.status,
        StatusCode::OK,
        "{}",
        transfer_page.body
    );
    assert!(
        transfer_page.body.contains("حلقة المساء")
            && transfer_page
                .body
                .contains("data-testid=\"transfer-stays\"")
    );
    let bad = site
        .form(
            "/s/sidr/director/office/enrolments/transfer",
            &cookie,
            &[
                ("student_id", &free[0].to_string()),
                ("from_group_id", &from),
                ("to_group_id", &gid::SIDR_QURAN_CIRCLE.to_string()),
                ("effective_on", &iso(-1)),
                ("reason", "نقل"),
            ],
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let moved = site
        .form(
            "/s/sidr/director/office/enrolments/transfer",
            &cookie,
            &[
                ("student_id", &free[0].to_string()),
                ("from_group_id", &from),
                ("to_group_id", &gid::SIDR_QURAN_CIRCLE.to_string()),
                ("effective_on", &iso(14)),
                ("reason", "نقل إلى الحلقة الكبرى"),
            ],
        )
        .await;
    assert_eq!(moved.status, StatusCode::SEE_OTHER, "{}", moved.body);
    assert!(
        moved
            .header("location")
            .contains(&gid::SIDR_QURAN_CIRCLE.to_string())
            && moved.header("location").contains("notice=transferred")
    );

    // The student's group history page lists both memberships and the transfer.
    let history = site
        .get(
            &format!("/s/sidr/director/office/students/{}/groups", free[0]),
            &cookie,
        )
        .await;
    assert_eq!(history.status, StatusCode::OK);
    let memberships: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM group_enrolments WHERE student_id = $1",
            &[&free[0]],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        history
            .body
            .matches(r#"data-testid="student-group-row""#)
            .count() as i64,
        memberships,
        "one row per membership, ended ones included"
    );
    assert!(
        history.body.contains("حلقة المساء")
            && history.body.contains("حلقة القرآن")
            && history.body.contains("نقل إلى الحلقة الكبرى")
    );
    // The student record's Groups tab (002 US5, through the port) links to it.
    let record = site
        .get(
            &format!("/s/sidr/director/students/{}?tab=groups", free[0]),
            &cookie,
        )
        .await;
    assert!(record.body.contains(&format!(
        "/s/sidr/director/office/students/{}/groups",
        free[0]
    )));

    // An assignment before the teacher's stint keeps the selected teacher and date and shows a date error.
    let hind = seed::scheduling::staff::ids::STAFF_SIDR_HIND.to_string();
    let path = format!("{DIRECTOR}/{group}/teachers");
    let too_early = iso(-75);
    let refused = site
        .form(
            &path,
            &cookie,
            &[("assign_staff_id", &hind), ("assign_starts_on", &too_early)],
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    assert!(refused.body.contains("المعلّم غير نشط في هذا التاريخ."));
    assert!(
        refused
            .body
            .contains(r#"aria-describedby="assign_starts_on-error""#)
    );
    assert!(refused.body.contains(&format!(r#"value="{too_early}""#)));
    assert!(
        refused
            .body
            .contains(&format!(r#"value="{hind}" selected"#))
    );
    assert!(!refused.body.contains(r#"data-testid="teacher-row""#));

    let assign = site
        .form(
            &path,
            &cookie,
            &[("assign_staff_id", &hind), ("assign_starts_on", &iso(-1))],
        )
        .await;
    assert_eq!(assign.status, StatusCode::SEE_OTHER, "{}", assign.body);
    let page = site.get(&format!("{DIRECTOR}/{group}"), &cookie).await;
    assert!(
        page.body.contains("هند الراشدي") && page.body.contains(r#"data-testid="teacher-row""#)
    );

    // Archive: refused without a reason, done with one; the list then hides it.
    let no = site
        .form(
            &format!("{DIRECTOR}/{group}/archive"),
            &cookie,
            &[("archive_reason", "")],
        )
        .await;
    assert_eq!(no.status, StatusCode::UNPROCESSABLE_ENTITY);
    let yes = site
        .form(
            &format!("{DIRECTOR}/{group}/archive"),
            &cookie,
            &[("archive_reason", "انتهى الفصل")],
        )
        .await;
    assert_eq!(yes.status, StatusCode::SEE_OTHER, "{}", yes.body);
    let list = site.get(DIRECTOR, &cookie).await;
    assert!(!list.body.contains("حلقة المساء"));
    // A foreign id is a 404 for the office; a person with no office role gets 403 on the office routes.
    assert_eq!(
        site.get(&format!("{DIRECTOR}/{}", new_id()), &cookie)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(
        site.get("/s/sidr/teacher/office/groups", &amina)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(
            "/s/sidr/teacher/office/groups",
            &amina,
            &[("create_label", "x")]
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_teacher_pages_show_the_groups_taught_today_and_the_roster_by_name_only() {
    let Some(site) = site().await else { return };
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let list = site.get(TEACHER, &amina).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(
        list.body
            .matches(r#"data-testid="teacher-group-row""#)
            .count(),
        2
    );
    assert!(
        list.body.contains("الأولى أ")
            && list.body.contains("الثالثة أ")
            && !list.body.contains("الثانية ب")
    );

    let page = site
        .get(&format!("{TEACHER}/{}", gid::SIDR_FIRST_A), &amina)
        .await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.body.matches(r#"data-testid="roster-row""#).count(), 25);
    assert!(page.body.contains("أمين بن علي") || page.body.contains("طالب ٠١"));
    assert!(
        !page.body.contains("+213")
            && !page.body.contains("data-testid=\"add-form\"")
            && !page.body.contains("/enrolments/transfer"),
        "names only: no number, nothing to change"
    );
    // Another group, even by its exact address, is a 403 with none of its data; so is an id that does not exist.
    let other = site
        .get(&format!("{TEACHER}/{}", gid::SIDR_SECOND_B), &amina)
        .await;
    assert_eq!(other.status, StatusCode::FORBIDDEN);
    assert!(!other.body.contains("سلمى بوزيد") && !other.body.contains("الثانية ب"));
    assert_eq!(
        site.get(&format!("{TEACHER}/{}", new_id()), &amina)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    // The office reads the directory of groups under its own route; the teacher route is the teacher's alone.
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(
        site.get("/s/sidr/director/groups", &director).await.status,
        StatusCode::NOT_FOUND
    );
    // Ending the assignment removes the page at once.
    site.db.owner.execute("UPDATE teaching_assignments SET ends_on = starts_on, ended_reason = 'test' WHERE group_id = $1", &[&gid::SIDR_FIRST_A]).await.unwrap();
    assert_eq!(
        site.get(&format!("{TEACHER}/{}", gid::SIDR_FIRST_A), &amina)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get(TEACHER, &amina)
            .await
            .body
            .matches(r#"data-testid="teacher-group-row""#)
            .count(),
        1
    );
}
