, published AS (
    INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind, discussion_enabled)
    SELECT $3, d.school_id, d.owner_id, CASE WHEN ctx.actor_role = 'teacher' THEN 'teacher' ELSE 'office' END,
           CASE WHEN ctx.actor_role = 'teacher' THEN coalesce(p.name_ar, p.name_latin) ELSE ctx.name_ar END, d.mode, d.discussion_enabled
    FROM draft d JOIN resolved r ON r.id = d.id JOIN context ctx ON ctx.school_id = d.school_id
    JOIN persons p ON p.school_id = ctx.school_id AND p.id = ctx.person_id
    WHERE r.ready AND r.selection_available AND r.digest = $2
    RETURNING school_id, id, author_id, discussion_enabled
),
written_discussion AS (
    INSERT INTO conversations (
        id, school_id, kind, notice_id, name, purpose,
        created_by_membership_id, moderator_membership_id, state
    )
    SELECT app.uuid_v7(), n.school_id, 'notice_discussion', n.id,
           left(btrim(regexp_replace(d.body, E'[\\r\\n]+', ' ', 'g')), 80), '',
           n.author_id, n.author_id, 'active'
    FROM published n JOIN draft d ON d.school_id = n.school_id
    WHERE n.discussion_enabled
),
written_revision AS (
    INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body,
        important, request_acknowledgement, pin_until, ack_epoch, actor_id)
    SELECT app.uuid_v7(), n.school_id, n.id, 1, 'published', d.body, d.important,
           d.request_acknowledgement, d.pin_until, 1, n.author_id
    FROM published n JOIN draft d ON d.school_id = n.school_id
    RETURNING school_id, notice_id, sequence
),
written_recipients AS (
    INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role)
    SELECT app.uuid_v7(), n.school_id, n.id, r.person_id, r.addressed_role
    FROM published n CROSS JOIN (SELECT DISTINCT person_id, addressed_role FROM matches) r
    RETURNING school_id, id, person_id, addressed_role
),
written_paths AS (
    INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, staff_membership_id, student_id,
        guardian_link_id, group_id, class_label)
    SELECT app.uuid_v7(), r.school_id, r.id, m.staff_membership_id, m.student_id,
           m.guardian_link_id, m.group_id, m.class_label
    FROM written_recipients r JOIN matches m ON m.person_id = r.person_id AND m.addressed_role = r.addressed_role
),
written_intent AS (
    INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind)
    SELECT app.uuid_v7(), school_id, notice_id, sequence, 'publication' FROM written_revision
),
sealed_draft AS (
    UPDATE inbox_drafts d SET published_notice_id = n.id
    FROM published n WHERE d.school_id = n.school_id AND d.id = $1
),
written_audit AS (
    INSERT INTO audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action,
                              entity_type, entity_id, changes, request_id)
    SELECT n.school_id, 'user', app.current_account_id(), n.author_id, 'notice.published', 'notice',
           n.id, jsonb_build_object('recipient_count', jsonb_build_array(NULL, r.recipient_count)), $4
    FROM published n CROSS JOIN resolved r
)
SELECT ready, selection_available, EXISTS (SELECT FROM published) FROM resolved
