//! 040 behaviour notes (FR-041, FR-042, SC-003): isolation, who writes and reads, the family copy
//! through its 005 item, the direction's actions, several pupils at once, corrections and
//! withdrawals.
use access_tests::{TestDb, new_id};
use db::behaviour::{self as bn, Audience, Kind, Refusal, direction, read, send, versions};
use db::context::Request;
use db::inbox::{self, ReceiptEvent};
use seed::ids;
use uuid::Uuid;

const ITEM_BODY: &str = "ملاحظة من المدرسة";

fn notes(students: &[Uuid], kind: Kind, motives: &[&str], audience: Audience) -> send::NewNotes {
    send::NewNotes {
        pupils: students.iter().map(|s| send::NewPupil { client_note_id: new_id(), student_id: *s }).collect(),
        kind,
        motives: motives.iter().map(|m| m.to_string()).collect(),
        body: Some("نص قصير هادئ".into()),
        audience,
        group_id: None,
        session_ref: None,
        written_by: None,
    }
}

fn keys() -> send::Keys {
    send::Keys { draft: new_id(), publish: new_id(), batch: new_id() }
}

async fn send_as(req: &Request<'_>, n: &send::NewNotes) -> Result<send::Sent, Refusal> {
    send::send(req, n, keys(), ITEM_BODY).await
}

/// The guardian membership of a verified link to `student` (the fixture's family).
async fn guardian_of(db: &TestDb, student: Uuid) -> Uuid {
    db.owner
        .query_one(
            "SELECT m.id FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
             JOIN memberships m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian' AND m.status = 'active'
             WHERE l.student_id = $1 AND l.verified_at IS NOT NULL ORDER BY m.id LIMIT 1",
            &[&student],
        )
        .await
        .expect("a verified guardian with a membership")
        .get(0)
}

async fn start() -> Option<(TestDb, access_tests::attendance::School004, access_tests::attendance::School004)> {
    let db = access_tests::attendance::start().await?;
    let (sidr, nour) = access_tests::attendance::seed_both_schools(&db.owner).await;
    db.owner
        .execute(
            "UPDATE guardian_links l SET verified_at = now(), verification_document = 'id_card',
                 verified_by = (SELECT m.id FROM memberships m WHERE m.school_id = l.school_id AND m.role = 'director' LIMIT 1)
             WHERE student_id IN ($1, $2) AND verified_at IS NULL",
            &[&sidr.rows.student, &nour.rows.student],
        )
        .await
        .unwrap();
    Some((db, sidr, nour))
}

/// FR-041, FR-042, SC-003: two schools, each sees only its own notes; nothing without a context.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_schools_never_see_each_others_notes() {
    let Some((db, sidr, nour)) = start().await else { return };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sent = send_as(&req, &notes(&[sidr.rows.student], Kind::Praise, &["praise.tidy"], Audience::Both)).await.unwrap();
    let note = sent.notes[0].id;
    direction::send_staff_message(&req, note, new_id(), "رسالة").await.unwrap();
    direction::set_follow_up(&req, note, direction::FollowUp::On(req.actor.school.today)).await.unwrap();
    direction::detail(&req, note, true).await.unwrap();
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    // Constitution VI: the second fixture school (its own days, terms and branding) runs US1, US3, US6.
    let theirs = send_as(&req, &notes(&[nour.rows.student], Kind::Concern, &["concern.talking"], Audience::Direction)).await.unwrap();
    let feed = read::list(&req, &read::Filter::default()).await.unwrap();
    assert_eq!(feed.rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![theirs.notes[0].id]);
    direction::set_follow_up(&req, theirs.notes[0].id, direction::FollowUp::On(req.actor.school.today)).await.unwrap();
    assert_eq!(read::list(&req, &read::Filter::default()).await.unwrap().summary.follow_ups_due, 1);
    let timeline = read::timeline(&req, nour.rows.student).await.unwrap();
    assert_eq!(timeline.rows.len(), 1);
    assert_eq!(timeline.terms.iter().map(|t| t.concern).sum::<i64>(), 1, "counted in Nour's own current term");
    // A pupil of the other school is out of reach.
    assert!(matches!(
        send_as(&req, &notes(&[sidr.rows.student], Kind::Praise, &["praise.tidy"], Audience::Direction)).await,
        Err(Refusal::Forbidden)
    ));
    assert!(matches!(bn::note(&req, note).await, Err(Refusal::Missing)));
    for table in ["behaviour_notes", "behaviour_note_versions", "behaviour_note_events", "behaviour_note_items",
                  "behaviour_note_reads", "behaviour_note_staff_messages"] {
        let theirs: i64 = req.tx.query_one(&format!("SELECT count(*) FROM {table} WHERE school_id <> app.current_school_id()"), &[])
            .await.unwrap().get(0);
        assert_eq!(theirs, 0, "{table}");
        let all: i64 = db.owner.query_one(&format!("SELECT count(DISTINCT school_id) FROM {table}"), &[]).await.unwrap().get(0);
        assert!(all >= 1, "{table} has rows");
    }
    req.commit().await.unwrap();
    // No context, no rows.
    let plain = db.app().await;
    let none: i64 = plain.query_one("SELECT count(*) FROM behaviour_notes", &[]).await.map(|r| r.get(0)).unwrap_or(0);
    assert_eq!(none, 0);
    // No UPDATE or DELETE for the app (constitution IV).
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(req.tx.execute("UPDATE behaviour_notes SET audience = 'direction'", &[]).await.is_err());
    drop(req);
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(req.tx.execute("DELETE FROM behaviour_note_versions", &[]).await.is_err());
}

/// US1, FR-001, FR-003, FR-032: who may write; idempotent per client id and author.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn writing_needs_current_reach_and_is_idempotent() {
    let Some((db, sidr, _)) = start().await else { return };
    let pupil = sidr.rows.student;
    let mut conn = db.app().await;
    let n = notes(&[pupil], Kind::Concern, &["concern.talking", "concern.other"], Audience::Direction);

    // آمنة teaches the group; a repeat of the same client id returns the stored note.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let first = send_as(&req, &n).await.unwrap();
    let again = send_as(&req, &n).await.unwrap();
    assert_eq!(first.notes[0].id, again.notes[0].id);
    assert!(!first.notes[0].replayed && again.notes[0].replayed);
    assert!(first.alert_intents.is_empty(), "direction only: nothing to the family");
    // Content rules: «أخرى» needs text; 281 characters refused.
    let mut empty = notes(&[pupil], Kind::Concern, &["concern.other"], Audience::Direction);
    empty.body = None;
    assert!(matches!(send_as(&req, &empty).await, Err(Refusal::Invalid("body"))));
    let mut long = notes(&[pupil], Kind::Praise, &["praise.tidy"], Audience::Direction);
    long.body = Some("ا".repeat(281));
    assert!(matches!(send_as(&req, &long).await, Err(Refusal::Invalid("body"))));
    assert!(matches!(send_as(&req, &notes(&[pupil], Kind::Praise, &[], Audience::Direction)).await, Err(Refusal::Invalid("motives"))));
    req.commit().await.unwrap();
    let count: i64 = db.owner.query_one("SELECT count(*) FROM behaviour_notes", &[]).await.unwrap().get(0);
    assert_eq!(count, 1);

    // The same client id from the director is a new note (unique per author).
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let other = send_as(&req, &n).await.unwrap();
    assert_ne!(other.notes[0].id, first.notes[0].id);
    req.commit().await.unwrap();

    // خالد covers today: he may write; once the cover ends, he may not.
    let khaled = seed::attendance::ids::MEMBERSHIP_SIDR_KHALED;
    let req = db.act_as(&mut conn, khaled).await;
    send_as(&req, &notes(&[pupil], Kind::Praise, &["praise.participated"], Audience::Direction)).await.expect("cover reaches");
    req.commit().await.unwrap();
    db.owner.execute(
        "UPDATE cover_assignments SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' WHERE id = $1",
        &[&sidr.assignment, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap();
    let req = db.act_as(&mut conn, khaled).await;
    assert!(matches!(send_as(&req, &notes(&[pupil], Kind::Praise, &["praise.tidy"], Audience::Direction)).await, Err(Refusal::Forbidden)));
    drop(req);

    // An administrator never writes (a teacher without reach: خالد above).
    for m in [ids::MEMBERSHIP_SIDR_YUSUF] {
        let req = db.act_as(&mut conn, m).await;
        assert!(matches!(send_as(&req, &notes(&[pupil], Kind::Praise, &["praise.tidy"], Audience::Direction)).await, Err(Refusal::Forbidden)), "{m}");
        drop(req);
    }

    // آمنة's assignment ends: she can no longer write, but still reads her own note (FR-026).
    db.owner.execute("UPDATE teaching_assignments SET ends_on = greatest(current_date, starts_on), ended_reason = 'اختبار' WHERE school_id = $1 AND ends_on IS NULL", &[&sidr.rows.school]).await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(matches!(send_as(&req, &n).await.map(|s| s.notes[0].replayed), Ok(true) | Err(Refusal::Forbidden)));
    assert!(matches!(send_as(&req, &notes(&[pupil], Kind::Praise, &["praise.tidy"], Audience::Direction)).await, Err(Refusal::Forbidden)));
    let mine = read::list(&req, &read::Filter::default()).await.unwrap();
    assert_eq!(mine.rows.len(), 1, "her own note only, never the director's or خالد's");
    assert!(matches!(versions::withdraw(&req, first.notes[0].id, "خطأ").await, Err(Refusal::WindowClosed)));
}

/// US2, US4, FR-009, FR-016, FR-018, FR-029, FR-033: the family reads its own child's copy only,
/// through the item; withdrawal before opening makes it disappear.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_family_reads_only_its_own_childs_copy_through_the_item() {
    let Some((db, sidr, nour)) = start().await else { return };
    let pupil = sidr.rows.student;
    let guardian = guardian_of(&db, pupil).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let sent = send_as(&req, &notes(&[pupil], Kind::Praise, &["praise.helped_classmate", "praise.other"], Audience::Guardians)).await.unwrap();
    assert!(!sent.alert_intents.is_empty(), "the family's push leaves through 005's alert intents");
    req.commit().await.unwrap();
    let note = bn::note(&db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await, sent.notes[0].id).await.unwrap();
    let notice = note.notice_id.expect("one 005 item per pupil");

    // The guardian: Home card open, the copy without «أخرى», no batch or other pupils, not in الرسائل.
    let req = db.act_as(&mut conn, guardian).await;
    let items = inbox::child_items(&req, None, true).await.unwrap();
    assert!(items.iter().any(|i| i.notice_id == notice && i.item_type == bn::ITEM_TYPE && i.title == ITEM_BODY));
    let copy = read::family_note(&req, notice).await.unwrap().expect("the family's copy");
    assert_eq!(copy.current().motives, vec!["praise.helped_classmate".to_string()]);
    assert_eq!(copy.student_id, pupil);
    let raw: serde_json::Value = req.tx.query_one("SELECT app.behaviour_note_for_item($1)", &[&notice]).await.unwrap().get(0);
    assert!(raw.get("batch_id").is_none() && !raw.to_string().contains("recipients"));
    let listed = inbox::list_notices(&req, inbox::NoticeView::Received, None, None, 50).await.unwrap();
    assert!(listed.items.iter().all(|n| n.reference.id != notice), "never in الرسائل");
    // Guardians never read the tables directly.
    let direct: i64 = req.tx.query_one("SELECT count(*) FROM behaviour_notes", &[]).await.unwrap().get(0);
    assert_eq!(direct, 0);
    // Acknowledging closes the Home card (FR-014).
    let n = inbox::get_notice(&req, notice).await.unwrap().unwrap();
    inbox::record_receipt(&req, notice, n.reference.sequence, new_id(), ReceiptEvent::Acknowledged).await.unwrap();
    assert!(inbox::child_items(&req, None, true).await.unwrap().iter().all(|i| i.notice_id != notice));
    req.commit().await.unwrap();

    // Another school's director, a teacher, an administrator: no family copy.
    for m in [ids::MEMBERSHIP_NOUR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_YUSUF, ids::MEMBERSHIP_SIDR_DIRECTOR] {
        let req = db.act_as(&mut conn, m).await;
        assert!(read::family_note(&req, notice).await.unwrap().is_none(), "{m}");
        drop(req);
    }
    let _ = nour;

    // A second note, withdrawn before the family opened it: gone for the family (FR-029).
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let second = send_as(&req, &notes(&[pupil], Kind::Concern, &["concern.no_homework"], Audience::Both)).await.unwrap();
    req.commit().await.unwrap();
    let second_notice = bn::note(&db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await, second.notes[0].id).await.unwrap().notice_id.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    versions::withdraw(&req, second.notes[0].id, "كتبتها عن تلميذ آخر").await.unwrap();
    assert!(matches!(versions::withdraw(&req, second.notes[0].id, "مرة أخرى").await, Err(Refusal::Withdrawn)));
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, guardian).await;
    assert!(read::family_note(&req, second_notice).await.unwrap().is_none());
    assert!(inbox::child_items(&req, None, false).await.unwrap().iter().all(|i| i.notice_id != second_notice));
    // The audit holds no text, motives or reason (FR-030).
    req.commit().await.unwrap();
    let audit: Vec<String> = db.owner.query("SELECT action || coalesce(reason, '') || changes::text FROM audit_events WHERE entity_type = 'behaviour_note'", &[])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(audit.iter().any(|a| a.starts_with("behaviour_note.withdrawn")));
    assert!(audit.iter().all(|a| !a.contains("نص قصير") && !a.contains("كتبتها") && !a.contains("praise.") && !a.contains("concern.")));
}

/// US3, FR-019 to FR-023, FR-026: only directors read the feed; actions are events; acknowledging
/// twice records once; a call needs the contact permission; forward makes the 005 item.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_direction_handles_notes_and_others_see_nothing() {
    let Some((db, sidr, _)) = start().await else { return };
    let pupil = sidr.rows.student;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let sent = send_as(&req, &notes(&[pupil], Kind::Incident, &["incident.minor_fight"], Audience::Direction)).await.unwrap();
    let id = sent.notes[0].id;
    req.commit().await.unwrap();

    // An administrator sees nothing: feed, note, counts.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert!(matches!(read::list(&req, &read::Filter::default()).await, Err(Refusal::Forbidden)));
    assert!(matches!(bn::note(&req, id).await, Err(Refusal::Missing)));
    assert!(matches!(direction::acknowledge(&req, id).await, Err(Refusal::Forbidden)));
    let visible: i64 = req.tx.query_one("SELECT count(*) FROM behaviour_notes", &[]).await.unwrap().get(0);
    assert_eq!(visible, 0);
    drop(req);
    // Another teacher sees none of آمنة's notes.
    let req = db.act_as(&mut conn, seed::attendance::ids::MEMBERSHIP_SIDR_KHALED).await;
    assert!(read::list(&req, &read::Filter::default()).await.unwrap().rows.is_empty());
    drop(req);

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(req.actor.behaviour_unread, 1, "the navigation badge's count comes with the context (FR-019)");
    let feed = read::list(&req, &read::Filter::default()).await.unwrap();
    assert_eq!(feed.rows.len(), 1);
    assert!(feed.rows[0].unread);
    assert_eq!(feed.summary.incidents_open, 1);
    assert!(domain::behaviour::incident_card(feed.rows[0].card()));
    direction::detail(&req, id, true).await.unwrap();
    assert!(!read::list(&req, &read::Filter { unread: true, ..Default::default() }).await.unwrap().rows.iter().any(|r| r.id == id));
    assert!(direction::acknowledge(&req, id).await.unwrap());
    assert!(!direction::acknowledge(&req, id).await.unwrap(), "one acknowledgement");
    direction::set_follow_up(&req, id, direction::FollowUp::On(req.actor.school.today)).await.unwrap();
    let row = bn::note(&req, id).await.unwrap();
    assert!(!domain::behaviour::incident_card(row.card()));
    assert!(domain::behaviour::follow_up_card(row.card(), req.actor.school.today));
    direction::set_follow_up(&req, id, direction::FollowUp::Done).await.unwrap();
    assert_eq!(bn::note(&req, id).await.unwrap().follow_up_on, None);
    direction::send_staff_message(&req, id, new_id(), "شكرًا، سأتابع").await.unwrap();
    req.commit().await.unwrap();

    // The author sees the acknowledgement and answers in the staff thread; her window is closed.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let mine = direction::detail(&req, id, true).await.unwrap();
    assert!(mine.row.direction_acknowledged && !mine.may_correct && !mine.may_withdraw && !mine.direction);
    assert_eq!(mine.messages.len(), 1);
    direction::send_staff_message(&req, id, new_id(), "حسنًا").await.unwrap();
    assert!(matches!(direction::acknowledge(&req, id).await, Err(Refusal::Forbidden)));
    req.commit().await.unwrap();

    // A call needs the contact permission.
    db.owner.execute("UPDATE permission_grants SET revoked_at = now(), revoked_by = $1, revoked_reason = 'test' WHERE school_id = $2 AND membership_id = $1 AND permission = 'contact_visibility' AND revoked_at IS NULL",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR]).await.ok();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    if !req.actor.has_permission(domain::Permission::ContactVisibility) {
        assert!(matches!(direction::record_call(&req, id, new_id(), Uuid::nil(), "reached", None, chrono::Utc::now()).await, Err(Refusal::Forbidden)));
    }
    // Forward: the 005 item is created for the ticked guardians, with the director's word apart.
    let (_, guardians) = direction::forward_preview(&req, id).await.unwrap();
    assert!(!guardians.is_empty());
    let ticked: Vec<Uuid> = guardians.iter().map(|g| g.guardian_id).collect();
    let intents = direction::forward(&req, id, &direction::Forward {
        guardian_ids: &ticked, direction_word: Some("نرجو المتابعة في البيت"), ack_requested: true,
        draft_key: new_id(), publish_key: new_id(), item_body: ITEM_BODY,
    }).await.unwrap();
    assert!(!intents.is_empty());
    let detail = direction::detail(&req, id, false).await.unwrap();
    assert!(detail.row.forwarded && detail.row.notice_id.is_some());
    assert_eq!(detail.events.iter().find(|e| e.kind == "forwarded").and_then(|e| e.direction_word.as_deref()), Some("نرجو المتابعة في البيت"));
    assert_eq!(detail.versions.len(), 1, "the author's words unchanged");
    assert!(matches!(direction::forward_preview(&req, id).await, Err(Refusal::Invalid("already_sent"))));
    // A director may withdraw at any time.
    versions::withdraw(&req, id, "سحب من الإدارة").await.unwrap();
    assert!(matches!(direction::acknowledge(&req, id).await, Err(Refusal::Withdrawn)));
    req.commit().await.unwrap();
}

/// US4, FR-009, FR-033: several pupils, one record each, one item each, no other name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn several_pupils_make_one_record_and_one_item_each() {
    let Some((db, sidr, _)) = start().await else { return };
    let mut conn = db.app().await;
    let students: Vec<Uuid> = db.owner
        .query("SELECT id FROM students WHERE school_id = $1 AND status = 'enrolled' ORDER BY id LIMIT 3", &[&sidr.rows.school])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sent = send_as(&req, &notes(&students, Kind::Praise, &["praise.participated", "praise.memorised"], Audience::Both)).await.unwrap();
    assert_eq!(sent.notes.len(), students.len());
    req.commit().await.unwrap();
    let batches: i64 = db.owner.query_one("SELECT count(DISTINCT batch_id) FROM behaviour_notes WHERE batch_id IS NOT NULL", &[]).await.unwrap().get(0);
    assert_eq!(batches, 1);
    let items: Vec<(Uuid, Uuid)> = db.owner.query(
        "SELECT n.student_id, ci.student_id FROM behaviour_note_items bi JOIN behaviour_notes n ON n.id = bi.note_id
         JOIN inbox_child_items ci ON ci.id = bi.item_id", &[]).await.unwrap().iter().map(|r| (r.get(0), r.get(1))).collect();
    assert!(items.iter().all(|(a, b)| a == b), "each item is its own pupil's");
    for (notice, student) in db.owner.query("SELECT notice_id, student_id FROM inbox_child_items", &[]).await.unwrap().iter().map(|r| (r.get::<_, Uuid>(0), r.get::<_, Uuid>(1))) {
        let others: i64 = db.owner.query_one(
            "SELECT count(*) FROM inbox_recipient_paths p JOIN inbox_recipients r ON r.id = p.recipient_id
             WHERE r.notice_id = $1 AND p.student_id <> $2", &[&notice, &student]).await.unwrap().get(0);
        assert_eq!(others, 0);
    }
}

/// US5, FR-027 to FR-030: correction within the window as a new version; stale version refused;
/// none after an acknowledgement; another teacher refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn corrections_are_versions_within_the_authors_window() {
    let Some((db, sidr, _)) = start().await else { return };
    let pupil = sidr.rows.student;
    let guardian = guardian_of(&db, pupil).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let sent = send_as(&req, &notes(&[pupil], Kind::Concern, &["concern.talking"], Audience::Guardians)).await.unwrap();
    let id = sent.notes[0].id;
    let motives = vec!["concern.distracted".to_string()];
    let fix = |expected: i16, reason: &'static str| versions::Correction {
        expected_version: expected, kind: Kind::Concern, motives: &motives, body: Some("نص مصحّح"), reason,
        key: new_id(), item_body: ITEM_BODY,
    };
    assert!(matches!(versions::correct(&req, id, &fix(1, " ")).await, Err(Refusal::Invalid("reason"))));
    assert!(matches!(versions::correct(&req, id, &fix(2, "سبب")).await, Err(Refusal::Stale)));
    versions::correct(&req, id, &fix(1, "تصحيح الدافع")).await.unwrap().expect("a fresh 005 alert");
    req.commit().await.unwrap();
    // Another teacher may not correct.
    let req = db.act_as(&mut conn, seed::attendance::ids::MEMBERSHIP_SIDR_KHALED).await;
    assert!(matches!(versions::correct(&req, id, &fix(2, "سبب")).await, Err(Refusal::Missing | Refusal::Forbidden)));
    drop(req);
    // The family sees «تصحيح مهم» and both versions; it acknowledges.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = bn::note(&req, id).await.unwrap().notice_id.unwrap();
    drop(req);
    let req = db.act_as(&mut conn, guardian).await;
    let copy = read::family_note(&req, notice).await.unwrap().unwrap();
    assert!(copy.corrected() && copy.versions[0].motives == vec!["concern.talking".to_string()]);
    let n = inbox::get_notice(&req, notice).await.unwrap().unwrap();
    inbox::record_receipt(&req, notice, n.reference.sequence, new_id(), ReceiptEvent::Acknowledged).await.unwrap();
    req.commit().await.unwrap();
    // After the acknowledgement the author can neither correct nor withdraw.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(matches!(versions::correct(&req, id, &fix(2, "سبب")).await, Err(Refusal::WindowClosed)));
    assert!(matches!(versions::withdraw(&req, id, "سبب").await, Err(Refusal::WindowClosed)));
    let detail = direction::detail(&req, id, true).await.unwrap();
    assert_eq!(detail.versions.len(), 2);
    assert_eq!(detail.versions[1].reason.as_deref(), Some("تصحيح الدافع"));
}

/// FR-031a, FR-025: the export is the director's, audited with ids and no text; term counts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_export_is_the_directors_and_audited_without_text() {
    let Some((db, sidr, _)) = start().await else { return };
    let pupil = sidr.rows.student;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    send_as(&req, &notes(&[pupil], Kind::Praise, &["praise.tidy"], Audience::Direction)).await.unwrap();
    assert!(matches!(bn::export::export(&req, &read::Filter::default(), "متابعة", new_id()).await, Err(Refusal::Forbidden)));
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert!(matches!(bn::export::export(&req, &read::Filter::default(), "متابعة", new_id()).await, Err(Refusal::Forbidden)));
    drop(req);
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(bn::export::export(&req, &read::Filter::default(), " ", new_id()).await, Err(Refusal::Invalid("purpose"))));
    let rows = bn::export::export(&req, &read::Filter { student: Some(pupil), ..Default::default() }, "اجتماع مع الأسرة", new_id()).await.unwrap();
    assert_eq!(rows.len(), 1);
    let timeline = read::timeline(&req, pupil).await.unwrap();
    assert_eq!(timeline.rows.len(), 1);
    assert_eq!(timeline.terms.iter().map(|t| t.praise).sum::<i64>(), 1, "counted in the current term");
    req.commit().await.unwrap();
    let audit: String = db.owner.query_one("SELECT changes::text FROM audit_events WHERE action = 'behaviour_note.exported'", &[]).await.unwrap().get(0);
    assert!(audit.contains(&rows[0].id.to_string()) && !audit.contains("نص قصير"));
}

/// FR-031: note text never reaches general search; the family's item line is neutral.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn note_text_is_not_searchable_and_never_in_the_item_line() {
    let Some((db, sidr, _)) = start().await else { return };
    let pupil = sidr.rows.student;
    let marker = "علامة-خاصة-٤٠";
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut n = notes(&[pupil], Kind::Concern, &["concern.other"], Audience::Both);
    n.body = Some(marker.into());
    send_as(&req, &n).await.unwrap();
    let page = db::search::students(&req.tx, &db::search::StudentSearch {
        q: marker, statuses: &[], attention: None, cursor: None, limit: 25, today: req.actor.school.today,
        scope: db::search::Scope::School, through_guardians: true,
    }).await.unwrap();
    assert!(page.items.is_empty(), "search never matches note text");
    req.commit().await.unwrap();
    let leaked: i64 = db.owner.query_one(
        "SELECT count(*) FROM inbox_notice_revisions WHERE body LIKE '%' || $1 || '%'", &[&marker]).await.unwrap().get(0);
    assert_eq!(leaked, 0, "the 005 copy holds only the neutral line");
    let audit: i64 = db.owner.query_one(
        "SELECT count(*) FROM audit_events WHERE changes::text LIKE '%' || $1 || '%' OR coalesce(reason, '') LIKE '%' || $1 || '%'", &[&marker]).await.unwrap().get(0);
    assert_eq!(audit, 0);
}

/// FR-035: staff pushes go through the staff-alert carrier: a note to the direction alerts the
/// directors (never the actor), one alert per send; the direction's acknowledgement and staff
/// message alert the author; the author's answer alerts the directors; withdrawal alerts nobody.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staff_alerts_reach_the_direction_and_the_author_never_the_actor() {
    let Some((db, sidr, _)) = start().await else { return };
    let mut conn = db.app().await;
    let students: Vec<Uuid> = db.owner
        .query("SELECT id FROM students WHERE school_id = $1 AND status = 'enrolled' ORDER BY id LIMIT 3", &[&sidr.rows.school])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let sent = send_as(&req, &notes(&[sidr.rows.student], Kind::Incident, &["incident.damaged_items"], Audience::Direction)).await.unwrap();
    req.commit().await.unwrap();
    let after_send = staff_alerts(&db).await;
    assert_eq!(after_send, vec![(ids::MEMBERSHIP_SIDR_DIRECTOR, "note_to_direction".into(), "behaviour_note".into())]);
    // A director's own note to the direction alerts no one (the only director is the actor); one per send.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    send_as(&req, &notes(&students, Kind::Praise, &["praise.tidy"], Audience::Both)).await.unwrap();
    let id = sent.notes[0].id;
    direction::acknowledge(&req, id).await.unwrap();
    direction::send_staff_message(&req, id, new_id(), "شكرًا").await.unwrap();
    req.commit().await.unwrap();
    let after_direction = staff_alerts(&db).await;
    assert_eq!(after_direction.len(), 3, "{after_direction:?}");
    assert!(after_direction[1..].iter().all(|(m, e, _)| *m == ids::MEMBERSHIP_SIDR_AMINA_TEACHER && e == "note_answered_to_author"));
    // The author's answer goes to the directors.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    direction::send_staff_message(&req, id, new_id(), "حسنًا").await.unwrap();
    req.commit().await.unwrap();
    let last = staff_alerts(&db).await;
    assert_eq!(last.len(), 4);
    assert_eq!(last[3].0, ids::MEMBERSHIP_SIDR_DIRECTOR);
    // A withdrawal alerts nobody.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    versions::withdraw(&req, id, "سحب").await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(staff_alerts(&db).await.len(), 4);
}

async fn staff_alerts(db: &TestDb) -> Vec<(Uuid, String, String)> {
    db.owner.query("SELECT membership_id, event, route FROM staff_alerts ORDER BY created_at, id", &[]).await.unwrap()
        .iter().map(|r| (r.get::<_, Uuid>(0), r.get::<_, String>(1), r.get::<_, String>(2))).collect()
}

/// FR-035 (T035): a family's acknowledgement and private reply on a behaviour note alert its author,
/// while she still teaches or covers the pupil; an ordinary notice alerts nobody.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_familys_acknowledgement_and_reply_alert_the_author() {
    let Some((db, sidr, _)) = start().await else { return };
    let pupil = sidr.rows.student;
    let guardian = guardian_of(&db, pupil).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let sent = send_as(&req, &notes(&[pupil], Kind::Praise, &["praise.participated"], Audience::Guardians)).await.unwrap();
    req.commit().await.unwrap();
    let notice: Uuid = db.owner.query_one(
        "SELECT ci.notice_id FROM behaviour_note_items bi JOIN inbox_child_items ci ON ci.id = bi.item_id WHERE bi.note_id = $1",
        &[&sent.notes[0].id]).await.unwrap().get(0);

    let req = db.act_as(&mut conn, guardian).await;
    let n = inbox::get_notice(&req, notice).await.unwrap().unwrap();
    inbox::record_receipt(&req, notice, n.reference.sequence, new_id(), ReceiptEvent::Acknowledged).await.unwrap();
    let ack = bn::alerts::family_answered(&req, Some(notice), None).await.unwrap();
    assert_eq!(ack.len(), 1, "the acknowledgement alerts the author");
    let thread = inbox::start_thread(&req, inbox::NewThread::NoticeReply { notice, child: Some(pupil) }, "شكرًا", None, new_id()).await.unwrap();
    assert_eq!(bn::alerts::family_answered(&req, None, Some(thread)).await.unwrap().len(), 1, "the reply alerts the author");
    // An ordinary notice, or a staff caller, alerts nobody.
    assert!(bn::alerts::family_answered(&req, Some(new_id()), None).await.unwrap().is_empty());
    req.commit().await.unwrap();
    let rows = staff_alerts(&db).await;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|(m, e, r)| *m == ids::MEMBERSHIP_SIDR_AMINA_TEACHER && e == "note_answered_to_author" && r == "behaviour_note"));
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(bn::alerts::family_answered(&req, Some(notice), None).await.unwrap().is_empty());
    drop(req);

    // Her teaching ends: the family's next reply alerts nobody.
    db.owner.execute("UPDATE teaching_assignments SET ends_on = greatest(current_date, starts_on), ended_reason = 'اختبار' WHERE school_id = $1 AND ends_on IS NULL", &[&sidr.rows.school]).await.unwrap();
    db.owner.execute("UPDATE cover_assignments SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' WHERE id = $1", &[&sidr.assignment, &ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap();
    let req = db.act_as(&mut conn, guardian).await;
    assert!(bn::alerts::family_answered(&req, None, Some(thread)).await.unwrap().is_empty());
}

/// FR-019: `app.behaviour_unread` (the badge count of the context query) answers only for the caller's
/// own director membership: another school's director, a teacher, or no context get 0.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_unread_count_answers_only_for_the_callers_own_director_membership() {
    let Some((db, sidr, _)) = start().await else { return };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    send_as(&req, &notes(&[sidr.rows.student], Kind::Praise, &["praise.tidy"], Audience::Direction)).await.unwrap();
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(unread_of(&req, ids::MEMBERSHIP_SIDR_DIRECTOR).await, 1, "the caller's own count");
    assert_eq!(unread_of(&req, ids::MEMBERSHIP_NOUR_DIRECTOR).await, 0, "another school's director");
    assert_eq!(unread_of(&req, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await, 0, "a teacher of the school");
    drop(req);
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(unread_of(&req, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await, 0, "a non-director caller");
    assert_eq!(unread_of(&req, ids::MEMBERSHIP_SIDR_DIRECTOR).await, 0, "a teacher asking for the director");
    drop(req);
    let plain = db.app().await;
    let none: i64 = plain.query_one("SELECT app.behaviour_unread($1)", &[&ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap().get(0);
    assert_eq!(none, 0, "no request context");
}

async fn unread_of(req: &Request<'_>, m: Uuid) -> i64 {
    req.tx.query_one("SELECT app.behaviour_unread($1)", &[&m]).await.unwrap().get(0)
}
