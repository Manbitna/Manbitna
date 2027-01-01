//! The web pages of feature 066: the week, a lesson's window, the confirmation, the undo and the old addresses
//! (specs/066-easy-timetable-changes/contracts/screens.md; FR-001, FR-007 to FR-014, FR-034).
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

// ---------------------------------------------------------------------------------------------
// 067-timetable-weekly-overview: T009, T013, T015, T019, T022

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overview_clusters_focus_and_compact_week_nav() {
    let Some(site) = site().await else { return };
    let (_, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let office = "/s/sidr/director/office";

    // Add 3 extra concurrent sessions on `sunday` 08:00-09:00 across separate groups so a cluster card appears.
    let group: Uuid = site.db.owner.query_one("SELECT group_id FROM sessions WHERE slot_key = $1 LIMIT 1", &[&keys["first_sun"]]).await.unwrap().get(0);
    for idx in 0..3u128 {
        let gid = Uuid::from_u128(0x6700_1000 + idx);
        let sid = Uuid::from_u128(0x6700_0000 + idx);
        let label = format!("فوج عنقودي {}", idx + 1);
        let status = if idx == 2 { "cancelled" } else { "scheduled" };
        site.db
            .owner
            .execute(
                "INSERT INTO groups (id, school_id, academic_year_id, programme_id, label, active_from, active_until, created_by) \
                 SELECT $1, school_id, academic_year_id, programme_id, $3, active_from, active_until, created_by FROM groups WHERE id = $2",
                &[&gid, &group, &label],
            )
            .await
            .unwrap();
        site.db
            .owner
            .execute(
                "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, source, status, cancel_reason) \
                 VALUES ($1, $2, $3, $4, '08:00', '09:00', 'one_off'::session_source, $5::text::session_status, CASE WHEN $5 = 'cancelled' THEN 'office'::cancel_reason ELSE NULL END)",
                &[&sid, &ids::SIDR, &gid, &sunday, &status],
            )
            .await
            .unwrap();
    }

    // T009: Overview default with cluster card, modal, and Focus toggle.
    let overview = site.page(&format!("{office}/timetables?week={sunday}"), &director).await;
    assert!(overview.contains(r#"data-testid="week-axis""#) && overview.contains(r#"data-mode="week""#), "default Overview");
    assert!(overview.contains(r#"data-testid="overview-cluster""#), "3+ concurrent sessions collapse into cluster");
    let cid = overview.split_once(r#"data-cluster=""#).unwrap().1.split_once('"').unwrap().0.to_string();

    let modal = site.page(&format!("{office}/timetables?week={sunday}&cluster={cid}"), &director).await;
    assert!(modal.contains(r#"data-testid="cluster-dialog""#) && modal.contains(r#"data-testid="cluster-row""#), "cluster dialog renders rows");
    assert!(modal.contains(r#"data-testid="cluster-zoom""#) && modal.contains("/timetable-lessons/"), "zoom button and direct edit links");

    let focus = site.page(&format!("{office}/timetables?week={sunday}&view=focus&day=7"), &director).await;
    assert!(focus.contains(r#"data-mode="focus""#) && focus.contains("data-narrow"), "Focus expands one day with narrow strips");
    assert!(focus.contains("view=week"), "active day header / switch returns to Overview");

    // T013: Compact segmented week selector and month tag off current week.
    for id in ["week-nav", "week-prev", "week-current", "week-next", "week-view-switch", "view-week", "view-focus"] {
        assert!(overview.contains(&format!(r#"data-testid="{id}""#)), "missing {id}");
    }
    assert!(overview.contains(r#"data-testid="week-month-tag""#), "non-current future week shows compact month tag");
    assert!(overview.contains("i-arrow-right") && overview.contains("i-arrow-left"), "RTL arrows on prev/next");
    assert!(!overview.contains(" هـ إلى "), "no verbose Gregorian/Hijri range sentence");

    let current_week = site.page(&format!("{office}/timetables"), &director).await;
    let cur_btn = current_week.split_once(r#"data-testid="week-current""#).unwrap().1.split_once('>').unwrap().0;
    assert!(cur_btn.contains(r#"aria-current="true""#), "current week tinted");
    assert!(!current_week.contains(r#"data-testid="week-month-tag""#), "month tag hidden on current week");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn subject_weeks_unify_editing_toolbar_version_select_and_safe_return_to() {
    use access_tests::timetable::{add_slot, draft, new_slot};
    let Some(site) = site().await else { return };
    let (_, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let office = "/s/sidr/director/office";
    let group: Uuid = site.db.owner.query_one("SELECT group_id FROM sessions WHERE slot_key = $1 LIMIT 1", &[&keys["first_sun"]]).await.unwrap().get(0);
    let lesson: Uuid = site.db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday]).await.unwrap().get(0);
    let room: Uuid = site.db.owner.query_one("SELECT room_id FROM sessions WHERE id = $1", &[&lesson]).await.unwrap().get(0);

    // No open draft: version dropdown omitted.
    let g_path = format!("{office}/groups/{group}/timetable?week={sunday}");
    let no_draft = site.page(&g_path, &director).await;
    assert!(no_draft.contains(r#"data-testid="week-axis""#) && no_draft.contains(r#"data-testid="week-nav""#), "unified calendar");
    assert!(!no_draft.contains(r#"data-testid="version-select""#), "omitted when no drafts exist");
    assert!(no_draft.contains("return_to="), "lesson links carry return_to");
    assert!(no_draft.contains(&format!("subject=group%3A{group}")), "add button pre-fills group");

    // Record teacher availability so unavailability hatch renders on office teacher timetable.
    site.db
        .owner
        .execute(
            "INSERT INTO staff_availability (id, school_id, staff_id, weekday, start_time, end_time, created_by) VALUES ($1, $2, $3, 7, '10:00', '12:00', $4) ON CONFLICT DO NOTHING",
            &[&access_tests::new_id(), &ids::SIDR, &staff::STAFF_SIDR_AMINA, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let t_page = site.page(&format!("{office}/staff/{}/timetable?week={sunday}", staff::STAFF_SIDR_AMINA), &director).await;
    assert!(t_page.contains("wg-unavail"), "teacher unavailability hatch rendered");

    // Open draft -> version dropdown inside toolbar on every office subject view.
    let draft_id = {
        let mut app = site.db.app().await;
        let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let today = db::timetable::today(&req).await.unwrap();
        let d = draft(&req, today, domain::timetable::Kind::Special, "مسودة الاختبار", sunday + chrono::Days::new(7), Some(sunday + chrono::Days::new(14)), None).await;
        add_slot(&req, today, new_slot(d.id, group, 3, "12:00", "13:00", Some(staff::STAFF_SIDR_AMINA), None)).await;
        req.commit().await.unwrap();
        d.id
    };
    for path in [g_path.clone(), format!("{office}/staff/{}/timetable?week={sunday}", staff::STAFF_SIDR_AMINA), format!("{office}/rooms/{room}?week={sunday}")] {
        let html = site.page(&path, &director).await;
        assert!(html.contains(r#"data-testid="version-select""#) && html.contains(&draft_id.to_string()), "{path}: toolbar version select");
    }

    // return_to rejects external and cross-school URLs (falls back to /office/timetables).
    let asked = site
        .post(
            &format!("{office}/timetable-changes/preview"),
            &director,
            &[field("sessionId", lesson), field("date", sunday), field("start", "11:00"), field("end", "12:00"), field("week", sunday), field("return_to", "https://evil.example/steal")],
        )
        .await;
    assert_eq!(asked.status, StatusCode::OK);
    let mut confirm = hidden(&asked.body, "change-confirm");
    assert!(!confirm.iter().any(|(k, v)| k == "return_to" && v.contains("evil.example")), "external return_to rejected");
    confirm.push(field("scope", "once"));
    let done = site.post(&format!("{office}/timetable-changes"), &director, &confirm).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER);
    assert!(done.location.starts_with(&format!("{office}/timetables?")), "{}", done.location);

    // Zero messages created in `inbox_messages` (FR-029: reuses 066 delayed notices/demo mailbox).
    let msg_count: i64 = site.db.owner.query_one("SELECT count(*) FROM inbox_messages WHERE school_id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(msg_count, 0, "no message added to الرسائل");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn regular_timetable_locks_weekly_scope_and_draft_has_mode_and_subject_controls() {
    use access_tests::timetable::draft;
    let Some(site) = site().await else { return };
    let (regular_tt, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let office = "/s/sidr/director/office";
    let lesson: Uuid = site.db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday]).await.unwrap().get(0);

    // Regular timetable renders recurring week_axis without date stepper.
    let reg = site.page(&format!("{office}/timetables/regular"), &director).await;
    assert!(reg.contains(r#"data-testid="week-axis""#) && reg.contains(r#"data-testid="regular-summary""#), "recurring summary + axis");
    assert!(!reg.contains(r#"data-testid="week-nav""#), "no date stepper on regular timetable");
    assert!(reg.contains("regular=1"), "edit links lock scope");

    // Preview with regular=1 hides `once` and defaults to `weekly`.
    let preview = site
        .post(
            &format!("{office}/timetable-changes/preview"),
            &director,
            &[field("sessionId", lesson), field("date", sunday), field("start", "15:00"), field("end", "16:00"), field("week", sunday), field("regular", "1"), field("return_to", format!("{office}/timetables/regular"))],
        )
        .await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert!(!preview.body.contains(r#"value="once""#), "once choice hidden on regular timetable");
    assert!(preview.body.contains(r#"value="weekly" checked"#), "weekly checked by default");

    // Submitting scope=once with regular=1 is rejected with 422.
    let mut once_attempt = hidden(&preview.body, "change-confirm");
    once_attempt.push(field("scope", "once"));
    let refused = site.post(&format!("{office}/timetable-changes"), &director, &once_attempt).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);

    // Prepared draft includes view switch and subject dropdown beside bulk hours.
    let d_id = {
        let mut app = site.db.app().await;
        let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let today = db::timetable::today(&req).await.unwrap();
        let d = draft(&req, today, domain::timetable::Kind::Special, "رمضان", sunday + chrono::Days::new(14), Some(sunday + chrono::Days::new(42)), Some(regular_tt)).await;
        req.commit().await.unwrap();
        d.id
    };
    let dp = site.page(&format!("{office}/timetables/{d_id}"), &director).await;
    assert!(dp.contains(r#"data-testid="week-view-switch""#) && dp.contains(r#"data-testid="week-subject""#) && dp.contains(r#"data-testid="tt-hours""#), "draft toolbar controls");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn read_only_role_timetables_hide_edit_controls_and_respect_second_school() {
    let Some(site) = site().await else { return };
    let (_, _, sunday, _) = published_sidr_week(&site.db, 7).await;

    // Teacher self-view: unified read-only week_axis + compact week bar + no edit/version chrome.
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let t_week = site.page(&format!("/s/sidr/teacher/schedule?week={sunday}"), &teacher).await;
    assert!(t_week.contains(r#"data-testid="week-axis""#) && t_week.contains(r#"data-testid="week-nav""#), "teacher unified calendar");
    assert!(!t_week.contains("data-move=") && !t_week.contains(r#"data-testid="version-select""#), "no edit or version chrome for teacher");
    assert!(t_week.contains("extra-sessions/new") || t_week.contains("extra-add-action"), "teacher keeps extra session action");

    // Guardian child timetable: read-only, no teacher phone / version dropdown / edit controls.
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let g_entry = site.get(&format!("/s/sidr/guardian/schedule?week={sunday}"), &guardian).await;
    let g_url = if g_entry.status == StatusCode::SEE_OTHER { g_entry.location } else { format!("/s/sidr/guardian/schedule?week={sunday}") };
    let g_week = site.page(&g_url, &guardian).await;
    assert!(g_week.contains(r#"data-testid="week-axis""#) && g_week.contains(r#"data-testid="week-nav""#), "guardian unified calendar");
    assert!(!g_week.contains("data-move=") && !g_week.contains(r#"data-testid="version-select""#) && !g_week.contains("tel:"), "no edit/version/phone leaks");

    // Second school (`nour`): RTL and unified week_axis render cleanly (FR-031).
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let n_week = site.page("/s/nour/director/office/timetables", &nour).await;
    assert!(n_week.contains(r#"dir="rtl""#) && n_week.contains(r#"data-testid="week-axis""#) && n_week.contains(r#"data-testid="week-nav""#), "nour RTL unified calendar");
    let n_reg = site.page("/s/nour/director/office/timetables/regular", &nour).await;
    assert!(n_reg.contains(r#"dir="rtl""#) && n_reg.contains(r#"data-testid="regular-summary""#), "nour regular calendar");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn past_recurring_lesson_opens_weekly_only_edit_flow() {
    let Some(site) = site().await else { return };
    let (_, keys, sunday, _) = published_sidr_week(&site.db, 7).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let office = "/s/sidr/director/office";
    let lesson: Uuid = site.db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday]).await.unwrap().get(0);
    let yesterday: chrono::NaiveDate = site.db.owner.query_one("SELECT ((now() AT TIME ZONE timezone)::date - 1) FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    site.db.owner.execute("UPDATE sessions SET session_date = $2, locked_at = now() WHERE id = $1", &[&lesson, &yesterday]).await.unwrap();

    // Window opens with weekly-only note and edit choices.
    let win = site.page(&format!("{office}/timetable-lessons/{lesson}?week={sunday}"), &director).await;
    assert!(win.contains("بدأت هذه الحصة أو سُجّل حضورها"), "past weekly-only banner");
    assert!(win.contains(r#"data-testid="choose-time""#) && win.contains(r#"data-testid="choose-teacher""#), "edit choices visible");

    // Preview omits `once` and defaults `weekly` checked.
    let preview = site
        .post(&format!("{office}/timetable-changes/preview"), &director, &[field("sessionId", lesson), field("date", sunday), field("start", "15:00"), field("end", "16:00"), field("week", sunday)])
        .await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert!(!preview.body.contains(r#"value="once""#), "once choice hidden for past recurring lesson");
    assert!(preview.body.contains(r#"value="weekly" checked"#), "weekly checked by default");

    // Confirm updates future weeks and leaves the past occurrence intact.
    let mut confirm = hidden(&preview.body, "change-confirm");
    confirm.push(field("scope", "weekly"));
    let done = site.post(&format!("{office}/timetable-changes"), &director, &confirm).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert_eq!(site.start_of(lesson).await.0, "08:00", "past occurrence unchanged");
}
