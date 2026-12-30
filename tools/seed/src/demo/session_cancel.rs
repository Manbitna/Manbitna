//! 038 cancelling a session (FR-063): أمينة cancelled a lesson of the coming days, so the
//! direction has a card to open and the families have their notice; and the extra session she cancelled
//! (039) has its row here too, already opened by the director. Nothing is queued: a seed never pushes.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Rows, SCHOOL, people, ts};
use crate::Result;

/// A fixed id in this story's own range of the template.
fn id(n: u128) -> Uuid {
    Uuid::from_u128(0x0194_0000_0000_7000_8000_0000_0038_5000 | n)
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let amina = &r.staff[people::TEACHER_1];
    let by: Uuid =
        tx.query_one("SELECT id FROM memberships WHERE school_id = $1 AND person_id = $2 AND role = 'teacher'", &[&SCHOOL, &amina.person]).await?.get(0);
    let at = ts(ANCHOR, "08:20:00");
    let lesson = tx
        .query_one(
            "SELECT s.id, g.label, s.session_date, to_char(s.start_time, 'HH24:MI'), to_char(s.end_time, 'HH24:MI') \
               FROM sessions s JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
              WHERE s.school_id = $1 AND s.teacher_id = $2 AND s.status = 'scheduled' AND s.source <> 'one_off' \
                AND s.session_date > $3::date + 3 AND s.locked_at IS NULL \
              ORDER BY s.session_date, s.start_time, s.id LIMIT 1",
            &[&SCHOOL, &amina.id, &ANCHOR],
        )
        .await?;
    let session: Uuid = lesson.get(0);
    let (group, start, end): (String, String, String) = (lesson.get(1), lesson.get(3), lesson.get(4));
    let date = written(lesson.get(2));
    let extra: Uuid = tx
        .query_one(
            "SELECT s.id FROM sessions s JOIN extra_sessions x ON x.school_id = s.school_id AND x.session_id = s.id \
              WHERE s.school_id = $1 AND s.status = 'cancelled' AND x.added_by = $2 ORDER BY s.session_date LIMIT 1",
            &[&SCHOOL, &by],
        )
        .await?
        .get(0);

    tx.execute(
        "UPDATE sessions SET status = 'cancelled', cancel_reason = 'teacher', cancel_note = 'ظرف في المدرسة', updated_at = $3::text::timestamptz \
          WHERE school_id = $1 AND id = $2",
        &[&SCHOOL, &session, &at],
    )
    .await?;
    tx.execute(
        "INSERT INTO session_cancellations (id, school_id, session_id, kind, reason_code, actor, channel, notify_families, created_at) \
         VALUES ($1, $3, $4, 'cancelled', 'school_circumstance', $6, 'web', true, $7::text::timestamptz), \
                ($2, $3, $5, 'cancelled', 'teacher_absence', $6, 'web', true, $7::text::timestamptz - interval '7 days')",
        &[&id(1), &id(2), &SCHOOL, &session, &extra, &by, &at],
    )
    .await?;
    tx.execute(
        "INSERT INTO session_cancellation_seen (school_id, cancellation_id, membership_id, seen_at) \
         VALUES ($1, $2, $3, $4::text::timestamptz - interval '6 days')",
        &[&SCHOOL, &id(2), &r.director, &at],
    )
    .await?;

    // The families' notice, as the queue consumer writes it, without its alert intent.
    let body = format!("أُلغيت حصة «{group}»\nأُلغيت حصة يوم {date} من {start} إلى {end}.\nتجد بقية الحصص في جدول الأسبوع.");
    tx.execute(
        "INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at) \
         SELECT $1, s.id, $2, 'office', coalesce(s.name_ar, s.name_latin), 'pupils', $4::text::timestamptz FROM schools s WHERE s.id = $3",
        &[&id(3), &by, &SCHOOL, &at],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement, ack_epoch, actor_id, recorded_at) \
         VALUES ($1, $2, $3, 1, 'published', $4, false, false, 1, $5, $6::text::timestamptz)",
        &[&id(4), &SCHOOL, &id(3), &body, &by, &at],
    )
    .await?;
    tx.execute(
        "WITH audience AS ( \
             SELECT DISTINCT g.person_id, l.student_id, l.id AS link_id, s.group_id, gr.label \
               FROM sessions s \
               JOIN groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id \
               JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id \
                AND daterange(e.starts_on, e.ends_on) @> s.session_date \
               JOIN guardian_links l ON l.school_id = e.school_id AND l.student_id = e.student_id AND l.verified_at IS NOT NULL \
                AND daterange(l.starts_on, l.ends_on) @> s.session_date \
               JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
              WHERE s.school_id = $1 AND s.id = $2), \
         recipients AS ( \
             INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role) \
             SELECT app.uuid_v7(), $1, $3, a.person_id, 'guardian' FROM (SELECT DISTINCT person_id FROM audience) a \
             RETURNING id, person_id) \
         INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id, group_id, class_label) \
         SELECT app.uuid_v7(), $1, r.id, a.student_id, a.link_id, a.group_id, a.label FROM recipients r JOIN audience a ON a.person_id = r.person_id",
        &[&SCHOOL, &session, &id(3)],
    )
    .await?;
    tx.execute("INSERT INTO session_cancellation_notices (school_id, cancellation_id, notice_id) VALUES ($1, $2, $3)", &[&SCHOOL, &id(1), &id(3)]).await?;
    Ok(())
}

/// A session day as the school's notices write it (009 FR-036): «الأربعاء 16 ديسمبر 2026».
fn written(day: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    const DAYS: [&str; 7] = ["الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد"];
    const MONTHS: [&str; 12] = ["جانفي", "فيفري", "مارس", "أفريل", "ماي", "جوان", "جويلية", "أوت", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
    format!("{} {} {} {}", DAYS[day.weekday().num_days_from_monday() as usize], day.day(), MONTHS[day.month0() as usize], day.year())
}
