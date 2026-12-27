-- 052: Persisted seats and invitations for the voice lesson simulator.
CREATE TABLE voice_policies (
    school_id uuid PRIMARY KEY REFERENCES schools (id),
    enabled boolean NOT NULL DEFAULT false,
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0)
);

CREATE TABLE voice_lessons (
    id uuid NOT NULL,
    school_id uuid NOT NULL REFERENCES schools (id),
    group_id uuid NOT NULL,
    programme_id uuid NOT NULL,
    host_person_id uuid NOT NULL,
    host_membership_id uuid NOT NULL,
    host_session_id uuid,
    host_muted boolean NOT NULL DEFAULT false,
    host_generation bigint NOT NULL DEFAULT 1 CHECK (host_generation > 0),
    teaching_assignment_id uuid,
    cover_assignment_id uuid,
    roster_revision text NOT NULL,
    audience_mode text NOT NULL CHECK (audience_mode IN ('whole', 'selected')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    started_at timestamptz NOT NULL,
    deadline timestamptz NOT NULL,
    suspended_at timestamptz,
    closed_at timestamptz,
    close_reason text CHECK (close_reason IN ('teacher_ended', 'opted_out', 'deadline', 'host_absent', 'authority_lost')),
    seeded boolean NOT NULL DEFAULT false,
    PRIMARY KEY (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, programme_id) REFERENCES programmes (school_id, id),
    FOREIGN KEY (school_id, host_person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, host_membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, teaching_assignment_id) REFERENCES teaching_assignments (school_id, id),
    FOREIGN KEY (school_id, cover_assignment_id) REFERENCES cover_assignments (school_id, id),
    CHECK ((teaching_assignment_id IS NULL) <> (cover_assignment_id IS NULL)),
    CHECK ((closed_at IS NULL) = (close_reason IS NULL)),
    CHECK (deadline > started_at AND deadline <= started_at + interval '30 minutes')
);
CREATE UNIQUE INDEX voice_lessons_open_group ON voice_lessons (school_id, group_id) WHERE closed_at IS NULL;
CREATE UNIQUE INDEX voice_lessons_open_host ON voice_lessons (school_id, host_person_id) WHERE closed_at IS NULL;
CREATE INDEX voice_lessons_recent ON voice_lessons (school_id, created_at DESC) WHERE NOT seeded;

CREATE TABLE voice_invitees (
    school_id uuid NOT NULL REFERENCES schools (id),
    lesson_id uuid NOT NULL,
    pupil_id uuid NOT NULL,
    enrolment_id uuid NOT NULL,
    selected_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    removed_at timestamptz,
    generation bigint NOT NULL DEFAULT 0 CHECK (generation >= 0),
    acting_membership_id uuid,
    session_id uuid,
    hand_at timestamptz,
    floor text CHECK (floor IN ('offered', 'speaking')),
    PRIMARY KEY (school_id, lesson_id, pupil_id),
    FOREIGN KEY (school_id, lesson_id) REFERENCES voice_lessons (school_id, id),
    FOREIGN KEY (school_id, pupil_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, enrolment_id) REFERENCES group_enrolments (school_id, id),
    FOREIGN KEY (school_id, acting_membership_id) REFERENCES memberships (school_id, id),
    CHECK ((session_id IS NULL) = (acting_membership_id IS NULL)),
    CHECK (session_id IS NOT NULL OR (hand_at IS NULL AND floor IS NULL))
);
CREATE INDEX voice_invitees_pupil ON voice_invitees (school_id, pupil_id, lesson_id);
CREATE INDEX voice_invitees_queue ON voice_invitees (school_id, lesson_id, hand_at) WHERE hand_at IS NOT NULL;
CREATE UNIQUE INDEX voice_invitees_one_floor ON voice_invitees (school_id, lesson_id) WHERE floor IS NOT NULL;

CREATE TABLE voice_recipients (
    school_id uuid NOT NULL REFERENCES schools (id),
    lesson_id uuid NOT NULL,
    pupil_id uuid NOT NULL,
    membership_id uuid NOT NULL,
    guardian_link_id uuid,
    PRIMARY KEY (school_id, lesson_id, pupil_id, membership_id),
    FOREIGN KEY (school_id, lesson_id, pupil_id) REFERENCES voice_invitees (school_id, lesson_id, pupil_id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, guardian_link_id) REFERENCES guardian_links (school_id, id)
);
CREATE INDEX voice_recipients_membership ON voice_recipients (school_id, membership_id, lesson_id);

SELECT app.enable_tenant_rls(t::regclass)
  FROM unnest(ARRAY['voice_policies', 'voice_lessons', 'voice_invitees', 'voice_recipients']) AS t;
GRANT SELECT, INSERT ON voice_policies, voice_lessons, voice_invitees, voice_recipients TO manbitna_app;
GRANT UPDATE (enabled, revision) ON voice_policies TO manbitna_app;
GRANT UPDATE (host_session_id, host_muted, host_generation, suspended_at, closed_at, close_reason) ON voice_lessons TO manbitna_app;
GRANT UPDATE (removed_at, generation, acting_membership_id, session_id, hand_at, floor) ON voice_invitees TO manbitna_app;
