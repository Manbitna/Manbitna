//! The attendance projector (feature 005 T053, T054; FR-028; research R5): 004's outbox events become
//! inbox notices for the audience resolved at delivery. Released marks reach the guardians whose
//! current, verified link receives attendance updates, and nobody else; a replayed message writes
//! nothing twice; a message naming another school's rows touches nothing; a correction back to
//! present is told; a register reminder reaches the teacher of record.

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use app::jobs::EventsMessage;
use axum::http::{Method, StatusCode};
use chrono::{NaiveDate, Utc};
use common::AttendanceSite;
use seed::ids;
use serde_json::json;
use uuid::Uuid;

async fn outbox_ids(site: &AttendanceSite, school: Uuid, kind: &str) -> Vec<Uuid> {
    site.db
        .owner
        .query(
            "SELECT id FROM attendance_outbox WHERE school_id = $1 AND kind::text = $2 ORDER BY created_at, id",
            &[&school, &kind],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

async fn project(site: &AttendanceSite, school: Uuid, ids: &[Uuid]) -> usize {
    let message = EventsMessage { school_id: school, outbox_ids: ids.to_vec() };
    app::inbox::attendance::project(&site.jobs_db(), &message, Utc::now().timestamp_millis() as u64)
        .await
        .expect("projection")
        .len()
}

/// The people a notice of this event was addressed to, with their role.
async fn recipients(site: &AttendanceSite, event: Uuid) -> Vec<(Uuid, String)> {
    site.db
        .owner
        .query(
            "SELECT r.person_id, r.addressed_role::text FROM inbox_notices n \
               JOIN inbox_recipients r ON r.school_id = n.school_id AND r.notice_id = n.id \
              WHERE n.attendance_event_id = $1 ORDER BY 1",
            &[&event],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

async fn body(site: &AttendanceSite, event: Uuid) -> String {
    site.db
        .owner
        .query_one(
            "SELECT v.body FROM inbox_notices n JOIN inbox_notice_revisions v ON v.school_id = n.school_id \
               AND v.notice_id = n.id WHERE n.attendance_event_id = $1",
            &[&event],
        )
        .await
        .unwrap()
        .get(0)
}

/// Adds a verified guardian of `student` with the given `receives_attendance`, and returns their person.
async fn guardian(site: &AttendanceSite, student: Uuid, name: &str, receives: bool) -> Uuid {
    let (person, guardian) = (new_id(), new_id());
    site.db
        .owner
        .batch_execute(&format!(
            "INSERT INTO persons (id, school_id, name_ar, name_search) VALUES ('{person}', '{s}', '{name}', '{name}'); \
             INSERT INTO guardians (id, school_id, person_id, contact_language, created_by) \
               SELECT '{guardian}', '{s}', '{person}', 'ar', created_by FROM students WHERE id = '{student}'; \
             INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                                         can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, \
                                         verification_document, created_by) \
               SELECT '{link}', '{s}', '{guardian}', '{student}', 'uncle', {priority}, {receives}, false, false, \
                      DATE '2020-01-01', 'test', now(), created_by, 'id_card', created_by FROM students WHERE id = '{student}';",
            s = ids::SIDR,
            link = new_id(),
            priority = if receives { 8 } else { 9 },
        ))
        .await
        .unwrap();
    person
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_events_become_inbox_notices_for_the_audience_at_delivery() {
    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate = site
        .db
        .owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{session}/register"), None).await;
    let roster: Vec<String> = reg.json()["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["student_id"].as_str().unwrap().to_string())
        .collect();
    let absent: Uuid = roster[0].parse().unwrap();

    // Give the absent pupil two verified guardians: one receives attendance updates, one does not.
    let told_person = guardian(&site, absent, "وليّ مُبلَّغ", true).await;
    let quiet_person = guardian(&site, absent, "وليّ صامت", false).await;

    let now = Utc::now();
    let ops: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, sid)| json!({"op_id": new_id(), "student_id": sid, "mark": if i == 0 { "absent" } else { "present" }, "marked_at": now.to_rfc3339()}))
        .collect();
    let sub = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{session}/register/sync"),
            Some(json!({"batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now.to_rfc3339(), "student_ids": roster}})),
        )
        .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.body);
    let visible = outbox_ids(&site, ids::SIDR, "attendance.visible").await;
    assert_eq!(visible.len(), 1);

    // A message that names Sidr's row under Nour's school touches nothing.
    assert_eq!(project(&site, ids::NOUR, &visible).await, 0);
    let processed: bool = site
        .db
        .owner
        .query_one("SELECT processed_at IS NOT NULL FROM attendance_outbox WHERE id = $1", &[&visible[0]])
        .await
        .unwrap()
        .get(0);
    assert!(!processed, "another school's envelope must not process the row");

    // The real message: one notice, one intent, addressed to the flagged guardians only.
    assert_eq!(project(&site, ids::SIDR, &visible).await, 1);
    let flagged: Vec<Uuid> = site
        .db
        .owner
        .query(
            "SELECT DISTINCT g.person_id FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
              WHERE l.student_id = $1 AND l.verified_at IS NOT NULL AND l.receives_attendance \
                AND daterange(l.starts_on, l.ends_on) @> current_date ORDER BY 1",
            &[&absent],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(flagged.contains(&told_person), "the flagged guardian is in the audience");
    let got = recipients(&site, visible[0]).await;
    assert_eq!(got.iter().map(|r| r.0).collect::<Vec<_>>(), flagged);
    assert!(got.iter().all(|r| r.1 == "guardian"));
    assert!(!got.iter().any(|r| r.0 == quiet_person), "an unflagged guardian is not told");
    let text = body(&site, visible[0]).await;
    assert!(text.contains("غائب"), "{text}");
    let paths_ok: bool = site
        .db
        .owner
        .query_one(
            "SELECT bool_and(p.student_id = $2 AND p.guardian_link_id IS NOT NULL AND p.staff_membership_id IS NULL) \
               FROM inbox_notices n JOIN inbox_recipients r ON r.notice_id = n.id \
               JOIN inbox_recipient_paths p ON p.recipient_id = r.id WHERE n.attendance_event_id = $1",
            &[&visible[0], &absent],
        )
        .await
        .unwrap()
        .get(0);
    assert!(paths_ok, "guardian paths carry the pupil and the link");

    // Replaying the same message writes nothing.
    assert_eq!(project(&site, ids::SIDR, &visible).await, 0);
    let notices: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM inbox_notices WHERE attendance_event_id = $1", &[&visible[0]])
        .await
        .unwrap()
        .get(0);
    assert_eq!(notices, 1);

    // A correction back to present is told too.
    let corr = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{session}/register/corrections"),
            Some(json!({"batch_id": new_id(), "corrections": [{"op_id": new_id(), "student_id": roster[0], "from_mark": "absent",
                "to_mark": "present", "reason": "وصل الطالب متأخرًا وتم تصحيح الغياب", "marked_at": now.to_rfc3339()}]})),
        )
        .await;
    assert_eq!(corr.status, StatusCode::OK, "{}", corr.body);
    let visible = outbox_ids(&site, ids::SIDR, "attendance.visible").await;
    assert_eq!(visible.len(), 2);
    assert_eq!(project(&site, ids::SIDR, &visible[1..]).await, 1);
    assert!(body(&site, visible[1]).await.contains("حاضر"));

    // A register reminder reaches the teacher of record, as staff.
    let reminder = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) \
             VALUES ($1, $2, 'register.reminder', $3, jsonb_build_object('session_id', $4::text))",
            &[&reminder, &ids::SIDR, &format!("register.reminder:{session}:test"), &session.to_string()],
        )
        .await
        .unwrap();
    assert_eq!(project(&site, ids::SIDR, &[reminder]).await, 1);
    let amina_person: Uuid = site
        .db
        .owner
        .query_one("SELECT person_id FROM memberships WHERE id = $1", &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER])
        .await
        .unwrap()
        .get(0);
    assert_eq!(recipients(&site, reminder).await, vec![(amina_person, "teacher".to_string())]);

    // 005 FR-041: none of these automated notices is in the office's sent list; a written one is.
    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sent = async || db::inbox::list_notices(&req, db::inbox::NoticeView::Sent, None, None, 25).await.unwrap();
    assert_eq!(sent().await.total, 0);
    let written = access_tests::inbox::publish(&req, domain::inbox::Selection::AllStaff, Default::default()).await.id;
    assert_eq!(sent().await.items.iter().map(|n| n.reference.id).collect::<Vec<_>>(), [written]);
}

/// 050: what the push of this event's notice would say, read as the sender reads it. The dispatch is
/// written by hand: who may receive it is the claim's business, tested elsewhere.
async fn said(site: &AttendanceSite, event: Uuid) -> (db::inbox::facts::Found, String) {
    let dispatch = new_id();
    let written = site
        .db
        .owner
        .execute(
            "INSERT INTO inbox_dispatches (id, school_id, intent_id, recipient_id, channel) \
             SELECT $1, i.school_id, i.id, r.id, 'email' FROM inbox_notices n \
               JOIN inbox_alert_intents i ON i.school_id = n.school_id AND i.notice_id = n.id \
               JOIN inbox_recipients r ON r.school_id = n.school_id AND r.notice_id = n.id \
              WHERE n.attendance_event_id = $2 LIMIT 1",
            &[&dispatch, &event],
        )
        .await
        .unwrap();
    assert_eq!(written, 1, "the event has a notice with a recipient");
    let mut conn = site.db.app().await;
    let job = db::context::begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let found = db::inbox::facts::for_dispatch(&job, dispatch, ids::MEMBERSHIP_SIDR_DIRECTOR, false)
        .await
        .unwrap()
        .expect("facts");
    job.commit().await.unwrap();
    let tr = i18n::Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
    let fmt = app::render::SchoolFormat::of(tr, &found.month_names, &found.calendar_display, &found.timezone);
    let line = app::inbox::message::render(found.kind, &found.facts, tr, &fmt, fmt.local_date(Utc::now()))
        .expect("a line, not the general one")
        .line;
    assert!(!line.contains(PRIVATE), "{line}");
    (found, line)
}

const PRIVATE: &str = "سبب خاص";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_attendance_cover_and_absence_event_says_what_happened() {
    use domain::message::{Kind, Variant};

    let Some(site) = AttendanceSite::start().await else { return };
    let today: NaiveDate =
        site.db.owner.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let (session, _) = site.seed_amina_sessions(today).await;
    let reg = site.api(Who::Amina, Method::GET, &format!("/sessions/{session}/register"), None).await;
    let roster: Vec<String> =
        reg.json()["roster"].as_array().unwrap().iter().map(|r| r["student_id"].as_str().unwrap().to_string()).collect();
    let pupil: Uuid = roster[0].parse().unwrap();
    guardian(&site, pupil, "وليّ مُبلَّغ", true).await;
    let full: String = site
        .db
        .owner
        .query_one("SELECT coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.id = s.person_id WHERE s.id = $1", &[&pupil])
        .await
        .unwrap()
        .get(0);
    let first = domain::message::first_name(&full);

    let now = Utc::now();
    let ops: Vec<_> = roster
        .iter()
        .enumerate()
        .map(|(i, sid)| json!({"op_id": new_id(), "student_id": sid, "mark": if i == 0 { "late" } else { "present" }, "marked_at": now.to_rfc3339()}))
        .collect();
    let sub = site
        .api(
            Who::Amina,
            Method::POST,
            &format!("/sessions/{session}/register/sync"),
            Some(json!({"batch_id": new_id(), "ops": ops, "submit": {"submitted_at": now.to_rfc3339(), "student_ids": roster}})),
        )
        .await;
    assert_eq!(sub.status, StatusCode::OK, "{}", sub.body);
    let visible = outbox_ids(&site, ids::SIDR, "attendance.visible").await;
    project(&site, ids::SIDR, &visible).await;
    let (found, line) = said(&site, visible[0]).await;
    assert_eq!((found.kind, found.facts.variant), (Kind::Attendance, Variant::Published));
    assert!(line.contains(&first) && (first == full || !line.contains(&full)), "{line}");

    // The office's records behind the other events, written as their own features leave them.
    let (absence, decision) = (new_id(), new_id());
    site.db
        .owner
        .batch_execute(&format!(
            "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reason, status, reported_by, on_behalf, entered_after_start) \
             SELECT '{absence}', school_id, teacher_id, (session_date + start_time) AT TIME ZONE 'Africa/Algiers', \
                    (session_date + end_time) AT TIME ZONE 'Africa/Algiers', '{PRIVATE}', 'reported', '{director}', false, false \
               FROM sessions WHERE id = '{session}'; \
             UPDATE teacher_absences SET status = 'confirmed', confirmed_by = '{director}', confirmed_at = now() WHERE id = '{absence}'; \
             INSERT INTO cover_decisions (id, school_id, session_id, absence_id, kind, note, late, decided_by) \
             VALUES ('{decision}', '{school}', '{session}', '{absence}', 'cancelled', '{PRIVATE}', false, '{director}');",
            director = ids::MEMBERSHIP_SIDR_DIRECTOR,
            school = ids::SIDR,
        ))
        .await
        .unwrap();
    let event = |kind: &'static str, payload: serde_json::Value| {
        let site = &site;
        async move {
            let id = new_id();
            site.db
                .owner
                .execute(
                    "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) \
                     VALUES ($1, $2, $3::text::outbox_kind, $3::text || ':test', $4)",
                    &[&id, &ids::SIDR, &kind, &payload],
                )
                .await
                .unwrap();
            project(site, ids::SIDR, &[id]).await;
            id
        }
    };
    let session_text = session.to_string();
    for (kind, payload, expected, variant) in [
        ("attendance.arrived", json!({"student_id": pupil}), Kind::Arrival, Variant::Published),
        ("register.reminder", json!({"session_id": session_text}), Kind::Register, Variant::Published),
        ("cover.decided", json!({"decision_id": decision, "session_id": session_text, "absence_id": absence}), Kind::Cover, Variant::Cancelled),
        ("absence.reported", json!({"absence_id": absence}), Kind::AbsenceReported, Variant::Published),
        ("absence.confirmed", json!({"absence_id": absence}), Kind::Absence, Variant::Published),
        ("absence.withdrawn", json!({"absence_id": absence}), Kind::Absence, Variant::Withdrawn),
    ] {
        let id = event(kind, payload).await;
        let (found, line) = said(&site, id).await;
        assert_eq!((found.kind, found.facts.variant), (expected, variant), "{kind}: {line}");
        eprintln!("{kind}: {line}");
    }
}
