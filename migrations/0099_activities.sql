-- 0099: school activities (047; data-model.md). Who may read or write, the deadline and the current
-- answer are Rust (domain::activities): no new app.* SQL function and no policy beyond the tenant one.
-- Nothing is ever deleted; answers, replies and events are insert-only.

CREATE TABLE activities (
    -- Chosen when the form opens: a second save with the same id writes nothing.
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    name text NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    place text NOT NULL CHECK (char_length(btrim(place)) BETWEEN 1 AND 120),
    day date NOT NULL,
    starts time NOT NULL,
    ends time NOT NULL,
    description text CHECK (char_length(description) <= 2000),
    bring text CHECK (char_length(bring) <= 280),
    consent_required boolean NOT NULL,
    reply_by date,
    state text NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'published', 'cancelled', 'discarded')),
    round smallint NOT NULL DEFAULT 1 CHECK (round >= 1),
    cancel_reason text CHECK (char_length(btrim(cancel_reason)) BETWEEN 1 AND 280),
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    published_at timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CHECK (ends > starts),
    CHECK ((reply_by IS NOT NULL) = consent_required),
    CHECK (reply_by <= day),
    CHECK ((cancel_reason IS NOT NULL) = (state = 'cancelled'))
);
CREATE INDEX activities_day ON activities (school_id, state, day);

CREATE TABLE activity_students (
    school_id uuid NOT NULL REFERENCES schools (id),
    activity_id uuid NOT NULL,
    student_id uuid NOT NULL,
    added_by uuid NOT NULL,
    added_at timestamptz NOT NULL DEFAULT now(),
    removed_at timestamptz,
    removed_by uuid,
    -- The invitation item of the current round; null until invited.
    notice_id uuid,
    PRIMARY KEY (activity_id, student_id),
    UNIQUE (school_id, activity_id, student_id),
    FOREIGN KEY (school_id, activity_id) REFERENCES activities (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, added_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, removed_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id)
);
CREATE INDEX activity_students_student ON activity_students (school_id, student_id);

CREATE TABLE activity_supervisors (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    school_id uuid NOT NULL REFERENCES schools (id),
    activity_id uuid NOT NULL,
    person_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('teacher', 'staff', 'guardian')),
    added_by uuid NOT NULL,
    added_at timestamptz NOT NULL DEFAULT now(),
    removed_at timestamptz,
    removed_by uuid,
    asked_at timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, activity_id) REFERENCES activities (school_id, id),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, added_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, removed_by) REFERENCES memberships (school_id, id)
);
CREATE UNIQUE INDEX activity_supervisors_live ON activity_supervisors (school_id, activity_id, person_id)
    WHERE removed_at IS NULL;
CREATE INDEX activity_supervisors_person ON activity_supervisors (school_id, person_id);

CREATE TABLE activity_answers (
    -- The caller's id: a repeated submit writes nothing.
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    activity_id uuid NOT NULL,
    student_id uuid NOT NULL,
    round smallint NOT NULL CHECK (round >= 1),
    answer text NOT NULL CHECK (answer IN ('agree', 'decline')),
    -- May hold health information: never in a push, a print, an export or an assistant tool.
    note text CHECK (char_length(note) <= 280),
    guardian_id uuid,
    recorded_by uuid NOT NULL,
    channel text NOT NULL CHECK (channel IN ('app', 'web', 'phone', 'desk')),
    -- The clock, not the transaction: "the later answer stands" holds inside one too.
    at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (school_id, activity_id, student_id) REFERENCES activity_students (school_id, activity_id, student_id),
    FOREIGN KEY (school_id, guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, recorded_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX activity_answers_activity ON activity_answers (school_id, activity_id, student_id);

CREATE TABLE activity_supervisor_replies (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    supervisor_id uuid NOT NULL,
    round smallint NOT NULL CHECK (round >= 1),
    accepted boolean NOT NULL,
    recorded_by uuid NOT NULL,
    at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (school_id, supervisor_id) REFERENCES activity_supervisors (school_id, id),
    FOREIGN KEY (school_id, recorded_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX activity_supervisor_replies_supervisor ON activity_supervisor_replies (school_id, supervisor_id);

CREATE TABLE activity_events (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    school_id uuid NOT NULL REFERENCES schools (id),
    activity_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN (
        'created', 'updated', 'published', 'invited', 'reminded', 'rescheduled', 'cancelled',
        'student_added', 'student_removed', 'supervisor_added', 'supervisor_removed', 'printed', 'discarded'
    )),
    actor_id uuid NOT NULL,
    at timestamptz NOT NULL DEFAULT clock_timestamp(),
    -- Ids and codes; the old values of an update.
    data jsonb NOT NULL DEFAULT '{}',
    FOREIGN KEY (school_id, activity_id) REFERENCES activities (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX activity_events_activity ON activity_events (school_id, activity_id, at);

SELECT app.enable_tenant_rls(t::regclass)
  FROM unnest(ARRAY['activities', 'activity_students', 'activity_supervisors', 'activity_answers',
                    'activity_supervisor_replies', 'activity_events']) AS t;
GRANT SELECT, INSERT, UPDATE ON activities, activity_students, activity_supervisors TO manbitna_app;
GRANT SELECT, INSERT ON activity_answers, activity_supervisor_replies, activity_events TO manbitna_app;
