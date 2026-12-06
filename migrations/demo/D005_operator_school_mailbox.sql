-- Operator setup is reachable in demo builds. Its fictional school uses the existing copy
-- metadata for the mailbox, startup guard and idle cleanup, without copying template records.
CREATE OR REPLACE FUNCTION app.demo_store_message(p_kind text, p_recipient text, p_subject text, p_body text) RETURNS uuid
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_id uuid := app.uuid_v7();
BEGIN
    IF v_school IS NULL THEN
        RAISE EXCEPTION 'no request context' USING ERRCODE = '42501';
    END IF;
    IF NOT EXISTS (SELECT FROM public.demo_copies c WHERE c.school_id = v_school) THEN
        IF p_kind <> 'invitation' OR NOT EXISTS (
            SELECT FROM public.schools s
            JOIN public.invitations i ON i.school_id = s.id
            JOIN public.memberships m ON m.school_id = i.school_id AND m.id = i.membership_id
            WHERE s.id = v_school AND s.status = 'provisioning' AND i.email::text = p_recipient
              AND i.status = 'pending' AND i.created_by IS NULL
              AND m.created_by IS NULL AND m.role = 'director' AND m.status = 'invited'
        ) THEN
            RAISE EXCEPTION 'the demo mailbox exists only in a demo copy' USING ERRCODE = '42501';
        END IF;
        INSERT INTO public.demo_copies (school_id, template_version, week_shift, salt)
        VALUES (v_school, 1, 0, uuid_send(app.uuid_v7()));
    END IF;
    INSERT INTO public.demo_mailbox (id, school_id, kind, recipient, subject, body)
    VALUES (v_id, v_school, p_kind, p_recipient, p_subject, p_body);
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.demo_store_message(text, text, text, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.demo_store_message(text, text, text, text) TO manbitna_app;

-- Setup audit events name the operator. Erasing a fictional school must keep that account
-- and its sessions, even when the operator has not acted in another school.
CREATE OR REPLACE FUNCTION app.demo_erase_school(p_school_id uuid) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
AS $$
DECLARE
    v_plan record;
    v_column text;
    v_accounts uuid[];
BEGIN
    PERFORM app.begin_school_maintenance(p_school_id);
    SELECT array_agg(DISTINCT x.account_id) INTO v_accounts
      FROM (SELECT m.account_id FROM memberships m WHERE m.school_id = p_school_id AND m.account_id IS NOT NULL
            UNION
            SELECT e.actor_account_id FROM audit_events e WHERE e.school_id = p_school_id AND e.actor_account_id IS NOT NULL) x;
    SELECT array_agg(a) INTO v_accounts FROM unnest(v_accounts) AS a
     WHERE NOT EXISTS (SELECT FROM memberships m WHERE m.account_id = a AND m.school_id <> p_school_id)
       AND NOT EXISTS (SELECT FROM audit_events e WHERE e.actor_account_id = a AND e.school_id <> p_school_id)
       AND NOT EXISTS (SELECT FROM platform_operators o WHERE o.account_id = a);
    DELETE FROM demo_visits WHERE school_id = p_school_id;
    DELETE FROM auth_sessions WHERE account_id = ANY (v_accounts);
    FOR v_plan IN SELECT p.tbl, p.deferred_columns FROM app.demo_copy_plan(true) p WHERE p.deferred_columns IS NOT NULL
    LOOP
        FOREACH v_column IN ARRAY v_plan.deferred_columns LOOP
            EXECUTE format('UPDATE public.%I SET %I = NULL WHERE school_id = $1', v_plan.tbl, v_column) USING p_school_id;
        END LOOP;
    END LOOP;
    FOR v_plan IN SELECT p.tbl FROM app.demo_copy_plan(true) p ORDER BY p.seq DESC
    LOOP
        EXECUTE format('DELETE FROM public.%I WHERE school_id = $1', v_plan.tbl) USING p_school_id;
    END LOOP;
    DELETE FROM demo_copies WHERE school_id = p_school_id;
    DELETE FROM demo_template WHERE school_id = p_school_id;
    DELETE FROM accounts WHERE id = ANY (v_accounts);
    DELETE FROM schools WHERE id = p_school_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.demo_erase_school(uuid) FROM PUBLIC;
