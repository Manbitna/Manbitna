, followup_notice AS (
    SELECT n.school_id, n.id, n.audience_kind, ctx.actor_role, ctx.school_day, r.sequence, r.ack_epoch,
           r.request_acknowledgement, r.kind = 'archived' AS archived
    FROM context ctx JOIN inbox_notices n ON n.school_id = ctx.school_id AND n.id = $1
    CROSS JOIN LATERAL (
        SELECT revision.* FROM inbox_notice_revisions revision
        WHERE revision.school_id = n.school_id AND revision.notice_id = n.id
        ORDER BY sequence DESC LIMIT 1
    ) r
    WHERE ctx.actor_role IN ('director', 'administrator')
       OR (ctx.actor_role = 'teacher' AND n.author_id = ctx.membership_id AND (EXISTS (
           SELECT FROM inbox_drafts d JOIN publishable_groups g ON g.id = ANY (d.group_ids)
           WHERE d.school_id = n.school_id AND d.published_notice_id = n.id
       ) OR EXISTS (SELECT FROM teacher_pupil_notices t WHERE t.notice_id = n.id AND t.some_in_reach)))
),
followup_recipients AS (
    SELECT r.id, r.school_id, r.person_id, r.addressed_role, n.school_day, reach.pupils,
           coalesce((SELECT rec.event_kind FROM inbox_recipient_receipts rec
              WHERE rec.school_id = r.school_id AND rec.recipient_id = r.id AND rec.ack_epoch = n.ack_epoch
              ORDER BY (rec.event_kind = 'acknowledged') DESC LIMIT 1), 'not_opened') AS state
    FROM followup_notice n JOIN inbox_recipients r ON r.school_id = n.school_id AND r.notice_id = n.id
    CROSS JOIN LATERAL (
        -- The live paths within the viewer's reach, and the pupils they go through (FR-019).
        SELECT count(*) AS paths, array_remove(array_agg(DISTINCT p.student_id), NULL) AS pupils
        FROM inbox_live_paths p WHERE p.school_id = r.school_id AND p.recipient_id = r.id
          AND (n.actor_role <> 'teacher' OR EXISTS (SELECT FROM publishable_groups g WHERE g.id = p.group_id)
               OR (n.audience_kind = 'pupils' AND EXISTS (SELECT FROM pupil_reach pr WHERE pr.id = p.student_id)))
    ) reach
    WHERE reach.paths > 0
)
