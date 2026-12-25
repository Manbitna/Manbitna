//! The school activities of the demo school (feature 047): one outing coming up with mixed answers
//! and one that has passed. The answers are those the office took by phone or at the desk. The
//! families of the one to come are invited: 005 child items already delivered, so like 038's seeded
//! requests they carry no alert intent.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, ts};
use crate::Result;

pub struct Activity {
    pub id: Uuid,
    name: &'static str,
    place: &'static str,
    /// Days after the anchor; negative is past.
    day: i64,
    description: &'static str,
    bring: &'static str,
    /// (student, the guardian who answered, agrees) in roll order.
    students: Vec<(Uuid, Option<Uuid>, Option<bool>)>,
    /// (row id, person, kind, accepted).
    supervisors: Vec<(Uuid, Uuid, &'static str, Option<bool>)>,
    answer_ids: Vec<Uuid>,
    reply_ids: Vec<Uuid>,
    /// The supervisors' group chat of the one to come: the conversation and its segment.
    group: (Uuid, Uuid),
}

/// The pupils of the first two classes, each once, the guardian persona's children first.
fn pupils(r: &Rows, groups: &[usize]) -> Vec<Uuid> {
    let mut found: Vec<Uuid> = r.guardian_persona.as_ref().map(|(_, children)| children.clone()).unwrap_or_default();
    for g in groups.iter().filter_map(|i| r.groups.get(*i)) {
        for e in r.enrolments.iter().filter(|e| e.group == g.id && e.ends_on.is_none()) {
            if !found.contains(&e.student) {
                found.push(e.student);
            }
        }
    }
    found.retain(|s| r.students.iter().any(|x| x.id == *s && x.status == "enrolled" && !x.adult));
    found
}

fn guardian_of(r: &Rows, student: Uuid) -> Option<Uuid> {
    r.links.iter().filter(|l| l.student == student && l.verified && l.ends_on.is_none()).min_by_key(|l| l.priority).map(|l| l.guardian)
}

pub fn build(r: &Rows, ids: &mut Ids) -> Vec<Activity> {
    let teacher = r.teacher_persona.and_then(|staff| r.staff.iter().find(|s| s.id == staff)).map(|s| s.person);
    let colleague = r.staff.iter().map(|s| s.person).find(|p| Some(*p) != teacher);
    let parent = r.guardian_persona.as_ref().map(|(person, _)| *person);
    [
        ("زيارة الحديقة النباتية", "الحديقة النباتية بالحامة", 9, "جولة مع مرشد الحديقة ودرس قصير عن النباتات.", "قبعة وقارورة ماء ولمجة.", [0usize, 1]),
        ("زيارة المكتبة العمومية", "المكتبة العمومية", -12, "حصة قراءة وتعريف بإعارة الكتب.", "محفظة خفيفة.", [1, 2]),
    ]
    .into_iter()
    .map(|(name, place, day, description, bring, groups)| {
        let past = day < 0;
        let students: Vec<_> = pupils(r, &groups)
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                // Mostly approved; a few declined and, for the one to come, a few still waiting.
                let answer = match i % 7 {
                    3 => Some(false),
                    // The guardian persona's first child still waits for an answer.
                    0 | 5 | 6 if !past => None,
                    _ => Some(true),
                };
                (s, guardian_of(r, s), answer)
            })
            .collect();
        let supervisors: Vec<_> = [
            (teacher, "teacher", Some(true)),
            (colleague, "teacher", past.then_some(true)),
            (parent, "guardian", if past { Some(true) } else { None }),
        ]
        .into_iter()
        .filter_map(|(person, kind, accepted)| person.map(|p| (ids.id(), p, kind, accepted)))
        .collect();
        let answer_ids = students.iter().map(|_| ids.id()).collect();
        let reply_ids = supervisors.iter().map(|_| ids.id()).collect();
        Activity { id: ids.id(), name, place, day, description, bring, students, supervisors, answer_ids, reply_ids, group: (ids.id(), ids.id()) }
    })
    .collect()
}

/// Written as the owner, in the template's transaction.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    for a in &r.activities {
        let day = ANCHOR + chrono::Duration::days(a.day);
        let reply_by = day - chrono::Duration::days(2);
        let made = ts(day - chrono::Duration::days(12), "09:00:00");
        let answered = ts(day - chrono::Duration::days(10), "14:30:00");
        tx.execute(
            "INSERT INTO public.activities (id, school_id, name, place, day, starts, ends, description, bring, consent_required, \
                                            reply_by, state, created_by, created_at, published_at) \
             VALUES ($1, $2, $3, $4, $5, '09:00', '12:30', $6, $7, true, $8, 'published', $9, $10::text::timestamptz, $10::text::timestamptz)",
            &[&a.id, &SCHOOL, &a.name, &a.place, &day, &a.description, &a.bring, &reply_by, &r.director, &made],
        )
        .await?;
        for ((student, guardian, answer), answer_id) in a.students.iter().zip(&a.answer_ids) {
            tx.execute(
                "INSERT INTO public.activity_students (school_id, activity_id, student_id, added_by, added_at) VALUES ($1, $2, $3, $4, $5::text::timestamptz)",
                &[&SCHOOL, &a.id, student, &r.director, &made],
            )
            .await?;
            if let Some(agrees) = answer {
                tx.execute(
                    "INSERT INTO public.activity_answers (id, school_id, activity_id, student_id, round, answer, guardian_id, recorded_by, channel, at) \
                     VALUES ($1, $2, $3, $4, 1, $5, $6, $7, 'phone', $8::text::timestamptz)",
                    &[answer_id, &SCHOOL, &a.id, student, &if *agrees { "agree" } else { "decline" }, guardian, &r.director, &answered],
                )
                .await?;
            }
        }
        for ((row, person, kind, accepted), reply_id) in a.supervisors.iter().zip(&a.reply_ids) {
            tx.execute(
                "INSERT INTO public.activity_supervisors (id, school_id, activity_id, person_id, kind, added_by, added_at, asked_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7::text::timestamptz, CASE WHEN $8 THEN $7::text::timestamptz END)",
                // The colleague of the one to come is not asked yet, so the direction can try it.
                &[row, &SCHOOL, &a.id, person, kind, &r.director, &made, &(*kind == "guardian" || accepted.is_some())],
            )
            .await?;
            if let Some(accepted) = accepted {
                tx.execute(
                    "INSERT INTO public.activity_supervisor_replies (id, school_id, supervisor_id, round, accepted, recorded_by, at) \
                     VALUES ($1, $2, $3, 1, $4, $5, $6::text::timestamptz)",
                    &[reply_id, &SCHOOL, row, accepted, &r.director, &answered],
                )
                .await?;
            }
        }
        if a.day > 0 {
            invite(tx, r, a, &made).await?;
            supervisors_group(tx, r, a, &made).await?;
        }
        for kind in ["created", "published"] {
            tx.execute(
                "INSERT INTO public.activity_events (school_id, activity_id, kind, actor_id, at) VALUES ($1, $2, $3, $4, $5::text::timestamptz)",
                &[&SCHOOL, &a.id, &kind, &r.director, &made],
            )
            .await?;
        }
    }
    Ok(())
}

/// One 005 item per pupil with a guardian, as `db::activities::invite` sends them.
async fn invite(tx: &Transaction<'_>, r: &Rows, a: &Activity, made: &str) -> Result<()> {
    let day = ANCHOR + chrono::Duration::days(a.day);
    let body = format!(
        "دعوة: {}\nالمكان: {}\n{day} · 09:00 – 12:30\nيحضر: {}\nيرجى الردّ قبل {}.\n{}",
        a.name,
        a.place,
        a.bring,
        day - chrono::Duration::days(2),
        a.description
    );
    let students: Vec<Uuid> = a.students.iter().filter(|(_, guardian, _)| guardian.is_some()).map(|(s, _, _)| *s).collect();
    tx.batch_execute("DROP TABLE IF EXISTS activity_demo").await?;
    tx.execute(
        "CREATE TEMP TABLE activity_demo ON COMMIT DROP AS \
         SELECT md5('047:invite:' || $1::uuid::text || s)::uuid AS id, s AS student_id FROM unnest($2::uuid[]) AS s",
        &[&a.id, &students],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at) \
         SELECT id, $1, $2, 'office', 'مدرسة النور النموذجية', 'pupils', $3::text::timestamptz FROM activity_demo",
        &[&SCHOOL, &r.director, &made],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.inbox_drafts (id, school_id, owner_id, body, mode, group_ids, staff_ids, student_ids, \
             important, request_acknowledgement, item, published_notice_id) \
         SELECT md5('047:draft:' || $3::uuid::text)::uuid, $1, $2, $4, 'pupils', '{}', '{}', array_agg(student_id ORDER BY student_id), false, false, \
                jsonb_build_object('type', 'activity_invitation', 'urgent', false, 'event', 'activity_invitation', \
                    'category', 'school_notices', 'attendanceGuardiansOnly', false, 'teachersMaySend', false), \
                (array_agg(id ORDER BY student_id))[1] \
         FROM activity_demo HAVING count(*) > 0",
        &[&SCHOOL, &r.director, &a.id, &body],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, \
             request_acknowledgement, ack_epoch, actor_id, recorded_at) \
         SELECT md5('047:revision:' || id)::uuid, $1, id, 1, 'published', $3, false, false, 1, $2, $4::text::timestamptz FROM activity_demo",
        &[&SCHOOL, &r.director, &body, &made],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.inbox_child_items (id, school_id, notice_id, draft_id, student_id, item_type, urgent, event, category) \
         SELECT md5('047:item:' || id)::uuid, $1, id, md5('047:draft:' || $2::uuid::text)::uuid, student_id, 'activity_invitation', \
                false, 'activity_invitation', 'school_notices' FROM activity_demo",
        &[&SCHOOL, &a.id],
    )
    .await?;
    tx.execute(
        "WITH audience AS ( \
             SELECT d.id AS notice_id, d.student_id, l.id AS link_id, g.person_id FROM activity_demo d \
               JOIN public.guardian_links l ON l.school_id = $1 AND l.student_id = d.student_id AND l.verified_at IS NOT NULL \
                AND daterange(l.starts_on, l.ends_on) @> $2::date \
               JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id), \
         recipients AS ( \
             INSERT INTO public.inbox_recipients (id, school_id, notice_id, person_id, addressed_role) \
             SELECT md5('047:recipient:' || notice_id || person_id)::uuid, $1, notice_id, person_id, 'guardian' \
             FROM (SELECT DISTINCT notice_id, person_id FROM audience) a RETURNING id) \
         INSERT INTO public.inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id) \
         SELECT md5('047:path:' || notice_id || link_id)::uuid, $1, md5('047:recipient:' || notice_id || person_id)::uuid, student_id, link_id \
         FROM audience",
        &[&SCHOOL, &ANCHOR],
    )
    .await?;
    tx.execute(
        "UPDATE public.activity_students s SET notice_id = d.id FROM activity_demo d \
          WHERE s.school_id = $1 AND s.activity_id = $2 AND s.student_id = d.student_id",
        &[&SCHOOL, &a.id],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.activity_events (school_id, activity_id, kind, actor_id, at) VALUES ($1, $2, 'invited', $3, $4::text::timestamptz)",
        &[&SCHOOL, &a.id, &r.director, &made],
    )
    .await?;
    Ok(())
}

/// The 031 room `db::activities::create_group` makes; who is in it is read live from the supervisors.
async fn supervisors_group(tx: &Transaction<'_>, r: &Rows, a: &Activity, made: &str) -> Result<()> {
    let (conversation, segment) = a.group;
    tx.execute(
        "INSERT INTO public.conversations (id, school_id, kind, name, purpose, created_by_membership_id, moderator_membership_id, state, created_at, updated_at) \
         VALUES ($1, $2, 'group_room', $3, '', $4, $4, 'active', $5::text::timestamptz, $5::text::timestamptz)",
        &[&conversation, &SCHOOL, &format!("مشرفو: {}", a.name), &r.director, &made],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.conversation_segments (id, school_id, conversation_id, segment_kind, activity_id, starts_on, added_by_membership_id) \
         VALUES ($1, $2, $3, 'activity_supervisors', $4, $5::text::timestamptz::date, $6)",
        &[&segment, &SCHOOL, &conversation, &a.id, &made, &r.director],
    )
    .await?;
    Ok(())
}
