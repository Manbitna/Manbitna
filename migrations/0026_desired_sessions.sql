-- 0026: app.desired_sessions, the one rule of which sessions should exist (feature 003 US4 T075;
-- data-model.md of 003 "Functions and triggers"; research R4). Forward-only.
--
-- Publish, the queue's generation windows, the daily catch-up and the publish preview all read this
-- function, so they cannot disagree (research R9). `crates/domain/src/timetable.rs` holds the pure
-- reference of the same rule, and tests/access/tests/desired_sessions_diff.rs compares the two.
--
-- Per date of [p_from, p_to):
--   * the governing version is the published `special` version covering the date, otherwise the
--     `regular` one covering it. A `superseded` regular version still governs its own range (it ended
--     where its successor starts); a draft, discarded or withdrawn one governs nothing;
--   * each of its slots (not removed) on that weekday becomes a desired session, for groups that are
--     not archived and whose term contains the date;
--   * its desired status is `cancelled` with the reason `holiday` or `closure` when a published
--     calendar exception covers the date and the group's programme (the exception that starts first
--     and then has the lowest id, when several do), otherwise `scheduled`.
--
-- SECURITY INVOKER and STABLE: row-level security applies to the caller, and the school is filtered
-- explicitly as well, so a caller with no request context (the owner role) reads nothing. The
-- function writes nothing; reconcile (crates/db/src/timetable/reconcile.rs) applies it.

CREATE FUNCTION app.desired_sessions(p_from date, p_to date)
RETURNS TABLE (
    school_id            uuid,
    group_id             uuid,
    session_date         date,
    start_time           time,
    end_time             time,
    teacher_id           uuid,
    room_id              uuid,
    slot_key             uuid,
    timetable_slot_id    uuid,
    timetable_id         uuid,
    status               public.session_status,
    cancel_reason        public.cancel_reason,
    cancel_exception_id  uuid
)
    LANGUAGE sql STABLE
    AS $$
    WITH days AS (
        SELECT g.d::date AS day, extract(isodow FROM g.d)::smallint AS weekday
          FROM generate_series(p_from::timestamp, (p_to - 1)::timestamp, interval '1 day') AS g (d)
    ),
    governing AS (
        SELECT days.day, days.weekday, v.id AS timetable_id
          FROM days
         CROSS JOIN LATERAL (
              SELECT t.id
                FROM public.timetables t
               WHERE t.school_id = (SELECT app.current_school_id())
                 AND t.status IN ('published', 'superseded')
                 AND t.effective_from <= days.day
                 AND (t.effective_to IS NULL OR days.day < t.effective_to)
               ORDER BY (t.kind = 'special') DESC, t.effective_from DESC, t.id
               LIMIT 1) AS v
    )
    SELECT sl.school_id,
           sl.group_id,
           gv.day,
           sl.start_time,
           sl.end_time,
           sl.teacher_id,
           sl.room_id,
           sl.slot_key,
           sl.id,
           sl.timetable_id,
           CASE WHEN ex.id IS NULL THEN 'scheduled'::public.session_status ELSE 'cancelled'::public.session_status END,
           ex.kind::text::public.cancel_reason,
           ex.id
      FROM governing gv
      JOIN public.timetable_slots sl
        ON sl.school_id = (SELECT app.current_school_id())
       AND sl.timetable_id = gv.timetable_id
       AND sl.weekday = gv.weekday
       AND sl.removed_at IS NULL
      JOIN public.groups gr
        ON gr.school_id = sl.school_id AND gr.id = sl.group_id AND gr.archived_at IS NULL
      JOIN public.terms tm
        ON tm.school_id = gr.school_id AND tm.id = gr.term_id
       AND tm.starts_on <= gv.day AND gv.day < tm.ends_on
      LEFT JOIN LATERAL (
           SELECT e.id, e.kind
             FROM public.calendar_exceptions e
            WHERE e.school_id = sl.school_id
              AND e.status = 'published'
              AND e.starts_on <= gv.day AND gv.day < e.ends_on
              AND (e.programme_id IS NULL OR e.programme_id = gr.programme_id)
            ORDER BY e.starts_on, e.id
            LIMIT 1) AS ex ON true
$$;
REVOKE EXECUTE ON FUNCTION app.desired_sessions(date, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.desired_sessions(date, date) TO manbitna_app;
