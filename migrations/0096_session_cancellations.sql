-- 0096: cancelling a session from anywhere (038 FR-047 to FR-064; research R14, R15, R17).
-- Insert-only history of each cancellation and restoration, the families' notice it produced and who of
-- the direction opened it. Rules live in domain::session_cancel; nothing here decides who may act.
-- No new app.* SQL function.

CREATE TABLE session_cancellations (
    -- Chosen when the confirmation opens: a second confirm with the same id writes nothing (FR-061).
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    session_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('cancelled', 'restored')),
    reason_code text CHECK (reason_code IN ('teacher_absence', 'school_circumstance', 'too_few_pupils', 'other')),
    -- FR-050: staff only, never in a message to a family.
    reason_text text CHECK (char_length(btrim(reason_text)) BETWEEN 3 AND 280),
    actor uuid NOT NULL,
    channel text NOT NULL CHECK (channel IN ('web', 'android', 'iphone', 'mcp')),
    notify_families boolean NOT NULL,
    -- The cover desk's decision recorded in the same step (FR-060).
    cover_decision_id uuid,
    -- A restoration names the cancellation it lifts, when it was made here.
    lifts_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, actor) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, lifts_id) REFERENCES session_cancellations (school_id, id),
    CHECK ((reason_code IS NOT DISTINCT FROM 'other') = (reason_text IS NOT NULL)),
    CHECK (kind = 'cancelled' OR (reason_code IS NULL AND cover_decision_id IS NULL)),
    CHECK (kind = 'restored' OR lifts_id IS NULL)
);
CREATE INDEX session_cancellations_session ON session_cancellations (school_id, session_id, created_at DESC);
CREATE INDEX session_cancellations_recent ON session_cancellations (school_id, created_at DESC);

-- One notice per cancellation or restoration: the queue consumer is idempotent on it (R17).
CREATE TABLE session_cancellation_notices (
    school_id uuid NOT NULL REFERENCES schools (id),
    cancellation_id uuid NOT NULL,
    notice_id uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, cancellation_id),
    FOREIGN KEY (school_id, cancellation_id) REFERENCES session_cancellations (school_id, id),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id)
);

-- FR-058: the direction's card leaves when one of them opens the session.
CREATE TABLE session_cancellation_seen (
    school_id uuid NOT NULL REFERENCES schools (id),
    cancellation_id uuid NOT NULL,
    membership_id uuid NOT NULL,
    seen_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, cancellation_id, membership_id),
    FOREIGN KEY (school_id, cancellation_id) REFERENCES session_cancellations (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);

SELECT app.enable_tenant_rls(t::regclass)
  FROM unnest(ARRAY['session_cancellations', 'session_cancellation_notices', 'session_cancellation_seen']) AS t;
GRANT SELECT, INSERT ON session_cancellations, session_cancellation_notices, session_cancellation_seen TO manbitna_app;

-- FR-054: a group request whose session was not cancelled for the teacher's absence.
ALTER TABLE presence_requests DROP CONSTRAINT presence_requests_reason_check;
ALTER TABLE presence_requests ADD CONSTRAINT presence_requests_reason_check CHECK (reason IN
    ('teacher_absent', 'session_cancelled', 'medical_emergency', 'programme_finished', 'urgent_reason_removed'));

-- 037 FR-024: the two staff rows of the inventory, in the mandatory cover category.
ALTER TABLE staff_alerts DROP CONSTRAINT staff_alerts_event_check;
ALTER TABLE staff_alerts ADD CONSTRAINT staff_alerts_event_check CHECK (event IN ('urgent_request_escalated',
    'note_to_direction', 'note_answered_to_author', 'extra_session_by_teacher', 'extra_session_for_teacher',
    'session_cancelled_by_teacher', 'session_changed_by_office'));
ALTER TABLE staff_alerts DROP CONSTRAINT staff_alerts_category_check;
ALTER TABLE staff_alerts ADD CONSTRAINT staff_alerts_category_check CHECK (category IN
    ('urgent_presence_requests', 'teacher_notes', 'extra_sessions', 'cover_action'));
