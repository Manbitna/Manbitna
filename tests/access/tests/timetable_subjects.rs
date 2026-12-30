//! Timetables where you look for them (feature 019; FR-009 to FR-014, SC-005, SC-006; constitution II, III).
//!
//! Who may open the week of which group, teacher, room or student, on the web and over the API, in both
//! fixture schools. A refused subject and an unknown one must answer exactly alike (FR-012): see
//! [`assert_same_refusal`]. Phase 2 holds the read-level checks (teacher reach in `family_week`, the
//! subject calendar); the story phases add the page and API cases.

use std::sync::Arc;

use access_tests::timetable::published_sidr_week;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{MemoryTimetableQueue, TimetableQueue};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use chrono::Duration;
use db::timetable::reads::{CalendarViewer, Reach, Subject, family_week, week_calendar};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use seed::students::ids as people;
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

#[allow(dead_code)]
struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    Some(site_on(TestDb::start().await?))
}

/// The site on a database with the 004 fixtures too, for the student persona (Omar).
async fn attendance_site() -> Option<Site> {
    Some(site_on(access_tests::attendance::start().await?))
}

fn site_on(db: TestDb) -> Site {
    let db = Arc::new(db);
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
    let shared: TimetableQueue = Arc::new(MemoryTimetableQueue::default());
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services)).layer(axum::Extension(shared));
    Site { app, db }
}

#[allow(dead_code)]
struct Reply {
    status: StatusCode,
    body: String,
    location: String,
}

#[allow(dead_code)]
impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        let location = parts.headers.get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        Reply { status: parts.status, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(), location }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap()).await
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
                 SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        token.encode()
    }

    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
    }

    /// A pupil of the group, enrolled today, preferring one who is in `also` as well when given.
    async fn pupil_of(&self, group: Uuid, also: Option<Uuid>) -> Uuid {
        self.db
            .owner
            .query_one(
                // The school's today, not the server's: the fixtures start in each school's time zone.
                "SELECT e.student_id FROM group_enrolments e JOIN students s ON s.id = e.student_id AND s.status = 'enrolled' \
                   JOIN LATERAL (SELECT (now() AT TIME ZONE sc.timezone)::date AS d FROM schools sc WHERE sc.id = e.school_id) t ON true \
                  WHERE e.group_id = $1 AND e.starts_on <= t.d AND (e.ends_on IS NULL OR t.d < e.ends_on) \
                    AND ($2::uuid IS NULL OR EXISTS (SELECT FROM group_enrolments o WHERE o.group_id = $2 AND o.student_id = e.student_id \
                         AND o.starts_on <= t.d AND (o.ends_on IS NULL OR t.d < o.ends_on))) \
                  ORDER BY e.student_id LIMIT 1",
                &[&group, &also],
            )
            .await
            .unwrap()
            .get(0)
    }
}

/// FR-012: a refused subject and an unknown subject answer alike, status and body, so a refusal says
/// nothing about whether the subject exists.
#[allow(dead_code)]
fn assert_same_refusal(refused: &Reply, unknown: &Reply, what: &str) {
    assert!(refused.status.is_client_error(), "{what}: refused answered {}", refused.status);
    assert_eq!(refused.status, unknown.status, "{what}: refused and unknown differ in status");
    assert_eq!(strip_nonce(&refused.body), strip_nonce(&unknown.body), "{what}: refused and unknown differ in body");
}

/// The page without its script nonce, which is new on every response whatever it answers.
fn strip_nonce(body: &str) -> String {
    body.split("nonce=\"").enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once('"').map_or(part, |(_, rest)| rest) }).collect()
}

// ---------------------------------------------------------------------------------------------
// T004: a teacher reaches the week of a pupil of a group they teach today, and nothing else

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_reaches_only_the_weeks_of_pupils_in_a_group_they_teach_today() {
    let Some(site) = site().await else { return };
    let (_, _, from, today) = published_sidr_week(&site.db, 0).await;
    let to = from + Duration::days(7);
    let amina = ids::PERSON_SIDR_AMINA;
    let pupil = site.pupil_of(gid::SIDR_FIRST_A, None).await;
    let both = site.pupil_of(gid::SIDR_FIRST_A, Some(gid::SIDR_SECOND_B)).await;
    let mut app = site.db.app().await;

    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let week = family_week(&req.tx, amina, Reach::Teacher, pupil, today, from, to).await.unwrap().expect("a pupil of her group");
    assert!(week.sessions.iter().any(|s| s.group_id == gid::SIDR_FIRST_A), "her group's sessions");
    // A pupil in two groups: the other group's sessions are in the pupil's week too (US3 scenario 2).
    let week = family_week(&req.tx, amina, Reach::Teacher, both, today, from, to).await.unwrap().expect("a pupil in two groups");
    assert!(week.sessions.iter().any(|s| s.group_id == gid::SIDR_SECOND_B), "the other group's sessions: {:?}", week.sessions.iter().map(|s| &s.group_label).collect::<Vec<_>>());
    for (who, student) in [("a pupil of a colleague's group", people::STUDENT_SALMA), ("a student of the other school", people::STUDENT_NOUR_FIRST), ("no such student", new_id())] {
        assert!(family_week(&req.tx, amina, Reach::Teacher, student, today, from, to).await.unwrap().is_none(), "{who}");
    }
    drop(req);

    // A withdrawn pupil is out of reach (the same rule as relationships::teacher::reaches_student).
    site.db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&both]).await.unwrap();
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(family_week(&req.tx, amina, Reach::Teacher, both, today, from, to).await.unwrap().is_none(), "a withdrawn pupil");
    drop(req);

    // Assignments that end today reach nothing from today on (constitution III).
    site.db
        .owner
        .execute("UPDATE teaching_assignments SET ends_on = $2, ended_reason = 'اختبار' WHERE staff_id = $1", &[&staff::STAFF_SIDR_AMINA, &today])
        .await
        .unwrap();
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(family_week(&req.tx, amina, Reach::Teacher, pupil, today, from, to).await.unwrap().is_none(), "the ended assignment reaches nothing");
}

// ---------------------------------------------------------------------------------------------
// T005: the calendar shades a subject's week with the subject's programmes only

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_subject_week_is_shaded_by_the_subjects_programmes_only() {
    let Some(site) = site().await else { return };
    let (_, _, from, _) = published_sidr_week(&site.db, 0).await;
    let to = from + Duration::days(7);
    let arabic: Uuid = site.db.owner.query_one("SELECT programme_id FROM groups WHERE id = $1", &[&gid::SIDR_ARABIC_BEGINNERS]).await.unwrap().get(0);
    let exception = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, programme_id, status, created_by) \
             VALUES ($6, $1, 'closure', 'إغلاق برنامج العربية', $2, $3, $4, 'draft', $5)",
            &[&ids::SIDR, &from, &to, &arabic, &ids::MEMBERSHIP_SIDR_DIRECTOR, &exception],
        )
        .await
        .unwrap();
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let published = site.api(Method::POST, &format!("/api/v1/m/{}/changes/publish", ids::MEMBERSHIP_SIDR_DIRECTOR), &director, Some(json!({ "calendar_exception_ids": [exception] }))).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    let shaded = |days: &[db::timetable::reads::CalendarDay]| days.iter().any(|d| d.exceptions.iter().any(|e| e.name == "إغلاق برنامج العربية"));
    let both = site.pupil_of(gid::SIDR_FIRST_A, Some(gid::SIDR_SECOND_B)).await;
    let two_programmes = site.pupil_of(gid::SIDR_ARABIC_BEGINNERS, Some(gid::SIDR_FIRST_A)).await;

    let mut app = site.db.app().await;
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // The office-wide read shows it; a full-time group's, teacher's, room's or pupil's week does not.
    assert!(shaded(&week_calendar(&req, CalendarViewer::Office, from, to, None).await.unwrap()));
    for subject in [
        Subject::Group(gid::SIDR_FIRST_A),
        Subject::Teacher(staff::STAFF_SIDR_AMINA),
        Subject::Room(seed::scheduling::calendar::ids::SIDR_ROOM_1),
        Subject::Student(both),
    ] {
        let days = week_calendar(&req, CalendarViewer::Subject(subject), from, to, None).await.unwrap();
        assert_eq!(days.len(), 7, "{subject:?}");
        assert!(!shaded(&days), "{subject:?}: another programme's closure");
    }
    // The Arabic group, its teacher, its room and a full-time pupil who also learns Arabic carry it.
    for subject in [
        Subject::Group(gid::SIDR_ARABIC_BEGINNERS),
        Subject::Teacher(staff::STAFF_SIDR_KHALED),
        Subject::Room(seed::scheduling::calendar::ids::SIDR_ROOM_3),
        Subject::Student(two_programmes),
    ] {
        assert!(shaded(&week_calendar(&req, CalendarViewer::Subject(subject), from, to, None).await.unwrap()), "{subject:?}");
    }
    // Sidr rests on Friday and Saturday (ISO 5, 6).
    let days = week_calendar(&req, CalendarViewer::Subject(Subject::Group(gid::SIDR_FIRST_A)), from, to, None).await.unwrap();
    use chrono::Datelike;
    assert!(days.iter().all(|d| d.rest == matches!(d.date.weekday().number_from_monday(), 5 | 6)), "Sidr's weekend");
    drop(req);

    // A teacher may ask for a group or a pupil, never a teacher or a room; a guardian for no subject.
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(week_calendar(&req, CalendarViewer::Subject(Subject::Group(gid::SIDR_FIRST_A)), from, to, None).await.unwrap().len(), 7);
    assert_eq!(week_calendar(&req, CalendarViewer::Subject(Subject::Student(both)), from, to, None).await.unwrap().len(), 7);
    assert!(week_calendar(&req, CalendarViewer::Subject(Subject::Teacher(staff::STAFF_SIDR_KHALED)), from, to, None).await.unwrap().is_empty());
    assert!(week_calendar(&req, CalendarViewer::Subject(Subject::Room(seed::scheduling::calendar::ids::SIDR_ROOM_3)), from, to, None).await.unwrap().is_empty());
    drop(req);
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert!(week_calendar(&req, CalendarViewer::Subject(Subject::Student(people::STUDENT_SALMA)), from, to, None).await.unwrap().is_empty());
    drop(req);

    // The second school: its own weekend (Saturday and Sunday), and none of Sidr's closures.
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let days = week_calendar(&req, CalendarViewer::Subject(Subject::Group(gid::NOUR_FIRST)), from, to, None).await.unwrap();
    assert_eq!(days.len(), 7);
    assert!(days.iter().all(|d| d.rest == matches!(d.date.weekday().number_from_monday(), 6 | 7)), "Nour's weekend");
    assert!(!shaded(&days));
    assert!(!shaded(&week_calendar(&req, CalendarViewer::Subject(Subject::Group(gid::SIDR_ARABIC_BEGINNERS)), from, to, None).await.unwrap()), "Sidr's group from Nour");
}

// ---------------------------------------------------------------------------------------------
// T007: the subject heading, the teacher's link set, and the reach check that answers like "unknown"

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_subject_resolves_only_in_its_own_school_and_reach_follows_the_policy() {
    use app::web::subject_week::{LinkSet, may_view};
    use db::timetable::reads::{Filter, office_sessions, subject_heading, teacher_links};
    let Some(site) = site().await else { return };
    let (_, _, from, _) = published_sidr_week(&site.db, 0).await;
    let to = from + Duration::days(7);
    let pupil = site.pupil_of(gid::SIDR_FIRST_A, None).await;
    // A room more than one group meets in.
    let room: Uuid = site
        .db
        .owner
        .query_one("SELECT room_id FROM sessions WHERE room_id IS NOT NULL GROUP BY room_id HAVING count(DISTINCT group_id) > 1 ORDER BY count(*) DESC LIMIT 1", &[])
        .await
        .unwrap()
        .get(0);
    let mut app = site.db.app().await;

    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let links = LinkSet::load(&req, from).await.unwrap();
    for subject in [Subject::Group(gid::SIDR_FIRST_A), Subject::Teacher(staff::STAFF_SIDR_AMINA), Subject::Room(room), Subject::Student(pupil)] {
        let (_, heading) = subject_heading(&req.tx, subject, &req.actor.school.timezone).await.unwrap();
        let heading = heading.unwrap_or_else(|| panic!("{subject:?}"));
        assert!(heading.active && (heading.name_ar.is_some() || heading.name_latin.is_some()), "{subject:?}");
        assert!(may_view(&req.actor, subject, &links), "the office opens {subject:?}");
    }
    let (today, _) = subject_heading(&req.tx, Subject::Group(gid::SIDR_FIRST_A), &req.actor.school.timezone).await.unwrap();
    assert_eq!(today, db::timetable::today(&req).await.unwrap(), "the heading carries the school's today");
    for subject in [Subject::Group(gid::NOUR_FIRST), Subject::Student(people::STUDENT_NOUR_FIRST), Subject::Group(new_id())] {
        assert!(subject_heading(&req.tx, subject, &req.actor.school.timezone).await.unwrap().1.is_none(), "{subject:?} is not Sidr's");
    }
    // The office reads a pupil's week through the student read.
    assert!(family_week(&req.tx, req.actor.person_id, Reach::Office, pupil, today, from, to).await.unwrap().is_some_and(|w| !w.sessions.is_empty()));
    let in_room = office_sessions(&req.tx, from, to, &Filter { room_id: Some(room), ..Filter::default() }).await.unwrap();
    assert!(in_room.iter().any(|v| v.group_id != in_room[0].group_id), "a shared room's week holds several groups");
    drop(req);

    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let (groups, own) = teacher_links(&req.tx, ids::PERSON_SIDR_AMINA, today).await.unwrap();
    assert!(groups.contains(&gid::SIDR_FIRST_A) && !groups.contains(&gid::SIDR_SECOND_B), "{groups:?}");
    assert_eq!(own, [staff::STAFF_SIDR_AMINA]);
    let links = LinkSet::load(&req, today).await.unwrap();
    assert!(may_view(&req.actor, Subject::Group(gid::SIDR_FIRST_A), &links));
    // A pupil's week passes the role here; the student read decides reach.
    assert!(may_view(&req.actor, Subject::Student(people::STUDENT_SALMA), &links));
    for subject in [Subject::Group(gid::SIDR_SECOND_B), Subject::Teacher(staff::STAFF_SIDR_KHALED), Subject::Room(room)] {
        assert!(!may_view(&req.actor, subject, &links), "a teacher does not open {subject:?}");
    }
    // A teacher's group week is the group's sessions, whoever teaches them.
    let week = office_sessions(&req.tx, from, to, &Filter { group_id: Some(gid::SIDR_FIRST_A), ..Filter::default() }).await.unwrap();
    assert!(!week.is_empty() && week.iter().all(|v| v.group_id == gid::SIDR_FIRST_A));
    drop(req);

    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let links = LinkSet::load(&req, today).await.unwrap();
    assert!(!may_view(&req.actor, Subject::Group(gid::SIDR_SECOND_B), &links), "a guardian opens no group");
    assert!(!may_view(&req.actor, Subject::Room(room), &links), "nor a room");
}

// ---------------------------------------------------------------------------------------------
// T015 (US1): the office opens every subject's week; nobody else opens the office routes

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_office_opens_the_office_subject_weeks_and_a_refusal_looks_like_an_unknown_id() {
    use seed::attendance::ids as att;
    let Some(site) = attendance_site().await else { return };
    let (_, _, from, _) = published_sidr_week(&site.db, 0).await;
    let pupil = site.pupil_of(gid::SIDR_ARABIC_BEGINNERS, Some(gid::SIDR_FIRST_A)).await;
    let room: Uuid = site
        .db
        .owner
        .query_one("SELECT room_id FROM sessions WHERE room_id IS NOT NULL AND school_id = $1 GROUP BY room_id ORDER BY count(DISTINCT group_id) DESC LIMIT 1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    let paths = |role: &str, slug: &str, g: Uuid, t: Uuid, r: Uuid, s: Uuid| {
        [
            format!("/s/{slug}/{role}/office/groups/{g}/timetable?week={from}"),
            format!("/s/{slug}/{role}/office/staff/{t}/timetable?week={from}"),
            format!("/s/{slug}/{role}/office/rooms/{r}?week={from}"),
            format!("/s/{slug}/{role}/students/{s}/timetable?week={from}"),
        ]
    };
    let sidr = |role: &str| paths(role, "sidr", gid::SIDR_FIRST_A, staff::STAFF_SIDR_AMINA, room, pupil);

    // Director and administrator: every kind opens, with the cells' links to the other subjects.
    for (membership, role) in [(ids::MEMBERSHIP_SIDR_DIRECTOR, "director"), (ids::MEMBERSHIP_SIDR_YUSUF, "administrator")] {
        let cookie = site.cookie_for(membership).await;
        for path in sidr(role) {
            let page = site.get(&path, &cookie).await;
            assert_eq!(page.status, StatusCode::OK, "{path}: {}", page.body);
            assert!(page.body.contains(r#"data-testid="subject-week""#) && page.body.contains(r#"data-testid="subject-link""#), "{path}");
            assert!(page.body.contains(&format!("?week={from}")), "{path}: the links keep the week");
        }
    }
    // The student in two groups: both groups' sessions in one week (US1 scenario 3).
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get(&format!("/s/sidr/director/students/{pupil}/timetable?week={from}"), &director).await;
    assert!(page.body.contains("الأولى أ") && page.body.contains("العربية للمبتدئين"), "both groups");

    // Guardian, student, teacher and finance officer: not found on every office route, the same
    // answer as an unknown id.
    site.db.owner.execute("UPDATE memberships SET role = 'finance_officer' WHERE id = $1", &[&people::MEMBERSHIP_SIDR_DESK]).await.unwrap();
    for (membership, role) in [
        (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "guardian"),
        (att::MEMBERSHIP_SIDR_OMAR_STUDENT, "student"),
        (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher"),
        (people::MEMBERSHIP_SIDR_DESK, "finance_officer"),
    ] {
        let cookie = site.cookie_for(membership).await;
        let unknown = paths(role, "sidr", new_id(), new_id(), new_id(), new_id());
        for (refused, unknown) in sidr(role).iter().zip(&unknown).take(3) {
            let (a, b) = (site.get(refused, &cookie).await, site.get(unknown, &cookie).await);
            assert_eq!(a.status, StatusCode::NOT_FOUND, "{role} {refused}");
            assert_same_refusal(&a, &b, refused);
        }
    }
    // A teacher opens the week of a pupil of her group on the shared student route, not of another pupil.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = site.get(&format!("/s/sidr/teacher/students/{pupil}/timetable"), &teacher).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let (a, b) = (
        site.get(&format!("/s/sidr/teacher/students/{}/timetable", people::STUDENT_SALMA), &teacher).await,
        site.get(&format!("/s/sidr/teacher/students/{}/timetable", new_id()), &teacher).await,
    );
    assert_same_refusal(&a, &b, "a pupil out of reach");
    for (membership, role) in [(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "guardian"), (people::MEMBERSHIP_SIDR_DESK, "finance_officer")] {
        let cookie = site.cookie_for(membership).await;
        let page = site.get(&format!("/s/sidr/{role}/students/{pupil}/timetable"), &cookie).await;
        assert!(page.status.is_client_error(), "{role}: {}", page.status);
    }

    // The second school's director: every subject of the first is not found, like an unknown id.
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let unknown = paths("director", "nour", new_id(), new_id(), new_id(), new_id());
    for (refused, unknown) in paths("director", "nour", gid::SIDR_FIRST_A, staff::STAFF_SIDR_AMINA, room, pupil).iter().zip(&unknown) {
        let (a, b) = (site.get(refused, &nour).await, site.get(unknown, &nour).await);
        assert_eq!(a.status, StatusCode::NOT_FOUND, "{refused}");
        assert_same_refusal(&a, &b, refused);
    }
}

// ---------------------------------------------------------------------------------------------
// T020 (US2): only the office sees a draft (SC-006)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_office_sees_a_draft_and_another_schools_draft_is_not_found() {
    use access_tests::timetable::{add_slot, draft, new_slot};
    use seed::attendance::ids as att;
    let Some(site) = attendance_site().await else { return };
    let (_, _, from, _) = published_sidr_week(&site.db, 0).await;
    let exam_week = from + Duration::days(7);
    // An exam week the week after: the first class meets on Wednesday only, instead of Sunday and Monday.
    let exams = {
        let mut app = site.db.app().await;
        let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let today = db::timetable::today(&req).await.unwrap();
        let d = draft(&req, today, domain::timetable::Kind::Special, "أسبوع الامتحانات", exam_week, Some(exam_week + Duration::days(7)), None).await;
        add_slot(&req, today, new_slot(d.id, gid::SIDR_FIRST_A, 3, "12:00", "13:00", Some(staff::STAFF_SIDR_AMINA), None)).await;
        req.commit().await.unwrap();
        d.id
    };
    let cells = |body: &str| body.matches(r#"data-testid="session-row""#).count();

    // The director: the switch offers the draft on its own first week; the draft view names it and lays it out.
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let group = format!("/s/sidr/director/office/groups/{}/timetable", gid::SIDR_FIRST_A);
    let page = site.get(&format!("{group}?week={from}"), &director).await;
    assert!(page.body.contains(r#"data-testid="version-switch""#), "the office has the switch");
    let switch = page.body.split(r#"data-testid="version-switch""#).nth(1).and_then(|s| s.split("</nav>").next()).unwrap_or_default();
    let tab = switch.split("href=\"").find(|h| h.starts_with(&format!("{group}?version={exams}"))).and_then(|h| h.split('"').next()).unwrap_or_default();
    assert!(tab.ends_with(&format!("week={exam_week}")), "the draft opens on its first week: {switch}");
    let published = site.get(&format!("{group}?week={exam_week}"), &director).await;
    let drafted = site.get(&format!("{group}?version={exams}&week={exam_week}"), &director).await;
    assert_eq!(drafted.status, StatusCode::OK, "{}", drafted.body);
    assert!(drafted.body.contains("أسبوع الامتحانات") && !published.body.split("page-sub").skip(1).any(|p| p[..p.len().min(200)].contains("أسبوع الامتحانات")), "the header names the draft");
    assert_eq!((cells(&published.body), cells(&drafted.body)), (2, 1), "Sunday and Monday in force, Wednesday in the draft");
    // A draft for one Monday, with no class: the rest of its week stays the timetable in force (research R4).
    let monday_week = from + Duration::days(14);
    let monday = {
        let mut app = site.db.app().await;
        let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let today = db::timetable::today(&req).await.unwrap();
        let d = draft(&req, today, domain::timetable::Kind::Special, "يوم الاثنين", monday_week + Duration::days(1), Some(monday_week + Duration::days(2)), None).await;
        req.commit().await.unwrap();
        d.id
    };
    let one_day = site.get(&format!("{group}?version={monday}&week={monday_week}"), &director).await;
    assert_eq!(cells(&one_day.body), 1, "Sunday in force, Monday the draft's (none)");
    // A version that is not an open draft of the school is not found, like an unknown one.
    let (a, b) = (site.get(&format!("{group}?version={}", ids::SIDR), &director).await, site.get(&format!("{group}?version=nope"), &director).await);
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    assert_same_refusal(&a, &b, "not a draft");

    // Teacher, guardian and student: `version` changes nothing, and the draft is nowhere on their pages.
    let pupil = site.pupil_of(gid::SIDR_FIRST_A, None).await;
    for (membership, path) in [
        (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, format!("/s/sidr/teacher/students/{pupil}/timetable")),
        (ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "/s/sidr/teacher/schedule".to_string()),
        (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, format!("/s/sidr/guardian/child/{}/schedule", people::STUDENT_SALMA)),
        (att::MEMBERSHIP_SIDR_OMAR_STUDENT, "/s/sidr/student/schedule".to_string()),
    ] {
        let cookie = site.cookie_for(membership).await;
        let plain = site.get(&format!("{path}?week={exam_week}"), &cookie).await;
        let asked = site.get(&format!("{path}?week={exam_week}&version={exams}"), &cookie).await;
        assert_eq!(plain.status, StatusCode::OK, "{path}: {}", plain.body);
        assert_eq!(strip_nonce(&plain.body), strip_nonce(&asked.body), "{path}: the version is ignored");
        assert!(!asked.body.contains("أسبوع الامتحانات") && !asked.body.contains(&exams.to_string()) && !asked.body.contains("version-switch"), "{path}: no draft");
    }

    // The second school's director: Sidr's draft is not found on Nour's group, like an unknown id.
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let nour_group = format!("/s/nour/director/office/groups/{}/timetable", gid::NOUR_FIRST);
    let (a, b) = (site.get(&format!("{nour_group}?version={exams}"), &nour).await, site.get(&format!("{nour_group}?version={}", new_id()), &nour).await);
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    assert_same_refusal(&a, &b, "another school's draft");
}

// ---------------------------------------------------------------------------------------------
// T025 (US3): a teacher opens their groups and those groups' pupils; every other subject looks unknown

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_opens_their_groups_and_pupils_and_every_other_subject_looks_unknown() {
    use seed::attendance::ids as att;
    let Some(site) = attendance_site().await else { return };
    // 004's rows: Khaled covers today's session of a test group he does not teach.
    let (sidr, nour) = access_tests::attendance::seed_both_schools(&site.db.owner).await;
    let owner = &site.db.owner;
    let today: chrono::NaiveDate = owner.query_one("SELECT (now() AT TIME ZONE timezone)::date FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let group_page = |g: Uuid| format!("/s/sidr/teacher/groups/{g}");
    let pupil_page = |s: Uuid| format!("/s/sidr/teacher/students/{s}/timetable");
    // A pupil of `group` who is in no group `staff` teaches today.
    let outside = |group: Uuid, staff: Uuid| async move {
        owner
            .query_one(
                // Never Salma: Amina is her guardian.
                "SELECT e.student_id FROM group_enrolments e WHERE e.group_id = $1 AND e.starts_on <= $3 AND (e.ends_on IS NULL OR $3 < e.ends_on) \
                    AND e.student_id <> $4 \
                    AND NOT EXISTS (SELECT FROM group_enrolments o JOIN teaching_assignments a ON a.group_id = o.group_id AND a.staff_id = $2 \
                                     AND a.starts_on <= $3 AND (a.ends_on IS NULL OR $3 < a.ends_on) \
                                    WHERE o.student_id = e.student_id AND o.starts_on <= $3 AND (o.ends_on IS NULL OR $3 < o.ends_on)) \
                  ORDER BY e.student_id LIMIT 1",
                &[&group, &staff, &today, &people::STUDENT_SALMA],
            )
            .await
            .unwrap_or_else(|e| panic!("no pupil of {group} outside the groups of {staff}: {e}"))
            .get::<_, Uuid>(0)
    };

    // Amina's own group: the whole week; each roster name opens that pupil's week.
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = site.get(&group_page(gid::SIDR_FIRST_A), &amina).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let pupil = site.pupil_of(gid::SIDR_FIRST_A, None).await;
    assert!(page.body.contains(&pupil_page(pupil)), "the roster links to the pupil's week");
    assert_eq!(site.get(&pupil_page(pupil), &amina).await.status, StatusCode::OK);

    // Every refusal answers exactly like an unknown id of the same kind.
    let refused = |who: &'static str, cookie: String, path: String, unknown: String| {
        let site = &site;
        async move {
            let (a, b) = (site.get(&path, &cookie).await, site.get(&unknown, &cookie).await);
            // 003's group page answers 403, the 019 pages 404: either way, the same as an unknown id.
            assert!(matches!(a.status, StatusCode::NOT_FOUND | StatusCode::FORBIDDEN), "{who}: {path}: {}", a.status);
            assert_same_refusal(&a, &b, who);
        }
    };
    let unrelated = outside(gid::SIDR_SECOND_B, staff::STAFF_SIDR_AMINA).await;
    refused("an unrelated pupil", amina.clone(), pupil_page(unrelated), pupil_page(new_id())).await;
    refused("a colleague's group", amina.clone(), group_page(gid::SIDR_SECOND_B), group_page(new_id())).await;
    refused("a colleague's week", amina.clone(), format!("/s/sidr/teacher/office/staff/{}/timetable", gid::STAFF_SIDR_HALA), format!("/s/sidr/teacher/office/staff/{}/timetable", new_id())).await;
    refused("a room's week", amina.clone(), format!("/s/sidr/teacher/office/rooms/{}", sidr.rows.room), format!("/s/sidr/teacher/office/rooms/{}", new_id())).await;
    // As a teacher she reaches her own child only through a group she teaches: Salma is in a colleague's.
    refused("her own child through the teacher role", amina.clone(), pupil_page(people::STUDENT_SALMA), pupil_page(new_id())).await;
    refused("another school's pupil", amina.clone(), pupil_page(nour.rows.student), pupil_page(new_id())).await;
    refused("another school's group", amina.clone(), group_page(gid::NOUR_FIRST), group_page(new_id())).await;

    // An assignment that ends today reaches neither the group nor its pupils from today on.
    // Her two full-time groups share pupils, so both assignments end.
    let ended = [gid::SIDR_THIRD_A, gid::SIDR_FIRST_A];
    owner.execute("UPDATE teaching_assignments SET ends_on = $3, ended_reason = 'اختبار' WHERE group_id = ANY($1) AND staff_id = $2", &[&&ended[..], &staff::STAFF_SIDR_AMINA, &today]).await.unwrap();
    refused("a group whose assignment ends today", amina.clone(), group_page(gid::SIDR_THIRD_A), group_page(new_id())).await;
    // A pupil of that group in none of her remaining groups (read after the end: her reach is today's).
    let third = outside(gid::SIDR_THIRD_A, staff::STAFF_SIDR_AMINA).await;
    refused("a pupil of a group whose assignment ends today", amina.clone(), pupil_page(third), pupil_page(new_id())).await;

    // The cover substitute: covering a session gives no reach to its group or its pupils.
    let khaled = site.cookie_for(att::MEMBERSHIP_SIDR_KHALED).await;
    let covered_pupil = outside(sidr.rows.group, staff::STAFF_SIDR_KHALED).await;
    refused("the covered group", khaled.clone(), group_page(sidr.rows.group), group_page(new_id())).await;
    refused("a pupil of the covered group", khaled, pupil_page(covered_pupil), pupil_page(new_id())).await;

    // Amina as a guardian sees her child only, never a classmate, and never a pupil week of the teacher route.
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert_eq!(site.get(&format!("/s/sidr/guardian/child/{}/schedule", people::STUDENT_SALMA), &guardian).await.status, StatusCode::OK);
    let classmate = site.get(&format!("/s/sidr/guardian/child/{unrelated}/schedule"), &guardian).await;
    assert!(classmate.status.is_client_error(), "a classmate: {}", classmate.status);
    assert!(site.get(&format!("/s/sidr/guardian/students/{unrelated}/timetable"), &guardian).await.status.is_client_error());
}

// ---------------------------------------------------------------------------------------------
// T030 (US4): the guardian's entry opens the first child; the switcher lists the children linked today

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_switches_between_the_children_linked_today_and_an_ended_link_leaves_the_switcher() {
    let Some(site) = site().await else { return };
    let (_, _, from, today) = published_sidr_week(&site.db, 0).await;
    let owner = &site.db.owner;
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let child_page = |s: Uuid| format!("/s/sidr/guardian/child/{s}/schedule");
    let switch_count = |body: &str| body.split(r#"data-testid="child-switch""#).nth(1).map_or(0, |rest| rest.split("</nav>").next().unwrap_or("").matches(r#"class="tab""#).count());

    // One child: the entry redirects to her week, which has no switcher.
    let entry = site.get(&format!("/s/sidr/guardian/schedule?week={from}&day=2"), &guardian).await;
    assert_eq!(entry.status, StatusCode::SEE_OTHER, "{}", entry.body);
    assert_eq!(entry.location, format!("{}?week={from}&day=2", child_page(people::STUDENT_SALMA)));
    let one = site.get(&child_page(people::STUDENT_SALMA), &guardian).await;
    assert_eq!(one.status, StatusCode::OK);
    assert_eq!(switch_count(&one.body), 0, "no switcher with one child");

    // A second child linked from today: both are named, and switching keeps the week and the day.
    let other = site.pupil_of(gid::SIDR_FIRST_A, None).await;
    let link = new_id();
    owner
        .execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, is_payer, starts_on, reason, created_by) \
             SELECT $1, g.school_id, g.id, $2, 'mother', 2, false, $3, 'اختبار', g.created_by FROM guardians g WHERE g.person_id = $4",
            &[&link, &other, &today, &ids::PERSON_SIDR_AMINA],
        )
        .await
        .unwrap();
    let two = site.get(&format!("{}?week={from}&day=2", child_page(people::STUDENT_SALMA)), &guardian).await;
    assert_eq!(two.status, StatusCode::OK);
    assert_eq!(switch_count(&two.body), 2, "a switcher names both children");
    assert!(two.body.contains(&format!("{}?week={from}&#38;day=2", child_page(other))), "switching keeps the week and the day");
    assert_eq!(site.get(&child_page(other), &guardian).await.status, StatusCode::OK);

    // The link ends today: the child leaves the switcher and her address answers like an unknown child.
    owner.execute("UPDATE guardian_links SET ends_on = $2, ended_reason = 'اختبار' WHERE id = $1", &[&link, &today]).await.unwrap();
    let after = site.get(&child_page(people::STUDENT_SALMA), &guardian).await;
    assert_eq!(switch_count(&after.body), 0, "the ended child leaves the switcher");
    let (a, b) = (site.get(&child_page(other), &guardian).await, site.get(&child_page(new_id()), &guardian).await);
    assert!(a.status.is_client_error(), "{}", a.status);
    assert_same_refusal(&a, &b, "a child whose link ended today");

    // No child linked today: the entry shows the empty state, not a redirect.
    owner.execute("UPDATE guardian_links SET ends_on = $2, ended_reason = 'اختبار' WHERE guardian_id IN (SELECT id FROM guardians WHERE person_id = $1) AND ends_on IS NULL", &[&ids::PERSON_SIDR_AMINA, &today]).await.unwrap();
    let none = site.get("/s/sidr/guardian/schedule", &guardian).await;
    assert_eq!(none.status, StatusCode::OK, "{}", none.body);
    assert!(none.body.contains(r#"class="empty""#) && !none.body.contains(r#"data-testid="week""#));
}

// ---------------------------------------------------------------------------------------------
// T033 (phase 7): the JSON API of the subject weeks, role by role; refused and unknown answer alike

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_subject_week_api_answers_each_role_and_a_refusal_looks_like_an_unknown_id() {
    use access_tests::timetable::{add_slot, draft, new_slot};
    let Some(site) = site().await else { return };
    let (published, _, from, _) = published_sidr_week(&site.db, 0).await;
    let to = from + Duration::days(7);
    let window = format!("from={from}&to={to}");
    let pupil = site.pupil_of(gid::SIDR_FIRST_A, None).await;
    let room: Uuid = site.db.owner.query_one("SELECT id FROM rooms WHERE school_id = $1 ORDER BY id LIMIT 1", &[&ids::SIDR]).await.unwrap().get(0);
    let exams = {
        let mut app = site.db.app().await;
        let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let today = db::timetable::today(&req).await.unwrap();
        let d = draft(&req, today, domain::timetable::Kind::Special, "أسبوع الامتحانات", from, Some(to), None).await;
        add_slot(&req, today, new_slot(d.id, gid::SIDR_FIRST_A, 3, "12:00", "13:00", Some(staff::STAFF_SIDR_AMINA), None)).await;
        req.commit().await.unwrap();
        d.id
    };
    let get = |m: Uuid, token: String, path: String| {
        let site = &site;
        async move { site.api(Method::GET, &format!("/api/v1/m/{m}{path}"), &token, None).await }
    };
    // A refusal answers exactly like an unknown id: status and body.
    let refused = |who: &'static str, m: Uuid, token: String, path: String, unknown: String| {
        let get = &get;
        async move {
            let (a, b) = (get(m, token.clone(), path.clone()).await, get(m, token, unknown).await);
            assert_eq!(a.status, StatusCode::FORBIDDEN, "{who}: {path}: {}", a.body);
            assert_eq!((a.status, a.body.clone()), (b.status, b.body), "{who}: {path}");
        }
    };

    // The director: every subject, and the draft read as the timetable of its week.
    let d = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let dt = site.token_for(d).await;
    let group = get(d, dt.clone(), format!("/groups/{}/sessions?{window}", gid::SIDR_FIRST_A)).await;
    assert_eq!(group.status, StatusCode::OK, "{}", group.body);
    assert!(!serde_json::from_str::<Value>(&group.body).unwrap().as_array().unwrap().is_empty());
    for subject in [format!("group_id={}", gid::SIDR_FIRST_A), format!("teacher_id={}", staff::STAFF_SIDR_AMINA), format!("room_id={room}"), format!("student_id={pupil}")] {
        let week = get(d, dt.clone(), format!("/calendar/week?{window}&{subject}")).await;
        assert_eq!(week.status, StatusCode::OK, "{subject}: {}", week.body);
        assert_eq!(serde_json::from_str::<Value>(&week.body).unwrap().as_array().unwrap().len(), 7, "{subject}: one row a day");
    }
    let projected = get(d, dt.clone(), format!("/timetables/{exams}/projection?{window}&group_id={}", gid::SIDR_FIRST_A)).await;
    assert_eq!(projected.status, StatusCode::OK, "{}", projected.body);
    let rows: Value = serde_json::from_str(&projected.body).unwrap();
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 1, "the exam week holds the one Wednesday class: {rows:?}");
    assert_eq!((rows[0]["start"].as_str(), rows[0]["end"].as_str()), (Some("12:00"), Some("13:00")));
    assert_eq!(get(d, dt.clone(), format!("/timetables/{published}/projection?{window}&group_id={}", gid::SIDR_FIRST_A)).await.status, StatusCode::NOT_FOUND, "the timetable in force is not a draft");
    assert_eq!(get(d, dt.clone(), format!("/timetables/{}/projection?{window}&group_id={}", new_id(), gid::SIDR_FIRST_A)).await.status, StatusCode::NOT_FOUND);
    // Exactly one subject.
    assert_eq!(get(d, dt.clone(), format!("/calendar/week?{window}")).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(get(d, dt.clone(), format!("/calendar/week?{window}&group_id={}&room_id={room}", gid::SIDR_FIRST_A)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    refused("the director, another school's group", d, dt.clone(), format!("/groups/{}/sessions?{window}", gid::NOUR_FIRST), format!("/groups/{}/sessions?{window}", new_id())).await;

    // A teacher: her groups and their pupils; not a colleague's group or pupil, a teacher, a room or a draft.
    let t = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let tt = site.token_for(t).await;
    assert_eq!(get(t, tt.clone(), format!("/groups/{}/sessions?{window}", gid::SIDR_FIRST_A)).await.status, StatusCode::OK);
    assert_eq!(get(t, tt.clone(), format!("/students/{pupil}/sessions?{window}")).await.status, StatusCode::OK, "019 FR-010: a pupil of her group");
    assert_eq!(get(t, tt.clone(), format!("/calendar/week?{window}&group_id={}", gid::SIDR_FIRST_A)).await.status, StatusCode::OK);
    assert_eq!(get(t, tt.clone(), format!("/calendar/week?{window}&student_id={pupil}")).await.status, StatusCode::OK);
    refused("a teacher, a colleague's group", t, tt.clone(), format!("/groups/{}/sessions?{window}", gid::SIDR_SECOND_B), format!("/groups/{}/sessions?{window}", new_id())).await;
    refused("a teacher, a colleague's group's calendar", t, tt.clone(), format!("/calendar/week?{window}&group_id={}", gid::SIDR_SECOND_B), format!("/calendar/week?{window}&group_id={}", new_id())).await;
    refused("a teacher, Salma (a colleague's pupil)", t, tt.clone(), format!("/students/{}/sessions?{window}", people::STUDENT_SALMA), format!("/students/{}/sessions?{window}", new_id())).await;
    refused("a teacher, Salma's calendar", t, tt.clone(), format!("/calendar/week?{window}&student_id={}", people::STUDENT_SALMA), format!("/calendar/week?{window}&student_id={}", new_id())).await;
    refused("a teacher, a colleague's week", t, tt.clone(), format!("/calendar/week?{window}&teacher_id={}", gid::STAFF_SIDR_HALA), format!("/calendar/week?{window}&teacher_id={}", new_id())).await;
    let own = get(t, tt.clone(), format!("/calendar/week?{window}&teacher_id={}", staff::STAFF_SIDR_AMINA)).await;
    assert_eq!(own.status, StatusCode::OK, "019 FR-010: her own week: {}", own.body);
    assert_eq!(serde_json::from_str::<Value>(&own.body).unwrap().as_array().unwrap().len(), 7, "one row a day");
    refused("a teacher, a room", t, tt.clone(), format!("/calendar/week?{window}&room_id={room}"), format!("/calendar/week?{window}&room_id={}", new_id())).await;
    assert_eq!(get(t, tt.clone(), format!("/timetables/{exams}/projection?{window}&group_id={}", gid::SIDR_FIRST_A)).await.status, StatusCode::FORBIDDEN, "drafts are the office's");

    // A guardian: her child's calendar, no group, no other child.
    let g = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
    let gt = site.token_for(g).await;
    assert_eq!(get(g, gt.clone(), format!("/calendar/week?{window}&student_id={}", people::STUDENT_SALMA)).await.status, StatusCode::OK);
    refused("a guardian, a group", g, gt.clone(), format!("/groups/{}/sessions?{window}", gid::SIDR_SECOND_B), format!("/groups/{}/sessions?{window}", new_id())).await;
    refused("a guardian, another child's calendar", g, gt.clone(), format!("/calendar/week?{window}&student_id={pupil}"), format!("/calendar/week?{window}&student_id={}", new_id())).await;

    // The finance officer reads no week at all (the desk administrator, made a finance officer for this test).
    site.db.owner.execute("UPDATE memberships SET role = 'finance_officer' WHERE id = $1", &[&people::MEMBERSHIP_SIDR_DESK]).await.unwrap();
    let f = people::MEMBERSHIP_SIDR_DESK;
    let ft = site.token_for(f).await;
    refused("the finance officer, a group", f, ft.clone(), format!("/groups/{}/sessions?{window}", gid::SIDR_FIRST_A), format!("/groups/{}/sessions?{window}", new_id())).await;
    refused("the finance officer, a calendar", f, ft.clone(), format!("/calendar/week?{window}&student_id={pupil}"), format!("/calendar/week?{window}&student_id={}", new_id())).await;
    assert_eq!(get(f, ft, format!("/timetables/{exams}/projection?{window}&group_id={}", gid::SIDR_FIRST_A)).await.status, StatusCode::FORBIDDEN);
}
