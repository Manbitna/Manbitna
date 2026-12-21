-- 0088: guardian presence requests (038). A request is a 005 child-specific item of type
-- `presence_request` (005 FR-032): its id is the item's notice id, and recipients, snapshot, re-check,
-- pushes and reminders come from 005. 038 adds the request detail, the group of a cancelled session,
-- proposed slots, answers, the hand-over and the request history (data-model.md).
-- Writes are SQL statements of crates/db/src/presence; history is insert-only by grant, and the one
-- mutable row (`presence_requests`) changes only as the guard trigger allows (constitution IV).

-- FR-027: the escalation delay, a school setting next to 005's urgent follow-up owner and backup.
ALTER TABLE inbox_settings
    ADD COLUMN presence_escalation_minutes smallint NOT NULL DEFAULT 10
        CHECK (presence_escalation_minutes BETWEEN 5 AND 30);

-- FR-009 to FR-012: one group per cancelled session confirm; the excluded pupils are a snapshot.
CREATE TABLE presence_request_groups (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    session_id uuid NOT NULL,
    waiting_place text CHECK (char_length(waiting_place) BETWEEN 1 AND 80),
    excluded jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(excluded) = 'array'),
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX presence_request_groups_session ON presence_request_groups (school_id, session_id);

CREATE TABLE presence_requests (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    student_id uuid NOT NULL,
    urgent boolean NOT NULL,
    -- FR-002, FR-003: a code, never free text; `urgent_reason_removed` only through retention (R4).
    reason text CHECK (reason IN ('teacher_absent', 'medical_emergency', 'programme_finished', 'urgent_reason_removed')),
    note text CHECK (char_length(note) BETWEEN 1 AND 280),
    waiting_place text CHECK (char_length(waiting_place) BETWEEN 1 AND 80),
    subject text CHECK (char_length(subject) BETWEEN 1 AND 120),
    message text CHECK (char_length(message) BETWEEN 1 AND 2000),
    slot_policy text CHECK (slot_policy IN ('slots', 'slots_or_propose', 'guardian_proposes')),
    reply_by date,
    group_id uuid,
    sent_by uuid NOT NULL,
    sent_at timestamptz NOT NULL DEFAULT now(),
    state text NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'handed_over', 'closed', 'cancelled')),
    next_escalation_at timestamptz,
    escalation_level smallint NOT NULL DEFAULT 0 CHECK (escalation_level BETWEEN 0 AND 3),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, id) REFERENCES inbox_notices (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, sent_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES presence_request_groups (school_id, id),
    CHECK (urgent = (reason IS NOT NULL)),
    CHECK (urgent OR (note IS NULL AND group_id IS NULL AND next_escalation_at IS NULL AND escalation_level = 0)),
    CHECK (urgent = (subject IS NULL AND message IS NULL AND slot_policy IS NULL AND reply_by IS NULL)),
    CHECK (state <> 'handed_over' OR urgent),
    CHECK (state <> 'closed' OR NOT urgent),
    CHECK (state = 'open' OR next_escalation_at IS NULL)
);
-- FR-008: at most one open urgent request per pupil.
CREATE UNIQUE INDEX presence_requests_one_open_urgent ON presence_requests (school_id, student_id)
    WHERE urgent AND state = 'open';
CREATE INDEX presence_requests_open ON presence_requests (school_id, state, sent_at DESC);
CREATE INDEX presence_requests_escalation ON presence_requests (school_id, next_escalation_at)
    WHERE next_escalation_at IS NOT NULL;
CREATE INDEX presence_requests_group ON presence_requests (school_id, group_id) WHERE group_id IS NOT NULL;

-- FR-004: up to five proposed slots of a non-urgent request.
CREATE TABLE presence_request_slots (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    request_id uuid NOT NULL,
    starts_at timestamptz NOT NULL,
    duration_min smallint NOT NULL CHECK (duration_min BETWEEN 5 AND 180),
    UNIQUE (school_id, id),
    UNIQUE (school_id, request_id, starts_at),
    FOREIGN KEY (school_id, request_id) REFERENCES presence_requests (school_id, id)
);

-- FR-013 to FR-015, FR-031: append-only; the current answer is the latest row per guardian.
CREATE TABLE presence_answers (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    request_id uuid NOT NULL,
    guardian_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('coming', 'someone_else', 'call_me', 'slot', 'propose')),
    eta_min smallint CHECK (eta_min IN (15, 30, 60)),
    other_name text CHECK (char_length(other_name) BETWEEN 1 AND 80),
    other_relationship text CHECK (char_length(other_relationship) BETWEEN 1 AND 40),
    slot_id uuid,
    proposed_at timestamptz,
    source text NOT NULL CHECK (source IN ('app', 'lock_screen', 'web')),
    answered_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, request_id) REFERENCES presence_requests (school_id, id),
    FOREIGN KEY (school_id, guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, slot_id) REFERENCES presence_request_slots (school_id, id),
    FOREIGN KEY (school_id, answered_by) REFERENCES memberships (school_id, id),
    CHECK (kind = 'someone_else' OR (other_name IS NULL AND other_relationship IS NULL)),
    CHECK (kind <> 'someone_else' OR (other_name IS NOT NULL AND other_relationship IS NOT NULL)),
    CHECK (kind IN ('coming', 'someone_else') OR eta_min IS NULL),
    CHECK (kind <> 'someone_else' OR eta_min IS NOT NULL),
    CHECK ((kind = 'slot') = (slot_id IS NOT NULL)),
    CHECK ((kind = 'propose') = (proposed_at IS NOT NULL))
);
CREATE INDEX presence_answers_request ON presence_answers (school_id, request_id, guardian_id, created_at DESC, id DESC);

-- FR-025: who collected the pupil; one per request.
CREATE TABLE presence_handovers (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    request_id uuid NOT NULL,
    collector_kind text NOT NULL CHECK (collector_kind IN ('guardian', 'named_person', 'other')),
    guardian_id uuid,
    collector_name text CHECK (char_length(collector_name) BETWEEN 1 AND 80),
    collector_relationship text CHECK (char_length(collector_relationship) BETWEEN 1 AND 40),
    recorded_by uuid NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, request_id),
    FOREIGN KEY (school_id, request_id) REFERENCES presence_requests (school_id, id),
    FOREIGN KEY (school_id, guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, recorded_by) REFERENCES memberships (school_id, id),
    CHECK ((collector_kind = 'guardian') = (guardian_id IS NOT NULL)),
    CHECK (collector_kind = 'guardian' OR collector_name IS NOT NULL)
);

-- FR-032: the request history. `actor_id` is null for the system (escalation, retention).
CREATE TABLE presence_request_events (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    request_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('sent', 'answered', 'reminded', 'escalated', 'called', 'printed',
        'handed_over', 'cancelled', 'closed', 'reason_removed')),
    actor_id uuid,
    at timestamptz NOT NULL DEFAULT now(),
    level smallint CHECK (level BETWEEN 1 AND 2),
    -- Ids and codes only; free text only for a cancellation's reason (≤ 280).
    data jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(data) = 'object'),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, request_id) REFERENCES presence_requests (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id),
    CHECK ((kind = 'escalated') = (level IS NOT NULL))
);
-- Escalation is idempotent per level (R6): a replayed message or the backstop adds nothing.
CREATE UNIQUE INDEX presence_request_events_escalated ON presence_request_events (school_id, request_id, level)
    WHERE kind = 'escalated';
CREATE INDEX presence_request_events_request ON presence_request_events (school_id, request_id, at, id);

-- FR-024 (R9): a call about a request is a 004 contact attempt linked to it.
ALTER TABLE family_contact_attempts
    ADD COLUMN presence_request_id uuid,
    ADD CONSTRAINT family_contact_attempts_presence FOREIGN KEY (school_id, presence_request_id)
        REFERENCES presence_requests (school_id, id),
    ADD CONSTRAINT family_contact_attempts_presence_purpose
        CHECK ((purpose::text = 'presence_request') = (presence_request_id IS NOT NULL));
CREATE INDEX family_contact_attempts_presence_request ON family_contact_attempts (school_id, presence_request_id)
    WHERE presence_request_id IS NOT NULL;

SELECT app.enable_tenant_rls(t::regclass) FROM unnest(ARRAY[
    'presence_request_groups', 'presence_requests', 'presence_request_slots', 'presence_answers',
    'presence_handovers', 'presence_request_events'
]) AS t;
GRANT SELECT, INSERT ON presence_request_groups, presence_requests, presence_request_slots, presence_answers,
    presence_handovers, presence_request_events TO manbitna_app;
GRANT UPDATE (state, next_escalation_at, escalation_level, reason) ON presence_requests TO manbitna_app;

-- Constitution IV: a request changes only by leaving `open` once (hand-over, close, cancel), by its
-- escalation schedule while open, and by the retention job removing the medical label (R4). Every other
-- column is fixed at send; each change also appends its event.
CREATE FUNCTION app.presence_requests_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    IF (to_jsonb(NEW) - 'state' - 'next_escalation_at' - 'escalation_level' - 'reason')
           IS DISTINCT FROM (to_jsonb(OLD) - 'state' - 'next_escalation_at' - 'escalation_level' - 'reason')
       OR (NEW.state IS DISTINCT FROM OLD.state AND OLD.state <> 'open')
       OR (OLD.state <> 'open' AND (NEW.next_escalation_at IS DISTINCT FROM OLD.next_escalation_at
                                    OR NEW.escalation_level IS DISTINCT FROM OLD.escalation_level))
       OR NEW.escalation_level < OLD.escalation_level
       OR (NEW.reason IS DISTINCT FROM OLD.reason
           AND NOT (OLD.reason = 'medical_emergency' AND NEW.reason = 'urgent_reason_removed' AND OLD.state <> 'open')) THEN
        RAISE EXCEPTION 'a presence request leaves open once and is otherwise unchanged'
            USING ERRCODE = '42501', CONSTRAINT = 'presence_requests_append_only';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.presence_requests_guard() FROM PUBLIC;
CREATE TRIGGER presence_requests_guard BEFORE UPDATE ON presence_requests
    FOR EACH ROW EXECUTE FUNCTION app.presence_requests_guard();
