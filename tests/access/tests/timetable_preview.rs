//! The publish preview (feature 003 US4 T068; FR-013; quickstart V12; research R9): the slot diff by
//! `slot_key`, the teachers and groups it concerns, the counts of students and guardians, the session counts,
//! the blocking items and the warnings. The preview and the apply share one query path, so the counts the
//! office saw are what a publish does; the stored publication holds ids and counts, not person lists.

use std::collections::BTreeSet;

use access_tests::timetable::{add_slot, draft, new_slot, on_or_after, publish, run_windows, t};
use access_tests::{TestDb, new_id};
use chrono::{Duration, NaiveDate};
use db::timetable::audience::publication_audience;
use db::timetable::preview::{PublishInput, preview};
use db::timetable::slots::{self, SlotChange};
use db::timetable::{Refusal, today};
use domain::timetable::{BlockingCode, ChangeKind, Kind, WarningCode};
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use uuid::Uuid;

struct World {
    first: Uuid,
    keys: [Uuid; 3],
    today: NaiveDate,
    next: NaiveDate,
    end: NaiveDate,
}

/// R1 published from next Sunday with three slots, every window run.
async fn world(db: &TestDb) -> World {
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = today(&req).await.unwrap();
    let from = on_or_after(today + Duration::days(7), 7);
    let first = draft(&req, today, Kind::Regular, "الأسبوع", from, None, None).await.id;
    let a = new_slot(first, gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1));
    let b = new_slot(first, gid::SIDR_THIRD_A, 7, "10:00", "11:00", Some(staff::STAFF_SIDR_AMINA), Some(cal::SIDR_ROOM_1));
    let c = new_slot(first, gid::SIDR_ARABIC_BEGINNERS, 6, "10:00", "11:00", Some(staff::STAFF_SIDR_KHALED), Some(cal::SIDR_ROOM_3));
    let keys = [a.slot_key, b.slot_key, c.slot_key];
    for slot in [a, b, c] {
        add_slot(&req, today, slot).await;
    }
    publish(&req, first, today).await;
    req.commit().await.unwrap();
    let end: NaiveDate = db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0);
    run_windows(db, ids::SIDR, from, end).await;
    World { first, keys, today, next: from + Duration::days(14), end }
}

/// R2: cloned from R1, effective two weeks later, with one slot moved, one removed and one added.
async fn second(req: &db::context::Request<'_>, w: &World) -> Uuid {
    let draft = draft(req, w.today, Kind::Regular, "الأسبوع الجديد", w.next, None, Some(w.first)).await;
    let cloned = slots::list(&req.tx, draft.id, draft.effective_from).await.unwrap();
    let moved = cloned.iter().find(|s| s.slot_key == w.keys[0]).unwrap();
    slots::update(req, w.today, moved.id, moved.revision, &SlotChange { start_time: Some(t("09:00")), end_time: Some(t("10:00")), ..Default::default() }, (new_id(), new_id())).await.unwrap();
    let dropped = cloned.iter().find(|s| s.slot_key == w.keys[1]).unwrap();
    slots::remove(req, dropped.id, dropped.revision).await.unwrap();
    // Saturday afternoon for the Qur'an circle, taught by the afternoon teacher: outside nothing, but a new slot.
    add_slot(req, w.today, new_slot(draft.id, gid::SIDR_QURAN_CIRCLE, 6, "14:00", "15:00", Some(staff::STAFF_SIDR_SAID), Some(cal::SIDR_ROOM_QURAN))).await;
    draft.id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_preview_lists_the_diff_the_people_and_the_counts_and_changes_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let w = world(&db).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let draft_id = second(&req, &w).await;
    req.commit().await.unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sessions_before: i64 = db.owner.query_one("SELECT count(*) FROM sessions", &[]).await.unwrap().get(0);

    let plan = preview(&req, draft_id, w.today, &PublishInput::default()).await.unwrap();

    // The diff by slot_key: one changed, one removed, one added.
    let kinds: Vec<(ChangeKind, Option<Uuid>)> = plan.changes.iter().map(|c| (c.kind, Some(c.slot_key))).collect();
    assert_eq!(kinds.len(), 3, "{kinds:?}");
    let changed = plan.changes.iter().find(|c| c.kind == ChangeKind::Changed).unwrap();
    assert_eq!(changed.slot_key, w.keys[0]);
    assert_eq!((changed.before.as_ref().unwrap().start_time, changed.after.as_ref().unwrap().start_time), (t("08:00"), t("09:00")));
    assert_eq!(plan.changes.iter().find(|c| c.kind == ChangeKind::Removed).unwrap().slot_key, w.keys[1]);
    assert_eq!(plan.changes.iter().find(|c| c.kind == ChangeKind::Added).unwrap().group_id, gid::SIDR_QURAN_CIRCLE);
    assert_eq!(plan.replaces.as_ref().map(|r| r.id), Some(w.first));
    assert_eq!((plan.affected_from, plan.affected_to), (w.next, w.end));

    // The teachers and groups concerned: Amina (moved and removed slots) and Said; three groups.
    let teachers: BTreeSet<Uuid> = plan.teachers.iter().map(|n| n.id).collect();
    assert_eq!(teachers, BTreeSet::from([staff::STAFF_SIDR_AMINA, staff::STAFF_SIDR_SAID]));
    let groups: BTreeSet<Uuid> = plan.groups.iter().map(|n| n.id).collect();
    assert_eq!(groups, BTreeSet::from([gid::SIDR_FIRST_A, gid::SIDR_THIRD_A, gid::SIDR_QURAN_CIRCLE]));

    // Students on those rosters, and guardians linked to them, from an independent query (half-open ranges).
    let group_ids: Vec<Uuid> = groups.iter().copied().collect();
    let students: i64 = db
        .owner
        .query_one(
            "SELECT count(DISTINCT e.student_id) FROM group_enrolments e JOIN students s ON s.id = e.student_id AND s.status = 'enrolled' \
              WHERE e.group_id = ANY ($1) AND e.starts_on < $3 AND (e.ends_on IS NULL OR e.ends_on > $2)",
            &[&group_ids, &w.next, &w.end],
        )
        .await
        .unwrap()
        .get(0);
    let guardians: i64 = db
        .owner
        .query_one(
            "SELECT count(DISTINCT gl.guardian_id) FROM guardian_links gl \
              WHERE gl.student_id IN (SELECT e.student_id FROM group_enrolments e JOIN students s ON s.id = e.student_id AND s.status = 'enrolled' \
                                       WHERE e.group_id = ANY ($1) AND e.starts_on < $3 AND (e.ends_on IS NULL OR e.ends_on > $2)) \
                AND gl.starts_on < $3 AND (gl.ends_on IS NULL OR gl.ends_on > $2)",
            &[&group_ids, &w.next, &w.end],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!((plan.students, plan.guardians), (students, guardians));
    assert!(students >= 26, "the three rosters hold at least 26 distinct students: {students}");

    // Session counts: Sunday sessions of the moved slot are updated, the removed slot's are withdrawn, the new one's are created.
    assert!(plan.dry.counts.updated > 0 && plan.dry.counts.withdrawn > 0 && plan.dry.counts.created > 0, "{:?}", plan.dry);

    // Nothing was written: the draft is a draft, no session changed, no publication exists for it.
    assert_eq!(db.owner.query_one("SELECT status::text FROM timetables WHERE id = $1", &[&draft_id]).await.unwrap().get::<_, String>(0), "draft");
    assert_eq!(db.owner.query_one("SELECT count(*) FROM sessions", &[]).await.unwrap().get::<_, i64>(0), sessions_before);
    assert_eq!(db.owner.query_one("SELECT count(*) FROM timetable_publications WHERE kind = 'timetable' AND id <> (SELECT publication_id FROM timetables WHERE id = $1)", &[&w.first]).await.unwrap().get::<_, i64>(0), 0);

    // The same path as the apply: publishing the draft does what the preview counted.
    let counts = plan.dry.counts;
    drop(req);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let published = publish(&req, draft_id, w.today).await;
    assert_eq!(published.plan.dry, plan.dry);
    let publication = published.publication.clone();
    req.commit().await.unwrap();
    let ran = run_windows(&db, ids::SIDR, w.next + Duration::days(14), w.end).await;
    let mut done = published.first_window;
    done += ran;
    assert_eq!((done.created, done.updated, done.withdrawn, done.cancelled), (counts.created, counts.updated, counts.withdrawn, counts.cancelled));

    // The stored publication holds ids and counts, not person lists.
    assert_eq!(publication.affected_group_ids.iter().copied().collect::<BTreeSet<_>>(), groups);
    assert_eq!(publication.affected_staff_ids.iter().copied().collect::<BTreeSet<_>>(), teachers);
    assert_eq!((publication.count("students"), publication.count("guardians"), publication.count("teachers"), publication.count("groups")), (students, guardians, 2, 3));
    assert_eq!(publication.sessions("created"), counts.created);
    let raw: String = db.owner.query_one("SELECT summary::text FROM timetable_publications WHERE id = $1", &[&publication.id]).await.unwrap().get(0);
    let student_ids: Vec<Uuid> = db.owner.query("SELECT DISTINCT student_id FROM group_enrolments WHERE group_id = ANY ($1)", &[&group_ids]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(student_ids.iter().all(|s| !raw.contains(&s.to_string())), "the summary names no student: {raw}");
    // Feature 005 resolves the audience from the ids, at the time it asks.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let audience = publication_audience(&req.tx, publication.id).await.unwrap().unwrap();
    assert_eq!((audience.student_ids.len() as i64, audience.teacher_person_ids.len()), (students, 2));
    assert_eq!(audience.guardian_ids.len() as i64, guardians);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn blocking_items_and_warnings_are_listed_and_a_blocked_draft_is_not_published() {
    let Some(db) = TestDb::start().await else { return };
    let w = world(&db).await;
    // Khaled's assignment to the Arabic group has ended: the cloned slot he teaches is blocked.
    db.owner.execute("UPDATE teaching_assignments SET ends_on = starts_on, ended_reason = 'اختبار' WHERE staff_id = $1", &[&staff::STAFF_SIDR_KHALED]).await.unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let draft_id = second(&req, &w).await;

    let plan = preview(&req, draft_id, w.today, &PublishInput::default()).await.unwrap();
    assert_eq!(plan.check.blocking.len(), 1, "{:?}", plan.check.blocking);
    assert_eq!(plan.check.blocking[0].code, BlockingCode::TeacherNotAssigned);
    assert_eq!(plan.check.blocking[0].group_label, "العربية للمبتدئين");
    assert!(plan.check.warnings.iter().any(|w| w.code == WarningCode::TeacherOutsideAvailability), "Khaled works Sunday to Tuesday mornings only: {:?}", plan.check.warnings);

    let refused = db::timetable::publish::publish(&req, draft_id, new_id(), w.today, &PublishInput::default()).await;
    let Err(Refusal::PublicationBlocked(items)) = refused else { panic!("{refused:?}") };
    assert_eq!(items.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_off_changes_that_would_be_dropped_need_a_confirmation_and_the_kept_ones_are_counted() {
    let Some(db) = TestDb::start().await else { return };
    let w = world(&db).await;
    // A pinned room on one Sunday session of the moved slot (kept) and on one of the removed slot (orphaned).
    let kept_date = w.next + Duration::days(7);
    db.owner
        .execute("UPDATE sessions SET overridden = '{room}', room_id = $3 WHERE slot_key = $1 AND session_date = $2", &[&w.keys[0], &kept_date, &cal::SIDR_ROOM_2])
        .await
        .unwrap();
    db.owner
        .execute("UPDATE sessions SET overridden = '{room}', room_id = $3 WHERE slot_key = $1 AND session_date = $2", &[&w.keys[1], &kept_date, &cal::SIDR_ROOM_3])
        .await
        .unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let draft_id = second(&req, &w).await;
    req.commit().await.unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let plan = preview(&req, draft_id, w.today, &PublishInput::default()).await.unwrap();
    assert_eq!((plan.dry.kept_one_offs, plan.dry.orphaned_one_offs), (1, 1));
    drop(req);

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let refused = db::timetable::publish::publish(&req, draft_id, new_id(), w.today, &PublishInput::default()).await;
    assert!(matches!(refused, Err(Refusal::OrphanedOneOffs(1))), "{refused:?}");
    drop(req);
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let ok = db::timetable::publish::publish(&req, draft_id, new_id(), w.today, &PublishInput { replaces: None, confirm_withdrawn_one_offs: true }).await.unwrap();
    req.commit().await.unwrap();
    run_windows(&db, ids::SIDR, w.next + Duration::days(14), w.end).await;
    let _ = ok;
    // The pinned room of the kept session survives the new version; the moved time applies.
    let kept = db.owner.query_one("SELECT room_id, start_time FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&w.keys[0], &kept_date]).await.unwrap();
    assert_eq!((kept.get::<_, Uuid>(0), kept.get::<_, chrono::NaiveTime>(1)), (cal::SIDR_ROOM_2, t("09:00")));
    let orphan = db.owner.query_one("SELECT status::text FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&w.keys[1], &kept_date]).await.unwrap();
    assert_eq!(orphan.get::<_, String>(0), "withdrawn");
}
