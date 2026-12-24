//! 046 data views (FR-031): what no other story leaves behind, so every view of a list has a row. A
//! session nobody teaches yet and a notice the office took back.

use chrono::Duration;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Rows, SCHOOL, ts};
use crate::Result;

/// A fixed id in this story's own range of the template.
fn id(n: u128) -> Uuid {
    Uuid::from_u128(0x0194_0000_0000_7000_8000_0000_0046_0000 | n)
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    // The last lesson of the anchor week's last teaching day, of someone other than the teacher persona.
    tx.execute(
        "UPDATE sessions SET teacher_id = NULL WHERE school_id = $1 AND id = ( \
             SELECT s.id FROM sessions s WHERE s.school_id = $1 AND s.session_date = $2 AND s.status = 'scheduled' \
                AND s.locked_at IS NULL AND s.source <> 'one_off' AND s.teacher_id IS DISTINCT FROM $3 \
                AND NOT EXISTS (SELECT FROM registers g WHERE g.school_id = s.school_id AND g.session_id = s.id) \
              ORDER BY s.start_time DESC, s.id LIMIT 1)",
        &[&SCHOOL, &(ANCHOR + Duration::days(4)), &r.teacher_persona],
    )
    .await?;

    let (sent, archived) = (ts(ANCHOR - Duration::days(20), "09:00:00"), ts(ANCHOR - Duration::days(12), "09:00:00"));
    tx.execute(
        "INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at) \
         SELECT $1, s.id, $2, 'office', coalesce(s.name_ar, s.name_latin), 'pupils', $4::text::timestamptz FROM schools s WHERE s.id = $3",
        &[&id(1), &r.director, &SCHOOL, &sent],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement, ack_epoch, actor_id, reason, recorded_at) \
         VALUES ($1, $3, $4, 1, 'published', $5, false, false, 1, $6, NULL, $7::text::timestamptz), \
                ($2, $3, $4, 2, 'archived', NULL, false, false, 1, $6, 'انتهى المعرض', $8::text::timestamptz)",
        &[&id(2), &id(3), &SCHOOL, &id(1), &"معرض الكتاب المدرسي\nيفتح المعرض في ساحة المدرسة يوم الخميس.", &r.director, &sent, &archived],
    )
    .await?;
    // To the family of the guardian persona, for each child.
    let guardian = r.guardian_persona.as_ref().expect("the guardian persona is built with the families").0;
    tx.execute(
        "INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role) VALUES ($1, $2, $3, $4, 'guardian')",
        &[&id(4), &SCHOOL, &id(1), &guardian],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id, group_id, class_label) \
         SELECT DISTINCT ON (l.student_id) app.uuid_v7(), $1, $2, l.student_id, l.id, gr.id, gr.label \
           FROM guardians g \
           JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL \
           JOIN group_enrolments e ON e.school_id = l.school_id AND e.student_id = l.student_id AND e.ends_on IS NULL \
           JOIN groups gr ON gr.school_id = e.school_id AND gr.id = e.group_id \
          WHERE g.school_id = $1 AND g.person_id = $3 ORDER BY l.student_id, gr.id",
        &[&SCHOOL, &id(4), &guardian],
    )
    .await?;
    Ok(())
}
