//! The office home reads of 012 (T023 to T026, T062; research R7; FR-021, FR-027): today's marks,
//! the latest notice's reach and the contracts ending never count another school's rows; the reach is
//! refused to every role that may not follow notices up; the one-statement office home gives the same
//! figures as the three reads on their own.

use access_tests::attendance::{Who, act_as, seed_both_schools, start};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use access_tests::new_id;
use chrono::{Duration, NaiveDate, Utc};
use db::inbox::{self, ReceiptEvent};
use domain::inbox::{Flags, Selection};
use seed::{ids, students::ids as family};

use crate::common::AttendanceSite;

/// The effective marks of `school` on `date`, read by the owner (no row-level security).
async fn owner_marks(db: &access_tests::TestDb, school: uuid::Uuid, date: NaiveDate) -> i64 {
    db.owner
        .query_one("SELECT count(*) FROM student_attendance_effective WHERE school_id = $1 AND register_date = $2", &[&school, &date])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn today_marks_and_contracts_ending_stay_inside_the_school() {
    let Some(db) = start().await else { return };
    seed_both_schools(&db.owner).await;
    // The 004 fixtures submit one register per school, on the same day.
    let day: NaiveDate = db
        .owner
        .query_one("SELECT register_date FROM registers WHERE school_id = $1 AND status = 'submitted' LIMIT 1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    let (sidr, nour) = (owner_marks(&db, ids::SIDR, day).await, owner_marks(&db, ids::NOUR, day).await);
    assert!(sidr > 0 && nour > 0, "both schools have marks that day: {sidr}, {nour}");

    // One stint of each school ends in 30 days.
    for (school, person, by) in [
        (ids::SIDR, ids::PERSON_SIDR_SALMA, ids::MEMBERSHIP_SIDR_DIRECTOR),
        (ids::NOUR, ids::PERSON_NOUR_HUDA, ids::MEMBERSHIP_NOUR_DIRECTOR),
    ] {
        db.owner
            .execute(
                "INSERT INTO staff (id, school_id, person_id, kind, starts_on, ends_on, ended_reason, created_by) \
                 VALUES ($1, $2, $3, 'occasional', current_date - 10, current_date + 30, 'عقد مؤقت', $4)",
                &[&new_id(), &school, &person, &by],
            )
            .await
            .unwrap();
    }
    let today: NaiveDate = db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);

    for (who, own) in [(Who::Director, sidr), (Who::NourDirector, nour)] {
        let mut app = db.app().await;
        let req = act_as(&db, &mut app, who).await;
        let marks = db::registers::today_marks(&req.tx, day, Utc::now()).await.unwrap();
        assert_eq!(marks.marked(), own, "{who:?} counts only its school's marks");
        let ending = db::staff::contracts_ending(&req.tx, today, 120).await.unwrap();
        // The owner's view of the same rule, for this school only.
        let mut expected: Vec<uuid::Uuid> = db
            .owner
            .query(
                "SELECT id FROM staff WHERE school_id = $1 AND starts_on <= $2 AND ends_on > $2 AND ends_on <= $2 + 120",
                &[&who.school(), &today],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        let mut got: Vec<uuid::Uuid> = ending.iter().map(|c| c.staff_id).collect();
        expected.sort();
        got.sort();
        assert_eq!(got, expected, "{who:?} sees exactly its school's contracts ending");
        let other = if who == Who::Director { "هدى" } else { "سلمى" };
        assert!(ending.iter().all(|c| !c.name.contains(other)), "{who:?}: {ending:?}");
        // The one-statement home gives the same figures (and runs as written).
        let home = db::homes::office(&req, day, Utc::now()).await.unwrap();
        assert_eq!(home.marks, marks);
        let home_today = db::homes::office(&req, today, Utc::now()).await.unwrap();
        assert_eq!(home_today.contracts_total, ending.len() as i64);
        assert_eq!(home_today.contracts, ending.into_iter().take(5).collect::<Vec<_>>());
    }
    // Outside the window, nothing.
    let mut app = db.app().await;
    let req = act_as(&db, &mut app, Who::Director).await;
    assert!(db::staff::contracts_ending(&req.tx, today, 20).await.unwrap().iter().all(|c| c.ends_on <= today + Duration::days(20)));
    assert!(db::staff::contracts_ending(&req.tx, today + Duration::days(31), 120).await.unwrap().iter().all(|c| !c.name.contains("سلمى")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_notice_reach_counts_one_schools_families_and_only_for_roles_that_follow_notices_up() {
    let Some(db) = start().await else { return };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;

    // No notice yet: no reach for anyone.
    let req = act_as(&db, &mut conn, Who::Director).await;
    assert_eq!(inbox::latest_notice_reach(&req).await.unwrap(), None);
    drop(req);

    let req = act_as(&db, &mut conn, Who::Director).await;
    let notice = access_tests::inbox::publish(&req, Selection::AllGuardians, Flags::default()).await;
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    inbox::record_receipt(&req, notice.id, 1, new_id(), ReceiptEvent::Opened).await.unwrap();
    req.commit().await.unwrap();

    // The director and the administrator follow it up: every family, one opened.
    for who in [Who::Director, Who::Yusuf] {
        let req = act_as(&db, &mut conn, who).await;
        let reach = inbox::latest_notice_reach(&req).await.unwrap().unwrap_or_else(|| panic!("{who:?} sees the reach"));
        assert_eq!(reach.notice_id, notice.id);
        assert!(reach.families >= 2, "{reach:?}");
        assert_eq!(reach.opened, 1);
        assert_eq!(db::homes::office(&req, Utc::now().date_naive(), Utc::now()).await.unwrap().reach, Some(reach));
    }
    // A teacher who did not write it, a guardian, a student: nothing.
    for who in [Who::Amina, Who::Fatima, Who::Omar] {
        let req = act_as(&db, &mut conn, who).await;
        assert_eq!(inbox::latest_notice_reach(&req).await.unwrap(), None, "{who:?}");
    }
    // Another school's director sees no reach of Sidr's notice.
    let req = act_as(&db, &mut conn, Who::NourDirector).await;
    assert_eq!(inbox::latest_notice_reach(&req).await.unwrap(), None);
    drop(req);
    // And the counted families are Sidr's only.
    let sidr_guardians: i64 = db
        .owner
        .query_one(
            "SELECT count(DISTINCT person_id) FROM inbox_recipients WHERE notice_id = $1 AND addressed_role = 'guardian' AND school_id = $2",
            &[&notice.id, &ids::SIDR],
        )
        .await
        .unwrap()
        .get(0);
    let req = act_as(&db, &mut conn, Who::Director).await;
    assert!(inbox::latest_notice_reach(&req).await.unwrap().unwrap().families <= sidr_guardians);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_uncovered_count_is_the_cover_desks_open_sessions() {
    // 012 US1 independent test: each count matches the screen it links to. The 004 fixtures cover
    // today's session with a substitute (assigned: not open); the substitute then reports an absence
    // too, which reopens the session on the desk.
    let Some(db) = start().await else { return };
    seed_both_schools(&db.owner).await;
    let mut app = db.app().await;
    let open_on_desk = |desk: &[db::absences::AffectedSession]| -> std::collections::BTreeSet<uuid::Uuid> {
        desk.iter().filter(|a| matches!(a.state.as_str(), "pending" | "pending_confirmation" | "uncovered")).map(|a| a.session_id).collect()
    };
    for reopen in [false, true] {
        if reopen {
            let substitute: uuid::Uuid = db
                .owner
                .query_one("SELECT substitute_staff_id FROM cover_assignments WHERE school_id = $1 LIMIT 1", &[&ids::SIDR])
                .await
                .unwrap()
                .get(0);
            db.owner
                .execute(
                    "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reason, status, reported_by, reported_at, entered_after_start) \
                     VALUES ($1, $2, $3, now() - interval '30 hours', now() + interval '30 hours', 'سبب الاختبار', 'reported', $4, now(), true)",
                    &[&new_id(), &ids::SIDR, &substitute, &ids::MEMBERSHIP_SIDR_DIRECTOR],
                )
                .await
                .unwrap();
        }
        let req = act_as(&db, &mut app, Who::Director).await;
        let day = req.actor.school.today;
        let open = open_on_desk(&db::cover::desk(&req.tx, day).await.unwrap());
        assert_eq!(open.is_empty(), !reopen, "reopened: {reopen}");
        let home = db::homes::office(&req, day, Utc::now()).await.unwrap();
        assert_eq!(home.uncovered, open.len() as i64, "the home counts what the desk shows open (reopened: {reopen})");
        assert_eq!(home.first_uncovered.is_some(), home.uncovered > 0, "an open session is named, and only then");
        drop(req);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_outstanding_count_holds_only_registers_already_due() {
    // 012 FR-044: a session later today is not counted as a register not sent; once its due time has
    // passed it is. The home counts what the outstanding page marks overdue.
    let Some(db) = start().await else { return };
    seed_both_schools(&db.owner).await;
    let mut app = db.app().await;
    let req = act_as(&db, &mut app, Who::Director).await;
    let day = req.actor.school.today;
    let page = db::registers::outstanding(&req.tx, day - Duration::days(6), day + Duration::days(1), None, None, Utc::now(), 200, 0)
        .await
        .unwrap();
    // Two instants: before every register of the window is due, and after all of them.
    let (first, last) = page.items.iter().fold((None, None), |(lo, hi): (Option<chrono::DateTime<Utc>>, Option<chrono::DateTime<Utc>>), i| {
        (Some(lo.map_or(i.due_at, |d| d.min(i.due_at))), Some(hi.map_or(i.due_at, |d| d.max(i.due_at))))
    });
    let (Some(first), Some(last)) = (first, last) else { panic!("the fixtures leave registers outstanding: {page:?}") };
    for now in [first - Duration::minutes(1), first, first + Duration::seconds(1), last, last + Duration::seconds(1)] {
        let due = page.items.iter().filter(|i| i.due_at < now).count() as i64;
        let home = db::homes::office(&req, day, now).await.unwrap();
        assert_eq!(home.outstanding, due, "at {now}, the home counts the registers strictly past their deadline by then");
        assert_eq!(home.oldest_outstanding.is_some(), due > 0, "the oldest is named only when one is due (at {now})");
    }
}

/// 012 FR-021: the home's rows count what the «اليوم» badge counts, in the school only; a cancelled lesson is in
/// today's table and nowhere else.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_rows_count_what_the_menu_counts_and_the_table_keeps_cancelled_lessons() {
    let Some(db) = start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let mut app = db.app().await;
    // The fixtures mark one pupil late in each school, the day before.
    for (who, register) in [(Who::Director, sidr.register), (Who::NourDirector, nour.register)] {
        let day: NaiveDate = db.owner.query_one("SELECT register_date FROM registers WHERE id = $1", &[&register]).await.unwrap().get(0);
        let to_call: i64 = db
            .owner
            .query_one(
                "SELECT count(*) FROM student_attendance_effective e WHERE e.school_id = $1 AND e.register_date = $2 \
                    AND e.effective_mark IN ('absent', 'late', 'excused') \
                    AND NOT EXISTS (SELECT FROM family_contact_attempts f WHERE f.attendance_mark_id = e.mark_id AND f.outcome IN ('reached', 'left_message'))",
                &[&who.school(), &day],
            )
            .await
            .unwrap()
            .get(0);
        let req = act_as(&db, &mut app, who).await;
        let home = db::homes::office(&req, day, Utc::now()).await.unwrap();
        let menu = db::menu::today(&req, day, Utc::now()).await.unwrap();
        assert_eq!((home.absent_to_contact, home.uncovered, home.outstanding), (menu.absent_to_call, menu.uncovered, menu.late_registers), "{who:?}");
        assert_eq!(home.absent_to_contact, to_call, "{who:?} counts its own school only");
        drop(req);
    }
    let day: NaiveDate = db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let read = async |app: &mut _| {
        let req = act_as(&db, app, Who::Director).await;
        db::homes::office(&req, day, Utc::now()).await.unwrap()
    };
    let session = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, TIME '05:00', TIME '05:30', NULL, 'scheduled', 'one_off')",
            &[&session, &ids::SIDR, &seed::scheduling::groups::ids::SIDR_FIRST_A, &day],
        )
        .await
        .unwrap();
    let held = read(&mut app).await;
    let row = |home: &db::homes::OfficeHome| home.day.iter().find(|s| s.id == session).map(|s| s.cancelled);
    assert_eq!(row(&held), Some(false));
    db.owner.execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'office' WHERE id = $1", &[&session]).await.unwrap();
    let cancelled = read(&mut app).await;
    assert_eq!(row(&cancelled), Some(true));
    assert_eq!(cancelled.day_total, held.day_total);
    assert_eq!(cancelled.done + cancelled.upcoming_total, held.done + held.upcoming_total - 1, "neither done nor to come");
    assert!(cancelled.upcoming.iter().all(|s| !s.cancelled));
    db.owner.execute("UPDATE sessions SET cancel_reason = 'holiday' WHERE id = $1", &[&session]).await.unwrap();
    assert_eq!(row(&read(&mut app).await), None, "a holiday is not a cancelled lesson");
}

async fn school_day(site: &AttendanceSite) -> NaiveDate {
    // The seeded rosters and assignments start today; earlier days need them too.
    for table in ["group_enrolments", "teaching_assignments"] {
        site.db.owner.execute(&format!("UPDATE {table} SET starts_on = current_date - 20"), &[]).await.unwrap();
    }
    site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0)
}

/// Where each part starts in `page`, in the order asked; panics on a missing one.
fn places(page: &str, parts: &[&str]) -> Vec<usize> {
    parts.iter().map(|p| page.find(p).unwrap_or_else(|| panic!("{p} is missing: {page}"))).collect()
}

/// 012 FR-021, FR-045: the director's page lists the day's open work in order, with the figures of the JSON.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_directors_page_lists_the_open_work_in_order() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today = school_day(&site).await;
    site.seed_amina_sessions(today - Duration::days(1)).await;
    let page = site.web(Who::Director, Method::GET, "/s/sidr/director/", None).await;
    assert_eq!(page.status, StatusCode::OK);
    let rows: Vec<&str> = page.body.split("data-decision=\"").skip(1).map(|r| r.split('"').next().unwrap()).collect();
    let order = ["uncovered", "registers", "absent", "enrolment"];
    assert!(rows.contains(&"registers") && rows.contains(&"enrolment"), "{rows:?}");
    assert!(rows.iter().map(|r| order.iter().position(|o| o == r).expect("a known row")).is_sorted(), "{rows:?}");
    assert!(!page.body.contains("home-calm"), "work is waiting");
    assert!(places(&page.body, &["data-block=\"decisions\"", "data-block=\"classes-now\"", "data-block=\"timeline\""]).is_sorted());
    let json = site.api(Who::Director, Method::GET, "/home/summary", None).await.json();
    let counts = site.api(Who::Director, Method::GET, "/menu/counts", None).await.json();
    let count = |id: &str| json["decisions"]["items"].as_array().unwrap().iter().find(|d| d["id"] == id).map_or(0, |d| d["count"].as_i64().unwrap());
    assert_eq!(count("registers"), counts["today"]["lateRegisters"].as_i64().unwrap(), "{counts}");
    assert_eq!(json["absentToContact"].as_i64().unwrap_or(0), counts["today"]["absentToCall"].as_i64().unwrap());
}

/// 012 FR-022: the registers to take come first, a late one of an earlier day included; the badge counts the
/// same ones, and without any the block goes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_teachers_page_opens_on_the_registers_to_take() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today = school_day(&site).await;
    let home = async || site.web(Who::Amina, Method::GET, "/s/sidr/teacher/", None).await.body;
    let badge = async || site.api(Who::Amina, Method::GET, "/menu/counts", None).await.json()["myRegisters"].as_i64().unwrap();
    // Three days ago, two registers still to take.
    site.db.owner.execute("UPDATE schools SET weekend_days = '{}'", &[]).await.ok();
    site.db.owner.execute("UPDATE attendance_settings SET correction_window_teaching_days = 5", &[]).await.unwrap();
    let (late, _) = site.seed_amina_sessions(today - Duration::days(3)).await;
    let page = home().await;
    let due = |page: &str| -> usize {
        page.split("data-section=\"registers_due\"").nth(1).map_or(0, |s| s.split("</section>").next().unwrap().matches("/register\"").count())
    };
    assert_eq!(due(&page), usize::try_from(badge().await).unwrap().min(5), "{page}");
    assert!(places(&page, &["data-section=\"registers_due\"", "data-section=\"next_session\"", "data-section=\"notices\""]).is_sorted());
    let first = page.split("data-section=\"registers_due\"").nth(1).unwrap().split("/teacher/sessions/").nth(1).unwrap();
    assert!(first.starts_with(&late.to_string()), "the oldest late one leads");
    site.db.owner.execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'office' WHERE school_id = $1 AND session_date <= $2 AND status = 'scheduled'", &[&ids::SIDR, &today]).await.unwrap();
    assert_eq!(badge().await, 0);
    assert!(!home().await.contains("data-section=\"registers_due\""), "nothing to take, no block");
}

/// 012 FR-023, 004 FR-022: a child's page lists the latest released marks, of that child only; the child opened last is
/// the one «الحضور» and «الأسبوع» open on, and only a linked one ever is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_family_pages_share_one_child_and_list_released_marks() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today = school_day(&site).await;
    let page = |child: uuid::Uuid| format!("/s/sidr/guardian/child/{child}");
    let marks = |body: &str| body.split("data-section=\"child-attendance\"").nth(1).map(|s| s.split("</section>").next().unwrap().matches("class=\"row\"").count());
    let open = async |child| site.web(Who::Fatima, Method::GET, &page(child), None).await;
    assert_eq!(marks(&open(family::STUDENT_AMINE).await.body), Some(0));

    let (session, _) = site.seed_amina_sessions(today - Duration::days(1)).await;
    let register = format!("/sessions/{session}/register");
    let roster: Vec<Value> = site.api(Who::Amina, Method::GET, &register, None).await.json()["roster"].as_array().unwrap().iter().map(|r| r["student_id"].clone()).collect();
    assert!(roster.contains(&json!(family::STUDENT_AMINE)), "{roster:?}");
    let now = Utc::now().to_rfc3339();
    let ops: Vec<Value> = roster.iter().map(|id| json!({ "op_id": new_id(), "student_id": id, "mark": "present", "marked_at": now })).collect();
    let sent = site.api(Who::Amina, Method::POST, &format!("{register}/sync"), Some(json!({ "batch_id": new_id(), "ops": ops, "submit": { "submitted_at": now, "student_ids": roster } }))).await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);

    let amine = open(family::STUDENT_AMINE).await;
    assert_eq!(marks(&amine.body), Some(1), "{}", amine.body);
    assert!(amine.body.contains(&format!("{}/attendance\"", page(family::STUDENT_AMINE))), "and the rest is one link away");
    if !roster.contains(&json!(family::STUDENT_LEILA)) {
        assert_eq!(marks(&open(family::STUDENT_LEILA).await.body), Some(0), "a brother's mark is not hers");
    }
    // Karim's link does not show attendance: no section, no mark.
    assert_eq!(marks(&site.web(Who::Karim, Method::GET, &page(family::STUDENT_AMINE), None).await.body), None);

    let home = site.web(Who::Fatima, Method::GET, &format!("/s/sidr/guardian/?child={}", family::STUDENT_LEILA), None).await;
    let cookie = home.headers.get_all("set-cookie").iter().map(|c| c.to_str().unwrap()).find(|c| c.starts_with("mb_child_")).expect("the child is remembered").to_string();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax") && cookie.contains("Secure"), "{cookie}");
    let (name, _) = cookie.split_once('=').unwrap();
    let goes = async |kept: &str, tab: &str| {
        let answer = site.web_with(Who::Fatima, Method::GET, &format!("/s/sidr/guardian/{tab}"), &[("cookie", kept)], None).await;
        answer.headers["location"].to_str().unwrap().to_string()
    };
    for tab in ["attendance", "schedule"] {
        assert_eq!(goes(cookie.split(';').next().unwrap(), tab).await, format!("{}/{tab}", page(family::STUDENT_LEILA)));
        let stranger = goes(&format!("{name}={}", family::STUDENT_OMAR), tab).await;
        assert!(!stranger.contains(&family::STUDENT_OMAR.to_string()), "{stranger}");
    }
    let again = site.web_with(Who::Fatima, Method::GET, "/s/sidr/guardian/", &[("cookie", cookie.split(';').next().unwrap())], None).await;
    assert!(again.body.contains(&format!("href=\"{}\"", page(family::STUDENT_LEILA))), "Home keeps her too");
}
