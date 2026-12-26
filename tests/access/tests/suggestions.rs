//! Feature 030: who may send, who may read, and what another role, person or school sees.

use access_tests::{TestDb, new_id};
use db::context::Request;
use db::suggestions::{self, Refusal};
use domain::suggestions::{Access, State};
use seed::ids;
use uuid::Uuid;

/// Rows row-level security lets this request read, without the queries' own narrowing.
async fn raw(req: &Request<'_>, id: Uuid) -> (i64, i64) {
    let r = req
        .tx
        .query_one(
            "SELECT (SELECT count(*) FROM suggestions WHERE id = $1), (SELECT count(*) FROM suggestion_events WHERE suggestion_id = $1)",
            &[&id],
        )
        .await
        .unwrap();
    (r.get(0), r.get(1))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_entry_is_readable_by_its_author_in_that_role_and_by_the_school_directors_only() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let id = new_id();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    suggestions::send(&req, id, "رف للوسائل التعليمية", None).await.unwrap();
    assert_eq!(raw(&req, id).await, (1, 0));
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    suggestions::act(&req, id, 1, State::Adopted, "سننفذها", "").await.unwrap();
    assert_eq!(raw(&req, id).await, (1, 1));
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(raw(&req, id).await, (1, 1));
    req.commit().await.unwrap();

    // The same person as a guardian, another member of the school, and another school's director.
    for other in [ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::MEMBERSHIP_SIDR_YUSUF, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        let req = db.act_as(&mut conn, other).await;
        assert_eq!(raw(&req, id).await, (0, 0), "{other}");
        assert!(suggestions::get(&req, id).await.unwrap().is_none());
        req.commit().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staff_send_only_while_the_school_allows_it_and_keep_their_history() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(suggestions::access(&req.tx, &req.actor).await.unwrap(), Access { can_send: false, visible: false });
    assert!(matches!(suggestions::send(&req, new_id(), "فكرة", None).await, Err(Refusal::NotAllowed)));
    drop(req);

    for (on, expected) in [(true, Access { can_send: true, visible: true }), (false, Access { can_send: false, visible: true })] {
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        suggestions::set_participation(&req, on, false, "قرار المجلس").await.unwrap();
        req.commit().await.unwrap();

        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
        if on {
            suggestions::send(&req, new_id(), "فكرة", None).await.unwrap();
        }
        assert_eq!(suggestions::access(&req.tx, &req.actor).await.unwrap(), expected);
        assert_eq!(suggestions::mine(&req, 10, 0).await.unwrap().len(), 1);
        req.commit().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_whose_assignments_ended_has_no_box() {
    let Some(db) = TestDb::start().await else { return };
    db.owner_connection()
        .await
        .execute("UPDATE public.teaching_assignments SET starts_on = current_date - 20, ends_on = current_date - 10, ended_reason = 'انتهى التكليف'", &[])
        .await
        .unwrap();
    db.owner_connection().await.execute("UPDATE public.cover_assignments SET ended_at = now() WHERE ended_at IS NULL", &[]).await.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(suggestions::access(&req.tx, &req.actor).await.unwrap(), Access { can_send: false, visible: false });
}
