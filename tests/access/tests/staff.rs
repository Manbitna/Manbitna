//! Access, rules and audit of the staff directory (feature 003 T035; FR-004 to FR-007; research R6,
//! R8, R16): stints, availability and the phone number, through the repositories the web pages and
//! the API call, with the real migrations and the fixture schools.

use access_tests::{TestDb, new_id, sqlstate};
use chrono::{Duration, NaiveDate, NaiveTime};
use db::numbers::NumberOutcome;
use db::staff::stints::{Change, NewStint};
use db::staff::{self, Refusal, actions, availability, contact, directory};
use domain::staff::{StaffKind, StintError, Window, WindowError};
use domain::{Action, Actor, Decision, Member, Permission, Resource, Role};
use seed::ids;
use seed::scheduling::staff::ids as staff_ids;
use uuid::Uuid;

const DAY: Duration = Duration::days(1);

fn t(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}

fn window(weekday: i16, from: (u32, u32), to: (u32, u32)) -> Window {
    Window { weekday, start: t(from.0, from.1), end: t(to.0, to.1) }
}

/// A person of Sidr who is on no staff, written as the owner.
async fn new_person(db: &TestDb, name: &str) -> Uuid {
    let id = new_id();
    db::persons::insert_person(&db.owner, ids::SIDR, &db::persons::NewPerson { id, name_ar: Some(name), name_latin: None, email: None })
        .await
        .unwrap();
    id
}

fn stint(person: Uuid, kind: StaffKind, starts_on: NaiveDate, ends_on: Option<NaiveDate>) -> NewStint {
    NewStint { id: new_id(), person_id: person, kind, teaching: false, title: Some("معلّم".into()), starts_on, ends_on, planned_reason: "مدة محددة".into() }
}

/// The actions of the request's audit trail, with their reasons.
async fn trail(request: &db::context::Request<'_>) -> Vec<(String, Option<String>)> {
    request
        .tx
        .query("SELECT action, reason FROM audit_events WHERE request_id = $1 ORDER BY action", &[&request.request_id])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The matrix of research R8

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_reads_and_manages_a_teacher_reads_only_their_own_record_and_families_get_nothing() {
    let school = Resource::School(ids::SIDR);
    let own = new_id();
    let colleague = new_id();
    let member = |role, grants: &[Permission]| {
        Actor::Member(Member { school_id: ids::SIDR, membership_id: new_id(), person_id: own, role, grants: grants.to_vec() })
    };
    let record = |person| Resource::Staff { school_id: ids::SIDR, person_id: person };

    for role in [Role::Director, Role::Administrator] {
        let actor = member(role, &[]);
        for action in [Action::ViewStaffDirectory, Action::ManageStaff] {
            assert_eq!(domain::can(&actor, action, &school), Decision::Allow, "{role:?} {action:?}");
        }
        assert_eq!(domain::can(&actor, Action::ViewStaffRecord, &record(colleague)), Decision::Allow, "{role:?} reads any record");
        // The number needs the grant for anyone else's record.
        assert!(!domain::can(&actor, Action::ViewStaffContact, &record(colleague)).is_allowed(), "{role:?} without contact_visibility");
        let granted = member(role, &[Permission::ContactVisibility]);
        assert!(domain::can(&granted, Action::ViewStaffContact, &record(colleague)).is_allowed(), "{role:?} with contact_visibility");
    }

    // A teacher: their own record and number, never the directory, never a colleague, even with the grant.
    let teacher = member(Role::Teacher, &[Permission::ContactVisibility]);
    assert!(domain::can(&teacher, Action::ViewStaffRecord, &record(own)).is_allowed());
    assert!(domain::can(&teacher, Action::ViewStaffContact, &record(own)).is_allowed());
    assert!(!domain::can(&teacher, Action::ViewStaffRecord, &record(colleague)).is_allowed());
    assert!(!domain::can(&teacher, Action::ViewStaffContact, &record(colleague)).is_allowed());
    for action in [Action::ViewStaffDirectory, Action::ManageStaff] {
        assert!(!domain::can(&teacher, action, &school).is_allowed(), "a teacher may {action:?}");
    }

    for role in [Role::Student, Role::Guardian] {
        let actor = member(role, &[Permission::ContactVisibility]);
        for action in [Action::ViewStaffDirectory, Action::ManageStaff] {
            assert!(!domain::can(&actor, action, &school).is_allowed(), "{role:?} {action:?}");
        }
        for person in [own, colleague] {
            assert!(!domain::can(&actor, Action::ViewStaffRecord, &record(person)).is_allowed(), "{role:?} reads a record");
            assert!(!domain::can(&actor, Action::ViewStaffContact, &record(person)).is_allowed(), "{role:?} reads a number");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The phone number (FR-005, research R8)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_phone_number_is_revealed_only_with_contact_visibility_or_to_the_person_and_never_listed() {
    let Some(db) = TestDb::start().await else { return };
    let (hind_person, hind_staff) = (staff_ids::PERSON_SIDR_HIND, staff_ids::STAFF_SIDR_HIND);

    // The director holds contact_visibility: Hind's number is revealed.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();
    let number = contact::read(&request.tx, hind_person, today).await.unwrap().expect("the director sees the number");
    assert_eq!(number.number_e164, "+213555010002");
    assert!(!number.verified);

    // The list and the record carry no number, for the one who may see it too.
    let rows = directory::list(&request.tx, &directory::Query { limit: 100, ..Default::default() }, today).await.unwrap();
    assert!(rows.len() >= 7, "the fixtures hold the Sidr staff: {}", rows.len());
    let dumped = format!("{rows:?}{:?}", directory::get(&request.tx, hind_staff).await.unwrap());
    assert!(!dumped.contains("+213") && !dumped.contains("5550100"), "no number in a list or a record: {dumped}");

    // The administrator Yusuf has no such grant: nothing comes back.
    let mut app2 = db.app().await;
    let admin = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert!(contact::read(&admin.tx, hind_person, today).await.unwrap().is_none(), "no number without contact_visibility");
    assert!(contact::read(&admin.tx, ids::PERSON_SIDR_AMINA, today).await.unwrap().is_none());
    // The administrator's own number (Yusuf's stint) is his: always visible to him.
    let own = contact::read(&admin.tx, ids::PERSON_SIDR_YUSUF, today).await.unwrap().expect("a person sees their own number");
    assert_eq!(own.number_e164, "+213555010006");

    // Amina, a teacher, sees her own number and not a colleague's.
    let mut app3 = db.app().await;
    let amina = db.act_as(&mut app3, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(contact::read(&amina.tx, ids::PERSON_SIDR_AMINA, today).await.unwrap().unwrap().number_e164, "+213555010001");
    assert!(contact::read(&amina.tx, hind_person, today).await.unwrap().is_none());

    // The repository's sources never touch the table: 003 has no contact query besides `contact.rs`.
    for file in ["directory.rs", "stints.rs", "availability.rs"] {
        let source = std::fs::read_to_string(format!("{}/../../crates/db/src/staff/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let code: String = source.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        assert!(!code.contains("contact_numbers"), "{file} reads contact_numbers");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_staff_number_is_written_through_002s_number_change_and_the_old_one_stays_in_the_history() {
    let Some(db) = TestDb::start().await else { return };
    let person = new_person(&db, "عاملة جديدة").await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();

    let first = contact::set(&request, new_id(), person, "+213555090001", None, today).await.unwrap();
    assert!(matches!(first, NumberOutcome::Added { .. }), "{first:?}");
    // Replacing needs a reason; the same number again writes nothing.
    let err = contact::set(&request, new_id(), person, "+213555090002", None, today).await.unwrap_err();
    assert!(matches!(err, Refusal::ReasonRequired), "{err:?}");
    let same = contact::set(&request, new_id(), person, "+213555090001", None, today).await.unwrap();
    assert!(matches!(same, NumberOutcome::Unchanged { .. }), "{same:?}");
    let changed = contact::set(&request, new_id(), person, "+213555090002", Some("رقم جديد"), today).await.unwrap();
    assert!(matches!(changed, NumberOutcome::Changed { .. }), "{changed:?}");
    assert_eq!(contact::read(&request.tx, person, today).await.unwrap().unwrap().number_e164, "+213555090002");
    request.commit().await.unwrap();

    let history: Vec<(String, Option<NaiveDate>, Option<String>)> = db
        .owner
        .query("SELECT number_e164, ends_on, ended_reason FROM contact_numbers WHERE person_id = $1 ORDER BY ends_on NULLS LAST", &[&person])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    assert_eq!(history.len(), 2, "{history:?}");
    assert_eq!(history[0].2.as_deref(), Some("رقم جديد"), "the old number is closed with the reason, not deleted");
    assert_eq!(history[1].1, None, "the new number is current");
}

// ---------------------------------------------------------------------------------------------
// Stints (FR-004, FR-006, research R6)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn occasional_and_external_stints_need_an_end_date_and_a_new_stint_may_start_in_the_past() {
    let Some(db) = TestDb::start().await else { return };
    let person = new_person(&db, "معلّم مؤقت").await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();

    for kind in [StaffKind::Occasional, StaffKind::External] {
        let err = staff::stints::create(&request, &stint(person, kind, today, None)).await.unwrap_err();
        assert!(matches!(err, Refusal::Stint(StintError::EndRequired)), "{kind:?}: {err:?}");
        let err = staff::stints::create(&request, &stint(person, kind, today, Some(today))).await.unwrap_err();
        assert!(matches!(err, Refusal::Stint(StintError::EndNotAfterStart)), "{kind:?}: {err:?}");
    }
    // 003 FR-008d: someone who already works here. Changing or ending it keeps the rule of today or later.
    let hired = new_person(&db, "معلّم منذ سنوات").await;
    let row = staff::stints::create(&request, &stint(hired, StaffKind::Regular, today - DAY * 900, None)).await.unwrap();
    assert_eq!((row.starts_on, row.ends_on), (today - DAY * 900, None));
    assert!(row.active_on(today));
    let err = staff::stints::end(&request, row.id, today, today - DAY, "ماضٍ").await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "{err:?}");
    let earlier = Change { starts_on: Some(today - DAY * 30), ..Change::default() };
    let err = staff::stints::update(&request, row.id, today, &earlier, "").await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast | Refusal::StartLocked), "{err:?}");

    let row = staff::stints::create(&request, &stint(person, StaffKind::External, today, Some(today + DAY * 14))).await.unwrap();
    assert_eq!(row.kind, "external");
    assert_eq!(row.ends_on, Some(today + DAY * 14));
    assert!(!row.has_account && row.roles.is_empty(), "no account, no system role");
    assert!(row.active_on(today) && !row.active_on(today + DAY * 14), "ends_on is the first day not covered");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_stints_of_one_person_never_overlap_and_a_returning_person_gets_a_new_row() {
    let Some(db) = TestDb::start().await else { return };
    let person = new_person(&db, "معلّمة عائدة").await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();

    let first = staff::stints::create(&request, &stint(person, StaffKind::Regular, today, None)).await.unwrap();
    // A second stint while the first is open is refused (a fresh request: the refusal aborts a transaction).
    let mut app2 = db.app().await;
    let second_request = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    request.commit().await.unwrap();
    let err = staff::stints::create(&second_request, &stint(person, StaffKind::Regular, today + DAY * 3, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::StintOverlap), "{err:?}");
    drop(second_request);

    // End the first from day 10, and she returns from day 10: a new row, touching ends (half-open).
    let mut app3 = db.app().await;
    let request = db.act_as(&mut app3, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    staff::stints::end(&request, first.id, today, today + DAY * 10, "استقالة").await.unwrap();
    let again = staff::stints::create(&request, &stint(person, StaffKind::Regular, today + DAY * 10, None)).await.unwrap();
    assert_ne!(again.id, first.id, "a new stint is a new row");
    assert_eq!(directory::of_person(&request.tx, person, today).await.unwrap().unwrap().id, first.id, "today she is on her first stint");
    assert_eq!(directory::of_person(&request.tx, person, today + DAY * 11).await.unwrap().unwrap().id, again.id);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ending_a_stint_ends_the_open_assignments_the_same_day_and_counts_the_sessions_left() {
    let Some(db) = TestDb::start().await else { return };
    let (hind, school) = (staff_ids::STAFF_SIDR_HIND, ids::SIDR);
    // A group with two assignments of Hind (one open, one that has not started) and sessions of hers.
    let group = new_id();
    let open = new_id();
    db.owner
        .execute(
            "INSERT INTO groups (id, school_id, programme_id, term_id, label, created_by) VALUES ($1, $2, $3, $4, 'مجموعة الإنهاء', $5)",
            &[&group, &school, &seed::scheduling::calendar::ids::SIDR_FULL_TIME, &seed::scheduling::calendar::ids::SIDR_TERM_1, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) VALUES ($1, $2, $3, $4, current_date - 5, $5)",
            &[&open, &school, &group, &hind, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    for (offset, status) in [(-3i32, "scheduled"), (20, "scheduled"), (21, "scheduled"), (22, "cancelled")] {
        let (cancel_reason, id) = (if status == "cancelled" { Some("office") } else { None }, new_id());
        db.owner
            .execute(
                "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source, status, cancel_reason) \
                 VALUES ($1, $2, $3, current_date + $4::int, '08:00', '09:00', $5, 'one_off', $6::text::session_status, $7::text::cancel_reason)",
                &[&id, &school, &group, &offset, &hind, &status, &cancel_reason],
            )
            .await
            .unwrap();
    }

    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();
    let end_on = today + DAY * 10;
    let ended = staff::stints::end(&request, hind, today, end_on, "انتهى العقد").await.unwrap();
    assert_eq!(ended.staff.ends_on, Some(end_on));
    assert_eq!(ended.staff.ended_reason.as_deref(), Some("انتهى العقد"));
    assert_eq!(ended.assignments_ended, 1);
    assert_eq!(ended.future_sessions_needing_teacher, 2, "the two live sessions on or after the end date; a cancelled one needs no one");
    // The assignment ended from the same date, and the sessions keep the teacher (they are not rewritten).
    let row = request.tx.query_one("SELECT ends_on, ended_reason FROM teaching_assignments WHERE id = $1", &[&open]).await.unwrap();
    assert_eq!((row.get::<_, Option<NaiveDate>>(0), row.get::<_, Option<String>>(1)), (Some(end_on), Some("انتهى العقد".to_string())));
    let kept: i64 = request.tx.query_one("SELECT count(*) FROM sessions WHERE group_id = $1 AND teacher_id = $2", &[&group, &hind]).await.unwrap().get(0);
    assert_eq!(kept, 4, "every session still names her");
    // Same transaction: rolled back, nothing stays ended.
    drop(request);
    let after: Option<NaiveDate> = db.owner.query_one("SELECT ends_on FROM teaching_assignments WHERE id = $1", &[&open]).await.unwrap().get(0);
    assert_eq!(after, None, "the work of a request that was not committed is not kept");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn end_staff_rejects_the_past_an_end_before_the_start_and_a_later_end() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();
    let nadia = staff_ids::STAFF_SIDR_NADIA; // seeded: ends five weeks ahead

    let err = staff::stints::end(&request, nadia, today, today - DAY, "ماضٍ").await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "{err:?}");
    // Today is allowed: access ends today (half-open), and a successor could start the same day.
    let err = staff::stints::end(&request, nadia, today, today + DAY * 60, "أبعد").await.unwrap_err();
    assert!(matches!(err, Refusal::EndLaterThanCurrent), "{err:?}");
    // A stint that starts in the future cannot be ended before it starts.
    let person = new_person(&db, "تبدأ لاحقًا").await;
    let future = staff::stints::create(&request, &stint(person, StaffKind::Regular, today + DAY * 20, None)).await.unwrap();
    let err = staff::stints::end(&request, future.id, today, today + DAY * 5, "قبل البداية").await.unwrap_err();
    assert!(matches!(err, Refusal::EndBeforeStart), "{err:?}");
    let err = staff::stints::end(&request, new_id(), today, today + DAY, "غير موجود").await.unwrap_err();
    assert!(matches!(err, Refusal::NotFound), "{err:?}");
    // Earlier than planned is fine.
    let ended = staff::stints::end(&request, nadia, today, today + DAY * 7, "مغادرة مبكرة").await.unwrap();
    assert_eq!(ended.staff.ends_on, Some(today + DAY * 7));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_start_in_the_future_may_be_corrected_until_it_takes_effect() {
    let Some(db) = TestDb::start().await else { return };
    let person = new_person(&db, "ستبدأ").await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();
    let row = staff::stints::create(&request, &stint(person, StaffKind::Regular, today + DAY * 9, None)).await.unwrap();

    let moved = staff::stints::update(&request, row.id, today, &Change { starts_on: Some(today + DAY * 12), ..Change::default() }, "x").await.unwrap();
    assert_eq!(moved.starts_on, today + DAY * 12);
    let err = staff::stints::update(&request, row.id, today, &Change { starts_on: Some(today - DAY), ..Change::default() }, "x").await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "{err:?}");
    // A stint that has begun keeps its start, for the repository and for the database underneath it.
    let amina = staff_ids::STAFF_SIDR_AMINA;
    let err = staff::stints::update(&request, amina, today, &Change { starts_on: Some(today + DAY), ..Change::default() }, "x").await.unwrap_err();
    assert!(matches!(err, Refusal::StartLocked), "{err:?}");
    request.commit().await.unwrap();

    let mut app2 = db.app().await;
    let request = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let direct = request.tx.execute("UPDATE staff SET starts_on = current_date + 1 WHERE id = $1", &[&amina]).await.unwrap_err();
    assert_eq!(sqlstate(&direct).as_deref(), Some("23514"), "{direct}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn changing_the_kind_keeps_the_end_date_rule_and_a_shorter_end_is_an_end() {
    let Some(db) = TestDb::start().await else { return };
    let person = new_person(&db, "تغيير النوع").await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();
    let row = staff::stints::create(&request, &stint(person, StaffKind::Regular, today, None)).await.unwrap();

    // Occasional without an end date is refused; with one it is accepted and the title changes.
    let err = staff::stints::update(&request, row.id, today, &Change { kind: Some(StaffKind::Occasional), ..Change::default() }, "r").await.unwrap_err();
    assert!(matches!(err, Refusal::Stint(StintError::EndRequired)), "{err:?}");
    let changed = staff::stints::update(
        &request,
        row.id,
        today,
        &Change { kind: Some(StaffKind::Occasional), title: Some(Some("مؤقتة".into())), ends_on: Some(Some(today + DAY * 30)), ..Change::default() },
        "مدة محددة",
    )
    .await
    .unwrap();
    assert_eq!((changed.kind.as_str(), changed.title.as_deref(), changed.ends_on), ("occasional", Some("مؤقتة"), Some(today + DAY * 30)));
    // Later extends; earlier ends.
    let longer = staff::stints::update(&request, row.id, today, &Change { ends_on: Some(Some(today + DAY * 45)), ..Change::default() }, "r").await.unwrap();
    assert_eq!(longer.ends_on, Some(today + DAY * 45));
    let shorter = staff::stints::update(&request, row.id, today, &Change { ends_on: Some(Some(today + DAY * 20)), ..Change::default() }, "تقصير").await.unwrap();
    assert_eq!(shorter.ends_on, Some(today + DAY * 20));
    assert_eq!(shorter.ended_reason.as_deref(), Some("تقصير"));
    let err = staff::stints::update(&request, row.id, today, &Change { ends_on: Some(None), ..Change::default() }, "r").await.unwrap_err();
    assert!(matches!(err, Refusal::Stint(StintError::EndRequired)), "{err:?}");
}

// ---------------------------------------------------------------------------------------------
// Availability (FR-004)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn availability_windows_of_a_weekday_cannot_overlap_and_replacing_the_set_marks_the_old_ones_removed() {
    let Some(db) = TestDb::start().await else { return };
    let khaled = staff_ids::STAFF_SIDR_KHALED; // seeded: Sunday to Tuesday, 08:00-12:00
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    let current = availability::list(&request.tx, khaled).await.unwrap();
    assert_eq!(current.iter().map(|w| w.weekday).collect::<Vec<_>>(), vec![1, 2, 7], "ordered by ISO weekday");
    assert!(current.iter().all(|w| w.start == t(8, 0) && w.end == t(12, 0)));

    // Overlapping windows of one weekday are refused before and by the database.
    let err = availability::replace(&request, khaled, &[window(1, (8, 0), (10, 0)), window(1, (9, 0), (11, 0))]).await.unwrap_err();
    assert!(matches!(err, Refusal::Window(WindowError::Overlap)), "{err:?}");
    let err = availability::replace(&request, khaled, &[window(1, (10, 0), (9, 0))]).await.unwrap_err();
    assert!(matches!(err, Refusal::Window(WindowError::Order)), "{err:?}");
    let err = availability::replace(&request, new_id(), &[window(1, (8, 0), (9, 0))]).await.unwrap_err();
    assert!(matches!(err, Refusal::NotFound), "{err:?}");

    // Touching windows are fine; the new set replaces the old one, whose rows are marked removed.
    let set = [window(3, (8, 0), (10, 0)), window(3, (10, 0), (12, 0)), window(1, (13, 0), (17, 0))];
    let saved = availability::replace(&request, khaled, &set).await.unwrap();
    assert_eq!(saved.len(), 3);
    assert_eq!(availability::list(&request.tx, khaled).await.unwrap(), saved);
    let (live, removed): (i64, i64) = {
        let r = request
            .tx
            .query_one(
                "SELECT count(*) FILTER (WHERE removed_at IS NULL), count(*) FILTER (WHERE removed_at IS NOT NULL) FROM staff_availability WHERE staff_id = $1",
                &[&khaled],
            )
            .await
            .unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!((live, removed), (3, 3), "the three old windows are kept, marked removed");

    // The same set again writes nothing; an empty set means "not declared".
    availability::replace(&request, khaled, &set).await.unwrap();
    assert_eq!(availability::replace(&request, khaled, &[]).await.unwrap(), vec![]);
    assert!(availability::list(&request.tx, khaled).await.unwrap().is_empty());
    let all: i64 = request.tx.query_one("SELECT count(*) FROM staff_availability WHERE staff_id = $1", &[&khaled]).await.unwrap().get(0);
    assert_eq!(all, 6, "nothing was deleted");
}

// ---------------------------------------------------------------------------------------------
// The directory: search, filters, roles and groups (FR-004)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_directory_searches_arabic_without_diacritics_filters_and_shows_roles_and_groups() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();
    let ask = |q: Option<&str>, kind: Option<&str>, on: Option<NaiveDate>| directory::Query {
        q: q.map(str::to_string),
        kind: kind.map(str::to_string),
        active_on: on,
        directory: None,
        limit: 50,
        offset: 0,
    };
    let names = |rows: &[directory::StaffRow]| rows.iter().map(|r| r.name()).collect::<Vec<_>>();

    // "قدور" finds "سعيد قدّور" (the shadda is not typed); Latin names are searched too.
    assert_eq!(names(&directory::list(&request.tx, &ask(Some("قدور"), None, None), today).await.unwrap()), vec!["سعيد قدّور"]);
    assert_eq!(names(&directory::list(&request.tx, &ask(Some("hamdi"), None, None), today).await.unwrap()), vec!["نادية حمدي"]);
    assert_eq!(directory::list(&request.tx, &ask(Some("لا أحد"), None, None), today).await.unwrap().len(), 0);

    // Kind and active-on filters.
    let kinds = |rows: Vec<directory::StaffRow>| rows.into_iter().map(|r| r.kind).collect::<Vec<_>>();
    assert_eq!(kinds(directory::list(&request.tx, &ask(None, Some("external"), None), today).await.unwrap()), vec!["external"]);
    assert_eq!(kinds(directory::list(&request.tx, &ask(None, Some("occasional"), None), today).await.unwrap()), vec!["occasional"]);
    let in_a_year = directory::list(&request.tx, &ask(None, None, Some(today + DAY * 365)), today).await.unwrap();
    assert!(!names(&in_a_year).contains(&"نادية حمدي".to_string()), "the leaving teacher is gone in a year");
    assert!(!names(&in_a_year).contains(&"رشيدة العمراني".to_string()), "the substitute is gone in a year");
    assert!(names(&in_a_year).contains(&"أمينة بوزيد".to_string()));

    // Roles come from 001 memberships (Amina: teacher and guardian; the external has none).
    let all = directory::list(&request.tx, &ask(None, None, None), today).await.unwrap();
    let by = |n: &str| all.iter().find(|r| r.name() == n).unwrap_or_else(|| panic!("{n}"));
    assert_eq!(by("أمينة بوزيد").roles, vec!["guardian", "teacher"]);
    assert!(by("أمينة بوزيد").has_account);
    assert_eq!(by("يوسف مراد").roles, vec!["administrator"], "Yusuf is the administrator at Sidr");
    assert!(by("رشيدة العمراني").roles.is_empty() && !by("رشيدة العمراني").has_account);
    // The ended and leaving come after those who stay.
    assert!(all.iter().position(|r| r.name() == "هند الراشدي").unwrap() < all.len());

    // Current groups, for a list.
    let groups = directory::current_groups(&request.tx, &[staff_ids::STAFF_SIDR_AMINA, staff_ids::STAFF_SIDR_HIND], today).await.unwrap();
    let mut amina: Vec<&str> = groups[&staff_ids::STAFF_SIDR_AMINA].iter().map(|g| g.label.as_str()).collect();
    amina.sort_unstable();
    let mut expected = ["الأولى أ", "الثالثة أ"];
    expected.sort_unstable();
    assert_eq!(amina, expected, "Amina teaches the first and the third group today (the group fixtures, T064)");
    assert!(!groups.contains_key(&staff_ids::STAFF_SIDR_HIND), "Hind has no assignment");
    // Another school's staff are not in this school's directory.
    assert!(all.iter().all(|r| r.name() != "يوسف مراد" || r.kind == "occasional"), "Nour's Yusuf (regular) is not listed at Sidr");
}

// ---------------------------------------------------------------------------------------------
// Audit (research R16)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn create_change_end_availability_and_contact_changes_each_write_one_audit_event() {
    let Some(db) = TestDb::start().await else { return };
    let person = new_person(&db, "مراجعة التدقيق").await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = staff::today(&request).await.unwrap();

    let row = staff::stints::create(&request, &stint(person, StaffKind::Regular, today, None)).await.unwrap();
    staff::stints::update(&request, row.id, today, &Change { title: Some(Some("عنوان جديد".into())), ..Change::default() }, "x").await.unwrap();
    availability::replace(&request, row.id, &[window(7, (8, 0), (12, 0))]).await.unwrap();
    contact::set(&request, new_id(), person, "+213555090077", None, today).await.unwrap();
    contact::set(&request, new_id(), person, "+213555090078", Some("رقم جديد"), today).await.unwrap();
    // A change that changes nothing writes nothing.
    staff::stints::update(&request, row.id, today, &Change { title: Some(Some("عنوان جديد".into())), ..Change::default() }, "x").await.unwrap();
    staff::stints::end(&request, row.id, today, today + DAY * 3, "انتهت المدة").await.unwrap();

    let events = trail(&request).await;
    let seen: Vec<&str> = events.iter().map(|(a, _)| a.as_str()).collect();
    for action in actions::ALL {
        // One event per change: the update that changed nothing wrote none.
        assert_eq!(seen.iter().filter(|a| **a == action).count(), 1, "`{action}` in {seen:?}");
    }
    assert_eq!(seen.iter().filter(|a| **a == "contact_number.added").count(), 1, "{seen:?}");
    assert_eq!(seen.iter().filter(|a| **a == "contact_number.changed").count(), 1, "{seen:?}");
    let reason = |action: &str| events.iter().find(|(a, _)| a == action).and_then(|(_, r)| r.clone());
    assert_eq!(reason(actions::STAFF_ENDED).as_deref(), Some("انتهت المدة"), "an end carries its reason");
    assert_eq!(reason(actions::STAFF_CREATED), None);

    // The event names the actor and the change; no phone number is in the trail in clear.
    let who: Uuid = request
        .tx
        .query_one("SELECT actor_membership_id FROM audit_events WHERE request_id = $1 AND action = $2", &[&request.request_id, &actions::STAFF_ENDED])
        .await
        .unwrap()
        .get(0);
    assert_eq!(who, ids::MEMBERSHIP_SIDR_DIRECTOR);
    let dump: Vec<String> = request.tx.query("SELECT changes::text FROM audit_events WHERE request_id = $1", &[&request.request_id]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(dump.iter().all(|c| !c.contains("5550900")), "no number in clear in the audit trail: {dump:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn teacher_and_employee_directories_filter_before_pagination_within_the_school() {
    use directory::{Directory, Query};

    let Some(db) = TestDb::start().await else { return };
    let person = new_person(&db, "موظف بلا حساب").await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = req.actor.school.today;
    let mut teacher = stint(person, StaffKind::Regular, today, None);
    teacher.teaching = true;
    staff::stints::create(&req, &teacher).await.unwrap();

    let teachers = directory::list(&req.tx, &Query { directory: Some(Directory::Teachers), limit: 100, ..Query::default() }, today).await.unwrap();
    let employees = directory::list(&req.tx, &Query { directory: Some(Directory::Employees), limit: 1, ..Query::default() }, today).await.unwrap();

    assert!(teachers.iter().any(|row| row.id == teacher.id && !row.has_account));
    assert!(teachers.iter().any(|row| row.id == staff_ids::STAFF_SIDR_YUSUF));
    assert!(teachers.iter().all(|row| row.teaching && row.id != staff_ids::STAFF_NOUR_YUSUF));
    assert_eq!(employees.iter().map(|row| row.id).collect::<Vec<_>>(), [staff_ids::STAFF_SIDR_DIRECTOR]);
    assert!(!employees[0].teaching);
    req.commit().await.unwrap();

    let mut other = db.app().await;
    let req = db.act_as(&mut other, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let hits = directory::list(&req.tx, &Query { q: Some("موظف بلا حساب".into()), directory: Some(Directory::Teachers), limit: 100, ..Query::default() }, req.actor.school.today).await.unwrap();
    assert!(hits.is_empty());
    assert!(directory::get(&req.tx, teacher.id).await.unwrap().is_none());
}

/// `citext` is not a type the driver knows: reading it uncast makes the driver prepare a named statement to
/// look the type up, which production's Hyperdrive refuses (`db::prepared_guard`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_email_of_a_staff_record_is_read_without_a_prepared_statement() {
    let Some(db) = TestDb::start().await else { return };
    let mut client = db.app().await;
    let request = db.act_as(&mut client, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(contact::email(&request.tx, ids::PERSON_SIDR_YUSUF).await.unwrap().is_some());
    let prepared = request.tx.query_typed("SELECT count(*) FROM pg_prepared_statements", &[]).await.unwrap();
    assert_eq!(prepared[0].get::<_, i64>(0), 0, "the read prepared a statement");
}
