//! 015 T006: the office's daily work and the teacher's way to it, over HTTP against the real router,
//! templates and migrations (FR-003, FR-013, FR-015, FR-027, FR-028, FR-029, and the teacher's greeting of
//! FR-035). Fictional data only. The suites skip without `DATABASE_URL_OWNER`.
//!
//! Each test names the requirement it keeps, the page the person actually sees, and what a refused or
//! repeated action leaves behind in the school's records.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use chrono::{Datelike, Duration, NaiveDate, TimeZone, Utc};
use common::AttendanceSite;
use seed::ids;
use seed::students::ids as st;
use serde_json::json;
use uuid::Uuid;

/// The text between the first `start` and the next `end` after it.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let rest = &text[from..];
    Some(&rest[..rest.find(end)?])
}

/// The tabs of the daily operations bar: each address and whether it is the current one. The bar is
/// the `tabs` container whichever markup its macro uses.
fn tabs(body: &str) -> Vec<(String, bool)> {
    let Some(start) = body.find(r#"class="tabs""#) else { return Vec::new() };
    let bar = &body[start..];
    let end = ["</nav>", "</div>"].iter().filter_map(|close| bar.find(close)).min().unwrap_or(bar.len());
    bar[..end]
        .split(r#"<a class="tab""#)
        .skip(1)
        .map(|tab| (between(tab, r#"href=""#, "\"").unwrap().to_string(), tab.contains(r#"data-selected="true""#)))
        .collect()
}

/// A form post as a browser sends it from one of the site's own pages.
async fn post(site: &AttendanceSite, who: Who, path: &str, body: &str) -> common::HttpReply {
    site.web_with(who, Method::POST, path, &[("sec-fetch-site", "same-origin")], Some(body)).await
}

fn next_sunday(from: NaiveDate) -> NaiveDate {
    let mut d = from + Duration::days(1);
    while d.weekday() != chrono::Weekday::Sun {
        d += Duration::days(1);
    }
    d
}

/// Algiers local time as the instant the API takes (Algiers is UTC+1 all year).
fn algiers_utc(d: NaiveDate, h: u32, m: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(d.year(), d.month(), d.day(), h, m, 0).single().unwrap() - Duration::hours(1)
}

async fn school_today(site: &AttendanceSite) -> NaiveDate {
    site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0)
}

/// Amina reports 07:30 to 11:00 on `day`; returns the absence, not yet confirmed.
async fn report(site: &AttendanceSite, day: NaiveDate) -> Uuid {
    let reported = site
        .api(
            Who::Amina,
            Method::POST,
            "/absences",
            Some(json!({"starts_at": algiers_utc(day, 7, 30).to_rfc3339(), "ends_at": algiers_utc(day, 11, 0).to_rfc3339()})),
        )
        .await;
    assert_eq!(reported.status, StatusCode::CREATED, "{}", reported.body);
    reported.json()["id"].as_str().unwrap().parse().unwrap()
}

async fn count(site: &AttendanceSite, sql: &str, params: &[&(dyn db::tokio_postgres::types::ToSql + Sync)]) -> i64 {
    site.db.owner.query_one(sql, params).await.unwrap().get(0)
}

// ---------------------------------------------------------------------------------------------
// FR-003: the daily operations tabs

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_daily_operations_tab_opens_for_the_office_and_the_cover_coordinator() {
    // FR-003: Today and Sessions open from the daily operations pages. The coordinator keeps
    // the two tabs that are hers. 013 FR-048 puts attendance settings in School Settings.
    let Some(site) = AttendanceSite::start().await else { return };
    let pages = [
        "cover",
        "registers/outstanding",
        "attendance/absent",
        "absences",
        "registers/release",
    ];
    for (who, role) in [(Who::Director, "director"), (Who::DeskAdmin, "administrator")] {
        for page in pages {
            let url = format!("/s/sidr/{role}/{page}");
            let reply = site.web(who, Method::GET, &url, None).await;
            assert_eq!(reply.status, StatusCode::OK, "{role}: {url}");
            let bar = tabs(&reply.body);
            let hrefs: Vec<&str> = bar.iter().map(|(href, _)| href.as_str()).collect();
            assert!(!hrefs.iter().any(|href| href.contains("/admin/")), "{role}: {url} has tabs outside Today: {hrefs:?}");
            for wanted in ["office/today", "office/sessions"] {
                assert!(hrefs.contains(&format!("/s/sidr/{role}/{wanted}").as_str()), "{role}: {url} lacks {wanted} in {hrefs:?}");
            }
            let current: Vec<&str> = bar.iter().filter(|(_, selected)| *selected).map(|(href, _)| href.as_str()).collect();
            assert_eq!(current.len(), 1, "{role}: {url} marks one tab: {current:?}");
            assert!(current[0].ends_with(page), "{role}: {url} marks {current:?}");
            for href in hrefs {
                let tab = site.web(who, Method::GET, href, None).await;
                assert_eq!(tab.status, StatusCode::OK, "{role}: {url} offers {href}");
            }
        }
    }

    for (page, current) in [("cover", "/s/sidr/teacher/cover"), ("cover/absences", "/s/sidr/teacher/cover/absences")] {
        let reply = site.web(Who::Coordinator, Method::GET, &format!("/s/sidr/teacher/{page}"), None).await;
        assert_eq!(reply.status, StatusCode::OK, "coordinator: {page}");
        let bar = tabs(&reply.body);
        let hrefs: Vec<&str> = bar.iter().map(|(href, _)| href.as_str()).collect();
        assert_eq!(hrefs, ["/s/sidr/teacher/cover", "/s/sidr/teacher/cover/absences"], "nothing else of the office");
        assert_eq!(bar.iter().filter(|(_, selected)| *selected).map(|(href, _)| href.as_str()).collect::<Vec<_>>(), [current]);
        for href in hrefs {
            assert_eq!(site.web(Who::Coordinator, Method::GET, href, None).await.status, StatusCode::OK, "coordinator: {href}");
        }
    }
    // A teacher who is not the coordinator is refused the desk, as before.
    assert_eq!(site.web(Who::Amina, Method::GET, "/s/sidr/teacher/cover", None).await.status, StatusCode::FORBIDDEN);
}

// ---------------------------------------------------------------------------------------------
// 013 FR-048: the attendance settings tab stays in School Settings.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_settings_tabs_stay_in_school_settings() {
    let Some(site) = AttendanceSite::start().await else { return };
    let root = "/s/sidr/director";
    let paths = ["admin/settings", "admin/campuses", "admin/attendance-settings", "admin/settings/tuition"];
    let expected = paths.map(|path| format!("{root}/{path}"));
    for active in &expected {
        let reply = site.web(Who::Director, Method::GET, active, None).await;
        assert_eq!(reply.status, StatusCode::OK, "{active}");
        let bar = tabs(&reply.body);
        let destinations = bar.iter().map(|(href, _)| href).collect::<Vec<_>>();
        assert_eq!(destinations, expected.iter().collect::<Vec<_>>(), "{active}");
        assert_eq!(bar.iter().filter(|(_, selected)| *selected).map(|(href, _)| href).collect::<Vec<_>>(), [active]);
    }

    let desk = site.web(Who::DeskAdmin, Method::GET, "/s/sidr/administrator/admin/attendance-settings", None).await;
    assert_eq!(desk.status, StatusCode::OK);
    assert!(tabs(&desk.body).is_empty(), "the desk administrator has only one settings page");
}

// FR-013 and FR-035 (the teacher's greeting): finding the absence form without being sent an address

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_finds_report_my_absence_on_home_and_my_absences_from_the_week() {
    let Some(site) = AttendanceSite::start().await else { return };
    for who in [Who::Amina, Who::Busy] {
        let home = site.web(who, Method::GET, "/s/sidr/teacher/", None).await;
        assert_eq!(home.status, StatusCode::OK);
        assert!(home.body.contains(r#"href="/s/sidr/teacher/absences/new""#), "{who:?}: the home links to the form");
        assert!(home.body.contains(r#"<span class="btn-label">الإبلاغ عن غيابي</span>"#), "{who:?}: with its own words");

        let week = site.web(who, Method::GET, "/s/sidr/teacher/schedule", None).await;
        assert_eq!(week.status, StatusCode::OK);
        assert!(week.body.contains(r#"href="/s/sidr/teacher/absences""#), "{who:?}: the week links to the reports");
        assert!(week.body.contains("<span>غياباتي</span>"), "{who:?}: with a visible label, not only an icon");

        let mine = site.web(who, Method::GET, "/s/sidr/teacher/absences", None).await;
        assert_eq!(mine.status, StatusCode::OK);
        assert!(mine.body.contains("<span>الإبلاغ عن غياب</span>"), "{who:?}: its add action says what it does");
        // Neither shortcut leads to a refusal.
        assert_eq!(site.web(who, Method::GET, "/s/sidr/teacher/absences/new", None).await.status, StatusCode::OK);
    }
    // The office's homes are unchanged: no teacher shortcut on them.
    let director = site.web(Who::Director, Method::GET, "/s/sidr/director/", None).await;
    assert!(!director.body.contains(r#"href="/s/sidr/teacher/absences/new""#));

    // FR-035: the greeting uses the whole display name, never its first word.
    let home = site.web(Who::Amina, Method::GET, "/s/sidr/teacher/", None).await;
    let greeting = between(&home.body, r#"<h1 class="page-title t-display">"#, "</h1>").unwrap();
    assert!(greeting.contains("أمينة بوزيد"), "{greeting}");
}

// ---------------------------------------------------------------------------------------------
// FR-015: a shortcut is offered only to someone its destination admits

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shortcuts_to_people_and_school_settings_follow_the_destination_permission() {
    let Some(site) = AttendanceSite::start().await else { return };
    let settings = "/s/sidr/administrator/admin/attendance-settings";
    let guardian = format!("/s/sidr/administrator/guardians/{}", st::GUARDIAN_FATIMA);

    // The desk administrator holds contact_visibility, not manage_roles.
    let page = site.web(Who::DeskAdmin, Method::GET, settings, None).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains(r#"href="/s/sidr/administrator/admin/settings""#), "no link to a page that refuses");
    assert!(page.body.contains("اطلب من المدير تغييره"), "it says who can do it");
    let record = site.web(Who::DeskAdmin, Method::GET, &guardian, None).await;
    assert_eq!(record.status, StatusCode::OK);
    assert!(!record.body.contains("/administrator/admin/people"), "no link to the People list");
    assert!(record.body.contains(r#"data-testid="guardian-invite-ask""#));
    // The refusals themselves stay for a direct visit.
    for destination in ["admin/settings", "admin/people"] {
        let direct = site.web(Who::DeskAdmin, Method::GET, &format!("/s/sidr/administrator/{destination}"), None).await;
        assert_eq!(direct.status, StatusCode::FORBIDDEN, "{destination} still refuses a direct visit");
    }

    // With the permission the same pages offer both, and both open.
    site.db
        .owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
             VALUES (app.uuid_v7(), $1, $2, 'manage_roles'::text::permission, $3, 'test')",
            &[&ids::SIDR, &Who::DeskAdmin.membership(), &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let page = site.web(Who::DeskAdmin, Method::GET, settings, None).await;
    assert!(page.body.contains(r#"href="/s/sidr/administrator/admin/settings""#));
    let record = site.web(Who::DeskAdmin, Method::GET, &guardian, None).await;
    assert!(record.body.contains(r#"href="/s/sidr/administrator/admin/people""#));
    for destination in ["admin/settings", "admin/people"] {
        let direct = site.web(Who::DeskAdmin, Method::GET, &format!("/s/sidr/administrator/{destination}"), None).await;
        assert_eq!(direct.status, StatusCode::OK, "{destination}");
    }
    // The director is offered them from the start.
    let page = site.web(Who::Director, Method::GET, "/s/sidr/director/admin/attendance-settings", None).await;
    assert!(page.body.contains(r#"href="/s/sidr/director/admin/settings""#));
}

// ---------------------------------------------------------------------------------------------
// FR-027: cover options are a page, and a cancellation is confirmed before it is written

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cover_options_are_a_page_and_a_cancellation_is_confirmed_before_it_is_written() {
    let Some(site) = AttendanceSite::start().await else { return };
    let sunday = next_sunday(school_today(&site).await + Duration::days(7));
    let (first, second) = site.seed_amina_sessions(sunday).await;
    let absence = report(&site, sunday).await;
    assert_eq!(
        site.api(Who::Coordinator, Method::POST, &format!("/absences/{absence}/confirm"), None).await.status,
        StatusCode::OK
    );

    // The desk offers a normal link, not a panel to load below the list.
    let desk = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/cover?date={sunday}"), None).await;
    assert_eq!(desk.status, StatusCode::OK);
    assert!(desk.body.contains(&format!(r#"href="/s/sidr/director/cover/sessions/{first}""#)));
    assert!(!desk.body.contains("cover-sheet-body"), "nothing is loaded into a host below the table");

    // The options page: all three decisions stand side by side, naming the class and the time.
    let url = format!("/s/sidr/director/cover/sessions/{first}");
    let page = site.web(Who::Director, Method::GET, &url, None).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("<html"), "a whole page");
    for choice in ["cover-choice-assign", "cover-choice-uncovered", "cover-choice-cancel"] {
        assert!(page.body.contains(&format!(r#"data-testid="{choice}""#)), "{choice}");
    }
    assert!(page.body.contains("الأولى أ") && page.body.contains("08:00-09:00"));
    assert!(page.body.contains(&format!("#desk-{first}")), "the back arrow returns to the session's own row");
    let fragment = site.web_with(Who::Director, Method::GET, &url, &[("hx-request", "true")], None).await;
    assert!(fragment.body.contains("<html"), "an htmx request gets the page too, never a fragment");
    // The absence's own decide link goes straight to the session.
    let detail = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/absences/{absence}"), None).await;
    assert!(detail.body.contains(&format!(r#"href="/s/sidr/director/cover/sessions/{first}""#)));

    let form = |extra: &str| format!("absence_id={absence}&expected_decision_id=&date={sunday}{extra}");
    let decisions = "SELECT count(*) FROM cover_decisions WHERE school_id = $1 AND session_id = $2";

    // Asking to cancel only asks: the class and the time are named and nothing is written.
    let ask = post(&site, Who::Director, &url, &form("&kind=cancelled")).await;
    assert_eq!(ask.status, StatusCode::OK);
    assert!(ask.body.contains(r#"data-testid="cover-cancel-confirm""#));
    assert!(ask.body.contains("الأولى أ") && ask.body.contains("08:00-09:00"), "it names the class and the time");
    assert_eq!(count(&site, decisions, &[&ids::SIDR, &first]).await, 0, "asking writes nothing");

    // Confirming does it, once, and returns to the row.
    let done = post(&site, Who::Director, &url, &form("&kind=cancelled&confirm_cancel=1")).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER);
    let location = done.headers["location"].to_str().unwrap();
    assert_eq!(location, format!("/s/sidr/director/cover?date={sunday}&notice=cover-decided-toast#desk-{first}"));
    let kind: String = site
        .db
        .owner
        .query_one(
            "SELECT kind::text FROM cover_decisions WHERE school_id = $1 AND session_id = $2 AND superseded_at IS NULL",
            &[&ids::SIDR, &first],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(kind, "cancelled");

    // Replacing a decision needs its reason; the refusal stays on the confirmation, which still names the class.
    let current: Uuid = site
        .db
        .owner
        .query_one("SELECT id FROM cover_decisions WHERE school_id = $1 AND session_id = $2 AND superseded_at IS NULL", &[&ids::SIDR, &first])
        .await
        .unwrap()
        .get(0);
    let again = format!("absence_id={absence}&expected_decision_id={current}&date={sunday}&kind=cancelled&confirm_cancel=1");
    let refused = post(&site, Who::Director, &url, &again).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    assert!(refused.body.contains(r#"data-testid="cover-cancel-confirm""#) && refused.body.contains("الأولى أ"));
    assert_eq!(count(&site, decisions, &[&ids::SIDR, &first]).await, 1, "the refusal wrote nothing");

    // The other two decisions need no second step.
    let url2 = format!("/s/sidr/director/cover/sessions/{second}");
    let uncovered = post(&site, Who::Director, &url2, &form("&kind=uncovered&note=no_teacher_is_free")).await;
    assert_eq!(uncovered.status, StatusCode::SEE_OTHER, "{}", uncovered.body);
    assert_eq!(count(&site, decisions, &[&ids::SIDR, &second]).await, 1);
}

// ---------------------------------------------------------------------------------------------
// FR-029: confirming an absence shows its result, and a refusal, on the absence

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn confirming_an_absence_refreshes_its_page_and_a_refusal_is_explained_there() {
    let Some(site) = AttendanceSite::start().await else { return };
    let sunday = next_sunday(school_today(&site).await + Duration::days(7));
    let (first, _) = site.seed_amina_sessions(sunday).await;
    let absence = report(&site, sunday).await;
    let page = format!("/s/sidr/director/absences/{absence}");

    let before = site.web(Who::Director, Method::GET, &page, None).await;
    assert_eq!(before.status, StatusCode::OK);
    assert!(before.body.contains(r#"data-testid="confirm-absence-form""#));
    assert!(!before.body.contains("hx-post"), "a plain form: the whole page answers");
    assert!(!before.body.contains(&format!("/cover/sessions/{first}")), "nothing to decide before it is confirmed");

    let confirmed = post(&site, Who::Director, &format!("{page}/confirm"), "").await;
    assert_eq!(confirmed.status, StatusCode::SEE_OTHER);
    let location = confirmed.headers["location"].to_str().unwrap().to_string();
    assert_eq!(location, format!("{page}?notice=absence-confirmed-toast"));
    let after = site.web(Who::Director, Method::GET, &location, None).await;
    assert_eq!(after.status, StatusCode::OK);
    assert!(after.body.contains("تم تأكيد الغياب"), "the page says what happened");
    assert!(!after.body.contains(r#"data-testid="confirm-absence-form""#), "the confirm button is gone with the old status");
    assert!(after.body.contains(&format!(r#"href="/s/sidr/director/cover/sessions/{first}""#)), "and the decisions are offered");

    // A second confirmation is refused on the absence, saying why, even when htmx sent it.
    for extra in [&[("sec-fetch-site", "same-origin")][..], &[("sec-fetch-site", "same-origin"), ("hx-request", "true")][..]] {
        let again = site.web_with(Who::Director, Method::POST, &format!("{page}/confirm"), extra, Some("")).await;
        assert_eq!(again.status, StatusCode::CONFLICT);
        assert!(again.body.contains("<html") && again.body.contains(r#"data-testid="absence-summary""#), "the whole detail page");
        assert!(again.body.contains("لم يعد من الممكن تأكيد هذا الغياب"), "{}", again.body);
    }
    let confirmed_by: i64 = count(&site, "SELECT count(*) FROM teacher_absences WHERE id = $1 AND status = 'confirmed'", &[&absence]).await;
    assert_eq!(confirmed_by, 1);
}

// ---------------------------------------------------------------------------------------------
// FR-027 and FR-028: the call sheet is a page, and a dial and its outcome are one attempt

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dial_and_its_chosen_outcome_are_one_attempt_on_a_page_that_reads_like_the_student_record() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today = school_today(&site).await;
    let desk = Who::DeskAdmin;
    let sheet = format!("/s/sidr/administrator/students/{}/contact", st::STUDENT_AMINE);
    let log = format!("{sheet}-attempts");
    let fatima = st::GUARDIAN_FATIMA;
    let attempts = "SELECT count(*) FROM family_contact_attempts WHERE school_id = $1 AND student_id = $2 AND guardian_id = $3";

    // The absent list opens the sheet with a normal link and loads nothing into itself.
    let list = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/attendance/absent?date={today}"), None).await;
    assert_eq!(list.status, StatusCode::OK);
    assert!(!list.body.contains("call-sheet-host") && !list.body.contains("/js/contact.js"));

    // The sheet speaks like the student record's: words for the relationship, the national form of the number.
    let page = site.web(desk, Method::GET, &sheet, None).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(r#"src="/js/contact.js""#));
    let row_of = |body: &str, guardian: Uuid| -> String {
        let start = body.find(&format!(r#"id="guardian-{guardian}""#)).expect("the guardian's row");
        let rest = &body[start..];
        rest[..rest.find("</li>").unwrap()].to_string()
    };
    let row = row_of(&page.body, fatima);
    let who = between(&row, r#"data-testid="call-who">"#, "</div>").unwrap();
    assert!(who.contains('—') && !who.contains('_'), "relationship in words, then the name: {who}");
    let number = between(&row, r#"data-testid="call-number">"#, "</bdi>").unwrap().trim();
    assert!(!number.contains('+') && (number.starts_with('0') || number.starts_with('٠')), "national form: {number}");
    assert!(row.contains("tel:+"), "the dial link keeps the international number");
    // The outcome has no default: the first choice is the empty one, and nothing is selected.
    let select = between(&row, "<select", "</select>").unwrap();
    assert!(select.contains(r#"name="outcome" required"#) && select.contains(r#"<option value="">"#) && !select.contains("selected"), "{select}");
    let dial_id = between(&row, r#"data-client=""#, "\"").unwrap().to_string();
    let form_id = between(&row, r#"name="client_id" value=""#, "\"").unwrap();
    assert_eq!(dial_id, form_id, "the dial and the outcome form refer to one call");

    // The dial is logged (what the page's script does when Call is tapped); it has no outcome.
    let dial = format!("client_id={dial_id}&guardian_id={fatima}&purpose=absence_follow_up");
    for _ in 0..2 {
        assert_eq!(post(&site, desk, &log, &dial).await.status, StatusCode::SEE_OTHER);
    }
    assert_eq!(count(&site, attempts, &[&ids::SIDR, &st::STUDENT_AMINE, &fatima]).await, 1, "a dial logged twice is one attempt");
    let open: Option<String> = site
        .db
        .owner
        .query_one("SELECT outcome::text FROM family_contact_attempts WHERE id = $1", &[&dial_id.parse::<Uuid>().unwrap()])
        .await
        .unwrap()
        .get(0);
    assert_eq!(open, None, "nothing assumes the call connected");

    // Back on the sheet the open call is shown, and its id goes on being the row's.
    let reopened = site.web(desk, Method::GET, &sheet, None).await;
    let row = row_of(&reopened.body, fatima);
    assert!(row.contains(r#"data-testid="call-pending""#), "the open call is shown");
    assert_eq!(between(&row, r#"name="client_id" value=""#, "\"").unwrap(), dial_id);
    assert!(row.contains(r#" open data-testid="call-outcome""#), "the outcome form is open: {row}");

    // The chosen outcome is recorded on that same attempt, by the person who chose it.
    let chosen = format!("{dial}&date={today}&outcome=no_answer&note=second_try_tomorrow");
    let saved = post(&site, desk, &log, &chosen).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER);
    assert_eq!(saved.headers["location"].to_str().unwrap(), format!("{sheet}?notice=contact-saved-toast&date={today}"));
    assert_eq!(count(&site, attempts, &[&ids::SIDR, &st::STUDENT_AMINE, &fatima]).await, 1, "still one attempt");
    let record = site
        .db
        .owner
        .query_one(
            "SELECT outcome::text, started_by, outcome_by, outcome_at IS NOT NULL, note FROM family_contact_attempts WHERE id = $1",
            &[&dial_id.parse::<Uuid>().unwrap()],
        )
        .await
        .unwrap();
    assert_eq!(record.get::<_, String>(0), "no_answer");
    assert_eq!(record.get::<_, Uuid>(1), desk.membership(), "started by the person who dialled");
    assert_eq!(record.get::<_, Uuid>(2), desk.membership(), "concluded by the person who chose the outcome");
    assert!(record.get::<_, bool>(3));
    assert_eq!(record.get::<_, String>(4), "second_try_tomorrow");
    // The same request again is a replay; another outcome cannot overwrite it; a missing one is refused.
    assert_eq!(post(&site, desk, &log, &chosen).await.status, StatusCode::SEE_OTHER);
    let other = format!("{dial}&outcome=reached");
    assert_eq!(post(&site, desk, &log, &other).await.status, StatusCode::CONFLICT);
    let nothing = format!("client_id={}&guardian_id={fatima}&purpose=absence_follow_up&outcome=", new_id());
    assert_eq!(post(&site, desk, &log, &nothing).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    // An attempt's id is that call's only: not another guardian's.
    let karim = format!("client_id={dial_id}&guardian_id={}&purpose=absence_follow_up&outcome=reached", st::GUARDIAN_KARIM);
    assert_eq!(post(&site, desk, &log, &karim).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(count(&site, attempts, &[&ids::SIDR, &st::STUDENT_AMINE, &fatima]).await, 1);
    let audited = count(&site, "SELECT count(*) FROM audit_events WHERE school_id = $1 AND action = 'contact.attempted' AND entity_id = $2", &[&ids::SIDR, &dial_id.parse::<Uuid>().unwrap()]).await;
    assert_eq!(audited, 1, "one attempt, one audit event");

    // A call after that is a new attempt with a new id; the history names the guardian that was called.
    let later = site.web(desk, Method::GET, &sheet, None).await;
    let row = row_of(&later.body, fatima);
    assert_ne!(between(&row, r#"name="client_id" value=""#, "\"").unwrap(), dial_id);
    assert!(!row.contains(r#"data-testid="call-pending""#));
    let name: String = site
        .db
        .owner
        .query_one("SELECT p.name_ar FROM guardians g JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id WHERE g.id = $1", &[&fatima])
        .await
        .unwrap()
        .get(0);
    let history = between(&later.body, r#"data-testid="contact-attempt-row">"#, "</tr>").unwrap();
    assert!(history.contains(&name), "the history says which guardian was called: {history}");
    // A pupil of another school has no sheet here, even for a director who may call guardians there.
    let other_school = site.web(Who::NourDirector, Method::GET, &sheet.replace("/s/sidr/administrator", "/s/nour/director"), None).await;
    assert_eq!(other_school.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_absent_list_links_to_the_call_sheet_page_which_alone_loads_the_call_script() {
    // FR-027: Call is a normal link to a page, and the call script is that page's, not the list's.
    let Some(site) = AttendanceSite::start().await else { return };
    let today = school_today(&site).await;
    let (first, _) = site.seed_amina_sessions(today).await;
    // Amina submits her register: the first pupil absent, the second late, the rest present.
    let register = site.api(Who::Amina, Method::GET, &format!("/sessions/{first}/register"), None).await;
    let roster: Vec<String> = register.json()["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let now = Utc::now().to_rfc3339();
    let ops: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, student)| {
            let mark = ["absent", "late"].get(i).copied().unwrap_or("present");
            json!({"op_id": new_id(), "student_id": student, "mark": mark, "marked_at": now})
        })
        .collect();
    let submitted = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{first}/register/sync"),
            Some(json!({"batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now, "student_ids": roster}})),
        )
        .await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.body);

    let list_url = format!("/s/sidr/director/attendance/absent?date={today}");
    let list = site.web(Who::Director, Method::GET, &list_url, None).await;
    assert_eq!(list.status, StatusCode::OK);
    assert!(!list.body.contains("/js/contact.js") && !list.body.contains("call-sheet-host"), "nothing of the call is on the list");
    let rows: Vec<&str> = list.body.split(r#"<tr id="pupil-"#).skip(1).collect();
    assert_eq!(rows.len(), 2, "the absent and the late pupil");
    let row = rows[0];
    let student = &row[..36];
    let anchor = between(row, "<a class=\"btn\" data-variant=\"primary\" data-size=\"small\" ", ">").unwrap();
    assert!(anchor.contains(&format!(r#"href="/s/sidr/director/students/{student}/contact?date={today}""#)), "{anchor}");
    assert!(!anchor.contains("hx-"), "a plain link, nothing swapped into the list: {anchor}");
    assert!(row.contains("لم يُتَّصل"), "not called yet");

    // Following it is a navigation to the page that carries the script and returns to this pupil's row.
    let sheet = format!("/s/sidr/director/students/{student}/contact?date={today}");
    let page = site.web(Who::Director, Method::GET, &sheet, None).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.body.matches(r#"src="/js/contact.js""#).count(), 1);
    assert!(page.body.contains(&format!(r#"href="{list_url}#pupil-{student}""#)), "the back arrow returns to the row");
    // One dial and its outcome from that page: the list then says so, and there is one attempt.
    let guardian = between(&page.body, r#"data-guardian=""#, "\"").unwrap().to_string();
    let call = between(&page.body, r#"data-client=""#, "\"").unwrap().to_string();
    let dial = format!("client_id={call}&guardian_id={guardian}&purpose=absence_follow_up");
    assert_eq!(post(&site, Who::Director, &format!("/s/sidr/director/students/{student}/contact-attempts"), &dial).await.status, StatusCode::SEE_OTHER);
    let chosen = format!("{dial}&date={today}&outcome=no_answer");
    let saved = post(&site, Who::Director, &format!("/s/sidr/director/students/{student}/contact-attempts"), &chosen).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER);
    let attempts = count(&site, "SELECT count(*) FROM family_contact_attempts WHERE school_id = $1 AND student_id = $2", &[&ids::SIDR, &student.parse::<Uuid>().unwrap()]).await;
    assert_eq!(attempts, 1, "a dial and its outcome count once");
    let list = site.web(Who::Director, Method::GET, &list_url, None).await;
    let row = list.body.split(r#"<tr id="pupil-"#).find(|r| r.starts_with(student)).unwrap();
    assert!(row.contains("اتُّصل: لا رد"), "the list shows the outcome that was chosen: {row}");
}
