-- 0009: three more entry functions for user story 1 (feature 001 T042, T043; data-model.md
-- "Database functions"). Every one is SECURITY DEFINER with an explicit search_path, is revoked from
-- PUBLIC, and is granted to manbitna_app alone. They are listed in
-- access_tests::APP_CALLABLE_FUNCTIONS in the same change.

-- What a person sees on opening an invitation link, before any session exists: the school, the
-- role and the invited name. The invitations table is a tenant table, so the unauthenticated page
-- cannot read it; this function is the one door. It returns a row only for a link that can still be
-- accepted (pending, not expired, membership still invited, school not closed). Unknown, used,
-- expired and revoked links look the same: no row. It never returns the email address or the token.
CREATE FUNCTION app.invitation_preview(p_token_hash bytea)
    RETURNS TABLE (school_slug text, school_name_ar text, school_name_latin text, palette_id text,
                   typeface text, default_language text, digit_system text, role text,
                   person_name_ar text, person_name_latin text)
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT s.slug, s.name_ar, s.name_latin, s.palette_id, s.typeface, s.default_language,
           s.digit_system::text, m.role::text, p.name_ar, p.name_latin
      FROM public.invitations i
      JOIN public.schools s ON s.id = i.school_id AND s.status <> 'closed'
      JOIN public.memberships m ON m.school_id = i.school_id AND m.id = i.membership_id AND m.status = 'invited'
      JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
     WHERE i.token_hash = p_token_hash AND i.status = 'pending' AND i.expires_at > now()
$$;

-- The state of the latest sign-in code of an address, so that a failed verification can say whether
-- the code was wrong (with the tries left), locked, or expired. No row when the address has no
-- code at all (an unknown address, or none requested): the caller then answers as for a wrong code.
CREATE FUNCTION app.sign_in_code_status(p_email citext)
    RETURNS TABLE (attempts smallint, expired boolean, consumed boolean)
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT c.attempts, c.expires_at <= now(), c.consumed_at IS NOT NULL
      FROM public.sign_in_codes c
     WHERE c.email = p_email
     ORDER BY c.created_at DESC
     LIMIT 1
$$;

-- Ends every live session of the account that owns the presented token: "sign out of all devices"
-- (FR-010) for a session that has no usable membership, and so no school context for
-- app.revoke_sessions to audit in. Possessing a live token is the proof of identity, as for
-- app.sign_out. Returns how many sessions ended; an unknown, expired or revoked token ends nothing.
CREATE FUNCTION app.sign_out_all(p_session_token_hash bytea) RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid;
    v_count integer;
BEGIN
    SELECT s.account_id INTO v_account_id FROM public.auth_sessions s
     WHERE s.token_hash = p_session_token_hash AND s.revoked_at IS NULL AND s.expires_at > now();
    IF NOT FOUND THEN
        RETURN 0;
    END IF;
    UPDATE public.auth_sessions SET revoked_at = now(), revoked_reason = 'sign out all'
     WHERE account_id = v_account_id AND revoked_at IS NULL;
    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END
$$;

REVOKE EXECUTE ON FUNCTION
    app.invitation_preview(bytea),
    app.sign_in_code_status(citext),
    app.sign_out_all(bytea)
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION
    app.invitation_preview(bytea),
    app.sign_in_code_status(citext),
    app.sign_out_all(bytea)
    TO manbitna_app;
