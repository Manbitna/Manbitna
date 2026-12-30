//! JSON API of feature 039, the exceptional extra session (T028, T038, T055, T063;
//! specs/039-exceptional-session/contracts/openapi.yaml): shapes, roles, the teacher's redacted check
//! (FR-013), her own sessions only (FR-036), 409 with the check on a hard block, the direction's list,
//! seen marks, edit, cancel and types; the 004 register's `extra_session` (R13).
//!
//! Skips cleanly without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`. Every name is invented.

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::seed::ids;
use access_tests::seed::scheduling::calendar::ids as cal;
use access_tests::seed::scheduling::groups::ids as gid;
use access_tests::timetable::published_sidr_week;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{MemoryTimetableQueue, TimetableQueue};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use chrono::Duration;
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

struct NoMail;

impl EmailQueue for NoMail {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(DevMailer::new(|_| {})),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(NoMail), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let queue: TimetableQueue = Arc::new(MemoryTimetableQueue::default());
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services)).layer(axum::Extension(queue));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    content_type: String,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON ({}): {}", self.status, self.body))
    }
}

impl Site {
    async fn api(&self, method: Method, membership: Uuid, path: &str, token: &str, body: Option<Value>) -> Reply {
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        let req = Request::builder()
            .method(method)
            .uri(format!("/api/v1/m/{membership}{path}"))
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"))
            .body(body)
            .unwrap();
        let (parts, body) = self.app.clone().oneshot(req).await.unwrap().into_parts();
        Reply {
            status: parts.status,
            content_type: parts.headers.get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string(),
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    async fn token_for(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'android', now() + interval '30 days' FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        token.encode()
    }
}

const TEACHER: Uuid = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

fn assert_session_shape(s: &Value, office: bool) {
    for key in ["session_id", "group", "date", "start", "end", "teacher", "type", "status", "added_by_role", "editable"] {
        assert!(s.get(key).is_some(), "ExtraSession.{key} missing: {s}");
    }
    assert!(s["type"]["label"].is_string() && s["type"]["active"].is_boolean(), "{s}");
    assert_eq!(s["seen"].is_null(), !office, "seen is the direction's only: {s}");
    assert_eq!(s["needs_decision"].is_null(), !office, "{s}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_adds_for_her_group_sees_a_redacted_check_and_only_her_own_sessions() {
    let Some(site) = site().await else { return };
    let (_, _, sunday, _) = published_sidr_week(&site.db, 7).await;
    let teacher = site.token_for(TEACHER).await;
    let director = site.token_for(DIRECTOR).await;

    // Types for the form: active ones; `all` is the direction's.
    let types = site.api(Method::GET, TEACHER, "/extra-session-types", &teacher, None).await;
    assert_eq!(types.status, StatusCode::OK, "{}", types.body);
    let type_id = types.json()[0]["id"].as_str().unwrap().to_string();
    assert!(types.json().as_array().unwrap().iter().all(|t| t["active"] == true && t["label"].is_string()));
    assert_eq!(site.api(Method::GET, TEACHER, "/extra-session-types?all=true", &teacher, None).await.status, StatusCode::FORBIDDEN);

    // Her group at 08:00 on Sunday, in the room هالة's «الثانية ب» holds: blocked, and nothing of the colleague.
    let clash = json!({ "group_id": gid::SIDR_FIRST_A, "date": sunday.to_string(), "start": "08:00", "end": "09:00", "room_id": cal::SIDR_ROOM_2, "type_id": type_id });
    let checked = site.api(Method::POST, TEACHER, "/extra-sessions/check", &teacher, Some(clash.clone())).await;
    assert_eq!(checked.status, StatusCode::OK, "{}", checked.body);
    let c = checked.json();
    assert!(c["findings"].as_array().unwrap().iter().any(|f| f["severity"] == "block" && f["kind"] == "teacher_busy"), "{c}");
    assert!(c["free_rooms"].is_array() && c.get("free_teachers").is_none(), "{c}");
    assert!(!checked.body.contains("الثانية ب") && !checked.body.contains("هالة"), "redacted for a teacher (FR-013): {}", checked.body);

    let blocked = site.api(Method::POST, TEACHER, "/extra-sessions", &teacher, Some(clash)).await;
    assert_eq!(blocked.status, StatusCode::CONFLICT, "{}", blocked.body);
    assert_eq!(blocked.content_type, "application/problem+json");
    let p = blocked.json();
    assert!(p["code"].as_str().unwrap().starts_with("extra_") && p["title"].is_string() && p["check"]["findings"].is_array(), "{p}");
    assert!(!blocked.body.contains("الثانية ب") && !blocked.body.contains("هالة"), "{}", blocked.body);

    // A group that is not hers, and a draft: refused.
    let other = json!({ "group_id": gid::SIDR_SECOND_B, "date": sunday.to_string(), "start": "13:00", "end": "14:00", "type_id": type_id });
    let refused = site.api(Method::POST, TEACHER, "/extra-sessions", &teacher, Some(other)).await;
    assert_eq!((refused.status, refused.json()["code"].clone()), (StatusCode::FORBIDDEN, json!("extra_group_not_reachable")), "{}", refused.body);
    let free = json!({ "group_id": gid::SIDR_FIRST_A, "date": sunday.to_string(), "start": "13:00", "end": "14:00", "type_id": type_id, "note": "مراجعة السورة", "reason": null });
    let mut draft = free.clone();
    draft["draft"] = json!(true);
    assert_eq!(site.api(Method::POST, TEACHER, "/extra-sessions", &teacher, Some(draft)).await.status, StatusCode::FORBIDDEN);
    let bad = site.api(Method::POST, TEACHER, "/extra-sessions", &teacher, Some(json!({ "group_id": "x", "start": "13:00" }))).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", bad.body);
    assert!(bad.json()["errors"]["group_id"].is_string() && bad.json()["errors"]["type_id"].is_string(), "{}", bad.body);

    // Live at once.
    let added = site.api(Method::POST, TEACHER, "/extra-sessions", &teacher, Some(free)).await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    let mine = added.json();
    assert_session_shape(&mine, false);
    assert_eq!((mine["added_by_role"].as_str(), mine["note"].as_str(), mine["editable"].as_bool()), (Some("teacher"), Some("مراجعة السورة"), Some(true)));
    let mine_id = mine["session_id"].as_str().unwrap().to_string();
    let channel: String = site.db.owner.query_one("SELECT channel::text FROM extra_session_events WHERE session_id = $1::text::uuid AND kind = 'added'", &[&mine_id]).await.unwrap().get(0);
    assert_eq!(channel, "android", "the channel comes from the request, not the body");

    // The direction adds one for هالة; the teacher never sees it.
    let office = site
        .api(Method::POST, DIRECTOR, "/extra-sessions", &director, Some(json!({ "group_id": gid::SIDR_SECOND_B, "date": sunday.to_string(), "start": "13:00", "end": "14:00", "teacher_id": gid::STAFF_SIDR_HALA, "type_id": type_id })))
        .await;
    assert_eq!(office.status, StatusCode::CREATED, "{}", office.body);
    assert_session_shape(&office.json(), true);
    let office_id = office.json()["session_id"].as_str().unwrap().to_string();

    let list = site.api(Method::GET, TEACHER, &format!("/extra-sessions?from={sunday}"), &teacher, None).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    let l = list.json();
    assert_eq!(l["items"].as_array().unwrap().iter().map(|i| i["session_id"].as_str().unwrap()).collect::<Vec<_>>(), vec![mine_id.as_str()], "only hers (FR-036)");
    assert_eq!(l["summary"]["count"], 1);
    assert_eq!(site.api(Method::GET, TEACHER, &format!("/extra-sessions/{office_id}"), &teacher, None).await.status, StatusCode::NOT_FOUND);

    let detail = site.api(Method::GET, TEACHER, &format!("/extra-sessions/{mine_id}"), &teacher, None).await;
    assert_eq!(detail.status, StatusCode::OK, "{}", detail.body);
    let d = detail.json();
    assert!(d["check"]["findings"].is_array() && d["reason"].is_null(), "{d}");
    assert_eq!(d["history"][0]["kind"], "added", "{d}");
    assert_eq!(d["history"][0]["channel"], "android", "{d}");

    // Edit: clear the note, move the start; a teacher cannot mark seen.
    let edited = site.api(Method::PATCH, TEACHER, &format!("/extra-sessions/{mine_id}"), &teacher, Some(json!({ "note": null, "start": "13:30" }))).await;
    assert_eq!(edited.status, StatusCode::OK, "{}", edited.body);
    assert_eq!((edited.json()["note"].clone(), edited.json()["start"].clone()), (Value::Null, json!("13:30")));
    assert_eq!(site.api(Method::POST, TEACHER, &format!("/extra-sessions/{mine_id}/seen"), &teacher, None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.api(Method::POST, TEACHER, &format!("/extra-sessions/{office_id}/cancel"), &teacher, None).await.status, StatusCode::NOT_FOUND);

    // The direction: both, the summary ignores the filter, seen marks.
    let all = site.api(Method::GET, DIRECTOR, &format!("/extra-sessions?from={sunday}&filter=teachers"), &director, None).await.json();
    assert_eq!(all["items"].as_array().unwrap().len(), 1, "{all}");
    assert_eq!((all["summary"]["count"].clone(), all["summary"]["by_teachers"].clone(), all["summary"]["minutes"].clone()), (json!(2), json!(1), json!(90)), "{all}");
    assert_eq!(all["items"][0]["seen"], false);
    let seen = site.api(Method::POST, DIRECTOR, &format!("/extra-sessions/{mine_id}/seen"), &director, None).await;
    assert_eq!((seen.status, seen.body.as_str()), (StatusCode::NO_CONTENT, ""));
    let unseen = site.api(Method::GET, DIRECTOR, "/extra-sessions?period=all&filter=unseen", &director, None).await.json();
    assert!(unseen["items"].as_array().unwrap().iter().all(|i| i["session_id"] != mine_id.as_str()), "{unseen}");
    assert_eq!(site.api(Method::POST, DIRECTOR, "/extra-sessions/seen-all", &director, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(site.api(Method::GET, DIRECTOR, "/extra-sessions?period=year", &director, None).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The direction's check names teachers, free first; a draft is 202.
    let oc = site
        .api(Method::POST, DIRECTOR, "/extra-sessions/check", &director, Some(json!({ "group_id": gid::SIDR_SECOND_B, "date": sunday.to_string(), "start": "16:00", "end": "17:00", "type_id": type_id })))
        .await
        .json();
    let teachers = oc["free_teachers"].as_array().unwrap_or_else(|| panic!("{oc}"));
    assert!(!teachers.is_empty() && teachers.iter().all(|t| t["name"].is_string() && t["free"].is_boolean()), "{oc}");
    // FR-014 (2026-12-29): the group's teacher is named for the picker, and nobody is refused on the field.
    let own = teachers.iter().find(|t| t["group_teacher"] == true).unwrap_or_else(|| panic!("{oc}"));
    assert_eq!(own["teaching"], true);
    let draft = |teacher: Value| json!({ "group_id": gid::SIDR_SECOND_B, "date": sunday.to_string(), "start": "16:00", "end": "17:00", "type_id": type_id, "teacher_id": teacher, "draft": true });
    let nobody = site.api(Method::POST, DIRECTOR, "/extra-sessions", &director, Some(draft(Value::Null))).await;
    assert_eq!(nobody.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", nobody.body);
    assert_eq!(nobody.json()["errors"]["teacher_id"], "اختر المعلّم.");
    let drafted = site.api(Method::POST, DIRECTOR, "/extra-sessions", &director, Some(draft(own["id"].clone()))).await;
    assert_eq!(drafted.status, StatusCode::ACCEPTED, "{}", drafted.body);
    assert!(drafted.json()["change_id"].is_string());

    // Cancel with a reason: kept as a cancelled record.
    let cancelled = site.api(Method::POST, TEACHER, &format!("/extra-sessions/{mine_id}/cancel"), &teacher, Some(json!({ "reason": "تعذّر الحضور" }))).await;
    assert_eq!(cancelled.status, StatusCode::OK, "{}", cancelled.body);
    assert_eq!((cancelled.json()["status"].clone(), cancelled.json()["editable"].clone()), (json!("cancelled"), json!(false)));
    let again = site.api(Method::PATCH, TEACHER, &format!("/extra-sessions/{mine_id}"), &teacher, Some(json!({ "start": "13:00" }))).await;
    assert_eq!((again.status, again.json()["code"].clone()), (StatusCode::CONFLICT, json!("extra_not_editable")), "{}", again.body);

    // The 004 register names an extra session (R13): «الثالثة أ» meets on Sunday only, so its Monday extra
    // session anchors its own day register.
    let monday = sunday + Duration::days(1);
    let third = json!({ "group_id": gid::SIDR_THIRD_A, "date": monday.to_string(), "start": "13:00", "end": "14:00", "type_id": type_id, "note": "مراجعة السورة" });
    let third = site.api(Method::POST, TEACHER, "/extra-sessions", &teacher, Some(third)).await;
    assert_eq!(third.status, StatusCode::CREATED, "{}", third.body);
    let third_id = third.json()["session_id"].as_str().unwrap().to_string();
    let regs = site.api(Method::GET, TEACHER, &format!("/registers/mine?from={sunday}&to={}", monday + Duration::days(1)), &teacher, None).await;
    assert_eq!(regs.status, StatusCode::OK, "{}", regs.body);
    let items = regs.json()["items"].as_array().unwrap().clone();
    assert!(items.iter().all(|i| i["session"].get("extra_session").is_some()), "{}", regs.body);
    let reg = items.iter().find(|i| i["session"]["id"] == third_id.as_str()).unwrap_or_else(|| panic!("the extra session has a register: {}", regs.body));
    assert_eq!(reg["session"]["extra_session"]["note"], "مراجعة السورة");
    assert!(reg["session"]["extra_session"]["type"].is_string());
    assert!(items.iter().filter(|i| i["session"]["id"] != third_id.as_str()).all(|i| i["session"]["extra_session"].is_null()));

    // Neither a guardian nor another school's director reaches any of it.
    let guardian = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert_eq!(site.api(Method::GET, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "/extra-sessions", &guardian, None).await.status, StatusCode::FORBIDDEN);
    let nour = site.token_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(site.api(Method::GET, ids::MEMBERSHIP_NOUR_DIRECTOR, &format!("/extra-sessions/{office_id}"), &nour, None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_direction_keeps_one_to_twelve_active_types() {
    let Some(site) = site().await else { return };
    let director = site.token_for(DIRECTOR).await;
    let teacher = site.token_for(TEACHER).await;

    let added = site.api(Method::POST, DIRECTOR, "/extra-session-types", &director, Some(json!({ "label": "تحضير المسابقة" }))).await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    let t = added.json();
    assert_eq!((t["label"].clone(), t["active"].clone(), t["default_key"].clone()), (json!("تحضير المسابقة"), json!(true), Value::Null));
    let id = t["id"].as_str().unwrap().to_string();
    assert_eq!(site.api(Method::POST, DIRECTOR, "/extra-session-types", &director, Some(json!({ "label": " " }))).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.api(Method::POST, TEACHER, "/extra-session-types", &teacher, Some(json!({ "label": "x" }))).await.status, StatusCode::FORBIDDEN);

    let renamed = site.api(Method::PATCH, DIRECTOR, &format!("/extra-session-types/{id}"), &director, Some(json!({ "label": "المسابقة" }))).await;
    assert_eq!((renamed.status, renamed.json()["label"].clone()), (StatusCode::OK, json!("المسابقة")));
    let hidden = site.api(Method::PATCH, DIRECTOR, &format!("/extra-session-types/{id}"), &director, Some(json!({ "active": false }))).await;
    assert_eq!(hidden.json()["active"], false, "{}", hidden.body);
    let form = site.api(Method::GET, TEACHER, "/extra-session-types", &teacher, None).await.json();
    assert!(form.as_array().unwrap().iter().all(|t| t["id"] != id.as_str()), "a hidden type leaves the form");
    let every = site.api(Method::GET, DIRECTOR, "/extra-session-types?all=true", &director, None).await.json();
    assert!(every.as_array().unwrap().iter().any(|t| t["id"] == id.as_str() && t["active"] == false));

    // Hide every active type: the last one is refused with `extra_types_limit`.
    let active: Vec<String> = every.as_array().unwrap().iter().filter(|t| t["active"] == true).map(|t| t["id"].as_str().unwrap().to_string()).collect();
    let (last, rest) = active.split_last().unwrap();
    for t in rest {
        assert_eq!(site.api(Method::PATCH, DIRECTOR, &format!("/extra-session-types/{t}"), &director, Some(json!({ "active": false }))).await.status, StatusCode::OK);
    }
    let limit = site.api(Method::PATCH, DIRECTOR, &format!("/extra-session-types/{last}"), &director, Some(json!({ "active": false }))).await;
    assert_eq!((limit.status, limit.json()["code"].clone()), (StatusCode::CONFLICT, json!("extra_types_limit")), "{}", limit.body);
    assert_eq!(site.api(Method::PATCH, DIRECTOR, &format!("/extra-session-types/{}", Uuid::nil()), &director, Some(json!({ "active": true }))).await.status, StatusCode::NOT_FOUND);
}
