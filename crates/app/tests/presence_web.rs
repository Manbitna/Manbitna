//! 038 guardian presence request on the web: compose and send from the pupil record, office tracking
//! with the reason, the guardian's detail, answer and Home card, hand-over, and nothing for a teacher
//! (FR-003, FR-005, FR-008, FR-013, FR-015, FR-018, FR-021, FR-022, FR-025, FR-033).

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::seed::{ids, students::ids as family};
use app::auth::{SESSION_COOKIE, Token};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use tower::ServiceExt;

use app::mail::{DevMailer, EmailQueue, Mailer, QueueError, QueuedInvitation, render_invitation};

struct InlineQueue(DevMailer);

impl EmailQueue for InlineQueue {
    fn enqueue<'a>(&'a self, m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string())).map_err(|e| QueueError(e.to_string()))?;
            self.0.send(&email).await.map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct FromTestDb(Arc<TestDb>);
struct TestConnection(Client);

impl Holder for TestConnection {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for FromTestDb {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestConnection(self.0.app().await))) })
    }
}

async fn session(db: &TestDb, membership: uuid::Uuid) -> Token {
    let token = Token::generate();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at)
             SELECT app.uuid_v7(), account_id, $2, 'web', now() + interval '1 day' FROM memberships WHERE id = $1",
            &[&membership, &&token.hash()[..]],
        )
        .await
        .unwrap();
    token
}

async fn get(router: &axum::Router, uri: &str, token: &Token) -> (StatusCode, String) {
    let request = Request::builder()
        .uri(uri)
        .header("cookie", format!("{SESSION_COOKIE}={}", token.encode()))
        .header("accept-language", "ar")
        .header("sec-fetch-mode", "navigate")
        .header("sec-fetch-dest", "document")
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    (status, String::from_utf8_lossy(&response.into_body().collect().await.unwrap().to_bytes()).into_owned())
}

async fn post(router: &axum::Router, uri: &str, token: &Token, body: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("cookie", format!("{SESSION_COOKIE}={}", token.encode()))
        .header("content-type", "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let location = response.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    (response.status(), location)
}

/// A form post whose answer is a page (status and body).
async fn post_page(router: &axum::Router, uri: &str, token: &Token, body: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("cookie", format!("{SESSION_COOKIE}={}", token.encode()))
        .header("content-type", "application/x-www-form-urlencoded")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn office_sends_tracks_and_hands_over_and_the_guardian_answers_on_the_web() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let db = Arc::new(db);
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let guardian = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let pupil = family::STUDENT_AMINE;

    // The record's header has the action on every tab for the office, not for a teacher (FR-005, FR-022).
    let ask = format!("/students/{pupil}/presence/new?urgency=urgent\"");
    let (st, record) = get(&router, &format!("/s/sidr/director/students/{pupil}"), &director).await;
    assert_eq!(st, StatusCode::OK);
    assert!(record.contains(&ask), "director header action missing on the overview");
    assert!(record.contains("profile-photo-sheet") && record.matches("data-profile-photo").count() == 1, "the photo form is in its sheet");
    let (_, record) = get(&router, &format!("/s/sidr/director/students/{pupil}?tab=guardians"), &director).await;
    assert!(record.contains(&ask) && record.contains("presence-ask"), "director actions missing on the guardians tab");
    let (_, record) = get(&router, &format!("/s/sidr/teacher/students/{pupil}?tab=guardians"), &teacher).await;
    assert!(!record.contains(&ask) && !record.contains("presence-ask"));

    // Compose, then send an urgent request with the medical reason.
    let (st, compose) = get(&router, &format!("/s/sidr/director/students/{pupil}/presence/new?urgency=urgent"), &director).await;
    assert_eq!(st, StatusCode::OK);
    assert!(compose.contains("presence-compose") && compose.contains("لا تكتب تفاصيل صحية أو طبية."));
    // The chosen kind is marked and styled (FR-038); the preview follows the reason and the note.
    assert!(compose.contains("urgency=urgent\" aria-current=\"page\" data-kind=\"danger\""), "urgent is the current segment");
    assert!(include_str!("../../../static/css/components.css").contains(".seg-item[aria-current=\"page\"]"), "the current segment has a style");
    assert!(compose.contains("data-preview-of=\"reason\"") && compose.contains("data-preview-of=\"note\""));
    let send = format!("/s/sidr/director/students/{pupil}/presence");
    let body = format!("urgency=urgent&reason=medical_emergency&guardian={}&confirm_no_recipient=1", family::GUARDIAN_FATIMA);
    let (st, to) = post(&router, &send, &director, &body).await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    assert!(to.contains("/s/sidr/director/presence/"), "sent to {to}");
    let request = to.rsplit('/').next().unwrap().to_string();

    // Office tracking shows the reason to the request handler; a teacher finds nothing (FR-003).
    let (st, tracking) = get(&router, &to, &director).await;
    assert_eq!(st, StatusCode::OK);
    assert!(tracking.contains("حالة صحية طارئة"));
    let (st, page) = get(&router, &format!("/s/sidr/teacher/presence/{request}"), &teacher).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(!page.contains("حالة صحية طارئة"));
    // A second urgent request goes to the open one (FR-008).
    let (_, again) = post(&router, &send, &director, &body.replace("medical_emergency", "teacher_absent")).await;
    assert!(again.ends_with(&request), "second urgent request went to {again}");

    // The guardian: Home card, detail with the reason, answer.
    let (st, home) = get(&router, "/s/sidr/guardian/", &guardian).await;
    assert_eq!(st, StatusCode::OK);
    assert!(home.contains("presence-guardian-cards"), "guardian home card missing");
    let here = format!("/s/sidr/guardian/presence/{request}");
    let (st, detail) = get(&router, &here, &guardian).await;
    assert_eq!(st, StatusCode::OK);
    assert!(detail.contains("حالة صحية طارئة") && detail.contains("presence-answer-coming"));
    let (st, back) = post(&router, &format!("{here}/answer"), &guardian, "kind=coming&eta_min=30").await;
    assert_eq!((st, back.as_str()), (StatusCode::SEE_OTHER, here.as_str()));
    let (_, tracking) = get(&router, &to, &director).await;
    assert!(tracking.contains("30"), "answer not on tracking");

    // Hand-over closes it; a later answer is refused (FR-015, FR-025).
    let collector = format!("collector=guardian:{}", family::GUARDIAN_FATIMA);
    let (st, _) = post(&router, &format!("{to}/handover"), &director, &collector).await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let (_, tracking) = get(&router, &to, &director).await;
    assert!(tracking.contains("presence-handover"));
    let (_, refused) = post(&router, &format!("{here}/answer"), &guardian, "kind=callMe").await;
    assert!(refused.ends_with("error=closed"), "answer after hand-over: {refused}");
    let state: String = db
        .owner
        .query_one("SELECT state FROM presence_requests WHERE id = $1::text::uuid", &[&request])
        .await
        .unwrap()
        .get(0);
    assert_eq!(state, "handed_over");
}

/// FR-021 to FR-025: a group request's tracking page, the printable list (no reason, recorded) and the
/// Today strip, for the office only.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn group_tracking_print_and_today_strip() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let (sidr, _) = access_tests::timetable::seed_both_schools(&db.owner).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sent = db::presence::group_send(&req, sidr.session, domain::presence::Reason::TeacherAbsent, None, "طلب حضور عاجل", access_tests::new_id())
        .await
        .unwrap()
        .expect("the test group has a pupil");
    req.commit().await.unwrap();
    let db = Arc::new(db);
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    // The collection list is a PDF (045), so this router needs the services.
    let mailer = app::mail::DevMailer::new(|_| {});
    let router = router.layer(axum::Extension(app::services::Services {
        settings: app::services::Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: app::mail::InvitationSender::new(Arc::new(InlineQueue(mailer)), app::mail::Quota::default()),
        profile_photos: None,
        logos: Arc::new(app::services::MemoryLogoStore::default()),
        code_limiter: Arc::new(app::services::Unlimited),
        background: Arc::new(app::services::Inline),
        pdf: Arc::new(app::pdf::FakePdf),
    }));
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = session(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;

    let group = format!("/s/sidr/director/presence/groups/{}", sent.group_id);
    let (st, page) = get(&router, &group, &director).await;
    assert_eq!(st, StatusCode::OK);
    assert!(page.contains("presence-group-summary") && page.contains("مكتب الإدارة"));
    let (st, print) = get(&router, &format!("{group}/print"), &director).await;
    assert_eq!(st, StatusCode::OK);
    assert!(print.starts_with("%PDF") && !print.contains("غياب الأستاذ وإلغاء الحصة"), "print shows the reason");
    let printed: i64 = db
        .owner
        .query_one("SELECT count(*) FROM presence_request_events WHERE kind = 'printed'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(printed, sent.requests.len() as i64);
    // FR-022: the office home's group card and the tracking page give the same «ردود الأولياء n/m».
    let replies = |html: &str| -> Option<String> {
        let at = html.find("ردود الأولياء ")?;
        Some(html[at..].chars().take_while(|c| *c != '<').collect::<String>().trim().to_string())
    };
    let (_, home) = get(&router, "/s/sidr/director/", &director).await;
    assert!(replies(&page).is_some(), "the tracking page shows its count");
    assert_eq!(replies(&home), replies(&page), "office home card and group tracking agree");
    let (st, today) = get(&router, "/s/sidr/director/office/today", &director).await;
    assert_eq!(st, StatusCode::OK);
    assert!(!today.contains("presence-strip"), "the sessions of today have no notice above them (046 FR-008)");
    let (st, _) = get(&router, &format!("/s/sidr/teacher/presence/groups/{}", sent.group_id), &teacher).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

/// FR-007, FR-016, FR-004/FR-014, FR-026: the not-reached row with its call link, co-guardians' answers on
/// the guardian page, a meeting with slots answered by a slot, close and cancel with a reason.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn call_list_co_guardians_meeting_slots_close_and_cancel_on_the_web() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let db = Arc::new(db);
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let director = session(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let fatima = session(&db, family::MEMBERSHIP_SIDR_FATIMA).await;
    let karim = session(&db, family::MEMBERSHIP_SIDR_KARIM).await;
    let pupil = family::STUDENT_AMINE;

    // Urgent to both parents; neither has a device, so both rows are on the call list at once (FR-007).
    let body = format!(
        "urgency=urgent&reason=teacher_absent&guardian={}&guardian={}&confirm_no_recipient=1",
        family::GUARDIAN_FATIMA,
        family::GUARDIAN_KARIM
    );
    let (st, to) = post(&router, &format!("/s/sidr/director/students/{pupil}/presence"), &director, &body).await;
    assert_eq!(st, StatusCode::SEE_OTHER, "{to}");
    let request = to.rsplit('/').next().unwrap().to_string();
    let (_, tracking) = get(&router, &to, &director).await;
    assert!(tracking.contains("لم يصله إشعار"), "not-reached rows");
    assert!(tracking.contains("purpose=presence_request"), "call link carries the request");

    // Karim answers «سيأتي شخص آخر»; Fatima sees it, never a number (FR-016).
    let (st, _) = post(
        &router,
        &format!("/s/sidr/guardian/presence/{request}/answer"),
        &karim,
        "kind=someone_else&eta_min=15&other_name=%D9%8A%D9%88%D8%B3%D9%81&other_relationship=%D8%A7%D9%84%D8%B9%D9%85",
    )
    .await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let (st, detail) = get(&router, &format!("/s/sidr/guardian/presence/{request}"), &fatima).await;
    assert_eq!(st, StatusCode::OK);
    assert!(detail.contains("presence-co-guardians") && detail.contains("يوسف"), "co-guardian answer");
    assert!(!detail.contains(access_tests::seed::students::KARIM_NUMBER_E164));

    // Cancel with a reason (FR-026): the guardian sees it cancelled.
    let (st, _) = post(&router, &format!("{to}/cancel"), &director, "reason=%D8%AE%D8%B7%D8%A3").await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let (_, tracking) = get(&router, &to, &director).await;
    assert!(tracking.contains("presence-cancelled"));

    // A meeting with two slots (FR-004): the compose tab, the guardian's slot, then close.
    let (st, compose) = get(&router, &format!("/s/sidr/director/students/{pupil}/presence/new?urgency=non_urgent"), &director).await;
    assert_eq!(st, StatusCode::OK);
    assert!(compose.contains("presence-slots") && compose.contains("name=\"reply_by\""));
    // One time is shown; the other four wait for the add button (FR-004).
    assert_eq!((compose.matches("data-slot>").count(), compose.matches("data-slot hidden>").count()), (1, 4));
    assert!(compose.contains("data-slot-add"), "add-a-time button");
    // The push names the school in its line, not only in its title (037 FR-018).
    let name: String = db.owner.query_one("SELECT name_ar FROM schools WHERE slug = 'sidr'", &[]).await.unwrap().get(0);
    assert!(compose.contains(&format!("لديك تنبيه جديد من {name}.")), "the push preview names the school");
    assert!(compose.contains("urgency=non_urgent\" aria-current=\"page\""), "non-urgent is the current segment");
    assert!(compose.contains("data-preview-of=\"subject\"") && compose.contains("data-preview-of=\"message\""));
    let day = (chrono::Utc::now() + chrono::Duration::days(3)).date_naive();
    let body = format!(
        "urgency=non_urgent&subject=%D9%84%D9%82%D8%A7%D8%A1&message=%D9%86%D9%88%D8%AF&slot_policy=slots_or_propose\
         &slot_date_0={day}&slot_time_0=09:00&slot_min_0=20&slot_date_1={day}&slot_time_1=11:00&slot_min_1=20\
         &reply_by={day}&guardian={}",
        family::GUARDIAN_FATIMA
    );
    let (st, meeting) = post(&router, &format!("/s/sidr/director/students/{pupil}/presence"), &director, &body).await;
    assert_eq!(st, StatusCode::SEE_OTHER, "{meeting}");
    let id = meeting.rsplit('/').next().unwrap().to_string();
    let slot: uuid::Uuid = db
        .owner
        .query_one("SELECT id FROM presence_request_slots WHERE request_id = $1::text::uuid ORDER BY starts_at DESC LIMIT 1", &[&id])
        .await
        .unwrap()
        .get(0);
    let (_, detail) = get(&router, &format!("/s/sidr/guardian/presence/{id}"), &fatima).await;
    assert!(detail.contains("presence-answer-propose"), "propose allowed");
    let (st, _) = post(&router, &format!("/s/sidr/guardian/presence/{id}/answer"), &fatima, &format!("kind=slot&slot_id={slot}")).await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let kind: String = db
        .owner
        .query_one("SELECT kind FROM presence_answers WHERE request_id = $1::text::uuid", &[&id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(kind, "slot");
    let (st, _) = post(&router, &format!("{meeting}/close"), &director, "").await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let state: String = db
        .owner
        .query_one("SELECT state FROM presence_requests WHERE id = $1::text::uuid", &[&id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(state, "closed");
}

/// FR-009 to FR-011, FR-005, FR-047: the direction cancels on the one confirmation, which offers the group request to a request handler
/// (counts and preview with «مكتب الإدارة»), not to a cover coordinator.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cover_cancel_confirmation_offers_the_group_request_to_handlers_only() {
    use access_tests::attendance::{self, Who};
    let Some(db) = attendance::start().await else {
        return;
    };
    let (sidr, _) = attendance::seed_both_schools(&db.owner).await;
    // FR-053: calling is ticked within the hour. At noon in a school's zone the lesson starts in 30 minutes, the
    // pupils' only one that day, whatever the hour the test runs at.
    let hour: i32 = db.owner.query_one("SELECT extract(hour FROM now() AT TIME ZONE 'UTC')::int4", &[]).await.unwrap().get(0);
    let zone = match 12 - hour {
        0 => "Etc/GMT".to_string(),
        ahead if ahead > 0 => format!("Etc/GMT-{ahead}"),
        behind => format!("Etc/GMT+{}", -behind),
    };
    db.owner.execute("UPDATE schools SET timezone = $1", &[&zone]).await.unwrap();
    db.owner
        .execute(
            "UPDATE sessions SET status = 'cancelled', cancel_reason = 'office' WHERE id <> $1 AND status IN ('scheduled', 'changed')",
            &[&sidr.rows.session],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "UPDATE sessions SET session_date = (now() AT TIME ZONE $2)::date, start_time = (now() AT TIME ZONE $2)::time + interval '30 minutes', \
                    end_time = (now() AT TIME ZONE $2)::time + interval '90 minutes' WHERE id = $1",
            &[&sidr.rows.session, &zone],
        )
        .await
        .unwrap();
    let db = Arc::new(db);
    let router = app::router(app::Config::default()).layer(axum::Extension(Db::new(FromTestDb(db.clone()))));
    let path = format!("/s/sidr/{{role}}/cover/sessions/{}", sidr.rows.session);
    let body = format!("absence_id={}&kind=cancelled&note=x", sidr.absence);
    let director = session(&db, Who::Director.membership()).await;
    let (st, _) = post_page(&router, &path.replace("{role}", "director"), &director, &body).await;
    assert_eq!(st, StatusCode::SEE_OTHER, "the cover desk opens the shared confirmation");
    let (st, page) = get(&router, &format!("/s/sidr/director/sessions/{}/cancel", sidr.rows.session), &director).await;
    assert_eq!(st, StatusCode::OK, "{page}");
    assert!(page.contains("presence-cover-option") && page.contains("name=\"ask_guardians\" value=\"1\" checked"));
    assert!(page.contains("مكتب الإدارة"), "default waiting place in the preview");
    // Confirming with the call opens the guardians' answers, and the session's page keeps the way back to them.
    let value = |name: &str| page.split_once(&format!("name=\"{name}\" value=\"")).and_then(|(_, r)| r.split_once('"')).expect(name).0.to_string();
    let form = format!("cancellation_id={}&revision={}&reason=school_circumstance&ask_guardians=1&notify=1", value("cancellation_id"), value("revision"));
    let session_path = format!("/s/sidr/director/sessions/{}", sidr.rows.session);
    let (st, to) = post(&router, &format!("{session_path}/cancel"), &director, &form).await;
    assert_eq!(st, StatusCode::SEE_OTHER, "{to}");
    assert!(to.contains("/s/sidr/director/presence/groups/"), "{to}");
    let (_, own) = get(&router, &format!("{session_path}/register"), &director).await;
    assert!(own.contains("session-call-answers") && own.contains(&to), "{own}");
    let coordinator = session(&db, Who::Coordinator.membership()).await;
    let (_, page) = post_page(&router, &path.replace("{role}", "teacher"), &coordinator, &body).await;
    assert!(!page.contains("presence-cover-option"), "coordinator gets no option");
}
