//! 055 over HTTP: who is offered a voice lesson under each release, and what a withdrawal stops.
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![cfg(not(feature = "demo"))]
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use access_tests::seed::{self, ids, students::ids as students};
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::inbox::delivery::{MailTransport, Outbound, Push, PushAlert, Work, process};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::realtimekit::{Method as ProviderMethod, Presets, RealtimeKit, Transport};
use app::release::{Releases, SCHOOL_FLAG, field};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use db::tokio_postgres::Client;
use db::voice_lessons;
use http_body_util::BodyExt;
use std::sync::atomic::{AtomicUsize, Ordering};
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

async fn site(releases: &'static Releases) -> Option<Site> {
    Some(site_on(TestDb::start().await?, releases))
}

fn site_on(db: TestDb, releases: &'static Releases) -> Site {
    let db = Arc::new(db);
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
    let app = router(Config { voice_live: true, releases, ..Config::default() }).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services));
    Site { app, db }
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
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

}

/// A voice provider that only counts the calls that reach it, and fails them.
#[derive(Default)]
struct Provider(AtomicUsize);

impl Transport for Provider {
    fn request<'a>(&'a self, _: ProviderMethod, _: &'a str, _: &'a str, _: Option<String>) -> BoxFuture<'a, Result<app::mail::HttpReply, app::realtimekit::Error>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Err(app::realtimekit::Error::Transport) })
    }
}

struct NoPush;

impl Push for NoPush {
    fn send<'a>(&'a self, _: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), app::mail::MailError>> {
        Box::pin(async { Ok(()) })
    }
}

/// Publishes the lesson-started alert and runs its queued dispatches under `releases`; returns how
/// many mails left.
async fn alerts(site: &Site, releases: &'static Releases, lesson: Uuid) -> usize {
    let mut app = site.db.app().await;
    let request = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let intent = db::inbox::dispatch::voice_started(&request, lesson).await.unwrap().unwrap();
    request.commit().await.unwrap();
    let mailer = DevMailer::new(|_| {});
    let ports = Outbound { push: Arc::new(NoPush), email: Arc::new(MailTransport(Arc::new(mailer.clone()))), releases, log: None };
    let settings = Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let source = Db::new(TestSource(site.db.clone()));
    let mut queue = vec![Work::InboxFanout { school_id: ids::SIDR, intent_id: intent }];
    while let Some(work) = queue.pop() {
        queue.extend(process(&source, &ports, &settings, work, (Config::default().now_ms)()).await.unwrap());
    }
    mailer.outbox().len()
}

/// What the flag service answers, changed by each step. `None` is a service that cannot answer.
#[derive(Clone, Default)]
struct Flags(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    school: Option<bool>,
    excluded_teachers: Vec<Uuid>,
}

impl Flags {
    fn releases(&self) -> &'static Releases {
        let state = self.0.clone();
        Releases::fixed(move |key, context| {
            let state = state.lock().unwrap();
            if key == SCHOOL_FLAG {
                return state.school.filter(|_| field(context, "schoolId") == Some(ids::SIDR.to_string().as_str())).or(state.school.map(|_| false));
            }
            let teacher = field(context, "teacherId").unwrap_or_default();
            Some(!state.excluded_teachers.iter().any(|id| id.to_string() == teacher))
        })
    }

    fn set(&self, school: Option<bool>, excluded_teachers: &[Uuid]) {
        *self.0.lock().unwrap() = State { school, excluded_teachers: excluded_teachers.to_vec() };
    }
}

#[tokio::test]
async fn a_release_offers_voice_by_school_then_teacher_and_a_withdrawal_stops_new_joins() {
    let flags = Flags::default();
    let Some(site) = site(flags.releases()).await else { return };
    let owner = &site.db.owner;
    let slug: String = owner.query_one("SELECT slug FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let policy = format!("/s/{slug}/director/voice-lessons/settings");

    // Unreleased, then unknown: nothing is offered and direct requests are refused.
    for school in [Some(false), None] {
        flags.set(school, &[]);
        assert_eq!(site.get(&policy, &director).await.status, StatusCode::NOT_FOUND);
        assert_eq!(site.form(&policy, &director, &[("enabled", "1")]).await.status, StatusCode::NOT_FOUND);
        assert!(!site.get(&format!("/s/{slug}/teacher/schedule"), &teacher).await.body.contains("/voice-lesson"));
    }

    flags.set(Some(true), &[]);
    assert_eq!(site.form(&policy, &director, &[("enabled", "1")]).await.status, StatusCode::SEE_OTHER);
    let mut app = site.db.app().await;
    let (group, session) = running_session(&site.db, ids::SIDR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let setup = format!("/s/{slug}/teacher/sessions/{session}/voice-lesson");
    let week = format!("/s/{slug}/teacher/schedule");
    // A start needs a known release (FR-007).
    for school in [Some(false), None] {
        flags.set(school, &[]);
        assert_eq!(site.form(&setup, &teacher, &[("client_id", &new_id().to_string()), ("audience", "whole")]).await.status, StatusCode::NOT_FOUND);
    }
    flags.set(Some(true), &[]);
    assert!(site.get(&week, &teacher).await.body.contains(&setup));
    assert_eq!(site.get(&setup, &teacher).await.status, StatusCode::OK);

    // Narrowed away from this teacher: no entry, but the school's setting stays (FR-003).
    flags.set(Some(true), &[ids::MEMBERSHIP_SIDR_AMINA_TEACHER]);
    assert!(!site.get(&week, &teacher).await.body.contains(&setup));
    assert_eq!(site.get(&setup, &teacher).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.form(&setup, &teacher, &[("client_id", &new_id().to_string()), ("audience", "whole")]).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get(&policy, &director).await.status, StatusCode::OK);

    // A live lesson of an included teacher, with one pupil who has an account.
    flags.set(Some(true), &[]);
    let (account, member) = (new_id(), new_id());
    owner.execute("INSERT INTO accounts (id, email) VALUES ($1, 'pupil@example.test')", &[&account]).await.unwrap();
    owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by)
             SELECT $1, s.school_id, s.person_id, $2, 'student', 'active', DATE '2025-09-01', $3
             FROM students s JOIN group_enrolments e ON e.student_id = s.id
             WHERE e.group_id = $4 AND s.status = 'enrolled' AND e.ends_on IS NULL LIMIT 1",
            &[&member, &account, &ids::MEMBERSHIP_SIDR_DIRECTOR, &group],
        )
        .await
        .unwrap();
    let request = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let audience = voice_lessons::audience(&request, session).await.unwrap();
    let lesson = voice_lessons::start(&request, session, new_id(), &audience.revision, None).await.unwrap().id;
    request.commit().await.unwrap();
    let pupil: Uuid = owner
        .query_one("SELECT pupil_id FROM voice_recipients WHERE lesson_id = $1 AND membership_id = $2", &[&lesson, &member])
        .await
        .unwrap()
        .get(0);
    let role = "student";
    let family = site.cookie_for(member).await;
    let home = format!("/s/{slug}/{role}/?child={pupil}");
    let card = format!("/s/{slug}/{role}/voice-lessons/{lesson}");
    // The notification category follows the school's release (FR-003).
    let preferences = format!("/s/{slug}/{role}/notifications/preferences");
    let category = r#"value="voice_lessons""#;
    assert!(site.get(&preferences, &family).await.body.contains(category));
    for school in [Some(false), None] {
        flags.set(school, &[]);
        assert!(!site.get(&preferences, &family).await.body.contains(category));
    }
    flags.set(Some(true), &[]);
    assert!(site.get(&home, &family).await.body.contains(&card));
    // The host's release decides for the invited family (FR-004); unknown keeps a live lesson (FR-007).
    flags.set(None, &[]);
    assert!(site.get(&home, &family).await.body.contains(&card));

    flags.set(Some(false), &[]);
    assert!(!site.get(&home, &family).await.body.contains(&card));

    // A queued alert of a released lesson leaves; of a withdrawn one it is dropped at delivery
    // (FR-007). One alert per lesson, so two lessons.
    owner.execute("UPDATE voice_lessons SET closed_at = now(), close_reason = 'teacher_ended' WHERE id = $1", &[&lesson]).await.unwrap();
    owner
        .execute("INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled) VALUES ($1, $2, 'voice_lessons', true)", &[&ids::SIDR, &member])
        .await
        .unwrap();
    let mut real = Uuid::nil();
    for released in [true, false] {
        owner.execute("UPDATE voice_lessons SET closed_at = now(), close_reason = 'teacher_ended' WHERE id = $1 AND closed_at IS NULL", &[&real]).await.unwrap();
        let request = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
        let audience = voice_lessons::audience(&request, session).await.unwrap();
        real = voice_lessons::start_real(&request, session, new_id(), &audience.revision, None).await.unwrap().id;
        request.commit().await.unwrap();
        owner.execute("UPDATE voice_lessons SET media_live_at = now(), provider_meeting_id = $2 WHERE id = $1", &[&real, &new_id()]).await.unwrap();
        flags.set(Some(released), &[]);
        assert_eq!(alerts(&site, flags.releases(), real).await > 0, released);
    }
    // An unknown release lets a join reach the voice provider, an off one does not.
    let provider = Arc::new(Provider::default());
    let presets = Presets { host: new_id(), listener: new_id(), speaker: new_id() };
    let kit = RealtimeKit::new(provider.clone(), &"a".repeat(32), new_id(), "fictional-token", presets).unwrap();
    let with_provider = Site { app: site.app.clone().layer(axum::Extension(kit)), db: site.db.clone() };
    let admit = format!("/s/{slug}/teacher/voice-lessons/{real}/admit");
    flags.set(Some(false), &[]);
    assert_eq!(with_provider.form(&admit, &teacher, &[("command", "join")]).await.status, StatusCode::NOT_FOUND);
    assert_eq!(provider.0.load(Ordering::SeqCst), 0);
    flags.set(None, &[]);
    assert_eq!(with_provider.form(&admit, &teacher, &[("command", "join")]).await.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(provider.0.load(Ordering::SeqCst), 1);
}

/// Today, all day: أمينة is absent and the second teacher covers one of أمينة's groups, the one
/// أمين is in. Returns the group and the covered session.
async fn cover_today(db: &TestDb) -> (Uuid, Uuid) {
    let owner = &db.owner;
    let row = owner
        .query_one(
            "SELECT a.group_id, a.staff_id, (now() AT TIME ZONE sc.timezone)::date FROM teaching_assignments a
             JOIN staff st ON (st.school_id, st.id) = (a.school_id, a.staff_id)
             JOIN memberships m ON (m.school_id, m.person_id) = (st.school_id, st.person_id)
             JOIN group_enrolments e ON (e.school_id, e.group_id) = (a.school_id, a.group_id)
             JOIN schools sc ON sc.id = a.school_id
             WHERE m.id = $1 AND e.student_id = $2 AND e.ends_on IS NULL LIMIT 1",
            &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &students::STUDENT_AMINE],
        )
        .await
        .unwrap();
    let (group, absent): (Uuid, Uuid) = (row.get(0), row.get(1));
    // أمين's mother is a verified guardian, so lessons may invite her.
    owner.execute("UPDATE guardians SET identity_verified_at = now(), identity_verified_by = $1, identity_verification_document = 'id_card' WHERE school_id = $2 AND identity_verified_at IS NULL", &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR]).await.unwrap();
    owner.execute("UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'family_booklet' WHERE school_id = $2 AND verified_at IS NULL", &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR]).await.unwrap();
    let today: chrono::NaiveDate = row.get(2);
    let substitute: Uuid = owner
        .query_one(
            "SELECT st.id FROM staff st JOIN memberships m ON (m.school_id, m.person_id) = (st.school_id, st.person_id) WHERE m.id = $1",
            &[&students::MEMBERSHIP_SIDR_TEACHER2],
        )
        .await
        .unwrap()
        .get(0);
    let (session, absence, decision) = (new_id(), new_id(), new_id());
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, source)
             VALUES ($1, $2, $3, $4, TIME '00:00', TIME '23:59:59', 'one_off')",
            &[&session, &ids::SIDR, &group, &today],
        )
        .await
        .unwrap();
    owner
        .execute(
            "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reason, status, reported_by, reported_at, entered_after_start)
             VALUES ($1, $2, $3, now() - interval '30 hours', now() + interval '30 hours', 'fictional', 'reported', $4, now(), true)",
            &[&absence, &ids::SIDR, &absent, &director],
        )
        .await
        .unwrap();
    owner
        .execute("UPDATE teacher_absences SET status = 'confirmed', confirmed_by = $2, confirmed_at = now() WHERE id = $1", &[&absence, &director])
        .await
        .unwrap();
    owner
        .execute(
            "INSERT INTO cover_decisions (id, school_id, session_id, absence_id, kind, decided_by) VALUES ($1, $2, $3, $4, 'assigned', $5)",
            &[&decision, &ids::SIDR, &session, &absence, &director],
        )
        .await
        .unwrap();
    owner
        .execute(
            "INSERT INTO cover_assignments (id, school_id, decision_id, session_id, substitute_staff_id) VALUES ($1, $2, $3, $4, $5)",
            &[&new_id(), &ids::SIDR, &decision, &session, &substitute],
        )
        .await
        .unwrap();
    (group, session)
}

#[tokio::test]
async fn a_substitute_is_released_as_themselves_and_their_pupils_guardian_joins() {
    let flags = Flags::default();
    let Some(db) = access_tests::attendance::start().await else { return };
    let (_, session) = cover_today(&db).await;
    let site = site_on(db, flags.releases());
    let owner = &site.db.owner;
    let slug: String = owner.query_one("SELECT slug FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let substitute = students::MEMBERSHIP_SIDR_TEACHER2;
    let teacher = site.cookie_for(substitute).await;
    let guardian = site.cookie_for(students::MEMBERSHIP_SIDR_FATIMA).await;
    flags.set(Some(true), &[]);
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let policy = format!("/s/{slug}/director/voice-lessons/settings");
    assert_eq!(site.form(&policy, &director, &[("enabled", "1")]).await.status, StatusCode::SEE_OTHER);

    // The substitute's own membership decides, not the absent teacher's (FR-002, FR-004).
    let setup = format!("/s/{slug}/teacher/sessions/{session}/voice-lesson");
    flags.set(Some(true), &[substitute]);
    assert_eq!(site.get(&setup, &teacher).await.status, StatusCode::NOT_FOUND);
    flags.set(Some(true), &[ids::MEMBERSHIP_SIDR_AMINA_TEACHER]);
    assert_eq!(site.get(&setup, &teacher).await.status, StatusCode::OK);

    let mut app = site.db.app().await;
    let request = site.db.act_as(&mut app, substitute).await;
    let audience = voice_lessons::audience(&request, session).await.unwrap();
    let lesson = voice_lessons::start_real(&request, session, new_id(), &audience.revision, None).await.unwrap().id;
    request.commit().await.unwrap();
    owner.execute("UPDATE voice_lessons SET media_live_at = now(), provider_meeting_id = $2 WHERE id = $1", &[&lesson, &new_id()]).await.unwrap();

    // أمين's mother, invited by that lesson, follows the host's release (FR-004).
    let pupil = students::STUDENT_AMINE;
    let home = format!("/s/{slug}/guardian/?child={pupil}");
    let card = format!("/s/{slug}/guardian/voice-lessons/{lesson}");
    let admit = format!("{card}/admit");
    let join = [("command", "join"), ("child", &pupil.to_string())];
    let provider = Arc::new(Provider::default());
    let presets = Presets { host: new_id(), listener: new_id(), speaker: new_id() };
    let kit = RealtimeKit::new(provider.clone(), &"a".repeat(32), new_id(), "fictional-token", presets).unwrap();
    let with_provider = Site { app: site.app.clone().layer(axum::Extension(kit)), db: site.db.clone() };
    assert!(site.get(&home, &guardian).await.body.contains(&card));
    assert_eq!(with_provider.form(&admit, &guardian, &join).await.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(provider.0.load(Ordering::SeqCst), 1);
    flags.set(Some(true), &[substitute]);
    assert!(!site.get(&home, &guardian).await.body.contains(&card));
    assert_eq!(with_provider.form(&admit, &guardian, &join).await.status, StatusCode::NOT_FOUND);
    assert_eq!(provider.0.load(Ordering::SeqCst), 1);
}

/// A lesson of one of the teacher's groups, running now; the school's other lessons today are cancelled.
async fn running_session(db: &TestDb, school: Uuid, teacher: Uuid) -> (Uuid, Uuid) {
    let row = db.owner.query_one(
        "SELECT a.group_id, st.id FROM memberships m
           JOIN staff st ON (st.school_id, st.person_id) = (m.school_id, m.person_id)
           JOIN teaching_assignments a ON (a.school_id, a.staff_id) = (st.school_id, st.id)
           JOIN group_enrolments e ON (e.school_id, e.group_id) = (a.school_id, a.group_id)
          WHERE m.id = $1 AND a.ends_on IS NULL AND e.ends_on IS NULL
          GROUP BY 1, 2 ORDER BY count(*) DESC, 1 LIMIT 1",
        &[&teacher],
    ).await.unwrap();
    let (group, staff): (Uuid, Uuid) = (row.get(0), row.get(1));
    db.owner.execute(
        "UPDATE sessions s SET status = 'cancelled', cancel_reason = 'office' FROM schools sc
          WHERE sc.id = s.school_id AND s.school_id = $1 AND s.status IN ('scheduled', 'changed')
            AND s.session_date = (now() AT TIME ZONE sc.timezone)::date",
        &[&school],
    ).await.unwrap();
    let session = new_id();
    db.owner.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source)
         SELECT $1, sc.id, $3, local.at::date,
                CASE WHEN (local.at - interval '10 minutes')::date = local.at::date
                     THEN (local.at - interval '10 minutes')::time ELSE time '00:00' END,
                CASE WHEN (local.at + interval '50 minutes')::date = local.at::date
                     THEN (local.at + interval '50 minutes')::time ELSE time '23:59:59' END,
                $4, 'one_off'
           FROM schools sc, LATERAL (SELECT now() AT TIME ZONE sc.timezone AS at) local
          WHERE sc.id = $2",
        &[&session, &school, &group, &staff],
    ).await.unwrap();
    (group, session)
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}
