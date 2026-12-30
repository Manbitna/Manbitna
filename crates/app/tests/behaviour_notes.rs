//! 040 behaviour notes, web pages (T019, T047, T062, T074 web parts), against the real router, templates
//! and migrations. Skips without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`. Fictional data only.

#![cfg(not(feature = "demo"))]

use std::sync::{Arc, Mutex};

use access_tests::seed::ids;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use i18n::{Args, Lang, Translator};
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

/// Keeps every inbox work item the handlers announce (the family pushes, FR-013, FR-043).
#[derive(Default)]
struct InboxQueue(Mutex<Vec<app::inbox::delivery::Work>>);

impl app::jobs::EventsJobs for InboxQueue {
    fn send<'a>(&'a self, _: &'a [app::jobs::EventsMessage]) -> BoxFuture<'a, Result<(), app::mail::QueueError>> {
        Box::pin(async { Ok(()) })
    }
    fn send_inbox<'a>(&'a self, work: &'a [app::inbox::delivery::Work]) -> BoxFuture<'a, Result<(), app::mail::QueueError>> {
        self.0.lock().unwrap().extend_from_slice(work);
        Box::pin(async { Ok(()) })
    }
}

impl InboxQueue {
    fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
    queue: Arc<InboxQueue>,
    sidr: access_tests::attendance::School004,
    slug: String,
}

struct Reply {
    status: StatusCode,
    location: String,
    content_type: String,
    body: String,
}

async fn site() -> Option<Site> {
    let db = access_tests::attendance::start().await?;
    let (sidr, _nour) = access_tests::attendance::seed_both_schools(&db.owner).await;
    db.owner
        .execute(
            "UPDATE guardian_links l SET verified_at = now(), verification_document = 'id_card',
                 verified_by = (SELECT m.id FROM memberships m WHERE m.school_id = l.school_id AND m.role = 'director' LIMIT 1)
             WHERE student_id = $1 AND verified_at IS NULL",
            &[&sidr.rows.student],
        )
        .await
        .unwrap();
    let slug: String = db.owner.query_one("SELECT slug FROM schools WHERE id = $1", &[&ids::SIDR]).await.unwrap().get(0);
    let db = Arc::new(db);
    let queue = Arc::new(InboxQueue::default());
    let events: app::jobs::EventsQueue = queue.clone();
    let app = router(Config::default()).layer(axum::Extension(events)).layer(axum::Extension(Db::new(TestSource(db.clone()))));
    Some(Site { app, db, queue, sidr, slug })
}

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;
const TEACHER: Uuid = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;

fn ar() -> Translator {
    Translator::new(Lang::Ar, arabic::DigitSystem::Latn)
}

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&").replace("&#x2F;", "/").replace("&#x3D;", "=").replace("&quot;", "\"")
}

/// The value of the first `attr="…"` after `marker` in `html`.
fn attr_after(html: &str, marker: &str, attr: &str) -> Option<String> {
    let at = html.find(marker)?;
    let rest = &html[at..];
    let start = rest.find(&format!("{attr}=\""))? + attr.len() + 2;
    let end = rest[start..].find('"')?;
    Some(unescape(&rest[start..start + end]))
}

impl Site {
    async fn cookie(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at)
                 SELECT app.uuid_v7(), account_id, $2, 'web', now() + interval '1 day' FROM memberships WHERE id = $1",
                &[&membership, &token.hash().as_slice()],
            )
            .await
            .unwrap();
        format!("__Host-mb_session={}", token.encode())
    }

    async fn request(&self, method: Method, membership: Uuid, uri: &str, form: Option<String>, extra: &[(&str, &str)]) -> Reply {
        let mut req = Request::builder().method(method).uri(uri).header("cookie", self.cookie(membership).await).header("sec-fetch-site", "same-origin");
        for (k, v) in extra {
            req = req.header(*k, *v);
        }
        if form.is_some() {
            req = req.header("content-type", "application/x-www-form-urlencoded");
        }
        let res = self.app.clone().oneshot(req.body(form.map_or_else(Body::empty, Body::from)).unwrap()).await.unwrap();
        let status = res.status();
        let header = |n: &str| res.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
        let (location, content_type) = (header("location"), header("content-type"));
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Reply { status, location, content_type, body: String::from_utf8_lossy(&bytes).into_owned() }
    }

    async fn get(&self, m: Uuid, uri: &str) -> Reply {
        self.request(Method::GET, m, uri, None, &[]).await
    }

    async fn post(&self, m: Uuid, uri: &str, form: &str) -> Reply {
        self.request(Method::POST, m, uri, Some(form.to_owned()), &[]).await
    }

    fn path(&self, role: &str, rest: &str) -> String {
        format!("/s/{}/{role}/{rest}", self.slug)
    }

    /// A note sent from the web form; returns its id.
    async fn send(&self, m: Uuid, role: &str, kind: &str, motives: &[&str], body: &str, audience: &str) -> Uuid {
        let student = self.sidr.rows.student;
        let mut form = format!("pupil={student}:{}&kind={kind}&audience={audience}&body={}", new_id(), app::forms::url_encode(body));
        for m in motives {
            form.push_str(&format!("&motive={m}"));
        }
        let r = self.post(m, &self.path(role, "behaviour-notes"), &form).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
        self.db
            .owner
            .query_one("SELECT id FROM behaviour_notes WHERE author_membership_id = $1 ORDER BY sent_at DESC, id DESC LIMIT 1", &[&m])
            .await
            .unwrap()
            .get(0)
    }

    async fn notice_of(&self, note: Uuid) -> Uuid {
        self.db
            .owner
            .query_one(
                "SELECT ci.notice_id FROM behaviour_note_items bi JOIN inbox_child_items ci ON ci.school_id = bi.school_id AND ci.id = bi.item_id
                 WHERE bi.note_id = $1",
                &[&note],
            )
            .await
            .unwrap()
            .get(0)
    }

    async fn guardian(&self) -> Uuid {
        self.db
            .owner
            .query_one(
                "SELECT m.id FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
                 JOIN memberships m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian' AND m.status = 'active'
                 WHERE l.student_id = $1 AND l.verified_at IS NOT NULL ORDER BY m.id LIMIT 1",
                &[&self.sidr.rows.student],
            )
            .await
            .unwrap()
            .get(0)
    }
}

async fn marks(db: &TestDb) -> i64 {
    db.owner.query_one("SELECT count(*) FROM attendance_marks", &[]).await.map(|r| r.get::<_, i64>(0)).unwrap_or(-1)
}

fn assert_rtl(r: &Reply, what: &str) {
    assert_eq!(r.status, StatusCode::OK, "{what}: {}", r.body);
    assert!(r.body.contains("dir=\"rtl\""), "{what} is right to left");
    assert!(r.body.contains("name=\"viewport\" content=\"width=device-width"), "{what} reflows down to 320 px");
    assert!(r.body.contains("/css/behaviour.css"), "{what} links the 040 styles");
}

/// T019 (FR-002 to FR-011, SC-002): from the register row to the compose sheet and back; «أخرى» without
/// text, 281 characters and a missing audience are refused; the note is sent once; the row counts it;
/// the register's marks are untouched.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_from_the_register_row_comes_back_to_the_row() {
    let Some(site) = site().await else { return };
    let tr = ar();
    let student = site.sidr.rows.student;
    let session = site.sidr.rows.session;
    let khaled = access_tests::attendance::Who::Morning.membership();
    let register = site.path("teacher", &format!("sessions/{session}/register"));
    let page = site.get(khaled, &register).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    // The row's button, when the register is being taken (the macro's option; read-only registers keep their table).
    let compose = match attr_after(&page.body, "class=\"bn-note-btn\"", "href") {
        Some(href) => {
            assert!(href.contains(&format!("students={student}")) && href.contains(&format!("session={session}")), "{href}");
            href
        }
        None => panic!("the writable register row offers «ملاحظة»: {}", page.body.len()),
    };
    let before = marks(&site.db).await;

    let sheet = site.get(khaled, &compose).await;
    assert_rtl(&sheet, "compose");
    assert!(sheet.body.contains("data-testid=\"bn-compose-step1\"") && sheet.body.contains("class=\"sheet bn-sheet\""));
    assert!(sheet.body.contains(&tr.t("behaviour-compose-hint-health")));
    for icon in ["#i-thumbs-up", "#i-circle-alert", "#i-triangle-alert"] {
        assert!(sheet.body.contains(icon), "kind icon {icon}");
    }
    let pupil = attr_after(&sheet.body, "name=\"pupil\"", "value").expect("the device id rides along");
    let preview = format!("{}/preview?ret={}", site.path("teacher", "behaviour-notes"), app::forms::url_encode(&register));
    let step1 = |kind: &str, motive: &str, body: &str| format!("pupil={pupil}&session={session}&kind={kind}&motive={motive}&body={}", app::forms::url_encode(body));

    // «أخرى» without text: refused, the text focused.
    let r = site.post(khaled, &preview, &step1("concern", "concern.other", "")).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.body.contains(&tr.t("behaviour-error-body")) && r.body.contains("autofocus"));
    // 281 characters: refused.
    let r = site.post(khaled, &preview, &step1("concern", "concern.talking", &"ب".repeat(281))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Step 2: no audience is chosen for her.
    let r = site.post(khaled, &preview, &step1("praise", "praise.helped_classmate", "شارك اليوم بهدوء")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains("data-testid=\"bn-compose-step2\""));
    assert!(!r.body.contains("name=\"audience\" value=\"direction\" required checked") && !r.body.contains("required checked"), "no default audience");
    assert!(r.body.contains("data-testid=\"bn-family-card\"") && r.body.contains("لديك تنبيه جديد من مدرسة"));
    assert!(r.body.contains("من المعلّم") && !r.body.contains("اسم المدرسة"), "a teacher signs as one, and the alert names the school (FR-046)");
    // No type: the message is about the type, not the reasons.
    let r = site.post(khaled, &preview, &step1("", "", "")).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.body.contains("اختر النوع."));

    let send = format!("{}?ret={}", site.path("teacher", "behaviour-notes"), app::forms::url_encode(&register));
    let base = format!("pupil={pupil}&session={session}&kind=praise&motive=praise.helped_classmate&body=x");
    let r = site.post(khaled, &send, &base).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.body.contains(&tr.t("behaviour-compose-audience-required")));
    let full = format!("{base}&audience=direction");
    let r = site.post(khaled, &send, &full).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(r.location, format!("{register}?notice=behaviour-compose-sent#bn-note-{student}"));
    // A double tap is one note; the offline replay gets JSON.
    assert_eq!(site.post(khaled, &send, &full).await.status, StatusCode::SEE_OTHER);
    let replay = site.request(Method::POST, khaled, &send, Some(full.clone()), &[("x-mb-replay", "1")]).await;
    assert_eq!(replay.status, StatusCode::OK);
    assert!(replay.content_type.starts_with("application/json") && replay.body.contains("\"ok\":true"));
    let n: i64 = site.db.owner.query_one("SELECT count(*) FROM behaviour_notes WHERE session_ref = $1", &[&session]).await.unwrap().get(0);
    assert_eq!(n, 1);
    assert_eq!(marks(&site.db).await, before, "writing a note never touches the marks");

    // Back on the row: the confirmation and the lesson's count.
    let page = site.get(khaled, &format!("{register}?notice=behaviour-compose-sent")).await;
    assert!(page.body.contains(&tr.t("behaviour-compose-sent")));
    assert!(page.body.contains(&tr.t_args("behaviour-note-button-count", &Args::new().num("count", 1))), "the row counts the lesson's note");

    // A refusal at replay says why, in JSON, and stores nothing.
    let other = format!("pupil={}:{}&kind=praise&motive=praise.tidy&audience=direction", site.sidr.rows.student, new_id());
    let refused = site.request(Method::POST, ids::MEMBERSHIP_SIDR_YUSUF, &site.path("administrator", "behaviour-notes"), Some(other), &[("x-mb-replay", "1")]).await;
    assert!(refused.status.is_client_error(), "{}", refused.body);
}

/// T047 (FR-019 to FR-023, FR-044): the feed's uniform rows, the card, acknowledgement seen by the
/// author, a follow-up that notifies nobody, the staff thread and a forward with the author's text unchanged.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_direction_acts_on_a_note() {
    let Some(site) = site().await else { return };
    let tr = ar();
    let note = site
        .send(TEACHER, "teacher", "incident", &["incident.minor_fight", "incident.damaged_items", "incident.left_without_permission"], "خرج من القسم دون إذن", "direction")
        .await;
    // Direction only: one staff alert to the directors (FR-035), nothing to the family.
    assert_eq!(site.queue.len(), 1, "the directors' staff alert only");
    let families: i64 = site.db.owner.query_one("SELECT count(*) FROM inbox_child_items", &[]).await.unwrap().get(0);
    assert_eq!(families, 0, "nothing to the family");

    // FR-019, 051 FR-015: the director's «الطلاب» carries the unread count, fetched after the page; the author's none.
    let counts = site.get(DIRECTOR, &site.path("director", "menu/counts?tabs=behaviour-notes")).await;
    assert!(counts.body.contains("id=\"count-students\"") && counts.body.contains("id=\"count-tab-behaviour-notes\""), "the unread badge: {}", counts.body);
    let authors = site.get(TEACHER, &site.path("teacher", "menu/counts")).await;
    assert!(!authors.body.contains("count-students"));
    let feed = site.get(DIRECTOR, &site.path("director", "behaviour-notes")).await;
    assert_rtl(&feed, "feed");
    assert_eq!(feed.body.matches("data-testid=\"bn-row\"").count(), 1);
    assert!(feed.body.contains("data-state=\"unread\"") && feed.body.contains("data-testid=\"bn-export\""));
    // Only the Director role reads the feed (FR-019).
    assert_eq!(site.get(ids::MEMBERSHIP_SIDR_YUSUF, &site.path("administrator", "behaviour-notes")).await.status, StatusCode::FORBIDDEN);

    let home = site.get(DIRECTOR, &site.path("director", "")).await;
    assert!(home.body.contains(&format!("behaviour_incident:{note}")), "the incident card");

    let detail = site.path("director", &format!("behaviour-notes/{note}"));
    let page = site.get(DIRECTOR, &detail).await;
    assert_rtl(&page, "detail");
    assert!(page.body.contains("dir=\"auto\">خرج من القسم دون إذن"));
    // A prefetch is never a read.
    assert_eq!(site.request(Method::GET, DIRECTOR, &detail, None, &[("sec-purpose", "prefetch")]).await.status, StatusCode::TOO_EARLY);

    // FR-047: «اطّلعت» is in the row, forwarding behind ⋯, withdraw last and marked.
    let actions = |body: &str| -> (String, String) {
        let row = &body[body.find("data-testid=\"bn-actions\"").expect("the action row")..];
        let (row, rest) = row.split_at(row.find("id=\"bn-more\"").expect("the menu"));
        (row.to_string(), rest[..rest.find("</div>").unwrap()].to_string())
    };
    let (row, menu) = actions(&page.body);
    assert!(row.contains("bn-acknowledge") && row.contains("bn-call") && !row.contains("bn-withdraw") && !row.contains("bn-forward"), "{row}");
    assert!(menu.contains("bn-forward") && menu.contains("bn-follow-up-date"), "{menu}");
    let withdraw = menu.find("data-testid=\"bn-withdraw\"").expect("withdraw is in the menu");
    assert!(menu.contains("data-danger") && !menu[withdraw..].contains("dv-mi"), "withdraw is last: {menu}");

    let r = site.post(DIRECTOR, &format!("{detail}/acknowledge"), "").await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    let (row, menu) = actions(&site.get(DIRECTOR, &detail).await.body);
    assert!(row.contains("bn-forward") && row.find("bn-forward") < row.find("bn-call") && !menu.contains("bn-forward"), "forwarding takes the same place: {row}");
    let home = site.get(DIRECTOR, &site.path("director", "")).await;
    assert!(!home.body.contains(&format!("behaviour_incident:{note}")), "the card leaves once acknowledged");
    let mine = site.get(TEACHER, &site.path("teacher", &format!("behaviour-notes/{note}"))).await;
    assert!(mine.body.contains(&tr.t("behaviour-event-direction-acknowledged")), "the author sees it");

    // A follow-up: a card when due, nobody notified.
    let today: chrono::NaiveDate = site.db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);
    let queued = site.queue.len();
    let banner = async |r: Reply, words: &str| {
        assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
        let page = site.get(DIRECTOR, &r.location).await;
        let shown = &page.body[page.body.find("class=\"banner\"").expect("a confirmation")..];
        assert!(shown[..shown.find("</div>").unwrap()].contains(words), "{words}: {}", &shown[..200]);
        page.body
    };
    let page = banner(site.post(DIRECTOR, &format!("{detail}/follow-up"), &format!("on={today}")).await, "حُفظ تاريخ المتابعة.").await;
    // FR-045: with a date, done is the main action and cancelling asks first.
    assert!(page.contains("bn-follow-up-done") && page.contains("تُلغى المتابعة دون تسجيلها منجزة."));
    assert_eq!(site.queue.len(), queued, "a follow-up notifies nobody");
    let follow = site.get(DIRECTOR, &format!("{}?follow_up=1", site.path("director", "behaviour-notes"))).await;
    assert_eq!(follow.body.matches("data-testid=\"bn-row\"").count(), 1);
    let home = site.get(DIRECTOR, &site.path("director", "")).await;
    assert!(home.body.contains(&format!("behaviour_follow_up:{note}")), "the follow-up card once due");
    banner(site.post(DIRECTOR, &format!("{detail}/follow-up"), "clear=1").await, "أُلغيت المتابعة").await;
    let home = site.get(DIRECTOR, &site.path("director", "")).await;
    assert!(!home.body.contains(&format!("behaviour_follow_up:{note}")), "the card leaves when cleared");
    assert_eq!(site.post(DIRECTOR, &format!("{detail}/follow-up"), &format!("on={today}")).await.status, StatusCode::SEE_OTHER);
    let page = banner(site.post(DIRECTOR, &format!("{detail}/follow-up"), "done=1").await, "تمّت المتابعة").await;
    let history = &page[page.find("data-testid=\"bn-history\"").unwrap()..];
    assert!(history.contains("تمّت المتابعة") && history.contains("أُلغيت المتابعة"), "done and cancelled are two events");
    let home = site.get(DIRECTOR, &site.path("director", "")).await;
    assert!(!home.body.contains(&format!("behaviour_follow_up:{note}")), "the card leaves when done");
    assert_eq!(site.get(DIRECTOR, &format!("{}?follow_up=1", site.path("director", "behaviour-notes"))).await.body.matches("data-testid=\"bn-row\"").count(), 0);

    // The staff thread.
    banner(site.post(DIRECTOR, &format!("{detail}/messages"), &format!("message_id={}&text=شكرًا+للمتابعة", new_id())).await, "أُرسلت الرسالة.").await;
    let calls = site.get(DIRECTOR, &format!("{detail}/call")).await;
    let (who, call) = (attr_after(&calls.body, "name=\"guardian_id\"", "value").unwrap(), attr_after(&calls.body, "name=\"client_id\"", "value").unwrap());
    banner(site.post(DIRECTOR, &format!("{detail}/call"), &format!("guardian_id={who}&client_id={call}&outcome=no_answer")).await, "سُجّلت المكالمة.").await;
    assert!(site.get(TEACHER, &site.path("teacher", &format!("behaviour-notes/{note}"))).await.body.contains("شكرًا للمتابعة"));

    // Forward: the guardians ticked, the director's word apart, the author's text unchanged.
    let form = site.get(DIRECTOR, &format!("{detail}/forward")).await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body);
    let guardian = attr_after(&form.body, "name=\"guardian\"", "value").expect("an eligible guardian");
    let r = site.post(DIRECTOR, &format!("{detail}/forward"), &format!("guardian={guardian}&word=نتابع+معكم&ack=1")).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert!(site.queue.len() > 0, "the family's alert is announced");
    let notice = site.notice_of(note).await;
    let family = site.get(site.guardian().await, &site.path("guardian", &format!("family/items/{notice}"))).await;
    assert_rtl(&family, "family note");
    assert!(family.body.contains("dir=\"auto\">خرج من القسم دون إذن"), "the author's words unchanged");
    assert!(family.body.contains(&tr.t("behaviour-family-acknowledge")));
    assert!(site.get(DIRECTOR, &detail).await.body.contains("نتابع معكم"), "the signed word is on the history");
    // FR-021: the family sees the director's word apart, signed.
    assert!(family.body.contains("bn-family-direction-word") && family.body.contains("نتابع معكم"));
    // 005 FR-033: the family's item never shows in a staff list (the director sent it); the guardian's
    // Home has the note's own card (FR-014) instead of a notice.
    let item_line = tr.t("behaviour-family-item-body");
    assert!(!site.get(DIRECTOR, &site.path("director", "")).await.body.contains(&item_line), "not in the director's home");
    assert!(!site.get(DIRECTOR, &site.path("director", "inbox")).await.body.contains(&item_line), "not in the director's الرسائل");
    let guardian_home = site.get(site.guardian().await, &site.path("guardian", "")).await;
    assert!(guardian_home.body.contains("behaviour-home-cards") && guardian_home.body.contains(&format!("/family/items/{notice}")), "the guardian's Home card");
    // FR-015: the child's page lists the note in «ملاحظات المعلّمين», linking to its page.
    let child = site.get(site.guardian().await, &site.path("guardian", &format!("child/{}", site.sidr.rows.student))).await;
    assert!(child.body.contains("data-section=\"child-behaviour\"") && child.body.contains(&format!("/family/items/{notice}")), "the child's page list");
    // FR-016, SC-005: the 005 notice link (the push's target) opens the note's own page in one step.
    let guardian = site.guardian().await;
    let via_inbox = site.get(guardian, &site.path("guardian", &format!("inbox/notices/{notice}"))).await;
    assert_eq!(via_inbox.status, StatusCode::SEE_OTHER, "{}", via_inbox.body);
    assert!(via_inbox.location.ends_with(&format!("/family/items/{notice}")), "{}", via_inbox.location);
}

/// T058, T062 (FR-027 to FR-030, FR-035, SC-006): a correction the family sees as «تصحيح مهم» with the
/// first version; withdrawal alerts nobody and leaves one line; the audit holds no text.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn corrections_and_withdrawals_keep_the_history() {
    let Some(site) = site().await else { return };
    let tr = ar();
    let guardian = site.guardian().await;
    let note = site.send(TEACHER, "teacher", "praise", &["praise.tidy"], "رتّب مكانه وساعد زملاءه", "both").await;
    let notice = site.notice_of(note).await;
    let family_path = site.path("guardian", &format!("family/items/{notice}"));
    let first = site.get(guardian, &family_path).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert!(!first.body.contains("data-testid=\"bn-family-acknowledged\""), "opening is not acknowledging");
    // FR-015: the child's page lists the notes newest first.
    let newer = site.send(TEACHER, "teacher", "concern", &["concern.talking"], "تكلّم أثناء الدرس", "guardians").await;
    let newer_notice = site.notice_of(newer).await;
    let child = site.get(guardian, &site.path("guardian", &format!("child/{}", site.sidr.rows.student))).await.body;
    let (at_new, at_old) = (child.find(&format!("/family/items/{newer_notice}")), child.find(&format!("/family/items/{notice}")));
    assert!(at_new.is_some() && at_old.is_some() && at_new < at_old, "newest first on the child's page");
    // 005 FR-033: the teacher sent the family's item; it is in neither her Home nor her الرسائل.
    let item_line = tr.t("behaviour-family-item-body");
    assert!(!site.get(TEACHER, &site.path("teacher", "")).await.body.contains(&item_line), "not in the teacher's home");
    assert!(!site.get(TEACHER, &site.path("teacher", "inbox")).await.body.contains(&item_line), "not in the teacher's الرسائل");

    let detail = site.path("teacher", &format!("behaviour-notes/{note}"));
    let sheet = site.get(TEACHER, &format!("{detail}/correct")).await;
    assert_eq!(sheet.status, StatusCode::OK, "{}", sheet.body);
    assert!(sheet.body.contains(&tr.t("behaviour-correct-warning")));
    // A reason is required.
    let r = site.post(TEACHER, &format!("{detail}/correct"), "version=1&kind=praise&motive=praise.participated&body=شارك+بفاعلية&reason=").await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let before = site.queue.len();
    let r = site.post(TEACHER, &format!("{detail}/correct"), "version=1&kind=praise&motive=praise.participated&body=شارك+بفاعلية&reason=اخترت+السبب+الخطأ").await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert!(site.queue.len() > before, "the correction asks the family again");
    let family = site.get(guardian, &family_path).await;
    assert!(family.body.contains("data-testid=\"bn-corrected\"") && family.body.contains("data-testid=\"bn-family-first\""));
    assert!(family.body.contains("رتّب مكانه وساعد زملاءه"), "the first version stays readable");

    // Withdrawal by the author within the window: no push, one quiet line for a family that opened it.
    let before = site.queue.len();
    let r = site.post(TEACHER, &format!("{detail}/withdraw"), "reason=أُرسلت+بالخطأ").await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert_eq!(site.queue.len(), before, "a withdrawal alerts nobody");
    let family = site.get(guardian, &family_path).await;
    assert!(family.body.contains("data-testid=\"bn-family-withdrawn\"") && family.body.contains("أُرسلت بالخطأ"));
    assert!(!family.body.contains("data-testid=\"bn-family-acknowledge\""));
    // A note withdrawn before the family opened it is gone for them.
    let unseen = site.send(TEACHER, "teacher", "concern", &["concern.talking"], "", "guardians").await;
    let unseen_notice = site.notice_of(unseen).await;
    site.post(TEACHER, &site.path("teacher", &format!("behaviour-notes/{unseen}/withdraw")), "reason=خطأ+في+التلميذ").await;
    assert_eq!(site.get(guardian, &site.path("guardian", &format!("family/items/{unseen_notice}"))).await.status, StatusCode::NOT_FOUND);

    // The audit holds who and when, never the text, motives or reasons.
    let rows = site
        .db
        .owner
        .query("SELECT action, coalesce(reason, ''), changes::text FROM audit_events WHERE entity_id = ANY ($1)", &[&vec![note, unseen]])
        .await
        .unwrap();
    assert!(rows.len() >= 4, "sent, corrected, withdrawn for each");
    for r in rows {
        let (reason, changes): (String, String) = (r.get(1), r.get(2));
        for secret in ["رتّب", "شارك", "الخطأ", "praise.", "concern."] {
            assert!(!reason.contains(secret) && !changes.contains(secret), "{secret} in the audit");
        }
    }
}

/// T064, T074 (FR-004, FR-024 to FR-026, FR-031a): «ملاحظاتي», the student tab with its header action,
/// the group page's selection, the audited export for directors only; right-to-left pages.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_tab_group_selection_and_export() {
    let Some(site) = site().await else { return };
    let student = site.sidr.rows.student;
    site.send(TEACHER, "teacher", "praise", &["praise.memorised"], "حفظ السورة كاملة", "direction").await;
    site.send(DIRECTOR, "director", "concern", &["concern.no_homework"], "", "direction").await;

    let mine = site.get(TEACHER, &site.path("teacher", "behaviour-notes")).await;
    assert_rtl(&mine, "my notes");
    assert_eq!(mine.body.matches("data-testid=\"bn-row\"").count(), 1, "a teacher sees her own notes only");
    assert!(!mine.body.contains("data-testid=\"bn-export\""));

    let tab = site.get(DIRECTOR, &site.path("director", &format!("students/{student}?tab=behaviour"))).await;
    assert_rtl(&tab, "student tab");
    assert!(tab.body.contains("data-testid=\"student-behaviour\"") && tab.body.contains("behaviour-notes/new?students="));
    assert_eq!(tab.body.matches("data-testid=\"bn-row\"").count(), 2, "the direction sees every note");
    let teacher_tab = site.get(TEACHER, &site.path("teacher", &format!("students/{student}?tab=behaviour"))).await;
    assert_eq!(teacher_tab.status, StatusCode::OK, "{}", teacher_tab.body);
    assert_eq!(teacher_tab.body.matches("data-testid=\"bn-row\"").count(), 1, "a teacher sees her own notes on the tab");

    let group = site.get(TEACHER, &site.path("teacher", &format!("groups/{}", site.sidr.rows.group))).await;
    assert_eq!(group.status, StatusCode::OK, "{}", group.body);
    assert!(group.body.contains("/behaviour-note\"") && group.body.contains(&format!("name=\"id\" value=\"{student}\"")));
    // 046: the ticked pupils open the compose page; an id outside today's roster is dropped.
    let note = site.path("teacher", &format!("groups/{}/behaviour-note", site.sidr.rows.group));
    let compose = site.post(TEACHER, &note, &format!("id={student}&id={}", uuid::Uuid::from_u128(7))).await;
    assert_eq!(compose.status, StatusCode::SEE_OTHER, "{}", compose.body);

    let export = site.path("director", "behaviour-notes/export.csv");
    let csv = site.post(DIRECTOR, &export, "purpose=اجتماع+مجلس+القسم").await;
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.body);
    assert!(csv.content_type.starts_with("text/csv") && csv.body.contains("سرّي") && csv.body.contains("حفظ السورة كاملة"));
    assert_eq!(site.post(DIRECTOR, &export, "purpose=").await.status, StatusCode::UNPROCESSABLE_ENTITY, "a purpose is required");
    assert_eq!(site.post(TEACHER, &site.path("teacher", "behaviour-notes/export.csv"), "purpose=x").await.status, StatusCode::FORBIDDEN);
    let audited: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'behaviour_note.exported'", &[]).await.unwrap().get(0);
    assert_eq!(audited, 1);
}

/// FR-046: a director's note is signed by the director, in the preview and in the family's copy; a teacher's note the
/// direction withdrew names the direction.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_family_reads_the_role_of_who_wrote_and_who_withdrew() {
    let Some(site) = site().await else { return };
    let student = site.sidr.rows.student;
    let guardian = site.guardian().await;
    let form = |membership: Uuid, form: &'static str| {
        let db = &site.db;
        async move {
            db.owner
                .execute("UPDATE persons SET form_of_address = $2 WHERE id = (SELECT person_id FROM memberships WHERE id = $1)", &[&membership, &form])
                .await
                .unwrap()
        }
    };
    form(DIRECTOR, "f").await;
    form(TEACHER, "m").await;
    let step = format!("pupil={student}:{}&kind=praise&motive=praise.tidy&body=x", new_id());
    let preview = site.post(DIRECTOR, &site.path("director", "behaviour-notes/preview"), &step).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert!(preview.body.contains("من المديرة") && !preview.body.contains("من المعلّم"));

    let own = site.send(DIRECTOR, "director", "praise", &["praise.tidy"], "x", "guardians").await;
    let copy = site.get(guardian, &site.path("guardian", &format!("family/items/{}", site.notice_of(own).await))).await;
    assert!(copy.body.contains("من المديرة"), "{}", copy.body);

    let theirs = site.send(TEACHER, "teacher", "praise", &["praise.tidy"], "x", "guardians").await;
    let family = site.path("guardian", &format!("family/items/{}", site.notice_of(theirs).await));
    assert!(site.get(guardian, &family).await.body.contains("من المعلّم "));
    let r = site.post(DIRECTOR, &site.path("director", &format!("behaviour-notes/{theirs}/withdraw")), "reason=خطأ+في+التلميذ").await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    assert!(site.get(guardian, &family).await.body.contains("سحبت المديرة هذه الملاحظة"));
}
