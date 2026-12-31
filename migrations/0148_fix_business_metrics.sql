-- Fix ambiguous `school_id`, `metric`, and `value` references in `app.business_metrics_hourly()`
-- and `app.business_metrics_daily()` (037/062). Inside `RETURNS TABLE (...)`, unqualified column
-- names collide with the PL/pgSQL output parameters.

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
          SELECT id2.school_id, count(*)::bigint AS cnt
            FROM public.inbox_dispatches id2
           WHERE id2.state IN ('pending', 'leased')
           GROUP BY id2.school_id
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
          SELECT id2.school_id, id2.channel, id2.state, id2.finished_at
            FROM public.inbox_dispatches id2
          UNION ALL
          SELECT sd.school_id, sd.channel, sd.state, sd.finished_at
            FROM public.staff_alert_dispatches sd
      ) d
     WHERE d.state IN ('accepted', 'failed')
       AND d.finished_at > now() - interval '24 hours'
     GROUP BY d.school_id, d.channel, CASE WHEN d.state = 'accepted' THEN 'sent' ELSE 'failed' END

    UNION ALL
    -- Per school: last 24h accepted push dispatches that were opened (by platform).
    SELECT 'push_opened_24h', d.school_id, coalesce(d.device_kind, dev.kind, 'unknown'), count(*)::bigint
      FROM (
          SELECT id2.school_id, id2.device_kind, id2.registration_id, id2.state, id2.opened_at, id2.finished_at
            FROM public.inbox_dispatches id2 WHERE id2.channel = 'push'
          UNION ALL
          SELECT sd.school_id, sd.device_kind, sd.registration_id, sd.state, sd.opened_at, sd.finished_at
            FROM public.staff_alert_dispatches sd WHERE sd.channel = 'push'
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
          SELECT id2.school_id, id2.device_kind, id2.registration_id, id2.state, id2.outcome, id2.finished_at
            FROM public.inbox_dispatches id2 WHERE id2.channel = 'push'
          UNION ALL
          SELECT sd.school_id, sd.device_kind, sd.registration_id, sd.state, sd.outcome, sd.finished_at
            FROM public.staff_alert_dispatches sd WHERE sd.channel = 'push'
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
          SELECT id2.school_id, count(*)::bigint AS cnt
            FROM public.inbox_dispatches id2
           WHERE id2.channel = 'push' AND id2.state IN ('pending', 'leased')
             AND id2.due_at < now() - interval '5 minutes'
           GROUP BY id2.school_id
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
          SELECT DISTINCT ON (ud.metric) ud.metric, ud.value
            FROM public.usage_daily ud
           ORDER BY ud.metric, ud.day DESC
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

CREATE OR REPLACE FUNCTION app.business_metrics_daily()
    RETURNS TABLE (metric text, school_id uuid, dimension text, value bigint)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_platform_actor();
    RETURN QUERY
    -- 1. Lifecycle and onboarding
    SELECT 'students_by_status'::text, st.school_id, st.status::text, count(*)::bigint
      FROM public.students st
     GROUP BY st.school_id, st.status

    UNION ALL
    SELECT 'staff_active', sf.school_id, sf.kind::text, count(*)::bigint
      FROM public.staff sf
      JOIN public.schools s ON s.id = sf.school_id
     WHERE sf.ends_on IS NULL OR sf.ends_on >= (now() AT TIME ZONE s.timezone)::date
     GROUP BY sf.school_id, sf.kind

    UNION ALL
    SELECT 'groups_active', g.school_id, ''::text, count(*)::bigint
      FROM public.groups g
     WHERE g.archived_at IS NULL
     GROUP BY g.school_id

    UNION ALL
    SELECT 'timetables_published', t.school_id, ''::text, count(*)::bigint
      FROM public.timetables t
     WHERE t.status = 'published'
     GROUP BY t.school_id

    UNION ALL
    SELECT 'onboarding_milestone', s.id, m.milestone,
           CASE WHEN m.done THEN 1::bigint ELSE 0::bigint END
      FROM public.schools s
     CROSS JOIN LATERAL (VALUES
         ('has_director', EXISTS (
             SELECT 1 FROM public.memberships mb
              WHERE mb.school_id = s.id AND mb.role = 'director' AND mb.status = 'active')),
         ('has_students', EXISTS (
             SELECT 1 FROM public.students st
              WHERE st.school_id = s.id AND st.status = 'enrolled')),
         ('has_timetable', EXISTS (
             SELECT 1 FROM public.timetables tt
              WHERE tt.school_id = s.id AND tt.status = 'published')),
         ('has_register', EXISTS (
             SELECT 1 FROM public.registers r
              WHERE r.school_id = s.id AND r.status = 'submitted'))
     ) AS m(milestone, done)

    UNION ALL
    SELECT 'invitations_by_role_status', i.school_id,
           mb.role::text || ':' || i.status::text, count(*)::bigint
      FROM public.invitations i
      JOIN public.memberships mb ON mb.school_id = i.school_id AND mb.id = i.membership_id
     GROUP BY i.school_id, mb.role, i.status

    -- 2. Engagement and surface adoption (excluding operator access sessions)
    UNION ALL
    SELECT 'schools_active', NULL::uuid, w.label,
           count(DISTINCT act.school_id)::bigint
      FROM (VALUES ('1d', interval '1 day'), ('7d', interval '7 days'), ('30d', interval '30 days')) AS w(label, span)
      LEFT JOIN (
          SELECT r.school_id, r.submitted_at AS at FROM public.registers r WHERE r.submitted_at IS NOT NULL
          UNION ALL
          SELECT n.school_id, n.published_at AS at FROM public.inbox_notices n
          UNION ALL
          SELECT p.school_id, p.created_at AS at FROM public.payments p
          UNION ALL
          SELECT cp.school_id, cp.created_at AS at FROM public.conversation_posts cp
          UNION ALL
          SELECT pl.school_id, pl.recorded_at AS at FROM public.progress_lessons pl
      ) act ON act.at > now() - w.span
     GROUP BY w.label

    UNION ALL
    SELECT 'active_accounts', mb.school_id, w.label || ':client:' || a.client::text,
           count(DISTINCT a.account_id)::bigint
      FROM (VALUES ('1d', interval '1 day'), ('7d', interval '7 days'), ('30d', interval '30 days')) AS w(label, span)
      JOIN public.auth_sessions a
        ON a.operator_access_id IS NULL
       AND a.last_seen_at > now() - w.span
       AND (a.revoked_at IS NULL OR a.revoked_at > now() - w.span)
      JOIN public.memberships mb
        ON mb.account_id = a.account_id AND mb.status = 'active'
     GROUP BY mb.school_id, w.label, a.client

    UNION ALL
    SELECT 'active_accounts', mb.school_id, w.label || ':role:' || mb.role::text,
           count(DISTINCT a.account_id)::bigint
      FROM (VALUES ('1d', interval '1 day'), ('7d', interval '7 days'), ('30d', interval '30 days')) AS w(label, span)
      JOIN public.auth_sessions a
        ON a.operator_access_id IS NULL
       AND a.last_seen_at > now() - w.span
       AND (a.revoked_at IS NULL OR a.revoked_at > now() - w.span)
      JOIN public.memberships mb
        ON mb.account_id = a.account_id AND mb.status = 'active'
     GROUP BY mb.school_id, w.label, mb.role

    -- 3. School-day operations (7d)
    UNION ALL
    SELECT 'sessions_7d', se.school_id, se.status::text, count(*)::bigint
      FROM public.sessions se
      JOIN public.schools s ON s.id = se.school_id
     WHERE se.session_date > (now() AT TIME ZONE s.timezone)::date - 7
       AND se.session_date <= (now() AT TIME ZONE s.timezone)::date
     GROUP BY se.school_id, se.status

    UNION ALL
    SELECT 'registers_7d', r.school_id, dim.name, dim.cnt
      FROM (
          SELECT r0.school_id,
                 count(*) FILTER (WHERE r0.status = 'submitted')::bigint AS submitted,
                 count(*) FILTER (WHERE r0.status = 'submitted' AND r0.due_at IS NOT NULL AND r0.submitted_at > r0.due_at)::bigint AS late,
                 count(*) FILTER (WHERE r0.status = 'submitted' AND (r0.due_at IS NULL OR r0.submitted_at <= r0.due_at))::bigint AS on_time,
                 count(*) FILTER (WHERE r0.status = 'submitted' AND r0.quiet)::bigint AS quiet
            FROM public.registers r0
            JOIN public.schools s ON s.id = r0.school_id
           WHERE r0.register_date > (now() AT TIME ZONE s.timezone)::date - 7
             AND r0.register_date <= (now() AT TIME ZONE s.timezone)::date
           GROUP BY r0.school_id
      ) r
     CROSS JOIN LATERAL (VALUES
         ('submitted', r.submitted),
         ('late', r.late),
         ('on_time', r.on_time),
         ('quiet', r.quiet)
     ) AS dim(name, cnt)

    UNION ALL
    SELECT 'attendance_marks_7d', m.school_id, m.mark::text, count(*)::bigint
      FROM public.attendance_marks m
     WHERE m.marked_at > now() - interval '7 days'
     GROUP BY m.school_id, m.mark

    UNION ALL
    SELECT 'attendance_marks_source_7d', m.school_id, m.source::text, count(*)::bigint
      FROM public.attendance_marks m
     WHERE m.marked_at > now() - interval '7 days'
     GROUP BY m.school_id, m.source

    UNION ALL
    SELECT 'teacher_absences_7d', ta.school_id, ta.status::text, count(*)::bigint
      FROM public.teacher_absences ta
     WHERE ta.reported_at > now() - interval '7 days'
     GROUP BY ta.school_id, ta.status

    UNION ALL
    SELECT 'cover_decisions_7d', cd.school_id, cd.kind::text, count(*)::bigint
      FROM public.cover_decisions cd
     WHERE cd.decided_at > now() - interval '7 days'
       AND cd.superseded_at IS NULL
     GROUP BY cd.school_id, cd.kind

    UNION ALL
    SELECT 'extra_sessions_7d', es.school_id, ''::text, count(*)::bigint
      FROM public.extra_sessions es
     WHERE es.created_at > now() - interval '7 days'
     GROUP BY es.school_id

    UNION ALL
    SELECT 'pupil_absences_7d', pa.school_id, ''::text, count(DISTINCT pa.notice_id)::bigint
      FROM public.pupil_absence_notices pa
     WHERE pa.created_at > now() - interval '7 days'
       AND NOT pa.cancelled
     GROUP BY pa.school_id

    UNION ALL
    SELECT 'presence_requests_7d', pr.school_id,
           CASE WHEN pr.urgent THEN 'urgent' ELSE 'routine' END, count(*)::bigint
      FROM public.presence_requests pr
     WHERE pr.sent_at > now() - interval '7 days'
     GROUP BY pr.school_id, pr.urgent

    UNION ALL
    SELECT 'presence_answers_7d', pa.school_id, ''::text, count(*)::bigint
      FROM public.presence_answers pa
     WHERE pa.created_at > now() - interval '7 days'
     GROUP BY pa.school_id

    UNION ALL
    SELECT 'paper_sheets_7d', ps.school_id, ps.kind, count(*)::bigint
      FROM public.paper_sheets ps
     WHERE ps.created_at > now() - interval '7 days'
     GROUP BY ps.school_id, ps.kind

    -- 4. Family and community
    UNION ALL
    SELECT 'notices_7d', n.school_id, ''::text, count(*)::bigint
      FROM public.inbox_notices n
     WHERE n.published_at > now() - interval '7 days'
     GROUP BY n.school_id

    UNION ALL
    SELECT 'notice_recipients_7d', nr.school_id, ''::text, count(*)::bigint
      FROM public.inbox_recipients nr
      JOIN public.inbox_notices n ON n.school_id = nr.school_id AND n.id = nr.notice_id
     WHERE n.published_at > now() - interval '7 days'
     GROUP BY nr.school_id

    UNION ALL
    SELECT 'notice_acks_7d', rr.school_id, ''::text, count(*)::bigint
      FROM public.inbox_recipient_receipts rr
     WHERE rr.event_kind = 'acknowledged'
       AND rr.recorded_at > now() - interval '7 days'
     GROUP BY rr.school_id

    UNION ALL
    SELECT 'inbox_messages_7d', im.school_id, ''::text, count(*)::bigint
      FROM public.inbox_messages im
     WHERE im.sent_at > now() - interval '7 days'
     GROUP BY im.school_id

    UNION ALL
    SELECT 'conversation_posts_7d', cp.school_id, ''::text, count(*)::bigint
      FROM public.conversation_posts cp
     WHERE cp.created_at > now() - interval '7 days'
       AND cp.hidden_at IS NULL
     GROUP BY cp.school_id

    UNION ALL
    SELECT 'conversations_active', c.school_id, c.kind, count(*)::bigint
      FROM public.conversations c
     WHERE c.state = 'active'
     GROUP BY c.school_id, c.kind

    UNION ALL
    SELECT 'behaviour_notes_7d', bn.school_id, v.kind::text, count(*)::bigint
      FROM public.behaviour_notes bn
      JOIN LATERAL (
          SELECT bnv.kind
            FROM public.behaviour_note_versions bnv
           WHERE bnv.school_id = bn.school_id AND bnv.note_id = bn.id
           ORDER BY bnv.version DESC
           LIMIT 1
      ) v ON true
     WHERE bn.sent_at > now() - interval '7 days'
     GROUP BY bn.school_id, v.kind

    UNION ALL
    SELECT 'activities_published_30d', a.school_id, ''::text, count(*)::bigint
      FROM public.activities a
     WHERE a.state = 'published'
       AND a.published_at > now() - interval '30 days'
     GROUP BY a.school_id

    UNION ALL
    SELECT 'activity_answers_30d', aa.school_id, aa.answer, count(*)::bigint
      FROM public.activity_answers aa
     WHERE aa.at > now() - interval '30 days'
     GROUP BY aa.school_id, aa.answer

    UNION ALL
    SELECT 'suggestions_open', sg.school_id, ''::text, count(*)::bigint
      FROM public.suggestions sg
     WHERE sg.decided_version IS NULL
     GROUP BY sg.school_id

    UNION ALL
    SELECT 'suggestions_decided_30d', sg.school_id, sg.state, count(*)::bigint
      FROM public.suggestions sg
     WHERE sg.decided_version IS NOT NULL
       AND sg.activity_at > now() - interval '30 days'
     GROUP BY sg.school_id, sg.state

    UNION ALL
    SELECT 'push_devices_active', d.school_id, d.kind, count(*)::bigint
      FROM public.inbox_devices d
     WHERE d.revoked_at IS NULL AND d.expires_at > now()
     GROUP BY d.school_id, d.kind

    UNION ALL
    SELECT 'delivery_7d', d.school_id,
           d.channel || ':' || CASE WHEN d.state = 'accepted' THEN 'sent' ELSE 'failed' END,
           count(*)::bigint
      FROM (
          SELECT id2.school_id, id2.channel, id2.state, id2.finished_at
            FROM public.inbox_dispatches id2
          UNION ALL
          SELECT sd.school_id, sd.channel, sd.state, sd.finished_at
            FROM public.staff_alert_dispatches sd
      ) d
     WHERE d.state IN ('accepted', 'failed')
       AND d.finished_at > now() - interval '7 days'
     GROUP BY d.school_id, d.channel, CASE WHEN d.state = 'accepted' THEN 'sent' ELSE 'failed' END

    -- 5. Learning and live audio (7d)
    UNION ALL
    SELECT 'progress_lessons_7d', pl.school_id, ''::text, count(*)::bigint
      FROM public.progress_lessons pl
     WHERE pl.recorded_at > now() - interval '7 days' AND NOT pl.voided
     GROUP BY pl.school_id

    UNION ALL
    SELECT 'progress_students_7d', pl.school_id, ''::text, count(DISTINCT pl.student_id)::bigint
      FROM public.progress_lessons pl
     WHERE pl.recorded_at > now() - interval '7 days' AND NOT pl.voided
     GROUP BY pl.school_id

    UNION ALL
    SELECT 'progress_exercises_7d', pe.school_id, ''::text, count(*)::bigint
      FROM public.progress_exercises pe
     WHERE pe.recorded_at > now() - interval '7 days' AND NOT pe.withdrawn
     GROUP BY pe.school_id

    UNION ALL
    SELECT 'progress_handins_7d', ph.school_id, ''::text, count(*)::bigint
      FROM public.progress_handins ph
     WHERE ph.recorded_at > now() - interval '7 days' AND ph.received
     GROUP BY ph.school_id

    UNION ALL
    SELECT 'voice_lessons_7d', vl.school_id, 'started'::text, count(*)::bigint
      FROM public.voice_lessons vl
     WHERE vl.started_at > now() - interval '7 days'
     GROUP BY vl.school_id

    UNION ALL
    SELECT 'voice_lessons_7d', vl.school_id, 'closed'::text, count(*)::bigint
      FROM public.voice_lessons vl
     WHERE vl.closed_at > now() - interval '7 days'
     GROUP BY vl.school_id

    -- 6. Finance and ledger health (exact minor units, currency-tagged via dimension)
    UNION ALL
    SELECT 'tuition_billed_minor', s.id, s.currency::text,
           coalesce((SELECT sum(c.amount) FROM public.charges c WHERE c.school_id = s.id), 0)::bigint
           + coalesce((SELECT sum(ca.amount) FROM public.charge_adjustments ca WHERE ca.school_id = s.id), 0)::bigint
      FROM public.schools s

    UNION ALL
    SELECT 'tuition_billed_30d_minor', s.id, s.currency::text,
           coalesce((SELECT sum(c.amount) FROM public.charges c
                      WHERE c.school_id = s.id AND c.created_at > now() - interval '30 days'), 0)::bigint
           + coalesce((SELECT sum(ca.amount) FROM public.charge_adjustments ca
                        WHERE ca.school_id = s.id AND ca.created_at > now() - interval '30 days'), 0)::bigint
      FROM public.schools s

    UNION ALL
    SELECT 'tuition_collected_minor', s.id, s.currency::text,
           coalesce((SELECT sum(CASE WHEN p.kind = 'payment' THEN p.amount ELSE -p.amount END)
                       FROM public.payments p WHERE p.school_id = s.id), 0)::bigint
      FROM public.schools s

    UNION ALL
    SELECT 'tuition_collected_30d_minor', s.id, s.currency::text,
           coalesce((SELECT sum(CASE WHEN p.kind = 'payment' THEN p.amount ELSE -p.amount END)
                       FROM public.payments p
                      WHERE p.school_id = s.id AND p.created_at > now() - interval '30 days'), 0)::bigint
      FROM public.schools s

    UNION ALL
    SELECT 'tuition_allocated_minor', s.id, s.currency::text,
           coalesce((SELECT sum(pa.amount) FROM public.payment_allocations pa WHERE pa.school_id = s.id), 0)::bigint
      FROM public.schools s

    UNION ALL
    SELECT 'tuition_unapplied_credit_minor', s.id, s.currency::text,
           greatest(0,
               coalesce((SELECT sum(CASE WHEN p.kind = 'payment' THEN p.amount ELSE -p.amount END)
                           FROM public.payments p WHERE p.school_id = s.id), 0)::bigint
               - coalesce((SELECT sum(pa.amount) FROM public.payment_allocations pa WHERE pa.school_id = s.id), 0)::bigint
           )
      FROM public.schools s

    UNION ALL
    SELECT 'tuition_payments_30d', p.school_id, p.kind::text, count(*)::bigint
      FROM public.payments p
     WHERE p.created_at > now() - interval '30 days'
     GROUP BY p.school_id, p.kind

    UNION ALL
    SELECT 'tuition_receipts_30d', rc.school_id, ''::text, count(*)::bigint
      FROM public.receipts rc
     WHERE rc.issued_at > now() - interval '30 days'
     GROUP BY rc.school_id

    -- 7. Support accesses (30d)
    UNION ALL
    SELECT 'operator_accesses_30d', oa.school_id, oa.level, count(*)::bigint
      FROM public.operator_accesses oa
     WHERE oa.opened_at > now() - interval '30 days'
     GROUP BY oa.school_id, oa.level;
END
$$;

REVOKE ALL ON FUNCTION app.business_metrics_daily() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.business_metrics_daily() TO manbitna_app;
