WITH job_school AS (
    SELECT s.id, s.slug, s.name_ar, s.name_latin, s.default_language, s.enabled_languages, s.digit_system,
           s.palette_id, s.logo_object_key,
           (now() AT TIME ZONE s.timezone)::date AS school_day
    FROM schools s WHERE s.id = app.current_school_id() AND app.current_actor_kind() = 'system'
      AND s.status = 'active'
),
-- Read once: inlined, a planner without statistics ran it again for every person and recipient of the
-- school, ten seconds for one alert.
valid_intent AS MATERIALIZED (
    SELECT i.*, least(i.created_at, coalesce(source.created_at, i.created_at)) + interval '23 hours' AS deadline,
           r.ack_epoch, r.request_acknowledgement OR item.notice_id IS NOT NULL AS opening_is_not_enough,
           -- 037 FR-015 to FR-022: an alert naming its inventory row, or a child-specific item, takes
           -- that row's category; otherwise the notice's classification.
           coalesce(i.category, item.category, CASE
             WHEN i.kind = 'attendance' AND source.kind::text = 'register.reminder' THEN 'register_reminders'
             WHEN i.kind = 'attendance' AND source.kind::text IN ('attendance.visible', 'attendance.arrived') THEN 'attendance'
             WHEN i.kind = 'attendance' THEN 'cover_action'
             WHEN classification.important AND classification.request_acknowledgement THEN 'essential_notices'
             ELSE 'school_notices'
           END) AS push_category,
           coalesce(i.event, item.event) AS push_event, item.notice_id IS NOT NULL AS child_item,
           school.name_ar, school.name_latin, school.default_language, school.enabled_languages,
           school.digit_system, school.school_day
    FROM job_school school JOIN inbox_alert_intents i ON i.school_id = school.id
    JOIN inbox_notices n ON n.school_id = i.school_id AND n.id = i.notice_id
    LEFT JOIN attendance_outbox source ON source.school_id = n.school_id AND source.id = n.attendance_event_id
    LEFT JOIN inbox_child_items item ON item.school_id = n.school_id AND item.notice_id = n.id
    CROSS JOIN LATERAL (
        SELECT rev.ack_epoch, rev.kind, rev.request_acknowledgement FROM inbox_notice_revisions rev
        WHERE rev.school_id = i.school_id AND rev.notice_id = i.notice_id ORDER BY rev.sequence DESC LIMIT 1
    ) r
    JOIN inbox_notice_revisions classification ON classification.school_id = i.school_id
      AND classification.notice_id = i.notice_id
      AND classification.sequence = CASE WHEN i.kind = 'reminder'
          THEN (SELECT max(latest.sequence) FROM inbox_notice_revisions latest
                WHERE latest.school_id = i.school_id AND latest.notice_id = i.notice_id)
          ELSE i.revision END
    WHERE i.id = DISPATCH_INTENT_ID AND r.kind <> 'archived' AND least(i.created_at, coalesce(source.created_at, i.created_at)) > now() - interval '23 hours'
      AND (i.reminder_id IS NULL OR EXISTS (
          SELECT FROM inbox_reminders re WHERE re.school_id = i.school_id AND re.id = i.reminder_id AND re.ack_epoch = r.ack_epoch
      ))
),
notice_eligible AS (
    SELECT i.id AS intent_id, i.school_id, i.kind, i.deadline, r.id AS recipient_id, m.id AS membership_id,
           CASE WHEN route.language = ANY (i.enabled_languages) THEN route.language ELSE i.default_language END AS language,
           i.digit_system, i.name_ar, i.name_latin, route.email,
           coalesce(person.name_ar, person.name_latin) AS demo_label,
           -- 050 FR-004: email is off unless switched on, and independent of push (FR-005).
           coalesce(mail.enabled, false) AS email_enabled,
           -- Mandatory categories ignore any in-app preference (037 FR-002, FR-015).
           CASE WHEN i.push_category IN ('essential_notices', 'cover_action', 'urgent_presence_requests') THEN true
                ELSE coalesce(pref.enabled, true) END AS push_enabled,
           i.push_category, i.push_event
    FROM valid_intent i JOIN inbox_recipients r ON r.school_id = i.school_id AND r.notice_id = i.notice_id
    JOIN persons person ON person.school_id = r.school_id AND person.id = r.person_id AND person.archived_at IS NULL
    JOIN memberships m ON m.school_id = r.school_id AND m.person_id = r.person_id AND m.role = r.addressed_role
      AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> i.school_day
    CROSS JOIN LATERAL app.inbox_delivery_account(m.id) AS route
    LEFT JOIN notification_preferences pref ON pref.school_id = m.school_id AND pref.membership_id = m.id
      AND pref.category = i.push_category
    LEFT JOIN notification_email_preferences mail ON mail.school_id = m.school_id AND mail.membership_id = m.id
      AND mail.category = i.push_category
    WHERE NOT EXISTS (
        -- The person who acted is never pushed (037 FR-004).
        SELECT FROM memberships actor WHERE actor.school_id = i.school_id AND actor.id = i.actor_id
          AND actor.person_id = r.person_id
    ) AND EXISTS (
        SELECT FROM inbox_live_paths p WHERE p.school_id = r.school_id AND p.recipient_id = r.id
          AND (p.staff_membership_id IS NULL OR p.staff_membership_id = m.id)
          AND (i.kind <> 'attendance' OR r.addressed_role <> 'guardian' OR EXISTS (
              SELECT FROM guardian_links anchor JOIN guardian_links live
                ON live.school_id = anchor.school_id AND live.guardian_id = anchor.guardian_id AND live.student_id = anchor.student_id
              WHERE anchor.school_id = p.school_id AND anchor.id = p.guardian_link_id
                AND live.verified_at IS NOT NULL AND live.receives_attendance
                AND daterange(live.starts_on, live.ends_on) @> i.school_day
          ))
    )
      AND (i.reminder_id IS NULL OR (
          EXISTS (SELECT FROM inbox_reminder_targets t WHERE t.school_id = i.school_id AND t.reminder_id = i.reminder_id AND t.recipient_id = r.id)
          AND NOT EXISTS (SELECT FROM inbox_recipient_receipts ack WHERE ack.school_id = i.school_id
              AND ack.recipient_id = r.id AND ack.ack_epoch = i.ack_epoch
              AND (ack.event_kind = 'acknowledged' OR NOT i.opening_is_not_enough))
      ))
),
live_devices AS (
    SELECT d.* FROM inbox_devices d JOIN job_school school ON school.id = d.school_id
    WHERE d.revoked_at IS NULL AND d.expires_at > now() AND app.inbox_delivery_session(d.membership_id, d.session_id, d.kind = 'demo')
)
