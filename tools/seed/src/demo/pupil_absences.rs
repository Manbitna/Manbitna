//! 059 (FR-015): announced absences in each state. Two pupils a day of the anchor week who are marked absent or
//! excused that day, so that whatever the day of the visit someone is announced, before and after the register;
//! the guardian persona's youngest child travelling all week, marked excused, and announced for three days of the next
//! week in a report that was changed; one report cancelled; one recorded by the office from a phone call.
//! Ids are derived from the pupil and the day (md5). Nothing is queued: no alert is written.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Rows, SCHOOL, ts};
use crate::Result;

/// The travelling child of the persona is marked excused in every register of the anchor week.
pub fn build(r: &mut Rows) {
    let Some(child) = r.guardian_persona.as_ref().and_then(|(_, c)| c.last().copied()) else { return };
    let week = ANCHOR..ANCHOR + chrono::Duration::days(7);
    let marks = r.attendance.registers.iter_mut().filter(|g| week.contains(&g.date)).flat_map(|g| &mut g.marks);
    marks.filter(|m| m.student == child).for_each(|m| m.mark = "excused");
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let (person, children) = r.guardian_persona.clone().ok_or("the demo has a guardian persona")?;
    let child = *children.last().ok_or("the guardian persona has children")?;
    let at = ts(ANCHOR - chrono::Duration::days(1), "18:20:00");
    tx.execute(
        "WITH days AS ( \
             SELECT r.register_date AS day, m.student_id, row_number() OVER (PARTITION BY r.register_date ORDER BY m.student_id) AS n \
               FROM (SELECT DISTINCT ON (m.student_id) m.* FROM public.attendance_marks m \
                       JOIN public.registers r ON r.school_id = m.school_id AND r.id = m.register_id \
                      WHERE m.school_id = $1 AND m.mark IN ('absent', 'excused') AND r.register_date BETWEEN $2::date AND $2::date + 6 \
                        AND NOT (m.student_id = ANY ($5)) \
                      ORDER BY m.student_id, r.register_date) m \
               JOIN public.registers r ON r.school_id = m.school_id AND r.id = m.register_id \
         ) \
         INSERT INTO public.pupil_absence_notices (id, school_id, notice_id, version, student_id, starts_on, ends_on, category, \
                channel, actor_id, created_at) \
         SELECT md5('059:' || d.student_id)::uuid, $1, md5('059:' || d.student_id)::uuid, 1, d.student_id, d.day, d.day + 1, \
                (ARRAY['illness', 'appointment', 'family'])[1 + (d.n % 3)::integer]::public.pupil_absence_category, \
                (CASE WHEN g.membership IS NULL THEN 'phone' WHEN d.n = 1 THEN 'app' ELSE 'web' END)::public.pupil_absence_channel, \
                coalesce(g.membership, $4), $3::text::timestamptz + d.n * interval '7 minutes' \
           FROM days d \
           LEFT JOIN LATERAL (SELECT m.id AS membership FROM public.guardian_links l \
                 JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                 JOIN public.memberships m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian' AND m.status = 'active' \
                WHERE l.school_id = $1 AND l.student_id = d.student_id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL \
                ORDER BY l.priority LIMIT 1) g ON d.n = 1 \
          WHERE d.n <= 2",
        &[&SCHOOL, &ANCHOR, &at, &r.administrator, &children],
    )
    .await?;

    let me: Uuid = tx
        .query_one("SELECT id FROM public.memberships WHERE school_id = $1 AND person_id = $2 AND role = 'guardian'", &[&SCHOOL, &person])
        .await?
        .get(0);
    // (report, version, days from the anchor: first and last, reason, cancelled, office reason, actor, hours after `at`)
    let day = |n: i64| ANCHOR + chrono::Duration::days(n);
    let rows: [(&str, i16, i64, i64, &str, bool, Option<&str>, &str, Uuid, i32); 6] = [
        ("week", 1, 0, 6, "travel", false, None, "app", me, 0),
        ("next", 1, 8, 9, "appointment", false, None, "app", me, 1),
        ("next", 2, 8, 10, "appointment", false, None, "app", me, 2),
        ("dropped", 1, 14, 14, "family", false, None, "web", me, 1),
        ("dropped", 2, 14, 14, "family", true, None, "web", me, 3),
        ("called", 1, -12, -11, "other", false, None, "phone", r.administrator, -290),
    ];
    for (key, version, first, last, category, cancelled, reason, channel, actor, hours) in rows {
        tx.execute(
            "INSERT INTO public.pupil_absence_notices (id, school_id, notice_id, version, student_id, starts_on, ends_on, category, \
                    cancelled, office_reason, channel, actor_id, created_at) \
             VALUES (md5('059:' || $2::text || CASE WHEN $3::smallint > 1 THEN ':v' || $3::smallint ELSE '' END)::uuid, $1, md5('059:' || $2::text)::uuid, $3, $4, $5, $6, \
                    $7::text::public.pupil_absence_category, $8, $9, $10::text::public.pupil_absence_channel, $11, \
                    $12::text::timestamptz + $13::integer * interval '1 hour')",
            &[&SCHOOL, &key, &version, &child, &day(first), &day(last + 1), &category, &cancelled, &reason, &channel, &actor, &at, &hours],
        )
        .await?;
    }
    Ok(())
}
