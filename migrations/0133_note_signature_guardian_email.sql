-- 040 FR-046: the family's copy signs a note with the role its author had when writing it, and a withdrawn note
-- names the role of the person who withdrew it (the direction can withdraw a teacher's note). Same access checks
-- and grants as 0091.
CREATE OR REPLACE FUNCTION app.behaviour_note_for_item(p_notice_id uuid) RETURNS jsonb
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        WITH me AS (
            SELECT r.id AS recipient_id
            FROM inbox_live_paths p
            JOIN inbox_recipients r ON r.school_id = p.school_id AND r.id = p.recipient_id
            WHERE p.school_id = (SELECT app.current_school_id()) AND r.notice_id = p_notice_id
              AND (SELECT app.current_actor_kind()) = 'user' AND (SELECT app.current_actor_role()) = 'guardian'
              AND r.addressed_role = 'guardian' AND r.person_id = (SELECT app.current_person_id())
            LIMIT 1
        ), note AS (
            SELECT n.*, ci.student_id AS item_student
            FROM inbox_child_items ci
            JOIN behaviour_note_items bi ON bi.school_id = ci.school_id AND bi.item_id = ci.id
            JOIN behaviour_notes n ON n.school_id = bi.school_id AND n.id = bi.note_id
            WHERE ci.school_id = (SELECT app.current_school_id()) AND ci.notice_id = p_notice_id
              AND ci.item_type = 'behaviour_note' AND n.student_id = ci.student_id
              AND EXISTS (SELECT FROM me)
        ), withdrawn AS (
            SELECT e.reason, e.at, bm.role::text AS by_role, bp.form_of_address AS by_sex
            FROM behaviour_note_events e JOIN note ON e.school_id = note.school_id AND e.note_id = note.id
            JOIN memberships bm ON bm.school_id = e.school_id AND bm.id = e.actor_membership_id
            JOIN persons bp ON bp.school_id = bm.school_id AND bp.id = bm.person_id
            WHERE e.kind = 'withdrawn'
        ), opened AS (
            SELECT EXISTS (SELECT FROM inbox_recipient_receipts rc JOIN me ON rc.recipient_id = me.recipient_id
                           WHERE rc.school_id = (SELECT app.current_school_id())) AS was_opened
        )
        SELECT jsonb_build_object(
            'note_id', note.id,
            'student_id', note.student_id,
            'sex', s.sex::text,
            'author_name', coalesce(ap.name_ar, ap.name_latin),
            'author_sex', ap.form_of_address,
            'author_role', note.author_role,
            'sent_at', note.sent_at,
            'withdrawn', (SELECT jsonb_build_object('reason', w.reason, 'at', w.at, 'by_role', w.by_role, 'by_sex', w.by_sex) FROM withdrawn w),
            -- The director's signed word of a forward, shown apart from the author's text (FR-021).
            'direction_word', (SELECT e.direction_word FROM behaviour_note_events e
                               WHERE e.school_id = note.school_id AND e.note_id = note.id AND e.kind = 'forwarded'
                               ORDER BY e.at DESC LIMIT 1),
            'versions', (SELECT jsonb_agg(jsonb_build_object(
                    'version', v.version, 'kind', v.kind::text,
                    'motives', to_jsonb(ARRAY(SELECT m FROM unnest(v.motives) m WHERE m NOT LIKE '%.other')),
                    'body', v.body, 'at', v.at) ORDER BY v.version)
                FROM behaviour_note_versions v WHERE v.school_id = note.school_id AND v.note_id = note.id))
        FROM note
        JOIN students s ON s.school_id = note.school_id AND s.id = note.student_id
        JOIN memberships am ON am.school_id = note.school_id AND am.id = note.author_membership_id
        JOIN persons ap ON ap.school_id = am.school_id AND ap.id = am.person_id
        WHERE NOT EXISTS (SELECT FROM withdrawn) OR (SELECT was_opened FROM opened)
    $$;

-- 038 FR-065: whether email alerts of a category reach a guardian, for the count of those the office must call.
-- The preferences are readable by their owner only (0106); request handlers learn this one fact and no address.
CREATE FUNCTION app.guardian_gets_email(p_person_id uuid, p_category text) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT coalesce((SELECT app.current_actor_kind()) = 'user'
                AND (SELECT app.current_actor_role()) IN ('director', 'administrator'), false)
            AND EXISTS (
                SELECT FROM memberships m
                JOIN accounts a ON a.id = m.account_id AND a.disabled_at IS NULL
                JOIN notification_email_preferences e ON e.school_id = m.school_id AND e.membership_id = m.id
                WHERE m.school_id = (SELECT app.current_school_id()) AND m.person_id = p_person_id
                  AND m.role = 'guardian' AND m.status = 'active' AND e.enabled AND e.category = p_category)
    $$;
REVOKE EXECUTE ON FUNCTION app.guardian_gets_email(uuid, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.guardian_gets_email(uuid, text) TO manbitna_app;
