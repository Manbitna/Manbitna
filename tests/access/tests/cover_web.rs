//! The absent teacher's flow on the web and in the API (004 FR-005, FR-011, FR-041 to FR-043; 038 FR-048), over
//! HTTP against the real router. Fictional data only; skips without `DATABASE_URL_OWNER`.

use access_tests::attendance::Who;
use axum::http::{Method, StatusCode};
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};
use seed::ids;
use seed::scheduling::staff::ids as staff;
use serde_json::json;
use uuid::Uuid;

use crate::common::{AttendanceSite, HttpReply};

/// Algiers local time (UTC+1 all year).
fn at(d: NaiveDate, h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(d.year(), d.month(), d.day(), h, m, 0).single().unwrap() - Duration::hours(1)
}

/// A Sunday at least a week ahead of the school's today.
fn sunday() -> NaiveDate {
    let mut day = (Utc::now() + Duration::hours(1)).date_naive() + Duration::days(8);
    while day.weekday() != chrono::Weekday::Sun {
        day += Duration::days(1);
    }
    day
}

fn millis(h: u32, m: u32) -> u64 {
    u64::try_from(at(sunday(), h, m).timestamp_millis()).unwrap()
}

/// A site whose clock stands at that Sunday's time, with Amina's 08:00 and 10:00 lessons that day.
async fn on_sunday(now_ms: fn() -> u64) -> Option<(AttendanceSite, NaiveDate, Uuid, Uuid)> {
    let site = AttendanceSite::start_with_config(app::Config { now_ms, ..app::Config::default() }).await?;
    // Notices to families go to verified guardians only (002).
    site.db
        .owner
        .execute("UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' WHERE school_id = $2 AND verified_at IS NULL", &[&Who::Director.membership(), &ids::SIDR])
        .await
        .unwrap();
    let (first, second) = site.seed_amina_sessions(sunday()).await;
    Some((site, sunday(), first, second))
}

async fn post(site: &AttendanceSite, who: Who, path: &str, body: &str) -> HttpReply {
    site.web_with(who, Method::POST, path, &[("sec-fetch-site", "same-origin")], Some(body)).await
}

async fn get(site: &AttendanceSite, who: Who, path: &str) -> String {
    let page = site.web(who, Method::GET, path, None).await;
    assert_eq!(page.status, StatusCode::OK, "{path}: {}", page.body);
    page.body
}

fn location(reply: &HttpReply) -> String {
    assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
    reply.headers["location"].to_str().unwrap().to_string()
}

async fn decisions(site: &AttendanceSite, session: Uuid) -> Vec<(String, Option<String>)> {
    site.db
        .owner
        .query("SELECT kind::text, change_reason FROM cover_decisions WHERE session_id = $1 ORDER BY decided_at, id", &[&session])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// The absence the direction enters for the whole of `day`, through the form with nothing typed but the reason.
async fn record(site: &AttendanceSite, day: NaiveDate, late: &str) -> HttpReply {
    let next = day + Duration::days(1);
    let body = format!("staff_id={}&starts_at={day}&starts_at_time=00:00&ends_at={next}&ends_at_time=00:00&reason=&late_reason={late}", staff::STAFF_SIDR_AMINA);
    post(site, Who::Director, "/s/sidr/director/absences/new", &body).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_absence_is_recorded_in_one_action_and_each_decision_comes_back_to_it() {
    let Some((site, day, first, second)) = on_sunday(|| millis(7, 50)).await else { return };

    // FR-041: the action is on the desk, on the list and on the teacher's page.
    let desk = get(&site, Who::Director, "/s/sidr/director/cover").await;
    assert!(desk.contains("/s/sidr/director/absences/new"), "{desk}");
    let person = get(&site, Who::Director, &format!("/s/sidr/director/office/staff/{}", staff::STAFF_SIDR_AMINA)).await;
    assert!(person.contains(&format!("/s/sidr/director/absences/new?staff={}", staff::STAFF_SIDR_AMINA)));

    // Preset to the whole of today, with the teacher chosen.
    let form = get(&site, Who::Director, &format!("/s/sidr/director/absences/new?staff={}", staff::STAFF_SIDR_AMINA)).await;
    let next = day + Duration::days(1);
    assert!(form.contains(&format!(r#"value="{day}""#)) && form.contains(&format!(r#"value="{next}""#)), "{form}");
    assert!(form.contains(&format!(r#"<option value="{}" selected"#, staff::STAFF_SIDR_AMINA)));
    // The shortcut for tomorrow keeps the teacher and writes nothing.
    let body = format!("staff_id={}&starts_at=&ends_at=&day={next}", staff::STAFF_SIDR_AMINA);
    let tomorrow = post(&site, Who::Director, "/s/sidr/director/absences/new", &body).await;
    assert_eq!(tomorrow.status, StatusCode::OK);
    assert!(tomorrow.body.contains(&format!(r#"value="{}""#, next + Duration::days(1))) && tomorrow.body.contains(&format!(r#"<option value="{}" selected"#, staff::STAFF_SIDR_AMINA)));
    // No teacher: the message is on the field.
    let nobody = post(&site, Who::Director, "/s/sidr/director/absences/new", &format!("staff_id=&starts_at={day}&starts_at_time=00:00&ends_at={next}&ends_at_time=00:00")).await;
    assert_eq!(nobody.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(nobody.body.contains("staff_id-error") && nobody.body.contains("اختر المعلّم."), "{}", nobody.body);

    // FR-011: at 07:50 no lesson has started, so no late reason; it is confirmed on saving.
    let absence = location(&record(&site, day, "").await);
    let absence = absence.split('?').next().unwrap().to_string();
    let page = get(&site, Who::Director, &absence).await;
    assert!(page.contains("مؤكَّد") && page.contains("اليوم كله"), "FR-043: {page}");
    for session in [first, second] {
        assert!(page.contains(&format!("/cover/sessions/{session}?ret=")), "each lesson has its decision: {page}");
    }

    // A substitute, then back on the same absence.
    let ret = app::forms::url_encode(&absence);
    let options = format!("/s/sidr/director/cover/sessions/{first}?ret={ret}");
    let shown = get(&site, Who::Director, &options).await;
    assert!(!shown.contains(r#"name="change_reason""#), "nothing late, nothing replaced");
    let id = absence.rsplit('/').next().unwrap();
    let decided = post(&site, Who::Director, &options, &format!("absence_id={id}&expected_decision_id=&date={day}&kind=assigned&substitute_staff_id={}", staff::STAFF_SIDR_KHALED)).await;
    assert_eq!(location(&decided), format!("{absence}?notice=cover-decided-toast"));
    // Families are told of a substitute only by hand (FR-010): the row leads to the notice, addressed to the group.
    let page = get(&site, Who::Director, &format!("{absence}?view=decided")).await;
    assert!(page.contains("إشعار أولياء أمور المجموعة") && page.contains("/director/inbox/compose?groups="), "{page}");
    // Without a return, the desk opens on the view that holds the decided row.
    let bare = format!("/s/sidr/director/cover/sessions/{second}");
    let decided = post(&site, Who::Director, &bare, &format!("absence_id={id}&expected_decision_id=&date={day}&kind=uncovered&note=no_teacher_is_free")).await;
    let to = location(&decided);
    assert!(to.contains("view=decided"), "{to}");
    let desk = get(&site, Who::Director, to.split('#').next().unwrap()).await;
    assert!(desk.contains(&format!("/cover/sessions/{second}")), "the result is on the page: {desk}");
    // Everything is decided: the absence shows its decisions.
    let page = get(&site, Who::Director, &absence).await;
    assert!(page.contains(&format!("/cover/sessions/{first}")), "{page}");
}

/// FR-011: a lesson that has started can still be given a substitute or left uncovered, with a dated reason.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_started_lesson_asks_for_the_reason_and_keeps_what_was_typed() {
    let Some((site, day, first, second)) = on_sunday(|| millis(8, 10)).await else { return };

    // The 08:00 lesson has started: the entry is late, and the form says so on the field.
    let refused = record(&site, day, "").await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains("late_reason-error"), "{}", refused.body);
    let absence = location(&record(&site, day, "called_after_eight").await);
    let id: Uuid = absence.split('?').next().unwrap().rsplit('/').next().unwrap().parse().unwrap();

    let options = site.api(Who::Director, Method::GET, &format!("/sessions/{first}/cover-options"), None).await.json();
    assert_eq!((&options["late"], &options["change_reason_required"], &options["can_cancel"]), (&json!(true), &json!(true), &json!(true)), "{options}");
    assert_eq!(options["absence"], json!({ "id": id, "status": "confirmed" }));
    let later = site.api(Who::Coordinator, Method::GET, &format!("/sessions/{second}/cover-options"), None).await.json();
    assert_eq!((&later["late"], &later["change_reason_required"], &later["can_cancel"]), (&json!(false), &json!(false), &json!(false)), "{later}");

    let url = format!("/s/sidr/director/cover/sessions/{first}");
    let page = get(&site, Who::Director, &url).await;
    assert!(page.contains(r#"name="change_reason""#) && page.contains("سبب القرار المتأخر"), "{page}");
    let body = format!("absence_id={id}&expected_decision_id=&date={day}&kind=assigned&substitute_staff_id={}&note=kept_note", staff::STAFF_SIDR_KHALED);
    let refused = post(&site, Who::Director, &url, &body).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains(&format!(r#"value="{}" checked"#, staff::STAFF_SIDR_KHALED)) && refused.body.contains("kept_note"), "{}", refused.body);
    assert!(decisions(&site, first).await.is_empty());
    location(&post(&site, Who::Director, &url, &format!("{body}&change_reason=phoned_late")).await);
    assert_eq!(decisions(&site, first).await, [("assigned".to_string(), Some("phoned_late".to_string()))]);
}

/// FR-042 and 038 FR-048: a teacher's own report is confirmed before any decision, and a coordinator outside the
/// direction cannot cancel on any channel.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unconfirmed_absence_is_confirmed_first_and_a_coordinator_cannot_cancel() {
    let Some((site, day, first, _)) = on_sunday(|| millis(7, 0)).await else { return };
    let reported = site
        .api(Who::Amina, Method::POST, "/absences", Some(json!({ "starts_at": at(day, 7, 30).to_rfc3339(), "ends_at": at(day, 11, 0).to_rfc3339() })))
        .await;
    assert_eq!(reported.status, StatusCode::CREATED, "{}", reported.body);
    assert_eq!(reported.json()["status"], "reported", "her own report still waits for the office");
    let id = reported.json()["id"].as_str().unwrap().to_string();

    let url = format!("/s/sidr/teacher/cover/sessions/{first}");
    let page = get(&site, Who::Coordinator, &url).await;
    assert!(page.contains("هذا الغياب لم يُؤكَّد بعد.") && !page.contains("cover-decide-form"), "{page}");
    let action = page.split(r#"data-testid="cover-confirm-absence""#).next().unwrap().rsplit(r#"action=""#).next().unwrap().split('"').next().unwrap().replace("&amp;", "&");
    let back = location(&post(&site, Who::Coordinator, &action, "").await);
    assert!(back.starts_with(&url), "{back}");
    let page = get(&site, Who::Coordinator, &back).await;
    assert!(page.contains("cover-decide-form") && !page.contains("btn-cancel"), "{page}");

    let web = post(&site, Who::Coordinator, &url, &format!("absence_id={id}&expected_decision_id=&kind=cancelled&note=x")).await;
    assert_eq!(web.status, StatusCode::FORBIDDEN);
    let api = site
        .api(Who::Coordinator, Method::PUT, &format!("/sessions/{first}/cover"), Some(json!({ "absence_id": id, "expected_decision_id": null, "kind": "cancelled" })))
        .await;
    assert_eq!((api.status, api.json()["code"].as_str().unwrap()), (StatusCode::FORBIDDEN, "session_cancel_forbidden"), "{}", api.body);
    assert!(decisions(&site, first).await.is_empty());
    let status: String = site.db.owner.query_one("SELECT status::text FROM sessions WHERE id = $1 AND school_id = $2", &[&first, &ids::SIDR]).await.unwrap().get(0);
    assert_eq!(status, "scheduled");
}

/// The value of a hidden or text field of a page.
fn value(page: &str, name: &str) -> String {
    let (_, rest) = page.split_once(&format!(r#"name="{name}" value=""#)).unwrap_or_else(|| panic!("no field {name}"));
    rest.split('"').next().unwrap().replace("&#34;", "\"").replace("&quot;", "\"")
}

/// Delivers the waiting change notices through the queue consumer, twice, as a queue may; returns the bodies.
async fn deliver_changes(site: &AttendanceSite) -> Vec<String> {
    let rows = site.db.owner.query("SELECT id FROM attendance_outbox WHERE kind = 'session_change.notify' AND processed_at IS NULL", &[]).await.unwrap();
    let outbox_ids: Vec<Uuid> = rows.iter().map(|r| r.get(0)).collect();
    if outbox_ids.is_empty() {
        return Vec::new();
    }
    let message = app::jobs::EventsMessage { school_id: ids::SIDR, outbox_ids };
    let now = u64::try_from(Utc::now().timestamp_millis()).unwrap();
    let sent = app::inbox::attendance::project(&site.jobs_db(), &message, now).await.expect("projection").len();
    assert_eq!(app::inbox::attendance::project(&site.jobs_db(), &message, now).await.expect("replay").len(), 0, "a replay sends nothing");
    let rows = site
        .db
        .owner
        .query(
            "SELECT v.body, (SELECT count(*) FROM inbox_recipients r WHERE r.notice_id = n.id AND r.addressed_role = 'guardian') \
               FROM inbox_notices n JOIN inbox_notice_revisions v ON v.notice_id = n.id ORDER BY n.id DESC LIMIT $1",
            &[&i64::try_from(sent).unwrap()],
        )
        .await
        .unwrap();
    assert!(rows.iter().all(|r| r.get::<_, i64>(1) > 0), "each notice reaches guardians");
    rows.iter().map(|r| r.get(0)).collect()
}

/// The change form as it is now. Its address leads to the week (066), so it is read from the answer to a
/// form filled on a version of the lesson that no longer stands.
async fn dialog(site: &AttendanceSite, session: Uuid, filled: &str) -> String {
    let apply = format!("/s/sidr/director/office/sessions/{session}/apply");
    let reply = post(site, Who::Director, &apply, &format!("seen=&{filled}")).await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);
    reply.body
}

/// 003 FR-024 and FR-025: every changed value is applied together, a change of nothing is refused, both teachers are
/// alerted, and the guardians only when they are to be told.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_applies_every_value_and_reaches_the_people_it_concerns() {
    let Some((site, _, first, _)) = on_sunday(|| millis(7, 0)).await else { return };
    let apply = format!("/s/sidr/director/office/sessions/{first}/apply");
    let page = dialog(&site, first, "notify=1").await;
    assert!(!page.contains(r#"type="radio""#), "no choice of one kind");
    let notify = page.split(r#"name="notify""#).nth(1).expect("the families' tick box").split('>').next().unwrap();
    assert!(notify.contains("checked"), "on by default: {notify}");
    let form = |page: &str, teacher: Uuid, start: &str, end: &str, more: &str| {
        format!("seen={}&room_id=&start_time={start}&end_time={end}&teacher_id={teacher}&reason=secret_reason{more}", app::forms::url_encode(&value(page, "seen")))
    };

    for path in [&apply, &format!("/s/sidr/director/office/sessions/{first}/changes")] {
        let same = post(&site, Who::Director, path, &form(&page, staff::STAFF_SIDR_AMINA, "08:00", "09:00", "&notify=1")).await;
        assert_eq!(same.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        assert!(same.body.contains("لم يتغيّر شيء في هذه الحصة."), "{}", same.body);
    }
    let same = site
        .api(Who::Director, Method::POST, "/session-changes", Some(json!({ "kind": "time", "session_id": first, "start_time": "08:00", "end_time": "09:00", "reason": "no change" })))
        .await;
    assert_eq!(same.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", same.body);

    location(&post(&site, Who::Director, &apply, &form(&page, staff::STAFF_SIDR_KHALED, "08:30", "09:30", "&notify=1")).await);
    let row = site.db.owner.query_one("SELECT teacher_id, to_char(start_time, 'HH24:MI'), status::text FROM sessions WHERE id = $1", &[&first]).await.unwrap();
    assert_eq!((row.get::<_, Uuid>(0), row.get::<_, String>(1), row.get::<_, String>(2)), (staff::STAFF_SIDR_KHALED, "08:30".into(), "changed".into()));
    let alerted = "SELECT count(*) FROM staff_alerts WHERE target_id = $1 AND event = 'session_changed_by_office'";
    let count: i64 = site.db.owner.query_one(alerted, &[&first]).await.unwrap().get(0);
    assert_eq!(count, 2, "the teacher before and the teacher now");
    // 066: the families get one alert for the change, a push and not a message.
    let families = "SELECT count(*) FROM inbox_alert_intents WHERE feature_kind = 'timetable_change' AND category = 'school_notices'";
    let count: i64 = site.db.owner.query_one(families, &[]).await.unwrap().get(0);
    assert_eq!(count, 1);
    assert!(deliver_changes(&site).await.is_empty());

    // Unticked: the teacher only.
    let page = dialog(&site, first, "").await;
    location(&post(&site, Who::Director, &apply, &form(&page, staff::STAFF_SIDR_KHALED, "08:45", "09:45", "")).await);
    let count: i64 = site.db.owner.query_one(alerted, &[&first]).await.unwrap().get(0);
    assert_eq!(count, 3);
    let count: i64 = site.db.owner.query_one(families, &[]).await.unwrap().get(0);
    assert_eq!(count, 1, "unticked");
    assert!(deliver_changes(&site).await.is_empty());
}

/// 003 FR-024: an archived room that nobody touched stays, and FR-025: a holiday is one notice.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_archived_room_stays_on_the_lesson_and_a_holiday_is_told_once() {
    let Some((site, day, first, _)) = on_sunday(|| millis(7, 0)).await else { return };
    let room = access_tests::new_id();
    site.db.owner.execute("INSERT INTO rooms (id, school_id, name, archived_at) VALUES ($1, $2, 'قاعة قديمة', now())", &[&room, &ids::SIDR]).await.unwrap();
    site.db.owner.execute("UPDATE sessions SET room_id = $2 WHERE id = $1", &[&first, &room]).await.unwrap();
    let page = dialog(&site, first, &format!("room_id={room}")).await;
    assert!(page.contains(&format!(r#"<option value="{room}" selected>قاعة قديمة (مؤرشفة)</option>"#)), "{page}");
    let body = format!(
        "seen={}&room_id={room}&start_time=08:15&end_time=09:15&teacher_id={}&reason=later_start",
        app::forms::url_encode(&value(&page, "seen")),
        staff::STAFF_SIDR_AMINA
    );
    location(&post(&site, Who::Director, &format!("/s/sidr/director/office/sessions/{first}/apply"), &body).await);
    let kept: Option<Uuid> = site.db.owner.query_one("SELECT room_id FROM sessions WHERE id = $1", &[&first]).await.unwrap().get(0);
    assert_eq!(kept, Some(room));

    let holiday = site
        .api(Who::Director, Method::POST, "/calendar-exceptions", Some(json!({ "kind": "holiday", "label": "عطلة الربيع", "starts_on": day.to_string(), "ends_on": (day + Duration::days(2)).to_string() })))
        .await;
    assert_eq!(holiday.status, StatusCode::CREATED, "{}", holiday.body);
    let id = holiday.json()["id"].as_str().unwrap().to_string();
    let done = site.api(Who::Director, Method::POST, "/changes/publish", Some(json!({ "calendar_exception_ids": [id] }))).await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    let told = deliver_changes(&site).await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("عطلة الربيع"), "{}", told[0]);
    let amina: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM staff_alerts WHERE membership_id = $1 AND event = 'session_changed_by_office'", &[&Who::Amina.membership()])
        .await
        .unwrap()
        .get(0);
    assert_eq!(amina, 2, "one for the change of time, one for the whole holiday");
}

/// 005 FR-028: the notice of a reported absence opens the desk on its day, for who may open it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_notice_of_an_absence_opens_the_desk_on_its_day() {
    let Some((site, day, _, _)) = on_sunday(|| millis(7, 0)).await else { return };
    let reported = site
        .api(Who::Amina, Method::POST, "/absences", Some(json!({ "starts_at": at(day, 0, 0).to_rfc3339(), "ends_at": at(day, 24 - 1, 0).to_rfc3339() })))
        .await;
    assert_eq!(reported.status, StatusCode::CREATED, "{}", reported.body);
    let outbox_ids: Vec<Uuid> = site.db.owner.query("SELECT id FROM attendance_outbox WHERE kind = 'absence.reported'", &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
    let message = app::jobs::EventsMessage { school_id: ids::SIDR, outbox_ids };
    app::inbox::attendance::project(&site.jobs_db(), &message, u64::try_from(Utc::now().timestamp_millis()).unwrap()).await.expect("projection");
    let notice: Uuid = site
        .db
        .owner
        .query_one("SELECT n.id FROM inbox_notices n JOIN attendance_outbox o ON o.id = n.attendance_event_id WHERE o.kind = 'absence.reported'", &[])
        .await
        .unwrap()
        .get(0);
    let path = format!("/inbox/notices/{notice}");
    let plain = site.api(Who::Director, Method::GET, &path, None).await.json();
    assert!(plain.get("action").is_none(), "an installed app gets no key it does not know");
    let asked = site.api(Who::Director, Method::GET, &format!("{path}?actions=1"), None).await.json();
    assert_eq!(asked["action"], json!({ "route": "cover_desk", "date": day.to_string() }), "{asked}");
    let page = get(&site, Who::Director, &format!("/s/sidr/director{path}")).await;
    assert!(page.contains(&format!(r#"href="/s/sidr/director/cover?date={day}""#)) && page.contains("فتح مكتب التعويض"), "{page}");
}

/// 003 FR-026, FR-027: what a departed teacher and an archived room leave is counted, linked and marked, and a group is
/// assigned from the teacher's page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_departed_teacher_and_a_used_room_lead_to_their_lessons() {
    let Some((site, day, first, _)) = on_sunday(|| millis(7, 0)).await else { return };
    let office = "/s/sidr/director/office";
    let today: NaiveDate = site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);

    let khaled = format!("{office}/staff/{}", staff::STAFF_SIDR_KHALED);
    let page = get(&site, Who::Director, &format!("{khaled}?tab=groups")).await;
    assert!(page.contains("تكليف بمجموعة") && page.contains(r#"data-testid="staff-end""#), "{page}");
    let group = seed::scheduling::groups::ids::SIDR_SECOND_B;
    let to = location(&post(&site, Who::Director, &format!("{khaled}/groups"), &format!("assign_group_id={group}&assign_starts_on={today}")).await);
    assert!(to.contains("notice=assigned"), "{to}");
    let assigned: i64 =
        site.db.owner.query_one("SELECT count(*) FROM teaching_assignments WHERE staff_id = $1 AND group_id = $2", &[&staff::STAFF_SIDR_KHALED, &group]).await.unwrap().get(0);
    assert_eq!(assigned, 1);
    let refused = post(&site, Who::Director, &format!("{khaled}/groups"), &format!("assign_group_id=&assign_starts_on={today}")).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Pickers: teachers first, the others under their own heading.
    let form = get(&site, Who::Director, "/s/sidr/director/absences/new").await;
    let (teachers, others) = form.split_once(r#"<optgroup label="موظفون آخرون">"#).expect("a heading for the other employees");
    assert!(teachers.contains(&staff::STAFF_SIDR_AMINA.to_string()) && !others.contains(&staff::STAFF_SIDR_AMINA.to_string()));

    let amina = format!("{office}/staff/{}", staff::STAFF_SIDR_AMINA);
    location(&post(&site, Who::Director, &format!("{amina}/end"), &format!("end_ends_on={today}&end_reason=moved_away")).await);
    let page = get(&site, Who::Director, &amina).await;
    let tomorrow = today + Duration::days(1);
    assert!(page.contains(&format!("{office}/today?view=noteacher&amp;teacher={}&amp;from={tomorrow}", staff::STAFF_SIDR_AMINA)) || page.contains(&format!("{office}/today?view=noteacher&#38;teacher={}&#38;from={tomorrow}", staff::STAFF_SIDR_AMINA)), "{page}");
    let list = get(&site, Who::Director, &format!("{office}/today?view=noteacher&teacher={}&from={tomorrow}&from_to={}", staff::STAFF_SIDR_AMINA, today + Duration::days(30))).await;
    assert!(list.contains(&first.to_string()), "{list}");
    let week = get(&site, Who::Director, &format!("{amina}/timetable?week={day}")).await;
    assert!(week.contains("غادر المعلّم"), "{week}");

    let room = access_tests::new_id();
    site.db.owner.execute("INSERT INTO rooms (id, school_id, campus_id, name) VALUES ($1, $2, $3, 'قاعة الاختبار')", &[&room, &ids::SIDR, &ids::CAMPUS_SIDR]).await.unwrap();
    site.db.owner.execute("UPDATE sessions SET room_id = $2 WHERE id = $1", &[&first, &room]).await.unwrap();
    let rooms = site.api(Who::Director, Method::GET, "/rooms", None).await.json();
    let mine = rooms.as_array().unwrap().iter().find(|r| r["id"] == room.to_string()).unwrap();
    assert_eq!(mine["future_sessions"], 1);
    let page = get(&site, Who::Director, &format!("{office}/calendar?tab=rooms")).await;
    assert!(page.contains(&format!("today?room={room}")) && page.contains("تبقى فيها حتى تُغيَّر"), "{page}");
    let nowhere = site.api(Who::Director, Method::POST, "/rooms", Some(json!({ "name": "غرفة ١" }))).await;
    assert_eq!(nowhere.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", nowhere.body);
}

/// 003 FR-014: a saved holiday is published from its banner, drafts come ticked, none ticked says so; an empty week
/// leads the office to where a lesson is added; and no list shows a raw key.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn drafts_and_empty_weeks_lead_to_the_next_step() {
    let Some((site, day, _, _)) = on_sunday(|| millis(7, 0)).await else { return };
    let office = "/s/sidr/director/office";
    let body = format!("exception-new_kind=holiday&exception-new_label=spring&exception-new_starts_on={day}&exception-new_ends_on={day}&exception-new_programme_id=");
    let saved = location(&post(&site, Who::Director, &format!("{office}/calendar/exceptions"), &body).await);
    let page = get(&site, Who::Director, &saved).await;
    let link = format!("{office}/changes/preview?calendar_exception_ids=");
    assert!(page.contains(&link), "{page}");
    let id = page.split(&link).nth(1).unwrap().split('"').next().unwrap();
    let preview = get(&site, Who::Director, &format!("{link}{id}")).await;
    assert!(preview.contains(r#"name="notify""#) && preview.contains("changes/publish"));
    let drafts = get(&site, Who::Director, &format!("{office}/changes")).await;
    let tick = drafts.split(r#"name="calendar_exception_ids""#).nth(1).unwrap().split('>').next().unwrap();
    assert!(tick.contains("checked"), "{tick}");
    let none = site.web(Who::Director, Method::GET, &format!("{office}/changes/preview"), None).await;
    assert_eq!(none.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(none.body.contains("اختر مسودّة واحدة على الأقل للنشر"), "{}", none.body);

    let far = day + Duration::days(28);
    let week = get(&site, Who::Director, &format!("{office}/groups/{}/timetable?week={far}", seed::scheduling::groups::ids::SIDR_FIRST_A)).await;
    assert!(week.contains("week-add-lesson") && week.contains("office/timetable-lessons/new"), "{week}");
    let versions = get(&site, Who::Director, &format!("{office}/timetables/versions?prepare=1")).await;
    assert!(!versions.contains("ui-col-"), "a raw key");
}
