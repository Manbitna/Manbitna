-- 005 FR-043, 054 FR-017: what each member has already seen of a private thread. It is theirs alone: row
-- security hides it from the other participant and from every other member of the school.

CREATE TABLE inbox_thread_reads (
    school_id     uuid NOT NULL REFERENCES schools (id),
    thread_id     uuid NOT NULL,
    membership_id uuid NOT NULL,
    read_at       timestamptz NOT NULL,
    PRIMARY KEY (school_id, thread_id, membership_id),
    FOREIGN KEY (school_id, thread_id) REFERENCES inbox_threads (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);

-- Threads written before today count as read by the people in them.
INSERT INTO inbox_thread_reads (school_id, thread_id, membership_id, read_at)
SELECT t.school_id, t.id, m.id, now()
FROM inbox_threads t JOIN memberships m ON m.school_id = t.school_id
 AND (m.id = t.teacher_membership_id
      OR (m.person_id = t.participant_person_id AND m.role = t.participant_role)
      OR m.id = (SELECT e.assignee_id FROM inbox_thread_events e
                 WHERE e.school_id = t.school_id AND e.thread_id = t.id AND e.kind = 'assigned'
                 ORDER BY e.sequence DESC LIMIT 1));

SELECT app.enable_tenant_rls('inbox_thread_reads');
CREATE POLICY inbox_thread_reads_own ON inbox_thread_reads AS RESTRICTIVE FOR ALL TO manbitna_app
    USING (membership_id = app.current_membership_id())
    WITH CHECK (membership_id = app.current_membership_id());
GRANT SELECT, INSERT, UPDATE (read_at) ON inbox_thread_reads TO manbitna_app;

-- 012 FR-019: the role picker words a role for the person before it is entered. Both functions below keep their
-- rules; only the last column is new.
ALTER TYPE app.membership_choice ADD ATTRIBUTE person_form_of_address text;

CREATE OR REPLACE FUNCTION app.account_memberships(p_session_id uuid, p_account_id uuid) RETURNS SETOF app.membership_choice
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT p_session_id, p_account_id, m.id, s.id, s.slug, s.name_ar, s.name_latin, s.status::text,
           m.role::text, p.id, p.name_ar, p.name_latin, s.palette_id, s.typeface, p.form_of_address
      FROM public.memberships m
      JOIN public.schools s ON s.id = m.school_id
      JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
     WHERE m.account_id = p_account_id
       AND m.status = 'active'
       AND s.status <> 'closed'
       AND m.starts_on <= (now() AT TIME ZONE s.timezone)::date
       AND (m.ends_on IS NULL OR m.ends_on > (now() AT TIME ZONE s.timezone)::date)
     ORDER BY s.slug, m.role
$$;

CREATE OR REPLACE FUNCTION app.my_memberships(p_token_hash bytea) RETURNS SETOF app.membership_choice
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_token_hash);
    v_session_id uuid;
BEGIN
    IF v_account_id IS NULL THEN
        -- A bound session lists what it opens and nothing else: no other school, no other role.
        RETURN QUERY
        SELECT b.session_id, b.account_id, m.id, s.id, s.slug, s.name_ar, s.name_latin, s.status::text,
               CASE WHEN m.role = 'support' THEN 'director' ELSE m.role::text END,
               p.id, p.name_ar, p.name_latin, s.palette_id, s.typeface, p.form_of_address
          FROM app.bound_session(p_token_hash) b
          JOIN public.memberships m ON m.id = b.membership_id
          JOIN public.schools s ON s.id = m.school_id AND s.status <> 'closed'
          JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id;
        RETURN;
    END IF;
    SELECT s.id INTO v_session_id FROM public.auth_sessions s WHERE s.token_hash = p_token_hash;
    RETURN QUERY SELECT * FROM app.account_memberships(v_session_id, v_account_id);
END
$$;
