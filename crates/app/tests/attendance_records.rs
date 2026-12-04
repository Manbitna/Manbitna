//! Feature 013 FR-011–FR-014: office records retain state, provenance and append-only history.
use std::sync::Arc;

use access_tests::{TestDb, attendance::Who, new_id, seed};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
};
use chrono::{NaiveDate, Utc};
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
struct Site {
    app: Router,
    db: Arc<TestDb>,
}
impl Site {
    async fn start() -> Option<Self> {
        let db = Arc::new(access_tests::attendance::start().await?);
        let app = app::router(app::Config::default())
            .layer(axum::Extension(Db::new(TestSource(db.clone()))));
        Some(Self { app, db })
    }
    async fn request(
        &self,
        who: Who,
        method: Method,
        suffix: &str,
        body: Option<Value>,
        web: bool,
    ) -> String {
        let token = Token::generate();
        self.db.owner.execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), account_id, $2, $3::text::client_kind, now() + interval '1 day' FROM memberships WHERE id = $1",
            &[&who.membership(), &token.hash().to_vec(), &if web { "web" } else { "android" }],
        ).await.unwrap();
        let path = if web {
            format!("/s/sidr/director{suffix}")
        } else {
            format!("/api/v1/m/{}{suffix}", who.membership())
        };
        let mut request = Request::builder().method(method).uri(path);
        request = if web {
            request.header("cookie", format!("__Host-mb_session={}", token.encode()))
        } else {
            request.header("authorization", format!("Bearer {}", token.encode()))
        };
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        let response = self
            .app
            .clone()
            .oneshot(
                request
                    .header("content-type", "application/json")
                    .body(body)
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let text = String::from_utf8(
            response
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .to_vec(),
        )
        .unwrap();
        assert_eq!(status, StatusCode::OK, "{text}");
        text
    }
    async fn page(&self, session: Uuid) -> String {
        self.request(
            Who::Director,
            Method::GET,
            &format!("/sessions/{session}/register"),
            None,
            true,
        )
        .await
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn office_register_states_counts_submitter_and_corrections() {
    let Some(site) = Site::start().await else {
        return;
    };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let session = new_id();
    site.db.owner.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
        &[&session, &seed::ids::SIDR, &seed::scheduling::groups::ids::SIDR_FIRST_A, &today, &seed::scheduling::staff::ids::STAFF_SIDR_AMINA],
    ).await.unwrap();
    let suffix = format!("/sessions/{session}/register");
    let raw = site
        .request(Who::Director, Method::GET, &suffix, None, false)
        .await;
    let view: Value = serde_json::from_str(&raw).unwrap();
    let pupils: Vec<String> = view["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["student_id"].as_str().unwrap().into())
        .collect();
    assert!(!pupils.is_empty());
    let untouched = site.page(session).await;
    assert!(untouched.contains("data-register-state=\"untouched\""));
    assert!(untouched.contains("dir=\"ltr\" data-testid=\"register-session-time\">08:00-09:00</bdi>"));
    assert!(untouched.contains("data-provisional=\"true\""));
    assert!(untouched.contains("data-count=\"absent\" data-value=\"0\""));
    assert_eq!(
        untouched
            .matches("data-testid=\"office-pupil-row\"")
            .count(),
        pupils.len()
    );
    let now = Utc::now().to_rfc3339();
    site.request(Who::Amina, Method::POST, &format!("{suffix}/sync"), Some(json!({
        "batch_id": new_id(), "ops": [{"op_id": new_id(), "student_id": pupils[0], "mark": "late", "marked_at": now}]
    })), false).await;
    let draft = site.page(session).await;
    assert!(draft.contains("data-register-state=\"in_progress\""));
    assert!(draft.contains("data-count=\"late\" data-value=\"1\""));
    assert!(draft.contains("وقت التسجيل"));
    assert!(draft.contains("مدة التأخر غير مسجّلة"));
    let ops: Vec<Value> = pupils.iter().enumerate().map(|(i, id)| json!({
        "op_id": new_id(), "student_id": id, "mark": if i == 0 { "late" } else { "present" }, "marked_at": now
    })).collect();
    site.request(Who::DeskAdmin, Method::POST, &format!("{suffix}/sync"), Some(json!({
        "batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now, "student_ids": pupils, "late_reason": "انقطاع الشبكة في القاعة"}
    })), false).await;
    site.request(Who::Director, Method::POST, &format!("{suffix}/corrections"), Some(json!({
        "batch_id": new_id(), "corrections": [{"op_id": new_id(), "student_id": pupils[0], "from_mark": "late", "to_mark": "excused",
        "reason": "قدّمت الأسرة عذرًا مكتوبًا", "marked_at": now}]
    })), false).await;
    let sent = site.page(session).await;
    assert!(sent.contains("data-register-state=\"submitted\""));
    assert!(sent.contains("data-provisional=\"false\""));
    assert!(sent.contains("data-testid=\"register-submitter\""));
    let submitter: String = site.db.owner.query_one(
        "SELECT p.name_ar FROM persons p JOIN memberships m ON m.person_id = p.id AND m.school_id = p.school_id WHERE m.id = $1",
        &[&Who::DeskAdmin.membership()],
    ).await.unwrap().get(0);
    assert!(
        sent.split("data-testid=\"register-submitter\"")
            .nth(1)
            .unwrap()
            .split("</span>")
            .next()
            .unwrap()
            .contains(&submitter)
    );
    assert!(
        !sent
            .split("data-testid=\"register-teacher\"")
            .nth(1)
            .unwrap()
            .split("</span>")
            .next()
            .unwrap()
            .contains(&submitter)
    );
    assert!(sent.contains("data-count=\"excused\" data-value=\"1\""));
    assert!(sent.contains("data-record-layout=\"state\""));
    assert!(sent.contains("data-testid=\"correction-history-row\""));
    assert!(sent.contains("قدّمت الأسرة عذرًا مكتوبًا"));
    assert!(sent.contains(&format!("href=\"#correct-{}\" data-sheet-open", pupils[0])));
    let original: String = site.db.owner.query_one(
        "SELECT mark::text FROM attendance_marks m JOIN registers r ON r.id = m.register_id WHERE r.session_id = $1 AND student_id = $2",
        &[&session, &Uuid::parse_str(&pupils[0]).unwrap()],
    ).await.unwrap().get(0);
    assert_eq!(original, "late");
    site.db
        .owner
        .execute(
            "UPDATE group_enrolments SET ends_on = $1::date + 1, ended_reason = 'نهاية التسجيل في الفوج' WHERE group_id = $2",
            &[&today, &seed::scheduling::groups::ids::SIDR_FIRST_A],
        )
        .await
        .unwrap();
    assert_eq!(
        site.page(session)
            .await
            .matches("data-testid=\"office-pupil-row\"")
            .count(),
        pupils.len()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pupil_who_left_after_a_past_session_remains_in_its_roster() {
    let Some(site) = Site::start().await else {
        return;
    };
    let session = new_id();
    let group = seed::scheduling::groups::ids::SIDR_FIRST_A;
    site.db.owner.execute(
        "UPDATE group_enrolments SET starts_on = current_date - 2, ends_on = current_date, ended_reason = 'نهاية التسجيل في الفوج' WHERE group_id = $1",
        &[&group],
    ).await.unwrap();
    site.db.owner.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, current_date - 1, TIME '08:00', TIME '09:00', $4, 'scheduled', 'one_off')",
        &[&session, &seed::ids::SIDR, &group, &seed::scheduling::staff::ids::STAFF_SIDR_AMINA],
    ).await.unwrap();
    let former_pupils: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM group_enrolments WHERE group_id = $1",
            &[&group],
        )
        .await
        .unwrap()
        .get(0);
    assert!(former_pupils > 0);
    let page = site.page(session).await;
    assert_eq!(
        page.matches("data-testid=\"office-pupil-row\"").count(),
        former_pupils as usize
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn empty_register_is_an_explicit_empty_table_without_absences() {
    let Some(site) = Site::start().await else {
        return;
    };
    let session = new_id();
    site.db.owner.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, (now() AT TIME ZONE 'Africa/Algiers')::date, TIME '08:00', TIME '09:00', $4, 'scheduled', 'one_off')",
        &[&session, &seed::ids::SIDR, &seed::scheduling::groups::ids::SIDR_FIRST_A, &seed::scheduling::staff::ids::STAFF_SIDR_AMINA],
    ).await.unwrap();
    site.db
        .owner
        .execute(
            "DELETE FROM group_enrolments WHERE group_id = $1",
            &[&seed::scheduling::groups::ids::SIDR_FIRST_A],
        )
        .await
        .unwrap();
    let page = site.page(session).await;
    assert!(page.contains("data-testid=\"register-roster-empty\""));
    assert!(page.contains("data-count=\"absent\" data-value=\"0\""));
    assert!(!page.contains("data-testid=\"office-pupil-row\""));
}
