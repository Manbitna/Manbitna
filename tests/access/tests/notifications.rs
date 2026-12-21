//! 037 FR-002 and FR-004: preferences belong to one active school membership.
use access_tests::TestDb;
use db::notifications;
use domain::notifications::Category;
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn preferences_default_on_and_are_isolated_by_membership_and_school() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(notifications::preferences(&req).await.unwrap().is_empty());
    notifications::set_preference(&req, Category::Attendance, false)
        .await
        .unwrap();
    assert_eq!(
        notifications::preferences(&req).await.unwrap(),
        vec![(Category::Attendance, false)]
    );
    assert!(
        notifications::set_preference(&req, Category::EssentialNotices, false)
            .await
            .is_err()
    );
    req.commit().await.unwrap();

    for other in [family::MEMBERSHIP_SIDR_KARIM, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        let req = db.act_as(&mut conn, other).await;
        assert!(notifications::preferences(&req).await.unwrap().is_empty());
        let visible: i64 = req
            .tx
            .query_one("SELECT count(*) FROM notification_preferences", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(visible, 0);
        req.commit().await.unwrap();
    }
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(
        notifications::preferences(&req).await.unwrap(),
        vec![(Category::Attendance, false)]
    );
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn optional_notice_is_suppressed_but_urgent_notice_is_not() {
    use access_tests::{inbox as fixtures, new_id};
    use db::{context::begin_job, inbox::dispatch};
    use domain::inbox::{Flags, Selection};

    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    dispatch::register(
        &req,
        dispatch::Device::Fcm("fictional-device-037"),
        new_id(),
    )
    .await
    .unwrap();
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    req.commit().await.unwrap();

    for (flags, expected) in [
        (Flags::default(), false),
        (
            Flags {
                important: true,
                request_acknowledgement: true,
                ..Flags::default()
            },
            true,
        ),
    ] {
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let notice = fixtures::publish(&req, Selection::AllGuardians, flags).await;
        let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence)
            .await
            .unwrap()
            .unwrap();
        req.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let work = dispatch::expand(&job, intent).await.unwrap();
        assert_eq!(work.dispatches.len(), 1);
        job.commit().await.unwrap();
        // Change the preference after fan-out: dispatch must re-check it at claim time.
        let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
        notifications::set_preference(&req, Category::SchoolNotices, false)
            .await
            .unwrap();
        req.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let claim = dispatch::claim(&job, work.dispatches[0], new_id())
            .await
            .unwrap();
        assert_eq!(claim.target.is_some(), expected);
        assert!(
            claim.fallback.is_none(),
            "category opt-out must not trigger email fallback"
        );
        job.commit().await.unwrap();
    }
}

/// 037 FR-015, FR-019, FR-022 (amended 2026-12-20): the urgent category cannot be switched off, the
/// optional ones default on and stay per membership and school, and staff categories never show for a
/// guardian.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn categories_038_040_urgent_is_mandatory_optional_ones_stay_per_membership() {
    use domain::Role;
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(
        notifications::set_preference(&req, Category::UrgentPresenceRequests, false)
            .await
            .is_err()
    );
    notifications::set_preference(&req, Category::TeacherNotes, false)
        .await
        .unwrap();
    assert_eq!(
        notifications::preferences(&req).await.unwrap(),
        vec![(Category::TeacherNotes, false)]
    );
    req.commit().await.unwrap();
    // Even written around the app, the mandatory category has no stored row.
    assert!(
        db.owner
            .execute(
                "INSERT INTO notification_preferences (school_id, membership_id, category, enabled)
                 VALUES ($1, $2, 'urgent_presence_requests', false)",
                &[&ids::SIDR, &family::MEMBERSHIP_SIDR_FATIMA],
            )
            .await
            .is_err()
    );

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    notifications::set_preference(&req, Category::ExtraSessions, false)
        .await
        .unwrap();
    req.commit().await.unwrap();
    for other in [family::MEMBERSHIP_SIDR_KARIM, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        let req = db.act_as(&mut conn, other).await;
        assert!(notifications::preferences(&req).await.unwrap().is_empty());
        for category in [Category::TeacherNotes, Category::ExtraSessions] {
            assert!(category.enabled(None), "on by default");
        }
        req.commit().await.unwrap();
    }
    assert!(!Category::ExtraSessions.reaches(Role::Guardian));
    assert!(Category::UrgentPresenceRequests.reaches(Role::Guardian));
    for role in Role::ALL {
        assert!(!Category::ExtraSessions.in_settings(role), "no producer yet");
    }
}
