-- 050 FR-004, FR-005, FR-007: one email switch per category, off unless a row says otherwise.
CREATE TABLE notification_email_preferences (
    school_id uuid NOT NULL REFERENCES schools (id),
    membership_id uuid NOT NULL,
    category text NOT NULL CHECK (category IN (
        'essential_notices', 'cover_action', 'school_notices', 'private_messages', 'register_reminders', 'attendance',
        'conversations', 'suggestions', 'student_progress', 'urgent_presence_requests', 'teacher_notes', 'extra_sessions'
    )),
    enabled boolean NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, membership_id, category),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);
SELECT app.enable_tenant_rls('notification_email_preferences');
GRANT SELECT, INSERT ON notification_email_preferences TO manbitna_app;
GRANT UPDATE (enabled, updated_at) ON notification_email_preferences TO manbitna_app;

-- Same privacy as notification_preferences: own rows; the delivery job reads, never writes.
CREATE POLICY notification_email_preferences_read ON notification_email_preferences
    AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING (membership_id = (SELECT app.current_membership_id())
        OR (SELECT app.current_actor_kind()) = 'system');
CREATE POLICY notification_email_preferences_insert ON notification_email_preferences
    AS RESTRICTIVE FOR INSERT TO manbitna_app
    WITH CHECK (membership_id = (SELECT app.current_membership_id()));
CREATE POLICY notification_email_preferences_update ON notification_email_preferences
    AS RESTRICTIVE FOR UPDATE TO manbitna_app
    USING (membership_id = (SELECT app.current_membership_id()))
    WITH CHECK (membership_id = (SELECT app.current_membership_id()));

-- FR-007: the earlier fallback opt-in becomes email for essential and school notices.
INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled)
SELECT p.school_id, p.membership_id, c.category, true
FROM inbox_email_preferences p CROSS JOIN (VALUES ('essential_notices'), ('school_notices')) AS c (category)
WHERE p.enabled_at IS NOT NULL;

-- Feature alerts may now be emailed.
DO $$
DECLARE push_only text;
BEGIN
    SELECT conname INTO STRICT push_only FROM pg_constraint
    WHERE conrelid = 'inbox_dispatches'::regclass AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%feature_membership_id IS NULL%channel = ''push''%';
    EXECUTE format('ALTER TABLE inbox_dispatches DROP CONSTRAINT %I', push_only);
END $$;

-- Staff alerts get an email row beside their push rows.
ALTER TABLE staff_alert_dispatches
    ADD COLUMN channel text NOT NULL DEFAULT 'push' CHECK (channel IN ('push', 'email')),
    ADD COLUMN request_fingerprint bytea CHECK (request_fingerprint IS NULL OR octet_length(request_fingerprint) = 32),
    DROP CONSTRAINT staff_alert_dispatches_check1,
    ADD CHECK (channel = 'email' OR target_id IS NOT NULL OR state = 'skipped'),
    ADD CHECK (channel = 'push' OR target_id IS NULL),
    DROP CONSTRAINT staff_alert_dispatches_school_id_alert_id_target_id_key,
    ADD UNIQUE NULLS NOT DISTINCT (school_id, alert_id, channel, target_id);
GRANT UPDATE (request_fingerprint) ON staff_alert_dispatches TO manbitna_app;
