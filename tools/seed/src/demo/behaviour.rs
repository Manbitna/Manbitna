//! Fictional, mild behaviour notes of the demo school (feature 040, FR-039): one of each kind and each
//! state. The teacher persona writes about pupils of her group; the notes that reach a family are
//! about the guardian persona's first child, so the guardian persona sees them on Home and on the
//! child's page. Notes that include guardians get a 005 child-specific item, written here the way
//! 005's publication writes one (draft, notice, revision, recipient, path, item, complete alert).

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, ts};

/// How a note ends up (FR-039).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// An incident to the direction nobody has acknowledged yet (a «يحتاج انتباهك» card).
    ToDirection,
    /// A concern to the direction, acknowledged, with a follow-up date that has come.
    FollowUpDue,
    /// A concern to the direction that the director forwarded to the family with a word.
    Forwarded,
    /// Praise to the family, acknowledged, with a private reply.
    Acknowledged,
    /// A concern to the family, corrected once (two versions).
    Corrected,
    /// A note to the family that the family opened, then withdrawn by its author.
    Withdrawn,
    /// Praise to the direction about two pupils at once.
    Batch,
}

pub struct Note {
    pub id: Uuid,
    pub student: Uuid,
    pub author: Uuid,
    pub kind: &'static str,
    pub motives: &'static [&'static str],
    pub body: Option<&'static str>,
    pub audience: &'static str,
    pub state: State,
    pub batch: Option<Uuid>,
    /// Days before the anchor it was sent.
    pub days: i64,
    /// 005 item ids when the note reached the family: (draft, notice, revision, recipient, path, item, alert, receipt).
    pub item: Option<[Uuid; 8]>,
    pub events: Vec<Uuid>,
    pub message: Uuid,
}

#[derive(Default)]
pub struct Data {
    pub notes: Vec<Note>,
}

/// The teacher membership of the pupil's first group, else the teacher persona's, else the director.
fn author_of(r: &Rows, student: Uuid) -> Uuid {
    let membership_of = |staff: Uuid| {
        let person = r.staff.iter().find(|s| s.id == staff)?.person;
        r.memberships.iter().find(|m| m.person == person && m.role == "teacher").map(|m| m.id)
    };
    r.enrolments
        .iter()
        .find(|e| e.student == student && e.ends_on.is_none())
        .and_then(|e| r.groups.iter().find(|g| g.id == e.group))
        .and_then(|g| membership_of(g.teacher))
        .or_else(|| r.teacher_persona.and_then(membership_of))
        .unwrap_or(r.director)
}

/// Pupils of the teacher persona's group (not the guardian persona's child), for the direction notes.
fn classmates(r: &Rows, child: Uuid) -> Vec<Uuid> {
    let Some(staff) = r.teacher_persona else { return Vec::new() };
    let groups: Vec<Uuid> = r.groups.iter().filter(|g| g.teacher == staff).map(|g| g.id).collect();
    r.enrolments
        .iter()
        .filter(|e| groups.contains(&e.group) && e.ends_on.is_none() && e.student != child)
        .map(|e| e.student)
        .take(4)
        .collect()
}

/// Ids are drawn last in the template's build, so earlier ids keep their values.
pub fn build(r: &Rows, ids: &mut Ids) -> Data {
    let Some(child) = r.guardian_persona.as_ref().and_then(|g| g.1.first().copied()) else {
        return Data::default();
    };
    let others = classmates(r, child);
    let other = |i: usize| others.get(i).copied().unwrap_or(child);
    let family_author = author_of(r, child);
    let class_author = author_of(r, other(0));
    let batch = ids.id();
    let specs: [(Uuid, Uuid, &str, &[&str], Option<&str>, &str, State, Option<Uuid>, i64); 8] = [
        (other(0), class_author, "incident", &["incident.minor_fight"], Some("دفع زميله أثناء الاستراحة ثم اعتذر."), "direction", State::ToDirection, None, 0),
        // 041 keeps this due follow-up visible beyond the center's 30-day window.
        (other(1), class_author, "concern", &["concern.no_homework", "concern.no_supplies"], None, "direction", State::FollowUpDue, None, 35),
        (child, family_author, "concern", &["concern.talking"], Some("كثرة الكلام في آخر الحصة."), "direction", State::Forwarded, None, 4),
        (child, family_author, "praise", &["praise.helped_classmate", "praise.participated"], Some("شرح التمرين لزميله بصبر."), "guardians", State::Acknowledged, None, 3),
        (child, family_author, "concern", &["concern.distracted"], Some("يحتاج إلى التركيز في القراءة."), "both", State::Corrected, None, 2),
        (child, family_author, "praise", &["praise.tidy"], None, "guardians", State::Withdrawn, None, 5),
        (other(2), class_author, "praise", &["praise.memorised"], Some("حفظ السورة كاملة."), "direction", State::Batch, Some(batch), 1),
        (other(3), class_author, "praise", &["praise.memorised"], Some("حفظ السورة كاملة."), "direction", State::Batch, Some(batch), 1),
    ];
    let notes = specs
        .into_iter()
        .map(|(student, author, kind, motives, body, audience, state, batch, days)| {
            let family = matches!(state, State::Forwarded | State::Acknowledged | State::Corrected | State::Withdrawn);
            Note {
                id: ids.id(),
                student,
                author,
                kind,
                motives,
                body,
                audience,
                state,
                batch,
                days,
                item: family.then(|| std::array::from_fn(|_| ids.id())),
                events: (0..3).map(|_| ids.id()).collect(),
                message: ids.id(),
            }
        })
        .collect();
    Data { notes }
}

/// Written as the owner, in the template's transaction, after the inbox and the families.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> crate::Result<()> {
    let Some((guardian_person, children)) = r.guardian_persona.as_ref() else { return Ok(()) };
    let guardian_membership = r.personas.iter().find(|p| p.0 == "guardian").map(|p| p.1);
    let guardian = r.guardians.iter().find(|g| g.person == *guardian_person);
    for n in &r.behaviour.notes {
        let sent = ts(ANCHOR - chrono::Days::new(n.days as u64), "10:20:00");
        let later = ts(ANCHOR - chrono::Days::new((n.days - 1).max(0) as u64), "11:00:00");
        let motives: Vec<String> = n.motives.iter().map(|m| m.to_string()).collect();
        tx.execute(
            "INSERT INTO behaviour_notes (id, school_id, client_note_id, student_id, author_membership_id, author_role,
                 audience, batch_id, sent_at)
             SELECT $1, $2, $1, $3, $4, m.role, $5::text::behaviour_audience, $6, $7::text::timestamptz
             FROM memberships m WHERE m.school_id = $2 AND m.id = $4",
            &[&n.id, &SCHOOL, &n.student, &n.author, &n.audience, &n.batch, &sent],
        )
        .await?;
        tx.execute(
            "INSERT INTO behaviour_note_versions (school_id, note_id, version, kind, motives, body, actor_membership_id, at)
             VALUES ($1, $2, 1, $3::text::behaviour_kind, $4, $5, $6, $7::text::timestamptz)",
            &[&SCHOOL, &n.id, &n.kind, &motives, &n.body, &n.author, &sent],
        )
        .await?;
        // The director has read every note but the waiting incident.
        if n.state != State::ToDirection {
            tx.execute(
                "INSERT INTO behaviour_note_reads (school_id, note_id, membership_id, at) VALUES ($1, $2, $3, $4::text::timestamptz)",
                &[&SCHOOL, &n.id, &r.director, &later],
            )
            .await?;
        }
        let event = |i: usize, kind: &'static str| (n.events[i], kind);
        let mut events: Vec<((Uuid, &str), Uuid, Option<&str>, Option<&str>, Option<bool>, Option<chrono::NaiveDate>)> = Vec::new();
        match n.state {
            State::ToDirection => {
                tx.execute(
                    "INSERT INTO behaviour_note_staff_messages (id, school_id, note_id, sender_membership_id, body, at)
                     VALUES ($1, $2, $3, $4, 'تحدثت مع التلميذين بعد الحصة وتصالحا.', $5::text::timestamptz)",
                    &[&n.message, &SCHOOL, &n.id, &n.author, &sent],
                )
                .await?;
            }
            State::FollowUpDue => {
                events.push((event(0, "direction_acknowledged"), r.director, None, None, None, None));
                events.push((event(1, "follow_up_set"), r.director, None, None, None, Some(ANCHOR - chrono::Days::new(1))));
                tx.execute(
                    "INSERT INTO behaviour_note_staff_messages (id, school_id, note_id, sender_membership_id, body, at)
                     VALUES ($1, $2, $3, $4, 'سأتابع مع الأسرة الأسبوع المقبل.', $5::text::timestamptz)",
                    &[&n.message, &SCHOOL, &n.id, &r.director, &later],
                )
                .await?;
            }
            State::Forwarded => {
                events.push((event(0, "direction_acknowledged"), r.director, None, None, None, None));
                events.push((event(1, "forwarded"), r.director, None, Some("نرجو الحديث معه في البيت بهدوء."), Some(true), None));
            }
            // A follow-up that happened (FR-045).
            State::Corrected => {
                events.push((event(0, "follow_up_set"), r.director, None, None, None, Some(ANCHOR - chrono::Days::new(1))));
                events.push((event(1, "follow_up_done"), r.director, None, None, None, None));
            }
            State::Withdrawn => {
                events.push((event(0, "withdrawn"), n.author, Some("كتبتها عن التلميذ الخطأ."), None, None, None));
            }
            _ => {}
        }
        let done_at = ts(ANCHOR - chrono::Days::new((n.days - 1).max(0) as u64), "15:00:00");
        for ((id, kind), actor, reason, word, ack, on) in events {
            let at = if kind == "follow_up_done" { &done_at } else { &later };
            tx.execute(
                "INSERT INTO behaviour_note_events (id, school_id, note_id, kind, actor_membership_id, at, reason, direction_word,
                     ack_requested, follow_up_on)
                 VALUES ($1, $2, $3, $4::text::behaviour_event_kind, $5, $6::text::timestamptz, $7, $8, $9, $10)",
                &[&id, &SCHOOL, &n.id, &kind, &actor, &at, &reason, &word, &ack, &on],
            )
            .await?;
        }
        if n.state == State::Corrected {
            tx.execute(
                "INSERT INTO behaviour_note_versions (school_id, note_id, version, kind, motives, body, reason, actor_membership_id, at)
                 VALUES ($1, $2, 2, 'concern', ARRAY['concern.distracted'], 'يحتاج إلى مزيد من التركيز أثناء القراءة.',
                         'توضيح النص', $3, $4::text::timestamptz)",
                &[&SCHOOL, &n.id, &n.author, &later],
            )
            .await?;
        }
        let (Some(item), Some(guardian), Some(guardian_membership)) = (n.item, guardian, guardian_membership) else { continue };
        if !children.contains(&n.student) {
            continue;
        }
        let Some(link) = r.links.iter().find(|l| l.guardian == guardian.id && l.student == n.student && l.verified) else { continue };
        let [draft, notice, revision, recipient, path, child_item, alert, receipt] = item;
        let publisher = if n.state == State::Forwarded { r.director } else { n.author };
        let body = "ملاحظة من المدرسة عن طفلكم";
        tx.execute(
            "INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at)
             SELECT $1, $2, $3, CASE WHEN m.role = 'teacher' THEN 'teacher' ELSE 'office' END, coalesce(p.name_ar, p.name_latin),
                    'pupils', $4::text::timestamptz
             FROM memberships m JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             WHERE m.school_id = $2 AND m.id = $3",
            &[&notice, &SCHOOL, &publisher, &later],
        )
        .await?;
        tx.execute(
            "INSERT INTO inbox_drafts (id, school_id, owner_id, body, mode, group_ids, staff_ids, student_ids,
                 important, request_acknowledgement, published_notice_id, item)
             VALUES ($1, $2, $3, $4, 'pupils', '{}', '{}', ARRAY[$5::uuid], false, true, $6,
                     jsonb_build_object('type', 'behaviour_note', 'urgent', false, 'event', 'note_to_guardians',
                         'category', 'teacher_notes', 'teachersMaySend', true, 'replyTo', $7::uuid))",
            &[&draft, &SCHOOL, &publisher, &body, &n.student, &notice, &n.author],
        )
        .await?;
        tx.execute(
            "INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement,
                 ack_epoch, actor_id, recorded_at)
             VALUES ($1, $2, $3, 1, 'published', $4, false, true, 1, $5, $6::text::timestamptz)",
            &[&revision, &SCHOOL, &notice, &body, &publisher, &later],
        )
        .await?;
        tx.execute(
            "INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role) VALUES ($1, $2, $3, $4, 'guardian')",
            &[&recipient, &SCHOOL, &notice, guardian_person],
        )
        .await?;
        tx.execute(
            "INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id) VALUES ($1, $2, $3, $4, $5)",
            &[&path, &SCHOOL, &recipient, &n.student, &link.id],
        )
        .await?;
        let closed = (n.state == State::Withdrawn).then_some(later.clone());
        tx.execute(
            "INSERT INTO inbox_child_items (id, school_id, notice_id, draft_id, student_id, item_type, urgent, event, category,
                 reply_to, closed_at, closed_by)
             VALUES ($1, $2, $3, $4, $5, 'behaviour_note', false, 'note_to_guardians', 'teacher_notes', $6,
                     $7::text::timestamptz, CASE WHEN $7::text IS NULL THEN NULL ELSE $6::uuid END)",
            &[&child_item, &SCHOOL, &notice, &draft, &n.student, &n.author, &closed],
        )
        .await?;
        tx.execute(
            "INSERT INTO behaviour_note_items (school_id, note_id, item_id, at) VALUES ($1, $2, $3, $4::text::timestamptz)",
            &[&SCHOOL, &n.id, &child_item, &later],
        )
        .await?;
        tx.execute(
            "INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, complete, created_at)
             VALUES ($1, $2, $3, 1, 'publication', true, $4::text::timestamptz)",
            &[&alert, &SCHOOL, &notice, &later],
        )
        .await?;
        // The family opened the acknowledged and the withdrawn notes, and acknowledged the praise.
        let receipt_kind = match n.state {
            State::Acknowledged => Some("acknowledged"),
            State::Withdrawn => Some("opened"),
            _ => None,
        };
        // «ردّ خاص»: the family's private reply to the praise goes to its author (FR-017).
        if n.state == State::Acknowledged {
            let (thread, opened) = (n.events[0], n.events[1]);
            tx.execute(
                "INSERT INTO inbox_threads (id, school_id, notice_id, participant_person_id, participant_role,
                     child_id, guardian_link_id, teacher_membership_id, created_at)
                 VALUES ($1, $2, $3, $4, 'guardian', $5, $6, $7, $8::text::timestamptz)",
                &[&thread, &SCHOOL, &notice, guardian_person, &n.student, &link.id, &n.author, &later],
            )
            .await?;
            tx.execute(
                "INSERT INTO inbox_thread_events (id, school_id, thread_id, sequence, kind, assignee_id, actor_id, reason, recorded_at)
                 VALUES ($1, $2, $3, 1, 'opened', NULL, $4, 'created', $5::text::timestamptz)",
                &[&opened, &SCHOOL, &thread, &guardian_membership, &later],
            )
            .await?;
            tx.execute(
                "INSERT INTO inbox_messages (id, school_id, thread_id, actor_id, body, sent_at)
                 VALUES ($1, $2, $3, $4, 'شكرًا على هذه الملاحظة، سنشجّعه في البيت.', $5::text::timestamptz)",
                &[&n.message, &SCHOOL, &thread, &guardian_membership, &later],
            )
            .await?;
        }
        if let Some(kind) = receipt_kind {
            tx.execute(
                "INSERT INTO inbox_recipient_receipts (id, school_id, recipient_id, ack_epoch, event_kind, actor_id, recorded_at)
                 VALUES ($1, $2, $3, 1, $4, $5, $6::text::timestamptz)",
                &[&receipt, &SCHOOL, &recipient, &kind, &guardian_membership, &later],
            )
            .await?;
        }
    }
    Ok(())
}
