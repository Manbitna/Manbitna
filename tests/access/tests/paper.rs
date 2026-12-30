//! Feature 061: the paper tables belong to one school and are append-only, a register keeps its
//! sheet, and a teacher on paper gets no late-register reminder.

use access_tests::{TestDb, new_id, sqlstate};
use db::paper::{self, Filter, NewSheet};
use db::registers::{self, Refusal};
use domain::paper::{Event, Kind};
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use uuid::Uuid;

/// One sheet of Amina's in Sidr, printed.
async fn printed(db: &TestDb) -> Uuid {
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (id, today) = (new_id(), req.actor.school.today);
    let content = serde_json::json!({ "students": [], "sessions": [] });
    let sheet = NewSheet {
        id,
        kind: Kind::Attendance,
        staff_id: staff::STAFF_SIDR_AMINA,
        group_id: Some(gid::SIDR_FIRST_A),
        session_id: None,
        term_id: None,
        starts_on: today,
        ends_on: today,
        content: &content,
        replaces_id: None,
    };
    assert_eq!(paper::create(&req, &sheet).await.unwrap(), 1);
    paper::record(&req, &[(new_id(), id, Event::Printed)]).await.unwrap();
    req.commit().await.unwrap();
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sheet_belongs_to_one_school_and_is_never_rewritten() {
    let Some(db) = TestDb::start().await else { return };
    let sheet = printed(&db).await;
    for (membership, seen) in [(ids::MEMBERSHIP_SIDR_DIRECTOR, 1), (ids::MEMBERSHIP_NOUR_DIRECTOR, 0)] {
        let mut app = db.app().await;
        let req = db.act_as(&mut app, membership).await;
        let found = paper::sheets(&req.tx, Filter { id: Some(sheet), ..Filter::default() }).await.unwrap();
        assert_eq!(found.len(), seen);
    }
    for statement in [
        "UPDATE paper_sheets SET number = 9",
        "DELETE FROM paper_sheets",
        "UPDATE paper_sheet_events SET kind = 'entered'",
        "DELETE FROM paper_sheet_events",
        "DELETE FROM staff_work_marks",
        "DELETE FROM paper_choices",
    ] {
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let error = req.tx.execute(statement, &[]).await.expect_err(statement);
        assert_eq!(sqlstate(&error).as_deref(), Some("42501"), "{statement}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_on_paper_gets_no_reminder() {
    let Some(db) = TestDb::start().await else { return };
    let session = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, current_date - 1, TIME '08:00', TIME '09:00', $4, 'scheduled', 'one_off')",
            &[&session, &ids::SIDR, &gid::SIDR_FIRST_A, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();
    let person: Uuid = db.owner.query_one("SELECT person_id FROM staff WHERE id = $1", &[&staff::STAFF_SIDR_AMINA]).await.unwrap().get(0);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    paper::set_work(&req, new_id(), person, true).await.unwrap();
    assert!(paper::on_paper(&req.tx, person).await.unwrap());
    let refused = registers::remind(&req, session, new_id(), chrono::Utc::now()).await;
    assert!(matches!(refused, Err(Refusal::PaperTeacher)), "{refused:?}");
    paper::set_work(&req, new_id(), person, false).await.unwrap();
    registers::remind(&req, session, new_id(), chrono::Utc::now()).await.expect("back on the app");
}
