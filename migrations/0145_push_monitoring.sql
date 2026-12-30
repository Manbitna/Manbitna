-- 0144: Push delivery monitoring, click attribution and daily rollups (032 FR-045/FR-046, 037 FR-033/FR-034).
-- Count-only platform metrics and safe open attribution; no names, contacts, tokens or message text.

ALTER TABLE inbox_dispatches
    ADD COLUMN device_kind text CHECK (device_kind IS NULL OR device_kind IN ('fcm', 'apns', 'web_push', 'demo')),
    ADD COLUMN opened_at timestamptz;

ALTER TABLE staff_alert_dispatches
    ADD COLUMN device_kind text CHECK (device_kind IS NULL OR device_kind IN ('fcm', 'apns', 'web_push', 'demo')),
    ADD COLUMN opened_at timestamptz;

GRANT UPDATE (device_kind) ON inbox_dispatches, staff_alert_dispatches TO manbitna_app;

CREATE INDEX inbox_dispatches_finished
    ON inbox_dispatches (school_id, finished_at DESC)
    WHERE finished_at IS NOT NULL;

CREATE INDEX staff_alert_dispatches_finished
    ON staff_alert_dispatches (school_id, finished_at DESC)
    WHERE finished_at IS NOT NULL;

-- Platform rollup table (same model as usage_daily: owner-only, RLS enabled with no app grant).
CREATE TABLE push_daily_stats (
    day        date NOT NULL,
    school_id  uuid NOT NULL REFERENCES schools (id) ON DELETE CASCADE,
    channel    text NOT NULL CHECK (channel IN ('fcm', 'apns', 'web_push', 'demo', 'unknown')),
    category   text NOT NULL,
    event      text NOT NULL,
    accepted   bigint NOT NULL DEFAULT 0 CHECK (accepted >= 0),
    failed     bigint NOT NULL DEFAULT 0 CHECK (failed >= 0),
    expired    bigint NOT NULL DEFAULT 0 CHECK (expired >= 0),
    skipped    bigint NOT NULL DEFAULT 0 CHECK (skipped >= 0),
    opened     bigint NOT NULL DEFAULT 0 CHECK (opened >= 0),
    PRIMARY KEY (day, school_id, channel, category, event)
);
ALTER TABLE push_daily_stats ENABLE ROW LEVEL SECURITY;

-- Stamps opened_at once for an accepted push dispatch belonging to the caller's active membership.
-- Returns zero rows and mutates nothing on spoofed, mismatched, email, or non-accepted dispatch IDs.
CREATE FUNCTION app.record_push_open(p_dispatch_id uuid, p_recipient_id uuid)
RETURNS TABLE (
    channel    text,
    category   text,
    event      text,
    role       text,
    sent_at    timestamptz,
    first_open boolean
)
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_member uuid := app.current_membership_id();
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'user' OR v_school IS NULL OR v_member IS NULL THEN
        RETURN;
    END IF;

    RETURN QUERY
    WITH target AS (
        SELECT d.id,
               d.opened_at IS NULL AS was_first,
               d.finished_at,
               coalesce(d.device_kind, dev.kind, 'unknown') AS ch,
               coalesce(i.category, item.category, CASE
                   WHEN i.kind = 'attendance' AND src.kind::text = 'register.reminder' THEN 'register_reminders'
                   WHEN i.kind = 'attendance' AND src.kind::text IN ('attendance.visible', 'attendance.arrived') THEN 'attendance'
                   WHEN i.kind = 'attendance' THEN 'cover_action'
                   WHEN cls.important AND cls.request_acknowledgement THEN 'essential_notices'
                   ELSE 'school_notices'
               END) AS cat,
               coalesce(i.event, item.event, i.feature_kind, '') AS ev,
               coalesce(m.role::text, '') AS rl
        FROM public.inbox_dispatches d
        JOIN public.inbox_alert_intents i ON i.school_id = d.school_id AND i.id = d.intent_id
        LEFT JOIN public.inbox_notices n ON n.school_id = i.school_id AND n.id = i.notice_id
        LEFT JOIN public.attendance_outbox src ON src.school_id = n.school_id AND src.id = n.attendance_event_id
        LEFT JOIN public.inbox_child_items item ON item.school_id = n.school_id AND item.notice_id = n.id
        LEFT JOIN public.inbox_notice_revisions cls ON cls.school_id = i.school_id AND cls.notice_id = i.notice_id
            AND cls.sequence = CASE WHEN i.kind = 'reminder'
                THEN (SELECT max(latest.sequence) FROM public.inbox_notice_revisions latest
                      WHERE latest.school_id = i.school_id AND latest.notice_id = i.notice_id)
                ELSE i.revision END
        LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
        JOIN public.memberships m ON m.school_id = v_school AND m.id = v_member
        WHERE d.school_id = v_school
          AND d.id = p_dispatch_id
          AND d.channel = 'push'
          AND d.state = 'accepted'
          AND (
              (d.feature_membership_id IS NOT NULL
                  AND d.feature_membership_id = v_member
                  AND coalesce(d.feature_pupil_id, d.feature_membership_id) = p_recipient_id)
              OR (d.feature_membership_id IS NULL
                  AND d.recipient_id = p_recipient_id
                  AND EXISTS (
                      SELECT 1 FROM public.inbox_recipients r
                      WHERE r.school_id = v_school AND r.id = d.recipient_id
                        AND r.person_id = m.person_id AND r.addressed_role = m.role
                  ))
          )
        FOR UPDATE OF d
    ), stamped AS (
        UPDATE public.inbox_dispatches d
        SET opened_at = coalesce(d.opened_at, now())
        FROM target t
        WHERE d.school_id = v_school AND d.id = t.id
        RETURNING t.ch, t.cat, t.ev, t.rl, t.finished_at, t.was_first
    )
    SELECT ch, cat, ev, rl, finished_at, was_first FROM stamped;

    IF FOUND THEN
        RETURN;
    END IF;

    RETURN QUERY
    WITH target AS (
        SELECT d.id,
               d.opened_at IS NULL AS was_first,
               d.finished_at,
               coalesce(d.device_kind, dev.kind, 'unknown') AS ch,
               a.category AS cat,
               a.event AS ev,
               coalesce(m.role::text, '') AS rl
        FROM public.staff_alert_dispatches d
        JOIN public.staff_alerts a ON a.school_id = d.school_id AND a.id = d.alert_id
        LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
        LEFT JOIN public.memberships m ON m.school_id = v_school AND m.id = v_member
        WHERE d.school_id = v_school
          AND d.id = p_dispatch_id
          AND d.channel = 'push'
          AND d.state = 'accepted'
          AND a.id = p_recipient_id
          AND a.membership_id = v_member
        FOR UPDATE OF d
    ), stamped AS (
        UPDATE public.staff_alert_dispatches d
        SET opened_at = coalesce(d.opened_at, now())
        FROM target t
        WHERE d.school_id = v_school AND d.id = t.id
        RETURNING t.ch, t.cat, t.ev, t.rl, t.finished_at, t.was_first
    )
    SELECT ch, cat, ev, rl, finished_at, was_first FROM stamped;
END
$$;

REVOKE ALL ON FUNCTION app.record_push_open(uuid, uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.record_push_open(uuid, uuid) TO manbitna_app;

-- Rolls one UTC day of push delivery stats across all schools into push_daily_stats. System jobs only.
CREATE FUNCTION app.rollup_push_daily_stats(p_day date)
RETURNS bigint
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_from  timestamptz := p_day::timestamp AT TIME ZONE 'UTC';
    v_to    timestamptz := (p_day + 1)::timestamp AT TIME ZONE 'UTC';
    v_count bigint;
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'system' THEN
        RAISE EXCEPTION 'system job required' USING ERRCODE = '42501';
    END IF;

    DELETE FROM public.push_daily_stats WHERE day = p_day;

    WITH rows AS (
        SELECT d.school_id,
               coalesce(d.device_kind, dev.kind, 'unknown') AS channel,
               coalesce(i.category, item.category, CASE
                   WHEN i.kind = 'attendance' AND src.kind::text = 'register.reminder' THEN 'register_reminders'
                   WHEN i.kind = 'attendance' AND src.kind::text IN ('attendance.visible', 'attendance.arrived') THEN 'attendance'
                   WHEN i.kind = 'attendance' THEN 'cover_action'
                   WHEN cls.important AND cls.request_acknowledgement THEN 'essential_notices'
                   ELSE 'school_notices'
               END) AS category,
               coalesce(i.event, item.event, i.feature_kind, '') AS event,
               d.state,
               d.outcome,
               d.opened_at
        FROM public.inbox_dispatches d
        JOIN public.inbox_alert_intents i ON i.school_id = d.school_id AND i.id = d.intent_id
        LEFT JOIN public.inbox_notices n ON n.school_id = i.school_id AND n.id = i.notice_id
        LEFT JOIN public.attendance_outbox src ON src.school_id = n.school_id AND src.id = n.attendance_event_id
        LEFT JOIN public.inbox_child_items item ON item.school_id = n.school_id AND item.notice_id = n.id
        LEFT JOIN public.inbox_notice_revisions cls ON cls.school_id = i.school_id AND cls.notice_id = i.notice_id
            AND cls.sequence = CASE WHEN i.kind = 'reminder'
                THEN (SELECT max(latest.sequence) FROM public.inbox_notice_revisions latest
                      WHERE latest.school_id = i.school_id AND latest.notice_id = i.notice_id)
                ELSE i.revision END
        LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
        WHERE d.channel = 'push'
          AND d.finished_at >= v_from AND d.finished_at < v_to
        UNION ALL
        SELECT d.school_id,
               coalesce(d.device_kind, dev.kind, 'unknown') AS channel,
               a.category,
               a.event,
               d.state,
               d.outcome,
               d.opened_at
        FROM public.staff_alert_dispatches d
        JOIN public.staff_alerts a ON a.school_id = d.school_id AND a.id = d.alert_id
        LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
        WHERE d.channel = 'push'
          AND d.finished_at >= v_from AND d.finished_at < v_to
    )
    INSERT INTO public.push_daily_stats (day, school_id, channel, category, event, accepted, failed, expired, skipped, opened)
    SELECT p_day,
           school_id,
           CASE WHEN channel IN ('fcm', 'apns', 'web_push', 'demo') THEN channel ELSE 'unknown' END,
           category,
           event,
           count(*) FILTER (WHERE state = 'accepted'),
           count(*) FILTER (WHERE state = 'failed'),
           count(*) FILTER (WHERE state = 'skipped' AND outcome = 'destination_expired'),
           count(*) FILTER (WHERE state = 'skipped' AND outcome IS DISTINCT FROM 'destination_expired'),
           count(*) FILTER (WHERE state = 'accepted' AND opened_at IS NOT NULL)
    FROM rows
    GROUP BY 1, 2, 3, 4, 5;

    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END
$$;

REVOKE ALL ON FUNCTION app.rollup_push_daily_stats(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.rollup_push_daily_stats(date) TO manbitna_app;

-- Count-only push funnel for the operator console (/ops/push). Operator console context only.
CREATE FUNCTION app.operator_push_summary(p_school_id uuid, p_days integer)
RETURNS TABLE (
    channel  text,
    category text,
    event    text,
    accepted bigint,
    failed   bigint,
    expired  bigint,
    skipped  bigint,
    opened   bigint
)
LANGUAGE plpgsql STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_days integer := greatest(1, least(coalesce(p_days, 7), 90));
    v_from timestamptz := now() - make_interval(days => v_days);
BEGIN
    PERFORM app.require_operator_console();

    RETURN QUERY
    WITH rows AS (
        SELECT coalesce(d.device_kind, dev.kind, 'unknown') AS ch,
               coalesce(i.category, item.category, CASE
                   WHEN i.kind = 'attendance' AND src.kind::text = 'register.reminder' THEN 'register_reminders'
                   WHEN i.kind = 'attendance' AND src.kind::text IN ('attendance.visible', 'attendance.arrived') THEN 'attendance'
                   WHEN i.kind = 'attendance' THEN 'cover_action'
                   WHEN cls.important AND cls.request_acknowledgement THEN 'essential_notices'
                   ELSE 'school_notices'
               END) AS cat,
               coalesce(i.event, item.event, i.feature_kind, '') AS ev,
               d.state,
               d.outcome,
               d.opened_at
        FROM public.inbox_dispatches d
        JOIN public.inbox_alert_intents i ON i.school_id = d.school_id AND i.id = d.intent_id
        LEFT JOIN public.inbox_notices n ON n.school_id = i.school_id AND n.id = i.notice_id
        LEFT JOIN public.attendance_outbox src ON src.school_id = n.school_id AND src.id = n.attendance_event_id
        LEFT JOIN public.inbox_child_items item ON item.school_id = n.school_id AND item.notice_id = n.id
        LEFT JOIN public.inbox_notice_revisions cls ON cls.school_id = i.school_id AND cls.notice_id = i.notice_id
            AND cls.sequence = CASE WHEN i.kind = 'reminder'
                THEN (SELECT max(latest.sequence) FROM public.inbox_notice_revisions latest
                      WHERE latest.school_id = i.school_id AND latest.notice_id = i.notice_id)
                ELSE i.revision END
        LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
        WHERE d.channel = 'push'
          AND d.finished_at >= v_from
          AND (p_school_id IS NULL OR d.school_id = p_school_id)
        UNION ALL
        SELECT coalesce(d.device_kind, dev.kind, 'unknown') AS ch,
               a.category AS cat,
               a.event AS ev,
               d.state,
               d.outcome,
               d.opened_at
        FROM public.staff_alert_dispatches d
        JOIN public.staff_alerts a ON a.school_id = d.school_id AND a.id = d.alert_id
        LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
        WHERE d.channel = 'push'
          AND d.finished_at >= v_from
          AND (p_school_id IS NULL OR d.school_id = p_school_id)
    )
    SELECT CASE WHEN ch IN ('fcm', 'apns', 'web_push', 'demo') THEN ch ELSE 'unknown' END AS channel,
           cat AS category,
           ev AS event,
           count(*) FILTER (WHERE state = 'accepted') AS accepted,
           count(*) FILTER (WHERE state = 'failed') AS failed,
           count(*) FILTER (WHERE state = 'skipped' AND outcome = 'destination_expired') AS expired,
           count(*) FILTER (WHERE state = 'skipped' AND outcome IS DISTINCT FROM 'destination_expired') AS skipped,
           count(*) FILTER (WHERE state = 'accepted' AND opened_at IS NOT NULL) AS opened
    FROM rows
    GROUP BY 1, 2, 3
    ORDER BY 4 DESC, 5 DESC, 2, 3;
END
$$;

REVOKE ALL ON FUNCTION app.operator_push_summary(uuid, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.operator_push_summary(uuid, integer) TO manbitna_app;

-- Live push device reachability by role and platform, plus stuck dispatches. Operator console context only.
CREATE FUNCTION app.operator_push_reachability(p_school_id uuid)
RETURNS TABLE (
    role             text,
    active_members   bigint,
    members_with_push bigint,
    fcm_devices      bigint,
    apns_devices     bigint,
    web_push_devices bigint,
    stuck_dispatches bigint
)
LANGUAGE plpgsql STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_stuck bigint;
BEGIN
    PERFORM app.require_operator_console();

    SELECT (SELECT count(*) FROM public.inbox_dispatches d
            WHERE d.channel = 'push' AND d.state IN ('pending', 'leased')
              AND d.due_at < now() - interval '5 minutes'
              AND (p_school_id IS NULL OR d.school_id = p_school_id))
         + (SELECT count(*) FROM public.staff_alert_dispatches d
            WHERE d.channel = 'push' AND d.state IN ('pending', 'leased')
              AND d.due_at < now() - interval '5 minutes'
              AND (p_school_id IS NULL OR d.school_id = p_school_id))
    INTO v_stuck;

    RETURN QUERY
    WITH active_m AS (
        SELECT m.school_id, m.id, m.role::text AS rl
        FROM public.memberships m
        JOIN public.schools s ON s.id = m.school_id AND s.status = 'active'
        WHERE m.status = 'active'
          AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE s.timezone)::date
          AND (p_school_id IS NULL OR m.school_id = p_school_id)
    ), live_dev AS (
        SELECT dev.school_id, dev.membership_id, dev.kind
        FROM public.inbox_devices dev
        WHERE dev.revoked_at IS NULL AND dev.expires_at > now()
          AND (p_school_id IS NULL OR dev.school_id = p_school_id)
    ), member_flags AS (
        SELECT am.rl,
               am.id,
               EXISTS (SELECT 1 FROM live_dev ld WHERE ld.school_id = am.school_id AND ld.membership_id = am.id) AS has_push,
               (SELECT count(*) FROM live_dev ld WHERE ld.school_id = am.school_id AND ld.membership_id = am.id AND ld.kind = 'fcm') AS fcm_n,
               (SELECT count(*) FROM live_dev ld WHERE ld.school_id = am.school_id AND ld.membership_id = am.id AND ld.kind = 'apns') AS apns_n,
               (SELECT count(*) FROM live_dev ld WHERE ld.school_id = am.school_id AND ld.membership_id = am.id AND ld.kind = 'web_push') AS web_n
        FROM active_m am
    )
    SELECT rl AS role,
           count(*) AS active_members,
           count(*) FILTER (WHERE has_push) AS members_with_push,
           coalesce(sum(fcm_n), 0)::bigint AS fcm_devices,
           coalesce(sum(apns_n), 0)::bigint AS apns_devices,
           coalesce(sum(web_n), 0)::bigint AS web_push_devices,
           v_stuck AS stuck_dispatches
    FROM member_flags
    GROUP BY rl
    ORDER BY rl;
END
$$;

REVOKE ALL ON FUNCTION app.operator_push_reachability(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.operator_push_reachability(uuid) TO manbitna_app;

-- Extend feature 062's hourly Prometheus snapshot with push delivery and reachability gauges.
CREATE OR REPLACE FUNCTION app.business_metrics_hourly()
    RETURNS TABLE (metric text, school_id uuid, dimension text, value bigint)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_platform_actor();
    RETURN QUERY
    -- Platform: schools by lifecycle status.
    SELECT 'schools_by_status'::text, NULL::uuid, s.status::text, count(*)::bigint
      FROM public.schools s
     GROUP BY s.status

    UNION ALL
    -- Per school: scheduled/changed/taught sessions on the school's local today.
    SELECT 'sessions_today_scheduled', se.school_id, ''::text, count(*)::bigint
      FROM public.sessions se
      JOIN public.schools s ON s.id = se.school_id
     WHERE se.session_date = (now() AT TIME ZONE s.timezone)::date
       AND se.status IN ('scheduled', 'changed', 'taught')
     GROUP BY se.school_id

    UNION ALL
    -- Per school: submitted registers for local today.
    SELECT 'registers_today_submitted', r.school_id, ''::text, count(*)::bigint
      FROM public.registers r
      JOIN public.schools s ON s.id = r.school_id
     WHERE r.register_date = (now() AT TIME ZONE s.timezone)::date
       AND r.status = 'submitted'
     GROUP BY r.school_id

    UNION ALL
    -- Per school: in-progress registers for local today.
    SELECT 'registers_today_in_progress', r.school_id, ''::text, count(*)::bigint
      FROM public.registers r
      JOIN public.schools s ON s.id = r.school_id
     WHERE r.register_date = (now() AT TIME ZONE s.timezone)::date
       AND r.status = 'in_progress'
     GROUP BY r.school_id

    UNION ALL
    -- Per school: open urgent guardian presence requests.
    SELECT 'presence_urgent_open', p.school_id, ''::text, count(*)::bigint
      FROM public.presence_requests p
     WHERE p.urgent AND p.state = 'open'
     GROUP BY p.school_id

    UNION ALL
    -- Per school: open urgent presence requests overdue > 15m past escalation deadline.
    SELECT 'presence_urgent_overdue', p.school_id, ''::text, count(*)::bigint
      FROM public.presence_requests p
     WHERE p.urgent AND p.state = 'open'
       AND p.next_escalation_at IS NOT NULL
       AND p.next_escalation_at < now() - interval '15 minutes'
     GROUP BY p.school_id

    UNION ALL
    -- Per school: pending attendance outbox and pending/leased notification dispatches.
    SELECT 'outbox_pending', q.school_id, ''::text, sum(q.cnt)::bigint
      FROM (
          SELECT o.school_id, count(*)::bigint AS cnt
            FROM public.attendance_outbox o
           WHERE o.processed_at IS NULL AND o.attempts < 6
           GROUP BY o.school_id
          UNION ALL
          SELECT d.school_id, count(*)::bigint AS cnt
            FROM public.inbox_dispatches d
           WHERE d.state IN ('pending', 'leased')
           GROUP BY d.school_id
          UNION ALL
          SELECT sd.school_id, count(*)::bigint AS cnt
            FROM public.staff_alert_dispatches sd
           WHERE sd.state IN ('pending', 'leased')
           GROUP BY sd.school_id
      ) q
     GROUP BY q.school_id

    UNION ALL
    -- Per school: stuck attendance outbox rows (exhausted retries).
    SELECT 'outbox_stuck', o.school_id, ''::text, count(*)::bigint
      FROM public.attendance_outbox o
     WHERE o.processed_at IS NULL AND o.attempts >= 6
     GROUP BY o.school_id

    UNION ALL
    -- Per school: last 24h outbound email and push outcomes.
    SELECT 'delivery_24h', d.school_id,
           d.channel || ':' || CASE WHEN d.state = 'accepted' THEN 'sent' ELSE 'failed' END,
           count(*)::bigint
      FROM (
          SELECT school_id, channel, state, finished_at FROM public.inbox_dispatches
          UNION ALL
          SELECT school_id, channel, state, finished_at FROM public.staff_alert_dispatches
      ) d
     WHERE d.state IN ('accepted', 'failed')
       AND d.finished_at > now() - interval '24 hours'
     GROUP BY d.school_id, d.channel, CASE WHEN d.state = 'accepted' THEN 'sent' ELSE 'failed' END

    UNION ALL
    -- Per school: last 24h accepted push dispatches that were opened (by platform).
    SELECT 'push_opened_24h', d.school_id, coalesce(d.device_kind, dev.kind, 'unknown'), count(*)::bigint
      FROM (
          SELECT school_id, device_kind, registration_id, state, opened_at, finished_at
            FROM public.inbox_dispatches WHERE channel = 'push'
          UNION ALL
          SELECT school_id, device_kind, registration_id, state, opened_at, finished_at
            FROM public.staff_alert_dispatches WHERE channel = 'push'
      ) d
      LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
     WHERE d.state = 'accepted'
       AND d.opened_at IS NOT NULL
       AND d.finished_at > now() - interval '24 hours'
     GROUP BY d.school_id, coalesce(d.device_kind, dev.kind, 'unknown')

    UNION ALL
    -- Per school: last 24h expired push tokens (by platform).
    SELECT 'push_expired_24h', d.school_id, coalesce(d.device_kind, dev.kind, 'unknown'), count(*)::bigint
      FROM (
          SELECT school_id, device_kind, registration_id, state, outcome, finished_at
            FROM public.inbox_dispatches WHERE channel = 'push'
          UNION ALL
          SELECT school_id, device_kind, registration_id, state, outcome, finished_at
            FROM public.staff_alert_dispatches WHERE channel = 'push'
      ) d
      LEFT JOIN public.inbox_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
     WHERE d.state = 'skipped'
       AND d.outcome = 'destination_expired'
       AND d.finished_at > now() - interval '24 hours'
     GROUP BY d.school_id, coalesce(d.device_kind, dev.kind, 'unknown')

    UNION ALL
    -- Per school: pending/leased push dispatches overdue > 5 minutes.
    SELECT 'push_stuck', q.school_id, ''::text, sum(q.cnt)::bigint
      FROM (
          SELECT d.school_id, count(*)::bigint AS cnt
            FROM public.inbox_dispatches d
           WHERE d.channel = 'push' AND d.state IN ('pending', 'leased')
             AND d.due_at < now() - interval '5 minutes'
           GROUP BY d.school_id
          UNION ALL
          SELECT sd.school_id, count(*)::bigint AS cnt
            FROM public.staff_alert_dispatches sd
           WHERE sd.channel = 'push' AND sd.state IN ('pending', 'leased')
             AND sd.due_at < now() - interval '5 minutes'
           GROUP BY sd.school_id
      ) q
     GROUP BY q.school_id

    UNION ALL
    -- Per school and role: active memberships with at least one live push device.
    SELECT 'push_reachable_members', m.school_id, m.role::text, count(*)::bigint
      FROM public.memberships m
      JOIN public.schools s ON s.id = m.school_id AND s.status = 'active'
     WHERE m.status = 'active'
       AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE s.timezone)::date
       AND EXISTS (
           SELECT 1 FROM public.inbox_devices dev
            WHERE dev.school_id = m.school_id AND dev.membership_id = m.id
              AND dev.revoked_at IS NULL AND dev.expires_at > now()
       )
     GROUP BY m.school_id, m.role

    UNION ALL
    -- Per school and role: total active memberships (denominator for reachability %).
    SELECT 'push_active_members', m.school_id, m.role::text, count(*)::bigint
      FROM public.memberships m
      JOIN public.schools s ON s.id = m.school_id AND s.status = 'active'
     WHERE m.status = 'active'
       AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE s.timezone)::date
     GROUP BY m.school_id, m.role

    UNION ALL
    -- Platform: latest day's free-tier usage counters.
    SELECT 'usage_daily_latest', NULL::uuid, u.metric, u.value
      FROM (
          SELECT DISTINCT ON (metric) metric, value
            FROM public.usage_daily
           ORDER BY metric, day DESC
      ) u

    UNION ALL
    -- Per school: currently open operator support accesses.
    SELECT 'operator_access_active', oa.school_id, ''::text, count(*)::bigint
      FROM public.operator_accesses oa
     WHERE oa.ended_at IS NULL
     GROUP BY oa.school_id;
END
$$;

REVOKE ALL ON FUNCTION app.business_metrics_hourly() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.business_metrics_hourly() TO manbitna_app;
