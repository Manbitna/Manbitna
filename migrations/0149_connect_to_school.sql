-- 065: single-use handoff credentials from manbitna.com/connect to {slug}.manbitna.com/connect/enter.
-- No session cookie or auth_sessions row is ever written on manbitna.com.
-- Only SHA-256 hashes of 32-byte random tokens are stored. Owner only; zero grants to manbitna_app.

CREATE TABLE public.connect_handoffs (
    token_hash  bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    account_id  uuid NOT NULL REFERENCES public.accounts (id),
    -- NULL for a 5-minute school-choice grant; target school UUID for a 60-second entry ticket.
    school_id   uuid REFERENCES public.schools (id),
    expires_at  timestamptz NOT NULL,
    used_at     timestamptz
);

CREATE INDEX connect_handoffs_expires ON public.connect_handoffs (expires_at);
ALTER TABLE public.connect_handoffs ENABLE ROW LEVEL SECURITY;

-- Checks attempts and expiry like app.verify_sign_in_code, consumes the code, and returns:
--   - 0 rows when the code is wrong, expired, locked, consumed, or the account is disabled;
--   - 1 row with outcome = 'empty' when the account has no active non-support school membership;
--   - all active non-support memberships of the sole school with outcome = 'ticket' (mints a 60s ticket);
--   - all active non-support memberships across schools with outcome = 'grant' (mints a 5m choice grant).
CREATE FUNCTION app.verify_connect_code(p_email citext, p_code_hmac bytea, p_token_hash bytea)
    RETURNS TABLE (
        outcome text,
        school_id uuid,
        school_slug text,
        school_name_ar text,
        school_name_latin text,
        palette_id text,
        role text,
        person_name_ar text,
        person_name_latin text,
        person_form_of_address text
    )
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_code_id uuid;
    v_account_id uuid;
    v_school_count integer;
    v_single_school_id uuid;
BEGIN
    SELECT c.id INTO v_code_id FROM public.sign_in_codes c
     WHERE c.email = p_email AND c.consumed_at IS NULL AND c.expires_at > now() AND c.attempts < 5
       AND c.code_hmac = p_code_hmac
     ORDER BY c.created_at DESC LIMIT 1 FOR UPDATE;
    IF NOT FOUND THEN
        UPDATE public.sign_in_codes c SET attempts = c.attempts + 1
         WHERE c.email = p_email AND c.consumed_at IS NULL AND c.expires_at > now() AND c.attempts < 5;
        RETURN;
    END IF;

    SELECT a.id INTO v_account_id FROM public.accounts a
     WHERE a.email = p_email AND a.disabled_at IS NULL;
    IF NOT FOUND THEN
        RETURN;
    END IF;

    UPDATE public.sign_in_codes SET consumed_at = now() WHERE id = v_code_id;
    DELETE FROM public.connect_handoffs WHERE expires_at < now() - interval '1 day';

    SELECT count(DISTINCT m.school_id), min(m.school_id::text)::uuid
      INTO v_school_count, v_single_school_id
      FROM app.account_memberships(NULL, v_account_id) m
     WHERE m.membership_id IS NOT NULL AND m.role <> 'support';

    IF v_school_count = 0 THEN
        RETURN QUERY SELECT 'empty'::text, NULL::uuid, NULL::text, NULL::text, NULL::text,
                            NULL::text, NULL::text, NULL::text, NULL::text, NULL::text;
        RETURN;
    END IF;

    IF v_school_count = 1 THEN
        INSERT INTO public.connect_handoffs (token_hash, account_id, school_id, expires_at)
        VALUES (p_token_hash, v_account_id, v_single_school_id, now() + interval '60 seconds');
        RETURN QUERY
            SELECT 'ticket'::text, m.school_id, m.school_slug, m.school_name_ar, m.school_name_latin,
                   m.palette_id, m.role, m.person_name_ar, m.person_name_latin, m.person_form_of_address
              FROM app.account_memberships(NULL, v_account_id) m
             WHERE m.school_id = v_single_school_id AND m.role <> 'support';
        RETURN;
    END IF;

    INSERT INTO public.connect_handoffs (token_hash, account_id, school_id, expires_at)
    VALUES (p_token_hash, v_account_id, NULL, now() + interval '5 minutes');
    RETURN QUERY
        SELECT 'grant'::text, m.school_id, m.school_slug, m.school_name_ar, m.school_name_latin,
               m.palette_id, m.role, m.person_name_ar, m.person_name_latin, m.person_form_of_address
          FROM app.account_memberships(NULL, v_account_id) m
         WHERE m.membership_id IS NOT NULL AND m.role <> 'support';
END
$$;

-- Atomically consumes a 5-minute school-choice grant and mints a 60-second ticket bound to p_school_slug.
-- Returns 0 rows if the grant is unknown, expired, used, or the account has no active non-support
-- membership in that non-closed school.
CREATE FUNCTION app.exchange_connect_grant(p_grant_hash bytea, p_school_slug text, p_ticket_hash bytea)
    RETURNS TABLE (
        school_id uuid,
        school_slug text,
        school_name_ar text,
        school_name_latin text,
        palette_id text
    )
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_grant public.connect_handoffs;
    v_target_school_id uuid;
BEGIN
    UPDATE public.connect_handoffs h
       SET used_at = now()
     WHERE h.token_hash = p_grant_hash
       AND h.school_id IS NULL
       AND h.used_at IS NULL
       AND h.expires_at > now()
    RETURNING * INTO v_grant;
    IF NOT FOUND THEN
        RETURN;
    END IF;

    IF NOT EXISTS (SELECT FROM public.accounts a WHERE a.id = v_grant.account_id AND a.disabled_at IS NULL) THEN
        RETURN;
    END IF;

    SELECT m.school_id INTO v_target_school_id
      FROM app.account_memberships(NULL, v_grant.account_id) m
     WHERE m.school_slug = p_school_slug AND m.role <> 'support'
     LIMIT 1;
    IF NOT FOUND THEN
        RETURN;
    END IF;

    INSERT INTO public.connect_handoffs (token_hash, account_id, school_id, expires_at)
    VALUES (p_ticket_hash, v_grant.account_id, v_target_school_id, now() + interval '60 seconds');

    RETURN QUERY
        SELECT s.id, s.slug, s.name_ar, s.name_latin, s.palette_id
          FROM public.schools s
         WHERE s.id = v_target_school_id;
END
$$;

-- Atomically consumes a 60-second school-entry ticket bound to p_school_slug and starts a session.
-- Returns only active non-support memberships of that school; 0 rows on replay, expiry, mismatch,
-- disabled account, closed school, or ended membership.
CREATE FUNCTION app.redeem_connect_ticket(
    p_ticket_hash bytea,
    p_school_slug text,
    p_session_token_hash bytea,
    p_client public.client_kind,
    p_device_label text DEFAULT NULL
)
    RETURNS SETOF app.membership_choice
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_ticket public.connect_handoffs;
BEGIN
    UPDATE public.connect_handoffs h
       SET used_at = now()
     WHERE h.token_hash = p_ticket_hash
       AND h.school_id IS NOT NULL
       AND h.used_at IS NULL
       AND h.expires_at > now()
    RETURNING * INTO v_ticket;
    IF NOT FOUND THEN
        RETURN;
    END IF;

    IF NOT EXISTS (SELECT FROM public.accounts a WHERE a.id = v_ticket.account_id AND a.disabled_at IS NULL) THEN
        RETURN;
    END IF;

    IF NOT EXISTS (
        SELECT FROM app.account_memberships(NULL, v_ticket.account_id) m
         WHERE m.school_id = v_ticket.school_id
           AND m.school_slug = p_school_slug
           AND m.role <> 'support'
    ) THEN
        RETURN;
    END IF;

    RETURN QUERY
        SELECT * FROM app.start_session(v_ticket.account_id, p_session_token_hash, p_client, p_device_label) s
         WHERE s.school_id = v_ticket.school_id AND s.role <> 'support';
END
$$;

REVOKE ALL ON FUNCTION
    app.verify_connect_code(citext, bytea, bytea),
    app.exchange_connect_grant(bytea, text, bytea),
    app.redeem_connect_ticket(bytea, text, bytea, public.client_kind, text)
    FROM PUBLIC;

GRANT EXECUTE ON FUNCTION
    app.verify_connect_code(citext, bytea, bytea),
    app.exchange_connect_grant(bytea, text, bytea),
    app.redeem_connect_ticket(bytea, text, bytea, public.client_kind, text)
    TO manbitna_app;
