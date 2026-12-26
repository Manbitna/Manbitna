-- 053: the only writers of an operator access. Each checks the operator (by session) or the school's
-- manager (by context), and records what it did in the school's audit trail.

-- Private: the platform operator of a live console session, NULL otherwise. A session bound to an
-- access has none (app.session_account).
CREATE FUNCTION app.live_operator(p_token_hash bytea) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account uuid := app.session_account(p_token_hash);
BEGIN
    IF v_account IS NULL OR NOT EXISTS (SELECT FROM public.platform_operators o
                                         WHERE o.account_id = v_account AND o.removed_at IS NULL) THEN
        RETURN NULL;
    END IF;
    RETURN v_account;
END
$$;

-- Private: the operator's open access, or nothing.
CREATE FUNCTION app.own_operator_access(p_token_hash bytea, p_access_id uuid) RETURNS public.operator_accesses
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_operator uuid := app.live_operator(p_token_hash);
    v_access public.operator_accesses;
BEGIN
    SELECT * INTO v_access FROM public.operator_accesses x
     WHERE x.id = p_access_id AND x.operator_account_id = v_operator AND x.ended_at IS NULL;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'no open access' USING ERRCODE = '42501';
    END IF;
    RETURN v_access;
END
$$;

-- Private: an audit event outside a school request, with the operator as actor.
CREATE FUNCTION app.operator_audit(p_access public.operator_accesses, p_membership uuid, p_action text,
                                   p_changes jsonb) RETURNS void
    LANGUAGE sql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action,
                                     entity_type, entity_id, reason, changes, operator_access_id, request_id)
    VALUES (p_access.school_id, 'operator', p_access.operator_account_id, p_membership, p_action,
            'operator_access', p_access.id, p_access.reason, p_changes, p_access.id, app.uuid_v7())
$$;

-- Private: one notice for the director and each person who manages the school.
CREATE FUNCTION app.operator_notify(p_school_id uuid, p_access_id uuid, p_kind text, p_subject uuid DEFAULT NULL)
    RETURNS void
    LANGUAGE sql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    WITH told AS (
        INSERT INTO public.operator_access_notices (school_id, access_id, membership_id, kind, subject_person_id)
        SELECT m.school_id, p_access_id, m.id, p_kind, p_subject
          FROM public.memberships m
         WHERE m.school_id = p_school_id AND m.status = 'active' AND m.role <> 'support'
           AND m.person_id IS DISTINCT FROM p_subject
           -- One transaction that changes several things tells each manager once.
           AND NOT EXISTS (SELECT FROM public.operator_access_notices d
                            WHERE d.access_id = p_access_id AND d.membership_id = m.id AND d.kind = p_kind
                              AND d.subject_person_id = p_subject AND d.created_at = now())
           AND (m.role = 'director' OR EXISTS (
                SELECT FROM public.permission_grants g
                 WHERE g.school_id = m.school_id AND g.membership_id = m.id AND g.permission = 'manage_roles'
                   AND g.revoked_at IS NULL AND (g.ends_at IS NULL OR g.ends_at > now())))
        ON CONFLICT DO NOTHING
        RETURNING id, school_id, membership_id
    )
    -- In the product at once, in the same transaction; the email follows from the outbox.
    INSERT INTO public.notification_center_entries
        (school_id, recipient_membership_id, event_kind, occurrence_id, target_id, occurred_at)
    SELECT t.school_id, t.membership_id, 'operator_access', t.id, p_access_id, now()
      FROM told t JOIN public.memberships m ON m.school_id = t.school_id AND m.id = t.membership_id
     WHERE m.role IN ('director', 'administrator')
    ON CONFLICT DO NOTHING
$$;

-- 053 FR-002, FR-003: a fresh sign-in code, then the access, the support membership, the audit event
-- and the notices, in one transaction. NULL for a wrong or expired code, whose attempt is counted.
CREATE FUNCTION app.open_operator_access(p_token_hash bytea, p_school_id uuid, p_level text, p_reason text,
                                         p_code_hmac bytea) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_operator uuid := app.live_operator(p_token_hash);
    v_email citext;
    v_code uuid;
    v_school public.schools;
    v_membership uuid;
    v_person uuid;
    v_access public.operator_accesses;
BEGIN
    IF v_operator IS NULL THEN
        RAISE EXCEPTION 'operators only' USING ERRCODE = '42501';
    END IF;
    SELECT * INTO v_school FROM public.schools s WHERE s.id = p_school_id AND s.status <> 'closed';
    IF NOT FOUND THEN
        RAISE EXCEPTION 'no such school' USING ERRCODE = '42501';
    END IF;
    SELECT a.email INTO v_email FROM public.accounts a WHERE a.id = v_operator;
    SELECT c.id INTO v_code FROM public.sign_in_codes c
     WHERE c.email = v_email AND c.consumed_at IS NULL AND c.expires_at > now() AND c.attempts < 5
       AND c.code_hmac = p_code_hmac
     ORDER BY c.created_at DESC LIMIT 1 FOR UPDATE;
    IF NOT FOUND THEN
        UPDATE public.sign_in_codes c SET attempts = c.attempts + 1
         WHERE c.email = v_email AND c.consumed_at IS NULL AND c.expires_at > now() AND c.attempts < 5;
        RETURN NULL;
    END IF;
    UPDATE public.sign_in_codes SET consumed_at = now() WHERE id = v_code;

    SELECT x.membership_id INTO v_membership FROM public.operator_accesses x
     WHERE x.school_id = p_school_id AND x.operator_account_id = v_operator
     ORDER BY x.opened_at DESC LIMIT 1;
    IF v_membership IS NULL THEN
        v_person := app.uuid_v7();
        v_membership := app.uuid_v7();
        -- Archived, so no directory, picker or search lists it; its name still resolves on what it wrote.
        INSERT INTO public.persons (id, school_id, name_ar, name_latin, name_search, archived_at)
        VALUES (v_person, p_school_id, 'دعم منبتنا', 'Manbitna support', 'دعم منبتنا manbitna support', now());
        INSERT INTO public.memberships (id, school_id, person_id, role, status, starts_on)
        VALUES (v_membership, p_school_id, v_person, 'support', 'active',
                (now() AT TIME ZONE v_school.timezone)::date);
    END IF;
    -- Every permission there is, also one added or revoked since the first access.
    INSERT INTO public.permission_grants (id, school_id, membership_id, permission, reason)
    SELECT app.uuid_v7(), p_school_id, v_membership, p, 'operator access'
      FROM unnest(enum_range(NULL::public.permission)) p
     WHERE NOT EXISTS (SELECT FROM public.permission_grants g
                        WHERE g.school_id = p_school_id AND g.membership_id = v_membership
                          AND g.permission = p AND g.scope IS NULL AND g.revoked_at IS NULL);

    INSERT INTO public.operator_accesses (id, school_id, operator_account_id, membership_id, level, reason)
    VALUES (app.uuid_v7(), p_school_id, v_operator, v_membership, p_level, btrim(p_reason))
    RETURNING * INTO v_access;
    PERFORM app.operator_audit(v_access, NULL, 'support.opened',
                               jsonb_build_object('level', jsonb_build_array(NULL, p_level)));
    PERFORM app.operator_notify(p_school_id, v_access.id, 'opened');
    RETURN v_access.id;
END
$$;

-- 053 FR-004, FR-018: by the operator (with the console session), or by whoever manages the school
-- (from a school request). False when it was already ended.
CREATE FUNCTION app.end_operator_access(p_access_id uuid, p_token_hash bytea DEFAULT NULL) RETURNS boolean
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_operator uuid;
    v_member uuid;
    v_access public.operator_accesses;
BEGIN
    IF p_token_hash IS NOT NULL THEN
        v_operator := app.live_operator(p_token_hash);
        IF v_operator IS NULL THEN
            -- The support bar: a bound session ends its own access, under `read` too.
            SELECT s.account_id INTO v_operator FROM public.auth_sessions s
             WHERE s.token_hash = p_token_hash AND s.operator_access_id = p_access_id
               AND s.revoked_at IS NULL AND s.expires_at > now();
        END IF;
        SELECT * INTO v_access FROM public.operator_accesses x
         WHERE x.id = p_access_id AND x.operator_account_id = v_operator FOR UPDATE;
    ELSE
        IF app.can_manage_school() THEN
            SELECT * INTO v_access FROM public.operator_accesses x
             WHERE x.id = p_access_id AND x.school_id = app.current_school_id() FOR UPDATE;
        END IF;
    END IF;
    IF v_access.id IS NULL THEN
        RAISE EXCEPTION 'no such access' USING ERRCODE = '42501';
    END IF;
    IF v_access.ended_at IS NOT NULL THEN
        RETURN false;
    END IF;
    IF p_token_hash IS NULL THEN
        -- An operator ending it from inside the school is still the operator.
        SELECT c.operator_account_id INTO v_operator FROM app.request_context c
         WHERE c.xid = pg_current_xact_id_if_assigned();
        IF v_operator IS NULL THEN
            v_member := app.current_membership_id();
        END IF;
    END IF;
    UPDATE public.operator_accesses
       SET ended_at = now(), ended_by_membership_id = v_member, ended_by_account_id = v_operator
     WHERE id = v_access.id;
    UPDATE public.auth_sessions SET revoked_at = now(), revoked_reason = 'operator access ended'
     WHERE operator_access_id = v_access.id AND revoked_at IS NULL;
    IF v_member IS NULL THEN
        PERFORM app.operator_audit(v_access, NULL, 'support.ended', '{}');
    ELSE
        INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action,
                                         entity_type, entity_id, changes, operator_access_id, request_id)
        VALUES (v_access.school_id, 'user', app.current_account_id(), v_member, 'support.ended',
                'operator_access', v_access.id, '{}', v_access.id, app.uuid_v7());
    END IF;
    PERFORM app.operator_notify(v_access.school_id, v_access.id, 'ended');
    RETURN true;
END
$$;

-- The operator's open accesses, for the console and the apps.
CREATE FUNCTION app.my_operator_accesses(p_token_hash bytea)
    RETURNS TABLE (access_id uuid, school_id uuid, school_slug text, school_name_ar text,
                   school_name_latin text, level text, reason text, opened_at timestamptz)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_operator uuid := app.live_operator(p_token_hash);
BEGIN
    RETURN QUERY
    SELECT x.id, s.id, s.slug, s.name_ar, s.name_latin, x.level, x.reason, x.opened_at
      FROM public.operator_accesses x
      JOIN public.schools s ON s.id = x.school_id AND s.status <> 'closed'
     WHERE x.operator_account_id = v_operator AND x.ended_at IS NULL
     ORDER BY x.opened_at DESC, x.id;
END
$$;

-- 053 FR-014: who the operator may become. Names and roles only, and the listing is recorded.
-- `p_search` is already normalised, like persons.name_search.
CREATE FUNCTION app.operator_access_members(p_token_hash bytea, p_access_id uuid, p_search text DEFAULT NULL,
                                            p_role text DEFAULT NULL)
    RETURNS TABLE (membership_id uuid, name_ar text, name_latin text, role text, status text,
                   has_account boolean)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_access public.operator_accesses := app.own_operator_access(p_token_hash, p_access_id);
BEGIN
    PERFORM app.operator_audit(v_access, NULL, 'support.members_listed', '{}');
    RETURN QUERY
    SELECT m.id, p.name_ar, p.name_latin, m.role::text, m.status::text, m.account_id IS NOT NULL
      FROM public.memberships m
      JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
     WHERE m.school_id = v_access.school_id AND m.role <> 'support' AND m.status IN ('active', 'invited')
       AND (p_role IS NULL OR m.role::text = p_role)
       AND (p_search IS NULL OR strpos(p.name_search, p_search) > 0)
     ORDER BY p.name_search, m.id
     LIMIT 500;
END
$$;

-- A 60 second ticket to a school's address. NULL membership: as "Manbitna support".
CREATE FUNCTION app.create_entry_ticket(p_token_hash bytea, p_access_id uuid, p_membership_id uuid,
                                        p_ticket_hash bytea) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_access public.operator_accesses := app.own_operator_access(p_token_hash, p_access_id);
    v_membership uuid := coalesce(p_membership_id, v_access.membership_id);
BEGIN
    IF NOT EXISTS (SELECT FROM public.memberships m
                    WHERE m.id = v_membership AND m.school_id = v_access.school_id
                      AND m.status IN ('active', 'invited')
                      AND (m.role <> 'support' OR m.id = v_access.membership_id)) THEN
        RAISE EXCEPTION 'no such member' USING ERRCODE = '42501';
    END IF;
    DELETE FROM public.operator_entry_tickets WHERE expires_at < now() - interval '1 day';
    INSERT INTO public.operator_entry_tickets (token_hash, school_id, access_id, membership_id)
    VALUES (p_ticket_hash, v_access.school_id, v_access.id, v_membership);
END
$$;

-- The bound session, once. No row for a ticket that is used, expired or of an ended access.
CREATE FUNCTION app.redeem_entry_ticket(p_ticket_hash bytea, p_session_token_hash bytea,
                                        p_client public.client_kind, p_device_label text DEFAULT NULL)
    RETURNS TABLE (membership_id uuid, school_slug text, role text)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_ticket public.operator_entry_tickets;
    v_access public.operator_accesses;
    v_role text;
BEGIN
    UPDATE public.operator_entry_tickets t SET used_at = now()
     WHERE t.token_hash = p_ticket_hash AND t.used_at IS NULL AND t.expires_at > now()
    RETURNING * INTO v_ticket;
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT x.* INTO v_access FROM public.operator_accesses x
      JOIN public.platform_operators o ON o.account_id = x.operator_account_id AND o.removed_at IS NULL
      JOIN public.accounts a ON a.id = o.account_id AND a.disabled_at IS NULL
     WHERE x.id = v_ticket.access_id AND x.ended_at IS NULL;
    IF NOT FOUND THEN
        RETURN;
    END IF;
    INSERT INTO public.auth_sessions (id, account_id, token_hash, client, device_label, expires_at,
                                      scoped_membership_id, operator_access_id)
    VALUES (app.uuid_v7(), v_access.operator_account_id, p_session_token_hash, p_client, p_device_label,
            now() + interval '30 days', v_ticket.membership_id, v_access.id);
    SELECT m.role::text INTO v_role FROM public.memberships m WHERE m.id = v_ticket.membership_id;
    PERFORM app.operator_audit(v_access, v_ticket.membership_id,
                               CASE WHEN v_role = 'support' THEN 'support.entered'
                                    ELSE 'support.impersonation_started' END, '{}');
    RETURN QUERY SELECT v_ticket.membership_id, s.slug,
                        CASE WHEN v_role = 'support' THEN 'director' ELSE v_role END
                   FROM public.schools s WHERE s.id = v_access.school_id;
END
$$;

REVOKE ALL ON FUNCTION
    app.live_operator(bytea),
    app.own_operator_access(bytea, uuid),
    app.operator_audit(public.operator_accesses, uuid, text, jsonb),
    app.operator_notify(uuid, uuid, text, uuid),
    app.open_operator_access(bytea, uuid, text, text, bytea),
    app.end_operator_access(uuid, bytea),
    app.my_operator_accesses(bytea),
    app.operator_access_members(bytea, uuid, text, text),
    app.create_entry_ticket(bytea, uuid, uuid, bytea),
    app.redeem_entry_ticket(bytea, bytea, public.client_kind, text)
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION
    app.open_operator_access(bytea, uuid, text, text, bytea),
    app.end_operator_access(uuid, bytea),
    app.my_operator_accesses(bytea),
    app.operator_access_members(bytea, uuid, text, text),
    app.create_entry_ticket(bytea, uuid, uuid, bytea),
    app.redeem_entry_ticket(bytea, bytea, public.client_kind, text)
    TO manbitna_app;

-- 053 FR-008: every access to one school, for the console's school page. Console only.
CREATE FUNCTION app.operator_school_accesses(p_school_id uuid)
    RETURNS TABLE (access_id uuid, operator_email text, level text, reason text,
                   opened_at timestamptz, ended_at timestamptz)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_operator_console();
    RETURN QUERY
    SELECT x.id, a.email::text, x.level, x.reason, x.opened_at, x.ended_at
      FROM public.operator_accesses x
      JOIN public.accounts a ON a.id = x.operator_account_id
     WHERE x.school_id = p_school_id
     ORDER BY x.opened_at DESC, x.id
     LIMIT 50;
END
$$;
REVOKE ALL ON FUNCTION app.operator_school_accesses(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.operator_school_accesses(uuid) TO manbitna_app;

ALTER TABLE notification_center_entries DROP CONSTRAINT notification_center_entries_event_kind_check;
ALTER TABLE notification_center_entries ADD CONSTRAINT notification_center_entries_event_kind_check CHECK (event_kind IN (
    'presence_escalation', 'cover_work', 'behaviour_note', 'suggestion_submitted', 'extra_session', 'activity_reply',
    'operator_access'
));

-- 053 FR-003: the notices still to email, for the sender only: a system job inside one school.
CREATE FUNCTION app.pending_operator_notices()
    RETURNS TABLE (notice_id uuid, email text, language text, kind text, school_slug text, school_name_ar text,
                   operator_email text, level text, reason text, happened_at timestamp, role text, subject_name text, to_old boolean)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'system' THEN
        RAISE EXCEPTION 'for the sender only' USING ERRCODE = '42501';
    END IF;
    RETURN QUERY
    SELECT n.id, coalesce(n.old_address, a.email, p.email)::text, coalesce(a.preferred_language, s.default_language),
           n.kind, s.slug, s.name_ar, o.email::text, x.level, x.reason,
           (CASE n.kind WHEN 'opened' THEN x.opened_at WHEN 'ended' THEN x.ended_at ELSE n.created_at END)
               AT TIME ZONE s.timezone, m.role::text,
           coalesce(sp.name_ar, sp.name_latin), n.old_address IS NOT NULL
      FROM public.operator_access_notices n
      JOIN public.operator_accesses x ON x.school_id = n.school_id AND x.id = n.access_id
      JOIN public.memberships m ON m.school_id = n.school_id AND m.id = n.membership_id
      JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
      LEFT JOIN public.accounts a ON a.id = m.account_id
      LEFT JOIN public.persons sp ON sp.school_id = n.school_id AND sp.id = n.subject_person_id
      JOIN public.accounts o ON o.id = x.operator_account_id
      JOIN public.schools s ON s.id = n.school_id
     WHERE n.school_id = app.current_school_id() AND n.processed_at IS NULL AND n.attempts < 8
       AND now() >= n.created_at + interval '30 minutes' * (n.attempts * n.attempts)
     ORDER BY n.created_at, n.id
     LIMIT 10;
END
$$;
REVOKE ALL ON FUNCTION app.pending_operator_notices() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.pending_operator_notices() TO manbitna_app;

-- Failed sends come back later and later, over about a day, so a spent email quota does not use them up.
-- Which schools the every-tick sweep has something to send for. Ids only.
CREATE FUNCTION app.schools_with_operator_notices() RETURNS SETOF uuid
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT DISTINCT n.school_id FROM public.operator_access_notices n
      JOIN public.schools s ON s.id = n.school_id AND s.status IN ('active', 'suspended')
     WHERE n.processed_at IS NULL AND n.attempts < 8
       AND now() >= n.created_at + interval '30 minutes' * (n.attempts * n.attempts)
     LIMIT 5
$$;
REVOKE ALL ON FUNCTION app.schools_with_operator_notices() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.schools_with_operator_notices() TO manbitna_app;

-- 053 FR-004: the director and the role managers see who had the school open, and since when.
CREATE FUNCTION app.school_operator_accesses()
    RETURNS TABLE (access_id uuid, operator_email text, level text, reason text,
                   opened_at timestamp, ended_at timestamp, impersonated text)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF NOT app.can_manage_school() THEN
        RAISE EXCEPTION 'for the direction only' USING ERRCODE = '42501';
    END IF;
    RETURN QUERY
    SELECT x.id, o.email::text, x.level, x.reason,
           x.opened_at AT TIME ZONE s.timezone, x.ended_at AT TIME ZONE s.timezone,
           -- The members acted as, from what was recorded under the access.
           (SELECT string_agg(DISTINCT coalesce(p.name_ar, p.name_latin), '، ')
              FROM public.audit_events e
              JOIN public.memberships m ON m.school_id = e.school_id AND m.id = e.actor_membership_id
                                       AND m.role <> 'support'
              JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
             WHERE e.school_id = x.school_id AND e.operator_access_id = x.id)
      FROM public.operator_accesses x
      JOIN public.accounts o ON o.id = x.operator_account_id
      JOIN public.schools s ON s.id = x.school_id
     WHERE x.school_id = app.current_school_id()
     ORDER BY (x.ended_at IS NULL) DESC, x.opened_at DESC
     LIMIT 100;
END
$$;
REVOKE ALL ON FUNCTION app.school_operator_accesses() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.school_operator_accesses() TO manbitna_app;

-- 053 FR-014: what an operator changes about who can sign in, or who manages the school, is told to
-- the other managers as it happens, whatever path wrote it.
CREATE FUNCTION app.operator_address_changed() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_access uuid;
BEGIN
    SELECT c.operator_access_id INTO v_access FROM app.request_context c
     WHERE c.xid = pg_current_xact_id_if_assigned();
    IF v_access IS NULL OR OLD.email IS NOT DISTINCT FROM NEW.email THEN
        RETURN NEW;
    END IF;
    PERFORM app.operator_notify(NEW.school_id, v_access, 'address_changed', NEW.id);
    IF OLD.email IS NOT NULL THEN
        INSERT INTO public.operator_access_notices
            (school_id, access_id, membership_id, kind, subject_person_id, old_address)
        SELECT m.school_id, v_access, m.id, 'address_changed', NEW.id, OLD.email
          FROM public.memberships m
         WHERE m.school_id = NEW.school_id AND m.person_id = NEW.id AND m.role <> 'support'
         ORDER BY (m.status = 'active') DESC, m.id
         LIMIT 1;
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER persons_operator_address AFTER UPDATE OF email ON persons
    FOR EACH ROW EXECUTE FUNCTION app.operator_address_changed();

CREATE FUNCTION app.operator_permissions_changed() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_access uuid;
    v_member public.memberships;
BEGIN
    SELECT c.operator_access_id INTO v_access FROM app.request_context c
     WHERE c.xid = pg_current_xact_id_if_assigned();
    IF v_access IS NULL THEN
        RETURN NEW;
    END IF;
    SELECT * INTO v_member FROM public.memberships m
     WHERE m.school_id = NEW.school_id AND m.id = NEW.membership_id;
    -- A manager's permissions, or the one that makes somebody a manager.
    IF NEW.permission = 'manage_roles' OR v_member.role = 'director' OR EXISTS (
        SELECT FROM public.permission_grants g
         WHERE g.school_id = NEW.school_id AND g.membership_id = NEW.membership_id
           AND g.permission = 'manage_roles' AND g.revoked_at IS NULL
           AND (g.ends_at IS NULL OR g.ends_at > now())) THEN
        PERFORM app.operator_notify(NEW.school_id, v_access, 'permissions_changed', v_member.person_id);
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER permission_grants_operator AFTER INSERT OR UPDATE OF revoked_at, ends_at ON permission_grants
    FOR EACH ROW EXECUTE FUNCTION app.operator_permissions_changed();

REVOKE ALL ON FUNCTION app.operator_address_changed(), app.operator_permissions_changed() FROM PUBLIC;
