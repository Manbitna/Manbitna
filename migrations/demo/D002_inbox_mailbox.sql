-- 005 FR-027: simulations reuse the existing mailbox. A retry of the same dispatch writes once.

ALTER TABLE demo_mailbox ADD COLUMN dispatch_key uuid;
CREATE UNIQUE INDEX demo_mailbox_dispatch_key
    ON demo_mailbox (school_id, dispatch_key) WHERE dispatch_key IS NOT NULL;

CREATE FUNCTION app.demo_store_inbox_message(
    p_key uuid,
    p_kind text,
    p_recipient text,
    p_subject text,
    p_body text
) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_id uuid;
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'system'
       OR NOT EXISTS (SELECT FROM demo_copies c WHERE c.school_id = v_school) THEN
        RAISE EXCEPTION 'inbox dispatch requires the system context of a demo school' USING ERRCODE = '42501';
    END IF;
    IF p_key IS NULL OR p_kind IS NULL OR p_kind NOT IN ('inbox_push', 'inbox_email') THEN
        RAISE EXCEPTION 'invalid demo dispatch identity or channel' USING ERRCODE = '23514';
    END IF;

    INSERT INTO demo_mailbox (id, school_id, kind, recipient, subject, body, dispatch_key)
    VALUES (app.uuid_v7(), v_school, p_kind, p_recipient, p_subject, p_body, p_key)
    ON CONFLICT (school_id, dispatch_key) WHERE dispatch_key IS NOT NULL DO NOTHING
    RETURNING id INTO v_id;

    IF v_id IS NULL THEN
        SELECT id INTO v_id FROM demo_mailbox
            WHERE school_id = v_school AND dispatch_key = p_key AND kind = p_kind;
        IF v_id IS NULL THEN
            RAISE EXCEPTION 'a demo dispatch was reused for another channel' USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.demo_store_inbox_message(uuid, text, text, text, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.demo_store_inbox_message(uuid, text, text, text, text) TO manbitna_app;
