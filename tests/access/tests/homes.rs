//! The office home reads of 012 (T023 to T026, T062; research R7; FR-021, FR-027): today's marks,
//! the latest notice's reach and the contracts ending never count another school's rows; the reach is
//! refused to every role that may not follow notices up; the one-statement office home gives the same
//! figures as the three reads on their own.

use access_tests::attendance::{Who, act_as, seed_both_schools, start};
use access_tests::new_id;
use chrono::{Duration, NaiveDate, Utc};
use db::inbox::{self, ReceiptEvent};
use domain::inbox::{Flags, Selection};
use seed::{ids, students::ids as family};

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
