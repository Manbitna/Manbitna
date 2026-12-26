-- 053 FR-021, US4: what the console says about a school without opening it. Counts only: no person,
-- no address, no content. Sent and failed cover the last 30 days.
CREATE FUNCTION app.operator_school_health(p_school_id uuid)
    RETURNS TABLE (email_sent bigint, email_failed bigint, push_sent bigint, push_failed bigint,
                   queued bigint, stuck bigint)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_operator_console();
    RETURN QUERY
    WITH sends AS (
        SELECT channel, state, finished_at FROM public.inbox_dispatches WHERE school_id = p_school_id
        UNION ALL
        SELECT channel, state, finished_at FROM public.staff_alert_dispatches WHERE school_id = p_school_id
    )
    SELECT count(*) FILTER (WHERE channel = 'email' AND state = 'accepted' AND finished_at > now() - interval '30 days'),
           count(*) FILTER (WHERE channel = 'email' AND state = 'failed' AND finished_at > now() - interval '30 days'),
           count(*) FILTER (WHERE channel = 'push' AND state = 'accepted' AND finished_at > now() - interval '30 days'),
           count(*) FILTER (WHERE channel = 'push' AND state = 'failed' AND finished_at > now() - interval '30 days'),
           count(*) FILTER (WHERE state IN ('pending', 'leased'))
             + (SELECT count(*) FROM public.attendance_outbox o
                 WHERE o.school_id = p_school_id AND o.processed_at IS NULL AND o.attempts < 6),
           (SELECT count(*) FROM public.attendance_outbox o
             WHERE o.school_id = p_school_id AND o.processed_at IS NULL AND o.attempts >= 6)
      FROM sends;
END
$$;

REVOKE ALL ON FUNCTION app.operator_school_health(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.operator_school_health(uuid) TO manbitna_app;
