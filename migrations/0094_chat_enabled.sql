-- 033 FR-025: whether this school opted in to group chat or discussions (031 FR-011), for the chat
-- segment of phone web. Read in the request context query (`db::context::read_actor`, LATERAL after
-- app.begin_request, like app.behaviour_unread), so it costs no round trip.
CREATE FUNCTION app.chat_enabled(p_membership_id uuid) RETURNS boolean
    LANGUAGE plpgsql VOLATILE
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF p_membership_id IS DISTINCT FROM app.current_membership_id() THEN
        RETURN false;
    END IF;
    RETURN coalesce((SELECT s.group_chat_enabled OR s.notice_discussions_enabled
                       FROM public.conversation_settings s
                      WHERE s.school_id = app.current_school_id()), false);
END
$$;
REVOKE EXECUTE ON FUNCTION app.chat_enabled(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.chat_enabled(uuid) TO manbitna_app;
