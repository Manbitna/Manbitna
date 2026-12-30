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

/// 041 FR-006, FR-010: each entry names its subject, a suggestion none, a source that is gone none, and
/// another school's director reads none of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_entry_names_what_it_is_about() {
    use db::notification_center::{self as center, Kind};

    let Some(db) = access_tests::attendance::start().await else { return };
    let (sidr, _) = access_tests::attendance::seed_both_schools(&db.owner).await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let (presence, note, extra, activity, suggestion, access) = (new_id(), new_id(), sidr.rows.session, new_id(), new_id(), new_id());
    // The rows alone, without the flows that write them: only what an entry points at matters here. This
    // database is the test's own, and its owner is no superuser, so it drops the three links left empty.
    db.owner
        .batch_execute(&format!(
            "ALTER TABLE presence_requests DROP CONSTRAINT presence_requests_school_id_id_fkey;
             ALTER TABLE extra_sessions DROP CONSTRAINT extra_sessions_school_id_type_id_fkey,
                 DROP CONSTRAINT extra_sessions_school_id_add_change_id_fkey, DISABLE TRIGGER USER;
             ALTER TABLE suggestions DISABLE TRIGGER USER;
             INSERT INTO presence_requests (id, school_id, student_id, urgent, reason, sent_by)
                 VALUES ('{presence}', '{school}', '{pupil}', true, 'medical_emergency', '{director}');
             INSERT INTO behaviour_notes (id, school_id, client_note_id, student_id, author_membership_id, author_role, audience)
                 VALUES ('{note}', '{school}', '{note}', '{pupil}', '{director}', 'director', 'direction');
             INSERT INTO extra_sessions (school_id, session_id, type_id, add_change_id, added_by, added_by_role, channel)
                 VALUES ('{school}', '{extra}', '{note}', '{note}', '{director}', 'office', 'web');
             INSERT INTO activities (id, school_id, name, place, day, starts, ends, consent_required, created_by)
                 VALUES ('{activity}', '{school}', 'زيارة المتحف', 'المتحف', current_date, '09:00', '10:00', false, '{director}');
             INSERT INTO suggestions (id, school_id, author_person_id, author_role, body)
                 SELECT '{suggestion}', school_id, person_id, role, 'اقتراح سري' FROM memberships WHERE id = '{teacher}';
             INSERT INTO operator_accesses (id, school_id, operator_account_id, membership_id, level, reason)
                 SELECT '{access}', school_id, account_id, id, 'read', 'debug' FROM memberships WHERE id = '{director}';",
            school = ids::SIDR,
            pupil = sidr.rows.student,
            teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
        ))
        .await
        .unwrap();
    let mut conn = db.app().await;
    for (kind, target) in [
        (Kind::PresenceEscalation, presence),
        (Kind::BehaviourNote, note),
        (Kind::CoverWork, sidr.absence),
        (Kind::CoverWork, sidr.decision),
        (Kind::ExtraSession, extra),
        (Kind::ActivityReply, activity),
        (Kind::Suggestion, suggestion),
        (Kind::OperatorAccess, access),
    ] {
        let req = db.act_as(&mut conn, director).await;
        center::project(&req.tx, &[director, ids::MEMBERSHIP_SIDR_YUSUF], kind, target, &[target]).await.unwrap();
        req.commit().await.unwrap();
    }
    let one = async |sql: &str, id: Uuid| -> String { db.owner.query_one(sql, &[&id]).await.unwrap().get(0) };
    let pupil = one("SELECT coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.id = s.person_id WHERE s.id = $1", sidr.rows.student).await;
    let teacher = one("SELECT coalesce(p.name_ar, p.name_latin) FROM staff s JOIN persons p ON p.id = s.person_id WHERE s.id = $1", sidr.rows.staff).await;
    let group = one("SELECT label FROM groups WHERE id = $1", sidr.rows.group).await;
    let address = one("SELECT a.email::text FROM accounts a JOIN memberships m ON m.account_id = a.id WHERE m.id = $1", director).await;
    let away: chrono::NaiveDate = db.owner.query_one("SELECT (starts_at AT TIME ZONE 'Africa/Algiers')::date FROM teacher_absences WHERE id = $1", &[&sidr.absence]).await.unwrap().get(0);

    let req = db.act_as(&mut conn, director).await;
    let entries = center::entries(&req, center::Filter::All, None, 50).await.unwrap();
    let of = |target: Uuid| entries.iter().find(|e| e.target_id == target).unwrap_or_else(|| panic!("no entry for {target}")).subject.clone();
    assert_eq!(of(presence).name.as_deref(), Some(pupil.as_str()));
    assert_eq!(of(note).name.as_deref(), Some(pupil.as_str()));
    assert_eq!((of(sidr.absence).name.as_deref(), of(sidr.absence).day), (Some(teacher.as_str()), Some(away)));
    let decided = of(sidr.decision);
    assert!(decided.name.as_deref() == Some(group.as_str()) && decided.day.is_some() && decided.starts.is_some(), "{decided:?}");
    let added = of(extra);
    assert!(added.name.as_deref() == Some(group.as_str()) && added.day.is_some() && added.other.is_some(), "{added:?}");
    assert_eq!(of(activity).name.as_deref(), Some("زيارة المتحف"));
    assert_eq!(of(access).name.as_deref(), Some(address.as_str()));
    assert_eq!(of(suggestion), center::Subject::default(), "a suggestion stays generic");
    // Opening one keeps the day the cover desk opens on (041 FR-006).
    let absence = entries.iter().find(|e| e.target_id == sidr.absence).unwrap();
    assert_eq!(center::read(&req, absence.id, new_id(), center::ReadOperation::Open).await.unwrap().unwrap().0.subject.day, Some(away));
    req.commit().await.unwrap();

    // An administrator without the note's access sees no such entry at all; another school sees nothing.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    let entries = center::entries(&req, center::Filter::All, None, 50).await.unwrap();
    assert!(entries.iter().all(|e| e.target_id != note && e.target_id != suggestion) && entries.iter().any(|e| e.target_id == activity));
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(center::entries(&req, center::Filter::All, None, 50).await.unwrap().is_empty());
    req.commit().await.unwrap();
}
