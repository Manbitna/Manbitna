//! Entrance card scanning (027 FR-014–FR-023; research R7–R9). Run with
//! `cargo test -p access-tests --test access -- entrance_scan::`.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::NaiveDate;
use common::AttendanceSite;
use seed::ids;
use seed::scheduling::groups::ids as groups;
use seed::scheduling::staff::ids as staff;
use serde_json::{Value, json};
use uuid::Uuid;

const SECRET: &str = "fictional-check-in-secret";

struct Fixture {
    site: AttendanceSite,
    today: NaiveDate,
    student: Uuid,
    group: Uuid,
    other: Uuid,
}

async fn fixture() -> Option<Fixture> {
    let site = AttendanceSite::start().await?;
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let row = site
        .db
        .owner
        .query_one(
            "SELECT st.id, ge.group_id FROM memberships m \
               JOIN students st ON st.school_id = m.school_id AND st.person_id = m.person_id \
               JOIN group_enrolments ge ON ge.school_id = st.school_id AND ge.student_id = st.id \
                AND ge.starts_on <= $2 AND (ge.ends_on IS NULL OR $2 < ge.ends_on) \
              WHERE m.id = $1 LIMIT 1",
            &[&Who::Omar.membership(), &today],
        )
        .await
        .expect("Omar is enrolled");
    let (student, group): (Uuid, Uuid) = (row.get(0), row.get(1));
    let other = [groups::SIDR_FIRST_A, groups::SIDR_THIRD_A].into_iter().find(|g| *g != group).unwrap();
    Some(Fixture { site, today, student, group, other })
}

impl Fixture {
    /// A session today whose scan window is open now, for a group and its teacher.
    async fn session(&self, group: Uuid, teacher: Uuid) -> Uuid {
        let id = new_id();
        self.site
            .db
            .owner
            .execute(
                "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
                 SELECT $1, $2, $3, $4, \
                        CASE WHEN n.t < TIME '00:05' THEN TIME '00:00' ELSE n.t - interval '5 minutes' END, \
                        CASE WHEN n.t > TIME '22:59' THEN TIME '23:59' ELSE n.t + interval '1 hour' END, $5, 'scheduled', 'one_off' \
                   FROM (SELECT date_trunc('minute', now() AT TIME ZONE 'Africa/Algiers')::time AS t) n",
                &[&id, &ids::SIDR, &group, &self.today, &teacher],
            )
            .await
            .unwrap();
        id
    }

    /// The pupil also attends the other group, so two registers are eligible at once.
    async fn enrol_in_other(&self) {
        self.site
            .db
            .owner
            .execute(
                "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
                 SELECT $1, $2, $3, $4, DATE '2025-09-01', created_by FROM students WHERE id = $4",
                &[&new_id(), &ids::SIDR, &self.other, &self.student],
            )
            .await
            .unwrap();
    }

    fn card(&self) -> String {
        app::check_in::card_code(SECRET, ids::SIDR, self.student)
    }

    async fn scan(&self, who: Who, code: &str, chosen: Option<Uuid>) -> Value {
        let reply = self.post(who, new_id(), code, chosen).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        reply.json()
    }

    async fn post(&self, who: Who, scan_id: Uuid, code: &str, chosen: Option<Uuid>) -> common::HttpReply {
        let mut body = json!({"scan_id": scan_id, "code": code});
        if let Some(session) = chosen {
            body["session_id"] = json!(session);
        }
        self.site.api(who, Method::POST, "/check-ins/entrance", Some(body)).await
    }

    async fn count(&self, sql: &str) -> i64 {
        self.site.db.owner.query_one(sql, &[]).await.unwrap().get(0)
    }

    async fn marks(&self, session: Uuid) -> i64 {
        self.count(&format!(
            "SELECT count(*) FROM attendance_marks m JOIN registers r ON r.id = m.register_id WHERE r.session_id = '{session}'"
        ))
        .await
    }

    /// Makes the desk administrator a reception-style staff member: a finance officer with no roster role.
    async fn make_reception(&self) {
        self.site.db.owner.execute("UPDATE memberships SET role = 'finance_officer' WHERE id = $1", &[&Who::DeskAdmin.membership()]).await.unwrap();
    }

    async fn grant_scanning(&self, ends: &str) -> Uuid {
        let id = new_id();
        self.site
            .db
            .owner
            .batch_execute(&format!(
                "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, granted_at, ends_at, reason) \
                 VALUES ('{id}', '{s}', '{m}', 'card_scanning', '{by}', now() - interval '1 day', {ends}, 'reception')",
                s = ids::SIDR,
                m = Who::DeskAdmin.membership(),
                by = Who::Director.membership(),
            ))
            .await
            .unwrap();
        id
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_eligible_register_is_marked_once_and_a_second_device_adds_nothing() {
    let Some(f) = fixture().await else { return };
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let code = f.card();

    let first = f.scan(Who::Director, &code, None).await;
    assert_eq!(first["outcome"], "accepted", "{first}");
    assert!(first["student_name"].is_string());
    assert_eq!(first["target"]["session_id"], json!(session), "{first}");
    assert!(first["target"]["group"].is_string() && first["target"]["starts_at"].is_string());
    assert_eq!(f.marks(session).await, 1);
    let attempt = f.site.db.owner.query_one(
        "SELECT context::text, outcome::text FROM check_in_attempts WHERE membership_id = $1 AND outcome = 'accepted'",
        &[&Who::Director.membership()],
    ).await.unwrap();
    assert_eq!((attempt.get::<_, String>(0), attempt.get::<_, String>(1)), ("entrance".into(), "accepted".into()));
    let source: String = f.site.db.owner.query_one(
        "SELECT m.source::text FROM attendance_marks m JOIN registers r ON r.id = m.register_id WHERE r.session_id = $1", &[&session],
    ).await.unwrap().get(0);
    assert_eq!(source, "check_in_card");

    // The teacher of record scans the same card on another device: nothing new.
    let again = f.scan(Who::Amina, &code, None).await;
    assert_eq!(again["outcome"], "already_recorded", "{again}");
    assert_eq!(f.marks(session).await, 1);
    assert_eq!(f.count("SELECT count(*) FROM check_in_attempts WHERE outcome = 'accepted'").await, 1);

    // The same scan_id replays the stored answer, target included, and writes nothing.
    let id = new_id();
    let a = f.post(Who::Director, id, &code, None).await;
    let b = f.post(Who::Director, id, &code, None).await;
    assert_eq!(a.json(), b.json());
    assert_eq!(b.json()["target"]["session_id"], json!(session));
    // Another body with that scan_id is refused.
    let reused = f.post(Who::Director, id, "MB1.T.legacy", None).await;
    assert_eq!(reused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", reused.body);
    assert_eq!(reused.json()["code"], "scan_id_reused");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_devices_scanning_one_card_at_once_accept_it_once() {
    let Some(f) = fixture().await else { return };
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let code = f.card();
    let (a, b) = tokio::join!(f.post(Who::Director, new_id(), &code, None), f.post(Who::Amina, new_id(), &code, None));
    let mut outcomes = [a.json()["outcome"].as_str().unwrap().to_string(), b.json()["outcome"].as_str().unwrap().to_string()];
    outcomes.sort();
    assert_eq!(outcomes, ["accepted", "already_recorded"], "{} / {}", a.body, b.body);
    assert_eq!(f.marks(session).await, 1);
    assert_eq!(f.count("SELECT count(*) FROM check_in_attempts WHERE outcome = 'accepted'").await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn several_eligible_registers_wait_for_a_choice_and_a_repeat_never_marks_a_second_class() {
    let Some(f) = fixture().await else { return };
    f.enrol_in_other().await;
    let s1 = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let s2 = f.session(f.other, staff::STAFF_SIDR_SAID).await;
    let code = f.card();

    let asked = f.scan(Who::Director, &code, None).await;
    assert_eq!(asked["outcome"], "choose", "{asked}");
    assert_eq!(asked["choices"].as_array().unwrap().len(), 2);
    assert!(asked["choices"][0]["teacher"].is_string() && asked["choices"][0]["group"].is_string());
    assert!(asked["student_name"].is_string(), "the office sees the pupil on a choice");
    assert_eq!((f.marks(s1).await, f.marks(s2).await), (0, 0));
    assert_eq!(f.count("SELECT count(*) FROM registers").await, 0, "choosing opens no register");
    assert_eq!(f.count("SELECT count(*) FROM check_in_attempts WHERE outcome = 'choose'").await, 1);
    assert_eq!(f.count("SELECT count(*) FROM attendance_outbox WHERE kind = 'attendance.arrived'").await, 0);

    // The confirmed choice marks that register only.
    let chosen = f.scan(Who::Director, &code, Some(s2)).await;
    assert_eq!(chosen["outcome"], "accepted", "{chosen}");
    assert_eq!(chosen["target"]["session_id"], json!(s2));
    assert_eq!((f.marks(s1).await, f.marks(s2).await), (0, 1));

    // The pupil is still ambiguous: a repeat asks again instead of marking the other class.
    let repeat = f.scan(Who::Director, &code, None).await;
    assert_eq!(repeat["outcome"], "choose", "{repeat}");
    assert_eq!((f.marks(s1).await, f.marks(s2).await), (0, 1));

    // A choice whose register closed meanwhile is refused and never redirected.
    f.site.db.owner.execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'holiday' WHERE id = $1", &[&s1]).await.unwrap();
    let stale = f.scan(Who::Director, &code, Some(s1)).await;
    assert_eq!(stale["outcome"], "stale_choice", "{stale}");
    assert_eq!(stale["choices"].as_array().unwrap().len(), 1);
    assert_eq!(stale["choices"][0]["session_id"], json!(s2));
    assert_eq!((f.marks(s1).await, f.marks(s2).await), (0, 1));
    // A session that was never among the choices is no choice either.
    let foreign = f.scan(Who::Director, &code, Some(new_id())).await;
    assert_eq!(foreign["outcome"], "stale_choice", "{foreign}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closed_and_missing_targets_write_nothing() {
    let Some(f) = fixture().await else { return };
    let code = f.card();

    assert_eq!(f.scan(Who::Director, &code, None).await["outcome"], "no_session", "no session today");
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    f.site.db.owner.execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'holiday' WHERE id = $1", &[&session]).await.unwrap();
    assert_eq!(f.scan(Who::Director, &code, None).await["outcome"], "closed", "cancelled");
    // The teacher of another group learns nothing of it.
    assert_eq!(f.scan(Who::Afternoon, &code, None).await["outcome"], "no_session");

    let open = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    f.site.db.owner.execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'holiday' WHERE id = $1", &[&session]).await.unwrap();
    assert_eq!(f.scan(Who::Director, &code, None).await["outcome"], "accepted", "an open register beats a cancelled one");
    let register: Uuid = f.site.db.owner.query_one("SELECT id FROM registers WHERE session_id = $1", &[&open]).await.unwrap().get(0);
    f.site.db.owner.execute("UPDATE registers SET status = 'submitted', submitted_at = now() WHERE id = $1", &[&register]).await.ok();
    let after = f.scan(Who::Director, &code, None).await;
    assert!(matches!(after["outcome"].as_str(), Some("closed" | "already_recorded")), "{after}");

    // Unknown, foreign, malformed and out-of-school cards give no detail.
    for bad in ["MB1.T.legacy", "x", &app::check_in::card_code(SECRET, ids::NOUR, f.student), &app::check_in::card_code(SECRET, ids::SIDR, new_id())] {
        let r = f.scan(Who::Director, bad, None).await;
        assert_eq!(r, json!({"outcome": "invalid"}), "{bad}: {r}");
    }
    // A second school's operator cannot use the card either.
    let nour = f.scan(Who::NourDirector, &code, None).await;
    assert_eq!(nour, json!({"outcome": "invalid"}));

    // The school's switch.
    f.site.db.owner.batch_execute("UPDATE attendance_settings SET self_check_in = false").await.unwrap();
    assert_eq!(f.scan(Who::Director, &code, None).await["outcome"], "disabled");
    f.site.db.owner.batch_execute("UPDATE attendance_settings SET self_check_in = true").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withdrawn_or_future_enrolment_has_no_register() {
    let Some(f) = fixture().await else { return };
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let code = f.card();
    f.site.db.owner.execute("UPDATE group_enrolments SET starts_on = $2::date - 10, ends_on = $2, ended_reason = 'left' WHERE student_id = $1", &[&f.student, &f.today]).await.unwrap();
    assert_eq!(f.scan(Who::Director, &code, None).await["outcome"], "no_session", "ended today: not on today's roster");
    f.site.db.owner.execute(
        "UPDATE group_enrolments SET starts_on = $2::date + 1, ends_on = NULL WHERE student_id = $1", &[&f.student, &f.today]).await.unwrap();
    assert_eq!(f.scan(Who::Director, &code, None).await["outcome"], "no_session", "starts tomorrow");
    assert_eq!(f.marks(session).await, 0);
    f.site.db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&f.student]).await.ok();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_staff_with_authority_can_scan_and_students_and_guardians_never() {
    let Some(f) = fixture().await else { return };
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let code = f.card();

    for who in [Who::Omar, Who::AminaGuardian] {
        assert_eq!(f.post(who, new_id(), &code, None).await.status, StatusCode::NOT_FOUND, "{who:?}");
        assert_eq!(f.site.api(who, Method::GET, "/check-ins/recent?scope=entrance", None).await.status, StatusCode::NOT_FOUND);
        assert_eq!(f.site.api(who, Method::GET, "/me/scan-capabilities", None).await.status, StatusCode::NOT_FOUND);
    }

    // A staff member with a job title and no grant: nothing, and nothing attributed to the pupil.
    f.make_reception().await;
    let none = f.scan(Who::DeskAdmin, &code, None).await;
    assert_eq!(none, json!({"outcome": "not_authorised"}));
    assert_eq!(f.count("SELECT count(*) FROM check_in_attempts WHERE outcome = 'not_authorised' AND student_id IS NULL AND session_id IS NULL").await, 1);
    let caps = f.site.api(Who::DeskAdmin, Method::GET, "/me/scan-capabilities", None).await.json();
    assert_eq!(caps["entrance"], false, "{caps}");
    assert_eq!(f.site.api(Who::DeskAdmin, Method::GET, "/check-ins/recent?scope=entrance", None).await.status, StatusCode::NOT_FOUND);

    // An expired grant is no grant; an active one scans; a revoked one stops at once.
    f.grant_scanning("now() - interval '1 hour'").await;
    assert_eq!(f.scan(Who::DeskAdmin, &code, None).await["outcome"], "not_authorised", "expired");
    let grant = f.grant_scanning("NULL").await;
    let caps = f.site.api(Who::DeskAdmin, Method::GET, "/me/scan-capabilities", None).await.json();
    assert_eq!((caps["entrance"].clone(), caps["session_scope"].clone(), caps["scan_enabled"].clone()), (json!(true), json!(false), json!(true)));
    let ok = f.scan(Who::DeskAdmin, &code, None).await;
    assert_eq!(ok["outcome"], "accepted", "{ok}");
    assert_eq!(ok["target"]["session_id"], json!(session));
    f.site.db.owner.execute(
        "UPDATE permission_grants SET revoked_at = now(), revoked_by = $2, revoked_reason = 'left' WHERE id = $1",
        &[&grant, &Who::Director.membership()],
    ).await.unwrap();
    assert_eq!(f.scan(Who::DeskAdmin, &code, None).await["outcome"], "not_authorised", "revoked mid-session");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_grant_scans_but_opens_no_roster_and_sees_no_name_on_a_choice() {
    let Some(f) = fixture().await else { return };
    f.enrol_in_other().await;
    let s1 = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    f.session(f.other, staff::STAFF_SIDR_SAID).await;
    f.make_reception().await;
    f.grant_scanning("NULL").await;
    let code = f.card();

    let asked = f.scan(Who::DeskAdmin, &code, None).await;
    assert_eq!(asked["outcome"], "choose", "{asked}");
    assert!(asked.get("student_name").is_none(), "no name for a grant-only operator: {asked}");
    assert_eq!(asked["choices"].as_array().unwrap().len(), 2);

    // The grant gives no roster, correction or contact access.
    let path = format!("/sessions/{s1}/register");
    let roster = f.site.api(Who::DeskAdmin, Method::GET, &path, None).await;
    assert!(roster.status == StatusCode::FORBIDDEN || roster.status == StatusCode::NOT_FOUND, "{} {}", roster.status, roster.body);
    let sync = f.site.api(Who::DeskAdmin, Method::POST, &format!("{path}/sync"), Some(json!({"batch_id": new_id(), "ops": []}))).await;
    assert!(sync.status == StatusCode::FORBIDDEN || sync.status == StatusCode::NOT_FOUND, "{}", sync.status);
    let scoped = f.site.api(Who::DeskAdmin, Method::POST, "/check-ins", Some(json!({"scan_id": new_id(), "session_id": s1, "code": code}))).await;
    assert_eq!(scoped.status, StatusCode::NOT_FOUND, "a grant is for the entrance only: {}", scoped.body);

    let chosen = f.scan(Who::DeskAdmin, &code, Some(s1)).await;
    assert_eq!(chosen["outcome"], "accepted", "{chosen}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_reaches_only_registers_they_teach() {
    let Some(f) = fixture().await else { return };
    f.enrol_in_other().await;
    let mine = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let theirs = f.session(f.other, staff::STAFF_SIDR_SAID).await;
    let code = f.card();

    // Amina teaches one of the two: she is not asked to choose, and the other class stays unknown to her.
    let r = f.scan(Who::Amina, &code, None).await;
    assert_eq!(r["outcome"], "accepted", "{r}");
    assert_eq!(r["target"]["session_id"], json!(mine));
    // Choosing the other teacher's register is no choice for her.
    let sneak = f.scan(Who::Amina, &code, Some(theirs)).await;
    assert!(matches!(sneak["outcome"].as_str(), Some("stale_choice" | "already_recorded")), "{sneak}");
    assert_eq!(f.marks(theirs).await, 0);
    // A teacher of neither learns nothing, not even that a class exists.
    let none = f.scan(Who::Busy, &code, None).await;
    assert_eq!(none, json!({"outcome": "no_session"}), "{none}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recent_entrances_list_accepted_scans_for_those_who_may_see_them() {
    let Some(f) = fixture().await else { return };
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    f.make_reception().await;
    f.grant_scanning("NULL").await;
    let code = f.card();
    assert_eq!(f.scan(Who::DeskAdmin, &code, None).await["outcome"], "accepted");
    assert_eq!(f.scan(Who::DeskAdmin, &app::check_in::card_code(SECRET, ids::SIDR, new_id()), None).await["outcome"], "invalid");

    let recent = |who: Who, q: String| {
        let f = &f;
        async move { f.site.api(who, Method::GET, &format!("/check-ins/recent?{q}"), None).await }
    };
    let director = recent(Who::Director, "scope=entrance".into()).await.json();
    assert_eq!(director["count"], 1, "accepted events only: {director}");
    assert_eq!(director["items"][0]["session_id"], json!(session));
    assert!(director["items"][0]["student_name"].is_string() && director["items"][0]["operator"].is_string());
    let desk = recent(Who::DeskAdmin, "scope=entrance".into()).await.json();
    assert_eq!(desk["count"], 1);
    assert!(desk["items"][0]["session_id"].is_null(), "a grant cannot open sessions: {desk}");
    let amina = recent(Who::Amina, "scope=entrance".into()).await.json();
    assert_eq!(amina["items"][0]["session_id"], json!(session));
    assert_eq!(recent(Who::Busy, "scope=entrance".into()).await.json()["count"], 0, "a teacher sees only own registers");

    let reg = |who| recent(who, format!("scope=register&session_id={session}"));
    assert_eq!(reg(Who::Director).await.json()["count"], 1);
    assert_eq!(reg(Who::Amina).await.json()["count"], 1);
    for who in [Who::Busy, Who::DeskAdmin, Who::Omar, Who::NourDirector] {
        assert_eq!(reg(who).await.status, StatusCode::NOT_FOUND, "{who:?}");
    }
    assert_eq!(recent(Who::Director, "scope=register".into()).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(recent(Who::Director, "scope=entrance&limit=0".into()).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Another school sees nothing of this one.
    assert_eq!(recent(Who::NourDirector, "scope=entrance".into()).await.json()["count"], 0);
}

const SAME: [(&str, &str); 1] = [("sec-fetch-site", "same-origin")];

fn form(scan_id: Uuid, code: &str, chosen: Option<Uuid>) -> String {
    let mut body = format!("scan_id={scan_id}&code={code}");
    if let Some(s) = chosen {
        body.push_str(&format!("&session_id={s}"));
    }
    body
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_web_scanner_serves_staff_with_authority_and_nobody_else() {
    let Some(f) = fixture().await else { return };
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let code = f.card();
    let page = "/s/sidr/director/office/scan";

    // Office: page and a scan; a repeat of the same scan returns the stored result.
    let shown = f.site.web(Who::Director, Method::GET, page, None).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
    assert!(shown.body.contains("/js/scan.js"), "scanner script is loaded");
    assert!(shown.body.contains("data-skip-replay"), "scanner disables Sentry replay (063 FR-022)");
    assert!(shown.body.contains("data-sheet-resolve"), "office scanner enables sheet reading (063 FR-001)");
    assert!(shown.body.contains("data-scan-file"), "office scanner offers image file input (063 FR-002)");
    assert!(!shown.body.contains("/js/sheet-reader.js"), "sheet reader loads lazily (063 FR-025)");
    let id = new_id();
    let first = f.site.web_with(Who::Director, Method::POST, page, &SAME, Some(&form(id, &code, None))).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert!(first.body.contains(r#"data-outcome="accepted""#), "{}", first.body);
    let again = f.site.web_with(Who::Director, Method::POST, page, &SAME, Some(&form(id, &code, None))).await;
    assert!(again.body.contains(r#"data-outcome="accepted""#), "{}", again.body);
    assert_eq!(f.marks(session).await, 1);

    // Anything that is not a card is a result, not an error.
    let bad = f.site.web_with(Who::Director, Method::POST, page, &SAME, Some(&form(new_id(), "not-a-card", None))).await;
    assert!(bad.body.contains(r#"data-outcome="invalid""#), "{}", bad.body);

    // A malformed form is a validation failure.
    let broken = f.site.web_with(Who::Director, Method::POST, page, &SAME, Some("code=")).await;
    assert!(broken.status.is_client_error(), "{}", broken.status);

    // The recent list is a fragment.
    let recent = f.site.web(Who::Director, Method::GET, &format!("{page}/recent"), None).await;
    assert_eq!(recent.status, StatusCode::OK);

    // Pupils and guardians never reach it, and a teacher reaches the pupil only through the register they teach.
    assert_eq!(f.site.web(Who::Omar, Method::GET, "/s/sidr/student/office/scan", None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(f.site.web_with(Who::AminaGuardian, Method::POST, "/s/sidr/guardian/office/scan", &SAME, Some(&form(new_id(), &code, None))).await.status, StatusCode::NOT_FOUND);

    // Reception without a grant: 404; with one: the page and the scan, but no session scanner.
    f.make_reception().await;
    let desk = "/s/sidr/finance_officer/office/scan";
    assert_eq!(f.site.web(Who::DeskAdmin, Method::GET, desk, None).await.status, StatusCode::NOT_FOUND);
    f.grant_scanning("NULL").await;
    let desk_page = f.site.web(Who::DeskAdmin, Method::GET, desk, None).await;
    assert_eq!(desk_page.status, StatusCode::OK);
    // Gatekeeper without ManagePaper learns nothing about sheets (063 FR-024).
    assert!(!desk_page.body.contains("data-sheet-resolve"), "{}", desk_page.body);
    assert!(!desk_page.body.contains("data-scan-file"), "{}", desk_page.body);
    let sheet_code = format!("https://sidr.manbitna.com/p/{}", "A".repeat(47));
    let sheet_scan = f.site.web_with(Who::DeskAdmin, Method::POST, desk, &SAME, Some(&form(new_id(), &sheet_code, None))).await;
    assert!(sheet_scan.body.contains(r#"data-outcome="invalid""#), "{}", sheet_scan.body);
    let sess = format!("/s/sidr/finance_officer/sessions/{session}/scan");
    assert_eq!(f.site.web(Who::DeskAdmin, Method::GET, &sess, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(f.site.web_with(Who::DeskAdmin, Method::POST, &sess, &SAME, Some(&form(new_id(), &code, None))).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_web_session_scanner_is_for_office_and_the_teacher_of_record() {
    let Some(f) = fixture().await else { return };
    let mine = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    let theirs = f.session(f.other, staff::STAFF_SIDR_SAID).await;
    let code = f.card();

    let own = f.site.web(Who::Amina, Method::GET, &format!("/s/sidr/teacher/sessions/{mine}/scan"), None).await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    let posted = f.site.web_with(Who::Amina, Method::POST, &format!("/s/sidr/teacher/sessions/{mine}/scan"), &SAME, Some(&form(new_id(), &code, None))).await;
    assert!(posted.body.contains(r#"data-outcome="accepted""#), "{}", posted.body);
    assert_eq!(f.marks(mine).await, 1);

    // Another teacher's register is not hers to scan into.
    let other = format!("/s/sidr/teacher/sessions/{theirs}/scan");
    assert_eq!(f.site.web(Who::Amina, Method::GET, &other, None).await.status, StatusCode::NOT_FOUND);
    let refused = f.site.web_with(Who::Amina, Method::POST, &other, &SAME, Some(&form(new_id(), &code, None))).await;
    assert!(!refused.body.contains(r#"data-outcome="accepted""#), "{}", refused.body);
    assert_eq!(f.marks(theirs).await, 0);

    // Office can scan into any register.
    let office = f.site.web(Who::Director, Method::GET, &format!("/s/sidr/director/sessions/{theirs}/scan"), None).await;
    assert_eq!(office.status, StatusCode::OK, "{}", office.body);
}

/// 020 FR-007 (amended 2026-12-18): a register that ended minutes ago still takes the scan from the entrance.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_register_that_ended_minutes_ago_is_reached_from_the_entrance() {
    let Some(f) = fixture().await else { return };
    let session = f.session(f.group, staff::STAFF_SIDR_AMINA).await;
    // Ended 10 minutes ago (start at midnight), with the window closing at the end.
    f.site.db.owner.batch_execute("UPDATE attendance_settings SET daily_cutoff_time = TIME '00:00'").await.unwrap();
    f.site
        .db
        .owner
        .execute(
            "UPDATE sessions SET start_time = TIME '00:00', \
                    end_time = greatest(TIME '00:01', ((now() - interval '10 minutes') AT TIME ZONE 'Africa/Algiers')::time) \
              WHERE id = $1",
            &[&session],
        )
        .await
        .unwrap();
    let code = f.card();
    let plain = f.scan(Who::Director, &code, None).await;
    assert_eq!(plain["outcome"], "accepted", "{plain}");
    assert_eq!(f.marks(session).await, 1);
}
