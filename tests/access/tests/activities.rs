//! School activities (feature 047, milestone 1: US1 and US3), through the repository the web pages
//! and the API call, on the fixture schools. Only the direction writes or reads; one school never
//! sees another's; drafts can be discarded; answers count once per pupil; numbers need the grant.

use access_tests::{TestDb, new_id};
use chrono::{Duration, NaiveTime};
use db::activities::{self, NewAnswer, People, Refusal};
use domain::activities::{Answer, Channel, Details, State, SupervisorKind};
use seed::ids;
use seed::scheduling::groups::ids as gid;
use uuid::Uuid;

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
    activities::update_draft(&req, id, &details(today, true), &people()).await.unwrap();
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
    assert!(matches!(activities::update_draft(&req, id, &details(today, true), &stranger).await, Err(Refusal::Supervisor)));

    activities::publish(&req, id).await.unwrap();
    activities::publish(&req, id).await.unwrap();
    assert!(matches!(activities::discard(&req, id).await, Err(Refusal::NotDraft)));
    assert!(matches!(activities::update_draft(&req, id, &details(today, true), &people()).await, Err(Refusal::NotDraft)));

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
