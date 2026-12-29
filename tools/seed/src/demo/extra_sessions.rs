//! Feature 039, the exceptional extra session, in the template (FR-042): the five default types with one
//! renamed, and two extra sessions of the anchor week, one before and one after it, each with its history and the families' notices.
//!
//! - أمينة بوزيد (the teacher persona) added a make-up session for «الأولى أ» on Wednesday afternoon from
//!   the Android app, with a reason and a note; the direction has not seen it yet, so the office home
//!   shows its «يحتاج انتباهك» card.
//! - نبيلة حداد (the director) added a revision session for «الثالثة أ» on Thursday with نادية حمدي and no
//!   room, typed with the renamed type.
//! - أمينة added a session for «الثانية أ» on Monday afternoon and cancelled it («مرض»): the cancelled
//!   style, and the cancel follow-up sent to the same guardians.
//!
//! The rows go through the same tables as the product: a published 003 `add` change per session (under the
//! template's changes publication), the `sessions` row, the `extra_sessions` row, the history, and 005
//! notices with their recipients and paths. No alert intent is written (a seed never pushes), and the
//! outbox rows the 0089 triggers write while seeding are marked processed. Ids are a fixed range of their
//! own, so the ids of the other modules do not move.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{Rows, SCHOOL, day, people};
use crate::Result;

/// A fixed id in 039's own range of the template.
fn id(n: u128) -> Uuid {
    Uuid::from_u128(0x0194_0000_0000_7000_8000_0000_0039_0000 | n)
}

struct Extra {
    session: Uuid,
    change: Uuid,
    group: usize,
    date: chrono::NaiveDate,
    start: &'static str,
    end: &'static str,
    /// Staff index in `Rows::staff`.
    teacher: usize,
    room: Option<usize>,
    type_key: &'static str,
    note: Option<&'static str>,
    reason: &'static str,
    by_teacher: bool,
    channel: &'static str,
    cancel: Option<&'static str>,
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    // The renamed default (FR-005a): the school's own words for «مراجعة إضافية».
    tx.execute(
        "UPDATE public.extra_session_types SET label = 'مراجعة قبل الامتحان' WHERE school_id = $1 AND default_key = 'revision'",
        &[&SCHOOL],
    )
    .await?;
    let nadia = r
        .staff
        .iter()
        .position(|s| r.persons.iter().any(|p| p.id == s.person && p.name_ar == "نادية حمدي"))
        .ok_or("the template has no نادية حمدي")?;
    let amina = people::TEACHER_1;
    let amina_staff = &r.staff[amina];
    let amina_membership = r
        .memberships
        .iter()
        .find(|m| m.person == amina_staff.person && m.role == "teacher")
        .map(|m| m.id)
        .ok_or("the teacher persona has no membership")?;

    let sessions = [
        Extra {
            session: id(1),
            change: id(2),
            group: 0,
            date: day(2026, 12, 2),
            start: "13:30",
            end: "14:30",
            teacher: amina,
            room: Some(1),
            type_key: "makeup",
            note: Some("أحضروا كرّاسة الإملاء."),
            reason: "تعويض حصة الأحد التي فاتت بسبب اجتماع المعلّمين.",
            by_teacher: true,
            channel: "android",
            cancel: None,
        },
        Extra {
            session: id(3),
            change: id(4),
            group: 4,
            date: day(2026, 12, 3),
            start: "16:00",
            end: "17:00",
            teacher: nadia,
            room: None,
            type_key: "revision",
            note: None,
            reason: "",
            by_teacher: false,
            channel: "web",
            cancel: None,
        },
        // The week before the anchor week: a visitor on its first days still has a past one (046 FR-031).
        Extra {
            session: id(5),
            change: id(6),
            group: 2,
            date: day(2026, 11, 26),
            start: "16:00",
            end: "17:00",
            teacher: amina,
            room: Some(1),
            type_key: "other",
            note: None,
            reason: "",
            by_teacher: true,
            channel: "web",
            cancel: Some("مرض"),
        },
        // The first day after the anchor week: a visitor on its Friday or Saturday still has one to come (046 FR-031).
        Extra {
            session: id(7),
            change: id(8),
            group: 0,
            date: day(2026, 12, 6),
            start: "18:00",
            end: "19:00",
            teacher: amina,
            room: Some(1),
            type_key: "revision",
            note: None,
            reason: "",
            by_teacher: false,
            channel: "web",
            cancel: None,
        },
    ];

    for (i, x) in sessions.iter().enumerate() {
        let group = r.groups[x.group].id;
        let teacher = r.staff[x.teacher].id;
        let room = x.room.map(|k| r.rooms[k].0);
        let by = if x.by_teacher { amina_membership } else { r.director };
        let role = if x.by_teacher { "teacher" } else { "office" };
        let type_id: Uuid = tx
            .query_one("SELECT id FROM public.extra_session_types WHERE school_id = $1 AND default_key = $2::text::extra_session_type_default", &[&SCHOOL, &x.type_key])
            .await?
            .get(0);
        tx.execute(
            "INSERT INTO public.session_changes (id, school_id, kind, after, reason, status, publication_id, created_by, created_at) \
             VALUES ($1, $2, 'add', jsonb_build_object( \
                        'group_id', $3::uuid::text, 'session_date', $4::date::text, 'start_time', $5::text, 'end_time', $6::text, \
                        'teacher_id', $7::uuid::text, 'room_id', $8::uuid::text, \
                        'extra', jsonb_build_object('type_id', $9::uuid::text, 'note', $10::text, 'channel', $11::text, 'role', $12::text)), \
                     $13, 'draft', NULL, $14, ($4::date - 3)::timestamptz)",
            &[&x.change, &SCHOOL, &group, &x.date, &x.start, &x.end, &teacher, &room, &type_id, &x.note, &x.channel, &role, &x.reason, &by],
        )
        .await?;
        tx.execute(
            "UPDATE public.session_changes SET status = 'published', publication_id = $2 WHERE id = $1",
            &[&x.change, &r.changes_publication],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source, status) \
             VALUES ($1, $2, $3, $4, $5::text::time, $6::text::time, $7, $8, 'one_off', 'scheduled')",
            &[&x.session, &SCHOOL, &group, &x.date, &x.start, &x.end, &teacher, &room],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.extra_sessions (school_id, session_id, type_id, note, add_change_id, added_by, added_by_role, channel, \
                                                review_reset_at, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::extra_session_channel, ($9::date - 3)::timestamptz, ($9::date - 3)::timestamptz, ($9::date - 3)::timestamptz)",
            &[&SCHOOL, &x.session, &type_id, &x.note, &x.change, &by, &role, &x.channel, &x.date],
        )
        .await?;
        let reason = Some(x.reason).filter(|r| !r.is_empty());
        tx.execute(
            "INSERT INTO public.extra_session_events (id, school_id, session_id, kind, actor, channel, reason, change_id, at) \
             VALUES ($1, $2, $3, 'added', $4, $5::text::extra_session_channel, $6, $7, ($8::date - 3)::timestamptz)",
            &[&id(100 + i as u128), &SCHOOL, &x.session, &by, &x.channel, &reason, &x.change, &x.date],
        )
        .await?;
        notice(tx, x, id(200 + 10 * i as u128), "first", by).await?;
        if let Some(why) = x.cancel {
            tx.execute(
                "UPDATE public.sessions SET status = 'cancelled', cancel_reason = 'teacher', cancel_note = $2 WHERE id = $1",
                &[&x.session, &why],
            )
            .await?;
            tx.execute(
                "INSERT INTO public.extra_session_events (id, school_id, session_id, kind, actor, channel, reason, at) \
                 VALUES ($1, $2, $3, 'cancelled', $4, 'web', $5, ($6::date - 1)::timestamptz)",
                &[&id(150 + i as u128), &SCHOOL, &x.session, &by, &why, &x.date],
            )
            .await?;
            notice(tx, x, id(205 + 10 * i as u128), "cancel", by).await?;
        }
    }
    // The direction has seen the session it added and the cancelled one; أمينة's Wednesday session is new.
    tx.execute(
        "INSERT INTO public.extra_session_seen (school_id, session_id, membership_id, seen_at) \
         SELECT $1, s, $2, now() FROM unnest($3::uuid[]) AS s",
        &[&SCHOOL, &r.director, &vec![id(5)]],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.extra_session_events (id, school_id, session_id, kind, actor, channel) VALUES ($1, $2, $3, 'seen', $4, 'web')",
        &[&id(190), &SCHOOL, &id(5), &r.director],
    )
    .await?;
    // A seed never pushes: the announcements the triggers wrote are already handled here.
    tx.execute(
        "UPDATE public.attendance_outbox SET processed_at = now() WHERE school_id = $1 AND kind = 'extra_session.notify' AND processed_at IS NULL",
        &[&SCHOOL],
    )
    .await?;
    Ok(())
}

/// One families' notice of the session (first or cancel), to the guardians of the group's pupils on its
/// date, from the person who added it; linked in `extra_session_notices`. No alert intent.
async fn notice(tx: &Transaction<'_>, x: &Extra, notice: Uuid, kind: &str, author: Uuid) -> Result<()> {
    let time = format!("{}–{}", x.start, x.end);
    let body = if kind == "first" {
        let note = x.note.map(|n| format!("\nملاحظة للطلاب: {n}")).unwrap_or_default();
        format!("حصة إضافية للمجموعة\nتُعقد حصة إضافية يوم {} ({time}).{note}\nتظهر الحصة في جدول الأسبوع.", x.date)
    } else {
        format!("أُلغيت الحصة الإضافية\nأُلغيت الحصة الإضافية المقرّرة يوم {} ({time}).", x.date)
    };
    tx.execute(
        "INSERT INTO public.inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at) \
         SELECT $1, s.id, $2, 'office', coalesce(s.name_ar, s.name_latin), 'pupils', ($3::date - (CASE WHEN $5 = 'first' THEN 21 ELSE 20 END))::timestamptz FROM public.schools s WHERE s.id = $4",
        &[&notice, &author, &x.date, &SCHOOL, &kind],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement, ack_epoch, actor_id, recorded_at) \
         VALUES (app.uuid_v7(), $1, $2, 1, 'published', $3, false, false, 1, $4, ($5::date - 20)::timestamptz)",
        &[&SCHOOL, &notice, &body, &author, &x.date],
    )
    .await?;
    tx.execute(
        "WITH audience AS ( \
             SELECT DISTINCT g.person_id, l.student_id, l.id AS link_id, s.group_id, gr.label \
               FROM public.sessions s \
               JOIN public.groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id \
               JOIN public.group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id \
                AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on) \
               JOIN public.guardian_links l ON l.school_id = e.school_id AND l.student_id = e.student_id AND l.verified_at IS NOT NULL \
                AND daterange(l.starts_on, l.ends_on) @> s.session_date \
               JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
              WHERE s.school_id = $1 AND s.id = $2), \
         recipients AS ( \
             INSERT INTO public.inbox_recipients (id, school_id, notice_id, person_id, addressed_role) \
             SELECT app.uuid_v7(), $1, $3, a.person_id, 'guardian' FROM (SELECT DISTINCT person_id FROM audience) a \
             RETURNING id, person_id) \
         INSERT INTO public.inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id, group_id, class_label) \
         SELECT app.uuid_v7(), $1, r.id, a.student_id, a.link_id, a.group_id, a.label FROM recipients r JOIN audience a ON a.person_id = r.person_id",
        &[&SCHOOL, &x.session, &notice],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.extra_session_notices (school_id, session_id, kind, event_id, notice_id) \
         VALUES ($1, $2, $3::text::extra_session_notice_kind, $4, $4)",
        &[&SCHOOL, &x.session, &kind, &notice],
    )
    .await?;
    let event = if kind == "first" { "notice_sent" } else { "cancel_notice_sent" };
    tx.execute(
        "INSERT INTO public.extra_session_events (id, school_id, session_id, kind, channel, at) \
         VALUES (app.uuid_v7(), $1, $2, $3::text::extra_session_event_kind, 'system', ($4::date - 20)::timestamptz)",
        &[&SCHOOL, &x.session, &event, &x.date],
    )
    .await?;
    Ok(())
}
