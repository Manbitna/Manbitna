, authorized_paths AS (
    SELECT p.notice_id, p.recipient_id, p.class_label, p.student_id
    FROM context ctx JOIN inbox_live_paths p ON p.school_id = ctx.school_id
      AND p.person_id = ctx.person_id AND p.addressed_role::text = ctx.actor_role
    WHERE p.staff_membership_id IS NULL OR p.staff_membership_id = ctx.membership_id
),
authorized_recipients AS (
    SELECT notice_id, recipient_id, array_remove(array_agg(DISTINCT class_label ORDER BY class_label), NULL) AS labels,
           array_remove(array_agg(DISTINCT student_id), NULL) AS children
    FROM authorized_paths GROUP BY notice_id, recipient_id
),
candidates AS (
    SELECT n.*, ctx.school_day,
           coalesce(a.labels, '{}') AS recipient_labels, coalesce(a.children, '{}') AS children,
           a.notice_id IS NOT NULL AS is_recipient, a.recipient_id,
           (ctx.actor_role IN ('director', 'administrator')
             OR (ctx.actor_role = 'teacher' AND n.author_id = ctx.membership_id AND (EXISTS (
                 SELECT FROM inbox_drafts d JOIN publishable_groups g ON g.id = ANY (d.group_ids)
                 WHERE d.school_id = n.school_id AND d.published_notice_id = n.id
             ) OR EXISTS (SELECT FROM teacher_pupil_notices t WHERE t.notice_id = n.id AND t.some_in_reach)))) AS is_sender,
           (n.author_id IS NOT NULL AND (
              ctx.actor_role IN ('director', 'administrator')
              OR (ctx.actor_role = 'teacher' AND n.author_id = ctx.membership_id
                  AND coalesce((SELECT settings.sender_corrections FROM inbox_settings settings
                               WHERE settings.school_id = n.school_id), true)
                  AND (EXISTS (SELECT FROM inbox_drafts d
                    WHERE d.school_id = n.school_id AND d.published_notice_id = n.id AND d.mode <> 'pupils' AND cardinality(d.group_ids) =
                      (SELECT count(*) FROM publishable_groups g WHERE g.id = ANY (d.group_ids)))
                    OR EXISTS (SELECT FROM teacher_pupil_notices t WHERE t.notice_id = n.id AND t.all_in_reach)))
           )) AS can_correct
    FROM context ctx JOIN inbox_notices n ON n.school_id = ctx.school_id
    LEFT JOIN authorized_recipients a ON a.notice_id = n.id
    WHERE a.notice_id IS NOT NULL OR n.author_id = ctx.membership_id OR ctx.actor_role IN ('director', 'administrator')
),
readable AS (
    SELECT n.id, n.published_at, n.attribution_label, n.attribution_kind, n.is_recipient, coalesce(n.is_sender, false) AS is_sender, n.can_correct,
           n.children, n.recipient_id, r.ack_epoch, n.audience_kind = 'all_guardians' AS is_school_wide,
           n.recipient_labels AS class_labels, n.discussion_enabled,
           -- FR-041: school administration sees which colleague wrote an office notice; nobody else does.
           CASE WHEN n.attribution_kind = 'office' AND app.current_actor_role() IN ('director', 'administrator') THEN (
               SELECT coalesce(p.name_ar, p.name_latin) FROM memberships m
               JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
               WHERE m.school_id = n.school_id AND m.id = n.author_id) END AS author_name,
           (SELECT c.id FROM conversations c
            WHERE c.school_id = n.school_id AND c.notice_id = n.id
              AND app.current_actor_role() <> 'student') AS discussion_conversation_id,
           r.sequence, r.important, r.request_acknowledgement, r.pin_until, r.kind = 'archived' AS archived,
           coalesce(r.kind <> 'archived' AND r.pin_until >= n.school_day, false) AS pinned,
           r.title,
           coalesce(r.body, (
               SELECT previous.body FROM inbox_notice_revisions previous
               WHERE previous.school_id = n.school_id AND previous.notice_id = n.id AND previous.body IS NOT NULL
               ORDER BY previous.sequence DESC LIMIT 1
           ), '') AS body,
           coalesce((SELECT record.event_kind FROM inbox_recipient_receipts record
              WHERE record.school_id = n.school_id AND record.recipient_id = n.recipient_id
                AND record.ack_epoch = r.ack_epoch ORDER BY record.event_kind LIMIT 1), 'not_opened') AS state,
           CASE WHEN r.kind <> 'archived' AND NOT EXISTS (
               SELECT FROM inbox_recipient_receipts ack WHERE ack.school_id = n.school_id
                 AND ack.recipient_id = n.recipient_id AND ack.ack_epoch = r.ack_epoch
                 -- FR-019: an opening settles a reminder when no acknowledgement is asked. A child-specific item
                 -- keeps its own closing rule (FR-032).
                 AND (ack.event_kind = 'acknowledged' OR NOT (r.request_acknowledgement OR EXISTS (
                     SELECT FROM inbox_child_items ci WHERE ci.school_id = n.school_id AND ci.notice_id = n.id)))
           ) THEN (SELECT max(reminder.created_at) FROM inbox_reminder_targets target
               JOIN inbox_reminders reminder ON reminder.school_id = target.school_id AND reminder.id = target.reminder_id
               WHERE target.school_id = n.school_id AND target.recipient_id = n.recipient_id AND reminder.ack_epoch = r.ack_epoch)
           END AS last_reminded_at,
           (SELECT max(c.recorded_at) FROM inbox_notice_revisions c
            WHERE c.school_id = n.school_id AND c.notice_id = n.id AND c.kind = 'significant_correction') AS corrected_at
    FROM candidates n
    CROSS JOIN LATERAL (
        SELECT rev.* FROM inbox_notice_revisions rev WHERE rev.school_id = n.school_id AND rev.notice_id = n.id
        ORDER BY sequence DESC LIMIT 1
    ) r
    WHERE n.is_recipient OR n.is_sender
)
