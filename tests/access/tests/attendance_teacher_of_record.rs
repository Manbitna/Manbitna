//! The teacher of record with cover (feature 004 T012; research R7, spec FR-007).
//!
//! `app.session_teacher_of_record` answers the substitute with `source = 'cover'` while an assignment is
//! active and the planned teacher with `source = 'regular'` otherwise; `sessions.teacher_id` is never
//! overwritten; `app.student_ids_in_reach` gives a substitute the covered session's roster for that date only.

use access_tests::attendance::{School004, Who, act_as, seed_both_schools, start};
use access_tests::TestDb;
use chrono::NaiveDate;
use seed::ids;
use uuid::Uuid;

async fn setup() -> Option<(TestDb, School004)> {
    let db = start().await?;
    let (sidr, _) = seed_both_schools(&db.owner).await;
    Some((db, sidr))
}

async fn record(db: &TestDb, who: Who, session: Uuid) -> (Uuid, String) {
    let mut app = db.app().await;
    let request = act_as(db, &mut app, who).await;
    let row = request
        .tx
        .query_one("SELECT staff_id, source FROM app.session_teacher_of_record WHERE session_id = $1", &[&session])
        .await
        .expect("the view answers for the session");
    (row.get(0), row.get(1))
}

async fn reach(db: &TestDb, who: Who, on: NaiveDate) -> Vec<Uuid> {
    let mut app = db.app().await;
    let request = act_as(db, &mut app, who).await;
    request
        .tx
        .query("SELECT app.student_ids_in_reach($1, $2)", &[&who.membership(), &on])
        .await
        .expect("the reach")
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_an_active_assignment_makes_the_substitute_the_teacher_of_record_and_ending_it_restores_the_planned_one() {
    let Some((db, s)) = setup().await else { return };
    // With the assignment: the substitute (Khaled), from cover.
    assert_eq!(record(&db, Who::Director, s.rows.session).await, (s.substitute, "cover".to_string()));
    // A session with no assignment: the planned teacher, regular.
    assert_eq!(record(&db, Who::Director, s.rows.taught_session).await, (s.rows.staff, "regular".to_string()));

    // `sessions.teacher_id` is the plan and never moves.
    let planned: Option<Uuid> = db.owner.query_one("SELECT teacher_id FROM sessions WHERE id = $1", &[&s.rows.session]).await.unwrap().get(0);
    assert_eq!(planned, Some(s.rows.staff));

    // The assignment ends (the owner stands in for the product function): the planned teacher is back.
    db.owner
        .execute(
            "UPDATE cover_assignments SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' WHERE id = $1",
            &[&s.assignment, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect("end the assignment");
    assert_eq!(record(&db, Who::Director, s.rows.session).await, (s.rows.staff, "regular".to_string()));
    let planned: Option<Uuid> = db.owner.query_one("SELECT teacher_id FROM sessions WHERE id = $1", &[&s.rows.session]).await.unwrap().get(0);
    assert_eq!(planned, Some(s.rows.staff), "ending an assignment never rewrites the plan");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_substitute_reaches_the_covered_roster_for_that_date_only() {
    let Some((db, s)) = setup().await else { return };
    let date: NaiveDate = db.owner.query_one("SELECT session_date FROM sessions WHERE id = $1", &[&s.rows.session]).await.unwrap().get(0);
    let covered: Vec<Uuid> = db
        .owner
        .query(
            "SELECT e.student_id FROM group_enrolments e WHERE e.school_id = $1 AND e.group_id = $2 AND e.starts_on <= $3 AND (e.ends_on IS NULL OR $3 < e.ends_on)",
            &[&ids::SIDR, &s.rows.group, &date],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(covered.contains(&s.rows.student), "the fixture pupil is on the covered roster");
    // The substitute does not teach the covered group, so what he reaches for it comes from the cover alone.
    let teaches: i64 = db
        .owner
        .query_one("SELECT count(*) FROM teaching_assignments WHERE school_id = $1 AND group_id = $2 AND staff_id = $3", &[&ids::SIDR, &s.rows.group, &s.substitute])
        .await
        .unwrap()
        .get(0);
    assert_eq!(teaches, 0, "the substitute is not a regular teacher of the covered group");

    // On the covered date: the whole roster.
    let on_date = reach(&db, Who::Morning, date).await;
    for student in &covered {
        assert!(on_date.contains(student), "the substitute reaches {student} on the covered date");
    }
    // On another date, nothing of the covered group.
    for other in [date + chrono::Duration::days(1), date - chrono::Duration::days(1)] {
        let reached = reach(&db, Who::Morning, other).await;
        assert!(covered.iter().all(|c| !reached.contains(c)), "the cover gives no access on {other}");
    }
    // Another teacher of the school, with no assignment, reaches none of it.
    let other_teacher = reach(&db, Who::Afternoon, date).await;
    assert!(covered.iter().all(|c| !other_teacher.contains(c)), "a teacher with no assignment reaches the covered roster");

    // Once the assignment has ended (and he submitted nothing), the reach is gone.
    db.owner
        .execute(
            "UPDATE cover_assignments SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' WHERE id = $1",
            &[&s.assignment, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect("end the assignment");
    let after = reach(&db, Who::Morning, date).await;
    assert!(covered.iter().all(|c| !after.contains(c)), "an ended assignment gives no reach without a submitted register");
}
