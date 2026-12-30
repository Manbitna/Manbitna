//! Fictional inbox fixtures extend the shared Sidr family data.

use db::context::Request;
use db::inbox::{self, NoticeRef};
use domain::inbox::{Content, Flags, Selection};
use seed::{ids, students::ids as family};
use uuid::Uuid;

use crate::{TestDb, new_id};

/// Feature 005 tenant tables. The demo template and story fixtures exercise their data separately.
pub const INBOX_TABLES: [(&str, &str); 31] = [
    ("inbox_alert_intents", "school_id"),
    ("inbox_command_receipts", "school_id"),
    ("inbox_devices", "school_id"),
    ("inbox_dispatches", "school_id"),
    ("inbox_drafts", "school_id"),
    ("inbox_email_preferences", "school_id"),
    ("inbox_messages", "school_id"),
    ("inbox_notice_revisions", "school_id"),
    ("inbox_notices", "school_id"),
    ("inbox_recipient_paths", "school_id"),
    ("inbox_recipient_receipts", "school_id"),
    ("inbox_recipients", "school_id"),
    ("inbox_reminder_targets", "school_id"),
    ("inbox_reminders", "school_id"),
    ("inbox_settings", "school_id"),
    ("inbox_thread_events", "school_id"),
    ("inbox_threads", "school_id"),
    ("inbox_thread_reads", "school_id"),
    // Foundation 038–040 (2026-12-20)
    ("inbox_child_items", "school_id"),
    ("inbox_pupil_choices", "school_id"),
    // 037's membership-scoped preferences (0083), missing from every inventory until now.
    ("notification_preferences", "school_id"),
    // 050 email switches (0106).
    ("notification_email_preferences", "school_id"),
    // Foundation 038–040 (2026-12-20): staff alerts
    ("staff_alerts", "school_id"),
    ("staff_alert_dispatches", "school_id"),
    // 038 guardian presence request
    ("presence_request_groups", "school_id"),
    ("presence_requests", "school_id"),
    ("presence_request_slots", "school_id"),
    ("presence_answers", "school_id"),
    ("presence_handovers", "school_id"),
    ("presence_request_events", "school_id"),
    // 037 feature push sources (0084)
    ("inbox_feature_sources", "school_id"),
];

pub async fn verify_sidr_guardians(db: &TestDb) {
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id IN ($3, $4)",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA, &family::GUARDIAN_KARIM],
    ).await.unwrap();
}

pub async fn publish(req: &Request<'_>, selection: Selection, flags: Flags) -> NoticeRef {
    let draft = inbox::create_draft(
        req,
        new_id(),
        &Content {
            title: None,
            body: "إعلان تجريبي من صندوق المدرسة".into(),
            flags,
            selection,
        },
    )
    .await
    .unwrap();
    let preview = inbox::preview(req, draft.id).await.unwrap();
    inbox::publish(
        req,
        draft.id,
        draft.revision,
        &preview.audience_digest,
        new_id(),
    )
    .await
    .unwrap()
}

pub async fn notice_recipient(db: &TestDb, notice: Uuid, membership: Uuid) -> Uuid {
    db.owner
        .query_one(
            "SELECT r.id FROM inbox_recipients r JOIN memberships m
           ON m.school_id = r.school_id AND m.person_id = r.person_id AND m.role = r.addressed_role
         WHERE r.notice_id = $1 AND m.id = $2",
            &[&notice, &membership],
        )
        .await
        .unwrap()
        .get(0)
}
