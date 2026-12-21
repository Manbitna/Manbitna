//! 038 guardian presence requests in the demo template (FR-040): a group request from the cancelled
//! session with mixed answers, an escalated urgent request, a non-urgent meeting with three slots for the
//! guardian persona's first child and a closed past request. Each request is a 005 child-specific item
//! (one notice per pupil). Already delivered: no alert intent is written and the escalation's staff alert
//! has a finished dispatch, so nothing is queued.
//! Ids are derived from the pupil (md5), so the story is the same on every write.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Rows, SCHOOL, ts};

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> crate::Result<()> {
    let children: Vec<Uuid> = r.guardian_persona.as_ref().map(|(_, c)| c.clone()).unwrap_or_default();
    let anchor = ts(ANCHOR, "09:05:00");
    // Who is asked, and how each request goes.
    tx.batch_execute("DROP TABLE IF EXISTS presence_demo").await?;
    tx.execute(
        "CREATE TEMP TABLE presence_demo ON COMMIT DROP AS
         WITH cancelled AS (
             SELECT s.id, s.group_id, s.session_date FROM sessions s
             WHERE s.school_id = $1 AND s.status = 'cancelled' ORDER BY s.session_date DESC, s.start_time LIMIT 1
         ), grp AS (
             SELECT st.id AS student_id, row_number() OVER (ORDER BY st.id) AS n
             FROM cancelled c
             JOIN group_enrolments e ON e.school_id = $1 AND e.group_id = c.group_id
                  AND daterange(e.starts_on, e.ends_on) @> c.session_date
             JOIN students st ON st.school_id = $1 AND st.id = e.student_id AND st.status = 'enrolled'
                  AND NOT st.adult_learner AND st.date_of_birth > c.session_date - interval '18 years'
         ), others AS (
             SELECT st.id AS student_id, row_number() OVER (ORDER BY st.id) AS n
             FROM students st
             WHERE st.school_id = $1 AND st.status = 'enrolled' AND NOT (st.id = ANY ($2))
               AND st.id NOT IN (SELECT student_id FROM grp)
               AND EXISTS (SELECT FROM guardian_links l WHERE l.school_id = $1 AND l.student_id = st.id
                             AND l.verified_at IS NOT NULL AND l.receives_attendance)
         )
         SELECT md5('038:group:' || student_id)::uuid AS id, student_id, 'group'::text AS kind, n,
                (SELECT id FROM cancelled) AS session_id, $3::text::timestamptz AS sent_at
         FROM grp WHERE n <= 18
         UNION ALL
         SELECT md5('038:escalated:' || student_id)::uuid, student_id, 'escalated', 1, NULL,
                $3::text::timestamptz + interval '15 minutes' FROM others WHERE n = 1
         UNION ALL
         SELECT md5('038:past:' || student_id)::uuid, student_id, 'past', 1, NULL,
                $3::text::timestamptz - interval '7 days' FROM others WHERE n = 2
         UNION ALL
         SELECT md5('038:meeting:' || c.s)::uuid, c.s, 'meeting', 1, NULL,
                $3::text::timestamptz - interval '1 hour'
         FROM unnest($2::uuid[]) WITH ORDINALITY AS c(s, o) WHERE c.o = 1",
        &[&SCHOOL, &children, &anchor],
    )
    .await?;

    // The 005 items: one draft per kind, one notice per pupil, its revision, item, recipients and paths.
    tx.execute(
        "INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, published_at)
         SELECT id, $1, $2, 'office', 'مدرسة النور النموذجية', 'pupils', sent_at FROM presence_demo",
        &[&SCHOOL, &r.director],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_drafts (id, school_id, owner_id, body, mode, group_ids, staff_ids, student_ids,
             important, request_acknowledgement, item, published_notice_id)
         SELECT md5('038:draft:' || kind)::uuid, $1, $2, CASE kind WHEN 'meeting' THEN 'متابعة الحفظ' ELSE 'طلب حضور عاجل' END,
                'pupils', '{}', '{}', array_agg(student_id ORDER BY student_id), false, false,
                jsonb_build_object('type', 'presence_request', 'urgent', kind <> 'meeting',
                    'event', CASE kind WHEN 'meeting' THEN 'request_sent' ELSE 'urgent_request_sent' END,
                    'category', CASE kind WHEN 'meeting' THEN 'school_notices' ELSE 'urgent_presence_requests' END,
                    'attendanceGuardiansOnly', kind <> 'meeting', 'teachersMaySend', false),
                (array_agg(id ORDER BY student_id))[1]
         FROM presence_demo GROUP BY kind",
        &[&SCHOOL, &r.director],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important,
             request_acknowledgement, ack_epoch, actor_id, recorded_at)
         SELECT md5('038:revision:' || id)::uuid, $1, id, 1, 'published',
                CASE kind WHEN 'meeting' THEN 'متابعة الحفظ' ELSE 'طلب حضور عاجل' END, false, false, 1, $2, sent_at
         FROM presence_demo",
        &[&SCHOOL, &r.director],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_child_items (id, school_id, notice_id, draft_id, student_id, item_type, urgent, event, category,
             closed_at, closed_by)
         SELECT md5('038:item:' || id)::uuid, $1, id, md5('038:draft:' || kind)::uuid, student_id, 'presence_request',
                kind <> 'meeting', CASE kind WHEN 'meeting' THEN 'request_sent' ELSE 'urgent_request_sent' END,
                CASE kind WHEN 'meeting' THEN 'school_notices' ELSE 'urgent_presence_requests' END,
                CASE WHEN kind = 'past' OR (kind = 'group' AND n % 5 = 0) THEN sent_at + interval '40 minutes' END,
                CASE WHEN kind = 'past' OR (kind = 'group' AND n % 5 = 0) THEN $2::uuid END
         FROM presence_demo",
        &[&SCHOOL, &r.administrator],
    )
    .await?;
    // FR-006: urgent asks the attendance guardians, the meeting the first-priority one.
    tx.execute(
        "CREATE TEMP TABLE presence_demo_guardians ON COMMIT DROP AS
         SELECT d.id AS request_id, l.id AS link_id, l.guardian_id, g.person_id, d.student_id,
                row_number() OVER (PARTITION BY d.id ORDER BY l.priority, l.id) AS k,
                (SELECT m.id FROM memberships m WHERE m.school_id = $1 AND m.person_id = g.person_id
                   AND m.role = 'guardian' AND m.status = 'active' LIMIT 1) AS membership
         FROM presence_demo d
         JOIN guardian_links l ON l.school_id = $1 AND l.student_id = d.student_id AND l.verified_at IS NOT NULL
              AND l.starts_on <= d.sent_at::date AND (l.ends_on IS NULL OR d.sent_at::date < l.ends_on)
              AND (d.kind = 'meeting' OR l.receives_attendance)
         JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id",
        &[&SCHOOL],
    )
    .await?;
    tx.batch_execute("DELETE FROM presence_demo_guardians g USING presence_demo d WHERE d.id = g.request_id AND d.kind = 'meeting' AND g.k > 1")
        .await?;
    tx.execute(
        "INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role)
         SELECT DISTINCT ON (request_id, person_id) md5('038:recipient:' || request_id || person_id)::uuid, $1, request_id, person_id, 'guardian'
         FROM presence_demo_guardians ORDER BY request_id, person_id",
        &[&SCHOOL],
    )
    .await?;
    tx.execute(
        "INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, student_id, guardian_link_id)
         SELECT md5('038:path:' || link_id || request_id)::uuid, $1, md5('038:recipient:' || request_id || person_id)::uuid,
                student_id, link_id
         FROM presence_demo_guardians",
        &[&SCHOOL],
    )
    .await?;

    // The 038 rows. Nothing is due for escalation in the template (a copy would alert at once).
    tx.execute(
        "INSERT INTO presence_request_groups (id, school_id, session_id, waiting_place, excluded, created_by, created_at)
         SELECT md5('038:group:' || session_id)::uuid, $1, session_id, NULL, '[]', $2, min(sent_at)
         FROM presence_demo WHERE kind = 'group' AND session_id IS NOT NULL GROUP BY session_id",
        &[&SCHOOL, &r.director],
    )
    .await?;
    tx.execute(
        "INSERT INTO presence_requests (id, school_id, student_id, urgent, reason, subject, message, slot_policy, reply_by,
             group_id, sent_by, sent_at, state, escalation_level)
         SELECT id, $1, student_id, kind <> 'meeting',
                CASE kind WHEN 'group' THEN 'teacher_absent' WHEN 'escalated' THEN 'medical_emergency'
                          WHEN 'past' THEN 'programme_finished' END,
                CASE kind WHEN 'meeting' THEN 'متابعة الحفظ' END,
                CASE kind WHEN 'meeting' THEN 'نودّ لقاءكم للحديث عن تقدّم الحفظ هذا الشهر.' END,
                CASE kind WHEN 'meeting' THEN 'slots_or_propose' END,
                CASE kind WHEN 'meeting' THEN (sent_at + interval '2 days')::date END,
                CASE kind WHEN 'group' THEN md5('038:group:' || session_id)::uuid END,
                $2, sent_at,
                CASE WHEN kind = 'past' OR (kind = 'group' AND n % 5 = 0) THEN 'handed_over' ELSE 'open' END,
                CASE kind WHEN 'escalated' THEN 1 ELSE 0 END
         FROM presence_demo",
        &[&SCHOOL, &r.director],
    )
    .await?;
    tx.execute(
        "INSERT INTO presence_request_slots (id, school_id, request_id, starts_at, duration_min)
         SELECT md5('038:slot:' || d.id || s.k)::uuid, $1, d.id, d.sent_at + make_interval(days => s.k) + interval '5 hours', 20
         FROM presence_demo d CROSS JOIN generate_series(1, 3) AS s(k) WHERE d.kind = 'meeting'",
        &[&SCHOOL],
    )
    .await?;
    // Mixed answers in the group (FR-021): on the way, someone else, call me, none; the past one came.
    tx.execute(
        "INSERT INTO presence_answers (id, school_id, request_id, guardian_id, kind, eta_min, other_name, other_relationship,
             source, answered_by, created_at)
         SELECT md5('038:answer:' || g.request_id || g.guardian_id)::uuid, $1, g.request_id, g.guardian_id,
                CASE WHEN d.kind = 'past' OR d.n % 4 IN (0, 1) THEN 'coming' WHEN d.n % 4 = 2 THEN 'someone_else' ELSE 'call_me' END,
                CASE WHEN d.kind = 'past' OR d.n % 4 IN (0, 1) THEN 30 WHEN d.n % 4 = 2 THEN 15 END,
                CASE WHEN d.kind = 'group' AND d.n % 4 = 2 THEN 'يوسف بلقاسم' END,
                CASE WHEN d.kind = 'group' AND d.n % 4 = 2 THEN 'العم' END,
                'app', g.membership, d.sent_at + interval '4 minutes'
         FROM presence_demo_guardians g JOIN presence_demo d ON d.id = g.request_id
         WHERE g.k = 1 AND g.membership IS NOT NULL AND (d.kind = 'past' OR (d.kind = 'group' AND d.n % 4 <> 3))",
        &[&SCHOOL],
    )
    .await?;
    tx.execute(
        "INSERT INTO presence_handovers (id, school_id, request_id, collector_kind, guardian_id, recorded_by, recorded_at)
         SELECT md5('038:handover:' || d.id)::uuid, $1, d.id, 'guardian',
                (SELECT g.guardian_id FROM presence_demo_guardians g WHERE g.request_id = d.id ORDER BY g.k LIMIT 1),
                $2, d.sent_at + interval '40 minutes'
         FROM presence_demo d WHERE (d.kind = 'past' OR (d.kind = 'group' AND d.n % 5 = 0))
           AND EXISTS (SELECT FROM presence_demo_guardians g WHERE g.request_id = d.id)",
        &[&SCHOOL, &r.administrator],
    )
    .await?;
    tx.execute(
        "INSERT INTO presence_request_events (id, school_id, request_id, kind, actor_id, at, level, data)
         SELECT md5('038:event:sent:' || id)::uuid, $1::uuid, id, 'sent', $2::uuid, sent_at, NULL::smallint, '{}'::jsonb FROM presence_demo
         UNION ALL
         SELECT md5('038:event:answered:' || a.id)::uuid, $1::uuid, a.request_id, 'answered', a.answered_by, a.created_at, NULL,
                jsonb_build_object('answer', a.id, 'kind', a.kind)
         FROM presence_answers a JOIN presence_demo d ON d.id = a.request_id
         UNION ALL
         SELECT md5('038:event:escalated:' || id)::uuid, $1::uuid, id, 'escalated', NULL, sent_at + interval '10 minutes', 1,
                jsonb_build_object('target', $3::uuid, 'callMe', false)
         FROM presence_demo WHERE kind = 'escalated'
         UNION ALL
         SELECT md5('038:event:handed_over:' || h.request_id)::uuid, $1::uuid, h.request_id, 'handed_over', h.recorded_by, h.recorded_at,
                NULL, '{}'::jsonb
         FROM presence_handovers h JOIN presence_demo d ON d.id = h.request_id
         UNION ALL
         SELECT md5('038:event:printed:' || id)::uuid, $1::uuid, id, 'printed', $3::uuid, sent_at + interval '20 minutes', NULL, '{}'::jsonb
         FROM presence_demo WHERE kind = 'group' AND n = 1",
        &[&SCHOOL, &r.director, &r.administrator],
    )
    .await?;
    // The escalation's staff push (foundation carrier), already delivered: one finished dispatch, so a copy
    // never sends it again.
    tx.execute(
        "INSERT INTO staff_alerts (id, school_id, membership_id, event, category, route, target_id, actor_id, created_at)
         SELECT md5('038:alert:' || id)::uuid, $1, $2, 'urgent_request_escalated', 'urgent_presence_requests',
                'presence_request', id, NULL, sent_at + interval '10 minutes'
         FROM presence_demo WHERE kind = 'escalated'",
        &[&SCHOOL, &r.administrator],
    )
    .await?;
    tx.execute(
        "INSERT INTO staff_alert_dispatches (id, school_id, alert_id, state, finished_at, outcome)
         SELECT md5('038:alert-dispatch:' || id)::uuid, $1, md5('038:alert:' || id)::uuid, 'skipped',
                sent_at + interval '10 minutes', 'no_destination'
         FROM presence_demo WHERE kind = 'escalated'",
        &[&SCHOOL],
    )
    .await?;
    Ok(())
}
