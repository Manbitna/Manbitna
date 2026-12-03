-- 0057: a person's grammatical form of address (feature 012 FR-019; data-model.md "Person form of
-- address"; research R11, R18).
--
-- `persons.form_of_address` is 'f' or 'm', NULL until someone sets it (NULL renders masculine forms).
-- It only changes wording: role titles agree with the person. Students keep `students.sex` (002).
-- The application may update it (column grant); who may is the person edit rules of the app
-- (`domain::can` with ManagePeople or ManageStaff), like the names. Imports never set it.
--
-- The request actor carries it so every page builds the gendered role title with no extra round
-- trip: `app.actor` gains the attribute last and `app.begin_request` (latest version in 0014) is
-- redefined with the one extra value. Nothing else returns `app.actor`.

ALTER TABLE persons ADD COLUMN form_of_address text
    CONSTRAINT persons_form_of_address_valid CHECK (form_of_address IN ('f', 'm'));
GRANT UPDATE (form_of_address) ON persons TO manbitna_app;

ALTER TYPE app.actor ADD ATTRIBUTE form_of_address text;

-- app.begin_request of 0014, with one change: the actor ends with the person's form of address; a
-- student who has none set reads it from `students.sex` (research R11: students' titles read that).
CREATE OR REPLACE FUNCTION app.begin_request(p_token_hash bytea, p_membership_id uuid) RETURNS SETOF app.actor
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_session public.auth_sessions;
    v_account public.accounts;
    v_m public.memberships;
    v_school public.schools;
    v_person public.persons;
    v_perms text[];
    v_sensitive boolean;
    v_idle interval;
    v_actor app.actor;
BEGIN
    SELECT * INTO v_session FROM public.auth_sessions s
     WHERE s.token_hash = p_token_hash AND s.revoked_at IS NULL AND s.expires_at > now();
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT * INTO v_account FROM public.accounts a WHERE a.id = v_session.account_id AND a.disabled_at IS NULL;
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT * INTO v_m FROM public.memberships m
     WHERE m.id = p_membership_id AND m.account_id = v_session.account_id AND m.status = 'active';
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT * INTO v_school FROM public.schools s WHERE s.id = v_m.school_id AND s.status <> 'closed';
    IF NOT FOUND
       OR v_m.starts_on > (now() AT TIME ZONE v_school.timezone)::date
       OR (v_m.ends_on IS NOT NULL AND v_m.ends_on <= (now() AT TIME ZONE v_school.timezone)::date) THEN
        RETURN;
    END IF;

    SELECT coalesce(array_agg(DISTINCT g.permission::text ORDER BY g.permission::text), ARRAY[]::text[])
      INTO v_perms
      FROM public.permission_grants g
     WHERE g.school_id = v_m.school_id AND g.membership_id = v_m.id
       AND g.scope IS NULL
       AND g.revoked_at IS NULL AND (g.ends_at IS NULL OR g.ends_at > now());
    v_sensitive := v_perms && ARRAY['tuition', 'salary_visibility'];
    v_idle := CASE WHEN v_sensitive THEN least(v_session.idle_timeout, interval '12 hours')
                   ELSE v_session.idle_timeout END;
    IF v_session.last_seen_at + v_idle < now() THEN
        RETURN;
    END IF;
    IF v_session.last_seen_at < now() - interval '5 minutes' OR v_idle < v_session.idle_timeout THEN
        UPDATE public.auth_sessions
           SET last_seen_at = CASE WHEN last_seen_at < now() - interval '5 minutes' THEN now() ELSE last_seen_at END,
               expires_at = CASE WHEN last_seen_at < now() - interval '5 minutes' THEN now() + interval '30 days' ELSE expires_at END,
               idle_timeout = v_idle
         WHERE id = v_session.id;
    END IF;

    SELECT * INTO v_person FROM public.persons p WHERE p.school_id = v_m.school_id AND p.id = v_m.person_id;

    PERFORM app.set_request_context(v_m.school_id, v_session.account_id, v_m.person_id, v_m.id,
                                    v_m.role::text, v_perms, 'user');

    v_actor := ROW(v_session.id, v_session.account_id, v_m.id, v_m.person_id, v_m.school_id,
                   v_m.role::text, v_perms, v_person.name_ar, v_person.name_latin,
                   v_account.email::text, v_account.preferred_language, v_account.appearance,
                   v_school.slug, v_school.status::text, v_school.name_ar, v_school.name_latin,
                   v_school.timezone, v_school.currency::text, v_school.currency_minor_units,
                   v_school.weekend_days, v_school.digit_system::text, v_school.month_names::text,
                   v_school.calendar_display::text, v_school.default_language, v_school.enabled_languages,
                   v_school.attendance_mode::text, v_school.phone_region::text, v_school.palette_id,
                   v_school.typeface, v_school.logo_object_key, v_school.contact_phone,
                   v_school.contact_email, v_school.contact_address,
                   coalesce(v_person.form_of_address,
                            CASE WHEN v_m.role = 'student' THEN
                                (SELECT left(st.sex::text, 1) FROM public.students st
                                  WHERE st.school_id = v_m.school_id AND st.person_id = v_m.person_id LIMIT 1)
                            END));
    RETURN NEXT v_actor;
END
$$;
