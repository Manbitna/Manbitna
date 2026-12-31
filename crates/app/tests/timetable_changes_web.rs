//! The web pages of feature 064: the week, a lesson's window, the confirmation, the undo and the old addresses
//! (specs/064-easy-timetable-changes/contracts/screens.md; FR-001, FR-007 to FR-014, FR-034).
//!
//! Skips cleanly without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`. Every name is invented.

use std::sync::Arc;

use access_tests::seed::ids;
use access_tests::seed::scheduling::calendar::ids as cal;
use access_tests::seed::scheduling::staff::ids as staff;
use access_tests::timetable::published_sidr_week;
use access_tests::TestDb;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{MemoryTimetableQueue, TimetableQueue};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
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
    location: String,
    body: String,
}

impl Site {
    async fn send(&self, method: Method, uri: &str, cookie: &str, body: String) -> Reply {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .header("cookie", cookie)
            .body(Body::from(body))
            .unwrap();
        let (parts, body) = self.app.clone().oneshot(req).await.unwrap().into_parts();
        Reply {
            status: parts.status,
            location: parts.headers.get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string(),
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Method::GET, uri, cookie, String::new()).await
    }

    async fn page(&self, uri: &str, cookie: &str) -> String {
        let r = self.get(uri, cookie).await;
        assert_eq!(r.status, StatusCode::OK, "{uri}: {}", r.body);
        r.body
    }

    async fn post(&self, uri: &str, cookie: &str, fields: &[(String, String)]) -> Reply {
        let body = fields.iter().map(|(k, v)| format!("{}={}", app::forms::url_encode(k), app::forms::url_encode(v))).collect::<Vec<_>>().join("&");
        self.send(Method::POST, uri, cookie, body).await
    }

    async fn cookie_for(&self, membership: Uuid) -> String {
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
        format!("__Host-mb_session={}", token.encode())
    }

    async fn start_of(&self, session: Uuid) -> (String, String) {
        let row = self.db.owner.query_one("SELECT to_char(start_time, 'HH24:MI'), status::text FROM sessions WHERE id = $1", &[&session]).await.unwrap();
        (row.get(0), row.get(1))
    }
}

fn field(name: &str, value: impl ToString) -> (String, String) {
    (name.into(), value.to_string())
}

/// The hidden fields of the form with this test id.
fn hidden(page: &str, test_id: &str) -> Vec<(String, String)> {
    let form = page.split_once(&format!(r#"data-testid="{test_id}""#)).unwrap_or_else(|| panic!("no {test_id}: {page}")).1;
    let form = form.split_once("</form>").unwrap().0;
    form.split(r#"<input type="hidden" name=""#)
        .skip(1)
        .map(|rest| {
            let (name, rest) = rest.split_once(r#"" value=""#).unwrap();
            field(name, rest.split_once('"').unwrap().0)
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_changes_a_lesson_from_the_week_and_undoes_it() {
    let Some(site) = site().await else { return };
    let (timetable, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let lesson: Uuid = site.db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday]).await.unwrap().get(0);
    let office = "/s/sidr/director/office";
    let window = format!("{office}/timetable-lessons/{lesson}?week={sunday}&subject=school");
    let preview = format!("{office}/timetable-changes/preview");
    let apply = format!("{office}/timetable-changes");

    // The week, and the lists it replaced.
    let week = site.page(&format!("{office}/timetables?week={sunday}"), &director).await;
    assert!(week.contains(r#"data-testid="week-axis""#) && week.contains(&format!("timetable-lessons/{lesson}/blocks")), "{week}");
    assert!(!week.contains("inbox-push.js"), "the push scripts are left out (R7)");
    let by_room = site.page(&format!("{office}/timetables?week={sunday}&subject=room%3A{}", cal::SIDR_ROOM_2), &director).await;
    assert!(!by_room.contains(&format!(r#"data-lesson="{lesson}""#)), "another room's week");
    site.page(&format!("{office}/timetables/regular"), &director).await;

    // The window and its choices.
    let choices = site.page(&window, &director).await;
    for id in ["lesson-window", "choose-time", "choose-teacher", "choose-room", "choose-cancel", "lesson-open"] {
        assert!(choices.contains(&format!(r#"data-testid="{id}""#)), "{id}: {choices}");
    }
    let times = site.page(&format!("{window}&view=time"), &director).await;
    assert!(times.contains(r#"name="place" value=""#) && times.contains(r#"data-testid="move-bar""#), "{times}");
    assert!(site.page(&format!("{window}&view=typed"), &director).await.contains(r#"data-testid="typed-time""#));
    let teachers = site.page(&format!("{window}&view=teacher"), &director).await;
    assert!(teachers.contains(&format!(r#"name="teacherId" value="{}""#, staff::STAFF_SIDR_SAID)) && teachers.contains("data-find"), "{teachers}");
    assert!(teachers.contains(&format!("/absences/new?staff={}", staff::STAFF_SIDR_AMINA)), "{teachers}");
    let rooms = site.page(&format!("{window}&view=room"), &director).await;
    assert!(rooms.contains(r#"data-testid="taken""#), "the second group's room is taken: {rooms}");
    assert!(!rooms.contains(&format!(r#"name="roomId" value="{}""#, cal::SIDR_ROOM_2)), "a taken room cannot be chosen");
    let blocks = site.page(&format!("{office}/timetable-lessons/{lesson}/blocks?week={sunday}"), &director).await;
    assert!(blocks.starts_with(r#"{"blocks":["#), "{blocks}");

    // A typed time, confirmed once, then undone.
    let asked = site.post(&preview, &director, &[field("sessionId", lesson), field("date", sunday), field("start", "12:00"), field("end", "13:00"), field("week", sunday)]).await;
    assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
    assert!(asked.body.contains(r#"value="once" checked"#) && asked.body.contains(r#"value="weekly""#), "{}", asked.body);
    let mut confirm = hidden(&asked.body, "change-confirm");
    confirm.extend([field("scope", "once"), field("notify", "1")]);
    let done = site.post(&apply, &director, &confirm).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert!(done.location.contains("&done="), "{}", done.location);
    assert_eq!(site.start_of(lesson).await.0, "12:00");
    let after = site.page(&done.location, &director).await;
    assert!(after.contains(r#"data-testid="change-done""#) && after.contains("data-hl"), "{after}");

    // The same window again, now out of date.
    let stale: Vec<(String, String)> = confirm.iter().map(|(k, v)| if k == "clientId" { field(k, access_tests::new_id()) } else { field(k, v) }).collect();
    let refused = site.post(&apply, &director, &stale).await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    assert!(refused.body.contains(r#"data-testid="change-problem""#), "{}", refused.body);

    let undo = after.split_once(r#"data-testid="change-done""#).unwrap().1;
    let action = undo.split_once(r#"action=""#).unwrap().1.split_once('"').unwrap().0.to_string();
    let undone = site.post(&action, &director, &[field("clientId", access_tests::new_id()), field("week", sunday)]).await;
    assert_eq!(undone.status, StatusCode::SEE_OTHER, "{}", undone.body);
    assert!(undone.location.contains("notice=undone"), "{}", undone.location);
    assert_eq!(site.start_of(lesson).await.0, "08:00");

    // Cancelling once goes through the 038 window, which returns to the week.
    let asked = site.post(&preview, &director, &[field("sessionId", lesson), field("action", "cancel"), field("week", sunday)]).await;
    assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
    let mut confirm = hidden(&asked.body, "change-confirm");
    confirm.push(field("scope", "once"));
    let on = site.post(&apply, &director, &confirm).await;
    assert_eq!(on.status, StatusCode::SEE_OTHER, "{}", on.body);
    assert!(on.location.contains(&format!("/sessions/{lesson}/cancel?ret=")), "{}", on.location);
    assert_eq!(site.start_of(lesson).await.1, "scheduled", "nothing cancelled before the window");

    // Another teacher every week: it is in the history of the timetable.
    let asked = site.post(&preview, &director, &[field("sessionId", lesson), field("teacherId", staff::STAFF_SIDR_SAID), field("week", sunday)]).await;
    assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
    let mut confirm = hidden(&asked.body, "change-confirm");
    confirm.push(field("scope", "weekly"));
    let done = site.post(&apply, &director, &confirm).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    let slot_timetable: Uuid = site.db.owner.query_one("SELECT timetable_id FROM timetable_changes WHERE scope = 'weekly' ORDER BY created_at DESC LIMIT 1", &[]).await.unwrap().get(0);
    assert_eq!(slot_timetable, timetable);
    let history = site.page(&format!("{office}/timetables/{timetable}"), &director).await;
    assert!(history.contains(r#"data-testid="weekly-changes""#), "{history}");

    // The old addresses lead to the week.
    let old = site.get(&format!("{office}/sessions/week?week={sunday}&day=1"), &director).await;
    assert_eq!((old.status, old.location), (StatusCode::SEE_OTHER, format!("{office}/timetables?week={sunday}&day=1")));
    let old = site.get(&format!("{office}/sessions/{lesson}/change"), &director).await;
    assert_eq!((old.status, old.location), (StatusCode::SEE_OTHER, format!("{office}/timetable-lessons/{lesson}")));
    site.page(&format!("{office}/timetable-lessons/{lesson}"), &director).await;

    // Nobody else.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    for path in ["timetables".to_string(), format!("timetable-lessons/{lesson}"), format!("timetable-lessons/{lesson}/blocks")] {
        let r = site.get(&format!("/s/sidr/teacher/office/{path}"), &teacher).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
    }
    let r = site.post("/s/sidr/teacher/office/timetable-changes/preview", &teacher, &[field("sessionId", lesson), field("action", "cancel")]).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let other = site.get(&format!("/s/nour/director/office/timetable-lessons/{lesson}"), &nour).await;
    assert_eq!(other.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lesson_is_added_from_a_drawn_time() {
    let Some(site) = site().await else { return };
    let (_, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let office = "/s/sidr/director/office";
    let group: Uuid = site.db.owner.query_one("SELECT group_id FROM sessions WHERE slot_key = $1 LIMIT 1", &[&keys["first_sun"]]).await.unwrap().get(0);
    let new = format!("{office}/timetable-lessons/new?week={sunday}");

    let week = site.page(&format!("{office}/timetables?week={sunday}"), &director).await;
    assert!(week.contains("timetable-lessons/new?") && week.contains("data-add="), "{week}");

    // A single press inside a lesson hour takes that hour, and the group brings its teacher.
    let pressed = site.page(&format!("{new}&date={sunday}&start=08:15&group={group}"), &director).await;
    assert!(pressed.contains(r#"name="start" type="time" value="08:00""#), "{pressed}");
    assert!(pressed.contains(&format!(r#"name="auto" value="{}""#, staff::STAFF_SIDR_AMINA)), "{pressed}");
    // The group is busy then: said at once, and neither button works.
    assert!(pressed.contains(r#"data-testid="new-finding""#), "{pressed}");
    assert!(pressed.contains(r#"data-testid="add-once" disabled"#) && pressed.contains(r#"data-testid="add-weekly" disabled"#), "{pressed}");

    // A free time, every week: confirmed, then in the recent changes.
    let fields = [field("action", "add"), field("groupId", group), field("date", sunday), field("start", "15:00"), field("end", "15:45"), field("week", sunday)];
    let asked = site.post(&format!("{office}/timetable-changes/preview"), &director, &fields).await;
    assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
    assert!(asked.body.contains(r#"value="weekly" checked"#) && !asked.body.contains(r#"value="once""#), "{}", asked.body);
    let mut confirm = hidden(&asked.body, "change-confirm");
    confirm.push(field("scope", "weekly"));
    let done = site.post(&format!("{office}/timetable-changes"), &director, &confirm).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    let added = "SELECT count(*) FROM sessions WHERE group_id = $1 AND start_time = '15:00' AND status = 'scheduled'";
    assert!(site.db.owner.query_one(added, &[&group]).await.unwrap().get::<_, i64>(0) > 0);
    let after = site.page(&done.location, &director).await;
    let undo = after.split_once(r#"data-testid="change-done""#).unwrap().1.split_once(r#"action=""#).unwrap().1.split_once('"').unwrap().0.to_string();
    let undone = site.post(&undo, &director, &[field("clientId", access_tests::new_id()), field("week", sunday)]).await;
    assert_eq!(undone.status, StatusCode::SEE_OTHER, "{}", undone.body);
    assert_eq!(site.db.owner.query_one(added, &[&group]).await.unwrap().get::<_, i64>(0), 0);

    // Once is 039's form, filled in.
    let once = site.get(&format!("{new}&once=1&group={group}&date={sunday}&start=15:00&end=15:45"), &director).await;
    assert_eq!(once.status, StatusCode::SEE_OTHER);
    assert!(once.location.starts_with(&format!("{office}/sessions/new?group={group}")), "{}", once.location);
    let form = site.page(&once.location, &director).await;
    assert!(form.contains(r#"value="15:00""#) && form.contains(r#"value="15:45""#), "{form}");

    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let refused = site.get("/s/sidr/teacher/office/timetable-lessons/new", &teacher).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_timetable_is_prepared_with_the_weeks_gestures_and_reviewed() {
    let Some(site) = site().await else { return };
    let (regular, _, sunday, _) = published_sidr_week(&site.db, 7).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let office = "/s/sidr/director/office";
    let from = sunday + chrono::Days::new(14);
    let to = sunday + chrono::Days::new(41);

    // Named from its dates, a copy of the current one.
    let made = site
        .post(
            &format!("{office}/timetables"),
            &director,
            &[field("create_kind", "special"), field("create_label", ""), field("create_effective_from", from), field("create_effective_to", to), field("create_clone_from_id", regular)],
        )
        .await;
    assert_eq!(made.status, StatusCode::SEE_OTHER, "{}", made.body);
    let draft = made.location.split_once("/timetables/").unwrap().1.split('?').next().unwrap().to_string();
    let page = format!("{office}/timetables/{draft}");
    let prepared = site.page(&page, &director).await;
    assert!(prepared.contains(r#"data-testid="week-axis""#) && prepared.contains(r#"id="wg-move""#) && prepared.contains(r#"data-testid="tt-changed""#), "{prepared}");

    // Drawn on a day: the slot's form, filled in.
    let drawn = site.page(&format!("{page}?new=1&date={from}&start=15:00&end=15:45"), &director).await;
    assert!(drawn.contains(r#"value="15:00""#) && drawn.contains(r#"value="15:45""#), "{drawn}");

    let count = |sql: &'static str| {
        let site = &site;
        let id: Uuid = draft.parse().unwrap();
        async move { site.db.owner.query_one(sql, &[&id]).await.unwrap().get::<_, i64>(0) }
    };
    let at_eight = "SELECT count(*) FROM timetable_slots WHERE timetable_id = $1 AND removed_at IS NULL AND start_time = '08:00'";
    let early = count(at_eight).await;
    assert!(early > 0);

    // New hours that overlap are named, and nothing changes.
    let hours = site.page(&format!("{page}?hours=1"), &director).await;
    let was: Vec<&str> = hours.split(r#"name="was" value=""#).skip(1).map(|s| s.split_once('"').unwrap().0).collect();
    assert!(was.len() > 1, "{hours}");
    let form = |first: (&str, &str)| {
        let mut fields = Vec::new();
        for (i, old) in was.iter().enumerate() {
            let (a, b) = old.split_once('|').unwrap();
            let (a, b) = if i == 0 { first } else { (a, b) };
            fields.extend([field("was", old), field("start", a), field("end", b)]);
        }
        fields
    };
    let second = was[1].split_once('|').unwrap();
    let refused = site.post(&format!("{page}/hours"), &director, &form(second)).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    assert_eq!(count(at_eight).await, early);

    // All of them at once.
    let saved = site.post(&format!("{page}/hours"), &director, &form(("07:30", "08:00"))).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    assert_eq!(count(at_eight).await, 0);

    // A lesson dragged to a free time; the blocks name what is taken.
    let slot: Uuid = site.db.owner.query_one("SELECT id FROM timetable_slots WHERE timetable_id = $1 AND removed_at IS NULL ORDER BY weekday, start_time LIMIT 1", &[&draft.parse::<Uuid>().unwrap()]).await.unwrap().get(0);
    assert!(site.page(&format!("{page}/slots/{slot}/blocks"), &director).await.starts_with(r#"{"blocks":["#));
    let moved = site.post(&format!("{page}/move"), &director, &[field("sessionId", slot), field("place", format!("{from}|16:00|16:45"))]).await;
    assert_eq!(moved.status, StatusCode::SEE_OTHER, "{}", moved.body);

    // The review offers to undo each line; one is undone.
    let review = site.page(&format!("{page}/publish"), &director).await;
    let lines = |page: &str| page.matches(r#"data-testid="pv-change""#).count();
    let action = review.split_once("/reset\"").expect("a line to undo").0.rsplit_once(r#"action=""#).unwrap().1.to_string() + "/reset";
    let undone = site.post(&action, &director, &[]).await;
    assert_eq!(undone.status, StatusCode::SEE_OTHER, "{}", undone.body);
    assert_eq!(lines(&site.page(&undone.location, &director).await), lines(&review) - 1);

    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let r = site.post(&format!("/s/sidr/teacher/office/timetables/{draft}/hours"), &teacher, &[]).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}
