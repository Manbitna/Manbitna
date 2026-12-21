-- 0092: staff alerts, the carrier for staff pushes with no family notice (037 T052, FR-017, FR-019,
-- FR-022; Foundation 038–040, 2026-12-20). 038's escalation, 039's extra-session staff rows and 040's
-- notes to the direction and back to the author. Nothing here is a notice: nothing reaches الرسائل.
-- No new app.* SQL functions.

-- One alert per recipient membership. Insert-only; the category comes from the event, written by
-- db::staff_alerts from domain::notifications::Event.
CREATE TABLE staff_alerts (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    membership_id uuid NOT NULL,
    event text NOT NULL CHECK (event IN ('urgent_request_escalated', 'note_to_direction',
        'note_answered_to_author', 'extra_session_by_teacher', 'extra_session_for_teacher')),
    category text NOT NULL CHECK (category IN ('urgent_presence_requests', 'teacher_notes', 'extra_sessions')),
    route text NOT NULL CHECK (route ~ '^[a-z][a-z0-9_]{0,62}$'),
    target_id uuid NOT NULL,
    -- NULL for an alert the system raises (038 escalation from the queue or the tick).
    actor_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id),
    CHECK (actor_id IS NULL OR membership_id <> actor_id)
);
CREATE INDEX staff_alerts_recent ON staff_alerts (school_id, created_at, id);

-- Delivery state of one alert to one device, like inbox_dispatches (push only, never e-mail). An alert
-- whose recipient has no live device gets one finished row with no target, so it is fanned out once.
CREATE TABLE staff_alert_dispatches (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    alert_id uuid NOT NULL,
    target_id uuid,
    registration_id uuid,
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'leased', 'accepted', 'skipped', 'failed')),
    lease_id uuid,
    leased_until timestamptz,
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 6),
    due_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz,
    outcome text,
    UNIQUE (school_id, id),
    UNIQUE NULLS NOT DISTINCT (school_id, alert_id, target_id),
    FOREIGN KEY (school_id, alert_id) REFERENCES staff_alerts (school_id, id),
    FOREIGN KEY (school_id, registration_id) REFERENCES inbox_devices (school_id, id) ON DELETE SET NULL (registration_id),
    CHECK (registration_id IS NULL OR registration_id = target_id),
    CHECK (target_id IS NOT NULL OR state = 'skipped'),
    CHECK ((state = 'leased') = (lease_id IS NOT NULL AND leased_until IS NOT NULL))
);
CREATE INDEX staff_alert_dispatches_ready ON staff_alert_dispatches (school_id, due_at, id) WHERE state IN ('pending', 'leased');

SELECT app.enable_tenant_rls(t::regclass) FROM unnest(ARRAY['staff_alerts', 'staff_alert_dispatches']) AS t;
GRANT SELECT, INSERT ON staff_alerts, staff_alert_dispatches TO manbitna_app;
GRANT UPDATE (state, lease_id, leased_until, attempts, due_at, finished_at, outcome)
    ON staff_alert_dispatches TO manbitna_app;

-- Read-time re-check (constitution III): an alert row is visible only to its recipient, and to system
-- jobs that deliver it. Inserts need no read access (the carrier inserts without RETURNING). Delivery
-- rows belong to system jobs alone.
CREATE POLICY staff_alerts_recipient_read ON staff_alerts
    AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING (membership_id = (SELECT app.current_membership_id())
        OR (SELECT app.current_actor_kind()) = 'system');
CREATE POLICY staff_alert_dispatches_system_only ON staff_alert_dispatches
    AS RESTRICTIVE FOR ALL TO manbitna_app
    USING ((SELECT app.current_actor_kind()) = 'system')
    WITH CHECK ((SELECT app.current_actor_kind()) = 'system');
