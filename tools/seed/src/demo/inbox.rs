//! Fictional, already delivered inbox data (feature 005). Seeded alert intents are complete.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, ts};

#[derive(Default)]
pub struct Data {
    notice: Uuid,
    revision: Uuid,
    draft: Uuid,
    recipient: Uuid,
    path: Uuid,
    alert: Uuid,
    receipt: Uuid,
    opened: Uuid,
    thread: Uuid,
    thread_open: Uuid,
    thread_assignment: Uuid,
    message: Uuid,
    settings: Uuid,
    reminder: Uuid,
    reminder_target: Uuid,
    device: Uuid,
    consent: Uuid,
    dispatch: Uuid,
    key: Uuid,
}

pub fn build(ids: &mut Ids) -> Data {
    Data {
        notice: ids.id(),
        revision: ids.id(),
        draft: ids.id(),
        recipient: ids.id(),
        path: ids.id(),
        alert: ids.id(),
        receipt: ids.id(),
        opened: ids.id(),
        thread: ids.id(),
        thread_open: ids.id(),
        thread_assignment: ids.id(),
        message: ids.id(),
        settings: ids.id(),
        reminder: ids.id(),
        reminder_target: ids.id(),
        device: ids.id(),
        consent: ids.id(),
        dispatch: ids.id(),
        key: ids.id(),
    }
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> crate::Result<()> {
    let ids = &r.inbox;
    let (person, children) = r.guardian_persona.as_ref().expect("demo guardian");
    let guardian = r
        .guardians
        .iter()
        .find(|g| g.person == *person)
        .expect("demo guardian record");
    let link = r
        .links
        .iter()
        .find(|l| l.guardian == guardian.id && l.verified && children.contains(&l.student))
        .expect("verified link of the demo guardian");
    let body = "ستبدأ حصص يوم الأربعاء بعد التجمع الصباحي في القاعات المعتادة.";
    let when = ts(ANCHOR, "08:00:00");

    tx.execute(
        "INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at)
         VALUES ($1, $2, $3, 'office', 'مدرسة النور النموذجية', 'all_guardians', $4::text::timestamptz)",
        &[&ids.notice, &SCHOOL, &r.administrator, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body,
            important, request_acknowledgement, ack_epoch, actor_id, recorded_at)
         VALUES ($1, $2, $3, 1, 'published', $4, false, true, 1, $5, $6::text::timestamptz)",
        &[
            &ids.revision,
            &SCHOOL,
            &ids.notice,
            &body,
            &r.administrator,
            &when,
        ],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_drafts (id, school_id, owner_id, body, mode, group_ids, staff_ids, important, request_acknowledgement)
         VALUES ($1, $2, $3, 'تذكير بموعد الاجتماع القادم', 'all_guardians', '{}', '{}', false, false)",
        &[&ids.draft, &SCHOOL, &r.administrator],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role)
         VALUES ($1, $2, $3, $4, 'guardian')",
        &[&ids.recipient, &SCHOOL, &ids.notice, person],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id)
         VALUES ($1, $2, $3, $4, $5)",
        &[&ids.path, &SCHOOL, &ids.recipient, &link.student, &link.id],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, complete, created_at)
         VALUES ($1, $2, $3, 1, 'publication', true, $4::text::timestamptz)",
        &[&ids.alert, &SCHOOL, &ids.notice, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_command_receipts (id, school_id, membership_id, operation, command_key,
            request_digest, result_id, result_revision)
         VALUES ($1, $2, $3, 'inbox.create_draft', $4, sha256(convert_to('demo draft', 'UTF8')), $5, 1)",
        &[&ids.receipt, &SCHOOL, &r.administrator, &ids.key, &ids.draft],
    ).await?;
    let membership = r
        .personas
        .iter()
        .find(|row| row.0 == "guardian")
        .expect("demo guardian membership")
        .1;
    tx.execute(
        "INSERT INTO inbox_recipient_receipts (id, school_id, recipient_id, ack_epoch, event_kind, actor_id, recorded_at)
         VALUES ($1, $2, $3, 1, 'opened', $4, $5::text::timestamptz)",
        &[&ids.opened, &SCHOOL, &ids.recipient, &membership, &when],
    ).await?;

    tx.execute(
        "INSERT INTO inbox_threads (id, school_id, notice_id, participant_person_id, participant_role,
            child_id, guardian_link_id, created_at)
         VALUES ($1, $2, $3, $4, 'guardian', $5, $6, $7::text::timestamptz)",
        &[&ids.thread, &SCHOOL, &ids.notice, person, &link.student, &link.id, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_thread_events (id, school_id, thread_id, sequence, kind, assignee_id, actor_id, reason, recorded_at)
         VALUES ($1, $2, $3, 1, 'opened', NULL, $4, 'created', $5::text::timestamptz),
                ($6, $2, $3, 2, 'assigned', $7, $4, 'default_assignment', $5::text::timestamptz)",
        &[&ids.thread_open, &SCHOOL, &ids.thread, &membership, &when, &ids.thread_assignment, &r.administrator],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_messages (id, school_id, thread_id, actor_id, body, sent_at)
         VALUES ($1, $2, $3, $4, 'هل يتغيّر وقت وصول التلاميذ؟', $5::text::timestamptz)",
        &[&ids.message, &SCHOOL, &ids.thread, &membership, &when],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_settings (id, school_id, office_primary_id, office_backup_id, urgent_primary_id,
            urgent_backup_id, student_question_ages)
         VALUES ($1, $2, $3, $4, $3, $4, ARRAY[int4range(6, 19)])",
        &[&ids.settings, &SCHOOL, &r.administrator, &r.director],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_reminders (id, school_id, notice_id, ack_epoch, actor_id, created_at)
         VALUES ($1, $2, $3, 1, $4, $5::text::timestamptz)",
        &[&ids.reminder, &SCHOOL, &ids.notice, &r.administrator, &when],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_reminder_targets (id, school_id, reminder_id, recipient_id, notice_id)
         VALUES ($1, $2, $3, $4, $5)",
        &[
            &ids.reminder_target,
            &SCHOOL,
            &ids.reminder,
            &ids.recipient,
            &ids.notice,
        ],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_devices (id, school_id, membership_id, kind, destination_key, destination, opted_in_at, expires_at, revoked_at)
         VALUES ($1, $2, $3, 'demo', sha256(uuid_send($1)), '', $4::text::timestamptz,
            $4::text::timestamptz + interval '1 day', $4::text::timestamptz)",
        &[&ids.device, &SCHOOL, &membership, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_email_preferences (id, school_id, membership_id, enabled_at) VALUES ($1, $2, $3, $4::text::timestamptz)",
        &[&ids.consent, &SCHOOL, &membership, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_dispatches (id, school_id, intent_id, recipient_id, channel, state, due_at, finished_at)
         VALUES ($1, $2, $3, $4, 'email', 'accepted', $5::text::timestamptz, $5::text::timestamptz)",
        &[&ids.dispatch, &SCHOOL, &ids.alert, &ids.recipient, &when],
    ).await?;
    Ok(())
}
