-- 0014: the operator console entry, the list of support operators, and scoped grants (feature 001
-- T076, T080, T081, T084; US6, US7; research R2, R12, R14; data-model.md "Database functions").
--
-- 1. A platform-level entry for operators. `app.begin_operator_request` needs a support grant for a
--    school, so it cannot serve the console that lists schools and shows usage. `app.begin_operator_console`
--    is the separate, minimal entry: it proves the session is an active platform operator and writes a
--    context with NO school (`actor_kind = 'operator'`, `school_id` NULL). With no school, every tenant
--    policy (`school_id = app.current_school_id()`) matches nothing, so the context reaches no school
--    record by construction. What it can read is exactly what the two functions below return (school
--    metadata, usage), which is why they exist.
-- 2. `app.support_operators()`: the school's administrators choose the operator of a support grant, so
--    they need the active operators' addresses. `platform_operators` and `accounts` have no grant to
--    manbitna_app.
-- 3. Scoped grants (data-model.md `Permission grant.scope`): only `cover_announcements` can be scoped,
--    to one group. `app.begin_request` returns the permissions of the actor as one flat list, so a
--    grant that is scoped must not be in it: it would silently become a school-wide permission.
--    Features that own a scope (004 for cover announcements) read their scoped grants themselves.
--
-- Every new function is SECURITY DEFINER with an explicit search_path, revoked from PUBLIC, and
-- granted to manbitna_app only where the app calls it (access_tests::APP_CALLABLE_FUNCTIONS).

-- ---------------------------------------------------------------------------------------------
-- 3. Scoped grants
-- ---------------------------------------------------------------------------------------------

ALTER TABLE permission_grants ADD CONSTRAINT permission_grants_scope_valid
    CHECK (scope IS NULL
        OR (permission = 'cover_announcements'
            AND jsonb_typeof(scope) = 'object'
            AND coalesce(jsonb_typeof(scope -> 'group_id') = 'string', false)));

-- app.begin_request of 0008, with one change: the permissions of the request are the UNSCOPED grants
-- (`g.scope IS NULL`). Everything else is as in 0008.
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
                   v_school.contact_email, v_school.contact_address);
    RETURN NEXT v_actor;
END
$$;

-- ---------------------------------------------------------------------------------------------
-- 1. The operator console entry
-- ---------------------------------------------------------------------------------------------

-- A platform operator's console request: a live session whose account is an active platform
-- operator. Writes a context with no school (`actor_kind = 'operator'`, `school_id` NULL), so no
-- tenant table shows a row. No row, and no context, for anything else. Nothing is audited: no
-- school's record is touched. Like every entry function it can be called once per transaction.
CREATE FUNCTION app.begin_operator_console(p_token_hash bytea) RETURNS TABLE (account_id uuid, email text)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account uuid := app.session_account(p_token_hash);
BEGIN
    IF v_account IS NULL
       OR NOT EXISTS (SELECT FROM public.platform_operators o WHERE o.account_id = v_account AND o.removed_at IS NULL) THEN
        RETURN;
    END IF;
    PERFORM app.set_request_context(NULL, v_account, NULL, NULL, 'operator', ARRAY[]::text[], 'operator');
    RETURN QUERY SELECT a.id, a.email::text FROM public.accounts a WHERE a.id = v_account;
END
$$;

-- Private: the context must be the console's (an operator, with no school).
CREATE FUNCTION app.require_operator_console() RETURNS void
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'operator' OR app.current_school_id() IS NOT NULL THEN
        RAISE EXCEPTION 'the operator console only' USING ERRCODE = '42501';
    END IF;
END
$$;

-- The schools as the console shows them: metadata only (FR-021). No count of people, no name of a
-- person, nothing from a school's tables but the school row itself. `support_grant_ends_at` is when
-- the calling operator's support grant for the school ends, NULL when none is in force.
CREATE FUNCTION app.operator_schools(p_school_id uuid DEFAULT NULL)
    RETURNS TABLE (school_id uuid, slug text, name_ar text, name_latin text, status text,
                   created_at timestamptz, support_grant_ends_at timestamptz)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_operator_console();
    RETURN QUERY
    SELECT s.id, s.slug, s.name_ar, s.name_latin, s.status::text, s.created_at,
           (SELECT max(g.ends_at) FROM public.support_grants g
             WHERE g.school_id = s.id AND g.operator_account_id = app.current_account_id()
               AND g.revoked_at IS NULL AND g.starts_at <= now() AND g.ends_at > now())
      FROM public.schools s
     WHERE p_school_id IS NULL OR s.id = p_school_id
     ORDER BY s.name_ar, s.id;
END
$$;

-- ---------------------------------------------------------------------------------------------
-- 2. The operators a school can choose for a support grant
-- ---------------------------------------------------------------------------------------------

-- Only a member who can manage the school (the director, or an administrator holding manage_roles)
-- may list them. `active` is false for an operator who was removed or whose account is disabled, so a
-- past grant can still be named.
CREATE FUNCTION app.support_operators() RETURNS TABLE (account_id uuid, email text, active boolean)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'user' OR NOT app.can_manage_school() THEN
        RAISE EXCEPTION 'only those who manage the school may list the support operators' USING ERRCODE = '42501';
    END IF;
    RETURN QUERY
    SELECT o.account_id, a.email::text, (o.removed_at IS NULL AND a.disabled_at IS NULL)
      FROM public.platform_operators o
      JOIN public.accounts a ON a.id = o.account_id
     ORDER BY a.email;
END
$$;

REVOKE EXECUTE ON FUNCTION
    app.begin_operator_console(bytea),
    app.require_operator_console(),
    app.operator_schools(uuid),
    app.support_operators()
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION
    app.begin_operator_console(bytea),
    app.operator_schools(uuid),
    app.support_operators()
    TO manbitna_app;
