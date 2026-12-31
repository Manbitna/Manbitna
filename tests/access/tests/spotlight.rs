//! Spotlight (044, SC-004): `GET /spotlight` returns only what the membership may open. Hidden
//! pupils change nothing: no row, no count, no spelling suggestion.

use std::collections::BTreeSet;

use access_tests::attendance::Who;
use access_tests::seed::ids;
use axum::http::{Method, StatusCode};
use serde_json::Value;
use uuid::Uuid;

use crate::common::AttendanceSite;

async fn spotlight(site: &AttendanceSite, who: Who, query: &str) -> Value {
    let reply = site.api(who, Method::GET, &format!("/spotlight?{query}"), None).await;
    assert_eq!(reply.status, StatusCode::OK, "{who:?} {query}: {}", reply.body);
    reply.json()
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| format!("%{b:02X}")).collect()
}

/// Every pupil of a school with the name stored.
async fn pupils(site: &AttendanceSite, school: Uuid) -> Vec<(Uuid, String)> {
    site.db
        .owner
        .query(
            "SELECT s.id, p.name_ar FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = $1 AND s.status = 'enrolled' AND p.name_ar IS NOT NULL ORDER BY s.school_number",
            &[&school],
        )
        .await
        .expect("pupils")
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// The pupils `who` gets for a name, among records and task targets.
async fn seen(site: &AttendanceSite, who: Who, name: &str) -> BTreeSet<String> {
    let answer = spotlight(site, who, &format!("all=true&q={}", encode(name))).await;
    answer["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|r| r["kind"] == "student")
        .map(|r| r["id"].as_str().expect("id").rsplit(':').next().expect("uuid").to_string())
        .collect()
}

#[tokio::test]
async fn results_stop_at_the_memberships_reach() {
    let Some(site) = AttendanceSite::start().await else { return };
    let sidr = pupils(&site, ids::SIDR).await;
    assert!(!sidr.is_empty());

    for (id, name) in &sidr {
        let id = id.to_string();
        assert!(seen(&site, Who::Director, name).await.contains(&id), "the director finds {name}");
        // Another school never sees this pupil.
        assert!(!seen(&site, Who::NourDirector, name).await.contains(&id), "al-nour sees {name}");
    }

    // A guardian and a teacher see fewer pupils than the director, and nothing about the others.
    for who in [Who::AminaGuardian, Who::Morning] {
        let mut hidden = 0;
        for (id, name) in &sidr {
            let answer = spotlight(&site, who, &format!("all=true&q={}", encode(name))).await;
            if !seen(&site, who, name).await.contains(&id.to_string()) {
                hidden += 1;
                let text = answer.to_string();
                assert!(!text.contains(&id.to_string()), "{who:?} learns of {name}");
                assert!(answer["suggestion"].as_str().is_none_or(|s| !s.contains(name.as_str())), "{who:?} is offered {name}");
            }
        }
        assert!(hidden > 0, "{who:?} must not reach the whole school");
    }
}

#[tokio::test]
async fn tasks_follow_the_role() {
    let Some(site) = AttendanceSite::start().await else { return };
    let tasks = |answer: &Value| -> BTreeSet<String> {
        answer["rows"].as_array().expect("rows").iter().filter_map(|r| r["task"].as_str().map(str::to_string)).collect()
    };
    let director = tasks(&spotlight(&site, Who::Director, "all=true").await);
    let teacher = tasks(&spotlight(&site, Who::Morning, "all=true").await);
    let unverified = tasks(&spotlight(&site, Who::AminaGuardian, "all=true").await);
    assert!(!unverified.contains("child-enquiry"), "an unverified link may not write about the child: {unverified:?}");
    site.db.owner.execute("UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' WHERE school_id = $2 AND verified_at IS NULL", &[&seed::ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR]).await.unwrap();
    let guardian = tasks(&spotlight(&site, Who::AminaGuardian, "all=true").await);
    assert!(director.contains("enrol"), "{director:?}");
    assert!(!teacher.contains("enrol") && !teacher.contains("pay"), "{teacher:?}");
    assert!(guardian.iter().all(|t| t.starts_with("child-") || t == "statement"), "{guardian:?}");

    // FR-005: the statement is a payer's; writing to the school is about one's own children; «الحضور» shows once.
    assert!(guardian.contains("statement") && guardian.contains("child-enquiry"), "she pays for her daughter: {guardian:?}");
    let rows = async |who, q: &str| spotlight(&site, who, &format!("all=true&places=1&q={q}")).await["rows"].as_array().unwrap().clone();
    let has = |rows: &[Value], screen: &str| rows.iter().filter(|r| r["target"]["screen"] == screen).count();
    assert_eq!(has(&rows(Who::AminaGuardian, "%D9%83%D8%B4%D9%81").await, "statement"), 1, "«كشف»");
    assert!(rows(Who::AminaGuardian, "%D9%85%D8%B1%D8%A7%D8%B3%D9%84%D8%A9").await.iter().any(|r| r["task"] == "child-enquiry"), "«مراسلة»");
    site.db.owner.execute("UPDATE guardian_links SET is_payer = false", &[]).await.unwrap();
    assert_eq!(has(&rows(Who::AminaGuardian, "%D9%83%D8%B4%D9%81").await, "statement"), 0, "not a payer");
    let attendance = rows(Who::AminaGuardian, "%D8%A7%D9%84%D8%AD%D8%B6%D9%88%D8%B1").await;
    assert!(attendance.iter().any(|r| r["task"] == "child-attendance"), "{attendance:?}");
    assert!(attendance.iter().all(|r| r["id"] != "page:attendance" && !r["title"].as_str().unwrap().contains("ابني")), "{attendance:?}");

    // A record the membership cannot open gives no task list.
    let (other, _) = pupils(&site, ids::SIDR).await.into_iter().next().expect("a pupil");
    let foreign = spotlight(&site, Who::NourDirector, &format!("record=student:{other}")).await;
    assert_eq!(foreign["rows"].as_array().expect("rows").len(), 0);

    let anonymous = site.web(Who::Director, Method::GET, "/api/v1/m/00000000-0000-0000-0000-000000000000/spotlight", None).await;
    assert_ne!(anonymous.status, StatusCode::OK);
}

// ---------------------------------------------------------------------------------------------
// Stage 2 (T024): typed dates, amounts and audiences stay behind the same walls (SC-004), and asking
// writes nothing (SC-006).

/// `GET /spotlight` as any membership of the fixtures, for the roles the cast has no name for.
async fn spotlight_as(site: &AttendanceSite, membership: Uuid, q: &str) -> Value {
    use http_body_util::BodyExt as _;
    use tower::ServiceExt as _;
    let token = app::auth::Token::generate();
    site.db
        .owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), m.account_id, $2, 'android', now() + interval '1 day' FROM memberships m WHERE m.id = $1",
            &[&membership, &token.hash().to_vec()],
        )
        .await
        .expect("session");
    let req = axum::http::Request::builder()
        .uri(format!("/api/v1/m/{membership}/spotlight?all=true&q={}", encode(q)))
        .header("authorization", format!("Bearer {}", token.encode()))
        .body(axum::body::Body::empty())
        .unwrap();
    let reply = site.app.clone().oneshot(req).await.unwrap();
    assert_eq!(reply.status(), StatusCode::OK, "{q}");
    serde_json::from_slice(&reply.into_body().collect().await.unwrap().to_bytes()).expect("json")
}

async fn ask(site: &AttendanceSite, who: Who, q: &str) -> Value {
    spotlight(site, who, &format!("all=true&q={}", encode(q))).await
}

fn rows(answer: &Value) -> &Vec<Value> {
    answer["rows"].as_array().expect("rows")
}

const TEACHERS: [Who; 4] = [Who::Amina, Who::Morning, Who::Busy, Who::Afternoon];

/// A lesson of one of the cast's teachers with a pupil enrolled, from Sidr's published week, held today:
/// (session, date, pupil, pupil name, the teacher).
async fn a_lesson(site: &AttendanceSite) -> (Uuid, chrono::NaiveDate, Uuid, String, Who) {
    access_tests::timetable::published_sidr_week(&site.db, 0).await;
    let memberships: Vec<Uuid> = TEACHERS.iter().map(|w| w.membership()).collect();
    let row = site
        .db
        .owner
        .query_one(
            "SELECT s.id, s.session_date, su.id, pe.name_ar, m.id FROM sessions s \
               JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id \
               JOIN staff st ON st.school_id = s.school_id AND st.id = tr.staff_id \
               JOIN memberships m ON m.school_id = st.school_id AND m.person_id = st.person_id AND m.id = ANY($2) \
               JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id \
                AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on) AND e.ends_on IS NULL \
               JOIN students su ON su.school_id = e.school_id AND su.id = e.student_id AND su.status = 'enrolled' \
               JOIN persons pe ON pe.school_id = su.school_id AND pe.id = su.person_id AND pe.name_ar IS NOT NULL \
              WHERE s.school_id = $1 AND s.status::text NOT IN ('cancelled', 'withdrawn') \
              ORDER BY s.session_date, s.start_time, pe.name_ar LIMIT 1",
            &[&ids::SIDR, &memberships],
        )
        .await
        .expect("a lesson with a pupil");
    let teacher: Uuid = row.get(4);
    let who = TEACHERS.into_iter().find(|w| w.membership() == teacher).expect("cast");
    // The week is published from a later Sunday; a register opens from the lesson's day, so the lesson moves to today.
    let session: Uuid = row.get(0);
    let today: chrono::NaiveDate = site
        .db
        .owner
        .query_one(
            "UPDATE sessions s SET session_date = (now() AT TIME ZONE sc.timezone)::date FROM schools sc WHERE sc.id = s.school_id AND s.id = $1 RETURNING s.session_date",
            &[&session],
        )
        .await
        .expect("the lesson today")
        .get(0);
    (session, today, row.get(2), row.get(3), who)
}

#[tokio::test]
async fn a_dated_lesson_is_offered_only_to_whoever_may_take_its_register() {
    let Some(site) = AttendanceSite::start().await else { return };
    let (session, date, pupil, name, teacher) = a_lesson(&site).await;
    let q = format!("غياب {name} {date}");
    let opens = |answer: &Value| rows(answer).iter().any(|r| r["target"]["screen"] == "register" && r["target"]["id"] == session.to_string());

    let own = ask(&site, teacher, &q).await;
    assert!(opens(&own), "{teacher:?} takes this register: {own}");
    let row = rows(&own).iter().find(|r| r["target"]["id"] == session.to_string()).unwrap();
    assert_eq!(row["target"]["query"]["student"], pupil.to_string(), "{row}");
    assert_eq!((row["target"]["query"]["mark"].as_str(), row["target"]["query"]["date"].as_str()), (Some("absent"), Some(date.to_string().as_str())), "{row}");
    assert!(opens(&ask(&site, Who::Director, &q).await), "the office takes any register");
    // A lesson of a later day is not offered: its register would refuse to open (FR-014).
    let later: chrono::NaiveDate = site.db.owner.query_one("SELECT min(session_date) FROM sessions WHERE school_id = $1 AND session_date > $2", &[&ids::SIDR, &date]).await.unwrap().get(0);
    let ahead = ask(&site, teacher, &format!("غياب {name} {later}")).await;
    assert!(rows(&ahead).iter().all(|r| r["target"]["screen"] != "register"), "{ahead}");

    // Another teacher, the family and the other school never see the lesson, not even its id.
    for who in TEACHERS.into_iter().filter(|w| *w != teacher).chain([Who::AminaGuardian, Who::NourDirector]) {
        let answer = ask(&site, who, &q).await;
        assert!(!answer.to_string().contains(&session.to_string()), "{who:?} learns of the lesson: {answer}");
    }
}

#[tokio::test]
async fn finance_and_teachers_get_no_value_their_role_cannot_use() {
    let Some(site) = AttendanceSite::start().await else { return };
    let (session, date, _, name, _) = a_lesson(&site).await;
    let finance = access_tests::tuition::member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;

    // Finance with a date: no attendance task, no lesson, and the date is not silently dropped.
    let dated = spotlight_as(&site, finance, &format!("غياب {name} {date}")).await;
    assert!(!dated.to_string().contains(&session.to_string()), "{dated}");
    assert!(rows(&dated).iter().all(|r| r["task"] != "register" && r["task"] != "attendance"), "{dated}");

    // A teacher with an amount: no payment word of theirs, so no amount and no payment.
    for who in [Who::Morning, Who::Amina] {
        let answer = ask(&site, who, &format!("دفعة {name} 5000")).await;
        assert!(answer["parts"].as_array().unwrap().iter().all(|p| p["kind"] != "amount"), "{who:?}: {answer}");
        assert!(rows(&answer).iter().all(|r| r["task"] != "pay"), "{who:?}: {answer}");
    }

    // The amount is finance's while the grant lasts (FR-019).
    let paid = spotlight_as(&site, finance, &format!("دفعة {name} 5000")).await;
    assert_eq!(paid["parts"][0]["kind"], "amount", "{paid}");
    assert!(rows(&paid).iter().any(|r| r["task"] == "pay"), "{paid}");
    site.db
        .owner
        .execute(
            "UPDATE permission_grants SET revoked_at = now(), revoked_by = $2, revoked_reason = 'test' WHERE membership_id = $1",
            &[&finance, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let revoked = spotlight_as(&site, finance, &format!("دفعة {name} 5000")).await;
    assert!(rows(&revoked).is_empty() && revoked["parts"].as_array().unwrap().iter().all(|p| p["kind"] != "amount"), "{revoked}");
}

#[tokio::test]
async fn a_teachers_notice_reaches_only_their_own_groups() {
    let Some(site) = AttendanceSite::start().await else { return };
    let labels: Vec<(Uuid, String)> = site
        .db
        .owner
        .query("SELECT id, label FROM groups WHERE school_id = $1 AND archived_at IS NULL", &[&ids::SIDR])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let mut offered = 0;
    for who in TEACHERS {
        let taught: BTreeSet<String> = site
            .db
            .owner
            .query(
                "SELECT ta.group_id::text FROM teaching_assignments ta JOIN staff st ON st.school_id = ta.school_id AND st.id = ta.staff_id \
                   JOIN memberships m ON m.school_id = st.school_id AND m.person_id = st.person_id \
                  WHERE m.id = $1 AND ta.starts_on <= current_date AND (ta.ends_on IS NULL OR current_date < ta.ends_on)",
                &[&who.membership()],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        for (_, label) in &labels {
            let word = label.split(' ').next().unwrap();
            let answer = ask(&site, who, &format!("رسالة لأولياء {word}")).await;
            for r in rows(&answer).iter().filter(|r| r["task"] == "group-notice") {
                offered += 1;
                for group in r["target"]["query"]["groups"].as_str().unwrap().split(',') {
                    assert!(taught.contains(group), "{who:?} addresses a group they do not teach: {r}");
                }
            }
        }
    }
    assert!(offered > 0, "a teacher may address their own groups");
    // The other school never sees these groups, whatever the words.
    for (id, label) in &labels {
        let answer = ask(&site, Who::NourDirector, &format!("رسالة لأولياء {label}")).await;
        assert!(!answer.to_string().contains(&id.to_string()), "al-nour sees {label}");
    }
}

#[tokio::test]
async fn cover_and_absence_rows_end_with_the_coordinator_designation() {
    let Some(site) = AttendanceSite::start().await else { return };
    let name: String = site
        .db
        .owner
        .query_one(
            "SELECT split_part(p.name_ar, ' ', 1) FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id WHERE st.id = $1",
            &[&access_tests::seed::scheduling::staff::ids::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap()
        .get(0);
    let q = format!("تعويض {name} غدا");
    let desk = |answer: &Value| rows(answer).iter().filter(|r| matches!(r["task"].as_str(), Some("cover-lesson" | "teacher-absence"))).cloned().collect::<Vec<_>>();

    let office = ask(&site, Who::Director, &q).await;
    let absence = desk(&office).into_iter().find(|r| r["task"] == "teacher-absence").expect("the office reports an absence");
    assert!(absence["target"]["webPath"].as_str().unwrap().contains("/director/absences/new?staff="), "{absence}");
    let coordinator = ask(&site, Who::Coordinator, &q).await;
    let absence = desk(&coordinator).into_iter().find(|r| r["task"] == "teacher-absence").expect("the coordinator reports an absence");
    assert!(absence["target"]["webPath"].as_str().unwrap().contains("/teacher/cover/absences/new?staff="), "{absence}");
    // A colleague the coordinator may name is never a record they may open.
    assert!(rows(&coordinator).iter().all(|r| r["kind"] != "staff" || r["type"] != "record"), "{coordinator}");
    assert!(desk(&ask(&site, Who::Morning, &q).await).is_empty(), "a teacher is not the cover desk");

    site.db
        .owner
        .execute("UPDATE cover_coordinators SET ends_on = current_date, ended_by = $2, ended_reason = 'test' WHERE membership_id = $1 AND ends_on IS NULL",
            &[&Who::Coordinator.membership(), &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert!(desk(&ask(&site, Who::Coordinator, &q).await).is_empty(), "the designation ended");
}

#[tokio::test]
async fn the_chooser_keeps_the_typed_values() {
    // FR-009, FR-013, FR-017: a task offered without its target hands the typed values to its chooser, so
    // the targets are those of the typed day and the composer gets the typed recipients.
    let Some(site) = AttendanceSite::start().await else { return };
    let (session, today, pupil, name, teacher) = a_lesson(&site).await;
    let yesterday = today.pred_opt().unwrap();
    site.db.owner.execute("UPDATE sessions SET session_date = $2 WHERE id = $1", &[&session, &yesterday]).await.unwrap();
    site.db.owner.execute("UPDATE group_enrolments SET starts_on = least(starts_on, $2) WHERE student_id = $1", &[&pupil, &yesterday]).await.unwrap();
    let choose = |answer: &Value, needs: &str| rows(answer).iter().find(|r| r["needs"] == needs).and_then(|r| r["task"].as_str()).map(str::to_string);

    let typed = ask(&site, teacher, "غياب أمس").await;
    let attendance = choose(&typed, "student").unwrap_or_else(|| panic!("a pupil to choose: {typed}"));
    assert_eq!(attendance, format!("attendance:غياب {yesterday}"), "the day is written out, so midnight does not move it");
    let chosen = spotlight(&site, teacher, &format!("task={}&q={}", encode(&attendance), encode(&name))).await;
    let row = rows(&chosen).iter().find(|r| r["target"]["id"] == session.to_string()).unwrap_or_else(|| panic!("yesterday's lesson: {chosen}"));
    assert_eq!((row["target"]["query"]["date"].as_str(), row["target"]["query"]["student"].as_str()), (Some(yesterday.to_string().as_str()), Some(pupil.to_string().as_str())), "{row}");
    assert!(chosen["parts"].as_array().unwrap().is_empty(), "{chosen}");
    if let Some(register) = choose(&typed, "session") {
        let lessons = spotlight(&site, teacher, &format!("task={}", encode(&register))).await;
        assert!(rows(&lessons).iter().any(|r| r["target"]["id"] == session.to_string()), "the typed day's lessons, not today's: {lessons}");
    }

    let notice = ask(&site, Who::Director, "رسالة للتلاميذ").await;
    let groups = choose(&notice, "group").unwrap_or_else(|| panic!("a group to choose: {notice}"));
    let chosen = spotlight(&site, Who::Director, &format!("task={}", encode(&groups))).await;
    assert!(!rows(&chosen).is_empty() && rows(&chosen).iter().all(|r| r["target"]["query"]["recipients"] == "students"), "{chosen}");
    assert!(rows(&chosen).iter().all(|r| r["target"]["webPath"].as_str().unwrap().ends_with("&recipients=students")), "{chosen}");
}

#[tokio::test]
async fn a_daily_register_is_offered_once_and_opens() {
    // FR-014: in daily mode a group's lessons of the day share one register, kept by its first lesson;
    // the other lessons have no register page. The pupil's day is offered once, and that row opens.
    let Some(site) = AttendanceSite::start().await else { return };
    let (session, today, pupil, name, teacher) = a_lesson(&site).await;
    let mode: String = site.db.owner.query_one("SELECT app.mode_on($1, $2)::text", &[&ids::SIDR, &today]).await.unwrap().get(0);
    assert_eq!(mode, "daily", "the fixture school takes one register a day");
    // A second lesson of the same group today, later than the first.
    let later: Uuid = site
        .db
        .owner
        .query_one(
            "UPDATE sessions s SET session_date = $2, start_time = f.start_time + interval '1 hour', end_time = f.end_time + interval '1 hour' \
               FROM sessions f WHERE f.id = $1 AND s.id = (SELECT o.id FROM sessions o WHERE o.school_id = f.school_id AND o.group_id = f.group_id \
                AND o.id <> f.id AND o.status::text NOT IN ('cancelled', 'withdrawn') ORDER BY o.session_date, o.start_time LIMIT 1) RETURNING s.id",
            &[&session, &today],
        )
        .await
        .expect("a second lesson of the group")
        .get(0);
    for who in [Who::Director, teacher] {
        let answer = ask(&site, who, &format!("غياب {name} {today}")).await;
        let registers: Vec<&Value> = rows(&answer).iter().filter(|r| r["target"]["screen"] == "register").collect();
        let ids: BTreeSet<&str> = registers.iter().map(|r| r["target"]["id"].as_str().unwrap()).collect();
        assert!(ids.contains(session.to_string().as_str()) && !ids.contains(later.to_string().as_str()), "{who:?}: {answer}");
        for r in registers {
            let path = r["target"]["webPath"].as_str().unwrap();
            let (status, body) = page_as(&site, who.membership(), path).await;
            assert_eq!(status, StatusCode::OK, "{who:?} {path}: {body}");
            assert!(body.contains(&pupil.to_string()), "{who:?} {path}");
        }
    }
}

#[tokio::test]
async fn asking_writes_nothing() {
    let Some(site) = AttendanceSite::start().await else { return };
    let (_, date, _, name, teacher) = a_lesson(&site).await;
    let tables = ["registers", "attendance_marks", "payments", "inbox_drafts", "inbox_notices", "teacher_absences", "session_changes", "cover_decisions", "audit_events"];
    let count = || async {
        let mut out = Vec::new();
        for t in tables {
            out.push(site.db.owner.query_one(&format!("SELECT count(*) FROM {t}"), &[]).await.unwrap().get::<_, i64>(0));
        }
        out
    };
    let before = count().await;
    for (who, q) in [
        (teacher, format!("غياب {name} {date}")),
        (Who::Director, format!("غياب {name} {date}")),
        (Who::Director, format!("دفعة {name} 5000")),
        (Who::Director, format!("رسالة لأولياء {name}")),
        (Who::Director, format!("إلغاء حصة {date}")),
        (Who::Director, format!("تعويض {name} غدا")),
        (Who::Coordinator, format!("غياب {name} غدا")),
    ] {
        ask(&site, who, &q).await;
    }
    assert_eq!(count().await, before, "asking recorded nothing in {tables:?}");
}


/// A web page as any membership of the fixtures: (status, body).
async fn page_as(site: &AttendanceSite, membership: Uuid, path: &str) -> (StatusCode, String) {
    use http_body_util::BodyExt as _;
    use tower::ServiceExt as _;
    let token = app::auth::Token::generate();
    site.db
        .owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '1 day' FROM memberships m WHERE m.id = $1",
            &[&membership, &token.hash().to_vec()],
        )
        .await
        .expect("session");
    let req = axum::http::Request::builder()
        .uri(path)
        .header("cookie", format!("__Host-mb_session={}", token.encode()))
        .body(axum::body::Body::empty())
        .unwrap();
    let reply = site.app.clone().oneshot(req).await.unwrap();
    let status = reply.status();
    (status, String::from_utf8_lossy(&reply.into_body().collect().await.unwrap().to_bytes()).into_owned())
}

/// The value of `key` in a path's query string.
fn param<'a>(path: &'a str, key: &str) -> Option<&'a str> {
    path.split_once('?')?.1.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

#[tokio::test]
async fn every_stage_2_link_opens_its_page_with_its_values() {
    // FR-013 to FR-017, SC-006: each `webPath` a stage 2 row carries exists for the person who got it,
    // reads its parameters and writes nothing.
    let Some(site) = AttendanceSite::start().await else { return };
    let (_, date, _, name, teacher) = a_lesson(&site).await;
    let first = name.split(' ').next().unwrap().to_string();
    let finance = access_tests::tuition::member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    // A teacher with a lesson from today on, absent and confirmed that day: the desk lists the lesson.
    let row = site
        .db
        .owner
        .query_one(
            "SELECT tr.staff_id, s.session_date, split_part(p.name_ar, ' ', 1), g.label FROM sessions s \
               JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
               JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id \
               JOIN staff st ON st.school_id = s.school_id AND st.id = tr.staff_id \
               JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              WHERE s.school_id = $1 AND s.session_date >= current_date AND s.status::text NOT IN ('cancelled', 'withdrawn') \
              ORDER BY s.session_date, s.start_time LIMIT 1",
            &[&ids::SIDR],
        )
        .await
        .expect("a lesson from today on");
    let (staff, day, absent, lesson): (Uuid, chrono::NaiveDate, String, String) = (row.get(0), row.get(1), row.get(2), row.get(3));
    let absence = access_tests::new_id();
    for sql in [
        "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reason, status, reported_by, reported_at, entered_after_start) \
         VALUES ($1, $2, $3, $4::date - interval '1 day', $4::date + interval '2 days', 'سبب الاختبار', 'reported', $5, now(), true)",
        "UPDATE teacher_absences SET status = 'confirmed', confirmed_by = $5, confirmed_at = now() \
          WHERE id = $1 AND school_id = $2 AND staff_id = $3 AND starts_at < $4::date",
    ] {
        site.db.owner.execute(sql, &[&absence, &ids::SIDR, &staff, &day, &ids::MEMBERSHIP_SIDR_DIRECTOR]).await.expect("a confirmed absence");
    }
    let label: String = site.db.owner.query_one("SELECT label FROM groups WHERE school_id = $1 AND archived_at IS NULL ORDER BY label LIMIT 1", &[&ids::SIDR]).await.unwrap().get(0);
    let year = label.split(' ').next().unwrap().to_string();
    let director = Who::Director.membership();
    let asks = [
        (teacher.membership(), format!("غياب {name} {date}")),
        (director, format!("غياب {name} {date}")),
        (director, format!("جدول {first} غدا")),
        (director, format!("جدول {absent} غدا")),
        (director, format!("إلغاء حصة {lesson} {day}")),
        (director, format!("نقل حصة {lesson} {day}")),
        (director, format!("تعويض {absent} {day}")),
        (Who::Coordinator.membership(), format!("تعويض {absent} {day}")),
        (finance, format!("دفعة {name} 5000")),
        (director, format!("رسالة لأولياء {year}")),
        (director, format!("رسالة بخصوص {name}")),
    ];
    let tables = ["registers", "attendance_marks", "payments", "inbox_drafts", "teacher_absences", "session_changes", "cover_decisions"];
    let count = || async {
        let mut out = Vec::new();
        for t in tables {
            out.push(site.db.owner.query_one(&format!("SELECT count(*) FROM {t}"), &[]).await.unwrap().get::<_, i64>(0));
        }
        out
    };
    let before = count().await;
    let mut opened = BTreeSet::new();
    for (member, q) in &asks {
        let answer = spotlight_as(&site, *member, q).await;
        for target in rows(&answer).iter().map(|r| &r["target"]).filter(|t| !t.is_null()) {
            let path = target["webPath"].as_str().unwrap();
            // The payment form answers once with its request id in the address (006 FR-018).
            let form = if target["screen"] == "payment_new" { format!("{path}&request={}", Uuid::from_u128(1)) } else { path.to_string() };
            let (status, body) = page_as(&site, *member, &form).await;
            assert_eq!(status, StatusCode::OK, "{q}: {path}: {}", body.split("<main").nth(1).unwrap_or(&body).chars().take(1500).collect::<String>());
            let screen = target["screen"].as_str().unwrap();
            match screen {
                "register" => assert!(body.contains(&format!(r#"data-student-id="{}" data-suggested="absent""#, param(path, "student").unwrap())), "{path}"),
                "report_absence" => {
                    assert!(body.contains(&format!(r#"value="{}" selected"#, param(path, "staff").unwrap())), "the teacher is chosen: {path}");
                    if let Some(day) = param(path, "date") {
                        assert!(body.contains(&format!(r#"name="starts_at" type="date" value="{day}""#)), "the day: {path}");
                    }
                }
                "payment_new" => assert!(body.contains(&format!(r#"value="{}""#, param(path, "amount").unwrap())), "the amount: {path}"),
                "compose" => {
                    for group in param(path, "groups").into_iter().flat_map(|g| g.split(',')) {
                        assert!(body.contains(&format!(r#"name="group" value="{group}" checked"#)), "{path}");
                    }
                    if let Some(pupil) = param(path, "student") {
                        assert!(body.contains(&format!(r#"name="pupil" value="{pupil}" checked"#)), "{path}");
                    }
                }
                "student_timetable" | "staff_member" | "family_week" if param(path, "date").is_some() => {
                    // The week holding the date with that day selected: the same page as its week and day.
                    let day = chrono::NaiveDate::parse_from_str(param(path, "date").unwrap(), "%Y-%m-%d").unwrap();
                    let explicit = path.replace(&format!("date={day}"), &format!("week={day}&day={}", chrono::Datelike::weekday(&day).number_from_monday()));
                    let unnonced = |b: &str| b.split("nonce=\"").map(|part| part.split_once('"').map_or(part, |(_, rest)| rest)).collect::<String>();
                    assert_eq!(unnonced(&body), unnonced(&page_as(&site, *member, &explicit).await.1), "{path}");
                }
                _ => {}
            }
            let shape = path.split('?').next().unwrap().split('/').skip(4).map(|s| if Uuid::parse_str(s).is_ok() { "{id}" } else { s }).collect::<Vec<_>>().join("/");
            opened.insert(format!("{screen} {shape}"));
        }
    }
    for expected in [
        "register sessions/{id}/register",
        "staff_member office/staff/{id}/timetable",
        "student_timetable students/{id}/timetable",
        "session_change office/timetable-lessons/{id}",
        "session_cancellation sessions/{id}/cancel",
        "cover_options cover/sessions/{id}",
        "report_absence absences/new",
        "report_absence cover/absences/new",
        "payment_new finance/tuition/payers/{id}/payments/new",
        "compose inbox/compose",
    ] {
        assert!(opened.contains(expected), "no link opened {expected}: {opened:?}");
    }
    assert_eq!(count().await, before, "opening the links recorded nothing in {tables:?}");
}

// ---------------------------------------------------------------------------------------------
// FR-023: every role of the person in this school, each row under one of them (SC-004). Amina teaches in
// al-sidr and is a guardian there.

fn keys(answer: &Value) -> BTreeSet<String> {
    rows(answer).iter().map(|r| r["id"].as_str().expect("id").to_string()).collect()
}

#[tokio::test]
async fn combined_roles_add_nothing_a_single_role_could_not_open() {
    let Some(site) = AttendanceSite::start().await else { return };
    let other = Who::AminaGuardian.membership().to_string();
    let child: String = site
        .db
        .owner
        .query_one(
            "SELECT pe.name_ar FROM guardian_links g JOIN guardians gu ON gu.school_id = g.school_id AND gu.id = g.guardian_id JOIN memberships m ON m.school_id = gu.school_id AND m.person_id = gu.person_id \
               JOIN students s ON s.school_id = g.school_id AND s.id = g.student_id \
               JOIN persons pe ON pe.school_id = s.school_id AND pe.id = s.person_id WHERE m.id = $1 LIMIT 1",
            &[&Who::AminaGuardian.membership()],
        )
        .await
        .expect("Amina's child")
        .get(0);
    for q in [String::new(), child.clone()] {
        let q = encode(&q);
        let teacher = spotlight(&site, Who::Amina, &format!("all=true&q={q}")).await;
        let guardian = spotlight(&site, Who::AminaGuardian, &format!("all=true&q={q}")).await;
        let both = spotlight(&site, Who::Amina, &format!("all=true&roles=all&q={q}")).await;

        assert!(rows(&teacher).iter().all(|r| r["membershipId"].is_null()), "without `roles` nothing changes: {teacher}");
        for row in rows(&both) {
            let id = row["id"].as_str().unwrap();
            let own = if row["membershipId"].is_null() {
                keys(&teacher)
            } else {
                assert_eq!(row["membershipId"], other, "only her own roles in this school: {row}");
                assert!(row["roleLabel"].as_str().is_some_and(|l| !l.is_empty()), "{row}");
                keys(&guardian)
            };
            assert!(own.contains(id), "{id} is not permitted by that role alone");
        }
        assert!(rows(&both).iter().any(|r| r["membershipId"] == other), "the family rows are there: {both}");
    }
}

#[tokio::test]
async fn acting_as_another_persons_role_is_not_found() {
    let Some(site) = AttendanceSite::start().await else { return };
    for foreign in [Who::Director.membership(), Who::NourDirector.membership(), Uuid::nil()] {
        let reply = site.api(Who::Amina, Method::GET, &format!("/spotlight?as={foreign}&task=child-progress"), None).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.body);
    }
    let own = Who::AminaGuardian.membership();
    let answer = spotlight(&site, Who::Amina, &format!("as={own}&task=child-progress")).await;
    assert!(!rows(&answer).is_empty() && rows(&answer).iter().all(|r| r["membershipId"] == own.to_string()), "{answer}");
}

/// 051 FR-023: the new pages answer to their old names, and an installed app keeps the ids it knows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn old_names_find_the_new_pages() {
    let Some(site) = AttendanceSite::start().await else { return };
    let pages = |answer: &Value| -> BTreeSet<String> {
        answer["rows"].as_array().expect("rows").iter().filter_map(|r| r["target"]["query"]["page"].as_str().map(str::to_string)).collect()
    };
    for (name, id) in [("البحث في الحصص", "today"), ("جدول المجموعة", "groups"), ("التقويم والبنية", "rooms"), ("الأشخاص", "people")] {
        let found = pages(&spotlight(&site, Who::Director, &format!("places=1&all=true&q={}", encode(name))).await);
        assert!(found.contains(id), "{name} offers {id}: {found:?}");
    }
    // Without `places=1` nothing new is offered.
    let old = pages(&spotlight(&site, Who::Director, "all=true&q=%D8%A7").await);
    for new in ["closures", "rooms", "years", "programmes", "presence", "tuition-reconciliation", "admin"] {
        assert!(!old.contains(new), "{new} for an installed app: {old:?}");
    }
}

/// 044 FR-011 and FR-019, 006 FR-014: the apps are offered no receipts; a finance officer finds a payer and
/// only their account; a teacher finds no payer.
#[tokio::test]
async fn a_finance_officer_finds_payers_and_the_apps_get_no_receipts_task() {
    let Some(site) = AttendanceSite::start().await else { return };
    let finance = access_tests::tuition::member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let idle = spotlight_as(&site, finance, "").await;
    let tasks: Vec<&str> = idle["rows"].as_array().unwrap().iter().filter_map(|r| r["task"].as_str()).collect();
    assert!(tasks.contains(&"pay") && !tasks.contains(&"receipts"), "{idle}");
    let row = site
        .db
        .owner
        .query_one(
            "SELECT g.id, p.name_ar FROM guardian_links l JOIN guardians g ON g.id = l.guardian_id JOIN persons p ON p.id = g.person_id \
              WHERE l.school_id = $1 AND l.is_payer AND l.ends_on IS NULL AND p.name_ar IS NOT NULL ORDER BY g.id LIMIT 1",
            &[&ids::SIDR],
        )
        .await
        .unwrap();
    let (payer, name): (Uuid, String) = (row.get(0), row.get(1));
    let found = spotlight_as(&site, finance, &name).await;
    let hit = found["rows"].as_array().unwrap().iter().find(|r| r["kind"] == "guardian" && r["target"]["id"] == payer.to_string()).unwrap_or_else(|| panic!("{found}"));
    assert_eq!(hit["target"]["screen"], "payer");
    assert!(hit["target"]["webPath"].as_str().unwrap().ends_with(&format!("/finance/tuition/payers/{payer}")), "{hit}");
    assert!(!found.to_string().contains("+213"), "no number without the grant");
    let teacher = spotlight(&site, Who::Morning, &format!("all=true&q={}", encode(&name))).await;
    assert!(!teacher.to_string().contains(&payer.to_string()), "{teacher}");
}

/// 064 US4 (FR-041 to FR-044): the two timetable actions, first before typing, filled with what was typed in any
/// order, offered on each of two similar names, found in three languages, and never to a teacher.
#[tokio::test]
async fn the_timetable_actions_take_typed_values_and_belong_to_the_office() {
    let Some(site) = AttendanceSite::start().await else { return };
    let rows = async |who, q: &str| spotlight(&site, who, &format!("all=true&q={}", encode(q))).await["rows"].as_array().unwrap().clone();
    let of = |rows: &[Value], task: &str| rows.iter().filter(|r| r["task"] == task).cloned().collect::<Vec<_>>();

    let idle = spotlight(&site, Who::Director, "").await;
    let first: Vec<&str> = idle["rows"].as_array().unwrap().iter().filter_map(|r| r["task"].as_str()).take(2).collect();
    assert_eq!(first, ["add-extra-lesson", "change-timetable"], "{idle}");
    for q in ["حصة استدراك", "emploi du temps", "timetable"] {
        let found = rows(Who::Director, q).await;
        assert!(found.iter().any(|r| r["task"] == "add-extra-lesson" || r["task"] == "change-timetable"), "{q}: {found:?}");
    }
    for q in ["", "تغيير الجدول", "إضافة حصة استثنائية"] {
        let found = rows(Who::Morning, q).await;
        assert!(of(&found, "add-extra-lesson").is_empty() && of(&found, "change-timetable").is_empty(), "{q}: {found:?}");
    }

    let row = site
        .db
        .owner
        .query_one("SELECT id, label FROM groups WHERE school_id = $1 AND archived_at IS NULL ORDER BY label LIMIT 1", &[&ids::SIDR])
        .await
        .unwrap();
    let (group, label): (Uuid, String) = (row.get(0), row.get(1));
    for q in [format!("حصة استثنائية {label} الأربعاء 09:15"), format!("09:15 الأربعاء {label} إضافة حصة")] {
        let found = rows(Who::Director, &q).await;
        let add = of(&found, "add-extra-lesson");
        let target = &add.iter().find(|r| r["target"]["query"]["group"] == group.to_string()).unwrap_or_else(|| panic!("{q}: {found:?}"))["target"];
        assert_eq!(target["screen"], "new_lesson", "{q}");
        assert_eq!((target["query"]["start"].as_str(), target["query"]["once"].as_str()), (Some("09:15"), Some("1")), "{q}");
        let date: chrono::NaiveDate = target["query"]["date"].as_str().expect("date").parse().unwrap();
        assert_eq!(chrono::Datelike::weekday(&date), chrono::Weekday::Wed, "{q}");
    }
    // A time no task of the answer takes is said, never dropped.
    let unused = spotlight(&site, Who::Director, &format!("q={}", encode(&format!("تغيير الجدول حصة {label} 09:15")))).await;
    assert!(unused["parts"].as_array().unwrap().iter().any(|p| p["kind"] == "time"), "{unused}");

    // Two teachers whose names start alike: both are offered, by full name.
    for (who, name, stored) in [(Who::Morning, "رشيد بلقاسم", "رشيد بلقاسم"), (Who::Afternoon, "رشيدة حداد", "رشيده حداد")] {
        site.db
            .owner
            .execute("UPDATE persons SET name_ar = $2, name_search = $3 WHERE id = (SELECT person_id FROM memberships WHERE id = $1)", &[&who.membership(), &name, &stored])
            .await
            .unwrap();
    }
    let found = rows(Who::Director, "تغيير جدول رشيد").await;
    let offered = of(&found, "change-timetable");
    let named = |name: &str| offered.iter().any(|r| r["target"]["screen"] == "office_week" && r["subtitle"].as_str().is_some_and(|s| s.starts_with(name)));
    assert!(named("رشيد بلقاسم") && named("رشيدة حداد"), "{found:?}");
}
