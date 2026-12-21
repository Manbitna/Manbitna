-- 0091: student behaviour notes (feature 040). One row per pupil; versions and events are
-- append-only (constitution IV), so every table grants SELECT and INSERT only. Families read a note
-- only through its 005 child-specific item (app.behaviour_note_for_item); staff read through RLS:
-- a current director, or the note's author (040 FR-019, FR-026).

CREATE TYPE behaviour_kind AS ENUM ('praise', 'concern', 'incident');
CREATE TYPE behaviour_audience AS ENUM ('direction', 'guardians', 'both');
CREATE TYPE behaviour_event_kind AS ENUM (
    'direction_acknowledged', 'forwarded', 'called', 'follow_up_set', 'follow_up_cleared', 'withdrawn'
);

CREATE TABLE behaviour_notes (
    id                   uuid NOT NULL,
    school_id            uuid NOT NULL REFERENCES schools (id),
    client_note_id       uuid NOT NULL,
    student_id           uuid NOT NULL,
    author_membership_id uuid NOT NULL,
    author_role          role NOT NULL CHECK (author_role IN ('teacher', 'director')),
    group_id             uuid,
    session_ref          uuid,
    audience             behaviour_audience NOT NULL,
    batch_id             uuid,
    sent_at              timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, id),
    UNIQUE (school_id, author_membership_id, client_note_id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, author_membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id)
);
CREATE INDEX behaviour_notes_student ON behaviour_notes (school_id, student_id, sent_at DESC);
CREATE INDEX behaviour_notes_author ON behaviour_notes (school_id, author_membership_id, sent_at DESC);
CREATE INDEX behaviour_notes_session ON behaviour_notes (school_id, session_ref) WHERE session_ref IS NOT NULL;
CREATE INDEX behaviour_notes_feed ON behaviour_notes (school_id, sent_at DESC, id DESC);

CREATE TABLE behaviour_note_versions (
    school_id           uuid NOT NULL REFERENCES schools (id),
    note_id             uuid NOT NULL,
    version             smallint NOT NULL CHECK (version > 0),
    kind                behaviour_kind NOT NULL,
    motives             text[] NOT NULL CHECK (cardinality(motives) > 0),
    body                text CHECK (body IS NULL OR (btrim(body) = body AND body <> '' AND char_length(body) <= 280)),
    reason              text CHECK (reason IS NULL OR (btrim(reason) = reason AND reason <> '' AND char_length(reason) <= 280)),
    actor_membership_id uuid NOT NULL,
    at                  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, note_id, version),
    CHECK ((version = 1) = (reason IS NULL)),
    -- «أخرى» needs text (FR-006); the preset keys themselves are checked in Rust.
    CHECK (NOT (kind::text || '.other' = ANY (motives)) OR body IS NOT NULL),
    FOREIGN KEY (school_id, note_id) REFERENCES behaviour_notes (school_id, id),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id)
);

CREATE TABLE behaviour_note_events (
    id                  uuid NOT NULL,
    school_id           uuid NOT NULL REFERENCES schools (id),
    note_id             uuid NOT NULL,
    kind                behaviour_event_kind NOT NULL,
    actor_membership_id uuid NOT NULL,
    at                  timestamptz NOT NULL DEFAULT now(),
    reason              text CHECK (reason IS NULL OR (btrim(reason) = reason AND reason <> '' AND char_length(reason) <= 280)),
    direction_word      text CHECK (direction_word IS NULL OR (btrim(direction_word) = direction_word AND direction_word <> '' AND char_length(direction_word) <= 280)),
    ack_requested       boolean,
    follow_up_on        date,
    contact_attempt_id  uuid,
    PRIMARY KEY (school_id, id),
    CHECK ((kind = 'withdrawn') = (reason IS NOT NULL)),
    CHECK (kind = 'forwarded' OR (direction_word IS NULL AND ack_requested IS NULL)),
    CHECK (kind <> 'forwarded' OR ack_requested IS NOT NULL),
    CHECK ((kind = 'follow_up_set') = (follow_up_on IS NOT NULL)),
    CHECK ((kind = 'called') = (contact_attempt_id IS NOT NULL)),
    FOREIGN KEY (school_id, note_id) REFERENCES behaviour_notes (school_id, id),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, contact_attempt_id) REFERENCES family_contact_attempts (school_id, id)
);
CREATE INDEX behaviour_note_events_note ON behaviour_note_events (school_id, note_id, at);
-- Two directors acknowledging at once record one acknowledgement (FR-020); one withdrawal (FR-029).
CREATE UNIQUE INDEX behaviour_note_events_once ON behaviour_note_events (school_id, note_id, kind)
    WHERE kind IN ('direction_acknowledged', 'withdrawn');
-- A retried call outcome (same 004 attempt) records one `called` event (FR-022).
CREATE UNIQUE INDEX behaviour_note_events_call ON behaviour_note_events (school_id, contact_attempt_id)
    WHERE kind = 'called';

-- The insert-only link to the 005 child-specific item, one per note (research §2).
CREATE TABLE behaviour_note_items (
    school_id uuid NOT NULL REFERENCES schools (id),
    note_id   uuid NOT NULL,
    item_id   uuid NOT NULL,
    at        timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, note_id),
    UNIQUE (school_id, item_id),
    FOREIGN KEY (school_id, note_id) REFERENCES behaviour_notes (school_id, id),
    FOREIGN KEY (school_id, item_id) REFERENCES inbox_child_items (school_id, id)
);

CREATE TABLE behaviour_note_reads (
    school_id     uuid NOT NULL REFERENCES schools (id),
    note_id       uuid NOT NULL,
    membership_id uuid NOT NULL,
    at            timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (school_id, note_id) REFERENCES behaviour_notes (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX behaviour_note_reads_note ON behaviour_note_reads (school_id, note_id, membership_id, at DESC);

CREATE TABLE behaviour_note_staff_messages (
    id                   uuid NOT NULL,
    school_id            uuid NOT NULL REFERENCES schools (id),
    note_id              uuid NOT NULL,
    sender_membership_id uuid NOT NULL,
    body                 text NOT NULL CHECK (btrim(body) = body AND body <> '' AND char_length(body) <= 1000),
    at                   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, id),
    FOREIGN KEY (school_id, note_id) REFERENCES behaviour_notes (school_id, id),
    FOREIGN KEY (school_id, sender_membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX behaviour_note_staff_messages_note ON behaviour_note_staff_messages (school_id, note_id, at);

SELECT app.enable_tenant_rls(t::regclass) FROM unnest(ARRAY[
    'behaviour_notes', 'behaviour_note_versions', 'behaviour_note_events', 'behaviour_note_items',
    'behaviour_note_reads', 'behaviour_note_staff_messages'
]) AS t;
GRANT SELECT, INSERT ON behaviour_notes, behaviour_note_versions, behaviour_note_events, behaviour_note_items,
    behaviour_note_reads, behaviour_note_staff_messages TO manbitna_app;

-- Who reads a note (FR-019, FR-026): a current Director, or its author. The author keeps reading her
-- own notes after her assignment ends (FR-026; writing, correcting and withdrawing re-check reach in
-- the app). Change this one predicate if the founder decides otherwise. Guardians, students,
-- administrators and finance officers read nothing here.
CREATE FUNCTION app.behaviour_note_readable(p_author uuid) RETURNS boolean
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT (SELECT app.current_actor_kind()) = 'user' AND (
            (SELECT app.current_actor_role()) = 'director'
            OR ((SELECT app.current_actor_role()) = 'teacher' AND p_author = (SELECT app.current_membership_id())))
    $$;
REVOKE EXECUTE ON FUNCTION app.behaviour_note_readable(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.behaviour_note_readable(uuid) TO manbitna_app;

CREATE POLICY behaviour_notes_readers ON behaviour_notes AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING (app.behaviour_note_readable(author_membership_id));
-- Writing goes through the app's checks; the row must be the writer's own, as teacher or director.
CREATE POLICY behaviour_notes_writer ON behaviour_notes AS RESTRICTIVE FOR INSERT TO manbitna_app
    WITH CHECK (author_membership_id = (SELECT app.current_membership_id())
                AND author_role::text = (SELECT app.current_actor_role())
                AND (SELECT app.current_actor_role()) IN ('teacher', 'director'));
-- The child tables follow their note: the subquery itself runs under behaviour_notes' policy.
DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['behaviour_note_versions', 'behaviour_note_events', 'behaviour_note_items',
                             'behaviour_note_reads', 'behaviour_note_staff_messages'] LOOP
        EXECUTE format('CREATE POLICY %I ON %I AS RESTRICTIVE FOR ALL TO manbitna_app
            USING (EXISTS (SELECT FROM behaviour_notes n WHERE n.school_id = %I.school_id AND n.id = %I.note_id))
            WITH CHECK (EXISTS (SELECT FROM behaviour_notes n WHERE n.school_id = %I.school_id AND n.id = %I.note_id))',
            t || '_through_note', t, t, t, t, t);
    END LOOP;
END
$$;

-- The family's copy of the note behind a child-specific item, for the guardian it was sent to
-- (FR-016, FR-033). Keyed by the item's notice id (what the guardian's client holds). Returns NULL
-- unless the caller is a guardian recipient of that notice with a live verified link to its pupil
-- (005's path check), and NULL for a withdrawn note the family never opened (FR-029). Never returns
-- batch_id, other pupils or recipients; motives keep «أخرى» out (the app words the rest).
CREATE FUNCTION app.behaviour_note_for_item(p_notice_id uuid) RETURNS jsonb
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        WITH me AS (
            SELECT r.id AS recipient_id
            FROM inbox_live_paths p
            JOIN inbox_recipients r ON r.school_id = p.school_id AND r.id = p.recipient_id
            WHERE p.school_id = (SELECT app.current_school_id()) AND r.notice_id = p_notice_id
              AND (SELECT app.current_actor_kind()) = 'user' AND (SELECT app.current_actor_role()) = 'guardian'
              AND r.addressed_role = 'guardian' AND r.person_id = (SELECT app.current_person_id())
            LIMIT 1
        ), note AS (
            SELECT n.*, ci.student_id AS item_student
            FROM inbox_child_items ci
            JOIN behaviour_note_items bi ON bi.school_id = ci.school_id AND bi.item_id = ci.id
            JOIN behaviour_notes n ON n.school_id = bi.school_id AND n.id = bi.note_id
            WHERE ci.school_id = (SELECT app.current_school_id()) AND ci.notice_id = p_notice_id
              AND ci.item_type = 'behaviour_note' AND n.student_id = ci.student_id
              AND EXISTS (SELECT FROM me)
        ), withdrawn AS (
            SELECT e.reason, e.at FROM behaviour_note_events e JOIN note ON e.school_id = note.school_id AND e.note_id = note.id
            WHERE e.kind = 'withdrawn'
        ), opened AS (
            SELECT EXISTS (SELECT FROM inbox_recipient_receipts rc JOIN me ON rc.recipient_id = me.recipient_id
                           WHERE rc.school_id = (SELECT app.current_school_id())) AS was_opened
        )
        SELECT jsonb_build_object(
            'note_id', note.id,
            'student_id', note.student_id,
            'sex', s.sex::text,
            'author_name', coalesce(ap.name_ar, ap.name_latin),
            'author_sex', ap.form_of_address,
            'sent_at', note.sent_at,
            'withdrawn', (SELECT jsonb_build_object('reason', w.reason, 'at', w.at) FROM withdrawn w),
            -- The director's signed word of a forward, shown apart from the author's text (FR-021).
            'direction_word', (SELECT e.direction_word FROM behaviour_note_events e
                               WHERE e.school_id = note.school_id AND e.note_id = note.id AND e.kind = 'forwarded'
                               ORDER BY e.at DESC LIMIT 1),
            'versions', (SELECT jsonb_agg(jsonb_build_object(
                    'version', v.version, 'kind', v.kind::text,
                    'motives', to_jsonb(ARRAY(SELECT m FROM unnest(v.motives) m WHERE m NOT LIKE '%.other')),
                    'body', v.body, 'at', v.at) ORDER BY v.version)
                FROM behaviour_note_versions v WHERE v.school_id = note.school_id AND v.note_id = note.id))
        FROM note
        JOIN students s ON s.school_id = note.school_id AND s.id = note.student_id
        JOIN memberships am ON am.school_id = note.school_id AND am.id = note.author_membership_id
        JOIN persons ap ON ap.school_id = am.school_id AND ap.id = am.person_id
        WHERE NOT EXISTS (SELECT FROM withdrawn) OR (SELECT was_opened FROM opened)
    $$;
REVOKE EXECUTE ON FUNCTION app.behaviour_note_for_item(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.behaviour_note_for_item(uuid) TO manbitna_app;

-- The director's unread count for the navigation badge (FR-019), read in the request context query
-- (`db::context::read_actor`, LATERAL after app.begin_request, like app.suggestion_facts), so it costs
-- no round trip. It takes begin_request's membership so the planner must run it after the context is
-- set. 0 for every other role.
CREATE FUNCTION app.behaviour_unread(p_membership_id uuid) RETURNS bigint
    LANGUAGE plpgsql VOLATILE
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF p_membership_id IS DISTINCT FROM app.current_membership_id()
       OR app.current_actor_role() IS DISTINCT FROM 'director' THEN
        RETURN 0;
    END IF;
    RETURN (SELECT count(*) FROM public.behaviour_notes n
            WHERE n.school_id = app.current_school_id()
              AND NOT EXISTS (SELECT FROM public.behaviour_note_reads rd
                              WHERE rd.school_id = n.school_id AND rd.note_id = n.id
                                AND rd.membership_id = p_membership_id));
END
$$;
REVOKE EXECUTE ON FUNCTION app.behaviour_unread(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.behaviour_unread(uuid) TO manbitna_app;
