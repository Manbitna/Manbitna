//! Announced absences (059): who reports and reads, what the school sees, and every place the reason must not be.
//! The marker reason is `illness`, «مرض».

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use access_tests::seed::ids;
use access_tests::seed::scheduling::groups::ids as groups;
use access_tests::seed::students::ids as people;
use axum::http::{Method, StatusCode};
use chrono::{Days, NaiveDate, Utc};
use common::{AttendanceSite, HttpReply};
use serde_json::{Value, json};
use uuid::Uuid;

const SALMA: Uuid = people::STUDENT_SALMA;
const AMINE: Uuid = people::STUDENT_AMINE;

/// A site where Amina, who also teaches, is Salma's verified mother and the Benali parents are Amine's. The pupils
/// joined their groups a week ago, Salma the one her mother teaches first.
async fn start() -> Option<(AttendanceSite, NaiveDate)> {
    let site = AttendanceSite::start().await?;
    verify(&site, true).await;
    let owner = &site.db.owner;
    owner.execute("UPDATE group_enrolments SET group_id = $2 WHERE student_id = $1", &[&SALMA, &groups::SIDR_FIRST_A]).await.unwrap();
    owner.execute("UPDATE group_enrolments SET starts_on = starts_on - 7", &[]).await.unwrap();
    let today = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    Some((site, today))
}

async fn verify(site: &AttendanceSite, on: bool) {
    let sql = if on {
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' WHERE school_id = $2"
    } else {
        "UPDATE guardian_links SET verified_at = NULL, verified_by = NULL, verification_document = NULL WHERE $1::uuid IS NOT NULL AND school_id = $2"
    };
    site.db.owner.execute(sql, &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR]).await.unwrap();
}

async fn report(site: &AttendanceSite, who: Who, student: Uuid, first: NaiveDate, last: NaiveDate) -> HttpReply {
    let mut body = json!({ "clientId": new_id(), "firstDay": first.to_string(), "lastDay": last.to_string(), "category": "illness" });
    if matches!(who, Who::Director | Who::DeskAdmin) {
        body["channel"] = json!("phone");
    }
    site.api(who, Method::POST, &format!("/children/{student}/absence-notices"), Some(body)).await
}

async fn count(site: &AttendanceSite, sql: &str) -> i64 {
    site.db.owner.query_one(sql, &[]).await.unwrap().get(0)
}

fn code(r: &HttpReply) -> String {
    r.json()["code"].as_str().unwrap_or_default().to_string()
}

/// Nothing in `text` says why the child is absent.
fn no_reason(what: &str, text: &str) {
    for word in ["illness", "مرض", "\"category\""] {
        assert!(!text.contains(word), "{what} holds `{word}`: {text}");
    }
}

/// 041 FR-008: a link the browser fetches on hover is not opened. It is declined as 425, because a 5xx is
/// logged as a failure; the click then opens the alert and marks it read.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_prefetched_notification_link_stays_unread() {
    let Some((site, today)) = start().await else { return };
    report(&site, Who::Fatima, AMINE, today, today).await;
    let unread = async || {
        let list = site.api(Who::Director, Method::GET, "/notifications?filter=unread", None).await.json();
        let items = list["items"].as_array().unwrap();
        items.iter().filter(|e| e["kind"] == "pupil_absence").map(|e| e["id"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let before = unread().await;
    assert_eq!(before.len(), 1);
    let link = format!("/s/sidr/director/notifications/{}/open", before[0]);
    for hint in [("sec-purpose", "prefetch"), ("sec-purpose", "prefetch;prerender"), ("purpose", "prefetch")] {
        let declined = site.web_with(Who::Director, Method::GET, &link, &[hint], None).await;
        assert_eq!(declined.status, StatusCode::TOO_EARLY, "{hint:?}");
        assert_eq!(declined.headers["cache-control"], "no-store", "{hint:?}");
    }
    assert_eq!(unread().await, before);
    assert_eq!(site.web(Who::Director, Method::GET, &link, None).await.status, StatusCode::SEE_OTHER);
    assert!(unread().await.is_empty());
}

/// Sends the first session of `day` with `marks` for the named pupils and present for the others.
async fn submit(site: &AttendanceSite, session: Uuid, marks: &[(Uuid, &str)]) {
    let register = site.api(Who::Amina, Method::GET, &format!("/sessions/{session}/register"), None).await;
    let roster: Vec<String> = register.json()["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let now = Utc::now().to_rfc3339();
    let ops: Vec<Value> = roster
        .iter()
        .map(|s| {
            let mark = marks.iter().find(|(id, _)| id.to_string() == *s).map_or("present", |(_, m)| m);
            json!({ "op_id": new_id(), "student_id": s, "mark": mark, "marked_at": now })
        })
        .collect();
    let body = json!({ "batch_id": new_id(), "ops": ops, "submit": { "submitted_at": now, "student_ids": roster } });
    let sent = site.api(Who::Amina, Method::POST, &format!("/sessions/{session}/register/sync"), Some(body)).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_reports_changes_and_cancels_and_every_version_stays() {
    let Some((site, today)) = start().await else { return };
    let (first, last) = (today + Days::new(2), today + Days::new(4));
    let id = new_id();
    let body = json!({ "clientId": id, "firstDay": first.to_string(), "lastDay": last.to_string(), "category": "illness" });
    let url = format!("/children/{AMINE}/absence-notices");
    let made = site.api(Who::Fatima, Method::POST, &url, Some(body.clone())).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!((made.json()["category"].as_str(), made.json()["state"].as_str()), (Some("illness"), Some("active")));
    // A double tap is one report.
    let again = site.api(Who::Fatima, Method::POST, &url, Some(body)).await;
    assert_eq!((again.status, again.json()["version"].as_i64()), (StatusCode::OK, Some(1)));
    // The id never moves to another child.
    let other = json!({ "clientId": id, "firstDay": first.to_string(), "lastDay": first.to_string(), "category": "travel" });
    let moved = site.api(Who::Fatima, Method::POST, &format!("/children/{}/absence-notices", people::STUDENT_LEILA), Some(other)).await;
    assert_eq!(moved.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The father sees it, is not told whose it is, and is offered it instead of a second one.
    let listed = site.api(Who::Karim, Method::GET, &url, None).await;
    assert_eq!(listed.json()["items"][0]["history"][0]["by"], "guardian");
    assert!(!listed.body.contains("فاطمة"), "FR-018: {}", listed.body);
    let second = report(&site, Who::Karim, AMINE, last, last).await;
    assert_eq!((second.status, code(&second).as_str(), second.json()["notice"]["id"].clone()), (StatusCode::CONFLICT, "absence_overlap", json!(id)));

    // He shortens it; she comes with the version she saw.
    let change = |version: i64, last: NaiveDate| json!({ "version": version, "firstDay": first.to_string(), "lastDay": last.to_string(), "category": "travel" });
    let one = format!("/absence-notices/{id}");
    let shorter = site.api(Who::Karim, Method::PUT, &one, Some(change(1, first))).await;
    assert_eq!((shorter.status, shorter.json()["version"].as_i64()), (StatusCode::OK, Some(2)), "{}", shorter.body);
    let stale = site.api(Who::Fatima, Method::PUT, &one, Some(change(1, last))).await;
    assert_eq!((stale.status, code(&stale).as_str(), stale.json()["notice"]["version"].as_i64()), (StatusCode::CONFLICT, "stale_version", Some(2)));
    let gone = site.api(Who::Fatima, Method::POST, &format!("{one}/cancel"), Some(json!({ "version": 2 }))).await;
    assert_eq!((gone.status, gone.json()["state"].as_str()), (StatusCode::OK, Some("cancelled")));
    let events: Vec<String> = gone.json()["history"].as_array().unwrap().iter().map(|v| v["event"].as_str().unwrap().to_string()).collect();
    assert_eq!(events, ["cancelled", "changed", "reported"], "FR-006");
    // The days are free again.
    assert_eq!(report(&site, Who::Karim, AMINE, first, last).await.status, StatusCode::CREATED);

    // FR-013: each write is audited with the days, never with the reason.
    let rows = site.db.owner.query("SELECT action, changes::text, coalesce(reason, '') FROM audit_events WHERE action LIKE 'pupil_absence.%' ORDER BY occurred_at", &[]).await.unwrap();
    let audited: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    assert_eq!(audited, ["pupil_absence.reported", "pupil_absence.changed", "pupil_absence.cancelled", "pupil_absence.reported"]);
    for r in &rows {
        no_reason("the audit trail", &format!("{} {}", r.get::<_, String>(1), r.get::<_, String>(2)));
        assert!(!r.get::<_, String>(1).contains("travel"));
    }
    assert_eq!(count(&site, "SELECT count(*) FROM attendance_marks").await + count(&site, "SELECT count(*) FROM registers").await, 0, "FR-002");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_started_report_keeps_its_past_days() {
    let Some((site, today)) = start().await else { return };
    let (first, last) = (today - Days::new(2), today + Days::new(3));
    // FR-005: only the office may name a past day.
    let past = report(&site, Who::Fatima, AMINE, first, last).await;
    assert_eq!((past.status, code(&past).as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "absence_past"));
    let made = report(&site, Who::Director, AMINE, first, last).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let one = format!("/absence-notices/{}", made.json()["id"].as_str().unwrap());
    for (first, last, expected) in [(today, last, "absence_past"), (first, today - Days::new(1), "absence_past"), (first, today + Days::new(12), "absence_too_long")] {
        let body = json!({ "version": 1, "firstDay": first.to_string(), "lastDay": last.to_string(), "category": "travel" });
        let refused = site.api(Who::Fatima, Method::PUT, &one, Some(body)).await;
        assert_eq!((refused.status, code(&refused).as_str()), (StatusCode::UNPROCESSABLE_ENTITY, expected));
    }
    let ended = site.api(Who::Fatima, Method::POST, &format!("{one}/cancel"), Some(json!({ "version": 1 }))).await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.body);
    let ended = ended.json();
    assert_eq!((ended["firstDay"].as_str().unwrap(), ended["lastDay"].as_str().unwrap()), (first.to_string().as_str(), (today - Days::new(1)).to_string().as_str()));
    assert_eq!((ended["state"].as_str(), ended["canCancel"].as_bool(), ended["history"][0]["event"].as_str()), (Some("over"), Some(false), Some("cancelled")));
    // It is over: a guardian may do nothing more, the office may withdraw it with a reason (FR-005, FR-006).
    let again = site.api(Who::Fatima, Method::POST, &format!("{one}/cancel"), Some(json!({ "version": 1 }))).await;
    assert_eq!((again.status, again.json()["version"].as_i64()), (StatusCode::OK, Some(2)), "the same tap again is the same cancellation");
    assert_eq!(code(&site.api(Who::Karim, Method::POST, &format!("{one}/cancel"), Some(json!({ "version": 2 }))).await), "absence_past");
    assert_eq!(code(&site.api(Who::Director, Method::POST, &format!("{one}/cancel"), Some(json!({ "version": 2 }))).await), "reason_required");
    let wrong = site.api(Who::Director, Method::POST, &format!("{one}/cancel"), Some(json!({ "version": 2, "reason": "طفل آخر" }))).await;
    assert_eq!((wrong.status, wrong.json()["state"].as_str(), wrong.json()["history"][0]["reason"].as_str()), (StatusCode::OK, Some("cancelled"), Some("طفل آخر")));
    let family = site.api(Who::Fatima, Method::GET, &format!("/children/{AMINE}/absence-notices"), None).await;
    assert!(!family.body.contains("طفل آخر"), "FR-018: the office's words are the office's");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_office_and_verified_guardians_reach_a_report() {
    let Some((site, today)) = start().await else { return };
    let made = report(&site, Who::Fatima, AMINE, today, today).await;
    let one = format!("/absence-notices/{}", made.json()["id"].as_str().unwrap());
    let url = format!("/children/{AMINE}/absence-notices");
    let page = |role: &str| format!("/s/sidr/{role}/child/{AMINE}/absences");
    let change = json!({ "version": 1, "firstDay": today.to_string(), "lastDay": today.to_string(), "category": "travel" });

    for who in [Who::Director, Who::DeskAdmin, Who::Karim] {
        assert_eq!(site.api(who, Method::GET, &url, None).await.status, StatusCode::OK, "{who:?}");
    }
    // A teacher, even of the pupil; a pupil; a guardian of another child; the other school. FR-012, FR-013, SC-004.
    for (who, status) in [
        (Who::Amina, StatusCode::FORBIDDEN),
        (Who::Omar, StatusCode::FORBIDDEN),
        (Who::AminaGuardian, StatusCode::NOT_FOUND),
        (Who::NourDirector, StatusCode::NOT_FOUND),
        (Who::NourYusuf, StatusCode::FORBIDDEN),
    ] {
        for (method, path, body) in [
            (Method::GET, url.clone(), None),
            (Method::POST, url.clone(), Some(json!({ "clientId": new_id(), "firstDay": today.to_string(), "lastDay": today.to_string(), "category": "illness", "channel": "phone" }))),
            (Method::PUT, one.clone(), Some(change.clone())),
            (Method::POST, format!("{one}/cancel"), Some(json!({ "version": 1, "reason": "x" }))),
        ] {
            let r = site.api(who, method.clone(), &path, body).await;
            assert_eq!(r.status, status, "{who:?} {method} {path}: {}", r.body);
            no_reason("a refusal", &r.body);
        }
    }
    let web = site.web(Who::Amina, Method::GET, &page("teacher"), None).await;
    assert_eq!(web.status, StatusCode::FORBIDDEN);

    // The database says the same, whatever the code asks (0138).
    let sql = "SELECT count(*) FROM pupil_absence_notices WHERE student_id = $1";
    let mut app = site.db.app().await;
    for (who, rows) in [(Who::Director, 1_i64), (Who::Fatima, 1), (Who::Amina, 0), (Who::AminaGuardian, 0), (Who::Omar, 0), (Who::NourDirector, 0)] {
        let req = access_tests::attendance::act_as(&site.db, &mut app, who).await;
        assert_eq!(req.tx.query_one(sql, &[&AMINE]).await.unwrap().get::<_, i64>(0), rows, "{who:?}");
        let announced = req.tx.query("SELECT app.announced_absent($1::date, ARRAY[$2::uuid])", &[&today, &AMINE]).await.unwrap().len();
        assert_eq!(announced, usize::from(matches!(who, Who::Director | Who::Amina)), "{who:?}: a yes or no for the school's staff only");
    }

    // The link is asked again at every read.
    let home = "/s/sidr/guardian/";
    assert!(site.web(Who::Karim, Method::GET, home, None).await.body.contains("report-absence"));
    verify(&site, false).await;
    for (method, path, body) in [(Method::GET, url.clone(), None), (Method::PUT, one.clone(), Some(change.clone())), (Method::POST, format!("{one}/cancel"), Some(json!({ "version": 1 })))] {
        let r = site.api(Who::Karim, method, &path, body).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    }
    assert_eq!(report(&site, Who::Karim, AMINE, today + Days::new(9), today + Days::new(9)).await.status, StatusCode::NOT_FOUND);
    assert!(!site.web(Who::Karim, Method::GET, home, None).await.body.contains("report-absence"), "no button without a verified link");
    let child = site.web(Who::Karim, Method::GET, &format!("/s/sidr/guardian/child/{AMINE}"), None).await;
    assert!(child.status == StatusCode::OK && !child.body.contains("child-absences"));
    assert_eq!(site.web(Who::Karim, Method::GET, &page("guardian"), None).await.status, StatusCode::NOT_FOUND);
    verify(&site, true).await;
    site.db.owner.execute("UPDATE guardian_links SET starts_on = $2::date - 5, ends_on = $2::date, ended_reason = 'fin' WHERE guardian_id = $1", &[&people::GUARDIAN_KARIM, &today]).await.unwrap();
    assert_eq!(site.api(Who::Karim, Method::GET, &url, None).await.status, StatusCode::NOT_FOUND, "an ended link");
    assert_eq!(site.api(Who::Director, Method::GET, &url, None).await.json()["items"].as_array().unwrap().len(), 1, "the school's record stays");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_register_says_it_was_announced_and_marks_nothing() {
    let Some((site, today)) = start().await else { return };
    let (session, other) = site.seed_amina_sessions(today).await;
    let url = format!("/sessions/{session}/register");
    let row = async || {
        let r = site.api(Who::Amina, Method::GET, &url, None).await;
        no_reason("the register", &r.body);
        r.json()["roster"].as_array().unwrap().iter().find(|e| e["student_id"] == json!(SALMA)).cloned().unwrap()
    };
    assert_eq!(row().await["announced"], false);
    assert_eq!(report(&site, Who::AminaGuardian, SALMA, today, today).await.status, StatusCode::CREATED);
    let announced = row().await;
    assert_eq!((announced["announced"].as_bool(), announced["mark"].clone()), (Some(true), Value::Null), "FR-007, FR-002");
    let unrelated = site.api(Who::Amina, Method::GET, &format!("/sessions/{other}/register"), None).await;
    assert!(unrelated.json()["roster"].as_array().unwrap().iter().all(|e| e["announced"] == false));

    // The pages: a word on the row, no reason, and the mark the offline script skips.
    for (who, role) in [(Who::Amina, "teacher"), (Who::Director, "director")] {
        let page = site.web(who, Method::GET, &format!("/s/sidr/{role}{url}"), None).await;
        assert_eq!(page.status, StatusCode::OK);
        assert_eq!(page.body.matches("أبلغت الأسرة بالغياب").count(), 1, "{role}");
        assert_eq!(page.body.matches("data-away").count(), 1, "{role}");
        no_reason("a register page", &page.body);
    }

    // FR-008: "mark the rest" leaves her, and the register waits for the teacher's choice.
    let rest = post(&site, Who::Amina, &format!("/s/sidr/teacher{url}/mark-remaining"), "").await;
    assert_eq!(rest.status, StatusCode::SEE_OTHER, "{}", rest.body);
    let r = site.api(Who::Amina, Method::GET, &url, None).await.json();
    let roster = r["roster"].as_array().unwrap();
    assert!(roster.len() > 1 && roster.iter().all(|e| (e["mark"] == "present") != (e["student_id"] == json!(SALMA))), "{r}");
    let ids: Vec<&str> = roster.iter().map(|e| e["student_id"].as_str().unwrap()).collect();
    let now = Utc::now().to_rfc3339();
    let incomplete = site
        .api(Who::Amina, Method::POST, &format!("{url}/sync"), Some(json!({ "batch_id": new_id(), "ops": [], "submit": { "submitted_at": now, "student_ids": ids } })))
        .await;
    assert_eq!((incomplete.status, code(&incomplete).as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "roster_incomplete"));
    let told = incomplete.json()["roster"].as_array().unwrap().iter().find(|e| e["student_id"] == json!(SALMA)).cloned().unwrap();
    assert_eq!(told["announced"], true, "the refusal's roster keeps the flag");
    // Any mark stays allowed.
    submit(&site, session, &[(SALMA, "present")]).await;
    // And a report made afterwards changes no mark.
    let before = count(&site, "SELECT count(*) FROM attendance_marks").await;
    let sum: i64 = count(&site, "SELECT sum(hashtextextended(m::text, 0) % 1000003)::bigint FROM attendance_marks m").await;
    assert_eq!(report(&site, Who::Director, AMINE, today, today).await.status, StatusCode::CREATED);
    assert_eq!((count(&site, "SELECT count(*) FROM attendance_marks").await, count(&site, "SELECT sum(hashtextextended(m::text, 0) % 1000003)::bigint FROM attendance_marks m").await), (before, sum));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_sees_it_in_the_list_the_count_and_on_home() {
    let Some((site, today)) = start().await else { return };
    let (session, _) = site.seed_amina_sessions(today).await;
    let first = site.api(Who::Amina, Method::GET, &format!("/sessions/{session}/register"), None).await.json();
    let mates: Vec<Uuid> = first["roster"].as_array().unwrap().iter().filter_map(|e| e["student_id"].as_str()?.parse().ok()).filter(|id| *id != SALMA).collect();
    let (late, silent) = (mates[0], mates[1]);
    let view = async |name: &str| site.api(Who::Director, Method::GET, &format!("/attendance/absent-pupils?date={today}&view={name}"), None).await;
    let to_call = async || site.api(Who::Director, Method::GET, "/menu/counts", None).await.json()["today"]["absentToCall"].as_i64().unwrap();
    let home = async || site.api(Who::Director, Method::GET, "/home/summary", None).await.json()["announcedAbsences"].clone();
    assert_eq!(home().await, Value::Null, "nothing to say, nothing shown");

    assert_eq!(report(&site, Who::AminaGuardian, SALMA, today, today + Days::new(1)).await.status, StatusCode::CREATED);
    assert_eq!(report(&site, Who::Director, late, today, today).await.status, StatusCode::CREATED);
    // Before any register: the pupil is in the announced view with no mark, and in no list an installed app reads.
    let before = view("announced").await;
    no_reason("the announced view", &before.body);
    let before = before.json();
    assert_eq!((before["items"].clone(), before["total"].as_i64()), (json!([]), Some(2)), "{before}");
    let salma = before["announced"].as_array().unwrap().iter().find(|i| i["student"]["id"] == json!(SALMA)).cloned().unwrap();
    assert!(salma.get("mark").is_none() && salma.get("mark_id").is_none());
    assert_eq!((salma["first_day"].clone(), salma["last_day"].clone()), (json!(today.to_string()), json!((today + Days::new(1)).to_string())));
    assert_eq!(home().await["count"], 2);
    let web = site.web(Who::Director, Method::GET, "/s/sidr/director/", None).await;
    assert!(web.body.contains("غيابات مُبلَّغ عنها اليوم:") && web.body.contains("attendance/absent?view=announced"));
    no_reason("Home", &web.body);

    submit(&site, session, &[(SALMA, "absent"), (late, "late"), (silent, "absent")]).await;
    // FR-009: announced and absent is not to be called; announced and late is; silence is.
    let names = |v: &Value| {
        let mut ids: Vec<Uuid> = v["items"].as_array().unwrap().iter().map(|i| i["student"]["id"].as_str().unwrap().parse().unwrap()).collect();
        ids.sort_unstable();
        ids
    };
    let mut expected = vec![late, silent];
    expected.sort_unstable();
    assert_eq!(names(&view("tocall").await.json()), expected);
    assert_eq!(to_call().await, 2, "the menu follows the list");
    assert!(names(&view("called").await.json()).is_empty(), "nobody was called");
    let all = view("all").await;
    no_reason("the absent list", &all.body);
    let flags: Vec<(bool, bool)> = all.json()["items"].as_array().unwrap().iter().map(|i| (i["student"]["id"] == json!(silent), i["announced"].as_bool().unwrap())).collect();
    assert!(flags.len() == 3 && flags.iter().all(|(silent, announced)| silent != announced));
    let marked = view("announced").await.json();
    assert_eq!(marked["announced"].as_array().unwrap().iter().filter(|i| i["mark_id"].is_string()).count(), 2);

    // The page and its document.
    for name in ["all", "announced"] {
        let page = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/attendance/absent?view={name}"), None).await;
        assert!(page.body.contains("أبلغت الأسرة") || name == "announced", "{name}");
        no_reason("the absent page", &page.body);
        let print = post(&site, Who::Director, "/s/sidr/director/attendance/absent/print", &format!("view={name}&all=1")).await;
        assert!(print.status == StatusCode::OK && print.body.contains("سلمى"), "{name}: {}", print.status);
        no_reason("the printed list", &print.body);
    }

    // A cancelled session counts nowhere; nor does a pupil who left.
    site.db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&late]).await.unwrap();
    assert_eq!(home().await["count"], 1);
    let tomorrow = site.api(Who::Director, Method::GET, &format!("/attendance/absent-pupils?date={}&view=announced", today + Days::new(1)), None).await;
    assert_eq!(tomorrow.json()["total"], 0, "no session that day");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardians_report_tells_the_direction_without_saying_what() {
    let Some((site, today)) = start().await else { return };
    let made = report(&site, Who::Fatima, AMINE, today, today).await;
    let id = made.json()["id"].as_str().unwrap().to_string();
    site.api(Who::Karim, Method::POST, &format!("/absence-notices/{id}/cancel"), Some(json!({ "version": 1 }))).await;
    // The office's own record alerts nobody (FR-011).
    report(&site, Who::Director, AMINE, today, today).await;
    let direction = count(&site, "SELECT count(*) FROM memberships WHERE school_id = (SELECT id FROM schools WHERE slug = 'sidr') AND role IN ('director', 'administrator') AND status = 'active'").await;
    let alerts = site.db.owner.query("SELECT a.event, count(*), bool_and(a.category = 'attendance' AND a.route = 'pupil_absence' AND a.target_id = $1) FROM staff_alerts a JOIN memberships m ON m.id = a.membership_id WHERE m.role IN ('director', 'administrator') GROUP BY a.event ORDER BY a.event", &[&AMINE]).await.unwrap();
    let alerts: Vec<(String, i64, bool)> = alerts.iter().map(|r| (r.get(0), r.get(1), r.get(2))).collect();
    assert_eq!(alerts, [("pupil_absence_cancelled".into(), direction, true), ("pupil_absence_reported".into(), direction, true)]);
    let teacher_alerts = site.db.owner.query("SELECT a.event, count(*), bool_and(a.category = 'attendance' AND a.route IN ('session_cancel', 'student')) FROM staff_alerts a JOIN memberships m ON m.id = a.membership_id WHERE m.role = 'teacher' GROUP BY a.event ORDER BY a.event", &[]).await.unwrap();
    let teacher_alerts: Vec<(String, i64, bool)> = teacher_alerts.iter().map(|r| (r.get(0), r.get(1), r.get(2))).collect();
    assert!(teacher_alerts.iter().all(|(_, n, ok)| *n > 0 && *ok), "{teacher_alerts:?}");
    let center = site.api(Who::Director, Method::GET, "/notifications", None).await;
    no_reason("the notification center", &center.body);
    let entries: Vec<Value> = center.json()["items"].as_array().unwrap().iter().filter(|e| e["kind"] == "pupil_absence").cloned().collect();
    assert_eq!(entries.len(), 2);
    let open = axum::http::Request::post(format!("/api/v1/m/{}/notifications/{}/open", Who::Director.membership(), entries[0]["id"].as_str().unwrap()))
        .header("authorization", format!("Bearer {}", site.token_for(Who::Director).await))
        .header("idempotency-key", new_id().to_string())
        .body(axum::body::Body::empty())
        .unwrap();
    let opened = tower::ServiceExt::oneshot(site.app.clone(), open).await.unwrap();
    let opened: Value = serde_json::from_slice(&axum::body::to_bytes(opened.into_body(), 10_000).await.unwrap()).unwrap();
    assert_eq!(opened["target"], json!({ "screen": "pupil_absences", "recordId": AMINE }), "{opened}");
    // The browser push asks again before it is sent (0139).
    let mut app = site.db.app().await;
    let req = access_tests::attendance::act_as(&site.db, &mut app, Who::Director).await;
    let mine: Uuid = req.tx.query_one("SELECT id FROM staff_alerts LIMIT 1", &[]).await.unwrap().get(0);
    assert_eq!(db::staff_alerts::linked_staff_web_alert(&req, mine).await.unwrap(), Some(("pupil_absence".into(), AMINE)));
    drop(req);
    site.db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&AMINE]).await.unwrap();
    let req = access_tests::attendance::act_as(&site.db, &mut app, Who::Director).await;
    assert_eq!(db::staff_alerts::linked_staff_web_alert(&req, mine).await.unwrap(), None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_version_is_never_rewritten_and_its_reason_is_erased_after_ninety_days() {
    let Some((site, today)) = start().await else { return };
    // FR-017: over 90 days ago, exactly at the limit, and recent.
    for ago in [91_u64, 90, 1] {
        assert_eq!(report(&site, Who::Director, AMINE, today - Days::new(ago), today - Days::new(ago)).await.status, StatusCode::CREATED);
    }
    let mut app = site.db.app().await;
    for sql in [
        "UPDATE pupil_absence_notices SET cancelled = true",
        "UPDATE pupil_absence_notices SET category = 'travel'",
        "UPDATE pupil_absence_notices SET category = NULL",
        "DELETE FROM pupil_absence_notices",
    ] {
        let req = access_tests::attendance::act_as(&site.db, &mut app, Who::Director).await;
        assert!(req.tx.execute(sql, &[]).await.is_err(), "{sql}");
    }
    let erased = app::pupil_absences::retention(&site.jobs_db(), u64::try_from(Utc::now().timestamp_millis()).unwrap()).await.unwrap();
    assert_eq!(erased, 1);
    let left = site.api(Who::Director, Method::GET, &format!("/children/{AMINE}/absence-notices"), None).await.json();
    let kept: Vec<(bool, String)> = left["items"].as_array().unwrap().iter().map(|i| (i["category"].is_string(), i["firstDay"].as_str().unwrap().to_string())).collect();
    assert_eq!(kept.iter().map(|k| k.0).collect::<Vec<_>>(), [true, true, false], "the days stay: {kept:?}");
    let again = app::pupil_absences::retention(&site.jobs_db(), 0).await;
    assert!(again.is_err() || again.unwrap() == 0);
}

/// Posts a form as the browser does and gives the page it leads to.
async fn post(site: &AttendanceSite, who: Who, path: &str, form: &str) -> HttpReply {
    site.web_with(who, Method::POST, path, &[("sec-fetch-site", "same-origin")], Some(form)).await
}

fn value_of(page: &str, name: &str) -> String {
    let at = format!("name=\"{name}\" value=\"");
    let from = page.find(&at).unwrap_or_else(|| panic!("no field {name}: {page}")) + at.len();
    page[from..][..page[from..].find('"').unwrap()].to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_reports_changes_and_cancels_without_script() {
    let Some((site, today)) = start().await else { return };
    let base = format!("/s/sidr/guardian/child/{AMINE}/absences");
    let home = site.web(Who::Karim, Method::GET, "/s/sidr/guardian/", None).await;
    assert!(home.body.contains(&format!("child/{AMINE}/absences?new=1")), "SC-001: Home opens the form for the child");
    let form = site.web(Who::Karim, Method::GET, &format!("{base}?new=1"), None).await.body;
    assert!(form.contains("value=\"today\" checked"), "«اليوم» is chosen");
    assert!(form.contains("مرض") && form.contains("وهي التي تقرّر"), "the reasons, and no promise of an excuse");
    let id = value_of(&form, "client_id");

    // Refusals keep the sheet open with what was typed.
    let past = today - Days::new(1);
    let refused = post(&site, Who::Karim, &base, &format!("client_id={id}&day=other&first={past}&last={today}&category=illness")).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains("اختر يوم اليوم أو بعده.") && value_of(&refused.body, "client_id") == id);
    let silent = post(&site, Who::Karim, &base, &format!("client_id={id}&day=today")).await;
    assert!(silent.status == StatusCode::UNPROCESSABLE_ENTITY && silent.body.contains("اختر السبب."));

    let sent = post(&site, Who::Karim, &base, &format!("client_id={id}&day=today&category=illness")).await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
    let to = sent.headers["location"].to_str().unwrap().to_string();
    assert!(!to.contains("illness"), "no address holds the reason: {to}");
    let page = site.web(Who::Karim, Method::GET, &to, None).await.body;
    assert!(page.contains("وصل الإبلاغ إلى المدرسة.") && page.contains("مرض") && page.contains(&format!("?change={id}")));
    let child = site.web(Who::Karim, Method::GET, &format!("/s/sidr/guardian/child/{AMINE}"), None).await.body;
    assert!(child.contains("child-absences") && child.contains(&format!("?cancel={id}")), "story 1: on the child's page");

    // The mother's second report is refused above the list that offers the first (FR-003).
    let other = post(&site, Who::Fatima, &base, &format!("client_id={}&day=today&category=family", new_id())).await;
    assert_eq!(other.status, StatusCode::CONFLICT);
    assert!(other.body.contains("غيّره بدل إضافة آخر") && other.body.contains(&format!("?change={id}")));

    let last = today + Days::new(1);
    let changed = post(&site, Who::Fatima, &format!("{base}/{id}"), &format!("version=1&first={today}&last={last}&category=travel")).await;
    assert_eq!(changed.status, StatusCode::SEE_OTHER, "{}", changed.body);
    let stale = post(&site, Who::Karim, &format!("{base}/{id}/cancel"), "version=1").await;
    assert!(stale.status == StatusCode::CONFLICT && stale.body.contains("هذه حالته الآن"));
    assert_eq!(post(&site, Who::Karim, &format!("{base}/{id}/cancel"), "version=2").await.status, StatusCode::SEE_OTHER);

    // The office records a call, and says why it withdraws one.
    let desk = format!("/s/sidr/director/child/{AMINE}/absences");
    let new = format!("client_id={}&day=other&first={past}&last={past}&category=other", new_id());
    assert_eq!(post(&site, Who::Director, &desk, &new).await.status, StatusCode::UNPROCESSABLE_ENTITY, "how the family told it");
    assert_eq!(post(&site, Who::Director, &desk, &format!("{new}&channel=desk")).await.status, StatusCode::SEE_OTHER);
    let id: Uuid = site.db.owner.query_one("SELECT notice_id FROM pupil_absence_notices WHERE channel = 'desk' AND student_id = $1", &[&AMINE]).await.unwrap().get(0);
    let refused = post(&site, Who::Director, &format!("{desk}/{id}/cancel"), "version=1").await;
    assert!(refused.status == StatusCode::UNPROCESSABLE_ENTITY && refused.body.contains("اكتب سبب التغيير أو الإلغاء."));
    assert_eq!(post(&site, Who::Director, &format!("{desk}/{id}/cancel"), "version=1&reason=x").await.status, StatusCode::SEE_OTHER);
}

/// 032 FR-040 keeps what a refused request sent. Every request that can carry the reason or the office's words, from
/// a guardian, the office and the assistant, is logged without them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_refused_request_leaves_the_reason_in_the_log() {
    use app::obs::{Environment, Level, Logger, MemorySink};
    let Some((site, today)) = start().await else { return };
    let made = report(&site, Who::Fatima, AMINE, today, today).await;
    let id = made.json()["id"].as_str().unwrap().to_string();
    let sink = MemorySink::new();
    let log = Logger::new(std::sync::Arc::new(sink.clone()), Level::Debug, Environment::Dev, "abc1234");
    let send = async |who: Who, method: Method, path: String, body: String, bearer: Option<&str>| {
        let kind = if body.starts_with('{') { "application/json" } else { "application/x-www-form-urlencoded" };
        let token = match bearer {
            Some(token) => token.to_string(),
            None => site.token_for(who).await,
        };
        let request = axum::http::Request::builder()
            .method(method)
            .uri(&path)
            .header("content-type", kind)
            .header("content-length", body.len())
            .header("sec-fetch-site", "same-origin")
            .header("authorization", format!("Bearer {token}"))
            .header("cookie", site.web_cookie_for(who).await)
            .extension(log.clone())
            .body(axum::body::Body::from(body))
            .unwrap();
        let answer = tower::ServiceExt::oneshot(site.app.clone(), request).await.unwrap();
        let status = answer.status();
        (status, String::from_utf8_lossy(&axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap()).into_owned())
    };
    let (past, far) = (today - Days::new(3), today + Days::new(90));
    let words = "مرض-office-words";
    let long = words.repeat(30);
    let mut refused = 0;
    for (who, role, extra) in [(Who::Fatima, "guardian", json!({})), (Who::Director, "director", json!({ "reason": long, "channel": "phone" }))] {
        let api = format!("/api/v1/m/{}", who.membership());
        let web = format!("/s/sidr/{role}/child/{AMINE}/absences");
        let with = |mut body: Value, keys: &[&str]| {
            for k in keys {
                if let Some(v) = extra.get(*k) {
                    body[*k] = v.clone();
                }
            }
            body.to_string()
        };
        let days = json!({ "firstDay": far.to_string(), "lastDay": far.to_string(), "category": "illness" });
        let (mut new, mut change) = (days.clone(), days);
        new["clientId"] = json!(new_id());
        change["version"] = json!(1);
        let form = format!("client_id={}&version=1&day=other&first={far}&last={far}&category=illness&channel=phone&reason={long}", new_id());
        let form = if role == "guardian" { form.replace("&channel=phone", "").replace(&format!("&reason={long}"), "") } else { form };
        // A guardian may not write a reason; the office's is too long.
        let cancel = json!({ "version": 1, "reason": long, "category": "illness" }).to_string();
        for (method, path, body) in [
            (Method::POST, format!("{api}/children/{AMINE}/absence-notices"), with(new, &["channel"])),
            (Method::PUT, format!("{api}/absence-notices/{id}"), with(change, &["reason"])),
            (Method::POST, format!("{api}/absence-notices/{id}/cancel"), cancel),
            (Method::POST, web.clone(), form.clone()),
            (Method::POST, format!("{web}/{id}"), form.clone()),
            (Method::POST, format!("{web}/{id}/cancel"), format!("version=1&reason={long}&category=illness")),
        ] {
            let (status, answer) = send(who, method.clone(), path.clone(), body, None).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{method} {path}: {answer}");
            refused += 1;
        }
    }
    assert_eq!(sink.lines().iter().filter(|l| l.contains("\"invalid\"")).count(), refused, "each is still logged");

    // The assistant: a refused call, and one so large that the endpoint itself refuses it.
    let token = json!({ "membership_id": Who::Director.membership(), "label": "Absences", "expires_in_days": 30 }).to_string();
    let (status, token) = send(Who::Director, Method::POST, "/api/v1/auth/mcp-tokens".into(), token, None).await;
    assert_eq!(status, StatusCode::CREATED, "{token}");
    let token: Value = serde_json::from_str(&token).unwrap();
    let call = |pad: usize| {
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "pupil_absence_notice_report", "arguments": {
            "studentId": AMINE, "clientId": new_id(), "firstDay": past.to_string(), "lastDay": far.to_string(), "category": "illness", "channel": "phone", "pad": "x".repeat(pad) } } })
        .to_string()
    };
    let bearer = token["token"].as_str();
    let (status, answer) = send(Who::Director, Method::POST, "/mcp".into(), call(0), bearer).await;
    assert!(status == StatusCode::OK && answer.contains("\"isError\":true"), "{status} {answer}");
    no_reason("the assistant's refusal", &answer);
    let (status, _) = send(Who::Director, Method::POST, "/mcp".into(), call(1_100_000), bearer).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let lines = sink.lines();
    assert_eq!(lines.iter().filter(|l| l.contains("\"invalid\"")).count(), refused + 1, "{lines:?}");
    for line in &lines {
        no_reason("the log", line);
        assert!(!line.contains("category") && !line.contains("office-words"), "{line}");
    }
}
