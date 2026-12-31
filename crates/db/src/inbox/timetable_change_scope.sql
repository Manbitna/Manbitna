
-- 066 R8: what a timetable change told now would say. Read at fan-out and again at claim, after
-- `feature_intent` (school_id, id, event) and `feature_sources`. One row per changed lesson of the intent.
-- A change still waiting when a newer one touched the same lesson says nothing; the newer one compares with
-- the state before the oldest of them, and says nothing when they cancel out.
-- shortcut: a weekly change and a single one of the same lesson are told apart; merge them when families
-- report the second notice.
, tc_roots AS (
    SELECT i.id AS intent_id, i.event = 'session_changed_by_office' AS staff, c.*
    FROM feature_intent i
    JOIN feature_sources f ON f.school_id = i.school_id AND f.intent_id = i.id AND f.source_table = 'timetable_changes'
    JOIN timetable_changes c ON c.school_id = f.school_id AND c.id = f.source_id
), tc_near AS MATERIALIZED (
    SELECT c.* FROM timetable_changes c
    WHERE c.school_id IN (SELECT school_id FROM tc_roots)
      AND c.notices_at > (SELECT min(created_at) FROM tc_roots) - interval '1 hour'
), tc_keys AS MATERIALIZED (
    SELECT c.id AS change_id, x.session_id AS key
    FROM tc_near c JOIN session_changes x ON x.school_id = c.school_id AND x.change_id = c.id
    UNION
    SELECT c.id, (e->>'key')::uuid
    FROM tc_near c
    LEFT JOIN timetable_changes o ON o.school_id = c.school_id AND o.id = c.undoes_id
    CROSS JOIN LATERAL jsonb_array_elements(CASE WHEN c.action = 'undo' THEN coalesce(o.replaced, '[]') ELSE c.replaced END) e
    WHERE c.scope = 'weekly' AND e ? 'key'
), lesson_change AS MATERIALIZED (
    WITH RECURSIVE chain (root, id) AS (
        SELECT id, id FROM tc_roots
        UNION
        SELECT h.root, o.id FROM chain h
        JOIN tc_near x ON x.id = h.id
        JOIN tc_near o ON o.created_at < x.created_at AND o.notices_at > x.created_at
        WHERE EXISTS (SELECT FROM tc_keys a JOIN tc_keys b ON b.key = a.key WHERE a.change_id = o.id AND b.change_id = x.id)
    ), pair AS (
        SELECT r.intent_id, r.school_id, r.id AS root, r.staff, r.scope, r.action, r.effective_from, r.created_at, r.notices_at, r.created_by, k.key
        FROM tc_roots r JOIN tc_keys k ON k.change_id = r.id
        WHERE NOT TC_DISPATCH OR NOT EXISTS (SELECT FROM tc_near n JOIN tc_keys nk ON nk.change_id = n.id AND nk.key = k.key
            WHERE n.created_at > r.created_at AND n.created_at < r.notices_at AND (r.staff OR n.notify_families))
    )
    -- One lesson, this time only: the values before the oldest change of the chain against the lesson now.
    SELECT p.intent_id, p.school_id, p.root, false AS weekly, p.action::text AS action, p.effective_from, p.created_by, s.id AS session_id, s.group_id,
           s.session_date AS date, s.start_time, s.end_time, s.teacher_id, s.room_id, s.status = 'cancelled' AS cancelled,
           b.added, CASE WHEN b.v ? 'session_date' THEN (b.v->>'session_date')::date ELSE s.session_date END AS old_date,
           NULL::int AS old_weekday, CASE WHEN b.v ? 'start_time' THEN (b.v->>'start_time')::time ELSE s.start_time END AS old_start,
           CASE WHEN b.v ? 'end_time' THEN (b.v->>'end_time')::time ELSE s.end_time END AS old_end,
           CASE WHEN b.v ? 'teacher_id' THEN (b.v->>'teacher_id')::uuid ELSE s.teacher_id END AS old_teacher_id,
           CASE WHEN b.v ? 'room_id' THEN (b.v->>'room_id')::uuid ELSE s.room_id END AS old_room_id,
           b.added OR ROW(CASE WHEN b.v ? 'session_date' THEN (b.v->>'session_date')::date ELSE s.session_date END,
                          CASE WHEN b.v ? 'start_time' THEN (b.v->>'start_time')::time ELSE s.start_time END,
                          CASE WHEN b.v ? 'end_time' THEN (b.v->>'end_time')::time ELSE s.end_time END,
                          CASE WHEN b.v ? 'teacher_id' THEN (b.v->>'teacher_id')::uuid ELSE s.teacher_id END,
                          CASE WHEN b.v ? 'room_id' THEN (b.v->>'room_id')::uuid ELSE s.room_id END,
                          coalesce(b.v->>'status' = 'cancelled', false))
               IS DISTINCT FROM ROW(s.session_date, s.start_time, s.end_time, s.teacher_id, s.room_id, s.status = 'cancelled') AS differs
    FROM pair p
    JOIN sessions s ON s.school_id = p.school_id AND s.id = p.key
    CROSS JOIN LATERAL (
        SELECT coalesce(jsonb_object_agg(q.k, q.val) FILTER (WHERE q.k IS NOT NULL), '{}') AS v, coalesce(bool_or(q.added), false) AS added
        FROM (
            SELECT DISTINCT ON (kv.key) kv.key AS k, kv.value AS val, x.kind = 'add' AS added
            FROM chain h
            JOIN tc_near t ON t.id = h.id
            JOIN session_changes x ON x.school_id = t.school_id AND x.change_id = t.id AND x.session_id = p.key
            LEFT JOIN LATERAL jsonb_each(x.applied_before) kv ON true
            WHERE h.root = p.root
            ORDER BY kv.key, t.created_at, x.id
        ) q
    ) b
    WHERE p.scope = 'once'
    UNION ALL
    -- A weekly lesson: the slot before the oldest change of the chain against the slot from the newest date.
    SELECT p.intent_id, p.school_id, p.root, true, p.action::text, p.effective_from, p.created_by, s.id, coalesce(now_.group_id, was.group_id),
           coalesce(s.session_date, p.effective_from), coalesce(now_.start_time, was.start_time), coalesce(now_.end_time, was.end_time),
           coalesce(now_.teacher_id, was.teacher_id), coalesce(now_.room_id, was.room_id), now_.id IS NULL,
           was.id IS NULL, NULL::date, was.weekday::int, was.start_time, was.end_time, was.teacher_id, was.room_id,
           ROW(was.weekday, was.start_time, was.end_time, was.teacher_id, was.room_id)
               IS DISTINCT FROM ROW(now_.weekday, now_.start_time, now_.end_time, now_.teacher_id, now_.room_id)
    FROM pair p
    CROSS JOIN LATERAL (
        SELECT t.* FROM chain h JOIN tc_near t ON t.id = h.id JOIN tc_keys k ON k.change_id = t.id AND k.key = p.key
        WHERE h.root = p.root ORDER BY t.created_at LIMIT 1
    ) first_
    CROSS JOIN LATERAL (
        SELECT max(t.effective_from) AS on_date FROM chain h JOIN tc_near t ON t.id = h.id WHERE h.root = p.root
    ) newest
    LEFT JOIN LATERAL (
        (SELECT sl.* FROM timetable_slots sl
          WHERE first_.action <> 'undo' AND sl.school_id = p.school_id
            AND sl.id IN (SELECT (e->>'slot')::uuid FROM jsonb_array_elements(first_.replaced) e WHERE e ? 'slot' AND (e->>'key')::uuid = p.key)
            AND (sl.valid_from IS NULL OR sl.valid_from <= first_.effective_from)
          ORDER BY sl.valid_from DESC NULLS LAST LIMIT 1)
        UNION ALL
        (SELECT sl.* FROM timetable_slots sl
          WHERE first_.action = 'undo' AND sl.school_id = p.school_id AND sl.change_id = first_.undoes_id AND sl.slot_key = p.key
          ORDER BY sl.valid_from LIMIT 1)
    ) was ON true
    LEFT JOIN LATERAL (
        SELECT sl.* FROM timetable_slots sl
        WHERE sl.school_id = p.school_id AND sl.slot_key = p.key AND sl.timetable_id = first_.timetable_id AND sl.removed_at IS NULL
          AND (sl.valid_from IS NULL OR sl.valid_from <= newest.on_date) AND (sl.valid_to IS NULL OR sl.valid_to > newest.on_date)
        LIMIT 1
    ) now_ ON true
    LEFT JOIN LATERAL (
        SELECT se.* FROM sessions se WHERE se.school_id = p.school_id AND se.slot_key = p.key AND se.slot_date >= p.effective_from
        ORDER BY se.status = 'withdrawn', se.slot_date LIMIT 1
    ) s ON true
    WHERE p.scope = 'weekly' AND coalesce(now_.group_id, was.group_id) IS NOT NULL
), lesson_told AS MATERIALIZED (
    SELECT l.* FROM lesson_change l WHERE NOT TC_DISPATCH OR l.differs
)
