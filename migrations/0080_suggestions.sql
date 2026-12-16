-- 0080: the school suggestion box (feature 030, data-model.md). Text is never updated, every director
-- action is an event, nothing is deleted.

CREATE TABLE suggestion_participation (
    school_id          uuid PRIMARY KEY REFERENCES schools (id),
    staff_enabled      boolean NOT NULL DEFAULT false,
    guardians_enabled  boolean NOT NULL DEFAULT false
);

CREATE TABLE suggestions (
    id                uuid PRIMARY KEY,
    school_id         uuid NOT NULL REFERENCES schools (id),
    author_person_id  uuid NOT NULL,
    author_role       role NOT NULL CHECK (author_role IN ('teacher', 'administrator', 'finance_officer', 'guardian')),
    body              text NOT NULL CHECK (body = btrim(body, E' \t\r\n') AND char_length(body) BETWEEN 1 AND 1000),
    sent_at           timestamptz NOT NULL DEFAULT now(),
    state             text NOT NULL DEFAULT 'received' CHECK (state IN ('received', 'review', 'adopted', 'deferred')),
    version           integer NOT NULL DEFAULT 1,
    seen_version      integer NOT NULL DEFAULT 1,
    decided_version   integer,
    activity_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, author_person_id) REFERENCES persons (school_id, id)
);
CREATE INDEX suggestions_queue ON suggestions (school_id, (decided_version IS NULL), sent_at);
CREATE INDEX suggestions_author ON suggestions (school_id, author_person_id, author_role, activity_at);

CREATE TABLE suggestion_events (
    school_id            uuid NOT NULL REFERENCES schools (id),
    suggestion_id        uuid NOT NULL,
    version              integer NOT NULL,
    state                text NOT NULL CHECK (state IN ('review', 'adopted', 'deferred')),
    explanation          text CHECK (char_length(explanation) BETWEEN 1 AND 1000),
    correction_reason    text CHECK (char_length(correction_reason) BETWEEN 1 AND 1000),
    actor_membership_id  uuid NOT NULL,
    at                   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, suggestion_id, version),
    CONSTRAINT suggestion_events_explained CHECK (state = 'review' OR explanation IS NOT NULL),
    FOREIGN KEY (school_id, suggestion_id) REFERENCES suggestions (school_id, id),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id)
);

SELECT app.enable_tenant_rls('suggestion_participation');
SELECT app.enable_tenant_rls('suggestions');
SELECT app.enable_tenant_rls('suggestion_events');

GRANT SELECT, INSERT, UPDATE (staff_enabled, guardians_enabled) ON suggestion_participation TO manbitna_app;
GRANT SELECT, INSERT ON suggestions TO manbitna_app;
GRANT UPDATE (state, version, seen_version, decided_version, activity_at) ON suggestions TO manbitna_app;
GRANT SELECT, INSERT ON suggestion_events TO manbitna_app;

-- Who may send or read is decided in Rust (domain::suggestions::access). The database only keeps a
-- suggestion private: its author, in the role they sent it in, and the directors.
CREATE POLICY suggestions_private ON suggestions AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING ((SELECT app.current_actor_role()) = 'director'
        OR (author_person_id = (SELECT app.current_person_id())
            AND author_role::text = (SELECT app.current_actor_role())));
CREATE POLICY suggestion_events_private ON suggestion_events AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING (EXISTS (SELECT FROM public.suggestions s WHERE s.id = suggestion_events.suggestion_id));

-- The records domain::suggestions::access decides on; no rule lives here. A function so the statement
-- that runs app.begin_request can read them without another round trip, and VOLATILE so that it sees
-- the context that call wrote.
CREATE FUNCTION app.suggestion_facts()
    RETURNS TABLE (teaching boolean, guardian boolean, staff_enabled boolean, guardians_enabled boolean, history boolean)
    LANGUAGE plpgsql VOLATILE
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_person uuid := app.current_person_id();
    v_role text := app.current_actor_role();
    v_today date;
BEGIN
    SELECT (now() AT TIME ZONE s.timezone)::date INTO v_today FROM public.schools s WHERE s.id = app.current_school_id();
    RETURN QUERY SELECT
        v_role = 'teacher' AND EXISTS (
            SELECT FROM public.staff st
             WHERE st.person_id = v_person AND st.starts_on <= v_today AND (st.ends_on IS NULL OR v_today < st.ends_on)
               AND (EXISTS (SELECT FROM public.teaching_assignments t
                             WHERE t.staff_id = st.id AND t.starts_on <= v_today AND (t.ends_on IS NULL OR v_today < t.ends_on))
                    OR EXISTS (SELECT FROM public.cover_assignments ca JOIN public.sessions cs ON cs.id = ca.session_id
                                WHERE ca.substitute_staff_id = st.id AND ca.ended_at IS NULL AND cs.session_date = v_today))),
        v_role = 'guardian' AND EXISTS (
            SELECT FROM public.guardian_links l JOIN public.guardians g ON g.id = l.guardian_id
             WHERE g.person_id = v_person AND l.verified_at IS NOT NULL
               AND l.starts_on <= v_today AND (l.ends_on IS NULL OR v_today < l.ends_on)),
        coalesce((SELECT p.staff_enabled FROM public.suggestion_participation p), false),
        coalesce((SELECT p.guardians_enabled FROM public.suggestion_participation p), false),
        EXISTS (SELECT FROM public.suggestions x WHERE x.author_person_id = v_person AND x.author_role::text = v_role);
END
$$;
REVOKE EXECUTE ON FUNCTION app.suggestion_facts() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.suggestion_facts() TO manbitna_app;
