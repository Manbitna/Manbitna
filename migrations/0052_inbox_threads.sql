-- 005 FR-013–FR-017: private participants, posts, assignments and logged review.

CREATE TABLE inbox_threads (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    notice_id uuid,
    participant_person_id uuid NOT NULL,
    participant_role role NOT NULL,
    child_id uuid,
    guardian_link_id uuid,
    teacher_membership_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id),
    FOREIGN KEY (school_id, participant_person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, child_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, guardian_link_id) REFERENCES guardian_links (school_id, id),
    FOREIGN KEY (school_id, teacher_membership_id) REFERENCES memberships (school_id, id),
    CHECK (
        (participant_role = 'guardian' AND child_id IS NOT NULL AND guardian_link_id IS NOT NULL)
        OR (participant_role = 'student' AND child_id IS NOT NULL AND guardian_link_id IS NULL)
        OR (participant_role NOT IN ('guardian', 'student') AND child_id IS NULL
            AND guardian_link_id IS NULL AND notice_id IS NOT NULL AND teacher_membership_id IS NULL)
    )
);

CREATE UNIQUE INDEX inbox_threads_one_notice_reply
    ON inbox_threads (school_id, notice_id, participant_person_id, participant_role, child_id)
    NULLS NOT DISTINCT WHERE notice_id IS NOT NULL;
CREATE INDEX inbox_threads_participant ON inbox_threads (school_id, participant_person_id, participant_role);
CREATE INDEX inbox_threads_teacher ON inbox_threads (school_id, teacher_membership_id);

CREATE TABLE inbox_thread_events (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    thread_id uuid NOT NULL,
    sequence integer NOT NULL CHECK (sequence > 0),
    kind text NOT NULL CHECK (kind IN ('opened', 'resolved', 'assigned', 'reviewed')),
    assignee_id uuid,
    actor_id uuid NOT NULL,
    reason text NOT NULL CHECK (btrim(reason) <> '' AND char_length(reason) <= 500),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, thread_id, sequence),
    FOREIGN KEY (school_id, thread_id) REFERENCES inbox_threads (school_id, id),
    FOREIGN KEY (school_id, assignee_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id),
    CHECK ((kind = 'assigned') = (assignee_id IS NOT NULL))
);
CREATE INDEX inbox_thread_assignment ON inbox_thread_events (school_id, thread_id, sequence DESC) WHERE kind = 'assigned';

CREATE TABLE inbox_messages (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    thread_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    body text NOT NULL CHECK (btrim(body) <> '' AND char_length(body) <= 4000),
    sent_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, thread_id) REFERENCES inbox_threads (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX inbox_messages_thread ON inbox_messages (school_id, thread_id, sent_at DESC, id DESC);

SELECT app.enable_tenant_rls(t::regclass) FROM unnest(ARRAY['inbox_threads','inbox_thread_events','inbox_messages']) AS t;
GRANT SELECT, INSERT ON inbox_threads, inbox_thread_events, inbox_messages TO manbitna_app;
