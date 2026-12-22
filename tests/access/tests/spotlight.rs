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
    let guardian = tasks(&spotlight(&site, Who::AminaGuardian, "all=true").await);
    assert!(director.contains("enrol"), "{director:?}");
    assert!(!teacher.contains("enrol") && !teacher.contains("pay"), "{teacher:?}");
    assert!(guardian.iter().all(|t| t.starts_with("child-")), "{guardian:?}");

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

/// A lesson of one of the cast's teachers with a pupil enrolled that day, from Sidr's published week:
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
    (row.get(0), row.get(1), row.get(2), row.get(3), who)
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

