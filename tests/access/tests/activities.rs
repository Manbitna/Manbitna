//! School activities (feature 047, milestone 1: US1 and US3), through the repository the web pages
//! and the API call, on the fixture schools. Only the direction writes or reads; one school never
//! sees another's; drafts can be discarded; answers count once per pupil; numbers need the grant.

use access_tests::{TestDb, new_id};
use chrono::{Duration, NaiveTime};
use db::activities::{self, Activity, NewAnswer, People, Refusal};
use domain::activities::{Answer, Channel, Details, State, SupervisorKind};
use seed::ids;
use seed::scheduling::groups::ids as gid;
use uuid::Uuid;

fn body(a: &Activity) -> String {
    format!("دعوة: {}", a.name)
}

fn details(today: chrono::NaiveDate, consent: bool) -> Details {
    Details {
        name: "زيارة الحديقة".into(),
        place: "الحديقة النباتية".into(),
        day: today + Duration::days(10),
        starts: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        ends: NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
        description: None,
        bring: None,
        consent_required: consent,
        reply_by: consent.then(|| today + Duration::days(8)),
    }
}

/// Two Sidr classes, one of whose pupils is also named alone, and the director and a teacher.
fn people() -> People {
    People {
        group_ids: vec![gid::SIDR_FIRST_A, gid::SIDR_SECOND_B],
        student_ids: vec![seed::students::ids::STUDENT_SALMA],
        supervisor_ids: vec![ids::PERSON_SIDR_DIRECTOR, ids::PERSON_SIDR_AMINA],
    }
}

/// 002's fixtures link guardians but verify none at the desk, and only a verified link is a recipient.
async fn verify_links(db: &TestDb) {
    db.owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE school_id = $2 AND verified_at IS NULL AND ends_on IS NULL",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_direction_writes_or_reads_an_activity() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let id = new_id();
    {
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        activities::create(&req, id, &details(req.actor.school.today, true), &people()).await.unwrap();
        req.commit().await.unwrap();
    }
    for membership in [ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN] {
        let req = db.act_as(&mut app, membership).await;
        let d = details(req.actor.school.today, true);
        assert!(matches!(activities::create(&req, new_id(), &d, &people()).await, Err(Refusal::Forbidden)));
        assert!(matches!(activities::list(&req).await, Err(Refusal::Forbidden)), "a draft is the direction's");
        assert!(matches!(activities::get(&req, id).await, Err(Refusal::Forbidden)));
        assert!(matches!(activities::pupils(&req, id, false).await, Err(Refusal::Forbidden)));
        assert!(matches!(activities::publish(&req, id).await, Err(Refusal::Forbidden)));
    }
    // Nor a finance officer: money is not this page (FR-014 keeps the notes with the office).
    db.owner
        .execute("UPDATE memberships SET role = 'finance_officer' WHERE id = $1", &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER])
        .await
        .unwrap();
    {
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
        assert!(matches!(activities::list(&req).await, Err(Refusal::Forbidden)));
        assert!(matches!(activities::pupils(&req, id, true).await, Err(Refusal::Forbidden)));
    }
    // Another school finds nothing, and cannot touch it by id.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(activities::list(&req).await.unwrap().iter().all(|a| a.id != id));
    assert!(matches!(activities::get(&req, id).await, Err(Refusal::NotFound)));
    assert!(matches!(activities::discard(&req, id).await, Err(Refusal::NotFound)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_draft_is_changed_published_or_discarded_and_counts_each_pupil_once() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = req.actor.school.today;
    let id = new_id();

    activities::create(&req, id, &details(today, true), &People::default()).await.unwrap();
    assert!(matches!(activities::publish(&req, id).await, Err(Refusal::NoStudents)));
    activities::update(&req, id, &details(today, true), &people(), new_id(), body).await.unwrap();
    // A second create with the same id writes nothing.
    activities::create(&req, id, &details(today, true), &People::default()).await.unwrap();

    let expected: i64 = req
        .tx
        .query_one(
            "SELECT count(DISTINCT e.student_id) FROM group_enrolments e JOIN students s ON s.id = e.student_id \
              WHERE e.group_id = ANY($1) AND s.status = 'enrolled' AND daterange(e.starts_on, e.ends_on) @> $2::date",
            &[&vec![gid::SIDR_FIRST_A, gid::SIDR_SECOND_B], &today],
        )
        .await
        .unwrap()
        .get(0);
    let found = activities::get(&req, id).await.unwrap();
    assert_eq!((found.state, found.invited, found.supervisors), (State::Draft, expected, 2));
    let kinds: Vec<_> = activities::supervisors(&req, id).await.unwrap().iter().map(|s| (s.person_id, s.kind)).collect();
    assert!(kinds.contains(&(ids::PERSON_SIDR_AMINA, SupervisorKind::Teacher)));
    assert!(kinds.contains(&(ids::PERSON_SIDR_DIRECTOR, SupervisorKind::Staff)));

    // A person of no kind cannot supervise.
    let stranger = People { supervisor_ids: vec![Uuid::from_u128(77)], ..people() };
    assert!(matches!(activities::update(&req, id, &details(today, true), &stranger, new_id(), body).await, Err(Refusal::Supervisor)));

    activities::publish(&req, id).await.unwrap();
    activities::publish(&req, id).await.unwrap();
    assert!(matches!(activities::discard(&req, id).await, Err(Refusal::NotDraft)));
    let saved = activities::update(&req, id, &details(today, true), &people(), new_id(), body).await.unwrap();
    assert!(saved.intents.is_empty(), "published, nothing moved, nothing sent");

    let gone = new_id();
    activities::create(&req, gone, &details(today, false), &people()).await.unwrap();
    activities::discard(&req, gone).await.unwrap();
    assert!(activities::list(&req).await.unwrap().iter().all(|a| a.id != gone));
    assert!(matches!(activities::get(&req, gone).await, Err(Refusal::NotFound)));
    // Nothing was sent: no notice came of it (FR-019).
    let sent: i64 = req
        .tx
        .query_one("SELECT count(*) FROM activity_students WHERE activity_id = $1 AND notice_id IS NOT NULL", &[&id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(sent, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_records_answers_that_add_up_and_the_later_one_stands() {
    let Some(db) = TestDb::start().await else { return };
    verify_links(&db).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = req.actor.school.today;
    let id = new_id();
    activities::create(&req, id, &details(today, true), &people()).await.unwrap();

    let answer = |id, student_id, answer, guardian_id| NewAnswer {
        id,
        student_id,
        answer,
        note: Some("حساسية من المكسرات".into()),
        guardian_id,
        channel: Channel::Phone,
    };
    let pupils = activities::pupils(&req, id, false).await.unwrap();
    let with = pupils.iter().find(|p| !p.guardians.is_empty()).expect("a pupil with a guardian");
    let guardian = with.guardians[0].id;
    let first = new_id();
    assert!(matches!(
        activities::record_answer(&req, id, &answer(first, with.student_id, Answer::Agree, Some(guardian))).await,
        Err(Refusal::Closed)
    ), "a draft takes no answer");
    activities::publish(&req, id).await.unwrap();

    // A guardian who is not this pupil's, or none when there is one, is refused.
    for wrong in [Some(Uuid::from_u128(5)), None] {
        assert!(matches!(
            activities::record_answer(&req, id, &answer(new_id(), with.student_id, Answer::Agree, wrong)).await,
            Err(Refusal::Guardian)
        ));
    }
    activities::record_answer(&req, id, &answer(first, with.student_id, Answer::Agree, Some(guardian))).await.unwrap();
    // The same submit again writes nothing.
    activities::record_answer(&req, id, &answer(first, with.student_id, Answer::Decline, Some(guardian))).await.unwrap();
    let found = activities::get(&req, id).await.unwrap();
    assert_eq!((found.agreed, found.declined, found.unanswered()), (1, 0, found.invited - 1));

    activities::record_answer(&req, id, &answer(new_id(), with.student_id, Answer::Decline, Some(guardian))).await.unwrap();
    let found = activities::get(&req, id).await.unwrap();
    assert_eq!((found.agreed, found.declined), (0, 1));
    let mine = activities::pupils(&req, id, false).await.unwrap().into_iter().find(|p| p.student_id == with.student_id).unwrap();
    assert_eq!(mine.answer, Some(Answer::Decline));

    // The note is in no audit entry (FR-014).
    let leaked: i64 = req
        .tx
        .query_one("SELECT count(*) FROM audit_events WHERE entity_type = 'activity' AND changes::text LIKE '%حساسية%'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(leaked, 0);

    // Without approval asked, no answer is taken.
    let free = new_id();
    activities::create(&req, free, &details(today, false), &people()).await.unwrap();
    activities::publish(&req, free).await.unwrap();
    assert!(matches!(
        activities::record_answer(&req, free, &answer(new_id(), with.student_id, Answer::Agree, Some(guardian))).await,
        Err(Refusal::Closed)
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn numbers_are_read_only_with_the_contact_permission() {
    let Some(db) = TestDb::start().await else { return };
    verify_links(&db).await;
    let mut app = db.app().await;
    let id = new_id();
    {
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        activities::create(&req, id, &details(req.actor.school.today, true), &people()).await.unwrap();
        let numbers = |pupils: &[activities::Pupil]| pupils.iter().flat_map(|p| &p.guardians).filter(|g| g.phone.is_some()).count();
        assert!(numbers(&activities::pupils(&req, id, true).await.unwrap()) > 0);
        assert_eq!(numbers(&activities::pupils(&req, id, false).await.unwrap()), 0);
        req.commit().await.unwrap();
    }
    db.owner
        .execute(
            "UPDATE permission_grants SET revoked_at = now(), revoked_by = granted_by, revoked_reason = 'test' \
              WHERE membership_id = $1 AND permission = 'contact_visibility'",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let pupils = activities::pupils(&req, id, true).await.unwrap();
    assert!(pupils.iter().all(|p| p.guardians.iter().all(|g| g.phone.is_none())));
}

async fn owner_exec(db: &TestDb, sql: &str, params: &[&(dyn db::tokio_postgres::types::ToSql + Sync)]) {
    db.owner.execute(sql, params).await.unwrap();
}

/// US2: one invitation per minor with a guardian, once; the guardian answers for their own child
/// only, until the deadline and while the link lasts; reminders reach the unanswered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_family_is_invited_once_and_answers_only_for_its_own_child_in_time() {
    let Some(db) = TestDb::start().await else { return };
    verify_links(&db).await;
    let mut app = db.app().await;
    let salma = seed::students::ids::STUDENT_SALMA;
    let (director, mother) = (ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN);
    let id = new_id();
    let (today, other) = {
        let req = db.act_as(&mut app, director).await;
        let today = req.actor.school.today;
        activities::create(&req, id, &details(today, true), &people()).await.unwrap();
        activities::publish(&req, id).await.unwrap();
        let other = activities::pupils(&req, id, false).await.unwrap().into_iter()
            .find(|p| p.student_id != salma && !p.guardians.is_empty()).expect("a second pupil with a guardian").student_id;
        req.commit().await.unwrap();
        (today, other)
    };
    // One of them is grown up: nobody is invited for an adult (research R10).
    owner_exec(&db, "UPDATE students SET date_of_birth = DATE '1995-01-01' WHERE id = $1", &[&other]).await;

    {
        let req = db.act_as(&mut app, director).await;
        let expected = activities::pupils(&req, id, false).await.unwrap().iter().filter(|p| p.invitable()).count() as i64;
        let sent = activities::invite(&req, id, "دعوة: زيارة", new_id()).await.unwrap();
        assert_eq!(sent.count, expected);
        assert!(sent.count > 0 && !sent.intents.is_empty());
        assert_eq!(activities::invite(&req, id, "دعوة: زيارة", new_id()).await.unwrap().count, 0, "nothing is sent twice");
        let pupils = activities::pupils(&req, id, false).await.unwrap();
        assert!(pupils.iter().any(|p| p.student_id == other && !p.invited && p.adult));
        assert!(pupils.iter().any(|p| p.student_id == salma && p.invited));
        req.commit().await.unwrap();
    }

    let agree = |answer, note: Option<&str>| activities::FamilyAnswer { id: new_id(), answer, note: note.map(str::to_owned), channel: Channel::App };
    {
        let req = db.act_as(&mut app, mother).await;
        let mine = activities::invitations(&req, None, true).await.unwrap();
        assert!(mine.iter().all(|i| i.student_id == salma), "never another family's child");
        assert!(mine.iter().any(|i| i.activity_id == id && i.can_answer && i.answer.is_none()));
        assert!(matches!(activities::answer_as_guardian(&req, id, other, &agree(Answer::Agree, None)).await, Err(Refusal::NotFound)));
        assert!(matches!(activities::invite(&req, id, "x", new_id()).await, Err(Refusal::Forbidden)));
        assert!(matches!(activities::remind(&req, id, None).await, Err(Refusal::Forbidden)));
        activities::answer_as_guardian(&req, id, salma, &agree(Answer::Agree, Some("سآتي لأخذها"))).await.unwrap();
        activities::answer_as_guardian(&req, id, salma, &agree(Answer::Decline, None)).await.unwrap();
        let mine = activities::invitations(&req, Some(salma), true).await.unwrap();
        assert_eq!(mine[0].answer, Some(Answer::Decline), "the later answer stands");
        req.commit().await.unwrap();
    }
    {
        let req = db.act_as(&mut app, director).await;
        let found = activities::get(&req, id).await.unwrap();
        assert_eq!((found.agreed, found.declined), (0, 1));
        assert_eq!(activities::remind(&req, id, Some(salma)).await.unwrap().count, 0, "she has answered");
        let all = activities::remind(&req, id, None).await.unwrap();
        assert!(all.count > 0 && all.count < found.invited, "{}", all.count);
    }

    // The deadline has gone by: the family calls, the office still records.
    owner_exec(&db, "UPDATE activities SET reply_by = $2 WHERE id = $1", &[&id, &(today - Duration::days(1))]).await;
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(matches!(activities::answer_as_guardian(&req, id, salma, &agree(Answer::Agree, None)).await, Err(Refusal::Closed)));
    }
    {
        let req = db.act_as(&mut app, director).await;
        assert!(matches!(activities::remind(&req, id, None).await, Err(Refusal::Closed)));
    }

    // The day has gone by: no card on Home; the child's page keeps it.
    let gone = today - Duration::days(1);
    owner_exec(&db, "UPDATE activities SET day = $2, reply_by = $2 WHERE id = $1", &[&id, &gone]).await;
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(activities::invitations(&req, None, true).await.unwrap().iter().all(|i| i.activity_id != id));
        assert!(activities::invitations(&req, Some(salma), false).await.unwrap().iter().any(|i| i.activity_id == id));
    }

    // The link ends: the invitation goes with it.
    owner_exec(&db, "UPDATE guardian_links SET ends_on = $2, ended_reason = 'test' WHERE student_id = $1", &[&salma, &today]).await;
    let req = db.act_as(&mut app, mother).await;
    assert!(activities::invitations(&req, None, false).await.map_or(true, |l| l.iter().all(|i| i.activity_id != id)));
    assert!(matches!(activities::answer_as_guardian(&req, id, salma, &agree(Answer::Agree, None)).await, Err(Refusal::NotFound | Refusal::Forbidden)));
}

/// US4: the supervisor's row is the grant (FR-017, FR-018): asked once, pupils only once accepted,
/// notes for staff only, and nothing after removal or the day.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_supervisor_reads_the_pupils_only_while_accepted_and_the_day_has_not_passed() {
    let Some(db) = TestDb::start().await else { return };
    verify_links(&db).await;
    let mut app = db.app().await;
    let (director, teacher, mother) =
        (ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN);
    let id = new_id();
    let today = {
        let req = db.act_as(&mut app, director).await;
        let today = req.actor.school.today;
        let chosen = People { supervisor_ids: vec![ids::PERSON_SIDR_AMINA], ..people() };
        activities::create(&req, id, &details(today, true), &chosen).await.unwrap();
        activities::publish(&req, id).await.unwrap();
        let pupil = activities::pupils(&req, id, false).await.unwrap().into_iter().find(|p| !p.guardians.is_empty()).unwrap();
        activities::record_answer(&req, id, &NewAnswer {
            id: new_id(),
            student_id: pupil.student_id,
            answer: Answer::Agree,
            note: Some("حساسية".into()),
            guardian_id: Some(pupil.guardians[0].id),
            channel: Channel::Phone,
        })
        .await
        .unwrap();
        req.commit().await.unwrap();
        today
    };
    {
        let req = db.act_as(&mut app, teacher).await;
        assert!(activities::duties(&req, None).await.unwrap().is_empty(), "not asked yet");
        assert!(matches!(activities::duty(&req, id).await, Err(Refusal::NotFound)));
        assert!(matches!(activities::ask(&req, id).await, Err(Refusal::Forbidden)));
    }
    {
        let req = db.act_as(&mut app, director).await;
        let sent = activities::ask(&req, id).await.unwrap();
        assert_eq!((sent.count, sent.intents.len()), (1, 1));
        assert_eq!(activities::ask(&req, id).await.unwrap().count, 0, "nobody is asked twice");
        req.commit().await.unwrap();
    }
    {
        let req = db.act_as(&mut app, teacher).await;
        let duty = activities::duty(&req, id).await.unwrap();
        assert!(!duty.reads && duty.can_reply);
        assert!(matches!(activities::duty_pupils(&req, &duty).await, Err(Refusal::NotFound)), "not accepted");
        activities::reply(&req, id, new_id(), true).await.unwrap();
        let duty = activities::duty(&req, id).await.unwrap();
        let pupils = activities::duty_pupils(&req, &duty).await.unwrap();
        assert!(pupils.iter().any(|p| p.note.as_deref() == Some("حساسية")), "a teacher reads the note");
        req.commit().await.unwrap();
    }
    // The same person as a guardian is not this row's role; filed as a guardian, the note is withheld.
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(matches!(activities::duty(&req, id).await, Err(Refusal::NotFound)));
    }
    owner_exec(&db, "UPDATE activity_supervisors SET kind = 'guardian' WHERE activity_id = $1", &[&id]).await;
    {
        let req = db.act_as(&mut app, teacher).await;
        assert!(matches!(activities::duty(&req, id).await, Err(Refusal::NotFound)));
    }
    {
        let req = db.act_as(&mut app, mother).await;
        let duty = activities::duty(&req, id).await.unwrap();
        let pupils = activities::duty_pupils(&req, &duty).await.unwrap();
        assert!(!pupils.is_empty() && pupils.iter().all(|p| p.note.is_none()));
    }
    owner_exec(&db, "UPDATE activity_supervisors SET removed_at = now() WHERE activity_id = $1", &[&id]).await;
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(matches!(activities::duty(&req, id).await, Err(Refusal::NotFound)), "removed");
    }
    owner_exec(&db, "UPDATE activity_supervisors SET removed_at = NULL WHERE activity_id = $1", &[&id]).await;
    owner_exec(&db, "UPDATE activities SET day = $2, reply_by = $2 WHERE id = $1", &[&id, &(today - Duration::days(1))]).await;
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(matches!(activities::duty(&req, id).await, Err(Refusal::NotFound)), "the day has passed");
    }
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(matches!(activities::record_reply(&req, id, Uuid::from_u128(1), new_id(), true).await, Err(Refusal::NotFound)));
}

/// US6: a new day or time asks everyone again and keeps the old answers; other changes leave them;
/// a removed pupil loses the card; cancelling needs a reason and leaves the activity read-only.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_day_asks_again_and_a_cancelled_activity_takes_nothing_more() {
    let Some(db) = TestDb::start().await else { return };
    verify_links(&db).await;
    let mut app = db.app().await;
    let salma = seed::students::ids::STUDENT_SALMA;
    let (director, mother, teacher) =
        (ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    let id = new_id();
    let chosen = People { supervisor_ids: vec![ids::PERSON_SIDR_AMINA], ..people() };
    let today = {
        let req = db.act_as(&mut app, director).await;
        let today = req.actor.school.today;
        activities::create(&req, id, &details(today, true), &chosen).await.unwrap();
        activities::publish(&req, id).await.unwrap();
        activities::invite(&req, id, "دعوة: زيارة", new_id()).await.unwrap();
        activities::ask(&req, id).await.unwrap();
        req.commit().await.unwrap();
        today
    };
    let agree = || activities::FamilyAnswer { id: new_id(), answer: Answer::Agree, note: None, channel: Channel::App };
    let first_notice = {
        let req = db.act_as(&mut app, mother).await;
        activities::answer_as_guardian(&req, id, salma, &agree()).await.unwrap();
        let notice = activities::invitations(&req, Some(salma), true).await.unwrap()[0].notice_id;
        req.commit().await.unwrap();
        notice
    };
    {
        let req = db.act_as(&mut app, teacher).await;
        activities::reply(&req, id, new_id(), true).await.unwrap();
        req.commit().await.unwrap();
    }

    // A new name sends nothing and the answer stands.
    let renamed = Details { name: "زيارة المتحف".into(), ..details(today, true) };
    {
        let req = db.act_as(&mut app, director).await;
        let sent = activities::update(&req, id, &renamed, &chosen, new_id(), body).await.unwrap();
        assert!(sent.intents.is_empty());
        assert_eq!(activities::get(&req, id).await.unwrap().agreed, 1);
        assert!(matches!(activities::update(&req, id, &details(today - Duration::days(11), true), &chosen, new_id(), body).await, Err(Refusal::DayPassed)));
        req.commit().await.unwrap();
    }

    // A new time asks the family and the supervisor again.
    let moved = Details { starts: NaiveTime::from_hms_opt(10, 0, 0).unwrap(), ..renamed };
    {
        let req = db.act_as(&mut app, director).await;
        let invited = activities::pupils(&req, id, false).await.unwrap().iter().filter(|p| p.invited).count() as i64;
        let sent = activities::update(&req, id, &moved, &chosen, new_id(), body).await.unwrap();
        assert_eq!(sent.count, invited);
        assert!(sent.intents.len() >= 2, "the supervisor's alert and the new invitations");
        let found = activities::get(&req, id).await.unwrap();
        assert_eq!((found.agreed, found.unanswered()), (0, found.invited));
        assert!(activities::update(&req, id, &moved, &chosen, new_id(), body).await.unwrap().intents.is_empty(), "saved twice");
        req.commit().await.unwrap();
    }
    let kept: i64 = db.owner.query_one("SELECT count(*) FROM activity_answers WHERE activity_id = $1", &[&id]).await.unwrap().get(0);
    assert_eq!(kept, 1, "history stays");
    let open: i64 = db.owner
        .query_one("SELECT count(*) FROM inbox_child_items WHERE notice_id = $1 AND closed_at IS NULL", &[&first_notice])
        .await
        .unwrap()
        .get(0);
    assert_eq!(open, 0, "the first invitation is closed");
    {
        let req = db.act_as(&mut app, teacher).await;
        let duty = activities::duty(&req, id).await.unwrap();
        assert!(duty.accepted.is_none() && !duty.reads && duty.can_reply);
    }
    {
        let req = db.act_as(&mut app, mother).await;
        let mine = activities::invitations(&req, Some(salma), true).await.unwrap();
        assert_eq!(mine.len(), 1);
        assert!(mine[0].notice_id != first_notice && mine[0].answer.is_none() && mine[0].can_answer);
    }

    // Removing her takes the card away; adding her back invites her afresh.
    {
        let req = db.act_as(&mut app, director).await;
        let others: Vec<Uuid> = activities::pupils(&req, id, false).await.unwrap().iter().map(|p| p.student_id).filter(|s| *s != salma).collect();
        let fewer = People { student_ids: others, ..Default::default() };
        activities::update(&req, id, &moved, &fewer, new_id(), body).await.unwrap();
        assert_eq!(activities::get(&req, id).await.unwrap().supervisors, 0);
        req.commit().await.unwrap();
    }
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(activities::invitations(&req, Some(salma), true).await.unwrap().is_empty());
    }
    {
        let req = db.act_as(&mut app, teacher).await;
        assert!(matches!(activities::duty(&req, id).await, Err(Refusal::NotFound)), "removed");
    }
    {
        let req = db.act_as(&mut app, director).await;
        activities::update(&req, id, &moved, &chosen, new_id(), body).await.unwrap();
        assert!(activities::pupils(&req, id, false).await.unwrap().iter().any(|p| p.student_id == salma && p.invitable()));
        activities::invite(&req, id, "دعوة: زيارة", new_id()).await.unwrap();
        activities::ask(&req, id).await.unwrap();
        req.commit().await.unwrap();
    }

    {
        let req = db.act_as(&mut app, director).await;
        assert!(matches!(activities::cancel(&req, id, "  ").await, Err(Refusal::Reason)));
    }
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(matches!(activities::cancel(&req, id, "مطر").await, Err(Refusal::Forbidden)));
    }
    {
        let req = db.act_as(&mut app, director).await;
        let sent = activities::cancel(&req, id, "سوء الأحوال الجوية").await.unwrap();
        assert!(sent.count > 0 && sent.intents.len() as i64 > sent.count, "families and the supervisor");
        assert!(activities::cancel(&req, id, "مطر").await.unwrap().intents.is_empty(), "once");
        let found = activities::get(&req, id).await.unwrap();
        assert_eq!((found.state, found.cancel_reason.as_deref()), (State::Cancelled, Some("سوء الأحوال الجوية")));
        req.commit().await.unwrap();
    }
    {
        let req = db.act_as(&mut app, director).await;
        assert!(matches!(activities::update(&req, id, &moved, &chosen, new_id(), body).await, Err(Refusal::Closed)));
    }
    for refused in [true, false] {
        let req = db.act_as(&mut app, director).await;
        if refused {
            assert!(matches!(activities::invite(&req, id, "x", new_id()).await, Err(Refusal::Closed)));
        } else {
            assert!(matches!(activities::remind(&req, id, None).await, Err(Refusal::Closed)));
        }
    }
    {
        let req = db.act_as(&mut app, mother).await;
        assert!(activities::invitations(&req, None, true).await.unwrap().iter().all(|i| i.activity_id != id), "off Home");
        let kept = activities::invitations(&req, Some(salma), false).await.unwrap();
        assert!(kept.iter().any(|i| i.activity_id == id && i.state == State::Cancelled && !i.can_answer));
        assert!(matches!(activities::answer_as_guardian(&req, id, salma, &agree()).await, Err(Refusal::Closed)));
    }
    let req = db.act_as(&mut app, teacher).await;
    let duty = activities::duty(&req, id).await.unwrap();
    assert!(duty.state == State::Cancelled && !duty.can_reply && !duty.reads);
}

/// FR-025: a register overlapping a published activity says who is out on it, and marks nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_register_overlapping_an_activity_flags_its_participants_only() {
    let Some(db) = TestDb::start().await else { return };
    verify_links(&db).await;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = req.actor.school.today;
    let id = new_id();
    // Ends at midnight: an answer can only be recorded until the activity ends.
    let ends = NaiveTime::from_hms_opt(23, 59, 0).unwrap();
    let d = Details { day: today, reply_by: Some(today), ends, ..details(today, true) };
    activities::create(&req, id, &d, &people()).await.unwrap();
    // A day register is the first session's of the day, so the class gets one session here.
    let during = new_id();
    owner_exec(
        &db,
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, $4, TIME '10:00', TIME '11:00', $5, 'scheduled', 'one_off')",
        &[&during, &ids::SIDR, &gid::SIDR_FIRST_A, &today, &seed::scheduling::staff::ids::STAFF_SIDR_AMINA],
    )
    .await;
    // Another activity the same day, after the session, that would take everyone.
    let later = new_id();
    let afternoon = Details { starts: NaiveTime::from_hms_opt(13, 0, 0).unwrap(), ends: NaiveTime::from_hms_opt(14, 0, 0).unwrap(), ..d.clone() };
    activities::create(&req, later, &Details { consent_required: false, reply_by: None, ..afternoon }, &people()).await.unwrap();
    activities::publish(&req, later).await.unwrap();
    let out = async |session| {
        let view = db::registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session, chrono::Utc::now()).await.unwrap();
        assert!(view.roster.iter().all(|e| e.mark.is_none()), "the flag is not a mark");
        view.roster.iter().filter(|e| e.activity).map(|e| e.student_id).collect::<Vec<_>>()
    };
    assert!(out(during).await.is_empty(), "a draft flags nobody");
    activities::publish(&req, id).await.unwrap();
    assert!(out(during).await.is_empty(), "consent is asked and nobody agreed; the later activity does not overlap");

    let pupils = activities::pupils(&req, id, false).await.unwrap();
    let in_group: Vec<Uuid> = db::registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, during, chrono::Utc::now())
        .await
        .unwrap()
        .roster
        .iter()
        .map(|e| e.student_id)
        .collect();
    let pupil = pupils.iter().find(|p| !p.guardians.is_empty() && in_group.contains(&p.student_id)).expect("a pupil of the class with a guardian");
    let answer = NewAnswer {
        id: new_id(),
        student_id: pupil.student_id,
        answer: Answer::Agree,
        note: None,
        guardian_id: Some(pupil.guardians[0].id),
        channel: Channel::Phone,
    };
    activities::record_answer(&req, id, &answer).await.unwrap();
    assert_eq!(out(during).await, vec![pupil.student_id]);
    activities::cancel(&req, id, "تأجلت").await.unwrap();
    assert!(out(during).await.is_empty(), "a cancelled activity flags nobody");
}

/// FR-027: the direction's notification centre lists replies: one a day per activity for the families'
/// answers, one per supervisor reply.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_direction_is_told_of_answers_and_supervisor_replies() {
    use db::notification_center::{Filter, Kind};
    let Some(db) = TestDb::start().await else { return };
    verify_links(&db).await;
    let mut app = db.app().await;
    let salma = seed::students::ids::STUDENT_SALMA;
    let id = new_id();
    {
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let chosen = People { supervisor_ids: vec![ids::PERSON_SIDR_AMINA], ..people() };
        activities::create(&req, id, &details(req.actor.school.today, true), &chosen).await.unwrap();
        activities::publish(&req, id).await.unwrap();
        activities::invite(&req, id, "دعوة: زيارة", new_id()).await.unwrap();
        activities::ask(&req, id).await.unwrap();
        req.commit().await.unwrap();
    }
    for answer in [Answer::Agree, Answer::Decline] {
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
        let new = activities::FamilyAnswer { id: new_id(), answer, note: None, channel: Channel::App };
        activities::answer_as_guardian(&req, id, salma, &new).await.unwrap();
        req.commit().await.unwrap();
    }
    let told = async |app: &mut _| {
        let req = db.act_as(app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        db::notification_center::entries(&req, Filter::All, None, 20)
            .await
            .unwrap()
            .iter()
            .filter(|e| matches!(e.kind, Kind::ActivityReply) && e.target_id == id)
            .count()
    };
    assert_eq!(told(&mut app).await, 1, "one entry a day, however many answers");
    {
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
        activities::reply(&req, id, new_id(), true).await.unwrap();
        req.commit().await.unwrap();
    }
    assert_eq!(told(&mut app).await, 2);
    // The entry opens the direction's activity page.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let entries = db::notification_center::entries(&req, Filter::All, None, 20).await.unwrap();
    let entry = entries.iter().find(|e| e.target_id == id).unwrap();
    let opens = app::notification_center::web_destination(&req.actor, entry);
    assert!(opens.ends_with(&format!("/director/office/activities/{id}")), "{opens}");
}
