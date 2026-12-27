-- 052 revision 3: audio belongs to one timetable session, ends with it, and tracks who is away.

-- Lessons created before this migration keep a null session. The application treats them as closed.
ALTER TABLE voice_lessons
    ADD COLUMN session_id uuid,
    ADD COLUMN session_revision text,
    ADD COLUMN empty_since timestamptz,
    ADD COLUMN host_view_sequence bigint NOT NULL DEFAULT 0 CHECK (host_view_sequence >= 0),
    ADD COLUMN host_away_since timestamptz,
    ADD COLUMN host_seen_at timestamptz,
    ADD CONSTRAINT voice_lessons_session FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    ADD CONSTRAINT voice_lessons_session_revision CHECK ((session_id IS NULL) = (session_revision IS NULL));

-- The 30-minute cap and the one-assignment-or-cover rule belonged to group-based lessons.
DO $$
DECLARE c record;
BEGIN
    FOR c IN SELECT conname FROM pg_constraint
              WHERE conrelid = 'voice_lessons'::regclass AND contype = 'c'
                AND (pg_get_constraintdef(oid) LIKE '%00:30:00%'
                     OR pg_get_constraintdef(oid) LIKE '%teaching_assignment_id IS NULL%'
                     OR pg_get_constraintdef(oid) LIKE '%host_absent%')
    LOOP
        EXECUTE format('ALTER TABLE voice_lessons DROP CONSTRAINT %I', c.conname);
    END LOOP;
END $$;
ALTER TABLE voice_lessons
    ADD CONSTRAINT voice_lessons_deadline CHECK (deadline > started_at),
    ADD CONSTRAINT voice_lessons_close_reason CHECK (close_reason IN
        ('teacher_ended', 'opted_out', 'deadline', 'host_absent', 'authority_lost', 'withdrawn', 'empty'));

CREATE UNIQUE INDEX voice_lessons_open_session ON voice_lessons (school_id, session_id)
    WHERE closed_at IS NULL;

-- Away state is the server's receipt time. The warning and expiry times derive from it.
ALTER TABLE voice_invitees
    ADD COLUMN view_sequence bigint NOT NULL DEFAULT 0 CHECK (view_sequence >= 0),
    ADD COLUMN away_since timestamptz,
    ADD COLUMN seen_at timestamptz;

GRANT UPDATE (empty_since, host_view_sequence, host_away_since, host_seen_at) ON voice_lessons TO manbitna_app;
GRANT UPDATE (view_sequence, away_since, seen_at) ON voice_invitees TO manbitna_app;
