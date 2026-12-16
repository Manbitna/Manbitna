//! Feature 029, slice 1 over HTTP: a teacher records, practises, corrects and voids; the family, the
//! pupil's school and the office read the same page; nobody else reaches it.
//!
//! The database suite skips without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::seed::ids;
use access_tests::seed::students::ids as sids;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{
    DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota,
    render_invitation,
};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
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
    fn enqueue<'a>(
        &'a self,
        m: &'a QueuedInvitation,
        _delay: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string()))
                .map_err(|e| QueueError(e.to_string()))?;
            self.0
                .send(&email)
                .await
                .map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings {
            app_origin: "http://localhost:8787".into(),
            otp_pepper: "test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let app = router(Config::default())
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> String {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(
            Request::builder()
                .uri(uri)
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    async fn get_fragment(&self, uri: &str, cookie: &str) -> Reply {
        self.send(
            Request::builder()
                .uri(uri)
                .header("cookie", cookie)
                .header("hx-request", "true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    async fn form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields
            .iter()
            .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
            .collect::<Vec<_>>()
            .join("&");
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

    /// A membership of `role` in Sidr for the matrix (the fixtures hold no finance officer or student).
    async fn member(&self, role: &str, email: &str) -> Uuid {
        let (account, person, membership) = (new_id(), new_id(), new_id());
        let o = &self.db.owner;
        o.execute(
            "INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)",
            &[&account, &email],
        )
        .await
        .unwrap();
        db::persons::insert_person(
            o,
            ids::SIDR,
            &db::persons::NewPerson {
                id: person,
                name_ar: Some("عضو"),
                name_latin: None,
                email: None,
            },
        )
        .await
        .unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, 'active', DATE '2025-09-01', $6)",
            &[&membership, &ids::SIDR, &person, &account, &role, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

const PUPIL: Uuid = sids::STUDENT_SALMA;

#[tokio::test]
async fn a_teacher_records_and_the_family_and_office_read_the_same_page() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let outsider = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let staff = format!("/s/sidr/teacher/students/{PUPIL}/progress");
    let family = format!("/s/sidr/guardian/family/progress/{PUPIL}");
    let office = format!("/s/sidr/director/students/{PUPIL}/progress");
    let today: chrono::NaiveDate = site
        .db
        .owner
        .query_one("SELECT current_date", &[])
        .await
        .unwrap()
        .get(0);
    let today = today.to_string();

    let empty = site.get(&staff, &teacher).await;
    assert_eq!(empty.status, StatusCode::OK, "{}", empty.body);
    assert!(empty.body.contains("id=\"add-lesson\""));

    // Arabic-Indic digits, as the pages of an Arabic school type them.
    let lesson = [
        ("date", today.as_str()),
        ("kind", "new"),
        ("page", "٥٦٢"),
        ("mark", "19"),
        ("target", "10"),
    ];
    let refused = site
        .form(
            &format!("{staff}/lessons"),
            &teacher,
            &[("date", &today), ("kind", "new"), ("page", "605")],
        )
        .await;
    assert_eq!(
        refused.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.body
    );
    let recorded = site
        .form(&format!("{staff}/lessons"), &teacher, &lesson)
        .await;
    assert_eq!(recorded.status, StatusCode::SEE_OTHER, "{}", recorded.body);
    let root: Uuid = site
        .db
        .owner
        .query_one("SELECT root_id FROM progress_lessons", &[])
        .await
        .unwrap()
        .get(0);
    let root = root.to_string();

    let practice = format!("{staff}/practice");
    let added = site
        .form(
            &practice,
            &teacher,
            &[("lesson", &root), ("count", "5"), ("date", &today)],
        )
        .await;
    assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
    let beyond = site
        .form(
            &practice,
            &teacher,
            &[("lesson", &root), ("count", "6"), ("date", &today)],
        )
        .await;
    assert_eq!(
        beyond.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        beyond.body
    );
    let one = site.get(&format!("{staff}?lesson={root}"), &teacher).await;
    assert!(
        one.body.contains("void-lesson") && one.body.contains("name=\"count\""),
        "{}",
        one.body
    );

    // The family and the office read it, and get no form (FR-022).
    for (uri, cookie) in [(&family, &guardian), (&office, &director)] {
        let page = site.get(uri, cookie).await;
        assert_eq!(page.status, StatusCode::OK, "{uri}: {}", page.body);
        assert!(
            page.body.contains("المُلك")
                && !page
                    .body
                    .contains("<form method=\"post\" action=\"/s/sidr/guardian/students"),
            "{}",
            page.body
        );
        assert!(!page.body.contains("id=\"add-lesson\""));
    }
    let office_write = site
        .form(&format!("{office}/lessons"), &director, &lesson)
        .await;
    assert_eq!(office_write.status, StatusCode::FORBIDDEN);
    let family_write = site
        .form(
            &format!("/s/sidr/guardian/students/{PUPIL}/progress/practice"),
            &guardian,
            &[("lesson", &root), ("count", "1"), ("date", &today)],
        )
        .await;
    assert_eq!(family_write.status, StatusCode::FORBIDDEN);
    assert_eq!(
        site.get(
            &format!("/s/sidr/teacher/students/{PUPIL}/progress"),
            &outsider
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(&format!("{staff}/lessons"), &outsider, &lesson)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    // Each kind of reader has its own address.
    assert_eq!(
        site.get(
            &format!("/s/sidr/guardian/students/{PUPIL}/progress"),
            &guardian
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // Correct with a reason, then void.
    let mut correction = lesson.to_vec();
    correction.push(("lesson", &root));
    assert_eq!(
        site.form(&format!("{staff}/lessons"), &teacher, &correction)
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "no reason"
    );
    correction.push(("reason", "خطأ في العلامة"));
    assert_eq!(
        site.form(&format!("{staff}/lessons"), &teacher, &correction)
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    let voided = site
        .form(
            &format!("{staff}/lessons/{root}/void"),
            &teacher,
            &[("reason", "سُجّل خطأً")],
        )
        .await;
    assert_eq!(voided.status, StatusCode::SEE_OTHER, "{}", voided.body);
    assert!(!site.get(&family, &guardian).await.body.contains("المُلك"));

    // The ways in (tasks.md T027).
    let record = site
        .get(&format!("/s/sidr/director/students/{PUPIL}"), &director)
        .await;
    assert!(record.body.contains(&office), "{}", record.body);
    let home = site.get("/s/sidr/guardian/", &guardian).await;
    assert!(home.body.contains(&family), "{}", home.body);
    let group = access_tests::seed::scheduling::groups::ids::SIDR_SECOND_B;
    let roster = site
        .get(&format!("/s/sidr/teacher/groups/{group}"), &teacher)
        .await;
    assert!(roster.body.contains(&staff), "{}", roster.body);
}

#[tokio::test]
async fn a_student_opens_their_own_page_read_only() {
    let Some(site) = site().await else { return };
    let student = site
        .member("student", "pupil.progress@example.invalid")
        .await;
    site.db
        .owner
        .execute("UPDATE memberships SET person_id = (SELECT person_id FROM students WHERE id = $2) WHERE id = $1", &[&student, &PUPIL])
        .await
        .unwrap();
    let cookie = site.cookie_for(student).await;
    let page = site
        .get(
            &format!("/s/sidr/student/students/{PUPIL}/progress"),
            &cookie,
        )
        .await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(!page.body.contains("id=\"add-lesson\""));
    let other = sids::STUDENT_AMINE;
    assert_eq!(
        site.get(
            &format!("/s/sidr/student/students/{other}/progress"),
            &cookie
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert!(
        site.get("/s/sidr/student/", &cookie)
            .await
            .body
            .contains(&format!("/s/sidr/student/students/{PUPIL}/progress"))
    );
}

/// US8 and US7: the unit is previewed before it is set, a guardian's preview stores nothing, every juz
/// and hizb opens, and SC-008 (الملك 4–7, five of ten, switch to quarters, finish).
#[tokio::test]
async fn the_maps_follow_the_pupils_unit_and_a_preview_changes_nothing() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let outsider = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let staff = format!("/s/sidr/teacher/students/{PUPIL}/progress");
    let family = format!("/s/sidr/guardian/family/progress/{PUPIL}");
    let today: chrono::NaiveDate = site
        .db
        .owner
        .query_one("SELECT current_date", &[])
        .await
        .unwrap()
        .get(0);
    let today = today.to_string();
    let count =
        async |sql: &str| -> i64 { site.db.owner.query_one(sql, &[]).await.unwrap().get(0) };

    // All 30 juz are links and all 60 hizb open, for the family and the teacher, on both maps.
    for (base, cookie) in [(&family, &guardian), (&staff, &teacher)] {
        for map in ["memorization", "repetition"] {
            let first = site.get(&format!("{base}/{map}"), cookie).await;
            assert_eq!(first.status, StatusCode::OK, "{}", first.body);
            for juz in 0..30 {
                assert!(
                    first
                        .body
                        .contains(&format!("{map}?hizb={}\"", juz * 2 + 1)),
                    "{map}: juz {}",
                    juz + 1
                );
            }
        }
        for hizb in 1..=60 {
            let page = site
                .get(&format!("{base}/memorization?hizb={hizb}"), cookie)
                .await;
            assert_eq!(page.status, StatusCode::OK, "hizb {hizb}: {}", page.body);
        }
    }
    // Nonsense in the address falls back to a page, never an error.
    let odd = site
        .get(
            &format!("{family}/memorization?hizb=99&p=abc&unit=9&size=0"),
            &guardian,
        )
        .await;
    assert_eq!(odd.status, StatusCode::OK, "{}", odd.body);
    assert_eq!(
        site.get(&format!("{staff}/memorization"), &outsider)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // A guardian previews every unit; nothing is stored and they cannot set it.
    for unit in 0..7 {
        for map in ["memorization", "repetition"] {
            let page = site
                .get(
                    &format!("{family}/{map}?hizb=58&unit={unit}&size=4"),
                    &guardian,
                )
                .await;
            assert_eq!(page.status, StatusCode::OK, "unit {unit}: {}", page.body);
            assert!(!page.body.contains("/progress/unit\""), "no way to apply");
        }
    }
    let set = format!("{staff}/unit");
    let refused = site
        .form(
            &format!("/s/sidr/guardian/students/{PUPIL}/progress/unit"),
            &guardian,
            &[("unit", "3"), ("size", "3")],
        )
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(count("SELECT count(*) FROM progress_preferences").await, 0);

    // The teacher sees an example with an apply button, then sets a group of four verses.
    let preview = site
        .get(
            &format!("{staff}/memorization?hizb=58&unit=1&size=4"),
            &teacher,
        )
        .await;
    assert!(
        preview.body.contains(&format!("action=\"{set}\"")),
        "{}",
        preview.body
    );
    assert_eq!(
        site.form(&set, &teacher, &[("unit", "7"), ("size", "4")])
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.form(&set, &teacher, &[("unit", "1"), ("size", "4")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );

    // الملك 4–7, picked as a passage from the map.
    let mulk = domain::progress::verses(67, 4, 7).unwrap();
    let passage = format!("{}-{}", mulk.from, mulk.to);
    let sheet = site
        .get(
            &format!("{staff}/memorization?hizb=57&p={}", mulk.from + 1000),
            &teacher,
        )
        .await;
    assert!(
        sheet.body.contains(&format!("{staff}?passage=")),
        "the sheet offers to record: {}",
        sheet.body
    );
    let form = site
        .get(&format!("{staff}?passage={passage}"), &teacher)
        .await;
    assert!(
        form.body
            .contains(&format!("name=\"passage\" value=\"{passage}\"")),
        "{}",
        form.body
    );
    let cut = site
        .form(
            &format!("{staff}/lessons"),
            &teacher,
            &[("date", &today), ("kind", "new"), ("passage", "1500-2500")],
        )
        .await;
    assert_eq!(
        cut.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "not a boundary of the reference"
    );
    let across = site
        .form(
            &format!("{staff}/lessons"),
            &teacher,
            &[
                ("date", &today),
                ("kind", "new"),
                ("passage", "2000-300000"),
            ],
        )
        .await;
    assert_eq!(
        across.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "a group never continues into another surah"
    );
    let lesson = [
        ("date", today.as_str()),
        ("kind", "new"),
        ("passage", passage.as_str()),
        ("mark", "17"),
        ("target", "10"),
    ];
    let recorded = site
        .form(&format!("{staff}/lessons"), &teacher, &lesson)
        .await;
    assert_eq!(recorded.status, StatusCode::SEE_OTHER, "{}", recorded.body);
    let root: Uuid = site
        .db
        .owner
        .query_one("SELECT root_id FROM progress_lessons", &[])
        .await
        .unwrap()
        .get(0);
    let root = root.to_string();
    let practice = format!("{staff}/practice");
    let half = site
        .form(
            &practice,
            &teacher,
            &[
                ("lesson", &root),
                ("count", "5"),
                ("date", &today),
                ("back", "repetition"),
                ("hizb", "57"),
            ],
        )
        .await;
    assert!(
        half.header("location")
            .ends_with("/progress/repetition?hizb=57&notice=practised"),
        "{}",
        half.header("location")
    );

    // Quarters now: the assignment stays where its passage begins and is finished there.
    assert_eq!(
        site.form(&set, &teacher, &[("unit", "4"), ("size", "4")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    let quarter = domain::progress::Preference {
        unit: domain::progress::Unit::Quarter,
        size: 4,
    }
    .containing(mulk.from);
    let at = format!(
        "{staff}/repetition?hizb={}&p={}",
        domain::progress::hizb_of(quarter.from),
        quarter.from
    );
    let open = site.get(&at, &teacher).await;
    assert!(
        open.body.contains("name=\"count\"") && open.body.contains(&root),
        "{}",
        open.body
    );
    assert_eq!(
        site.form(
            &practice,
            &teacher,
            &[("lesson", &root), ("count", "5"), ("date", &today)]
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    let done = site.get(&at, &teacher).await;
    assert!(
        !done.body.contains("name=\"count\""),
        "nothing left to practise: {}",
        done.body
    );
    assert_eq!(
        count("SELECT sum(count)::bigint FROM progress_practice").await,
        10
    );
    assert_eq!(count("SELECT mark::bigint FROM progress_lessons").await, 17);

    // The licences are reachable from both maps, and the absences have their own page.
    for map in ["memorization", "repetition"] {
        assert!(
            site.get(&format!("{family}/{map}"), &guardian)
                .await
                .body
                .contains("/s/sidr/guardian/progress/sources")
        );
    }
    let sources = site
        .get("/s/sidr/guardian/progress/sources", &guardian)
        .await;
    assert!(
        sources.body.contains("Copyright (c) 2020 Quran-Center") && sources.body.contains("by/4.0"),
        "{}",
        sources.body
    );
    assert_eq!(
        site.get(&format!("{family}/absences"), &guardian)
            .await
            .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn periods_the_note_the_roster_the_printout_and_the_deduction() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let outsider = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let staff = format!("/s/sidr/teacher/students/{PUPIL}/progress");
    let family = format!("/s/sidr/guardian/family/progress/{PUPIL}");
    let group = access_tests::seed::scheduling::groups::ids::SIDR_SECOND_B;

    // Every period of every page opens, for each reader; an unknown value is the current month.
    for query in [
        "",
        "?period=month",
        "?period=term",
        "?period=year&on=2000-01-01",
        "?period=nonsense&on=junk",
    ] {
        for (uri, cookie) in [(&staff, &teacher), (&family, &guardian)] {
            for view in ["", "/absences", "/repetition", "/print"] {
                let page = site.get(&format!("{uri}{view}{query}"), cookie).await;
                assert_eq!(
                    page.status,
                    StatusCode::OK,
                    "{uri}{view}{query}: {}",
                    page.body
                );
            }
        }
    }

    // The note: an assigned teacher writes it for the running term, the family reads it.
    let note = format!("{staff}/note");
    let long = "ا".repeat(281);
    assert_eq!(
        site.form(&note, &teacher, &[("feedback", &long)])
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.form(&note, &teacher, &[("feedback", "")]).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let office_note = format!("/s/sidr/director/students/{PUPIL}/progress/note");
    assert_eq!(
        site.form(&office_note, &director, &[("feedback", "x")])
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(&note, &outsider, &[("feedback", "x")])
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let today: chrono::NaiveDate = site
        .db
        .owner
        .query_one("SELECT current_date", &[])
        .await
        .unwrap()
        .get(0);
    let running: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM terms WHERE school_id = $1 AND starts_on <= $2 AND $2 < ends_on",
            &[&ids::SIDR, &today],
        )
        .await
        .unwrap()
        .get(0);
    let written = site
        .form(
            &note,
            &teacher,
            &[
                ("feedback", "قراءة متقنة"),
                ("home_activity", "راجعوا الملك"),
            ],
        )
        .await;
    if running == 1 {
        assert_eq!(written.status, StatusCode::SEE_OTHER, "{}", written.body);
        assert!(
            site.get(&family, &guardian)
                .await
                .body
                .contains("راجعوا الملك")
        );
        assert!(
            site.get(&format!("{family}/print"), &guardian)
                .await
                .body
                .contains("قراءة متقنة")
        );
    } else {
        // The fixture's terms are fixed dates; outside them there is no term to write for.
        assert_eq!(written.status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    // The roster: the assigned teacher and the office, with its filters; nobody else.
    for (uri, cookie) in [
        (format!("/s/sidr/teacher/groups/{group}/progress"), &teacher),
        (
            format!("/s/sidr/director/groups/{group}/progress?filter=incomplete&period=term"),
            &director,
        ),
        (
            format!("/s/sidr/director/groups/{group}/progress?filter=absent"),
            &director,
        ),
    ] {
        let page = site.get(&uri, cookie).await;
        assert_eq!(page.status, StatusCode::OK, "{uri}: {}", page.body);
    }
    assert!(
        site.get(
            &format!("/s/sidr/teacher/groups/{group}/progress"),
            &teacher
        )
        .await
        .body
        .contains(&staff)
    );
    assert_eq!(
        site.get(
            &format!("/s/sidr/teacher/groups/{group}/progress"),
            &outsider
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.get(
            &format!("/s/sidr/guardian/groups/{group}/progress"),
            &guardian
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // One pupil on paper.
    let print = site.get(&format!("{staff}/print"), &teacher).await;
    assert!(
        print.body.contains("data-directory-print") && print.body.contains("directory-paper"),
        "{}",
        print.body
    );
    assert_eq!(
        site.get(&format!("{staff}/print"), &outsider).await.status,
        StatusCode::FORBIDDEN
    );

    // The deduction: the office only.
    let settings = "/s/sidr/director/office/progress-settings";
    assert_eq!(site.get(settings, &director).await.status, StatusCode::OK);
    assert_eq!(
        site.form(settings, &director, &[("deduction", "21")])
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.form(settings, &director, &[("deduction", "٣")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    assert!(
        site.get(settings, &director)
            .await
            .body
            .contains("value=\"3\"")
    );
    assert_eq!(
        site.get("/s/sidr/teacher/office/progress-settings", &teacher)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(
            "/s/sidr/teacher/office/progress-settings",
            &teacher,
            &[("deduction", "0")]
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert!(
        site.get("/s/sidr/director/admin/attendance-settings", &director)
            .await
            .body
            .contains(settings)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn homework_is_set_and_ticked_by_the_teacher_and_shown_to_the_family() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let outsider = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let group = access_tests::seed::scheduling::groups::ids::SIDR_SECOND_B;
    let list = format!("/s/sidr/teacher/groups/{group}/exercises");
    let office = format!("/s/sidr/director/groups/{group}/exercises");
    let today: String = site
        .db
        .owner
        .query_one(
            "SELECT (now() AT TIME ZONE 'Africa/Algiers')::date::text",
            &[],
        )
        .await
        .unwrap()
        .get(0);

    let fields = [
        ("title", "تمرين الكسور"),
        ("subject", "الرياضيات"),
        ("due", today.as_str()),
    ];
    assert_eq!(
        site.form(&list, &director, &fields).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(&list, &outsider, &fields).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(
            &list,
            &teacher,
            &[("title", ""), ("subject", "x"), ("due", "junk")]
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.form(&list, &teacher, &fields).await.status,
        StatusCode::SEE_OTHER
    );
    assert!(
        site.get(&list, &teacher)
            .await
            .body
            .contains("تمرين الكسور")
    );
    assert!(
        site.get(&office, &director)
            .await
            .body
            .contains("تمرين الكسور")
    );
    assert_eq!(
        site.get(&list, &outsider).await.status,
        StatusCode::FORBIDDEN
    );

    let exercise: Uuid = site
        .db
        .owner
        .query_one("SELECT root_id FROM progress_exercises", &[])
        .await
        .unwrap()
        .get(0);
    let detail = format!("{list}?exercise={exercise}");
    assert!(
        site.get(&detail, &teacher)
            .await
            .body
            .contains(&format!("value=\"{PUPIL}\""))
    );
    let pupil = PUPIL.to_string();
    let handins = format!("{list}/{exercise}/handins");
    assert_eq!(
        site.form(&handins, &teacher, &[("student", &pupil)])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    assert!(
        !site
            .get(&detail, &teacher)
            .await
            .body
            .contains(&format!("value=\"{PUPIL}\""))
    );
    let family = site
        .get(
            &format!("/s/sidr/guardian/family/progress/{PUPIL}"),
            &guardian,
        )
        .await;
    assert!(family.body.contains("الرياضيات"), "{}", family.body);
    let undo = format!("{handins}/{pupil}/undo");
    assert_eq!(
        site.form(&undo, &teacher, &[("reason", "خطأ في التسجيل")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        site.form(
            &format!("{list}/{exercise}/withdraw"),
            &teacher,
            &[("reason", "مكرّر")]
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    assert!(
        !site
            .get(&list, &teacher)
            .await
            .body
            .contains("تمرين الكسور")
    );
    let filtered = site
        .get(
            &format!("/s/sidr/teacher/groups/{group}/progress?filter=homework"),
            &teacher,
        )
        .await;
    assert_eq!(filtered.status, StatusCode::OK);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn goals_are_set_and_only_an_earned_certificate_prints() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let outsider = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let staff = format!("/s/sidr/teacher/students/{PUPIL}/progress");
    let family = format!("/s/sidr/guardian/family/progress/{PUPIL}");
    let goals = format!("{staff}/goals");
    let fields = [("period", "month"), ("new", "2"), ("revision", "")];
    assert_eq!(
        site.form(&goals, &outsider, &fields).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(&goals, &guardian, &fields).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.form(&goals, &teacher, &[("period", "month"), ("new", "9999")])
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        site.form(&goals, &teacher, &fields).await.status,
        StatusCode::SEE_OTHER
    );

    // Nothing recited yet: no flawless certificate. A clean 20 earns it.
    let certificate = format!("{family}/certificates/flawless");
    assert_eq!(
        site.get(&certificate, &guardian).await.status,
        StatusCode::NOT_FOUND
    );
    let today: String = site
        .db
        .owner
        .query_one(
            "SELECT (now() AT TIME ZONE 'Africa/Algiers')::date::text",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let lesson = [
        ("date", today.as_str()),
        ("kind", "new"),
        ("page", "562"),
        ("mark", "20"),
    ];
    let recorded = site
        .form(&format!("{staff}/lessons"), &teacher, &lesson)
        .await;
    assert_eq!(recorded.status, StatusCode::SEE_OTHER, "{}", recorded.body);
    let page = site.get(&certificate, &guardian).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(
        site.get(&family, &guardian)
            .await
            .body
            .contains("certificates/flawless")
    );
    assert_eq!(
        site.get(&format!("{staff}/certificates/flawless"), &teacher)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        site.get(&format!("{staff}/certificates/flawless"), &outsider)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}
