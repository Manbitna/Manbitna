//! Fictional, already delivered inbox data (feature 005). Seeded alert intents are complete.
//!
//! The latest notice is addressed to every guardian the product's `all_guardians` audience reaches (a verified,
//! current link to an enrolled student), one path per such link. About four in five of them opened it, so the
//! director's "families who have not read it" count is neither zero nor everyone (feature 012 FR-043). A
//! receipt is written by the membership that opened, so each guardian who opened has an active membership with
//! a template account, like the guardian persona.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Account, Ids, Membership, Rows, SCHOOL, ts};

/// One recipient of the latest notice.
pub struct Recipient {
    pub id: Uuid,
    pub person: Uuid,
    /// (path id, student, guardian link).
    pub paths: Vec<(Uuid, Uuid, Uuid)>,
    /// (receipt id, membership that opened, minutes after the publication).
    pub opened: Option<(Uuid, Uuid, i32)>,
}

#[derive(Default)]
pub struct Data {
    notice: Uuid,
    revision: Uuid,
    draft: Uuid,
    /// The guardian persona's recipient: the thread, the reminder and the dispatch point at it.
    recipient: Uuid,
    /// Every recipient of the notice, the guardian persona's first.
    pub recipients: Vec<Recipient>,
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
    /// 005 FR-036: an ordinary notice to the guardians of one named pupil, with its kept selection.
    pupil_notice: Uuid,
    pupil_revision: Uuid,
    pupil_draft: Uuid,
    pupil_recipient: Uuid,
    pupil_path: Uuid,
    pupil_alert: Uuid,
    pupil_choice: Uuid,
}

/// The guardians the `all_guardians` audience reaches on the anchor day, in the order of `Rows::guardians`:
/// (person, [(student, link)]).
fn reached(r: &Rows) -> Vec<(Uuid, Vec<(Uuid, Uuid)>)> {
    r.guardians
        .iter()
        .filter_map(|g| {
            let links: Vec<(Uuid, Uuid)> = r
                .links
                .iter()
                .filter(|l| l.guardian == g.id && l.verified && l.starts_on <= ANCHOR && l.ends_on.is_none_or(|end| ANCHOR < end))
                .filter(|l| r.students.iter().any(|s| s.id == l.student && s.status == "enrolled"))
                .map(|l| (l.student, l.id))
                .collect();
            (!links.is_empty()).then_some((g.person, links))
        })
        .collect()
}

pub fn build(r: &mut Rows, ids: &mut Ids) -> Data {
    let mut data = base(ids);
    let (persona, _) = r.guardian_persona.as_ref().expect("demo guardian");
    let persona = *persona;
    let persona_membership = r.personas.iter().find(|row| row.0 == "guardian").expect("demo guardian membership").1;
    let reached = reached(r);
    let mut guardians_with_app = 0;
    for (i, (person, links)) in reached.into_iter().enumerate() {
        let is_persona = person == persona;
        let id = if is_persona { data.recipient } else { ids.id() };
        let paths = links
            .into_iter()
            .enumerate()
            .map(|(k, (student, link))| (if is_persona && k == 0 { data.path } else { ids.id() }, student, link))
            .collect();
        // Four in five open it (the fifth, the ninth, ... do not); the persona always has.
        let opened = if is_persona {
            Some((data.opened, persona_membership, 25))
        } else if i % 5 == 4 {
            None
        } else if let Some(existing) = r.memberships.iter().find(|m| m.person == person && m.role == "guardian") {
            // The teacher who is also a guardian already has the role, on their own account.
            Some((ids.id(), existing.id, 25))
        } else {
            guardians_with_app += 1;
            let account = Account { id: ids.id(), email: format!("template.guardian.{guardians_with_app}@demo.manbitna.invalid") };
            let membership = Membership {
                id: ids.id(),
                person,
                account: Some(account.id),
                role: "guardian",
                status: "active",
                created_by: Some(r.director),
            };
            let at = 5 + i32::try_from(i * 13 % 600).unwrap_or(0);
            let opened = Some((ids.id(), membership.id, at));
            r.accounts.push(account);
            r.memberships.push(membership);
            opened
        };
        data.recipients.push(Recipient { id, person, paths, opened });
    }
    // Allocated last, so the ids above keep their values.
    data.pupil_notice = ids.id();
    data.pupil_revision = ids.id();
    data.pupil_draft = ids.id();
    data.pupil_recipient = ids.id();
    data.pupil_path = ids.id();
    data.pupil_alert = ids.id();
    data.pupil_choice = ids.id();
    data
}

fn base(ids: &mut Ids) -> Data {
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
        recipients: Vec::new(),
        ..Data::default()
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
            important, request_acknowledgement, ack_epoch, actor_id, recorded_at, title)
         VALUES ($1, $2, $3, 1, 'published', $4, false, true, 1, $5, $6::text::timestamptz, 'بدء حصص الأربعاء')",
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
    // The written notice keeps the draft it came from: «المرسل» lists only notices a person wrote (005 FR-041).
    tx.execute(
        "INSERT INTO inbox_drafts (id, school_id, owner_id, title, body, mode, group_ids, staff_ids, important, request_acknowledgement, published_notice_id)
         VALUES (app.uuid_v7(), $1, $2, 'بدء حصص الأربعاء', $3, 'all_guardians', '{}', '{}', false, true, $4)",
        &[&SCHOOL, &r.administrator, &body, &ids.notice],
    ).await?;
    // The director's own unsent notice, for the drafts list (046).
    tx.execute(
        "INSERT INTO inbox_drafts (id, school_id, owner_id, body, mode, group_ids, staff_ids, important, request_acknowledgement)
         VALUES (app.uuid_v7(), $1, $2, 'تغيير مواعيد الدخول خلال أيام الامتحانات', 'all_guardians', '{}', '{}', false, false)",
        &[&SCHOOL, &r.director],
    ).await?;
    let recipient_ids: Vec<Uuid> = ids.recipients.iter().map(|x| x.id).collect();
    let recipient_people: Vec<Uuid> = ids.recipients.iter().map(|x| x.person).collect();
    tx.execute(
        "INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role)
         SELECT x.id, $1, $2, x.person, 'guardian' FROM unnest($3::uuid[], $4::uuid[]) AS x(id, person)",
        &[&SCHOOL, &ids.notice, &recipient_ids, &recipient_people],
    )
    .await?;
    let paths: Vec<(Uuid, Uuid, Uuid, Uuid)> = ids
        .recipients
        .iter()
        .flat_map(|x| x.paths.iter().map(|(path, student, link)| (*path, x.id, *student, *link)))
        .collect();
    let path_ids: Vec<Uuid> = paths.iter().map(|p| p.0).collect();
    let path_recipients: Vec<Uuid> = paths.iter().map(|p| p.1).collect();
    let path_students: Vec<Uuid> = paths.iter().map(|p| p.2).collect();
    let path_links: Vec<Uuid> = paths.iter().map(|p| p.3).collect();
    tx.execute(
        "INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id)
         SELECT x.id, $1, x.recipient, x.student, x.link FROM unnest($2::uuid[], $3::uuid[], $4::uuid[], $5::uuid[]) AS x(id, recipient, student, link)",
        &[&SCHOOL, &path_ids, &path_recipients, &path_students, &path_links],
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
    let opened: Vec<(Uuid, Uuid, Uuid, i32)> = ids
        .recipients
        .iter()
        .filter_map(|x| x.opened.map(|(receipt, actor, minutes)| (receipt, x.id, actor, minutes)))
        .collect();
    let receipt_ids: Vec<Uuid> = opened.iter().map(|o| o.0).collect();
    let receipt_recipients: Vec<Uuid> = opened.iter().map(|o| o.1).collect();
    let receipt_actors: Vec<Uuid> = opened.iter().map(|o| o.2).collect();
    let receipt_minutes: Vec<i32> = opened.iter().map(|o| o.3).collect();
    tx.execute(
        "INSERT INTO inbox_recipient_receipts (id, school_id, recipient_id, ack_epoch, event_kind, actor_id, recorded_at)
         SELECT x.id, $1, x.recipient, 1, 'opened', x.actor, $2::text::timestamptz + make_interval(mins => x.minutes)
           FROM unnest($3::uuid[], $4::uuid[], $5::uuid[], $6::int4[]) AS x(id, recipient, actor, minutes)",
        &[&SCHOOL, &when, &receipt_ids, &receipt_recipients, &receipt_actors, &receipt_minutes],
    ).await?;

    tx.execute(
        "INSERT INTO inbox_threads (id, school_id, notice_id, participant_person_id, participant_role,
            child_id, guardian_link_id, created_at, title)
         VALUES ($1, $2, $3, $4, 'guardian', $5, $6, $7::text::timestamptz, 'وقت دخول الأربعاء')",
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
    // The guardian has seen their own thread; the administrator in charge still has the question to read.
    tx.execute(
        "INSERT INTO inbox_thread_reads (school_id, thread_id, membership_id, read_at) VALUES ($1, $2, $3, $4::text::timestamptz)",
        &[&SCHOOL, &ids.thread, &membership, &when],
    ).await?;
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
    // Explicit enabled value illustrates a saved preference without changing default behaviour.
    tx.execute(
        "INSERT INTO notification_preferences (school_id, membership_id, category, enabled) VALUES ($1, $2, 'attendance', true)",
        &[&SCHOOL, &membership],
    ).await?;
    // 050 FR-017: the guardian persona has email on for the notices and attendance, so what a copy
    // sends to them shows in its mailbox; every other switch stays off.
    tx.execute(
        "INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled)
         SELECT $1, $2, c, true FROM unnest(ARRAY['essential_notices', 'school_notices', 'attendance']) c",
        &[&SCHOOL, &membership],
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
    write_pupil_notice(tx, r, *person, link.student, link.id, guardian.id).await
}

/// 005 FR-029, FR-030, FR-036: the day before, the administrator wrote to the guardians of one pupil,
/// the persona's child. The persona was kept ticked in the preview. Sent, so its alert is complete.
async fn write_pupil_notice(
    tx: &Transaction<'_>,
    r: &Rows,
    person: Uuid,
    student: Uuid,
    link: Uuid,
    guardian: Uuid,
) -> crate::Result<()> {
    let ids = &r.inbox;
    let when = ts(ANCHOR - chrono::Days::new(1), "15:30:00");
    let body = "نرجو إحضار دفتر القراءة الجديد غدًا، فقد نسيه طفلكم اليوم.";
    tx.execute(
        "INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at)
         VALUES ($1, $2, $3, 'office', 'مدرسة النور النموذجية', 'pupils', $4::text::timestamptz)",
        &[&ids.pupil_notice, &SCHOOL, &r.administrator, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body,
            important, request_acknowledgement, ack_epoch, actor_id, recorded_at)
         VALUES ($1, $2, $3, 1, 'published', $4, false, false, 1, $5, $6::text::timestamptz)",
        &[&ids.pupil_revision, &SCHOOL, &ids.pupil_notice, &body, &r.administrator, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_drafts (id, school_id, owner_id, body, mode, group_ids, staff_ids, student_ids,
            important, request_acknowledgement, published_notice_id)
         VALUES ($1, $2, $3, $4, 'pupils', '{}', '{}', ARRAY[$5::uuid], false, false, $6)",
        &[&ids.pupil_draft, &SCHOOL, &r.administrator, &body, &student, &ids.pupil_notice],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_pupil_choices (id, school_id, draft_id, student_id, guardian_id, ticked, actor_id, recorded_at)
         VALUES ($1, $2, $3, $4, $5, true, $6, $7::text::timestamptz - interval '5 minutes')",
        &[&ids.pupil_choice, &SCHOOL, &ids.pupil_draft, &student, &guardian, &r.administrator, &when],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role)
         VALUES ($1, $2, $3, $4, 'guardian')",
        &[&ids.pupil_recipient, &SCHOOL, &ids.pupil_notice, &person],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id)
         VALUES ($1, $2, $3, $4, $5)",
        &[&ids.pupil_path, &SCHOOL, &ids.pupil_recipient, &student, &link],
    ).await?;
    tx.execute(
        "INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, complete, created_at)
         VALUES ($1, $2, $3, 1, 'publication', true, $4::text::timestamptz)",
        &[&ids.pupil_alert, &SCHOOL, &ids.pupil_notice, &when],
    ).await?;
    Ok(())
}
