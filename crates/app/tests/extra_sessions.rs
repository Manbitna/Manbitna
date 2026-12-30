//! Feature 039, the exceptional extra session, over HTTP against the real router, templates and migrations
//! (T023, T071, T072): the teacher's add form (Arabic RTL, the group locked from her group page, a group she does
//! not teach refused), field errors that keep what was typed, the banner and the mark in «جدولي», the htmx
//! check; the direction's tab, its sheet, «اطّلعت», the edit and cancel, 003's extended add page and the types
//! page; RTL markup of every page at phone and desktop widths (the sheet is a bottom sheet below 600 px and a
//! centred modal above, in CSS); and no reason, note or name in a log line.
//!
//! One test binary for all of 039's web pages (each file here links its own binary). The database suites skip
//! without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::seed::ids;
use access_tests::seed::scheduling::groups::ids as gid;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::obs::{Environment, Level, Logger, MemorySink, RequestFacts, request_summary};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use chrono::{Datelike, Duration, NaiveDate};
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

struct Reply {
    status: StatusCode,
    body: String,
    location: String,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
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
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services));
    Some(Site { app, db })
}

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

    async fn htmx(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).header("hx-request", "true").body(Body::empty()).unwrap()).await
    }

    fn post_request(uri: &str, cookie: &str, body: &[(&str, &str)]) -> axum::http::request::Builder {
        let _ = body;
        Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("cookie", cookie)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
    }

    async fn post(&self, uri: &str, cookie: &str, body: &[(&str, &str)]) -> Reply {
        self.send(Self::post_request(uri, cookie, body).body(Body::from(encode(body))).unwrap()).await
    }

    async fn cookie_for(&self, membership: Uuid) -> String {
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
        format!("__Host-mb_session={}", token.encode())
    }

    async fn today(&self) -> NaiveDate {
        self.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0)
    }

    async fn first_type(&self) -> Uuid {
        self.db
            .owner
            .query_one("SELECT id FROM extra_session_types WHERE school_id = $1 AND active ORDER BY position, id LIMIT 1", &[&ids::SIDR])
            .await
            .unwrap()
            .get(0)
    }

    async fn extra_session(&self, note: &str) -> Uuid {
        self.db.owner.query_one("SELECT session_id FROM extra_sessions WHERE school_id = $1 AND note = $2", &[&ids::SIDR, &note]).await.unwrap().get(0)
    }
}

fn encode(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", app::forms::url_encode(k), app::forms::url_encode(v))).collect::<Vec<_>>().join("&")
}

/// A Sunday (a teaching day in Sidr, whose weekend is Friday and Saturday) at least a week ahead.
fn sunday_after(today: NaiveDate) -> NaiveDate {
    let mut d = today + Duration::days(7);
    while d.weekday().number_from_monday() != 7 {
        d += Duration::days(1);
    }
    d
}

const RTL: &str = r#"lang="ar" dir="rtl""#;
const TEACHER_NEW: &str = "/s/sidr/teacher/extra-sessions/new";
const TEACHER_SAVE: &str = "/s/sidr/teacher/extra-sessions";

#[tokio::test]
async fn a_teacher_adds_an_extra_session_and_the_direction_reviews_it() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let day = sunday_after(site.today().await);
    let type_id = site.first_type().await.to_string();
    let group = gid::SIDR_FIRST_A.to_string();
    let date = day.to_string();

    // T023: the form, Arabic RTL, the group locked from her group page.
    let form = site.get(&format!("{TEACHER_NEW}?group={group}&date={date}"), &teacher).await;
    assert_eq!(form.status, StatusCode::OK, "{}", form.body);
    assert!(form.body.contains(RTL));
    assert!(form.body.contains(r#"data-testid="extra-group-locked""#));
    assert!(form.body.contains("الأولى أ"));
    assert!(form.body.contains(r#"name="viewport""#));
    assert!(!form.body.contains("repeat"), "one date and time range only (FR-003)");
    // A group she does not teach: 403, nothing of the group.
    let other = site.get(&format!("{TEACHER_NEW}?group={}&date={date}", gid::SIDR_SECOND_B), &teacher).await;
    assert_eq!(other.status, StatusCode::FORBIDDEN);
    assert!(!other.body.contains("الثانية ب"));
    // Her group page and «جدولي» carry the action.
    let group_page = site.get(&format!("/s/sidr/teacher/groups/{group}"), &teacher).await;
    assert!(group_page.body.contains(&format!("{TEACHER_NEW}?group={group}")), "{}", group_page.body);
    let week = site.get("/s/sidr/teacher/schedule", &teacher).await;
    assert!(week.body.contains(TEACHER_NEW));

    // The htmx check: the fragment alone, the line under the room field.
    let check = site.post("/s/sidr/teacher/extra-sessions/check", &teacher, &[("group_id", &group), ("date", &date), ("start", "16:00"), ("end", "17:00"), ("room_id", "")]).await;
    assert_eq!(check.status, StatusCode::OK, "{}", check.body);
    assert!(check.body.trim_start().starts_with("<div id=\"extra-where\""), "{}", check.body);
    assert!(check.body.contains(r#"data-blocked="false""#), "{}", check.body);

    // Field errors keep every value.
    let note = "مراجعة سورة الملك";
    let bad = site
        .post(TEACHER_SAVE, &teacher, &[("group_id", &group), ("locked", "1"), ("date", &date), ("start", "17:00"), ("end", "16:00"), ("room_id", ""), ("type_id", &type_id), ("note", note), ("reason", "")])
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", bad.body);
    assert!(bad.body.contains(RTL));
    assert!(bad.body.contains(note), "the note is kept");
    assert!(bad.body.contains(r#"value="17:00""#) && bad.body.contains(r#"aria-invalid="true""#));

    // Saved: back to «جدولي» on the session's week, with the banner and the mark.
    let saved = site
        .post(TEACHER_SAVE, &teacher, &[("group_id", &group), ("locked", "1"), ("date", &date), ("start", "16:00"), ("end", "17:00"), ("room_id", ""), ("type_id", &type_id), ("note", note), ("reason", "")])
        .await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    assert_eq!(saved.location, format!("/s/sidr/teacher/schedule?date={date}&notice=extra-added"), "the week opens on the session's day");
    let week = site.get(&saved.location, &teacher).await;
    assert_eq!(week.status, StatusCode::OK);
    assert!(week.body.contains("أُضيفت الحصة، وأُبلغت الإدارة."));
    assert!(week.body.contains("data-extra"), "the week shows the extra mark");
    assert!(week.body.contains("حصة إضافية"));
    assert!(week.body.contains(note), "the note under the mark (FR-018)");
    let id = site.extra_session(note).await;

    // The same slot again: the group is busy, the block stays on the form with the values.
    let again = site
        .post(TEACHER_SAVE, &teacher, &[("group_id", &group), ("locked", "1"), ("date", &date), ("start", "16:00"), ("end", "17:00"), ("room_id", ""), ("type_id", &type_id), ("note", "ثانية"), ("reason", "")])
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{}", again.body);
    assert!(again.body.contains("ثانية") && again.body.contains(r#"data-blocked="true""#), "{}", again.body);

    // Before it starts, her week opens the session's own page: the history (T056), edit and cancel.
    assert!(week.body.contains(&format!("/s/sidr/teacher/extra-sessions/{id}/edit")), "{}", week.body);
    let edit = site.get(&format!("/s/sidr/teacher/extra-sessions/{id}/edit"), &teacher).await;
    assert_eq!(edit.status, StatusCode::OK, "{}", edit.body);
    assert!(edit.body.contains(RTL) && edit.body.contains(note));
    assert!(edit.body.contains(r#"data-testid="extra-history""#) && edit.body.contains(r#"data-testid="extra-cancel""#));
    let edited = site
        .post(&format!("/s/sidr/teacher/extra-sessions/{id}"), &teacher, &[("group_id", &group), ("session_id", &id.to_string()), ("date", &date), ("start", "16:30"), ("end", "17:30"), ("room_id", ""), ("type_id", &type_id), ("note", note), ("reason", "")])
        .await;
    assert_eq!(edited.status, StatusCode::SEE_OTHER, "{}", edited.body);
    assert!(edited.location.ends_with("notice=extra-updated"));

    // T036: the direction's tab, a row per session, the sheet with htmx and a page without.
    let list = site.get("/s/sidr/director/office/extra-sessions?period=all", &director).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert!(list.body.contains(RTL));
    let row = format!("/director/office/extra-sessions/{id}");
    let unseen = "/s/sidr/director/office/extra-sessions?view=unseen";
    assert!(list.body.contains(&row));
    assert!(site.get(unseen, &director).await.body.contains(&row), "new for this member");
    // FR-045: the Home card opens them, and so does the address it had before.
    let home = site.get("/s/sidr/director/", &director).await;
    assert!(home.body.contains(unseen), "{}", home.body);
    let old = site.get("/s/sidr/director/office/extra-sessions?filter=unseen", &director).await;
    assert!(old.body.contains(&row), "{}", old.body);
    assert!(list.body.contains("ops-tab") || list.body.contains("الحصص الإضافية"));
    let sheet = site.htmx(&format!("/s/sidr/director/office/extra-sessions/{id}"), &director).await;
    assert_eq!(sheet.status, StatusCode::OK, "{}", sheet.body);
    assert!(!sheet.body.contains("<html"), "a fragment for htmx");
    assert!(sheet.body.contains("لم يذكر المعلّم سببًا."));
    assert!(sheet.body.contains(r#"data-testid="extra-history""#));
    let page = site.get(&format!("/s/sidr/director/office/extra-sessions/{id}"), &director).await;
    assert!(page.body.contains(RTL) && page.body.contains(r#"data-testid="extra-detail""#));
    let seen = site.post(&format!("/s/sidr/director/office/extra-sessions/{id}/seen"), &director, &[("back", "/s/sidr/director/office/extra-sessions?period=all")]).await;
    assert_eq!(seen.status, StatusCode::SEE_OTHER, "{}", seen.body);
    assert!(!site.get(unseen, &director).await.body.contains(&row), "seen for this member");
    // A teacher never opens the direction's tab.
    assert_eq!(site.get("/s/sidr/teacher/office/extra-sessions", &teacher).await.status, StatusCode::FORBIDDEN);

    // The office's dated session page carries the history (T056).
    let dated = site.get(&format!("/s/sidr/director/office/sessions/{id}"), &director).await;
    assert!(dated.body.contains(r#"data-testid="extra-block""#), "{}", dated.body);

    // Office edit page, then cancel with a reason.
    let office_edit = site.get(&format!("/s/sidr/director/office/extra-sessions/{id}/edit"), &director).await;
    assert_eq!(office_edit.status, StatusCode::OK, "{}", office_edit.body);
    assert!(office_edit.body.contains(r#"data-testid="extra-teacher-picker""#));
    // It goes through 038's one confirmation, where an extra session needs no reason.
    let confirm = format!("/s/sidr/director/sessions/{id}/cancel");
    assert!(office_edit.body.contains(&confirm));
    let page = site.get(&confirm, &director).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let hidden = |name: &str| page.body.split(&format!(r#"name="{name}" value=""#)).nth(1).unwrap().split('"').next().unwrap().to_string();
    let cancelled = site.post(&confirm, &director, &[("cancellation_id", &hidden("cancellation_id")), ("revision", &hidden("revision"))]).await;
    assert_eq!(cancelled.status, StatusCode::SEE_OTHER, "{}", cancelled.body);
    let list = site.get("/s/sidr/director/office/extra-sessions?period=all&filter=cancelled", &director).await;
    assert!(list.body.contains(&row) && list.body.contains("ملغاة"));
}

#[tokio::test]
async fn the_direction_adds_from_the_003_page_and_keeps_the_types() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let day = sunday_after(site.today().await) + Duration::days(7);
    let type_id = site.first_type().await.to_string();

    // T061: 003's add page, extended: type, note, optional reason, teacher picker, live or draft.
    let new = site.get("/s/sidr/director/office/sessions/new", &director).await;
    assert_eq!(new.status, StatusCode::OK, "{}", new.body);
    assert!(new.body.contains(RTL));
    assert!(new.body.contains(r#"data-testid="extra-teacher-picker""#) && new.body.contains(r#"name="type_id""#));
    assert!(new.body.contains(r#"data-testid="extra-apply""#) && new.body.contains(r#"data-testid="extra-save-draft""#));
    let check = site
        .post("/s/sidr/director/office/extra-sessions/check", &director, &[("group_id", &gid::SIDR_FIRST_A.to_string()), ("date", &day.to_string()), ("start", "16:00"), ("end", "17:00")])
        .await;
    assert_eq!(check.status, StatusCode::OK, "{}", check.body);
    assert!(check.body.contains("<optgroup"), "free teachers first, the others with why (FR-014)");
    let amina = access_tests::seed::scheduling::staff::ids::STAFF_SIDR_AMINA.to_string();
    assert!(check.body.contains(&format!(r#"<option value="{amina}" selected"#)), "the group's teacher is preselected (FR-014): {}", check.body);
    let fields = |draft: &'static str| {
        vec![
            ("group_id", gid::SIDR_FIRST_A.to_string()),
            ("date", day.to_string()),
            ("start", "16:00".to_string()),
            ("end", "17:00".to_string()),
            ("teacher_id", amina.clone()),
            ("room_id", String::new()),
            ("type_id", type_id.clone()),
            ("note", "تقييم".to_string()),
            ("reason", String::new()),
            ("draft", draft.to_string()),
        ]
    };
    let draft = fields("1");
    let as_ref = |v: &Vec<(&'static str, String)>| v.iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>();
    let pairs: Vec<(&str, String)> = as_ref(&draft);
    let pairs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let nobody: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, if *k == "teacher_id" { "" } else { *v })).collect();
    let refused = site.post("/s/sidr/director/office/sessions/new", &director, &nobody).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains("teacher_id-error") && refused.body.contains("اختر المعلّم."), "{}", refused.body);
    let drafted = site.post("/s/sidr/director/office/sessions/new", &director, &pairs).await;
    assert_eq!(drafted.status, StatusCode::SEE_OTHER, "{}", drafted.body);
    assert!(drafted.location.ends_with("/changes?notice=drafted"));
    let live = fields("");
    let pairs: Vec<(&str, &str)> = live.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let applied = site.post("/s/sidr/director/office/sessions/new", &director, &pairs).await;
    assert_eq!(applied.status, StatusCode::SEE_OTHER, "{}", applied.body);
    assert!(applied.location.contains("notice=extra-added-office"));

    // T062: the types page; a new type, a rename refused for an empty label.
    let types = site.get("/s/sidr/director/admin/settings/extra-session-types", &director).await;
    assert_eq!(types.status, StatusCode::OK, "{}", types.body);
    assert!(types.body.contains(RTL) && types.body.contains("حصة تعويضية"));
    let added = site.post("/s/sidr/director/admin/settings/extra-session-types", &director, &[("label", "حصة دعم")]).await;
    assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
    let types = site.get("/s/sidr/director/admin/settings/extra-session-types", &director).await;
    assert!(types.body.contains("حصة دعم"));
    let refused = site.post(&format!("/s/sidr/director/admin/settings/extra-session-types/{type_id}"), &director, &[("label", "")]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
}

/// T071: the 039 stylesheet keeps the founder rules at both widths: the selected chip in the school tint, the
/// sheet a bottom sheet on a phone and a centred dialog from 600 px, rows of one height.
#[test]
fn the_stylesheet_carries_the_phone_and_desktop_rules() {
    let css = include_str!("../../../static/css/components.css");
    assert!(css.contains(".xs-chip[aria-current=\"true\"]") && css.contains("var(--mb-main-tint)"));
    let sheet_desktop = css.find("@media (min-width: 600px) {\n.sheet {").expect("the sheet becomes a centred dialog from 600 px");
    assert!(css[sheet_desktop..].contains("margin: auto;"));
    assert!(css.contains(".xs-table tbody tr {\nblock-size: 64px;"));
}

/// T072: what the teacher types (reason, note) and the names never reach a request's log line.
#[tokio::test]
async fn no_reason_note_or_name_reaches_a_log_line() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let day = sunday_after(site.today().await) + Duration::days(14);
    let type_id = site.first_type().await.to_string();
    let sink = MemorySink::new();
    let log = Logger::new(Arc::new(sink.clone()), Level::Debug, Environment::Dev, "abc1234");
    let (note, reason) = ("marker-note-value", "marker-reason-value");
    let date = day.to_string();
    let group = gid::SIDR_FIRST_A.to_string();
    let body = [("group_id", group.as_str()), ("date", date.as_str()), ("start", "16:00"), ("end", "17:00"), ("room_id", ""), ("type_id", type_id.as_str()), ("note", note), ("reason", reason)];
    for (n, path) in ["/s/sidr/teacher/extra-sessions/check", TEACHER_SAVE, TEACHER_SAVE].iter().enumerate() {
        let facts = RequestFacts::default();
        let req = Site::post_request(path, &teacher, &body).extension(facts.clone()).body(Body::from(encode(&body))).unwrap();
        let response = site.app.clone().oneshot(req).await.unwrap();
        log.emit(&request_summary(Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0000 | n as u128), &facts, (0, 0), 0, "POST", path, Some(&response), 1, false));
    }
    let lines = sink.lines();
    assert_eq!(lines.len(), 3);
    for line in &lines {
        for secret in ["marker", "أمينة", "الأولى أ"] {
            assert!(!line.contains(secret), "{line}");
        }
    }
}
