//! 055: what a release withdrawal writes. It closes one school's lesson, says why, and leaves the
//! other school's lesson open (FR-007, constitution IV). Who is released is tested over HTTP in
//! `crates/app/tests/release.rs`.

use access_tests::{TestDb, new_id};
use app::release::{Releases, TEACHER_FLAG, field, withdraw_lessons};
use db::context::begin_job;
use db::voice_lessons;
use seed::ids::{MEMBERSHIP_NOUR_DIRECTOR, MEMBERSHIP_NOUR_YUSUF, MEMBERSHIP_SIDR_AMINA_TEACHER, MEMBERSHIP_SIDR_DIRECTOR, NOUR, SIDR};
use uuid::Uuid;

/// The director opts the school in and the teacher starts a lesson for their first group.
async fn live_lesson(db: &TestDb, director: Uuid, teacher: Uuid) -> Uuid {
    let (group, staff): (Uuid, Uuid) = {
        let row = db.owner.query_one(
            "SELECT a.group_id, st.id FROM memberships m
               JOIN staff st ON (st.school_id, st.person_id) = (m.school_id, m.person_id)
               JOIN teaching_assignments a ON (a.school_id, a.staff_id) = (st.school_id, st.id)
              WHERE m.id = $1 AND a.ends_on IS NULL ORDER BY a.group_id LIMIT 1",
            &[&teacher],
        ).await.unwrap();
        (row.get(0), row.get(1))
    };
    let school: Uuid = db.owner.query_one("SELECT school_id FROM memberships WHERE id = $1", &[&teacher]).await.unwrap().get(0);
    let session = crate::voice_lessons::session_now(db, school, group, staff).await;
    let mut app = db.app().await;
    let request = db.act_as(&mut app, director).await;
    voice_lessons::set_enabled(&request, true).await.unwrap();
    request.commit().await.unwrap();
    let request = db.act_as(&mut app, teacher).await;
    let audience = voice_lessons::audience(&request, session).await.unwrap();
    let started = voice_lessons::start(&request, session, new_id(), &audience.revision, None).await.unwrap();
    request.commit().await.unwrap();
    started.id
}

#[tokio::test]
async fn withdrawing_closes_one_lesson_of_one_school_and_records_why() {
    let Some(db) = TestDb::start().await else { return };
    let sidr = live_lesson(&db, MEMBERSHIP_SIDR_DIRECTOR, MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let nour = live_lesson(&db, MEMBERSHIP_NOUR_DIRECTOR, MEMBERSHIP_NOUR_YUSUF).await;

    let mut app = db.app().await;
    let job = begin_job(&mut app, SIDR, new_id()).await.unwrap();
    assert_eq!(voice_lessons::open_hosts(&job).await.unwrap(), [(sidr, MEMBERSHIP_SIDR_AMINA_TEACHER)]);
    // Another school's lesson is out of reach, even by its id.
    voice_lessons::withdraw(&job, nour).await.unwrap();
    voice_lessons::withdraw(&job, sidr).await.unwrap();
    voice_lessons::withdraw(&job, sidr).await.unwrap();
    job.commit().await.unwrap();

    let reason = |id: Uuid| {
        let db = &db;
        async move {
            db.owner.query_one("SELECT close_reason FROM voice_lessons WHERE id = $1", &[&id]).await.unwrap().get::<_, Option<String>>(0)
        }
    };
    assert_eq!(reason(sidr).await.as_deref(), Some("withdrawn"));
    assert_eq!(reason(nour).await, None);
    let audited: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'voice.lesson_ended' AND reason = 'withdrawn'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1, "one event, for {NOUR} none");
}

#[tokio::test]
async fn the_sweep_closes_a_lesson_only_when_its_host_is_explicitly_released_off() {
    let Some(db) = TestDb::start().await else { return };
    let lesson = live_lesson(&db, MEMBERSHIP_SIDR_DIRECTOR, MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let open = || async {
        db.owner.query_one("SELECT closed_at IS NULL FROM voice_lessons WHERE id = $1", &[&lesson]).await.unwrap().get::<_, bool>(0)
    };
    let sweep = async |releases: &'static Releases| {
        let mut app = db.app().await;
        let job = begin_job(&mut app, SIDR, new_id()).await.unwrap();
        withdraw_lessons(&job, SIDR, releases).await.unwrap();
        job.commit().await.unwrap();
    };

    // A lesson that already expired is not the release's to close, even though nothing stamped it.
    db.owner.execute("UPDATE voice_lessons SET started_at = now() - interval '2 minutes', deadline = now() - interval '1 minute' WHERE id = $1", &[&lesson]).await.unwrap();
    sweep(Releases::fixed(|_, _| Some(false))).await;
    assert!(open().await);
    db.owner.execute("UPDATE voice_lessons SET deadline = now() + interval '1 hour' WHERE id = $1", &[&lesson]).await.unwrap();

    // Unknown, and another teacher excluded: the lesson stays.
    sweep(Releases::fixed(|_, _| None)).await;
    sweep(Releases::fixed(|flag, context| Some(flag != TEACHER_FLAG || field(context, "teacherId") == Some(MEMBERSHIP_SIDR_AMINA_TEACHER.to_string().as_str())))).await;
    assert!(open().await);
    // The host excluded: it closes.
    sweep(Releases::fixed(|flag, context| Some(flag != TEACHER_FLAG || field(context, "teacherId") != Some(MEMBERSHIP_SIDR_AMINA_TEACHER.to_string().as_str())))).await;
    assert!(!open().await);
}
