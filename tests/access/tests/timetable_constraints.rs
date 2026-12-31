//! The database and the repository refuse what a timetable must not hold (feature 003 US4 T065; FR-011,
//! FR-012; quickstart V8 to V10 and V26; research R3, R7, R13).
//!
//! The three exclusion constraints on slots and on sessions, half-open and deferred where the data model
//! says so; `teacher_inactive`, `teacher_not_assigned` and `outside_teaching_days` (blocking), and the
//! warnings that never block; the freeze of a version that is not a draft; one draft regular version at a
//! time; a special version's last day; published versions of one kind that never overlap; stale revisions;
//! and a slot edit that waits for a publish and is then refused.

use access_tests::timetable::{add_slot, draft, new_slot, on_or_after, owner_change, publish, published_sidr_week, t};
use access_tests::{TestDb, new_id, sqlstate};
use db::timetable::preview::PublishInput;
use db::timetable::slots::{self, SlotChange};
use db::timetable::{Refusal, today, versions};
use domain::timetable::{ClashResource, Kind, WarningCode};
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use uuid::Uuid;

fn constraint(e: &tokio_postgres::Error) -> String {
    e.as_db_error().and_then(|d| d.constraint()).unwrap_or_default().to_string()
}

/// A special draft written as the owner (`special` needs no other draft rule), for the SQL-level tests.
async fn owner_timetable(db: &TestDb, status: &str) -> Uuid {
    let id = new_id();
    db.owner
        .execute(
            "INSERT INTO timetables (id, school_id, kind, label, status, effective_from, effective_to, created_by, published_by, published_at) \
             VALUES ($1, $2, 'special', 'اختبار', $3::text::timetable_status, current_date + 7, current_date + 14, $4, \
                     CASE WHEN $3 = 'draft' THEN NULL ELSE $4::uuid END, CASE WHEN $3 = 'draft' THEN NULL ELSE now() END)",
            &[&id, &ids::SIDR, &status, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    id
}

async fn owner_slot(db: &TestDb, timetable: Uuid, group: Uuid, start: &str, end: &str, teacher: Option<Uuid>, room: Option<Uuid>) -> Result<u64, tokio_postgres::Error> {
    db.owner
        .execute(
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by) \
             VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, 7, $4::text::time, $5::text::time, $6, $7, $8, $8)",
            &[&ids::SIDR, &timetable, &group, &start, &end, &teacher, &room, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
}

// ---------------------------------------------------------------------------------------------
// The exclusion constraints

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_three_slot_constraints_refuse_a_group_a_room_and_a_teacher_booked_twice_and_accept_nine_after_nine() {
    let Some(db) = TestDb::start().await else { return };
    let tt = owner_timetable(&db, "draft").await;
    owner_slot(&db, tt, gid::SIDR_FIRST_A, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1)).await.unwrap();

    let group = owner_slot(&db, tt, gid::SIDR_FIRST_A, "08:30", "09:30", Some(staff::STAFF_SIDR_HIND), Some(cal::SIDR_ROOM_2)).await.unwrap_err();
    assert_eq!((sqlstate(&group).as_deref(), constraint(&group).as_str()), (Some("23P01"), "slots_group_excl"));
    let room = owner_slot(&db, tt, gid::SIDR_THIRD_A, "08:30", "09:30", Some(staff::STAFF_SIDR_HIND), Some(cal::SIDR_ROOM_1)).await.unwrap_err();
    assert_eq!((sqlstate(&room).as_deref(), constraint(&room).as_str()), (Some("23P01"), "slots_room_excl"));
    let teacher = owner_slot(&db, tt, gid::SIDR_THIRD_A, "08:30", "09:30", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_2)).await.unwrap_err();
    assert_eq!((sqlstate(&teacher).as_deref(), constraint(&teacher).as_str()), (Some("23P01"), "slots_teacher_excl"));

    // 09:00 after 09:00 is accepted: the ranges are half-open.
    owner_slot(&db, tt, gid::SIDR_FIRST_A, "09:00", "10:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1)).await.unwrap();
    // A removed slot books nothing.
    db.owner.execute("UPDATE timetable_slots SET removed_at = now() WHERE timetable_id = $1 AND start_time = '09:00'", &[&tt]).await.unwrap();
    owner_slot(&db, tt, gid::SIDR_FIRST_A, "09:00", "10:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1)).await.unwrap();
}

async fn owner_session(db: &TestDb, group: Uuid, start: &str, end: &str, teacher: Uuid, room: Uuid) -> Uuid {
    let id = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source) \
             VALUES ($1, $2, $3, current_date + 30, $4::text::time, $5::text::time, $6, $7, 'one_off')",
            &[&id, &ids::SIDR, &group, &start, &end, &teacher, &room],
        )
        .await
        .unwrap();
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_session_constraints_are_deferred_so_a_swap_in_one_statement_commits_and_a_real_clash_fails_at_commit() {
    let Some(db) = TestDb::start().await else { return };
    // Two sessions of one teacher and one room, back to back: 08:00 and 09:00.
    let a = owner_session(&db, gid::SIDR_FIRST_A, "08:00", "09:00", staff::STAFF_SIDR_AMINA, cal::SIDR_ROOM_1).await;
    let b = owner_session(&db, gid::SIDR_THIRD_A, "09:00", "10:00", staff::STAFF_SIDR_AMINA, cal::SIDR_ROOM_1).await;

    // Swapping their times in one statement passes through an overlap and commits.
    let mut owner = db.owner_connection().await;
    let tx = owner.transaction().await.unwrap();
    tx.execute(
        "UPDATE sessions SET start_time = CASE id WHEN $1 THEN '09:00'::time ELSE '08:00'::time END, \
                             end_time = CASE id WHEN $1 THEN '10:00'::time ELSE '09:00'::time END WHERE id = ANY ($2)",
        &[&a, &vec![a, b]],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let starts: Vec<(Uuid, String)> = db
        .owner
        .query("SELECT id, start_time::text FROM sessions WHERE id = ANY ($1) ORDER BY id", &[&vec![a, b]])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert!(starts.contains(&(a, "09:00:00".to_string())) && starts.contains(&(b, "08:00:00".to_string())), "{starts:?}");

    // An overlap that is still there at commit is refused, naming the constraint of the resource.
    let tx = owner.transaction().await.unwrap();
    tx.execute("UPDATE sessions SET start_time = '09:30', end_time = '10:30' WHERE id = $1", &[&b]).await.unwrap();
    let refused = tx.commit().await.unwrap_err();
    assert_eq!(sqlstate(&refused).as_deref(), Some("23P01"));
    assert!(constraint(&refused).starts_with("sessions_"), "{}", constraint(&refused));
}

// ---------------------------------------------------------------------------------------------
// The repository's rules

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_clash_is_refused_naming_what_is_booked_and_when_and_back_to_back_is_accepted() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let tt = draft(&req, today, Kind::Regular, "الأسبوع", today + chrono::Duration::days(7), None, None).await;

    add_slot(&req, today, new_slot(tt.id, gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1))).await;

    // Amina again, at 08:30, for another group: refused, and the answer names her and the booking.
    let teacher = slots::create(&req, today, &new_slot(tt.id, gid::SIDR_THIRD_A, 7, "08:30", "09:30", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_2))).await;
    let Err(Refusal::SlotClash(rows)) = teacher else { panic!("{teacher:?}") };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].resource, ClashResource::Teacher);
    assert!(rows[0].resource_name.contains("أمينة"), "{}", rows[0].resource_name);
    assert_eq!((rows[0].group_label.as_str(), rows[0].weekday, rows[0].start, rows[0].end), ("الأولى أ", 7, t("08:00"), t("09:00")));
    // One room twice.
    let room = slots::create(&req, today, &new_slot(tt.id, gid::SIDR_THIRD_A, 7, "08:30", "09:30", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1))).await;
    let Err(Refusal::SlotClash(rows)) = room else { panic!("{room:?}") };
    assert!(rows.iter().any(|c| c.resource == ClashResource::Room && c.resource_name == "غرفة ١"), "{rows:?}");
    // One group twice.
    let group = slots::create(&req, today, &new_slot(tt.id, gid::SIDR_FIRST_A, 7, "08:59", "09:30", None, None)).await;
    let Err(Refusal::SlotClash(rows)) = group else { panic!("{group:?}") };
    assert_eq!(rows[0].resource, ClashResource::Group);

    // 09:00 straight after 09:00 is accepted, with the same teacher and room.
    let next = add_slot(&req, today, new_slot(tt.id, gid::SIDR_FIRST_A, 7, "09:00", "10:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1))).await;
    assert_eq!(next.slot.revision, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_who_has_left_is_not_assigned_or_on_a_day_outside_the_programme_is_refused() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    // Nadia's stint ends five weeks ahead; a version that starts after that finds her inactive.
    let late = draft(&req, today, Kind::Regular, "بعد المغادرة", today + chrono::Duration::days(40), None, None).await;
    let inactive = slots::create(&req, today, &new_slot(late.id, gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_NADIA), None)).await;
    assert!(matches!(inactive, Err(Refusal::TeacherInactive)), "{inactive:?}");
    versions::discard(&req, late.id, None).await.unwrap();

    let tt = draft(&req, today, Kind::Regular, "الأسبوع", today + chrono::Duration::days(7), None, None).await;
    // Hind teaches no group: not assigned.
    let unassigned = slots::create(&req, today, &new_slot(tt.id, gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_HIND), None)).await;
    assert!(matches!(unassigned, Err(Refusal::TeacherNotAssigned)), "{unassigned:?}");
    // A full-time class on a Friday (a weekend day of the school) is outside its programme's days.
    let friday = slots::create(&req, today, &new_slot(tt.id, gid::SIDR_FIRST_A, 5, "08:00", "09:00", None, None)).await;
    assert!(matches!(friday, Err(Refusal::OutsideTeachingDays)), "{friday:?}");
    // The Arabic programme teaches on Saturday (6).
    let saturday = add_slot(&req, today, new_slot(tt.id, gid::SIDR_ARABIC_BEGINNERS, 6, "10:00", "11:00", Some(staff::STAFF_SIDR_KHALED), None)).await;
    assert_eq!(saturday.slot.group_label, "العربية للمبتدئين");
    // Nothing was written for the refused ones.
    assert_eq!(slots::list(&req.tx, tt.id, tt.effective_from).await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn warnings_never_block_availability_student_overlaps_and_missing_teacher_or_room() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let tt = draft(&req, today, Kind::Regular, "الأسبوع", today + chrono::Duration::days(7), None, None).await;

    // Khaled is available Sunday to Tuesday mornings; Saturday 09:00 is outside, and the slot saves.
    let outside = add_slot(&req, today, new_slot(tt.id, gid::SIDR_ARABIC_BEGINNERS, 6, "09:00", "10:00", Some(staff::STAFF_SIDR_KHALED), Some(cal::SIDR_ROOM_2))).await;
    let codes: Vec<WarningCode> = outside.warnings.iter().map(|w| w.code).collect();
    assert!(codes.contains(&WarningCode::TeacherOutsideAvailability), "{codes:?}");
    assert!(!codes.contains(&WarningCode::NoTeacher) && !codes.contains(&WarningCode::NoRoom), "{codes:?}");

    // No teacher and no room: two warnings.
    let bare = add_slot(&req, today, new_slot(tt.id, gid::SIDR_SECOND_B, 7, "08:00", "09:00", None, None)).await;
    let codes: Vec<WarningCode> = bare.warnings.iter().map(|w| w.code).collect();
    assert!(codes.contains(&WarningCode::NoTeacher) && codes.contains(&WarningCode::NoRoom), "{codes:?}");

    // «الأولى أ» and «الثالثة أ» share ten students (the fixtures overlap on purpose): two slots at the same
    // time are saved, with the count.
    add_slot(&req, today, new_slot(tt.id, gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1))).await;
    let overlap = add_slot(&req, today, new_slot(tt.id, gid::SIDR_THIRD_A, 7, "08:30", "09:30", None, Some(cal::SIDR_ROOM_3))).await;
    let student = overlap.warnings.iter().find(|w| w.code == WarningCode::StudentOverlap).expect("a student overlap");
    assert_eq!(student.student_count, Some(10), "{:?}", overlap.warnings);
    assert_eq!(student.slot_ids.len(), 2);
}

// ---------------------------------------------------------------------------------------------
// Versions

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_version_that_is_not_a_draft_cannot_be_edited_one_draft_regular_at_a_time_and_a_special_needs_its_last_day() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let from = on_or_after(today + chrono::Duration::days(7), 7);
    let tt = draft(&req, today, Kind::Regular, "الأسبوع", from, None, None).await;
    let slot = add_slot(&req, today, new_slot(tt.id, gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1))).await.slot;
    req.commit().await.unwrap();

    // One draft regular version at a time (the unique violation spends the transaction: a request of its own).
    let mut other = db.app().await;
    let second_req = db.act_as(&mut other, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let second = versions::create(&second_req, today, &versions::NewTimetable { id: new_id(), kind: Kind::Regular, label: "ثانية".into(), effective_from: from, effective_to: None, clone_from: None }).await;
    assert!(matches!(second, Err(Refusal::DraftExists)), "{second:?}");
    drop(second_req);
    let mut again = db.app().await;
    let req = db.act_as(&mut again, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // A special version needs its last day, and the first day is never in the past.
    let open = versions::create(&req, today, &versions::NewTimetable { id: new_id(), kind: Kind::Special, label: "رمضان".into(), effective_from: from, effective_to: None, clone_from: None }).await;
    assert!(matches!(open, Err(Refusal::Invalid("effective_to", _))), "{open:?}");
    let past = versions::create(&req, today, &versions::NewTimetable { id: new_id(), kind: Kind::Special, label: "رمضان".into(), effective_from: today - chrono::Duration::days(1), effective_to: Some(today), clone_from: None }).await;
    assert!(matches!(past, Err(Refusal::EffectiveDateInPast)), "{past:?}");

    // Published, the version and its slots are frozen: the repository says so, and so does the trigger.
    let published = publish(&req, tt.id, today).await;
    assert_eq!(published.timetable.status, "published");
    let moved = slots::update(&req, today, slot.id, slot.revision, &SlotChange { start_time: Some(t("10:00")), end_time: Some(t("11:00")), ..Default::default() }, (new_id(), new_id())).await;
    assert!(matches!(moved, Err(Refusal::NotADraft)), "{moved:?}");
    assert!(matches!(slots::remove(&req, slot.id, slot.revision).await, Err(Refusal::NotADraft)));
    assert!(matches!(versions::update(&req, today, tt.id, &Default::default()).await, Err(Refusal::NotADraft)));
    assert!(matches!(versions::discard(&req, tt.id, None).await, Err(Refusal::NotADraft)));
    req.commit().await.unwrap();
    let direct = db.owner.execute("UPDATE timetable_slots SET start_time = '10:00', end_time = '11:00' WHERE id = $1", &[&slot.id]).await.unwrap_err();
    assert_eq!(constraint(&direct), "timetable_slots_draft_only");
    let direct = db.owner.execute("UPDATE timetables SET label = 'x' WHERE id = $1", &[&tt.id]).await.unwrap_err();
    assert_eq!(constraint(&direct), "timetables_frozen");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn published_versions_of_one_kind_never_overlap() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let day = |n: i64| today + chrono::Duration::days(n);
    let a = draft(&req, today, Kind::Special, "أ", day(10), Some(day(20)), None).await;
    publish(&req, a.id, today).await;
    let b = draft(&req, today, Kind::Special, "ب", day(15), Some(day(25)), None).await;
    let refused = db::timetable::publish::publish(&req, b.id, new_id(), today, &PublishInput::default()).await;
    // The refusal leaves the transaction spent: this is the answer a page would show.
    assert!(matches!(refused, Err(Refusal::TimetableOverlap)), "{refused:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stale_revision_is_refused_and_a_slot_edit_during_a_publish_waits_and_is_then_refused() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let from = on_or_after(today + chrono::Duration::days(7), 7);
    let tt = draft(&req, today, Kind::Regular, "الأسبوع", from, None, None).await;
    let slot = add_slot(&req, today, new_slot(tt.id, gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1))).await.slot;
    req.commit().await.unwrap();

    // Two office users read revision 1; the first saves, the second is stale.
    let mut a = db.app().await;
    let first = db.act_as(&mut a, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let moved = slots::update(&first, today, slot.id, 1, &SlotChange { start_time: Some(t("09:00")), end_time: Some(t("10:00")), ..Default::default() }, (new_id(), new_id())).await.unwrap();
    assert_eq!(moved.slot.revision, 2);
    let stale = slots::update(&first, today, slot.id, 1, &SlotChange { room_id: Some(Some(cal::SIDR_ROOM_2)), ..Default::default() }, (new_id(), new_id())).await;
    assert!(matches!(stale, Err(Refusal::StaleRevision)), "{stale:?}");
    assert!(matches!(slots::remove(&first, slot.id, 1).await, Err(Refusal::StaleRevision)));
    first.commit().await.unwrap();

    // One publishes while the other adds a slot: the add waits for the publish and is then refused.
    let mut publisher = db.app().await;
    let publishing = db.act_as(&mut publisher, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    publish(&publishing, tt.id, today).await;
    let mut other = db.app().await;
    let waiting = async {
        let edit = db.act_as(&mut other, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        slots::create(&edit, today, &new_slot(tt.id, gid::SIDR_THIRD_A, 7, "10:00", "11:00", None, None)).await
    };
    let committing = async move {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        publishing.commit().await.unwrap();
    };
    let (edited, ()) = tokio::join!(waiting, committing);
    assert!(matches!(edited, Err(Refusal::NotADraft)), "{edited:?}");
}

// ---------------------------------------------------------------------------------------------
// 066: dated rows of a published timetable

/// Adds a row of `key` to a published timetable from `from`, copying the slot `of` and moving it to `weekday`.
async fn dated_row(db: &TestDb, of: Uuid, key_of: Option<Uuid>, weekday: i16, from: chrono::NaiveDate, change: Option<Uuid>) -> Result<u64, tokio_postgres::Error> {
    db.owner
        .execute(
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by, valid_from, change_id) \
             SELECT app.uuid_v7(), school_id, timetable_id, coalesce($2, app.uuid_v7()), group_id, $3, start_time, end_time, teacher_id, room_id, created_by, updated_by, $4, $5 \
               FROM timetable_slots WHERE id = $1",
            &[&of, &key_of, &weekday, &from, &change],
        )
        .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_published_slot_is_only_ended_from_a_date_and_followed_by_another_row() {
    let Some(db) = TestDb::start().await else { return };
    let (tt, keys, from, today_) = published_sidr_week(&db, 7).await;
    let slot: Uuid = db.owner.query_one("SELECT id FROM timetable_slots WHERE timetable_id = $1 AND slot_key = $2", &[&tt, &keys["first_sun"]]).await.unwrap().get(0);
    let change = owner_change(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let day = from + chrono::Duration::days(14);

    // Without a change record, or dated before today, nothing is added; nothing is edited or removed.
    for refused in [
        dated_row(&db, slot, None, 2, day, None).await,
        dated_row(&db, slot, None, 2, today_ - chrono::Duration::days(1), Some(change)).await,
        db.owner.execute("UPDATE timetable_slots SET valid_to = $2, closed_by_change_id = $3 WHERE id = $1", &[&slot, &(today_ - chrono::Duration::days(1)), &change]).await,
        db.owner.execute("UPDATE timetable_slots SET valid_to = $2, closed_by_change_id = $3, start_time = '12:00', end_time = '13:00' WHERE id = $1", &[&slot, &day, &change]).await,
        db.owner.execute("DELETE FROM timetable_slots WHERE id = $1", &[&slot]).await,
    ] {
        let e = refused.unwrap_err();
        assert!(matches!(constraint(&e).as_str(), "timetable_slots_draft_only" | "timetable_slots_added_by"), "{e:?}");
    }

    // Two rows of one slot cannot hold on the same day.
    let twice = dated_row(&db, slot, Some(keys["first_sun"]), 2, day, Some(change)).await.unwrap_err();
    assert_eq!(constraint(&twice), "timetable_slots_slot_key");

    // The application role ends the row from a date, and the new row follows it.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    req.tx.execute("UPDATE timetable_slots SET valid_to = $2, closed_by_change_id = $3 WHERE id = $1", &[&slot, &day, &change]).await.unwrap();
    req.commit().await.unwrap();
    // A booking twice that starts only in a later week is refused: the group has Monday 08:00 already.
    let later = dated_row(&db, slot, Some(keys["first_sun"]), 1, day, Some(change)).await.unwrap_err();
    assert_eq!((sqlstate(&later).as_deref(), constraint(&later).as_str()), (Some("23P01"), "slots_group_excl"));
    dated_row(&db, slot, Some(keys["first_sun"]), 2, day, Some(change)).await.unwrap();
    // An end date only moves earlier.
    let reopened = db.owner.execute("UPDATE timetable_slots SET valid_to = $2 WHERE id = $1", &[&slot, &(day + chrono::Duration::days(7))]).await.unwrap_err();
    assert_eq!(constraint(&reopened), "timetable_slots_draft_only");

    // Every week after the date has the lesson on Tuesday, every week before it on Sunday.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let dates: Vec<chrono::NaiveDate> = req
        .tx
        .query("SELECT session_date FROM app.desired_sessions($1, $2) WHERE slot_key = $3 ORDER BY 1", &[&from, &(day + chrono::Duration::days(7)), &keys["first_sun"]])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(dates, vec![from, from + chrono::Duration::days(7), day + chrono::Duration::days(2)]);
}
