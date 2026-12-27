//! 052 revision 3: audio belongs to one timetable session and to whoever teaches it now.

use access_tests::{TestDb, new_id};
use db::voice_lessons::{self as voice, Action, Refusal};
use seed::ids;
use db::context::{Request, begin_job, begin_request};
use db::voice_lessons::media;
use db::tokio_postgres::Client;
use uuid::Uuid;

const TEACHER: Uuid = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

struct School {
    db: TestDb,
    group: Uuid,
    staff: Uuid,
    session: Uuid,
    /// One sign-in per member: a voice seat belongs to the device that took it.
    signed_in: std::cell::RefCell<std::collections::HashMap<Uuid, Vec<u8>>>,
}

impl School {
    async fn act_as<'a>(&self, conn: &'a mut Client, member: Uuid) -> Request<'a> {
        let known = self.signed_in.borrow().get(&member).cloned();
        let token = match known {
            Some(token) => token,
            None => {
                let token = self.db.session_for(member).await;
                self.signed_in.borrow_mut().insert(member, token.clone());
                token
            }
        };
        begin_request(conn, &token, member, new_id()).await.unwrap().unwrap()
    }
}

/// Sidr with voice on and one of Amina's groups in a lesson that started ten minutes ago.
async fn school() -> Option<School> {
    let db = TestDb::start().await?;
    db.owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
              WHERE school_id = $2 AND verified_at IS NULL AND ends_on IS NULL",
            &[&DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    db.owner
        .execute("UPDATE guardians SET identity_verified_at = now(), identity_verified_by = $1,
                    identity_verification_document = 'id_card'
              WHERE school_id = $2 AND identity_verified_at IS NULL", &[&DIRECTOR, &ids::SIDR])
        .await
        .unwrap();
    let row = db
        .owner
        .query_one(
            "SELECT a.group_id, st.id FROM memberships m
               JOIN staff st ON (st.school_id, st.person_id) = (m.school_id, m.person_id)
               JOIN teaching_assignments a ON (a.school_id, a.staff_id) = (st.school_id, st.id)
               JOIN group_enrolments e ON (e.school_id, e.group_id) = (a.school_id, a.group_id)
              WHERE m.id = $1 AND a.ends_on IS NULL AND e.ends_on IS NULL
              GROUP BY 1, 2 ORDER BY count(*) DESC, 1 LIMIT 1",
            &[&TEACHER],
        )
        .await
        .unwrap();
    let (group, staff): (Uuid, Uuid) = (row.get(0), row.get(1));
    let session = session_now(&db, ids::SIDR, group, staff).await;
    db.owner
        .execute("INSERT INTO voice_policies (school_id, enabled) VALUES ($1, true)", &[&ids::SIDR])
        .await
        .unwrap();
    Some(School { db, group, staff, session, signed_in: Default::default() })
}

pub(crate) async fn session_now(db: &TestDb, school: Uuid, group: Uuid, staff: Uuid) -> Uuid {
    let id = new_id();
    db.owner
        .execute(
            "UPDATE sessions s SET status = 'cancelled', cancel_reason = 'office' FROM schools sc
              WHERE sc.id = s.school_id AND s.school_id = $1 AND s.status <> 'cancelled'
                AND s.session_date = (now() AT TIME ZONE sc.timezone)::date",
            &[&school],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source)
             SELECT $1, sc.id, $3, local.at::date,
                    CASE WHEN (local.at - interval '10 minutes')::date = local.at::date
                         THEN (local.at - interval '10 minutes')::time ELSE time '00:00' END,
                    CASE WHEN (local.at + interval '50 minutes')::date = local.at::date
                         THEN (local.at + interval '50 minutes')::time ELSE time '23:59:59' END,
                    $4, 'one_off'
               FROM schools sc, LATERAL (SELECT now() AT TIME ZONE sc.timezone AS at) local
              WHERE sc.id = $2",
            &[&id, &school, &group, &staff],
        )
        .await
        .unwrap();
    id
}

async fn start(school: &School, operation: Uuid, only: Option<&[Uuid]>) -> Result<voice::Started, Refusal> {
    let mut conn = school.db.app().await;
    let req = school.act_as(&mut conn, TEACHER).await;
    let audience = voice::audience(&req, school.session).await?;
    let started = voice::start(&req, school.session, operation, &audience.revision, only).await?;
    req.commit().await.unwrap();
    Ok(started)
}

async fn act(school: &School, member: Uuid, lesson: Uuid, child: Option<Uuid>, action: Action, generation: Option<i64>) -> Result<(), Refusal> {
    let mut conn = school.db.app().await;
    let req = school.act_as(&mut conn, member).await;
    voice::act(&req, lesson, child, action, generation).await?;
    req.commit().await.unwrap();
    Ok(())
}

async fn room(school: &School, member: Uuid, lesson: Uuid, child: Option<Uuid>) -> Result<voice::Room, Refusal> {
    let mut conn = school.db.app().await;
    let req = school.act_as(&mut conn, member).await;
    voice::room(&req, lesson, child).await
}

/// A guardian with an account, and their invited child.
async fn invited_guardian(school: &School, lesson: Uuid) -> (Uuid, Uuid) {
    let row = school
        .db
        .owner
        .query_one(
            "SELECT membership_id, pupil_id FROM voice_recipients
              WHERE lesson_id = $1 AND guardian_link_id IS NOT NULL ORDER BY membership_id, pupil_id LIMIT 1",
            &[&lesson],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}

#[tokio::test]
async fn one_broadcast_per_session_and_restart_after_stop() {
    let Some(school) = school().await else { return };
    let first = new_id();
    assert!(start(&school, first, None).await.unwrap().created);
    // A second start on the same session returns the running broadcast.
    let again = start(&school, new_id(), None).await.unwrap();
    assert_eq!((again.id, again.created), (first, false));

    act(&school, TEACHER, first, None, Action::End, Some(1)).await.unwrap();
    let second = new_id();
    assert!(start(&school, second, None).await.unwrap().created);
    assert!(room(&school, TEACHER, first, None).await.unwrap().ended);
    assert!(!room(&school, TEACHER, second, None).await.unwrap().ended);
}

#[tokio::test]
async fn a_moved_or_cancelled_session_ends_its_audio() {
    let Some(school) = school().await else { return };
    let lesson = new_id();
    start(&school, lesson, None).await.unwrap();
    let (guardian, child) = invited_guardian(&school, lesson).await;
    assert!(room(&school, guardian, lesson, Some(child)).await.is_ok());

    school
        .db
        .owner
        .execute("UPDATE sessions SET status = 'cancelled', cancel_reason = 'office' WHERE id = $1", &[&school.session])
        .await
        .unwrap();

    assert!(matches!(room(&school, TEACHER, lesson, None).await, Err(Refusal::NotFound)));
    assert!(matches!(room(&school, guardian, lesson, Some(child)).await, Err(Refusal::NotFound)));
    assert!(matches!(start(&school, new_id(), None).await, Err(Refusal::NotFound)));
}

#[tokio::test]
async fn only_the_current_teacher_of_a_running_session_may_start() {
    let Some(school) = school().await else { return };
    school
        .db
        .owner
        .execute("UPDATE sessions SET teacher_id = NULL WHERE id = $1", &[&school.session])
        .await
        .unwrap();
    assert!(matches!(start(&school, new_id(), None).await, Err(Refusal::NotFound)));

    school
        .db
        .owner
        .execute(
            "UPDATE sessions SET teacher_id = $2, session_date = session_date - 1 WHERE id = $1",
            &[&school.session, &school.staff],
        )
        .await
        .unwrap();
    assert!(matches!(start(&school, new_id(), None).await, Err(Refusal::NotFound)));
    let _ = school.group;
}

#[tokio::test]
async fn unselected_pupils_and_other_schools_see_nothing() {
    let Some(school) = school().await else { return };
    let row = school
        .db
        .owner
        .query_one(
            "SELECT student_id FROM group_enrolments WHERE school_id = $1 AND group_id = $2 AND ends_on IS NULL
              ORDER BY student_id LIMIT 1",
            &[&ids::SIDR, &school.group],
        )
        .await
        .unwrap();
    let only: Uuid = row.get(0);
    let lesson = new_id();
    start(&school, lesson, Some(&[only])).await.unwrap();
    let invited: Vec<Uuid> = school
        .db
        .owner
        .query("SELECT pupil_id FROM voice_invitees WHERE lesson_id = $1", &[&lesson])
        .await
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect();
    assert_eq!(invited, vec![only]);
    let strangers: i64 = school
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM voice_recipients WHERE lesson_id = $1 AND pupil_id <> $2",
            &[&lesson, &only],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(strangers, 0);
    assert!(matches!(
        room(&school, ids::MEMBERSHIP_NOUR_DIRECTOR, lesson, None).await,
        Err(Refusal::NotFound)
    ));
}

#[tokio::test]
async fn a_turn_needs_no_raised_hand_and_can_be_declined() {
    let Some(school) = school().await else { return };
    let lesson = new_id();
    start(&school, lesson, None).await.unwrap();
    let (guardian, child) = invited_guardian(&school, lesson).await;
    act(&school, guardian, lesson, Some(child), Action::Join, None).await.unwrap();

    act(&school, TEACHER, lesson, None, Action::Offer(child), Some(1)).await.unwrap();
    assert!(room(&school, guardian, lesson, Some(child)).await.unwrap().offered);
    act(&school, guardian, lesson, Some(child), Action::Decline, Some(1)).await.unwrap();
    let seat = room(&school, guardian, lesson, Some(child)).await.unwrap();
    assert!(!seat.offered && !seat.speaking);
}

#[tokio::test]
async fn an_away_seat_expires_and_an_abandoned_room_closes() {
    let Some(school) = school().await else { return };
    let lesson = new_id();
    start(&school, lesson, None).await.unwrap();
    let (guardian, child) = invited_guardian(&school, lesson).await;
    act(&school, guardian, lesson, Some(child), Action::Join, None).await.unwrap();
    // The seat as a live admission leaves it.
    let owner = |sql: &'static str| async {
        school.db.owner.execute(sql, &[&lesson]).await.unwrap();
    };
    owner("UPDATE voice_lessons SET realtime = true, provider_meeting_id = app.uuid_v7(), media_live_at = now() WHERE id = $1").await;
    owner("UPDATE voice_invitees SET provider_id = app.uuid_v7(), provider_alias = app.uuid_v7(), seen_at = now() WHERE lesson_id = $1 AND session_id IS NOT NULL").await;

    let report = async |generation: i64, sequence: i64, away: bool| {
        let mut conn = school.db.app().await;
        let req = school.act_as(&mut conn, guardian).await;
        let result = media::presence(&req, lesson, Some(child), generation, sequence, away).await;
        req.commit().await.unwrap();
        result
    };
    let away_since = async || -> bool {
        school.db.owner
            .query_one("SELECT away_since IS NOT NULL FROM voice_invitees WHERE lesson_id = $1 AND pupil_id = $2", &[&lesson, &child])
            .await.unwrap().get(0)
    };
    report(1, 2, true).await.unwrap();
    // An older report and an older device change nothing.
    report(1, 1, false).await.unwrap();
    assert!(matches!(report(0, 3, false).await, Err(Refusal::Stale)));
    assert!(away_since().await);

    let job = async |run_empty: bool| {
        let mut conn = school.db.app().await;
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        if run_empty {
            media::mark_empty(&job).await.unwrap();
        }
        let seats = media::expired_participants(&job, 8).await.unwrap();
        for seat in &seats {
            media::mark_participant_revoked(&job, *seat).await.unwrap();
        }
        let rooms = media::due_rooms(&job, 4).await.unwrap();
        job.commit().await.unwrap();
        (seats.len(), rooms.len())
    };
    assert_eq!(job(false).await, (0, 0), "a short absence keeps the seat");
    owner("UPDATE voice_invitees SET away_since = now() - interval '33 minutes' WHERE lesson_id = $1 AND away_since IS NOT NULL").await;
    // A late return cannot revive an expired seat.
    report(1, 4, false).await.unwrap();
    assert!(away_since().await);
    assert_eq!(job(false).await.0, 1);
    assert_eq!(job(true).await, (0, 0), "a newly empty room has its grace");
    owner("UPDATE voice_lessons SET empty_since = now() - interval '6 minutes' WHERE id = $1").await;
    assert_eq!(job(true).await, (0, 1));
}
