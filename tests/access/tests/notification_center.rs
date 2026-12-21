use access_tests::{TestDb, new_id};
use seed::ids;
use uuid::Uuid;

#[tokio::test]
async fn entries_and_receipts_are_membership_scoped_and_append_only() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let actor = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let target: Uuid = new_id();
    let req = db.act_as(&mut conn, actor).await;
    db::notification_center::project(
        &req.tx, &[director], db::notification_center::Kind::Suggestion,
        target, &[target],
    ).await.unwrap();
    db::notification_center::project(
        &req.tx, &[director], db::notification_center::Kind::Suggestion,
        target, &[target],
    ).await.unwrap();
    let count: i64 = req.tx.query_one("SELECT count(*) FROM notification_center_entries", &[]).await.unwrap().get(0);
    assert_eq!(count, 0, "producer cannot read someone else's entry");
    req.commit().await.unwrap();

    let count: i64 = conn.query_one("SELECT count(*) FROM notification_center_entries", &[]).await.unwrap().get(0);
    assert_eq!(count, 0, "an unset context cannot read an entry");
    let other = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let count: i64 = other.tx.query_one("SELECT count(*) FROM notification_center_entries", &[]).await.unwrap().get(0);
    assert_eq!(count, 0, "another school cannot read the entry");
    other.commit().await.unwrap();

    let req = db.act_as(&mut conn, director).await;
    let row = req.tx.query_one(
        "SELECT id, target_id FROM notification_center_entries WHERE occurrence_id = $1", &[&target],
    ).await.unwrap();
    assert_eq!(row.get::<_, Uuid>(1), target);
    let id: Uuid = row.get(0);
    let sql = "INSERT INTO notification_center_reads (school_id, recipient_membership_id, alert_id)
               VALUES (app.current_school_id(), app.current_membership_id(), $1) ON CONFLICT DO NOTHING";
    assert_eq!(req.tx.execute(sql, &[&id]).await.unwrap(), 1);
    assert_eq!(req.tx.execute(sql, &[&id]).await.unwrap(), 0);
    req.commit().await.unwrap();

    {
        let actor = db.act_as(&mut conn, actor).await;
        assert!(actor.tx.execute(sql, &[&id]).await.is_err(), "cannot read-mark another membership's entry");
        actor.tx.rollback().await.unwrap();
    }

    let director = db.act_as(&mut conn, director).await;
    assert!(director.tx.execute("DELETE FROM notification_center_entries WHERE id = $1", &[&id]).await.is_err());
    director.tx.rollback().await.unwrap();
}

#[tokio::test]
async fn read_all_replay_leaves_later_events_unread_and_never_tallies_suggestions() {
    use db::notification_center as center;

    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let author = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let command = new_id();
    for index in 0..2 {
        let id = new_id();
        db.owner.execute(
            "INSERT INTO suggestions (id, school_id, author_person_id, author_role, body)
             SELECT $1, school_id, person_id, role, 'Fictional suggestion' FROM memberships WHERE id = $2",
            &[&id, &author],
        ).await.unwrap();
        let req = db.act_as(&mut conn, author).await;
        center::project(&req.tx, &[director], center::Kind::Suggestion, id, &[id]).await.unwrap();
        req.commit().await.unwrap();

        let req = db.act_as(&mut conn, director).await;
        assert_eq!(center::badge(&req).await.unwrap(), 0);
        assert!(center::read_all(&req, command).await.unwrap() == (index == 0));
        let unread = center::page(&req, center::Filter::Unread, None).await.unwrap();
        assert_eq!(unread.len(), index);
        assert_eq!(center::page(&req, center::Filter::FollowUp, None).await.unwrap().len(), index + 1);
        if let Some(entry) = unread.first() {
            let key = new_id();
            let changed = center::read(&req, entry.id, key, center::ReadOperation::Open).await.unwrap().unwrap().1;
            assert!(changed);
            let changed = center::read(&req, entry.id, key, center::ReadOperation::Open).await.unwrap().unwrap().1;
            assert!(!changed);
            assert!(matches!(center::read(&req, new_id(), key, center::ReadOperation::Open).await,
                Err(db::inbox::Refusal::KeyReused)));
        }
        req.commit().await.unwrap();
    }
}
