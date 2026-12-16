//! Feature 013 FR-011–FR-014: office records retain state, provenance and append-only history.
use std::sync::Arc;

use access_tests::{TestDb, attendance::Who, new_id, seed};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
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

#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn teacher_roster_offline_window_is_bounded_and_cover_is_online_only_on_both_hosts() {
    let Some(site) = Site::start().await else {
        return;
    };
    let session = new_id();
    let absence = new_id();
    let decision = new_id();
    let assignment = new_id();
    let school = seed::ids::SIDR;
    let group = seed::scheduling::groups::ids::SIDR_FIRST_A;
    let teacher = seed::scheduling::staff::ids::STAFF_SIDR_AMINA;
    let substitute = seed::scheduling::staff::ids::STAFF_SIDR_KHALED;
    let director = Who::Director.membership();
    site.db.owner.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, (now() AT TIME ZONE 'Africa/Algiers')::date, TIME '08:00', TIME '09:00', $4, 'scheduled', 'one_off')",
        &[&session, &school, &group, &teacher],
    ).await.unwrap();
    let base = format!("/sessions/{session}/register");
    let view: Value = serde_json::from_str(
        &site
            .request(Who::Amina, Method::GET, &base, None, false)
            .await,
    )
    .unwrap();
    let cutoff =
        chrono::DateTime::parse_from_rfc3339(view["correction_window_ends_at"].as_str().unwrap())
            .unwrap();

    let origin = app::school_host::WebOrigin::production("https://manbitna.com", true).unwrap();
    let app = app::router_for_origin(app::Config::default(), &origin)
        .layer(axum::Extension(Db::new(TestSource(site.db.clone()))));
    let addresses = [("manbitna.com", "/s/sidr"), ("sidr.manbitna.com", "")];
    let get = |host, prefix, cookie| {
        app.clone().oneshot(
            Request::get(format!("https://{host}{prefix}/teacher{base}"))
                .header(header::HOST, host)
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
    };
    let owner = &site.db.owner;
    let cookie_for = |who: Who| async move {
        let token = Token::generate();
        owner.execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), account_id, $2, 'web', now() + interval '1 day' FROM memberships WHERE id = $1",
            &[&who.membership(), &token.hash().to_vec()],
        ).await.unwrap();
        format!("__Host-mb_session={}", token.encode())
    };
    let amina = cookie_for(Who::Amina).await;
    let khaled = cookie_for(Who::Morning).await;
    for (host, prefix) in addresses {
        let response = get(host, prefix, amina.clone()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "private, no-store"
        );
        let expiry: i64 = response.headers()["x-mb-register-offline-until"]
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(expiry, cutoff.timestamp_millis());
        let issued: i64 = response.headers()["x-mb-register-offline-at"]
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!(issued < expiry);
        let html = response.into_body().collect().await.unwrap().to_bytes();
        let sync = format!("data-sync-url=\"{prefix}/teacher{base}/sync\"");
        assert!(String::from_utf8_lossy(&html).contains(&sync));
    }

    let membership_end: chrono::DateTime<Utc> = owner
        .query_one(
            "UPDATE memberships SET ends_on = (now() AT TIME ZONE 'Africa/Algiers')::date + 1 \
          WHERE id = $1 RETURNING ends_on::timestamp AT TIME ZONE 'Africa/Algiers'",
            &[&Who::Amina.membership()],
        )
        .await
        .unwrap()
        .get(0);
    assert!(membership_end < cutoff);
    for (host, prefix) in addresses {
        let response = get(host, prefix, amina.clone()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()["x-mb-register-offline-until"],
            membership_end.timestamp_millis().to_string()
        );
    }

    site.db.owner.execute(
        "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reported_by) \
         VALUES ($1, $2, $3, date_trunc('day', now(), 'Africa/Algiers') + interval '7 hours', \
                 date_trunc('day', now(), 'Africa/Algiers') + interval '10 hours', $4)",
        &[&absence, &school, &teacher, &Who::Amina.membership()],
    ).await.unwrap();
    site.db.owner.execute(
        "UPDATE teacher_absences SET status = 'confirmed', confirmed_at = now(), confirmed_by = $2 WHERE id = $1",
        &[&absence, &director],
    ).await.unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO cover_decisions (id, school_id, session_id, absence_id, kind, decided_by) \
         VALUES ($1, $2, $3, $4, 'assigned', $5)",
            &[&decision, &school, &session, &absence, &director],
        )
        .await
        .unwrap();
    site.db.owner.execute(
        "INSERT INTO cover_assignments (id, school_id, decision_id, session_id, substitute_staff_id) \
         VALUES ($1, $2, $3, $4, $5)",
        &[&assignment, &school, &decision, &session, &substitute],
    ).await.unwrap();
    for (host, prefix) in addresses {
        let response = get(host, prefix, khaled.clone()).await.unwrap();
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "cover is still usable online"
        );
        assert!(
            !response
                .headers()
                .contains_key("x-mb-register-offline-until")
        );
        let index = app
            .clone()
            .oneshot(
                Request::get(format!("https://{host}{prefix}/teacher/registers"))
                    .header(header::HOST, host)
                    .header(header::COOKIE, &khaled)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(index.status(), StatusCode::OK);
        assert!(!index.headers().contains_key("x-mb-register-offline-until"));
    }

    let view: Value = serde_json::from_str(
        &site
            .request(Who::Morning, Method::GET, &base, None, false)
            .await,
    )
    .unwrap();
    assert_eq!(view["teacher_of_record"]["source"], "cover");
    let pupils: Vec<_> = view["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["student_id"])
        .collect();
    let now = Utc::now().to_rfc3339();
    let ops: Vec<_> = pupils
        .iter()
        .map(|id| {
            json!({
                "op_id": new_id(), "student_id": id, "mark": "present", "marked_at": now
            })
        })
        .collect();
    site.request(
        Who::Morning,
        Method::POST,
        &format!("{base}/sync"),
        Some(json!({
            "batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now, "student_ids": pupils}
        })),
        false,
    )
    .await;
    site.db.owner.execute(
        "UPDATE cover_assignments SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' WHERE id = $1",
        &[&assignment, &director],
    ).await.unwrap();
    for (host, prefix) in addresses {
        let response = get(host, prefix, khaled.clone()).await.unwrap();
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "the former submitter can still correct online"
        );
        assert!(
            !response
                .headers()
                .contains_key("x-mb-register-offline-until")
        );
    }

    fn after_correction_window() -> u64 {
        u64::try_from((Utc::now() + chrono::Duration::days(10)).timestamp_millis()).unwrap()
    }
    let expired = app::router_for_origin(
        app::Config {
            now_ms: after_correction_window,
            ..app::Config::default()
        },
        &origin,
    )
    .layer(axum::Extension(Db::new(TestSource(site.db.clone()))));
    for (host, prefix) in addresses {
        let response = expired
            .clone()
            .oneshot(
                Request::get(format!("https://{host}{prefix}/teacher{base}"))
                    .header(header::HOST, host)
                    .header(header::COOKIE, &khaled)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(
            !response
                .headers()
                .contains_key("x-mb-register-offline-until")
        );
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
    assert!(
        untouched.contains("dir=\"ltr\" data-testid=\"register-session-time\">08:00-09:00</bdi>")
    );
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
