-- 050 FR-016: notification emails dropped for lack of daily quota, as a count without content.
ALTER TABLE usage_daily DROP CONSTRAINT usage_daily_metric_check,
    ADD CONSTRAINT usage_daily_metric_check CHECK (metric IN
        ('worker_requests', 'hyperdrive_queries', 'emails_sent', 'emails_skipped', 'queue_ops', 'browser_ms', 'pdf_refused'));

-- `emails_skipped` adds one by one; the other metrics are absolute figures and replace.
CREATE OR REPLACE FUNCTION app.record_usage(p_day date, p_metric text, p_value bigint) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_platform_actor();
    INSERT INTO public.usage_daily (day, metric, value) VALUES (p_day, p_metric, p_value)
    ON CONFLICT (day, metric) DO UPDATE SET value = EXCLUDED.value
        + CASE WHEN EXCLUDED.metric = 'emails_skipped' THEN usage_daily.value ELSE 0 END;
END
$$;
