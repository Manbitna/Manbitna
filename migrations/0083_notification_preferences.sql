-- 037 FR-002: optional push preferences are scoped to one school membership.
-- An absent row means enabled; mandatory categories never have a row.
CREATE TABLE notification_preferences (
    school_id uuid NOT NULL REFERENCES schools (id),
    membership_id uuid NOT NULL,
    category text NOT NULL CHECK (category IN (
        'school_notices', 'private_messages', 'register_reminders', 'attendance',
        'conversations', 'suggestions', 'student_progress'
    )),
    enabled boolean NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, membership_id, category),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);

SELECT app.enable_tenant_rls('notification_preferences');
GRANT SELECT, INSERT ON notification_preferences TO manbitna_app;
GRANT UPDATE (enabled, updated_at) ON notification_preferences TO manbitna_app;

-- A school peer cannot read or alter another member's choices. The entered system
-- job may read them at delivery time, but may not write choices on a member's behalf.
CREATE POLICY notification_preferences_read ON notification_preferences
    AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING (membership_id = (SELECT app.current_membership_id())
        OR (SELECT app.current_actor_kind()) = 'system');
CREATE POLICY notification_preferences_insert ON notification_preferences
    AS RESTRICTIVE FOR INSERT TO manbitna_app
    WITH CHECK (membership_id = (SELECT app.current_membership_id()));
CREATE POLICY notification_preferences_update ON notification_preferences
    AS RESTRICTIVE FOR UPDATE TO manbitna_app
    USING (membership_id = (SELECT app.current_membership_id()))
    WITH CHECK (membership_id = (SELECT app.current_membership_id()));
