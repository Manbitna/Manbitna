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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn from_photo_requires_a_sheet_and_is_frozen_after_submission() {
    let Some(db) = TestDb::start().await else { return };
    let sheet = printed(&db).await;
    let student: Uuid = db
        .owner
        .query_one("SELECT student_id FROM group_enrolments WHERE school_id = $1 AND group_id = $2 LIMIT 1", &[&ids::SIDR, &gid::SIDR_FIRST_A])
        .await
        .unwrap()
        .get(0);
    let session = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, current_date, TIME '08:00', TIME '09:00', $4, 'scheduled', 'one_off')",
            &[&session, &ids::SIDR, &gid::SIDR_FIRST_A, &staff::STAFF_SIDR_AMINA],
        )
        .await
        .unwrap();

    let mut app = db.app().await;

    // PaperSheetEvents.from_photo only allowed when kind = 'entered'.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = req
        .tx
        .execute(
            "INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, from_photo, actor_membership_id) \
             VALUES ($1, $2, $3, 'printed', true, $4)",
            &[&new_id(), &ids::SIDR, &sheet, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("from_photo must fail on printed event");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"));
    req.rollback().await.unwrap();

    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    paper::record_entered(&req, new_id(), sheet, true).await.unwrap();
    req.commit().await.unwrap();

    // ProgressRecords.from_photo requires sheet_id.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = req
        .tx
        .execute(
            "INSERT INTO progress_preferences (school_id, id, student_id, unit, verse_group_size, actor_membership_id, from_photo) \
             VALUES ($1, $2, $3, 2, 1, $4, true)",
            &[&ids::SIDR, &new_id(), &student, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("from_photo must fail without sheet_id on progress_preferences");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"));
    req.rollback().await.unwrap();

    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = req
        .tx
        .execute(
            "INSERT INTO progress_lessons (school_id, id, root_id, student_id, from_pos, to_pos, taught_on, kind, errors, prompts, target, voided, actor_membership_id, from_photo) \
             VALUES ($1, $2, $2, $3, 1000, 1005, current_date, 'new', 0, 0, 0, false, $4, true)",
            &[&ids::SIDR, &new_id(), &student, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("from_photo must fail without sheet_id on progress_lessons");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"));
    req.rollback().await.unwrap();

    // Registers.from_photo forbidden while in_progress and without sheet_id.
    let reg = new_id();
    let due: chrono::DateTime<chrono::Utc> = chrono::Utc::now() + chrono::Duration::hours(1);
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = req
        .tx
        .execute(
            "INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, status, revision, due_at, created_by, from_photo) \
             VALUES ($1, $2, $3, $4, current_date, 'session', 'in_progress', 1, $5, $6, true)",
            &[&reg, &ids::SIDR, &session, &gid::SIDR_FIRST_A, &due, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("from_photo must fail while in_progress");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"));
    req.rollback().await.unwrap();

    // Submit through sync_batch with from_photo = true, then verify guard freezes it.
    let now = chrono::Utc::now();
    let roster: Vec<Uuid> = db
        .owner
        .query("SELECT student_id FROM group_enrolments WHERE school_id = $1 AND group_id = $2 AND ends_on IS NULL", &[&ids::SIDR, &gid::SIDR_FIRST_A])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let batch = new_id();
    let ops = roster
        .iter()
        .map(|sid| registers::MarkOpInput { op_id: new_id(), student_id: *sid, mark: Some(domain::attendance::Mark::Present), from_mark: None, marked_at: now })
        .collect();
    registers::sync_batch(
        &req,
        &registers::SyncBatchInput {
            session_id: session,
            batch_id: batch,
            new_register_id: reg,
            ops,
            submit: Some(registers::SubmitInput { submitted_at: now, student_ids: roster, late_reason: None }),
            now,
            sheet: Some(registers::SheetSource { id: sheet, quiet: false, from_photo: true }),
        },
    )
    .await
    .unwrap();
    let view = registers::get_register(&req.tx, ids::MEMBERSHIP_SIDR_DIRECTOR, domain::Role::Director, session, now).await.unwrap();
    assert_eq!(view.sheet_source, Some(registers::RegisterSheetInfo { number: 1, from_photo: true }));

    // Teacher (non-office) must never see sheet_source.
    let teacher_view = registers::get_register(&req.tx, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, domain::Role::Teacher, session, now).await.unwrap();
    assert_eq!(teacher_view.sheet_source, None);

    let err = req
        .tx
        .execute("UPDATE registers SET from_photo = false WHERE id = $1", &[&reg])
        .await
        .expect_err("app.registers_guard must freeze from_photo after submit");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paper_phase5_db_helpers_respect_school_and_from_photo() {
    let Some(db) = TestDb::start().await else { return };
    let sheet = printed(&db).await;
    let student: Uuid = db
        .owner
        .query_one("SELECT student_id FROM group_enrolments WHERE school_id = $1 AND group_id = $2 AND ends_on IS NULL LIMIT 1", &[&ids::SIDR, &gid::SIDR_FIRST_A])
        .await
        .unwrap()
        .get(0);
    let term_id: Uuid = db.owner.query_one("SELECT id FROM terms WHERE school_id = $1 ORDER BY starts_on LIMIT 1", &[&ids::SIDR]).await.unwrap().get(0);
    let today: chrono::NaiveDate = db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // Choices default and update + tenant isolation.
    let defaults = paper::choices(&req.tx).await.unwrap();
    assert_eq!(defaults[0], domain::paper::DEFAULT_CHOICES[0]);
    let mut custom = defaults.clone();
    custom[0] = "المثابرة".into();
    paper::set_choices(&req, new_id(), &custom).await.unwrap();
    assert_eq!(paper::choices(&req.tx).await.unwrap()[0], "المثابرة");

    // Create exercise & record hand-in with from_photo = true.
    let ex_id = new_id();
    db::progress::create_from_sheet(
        &req,
        sheet,
        true,
        gid::SIDR_FIRST_A,
        &[db::progress::SheetExercise { id: ex_id, title: "تمرين تجريبي".into(), subject: "فقه".into(), due_on: today }],
    )
    .await
    .unwrap();
    let count = db::progress::hand_in_many(&req, sheet, true, gid::SIDR_FIRST_A, &[(new_id(), ex_id, student)]).await.unwrap();
    assert_eq!(count, 1);
    let received = db::progress::received_of(&req.tx, &[ex_id]).await.unwrap();
    assert_eq!(received, vec![(ex_id, student)]);
    // Repeating hand-in changes nothing.
    assert_eq!(db::progress::hand_in_many(&req, sheet, true, gid::SIDR_FIRST_A, &[(new_id(), ex_id, student)]).await.unwrap(), 0);

    // Term note & goals with from_photo = true.
    db::progress::write_notes(
        &req,
        sheet,
        true,
        term_id,
        &[(new_id(), student, db::progress::Note { feedback: "أحسن في: المثابرة".into(), home_activity: "قراءة".into() })],
    )
    .await
    .unwrap();
    db::progress::set_goals_from_sheet(
        &req,
        sheet,
        true,
        domain::progress::PeriodKind::Term,
        &[(new_id(), student, domain::progress::Goals { new: 4, revision: 8 })],
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    // Another school never sees Sidr's custom choices.
    let mut app_other = db.app().await;
    let req_other = db.act_as(&mut app_other, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(paper::choices(&req_other.tx).await.unwrap()[0], domain::paper::DEFAULT_CHOICES[0]);
}

/// 068 FR-013: the teachers tab's groups are the school's own, whoever is asked about.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teachers_classes_are_read_in_their_school_only() {
    let Some(db) = TestDb::start().await else { return };
    for (membership, sees) in [(ids::MEMBERSHIP_SIDR_DIRECTOR, true), (ids::MEMBERSHIP_NOUR_DIRECTOR, false)] {
        let mut app = db.app().await;
        let req = db.act_as(&mut app, membership).await;
        let found = paper::teacher_classes(&req.tx, &[staff::STAFF_SIDR_AMINA], req.actor.school.today).await.unwrap();
        assert_eq!(!found.is_empty(), sees, "{found:?}");
    }
}
