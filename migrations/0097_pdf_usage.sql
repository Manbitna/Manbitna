-- 0095: how much of Cloudflare Browser Run the printable documents use (feature 045 FR-009).
-- Platform counters in usage_daily: a day, a metric and a number, no school or person.

ALTER TABLE usage_daily DROP CONSTRAINT usage_daily_metric_check;
ALTER TABLE usage_daily ADD CONSTRAINT usage_daily_metric_check
    CHECK (metric IN ('worker_requests', 'hyperdrive_queries', 'emails_sent', 'queue_ops', 'browser_ms', 'pdf_refused'));

-- Counts one document: its browser time, or a refusal when the renderer was out of allowance.
-- Callable by the app from a member's request; it can only add, and one call adds at most the
-- renderer's 60 s timeout.
CREATE FUNCTION app.record_pdf_usage(p_browser_ms bigint, p_refused boolean) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_metric text := CASE WHEN p_refused THEN 'pdf_refused' ELSE 'browser_ms' END;
    v_value bigint := CASE WHEN p_refused THEN 1 ELSE least(greatest(p_browser_ms, 0), 60000) END;
BEGIN
    IF app.current_school_id() IS NULL THEN
        RAISE EXCEPTION 'a document is counted from a school request' USING ERRCODE = '42501';
    END IF;
    INSERT INTO public.usage_daily (day, metric, value)
    VALUES ((now() AT TIME ZONE 'UTC')::date, v_metric, v_value)
    ON CONFLICT (day, metric) DO UPDATE SET value = public.usage_daily.value + excluded.value;
END
$$;
REVOKE ALL ON FUNCTION app.record_pdf_usage(bigint, boolean) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.record_pdf_usage(bigint, boolean) TO manbitna_app;
