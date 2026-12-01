//! Access, rules and audit of the calendar (feature 003 T023; FR-001 to FR-003; research R6, R12,
//! R16): years, terms, programmes, rooms and draft calendar exceptions, through the repository the web
//! pages and the API call, with the real migrations and the fixture schools.

use access_tests::family::date;
use access_tests::{TestDb, new_id};
use db::calendar::{self, ExceptionInput, ProgrammeInput, Refusal, RoomInput, TermInput, YearInput, actions};
use db::context::Request;
use domain::{Action, Actor, Decision, Member, Resource, Role};
use seed::ids;
use uuid::Uuid;

fn year(label: &str, from: (i32, u32, u32), to: (i32, u32, u32)) -> YearInput {
    YearInput { label: label.into(), starts_on: date(from.0, from.1, from.2), ends_on: date(to.0, to.1, to.2) }
}

fn term(label: &str, from: (i32, u32, u32), to: (i32, u32, u32)) -> TermInput {
    TermInput { label: label.into(), starts_on: date(from.0, from.1, from.2), ends_on: date(to.0, to.1, to.2) }
}

/// The actions the request's audit trail holds, oldest first.
async fn trail(request: &Request<'_>) -> Vec<(String, Option<String>)> {
    request
        .tx
        .query("SELECT action, reason FROM audit_events WHERE request_id = $1 ORDER BY action", &[&request.request_id])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn terms_never_overlap_and_lie_inside_their_year() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let y = calendar::years::create(&request, new_id(), &year("2040/2041", (2040, 9, 1), (2041, 7, 1))).await.unwrap();

    let first = calendar::terms::create(&request, new_id(), y.id, &term("الأول", (2040, 9, 1), (2041, 1, 1))).await.unwrap();

    // Outside the year, before and after.
    for t in [term("قبل", (2040, 8, 1), (2040, 8, 15)), term("بعد", (2041, 6, 1), (2041, 7, 2))] {
        let err = calendar::terms::create(&request, new_id(), y.id, &t).await.unwrap_err();
        assert!(matches!(err, Refusal::TermOutsideYear), "{err:?}");
    }
    // Touching ends are fine (half-open); overlapping is not, and does not break the transaction's
    // ability to be rolled back (the refused statement is the exclusion constraint's).
    calendar::terms::create(&request, new_id(), y.id, &term("الثاني", (2041, 1, 1), (2041, 4, 1))).await.unwrap();
    let mut app2 = db.app().await;
    let request2 = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let y2 = calendar::years::create(&request2, new_id(), &year("2050/2051", (2050, 9, 1), (2051, 7, 1))).await.unwrap();
    calendar::terms::create(&request2, new_id(), y2.id, &term("أ", (2050, 9, 1), (2051, 1, 1))).await.unwrap();
    let err = calendar::terms::create(&request2, new_id(), y2.id, &term("ب", (2050, 12, 15), (2051, 2, 1))).await.unwrap_err();
    assert!(matches!(err, Refusal::TermOverlap), "{err:?}");

    // Moving a term's end earlier is accepted while no taught session lies outside it.
    let shorter = calendar::terms::update(&request, first.id, &term("الأول", (2040, 9, 1), (2040, 12, 20))).await.unwrap();
    assert_eq!(shorter.ends_on, date(2040, 12, 20));
    // A year cannot shrink away from its terms.
    let err = calendar::years::update(&request, y.id, &year("2040/2041", (2040, 9, 1), (2041, 3, 1))).await.unwrap_err();
    assert!(matches!(err, Refusal::YearExcludesTerms), "{err:?}");
    // Another school's year is not there to change.
    let mut other = db.app().await;
    let nour = db.act_as(&mut other, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let err = calendar::terms::update(&nour, first.id, &term("x", (2040, 9, 1), (2040, 10, 1))).await.unwrap_err();
    assert!(matches!(err, Refusal::NotFound), "{err:?}");
    let seen = calendar::years::list(&nour.tx).await.unwrap();
    assert!(seen.iter().all(|y| y.label != "2040/2041"), "Nour saw Sidr's year");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn programme_names_are_unique_among_enabled_ones_and_a_disabled_programme_takes_no_group() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let input = |name: &str, days: Option<Vec<i16>>, enabled| ProgrammeInput { name: name.into(), teaching_days: days, enabled };

    let p = calendar::programmes::create(&request, new_id(), &input("المراجعة", Some(vec![6, 1]), None)).await.unwrap();
    assert!(p.enabled);
    assert_eq!(p.effective_days(&[5, 6]), vec![1, 6], "an explicit set may include a weekend day");
    let default = calendar::programmes::create(&request, new_id(), &input("الإثراء", None, None)).await.unwrap();
    assert_eq!(default.effective_days(&[5, 6]), vec![1, 2, 3, 4, 7], "none means every day except the weekend");

    // The seeded «العربية» is enabled, so its name is taken. Use a fresh request: the refusal is a
    // constraint violation, which aborts the transaction it happens in.
    let mut app2 = db.app().await;
    let request2 = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = calendar::programmes::create(&request2, new_id(), &input("العربية", None, None)).await.unwrap_err();
    assert!(matches!(err, Refusal::Duplicate("name")), "{err:?}");

    // Disabling frees the name and the programme takes no new group.
    let off = calendar::programmes::update(&request, p.id, &input("المراجعة", Some(vec![6, 1]), Some(false))).await.unwrap();
    assert!(!off.enabled);
    let again = calendar::programmes::create(&request, new_id(), &input("المراجعة", None, None)).await.unwrap();
    assert!(again.enabled, "the name of a disabled programme is free");
    request.commit().await.unwrap();
    let refused = db
        .owner
        .execute(
            "INSERT INTO groups (id, school_id, programme_id, term_id, label, created_by) VALUES (app.uuid_v7(), $1, $2, $3, 'x', $4)",
            &[&ids::SIDR, &p.id, &seed::scheduling::calendar::ids::SIDR_TERM_1, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("a group of a disabled programme");
    assert_eq!(access_tests::sqlstate(&refused).as_deref(), Some("23514"), "{refused}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_room_name_may_repeat_across_campuses_never_within_one() {
    let Some(db) = TestDb::start().await else { return };
    // A second campus of Sidr, as the owner.
    let second = new_id();
    db.owner.execute("INSERT INTO campuses (id, school_id, name) VALUES ($1, $2, 'المقر الثاني')", &[&second, &ids::SIDR]).await.unwrap();
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let room = |name: &str, campus: Option<Uuid>| RoomInput { name: name.into(), campus_id: campus };

    // «غرفة ١» exists on the main campus (the fixtures): the same name on another campus is fine.
    let on_second = calendar::rooms::create(&request, new_id(), &room("غرفة ١", Some(second))).await.unwrap();
    assert_eq!(on_second.campus_id, Some(second));
    // A campus of the other school is not a campus of this one.
    let mut app2 = db.app().await;
    let request2 = db.act_as(&mut app2, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = calendar::rooms::create(&request2, new_id(), &room("غرفة ٩", Some(ids::CAMPUS_NOUR))).await.unwrap_err();
    assert!(matches!(err, Refusal::UnknownReference("campus_id")), "{err:?}");
    // Twice on one campus is refused...
    let mut app3 = db.app().await;
    let request3 = db.act_as(&mut app3, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = calendar::rooms::create(&request3, new_id(), &room("غرفة ١", Some(ids::CAMPUS_SIDR))).await.unwrap_err();
    assert!(matches!(err, Refusal::Duplicate("name")), "{err:?}");
    // ...until the first is archived, which frees the name, and an archived room cannot be renamed.
    let rooms = calendar::rooms::list(&request.tx, Some(ids::CAMPUS_SIDR), false).await.unwrap();
    let first = rooms.iter().find(|r| r.name == "غرفة ١").expect("the fixture room").clone();
    let archived = calendar::rooms::archive(&request, first.id).await.unwrap();
    assert!(archived.archived);
    calendar::rooms::create(&request, new_id(), &room("غرفة ١", Some(ids::CAMPUS_SIDR))).await.unwrap();
    let err = calendar::rooms::update(&request, first.id, &room("اسم جديد", Some(ids::CAMPUS_SIDR))).await.unwrap_err();
    assert!(matches!(err, Refusal::NotFound), "{err:?}");
    assert!(calendar::rooms::list(&request.tx, None, false).await.unwrap().iter().all(|r| r.id != first.id));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_draft_exception_cannot_start_before_today_and_only_a_draft_changes() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = calendar::today(&request).await.unwrap();
    let input = |from: chrono::NaiveDate, days: i64| ExceptionInput {
        kind: "holiday".into(),
        label: "عطلة الربيع".into(),
        starts_on: from,
        ends_on: from + chrono::Duration::days(days),
        programme_id: None,
    };

    let yesterday = today - chrono::Duration::days(1);
    let err = calendar::exceptions::draft(&request, new_id(), &input(yesterday, 3)).await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "{err:?}");
    // Today is accepted.
    let e = calendar::exceptions::draft(&request, new_id(), &input(today, 1)).await.unwrap();
    assert_eq!(e.status, "draft");
    assert_eq!(e.publication_id, None);
    // Changing the draft into the past is refused; a later date is fine.
    let err = calendar::exceptions::update(&request, e.id, &input(yesterday, 2)).await.unwrap_err();
    assert!(matches!(err, Refusal::EffectiveDateInPast), "{err:?}");
    let moved = calendar::exceptions::update(&request, e.id, &input(today + chrono::Duration::days(10), 5)).await.unwrap();
    assert_eq!(moved.ends_on, today + chrono::Duration::days(15));

    // Discarding needs a reason in the audit trail, and ends the draft.
    let discarded = calendar::exceptions::discard(&request, e.id, "أُلغيت الخطة").await.unwrap();
    assert_eq!(discarded.status, "withdrawn");
    let err = calendar::exceptions::update(&request, e.id, &input(today + chrono::Duration::days(20), 1)).await.unwrap_err();
    assert!(matches!(err, Refusal::NotADraft), "{err:?}");
    let err = calendar::exceptions::discard(&request, e.id, "مرة أخرى").await.unwrap_err();
    assert!(matches!(err, Refusal::NotADraft), "{err:?}");
    // A discarded draft is out of the default list; the seeded draft is still there.
    let listed = calendar::exceptions::list(&request.tx, None, None, None).await.unwrap();
    assert!(listed.iter().all(|x| x.id != e.id));
    assert!(listed.iter().any(|x| x.id == seed::scheduling::calendar::ids::SIDR_HOLIDAY_DRAFT && x.status == "draft"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_change_writes_one_audit_event_with_a_reason_where_one_is_required() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_YUSUF).await;
    let today = calendar::today(&request).await.unwrap();

    let y = calendar::years::create(&request, new_id(), &year("2060/2061", (2060, 9, 1), (2061, 7, 1))).await.unwrap();
    calendar::years::update(&request, y.id, &year("2060/2062", (2060, 9, 1), (2061, 7, 1))).await.unwrap();
    let t = calendar::terms::create(&request, new_id(), y.id, &term("الأول", (2060, 9, 1), (2061, 1, 1))).await.unwrap();
    calendar::terms::update(&request, t.id, &term("الأول", (2060, 9, 1), (2060, 12, 1))).await.unwrap();
    let p = calendar::programmes::create(
        &request,
        new_id(),
        &ProgrammeInput { name: "برنامج صيفي".into(), teaching_days: None, enabled: None },
    )
    .await
    .unwrap();
    calendar::programmes::update(&request, p.id, &ProgrammeInput { name: "برنامج صيفي".into(), teaching_days: Some(vec![2]), enabled: None })
        .await
        .unwrap();
    let r = calendar::rooms::create(&request, new_id(), &RoomInput { name: "غرفة جديدة".into(), campus_id: None }).await.unwrap();
    calendar::rooms::update(&request, r.id, &RoomInput { name: "غرفة جديدة ٢".into(), campus_id: None }).await.unwrap();
    calendar::rooms::archive(&request, r.id).await.unwrap();
    let e = ExceptionInput {
        kind: "closure".into(),
        label: "إغلاق".into(),
        starts_on: today + chrono::Duration::days(3),
        ends_on: today + chrono::Duration::days(4),
        programme_id: Some(p.id),
    };
    let x = calendar::exceptions::draft(&request, new_id(), &e).await.unwrap();
    calendar::exceptions::update(&request, x.id, &ExceptionInput { label: "إغلاق مؤقت".into(), ..e }).await.unwrap();
    calendar::exceptions::discard(&request, x.id, "لم يعد لازمًا").await.unwrap();
    // A change that changes nothing writes nothing.
    calendar::rooms::update(&request, r.id, &RoomInput { name: "x".into(), campus_id: None }).await.unwrap_err();

    let events = trail(&request).await;
    let actions_seen: Vec<&str> = events.iter().map(|(a, _)| a.as_str()).collect();
    for action in actions::ALL {
        assert_eq!(actions_seen.iter().filter(|a| **a == action).count(), 1, "`{action}` in {actions_seen:?}");
    }
    assert_eq!(events.len(), actions::ALL.len(), "one event per change, nothing else: {actions_seen:?}");
    let reason_of = |action: &str| events.iter().find(|(a, _)| a == action).and_then(|(_, r)| r.clone());
    assert_eq!(reason_of(actions::EXCEPTION_DISCARDED).as_deref(), Some("لم يعد لازمًا"));
    assert_eq!(reason_of(actions::YEAR_CREATED), None, "no reason is required for a creation");

    // The event names who did it and what changed.
    let row = request
        .tx
        .query_one(
            "SELECT actor_membership_id, changes::text FROM audit_events WHERE request_id = $1 AND action = $2",
            &[&request.request_id, &actions::YEAR_UPDATED],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, Uuid>(0), ids::MEMBERSHIP_SIDR_YUSUF);
    assert!(row.get::<_, String>(1).contains("2060/2062"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_manages_a_teacher_reads_and_a_guardian_or_student_gets_nothing() {
    let school = Resource::School(ids::SIDR);
    let member = |role| {
        Actor::Member(Member { school_id: ids::SIDR, membership_id: new_id(), person_id: new_id(), role, grants: Vec::new() })
    };
    let manage = [
        Action::ManageCalendar,
        Action::ManageProgrammes,
        Action::ManageRooms,
        Action::ManageCalendarExceptions,
    ];
    for role in [Role::Director, Role::Administrator] {
        assert_eq!(domain::can(&member(role), Action::ViewCalendar, &school), Decision::Allow, "{role:?}");
        for action in manage {
            assert_eq!(domain::can(&member(role), action, &school), Decision::Allow, "{role:?} {action:?}");
        }
    }
    assert_eq!(domain::can(&member(Role::Teacher), Action::ViewCalendar, &school), Decision::Allow);
    for role in [Role::Teacher, Role::Guardian, Role::Student, Role::FinanceOfficer] {
        for action in manage {
            assert!(!domain::can(&member(role), action, &school).is_allowed(), "{role:?} may {action:?}");
        }
    }
    for role in [Role::Guardian, Role::Student] {
        assert!(!domain::can(&member(role), Action::ViewCalendar, &school).is_allowed(), "{role:?} reads the calendar");
    }
    // An administrator of the other school has no authority here.
    let foreign = Actor::Member(Member {
        school_id: ids::NOUR,
        membership_id: new_id(),
        person_id: new_id(),
        role: Role::Administrator,
        grants: Vec::new(),
    });
    assert!(!domain::can(&foreign, Action::ViewCalendar, &school).is_allowed());
}
