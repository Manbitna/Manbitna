-- D006: demo copies move a tuition charge's month by whole months (feature 006, data-model.md "Demo copies").
-- Applied only by `migrate up --demo`, like D001 to D005.
--
-- `app.demo_copy_template` (D001's copy function, renamed by D004) shifts every date column by whole weeks.
-- `charges.period_month` is the first day of a month (a CHECK), so a shift by days would break it and could
-- fold two months into one. This replaces the function with D001's body plus one case for that column.
-- Nothing else changes: a later change to the copy function must keep the case.

CREATE OR REPLACE FUNCTION app.demo_copy_template(p_visit_hash bytea, p_today date) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_tpl demo_template;
    v_copy uuid;
    v_short text;
    v_salt bytea := uuid_send(gen_random_uuid());
    v_shift integer;
    v_days integer;
    v_plan record;
    v_col record;
    v_key text;
    v_list text;
    v_exprs text;
    v_expr text;
BEGIN
    SELECT * INTO v_tpl FROM demo_template;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'there is no demo template; run `seed demo-template`' USING ERRCODE = 'DM005';
    END IF;
    -- The copy's own id is the template's id mapped like every other: a uuid that names the school
    -- (an audit event's entity) then points at the copy, with no special case.
    v_copy := app.demo_map(v_salt, v_tpl.school_id);
    v_short := right(replace(v_copy::text, '-', ''), 8);
    v_days := app.demo_week_start(v_tpl.school_id, p_today) - v_tpl.anchor_week;
    IF v_days % 7 <> 0 THEN
        RAISE EXCEPTION 'the anchor week % does not start on the school''s first teaching day', v_tpl.anchor_week
            USING ERRCODE = '55000';
    END IF;
    v_shift := v_days / 7;

    PERFORM app.begin_school_maintenance(v_copy);

    -- The accounts of the template's people come before the memberships that point at them.
    INSERT INTO accounts (id, email, preferred_language, appearance, created_at, disabled_at)
    SELECT app.demo_map(v_salt, a.id),
           ('persona.' || coalesce((SELECT dp.sort::text
                                      FROM demo_personas dp
                                      JOIN memberships m ON m.school_id = dp.school_id AND m.id = dp.membership_id
                                     WHERE dp.school_id = v_tpl.school_id AND m.account_id = a.id
                                     LIMIT 1),
                                   'x' || row_number() OVER (ORDER BY a.id))
                 || '.' || v_short || '@demo.manbitna.invalid')::citext,
           a.preferred_language, a.appearance, a.created_at + make_interval(days => v_days),
           a.disabled_at + make_interval(days => v_days)
      FROM accounts a
     WHERE a.id IN (SELECT m.account_id FROM memberships m
                     WHERE m.school_id = v_tpl.school_id AND m.account_id IS NOT NULL
                    UNION
                    SELECT e.actor_account_id FROM audit_events e
                     WHERE e.school_id = v_tpl.school_id AND e.actor_account_id IS NOT NULL);

    -- The school row first (the same builder, keyed by `id`), then every table in foreign-key order.
    FOR v_plan IN SELECT 'schools'::text AS tbl, NULL::text[] AS deferred_columns, 0 AS seq
                  UNION ALL SELECT p.tbl, p.deferred_columns, p.seq FROM app.demo_copy_plan(false) p
                  ORDER BY seq
    LOOP
        v_key := CASE WHEN v_plan.tbl = 'schools' THEN 'id' ELSE 'school_id' END;
        v_list := NULL;
        v_exprs := NULL;
        FOR v_col IN
            SELECT a.attname::text AS name, format_type(a.atttypid, NULL) AS typ
              FROM pg_attribute a
             WHERE a.attrelid = format('public.%I', v_plan.tbl)::regclass
               AND a.attnum > 0 AND NOT a.attisdropped AND a.attgenerated = ''
             ORDER BY a.attnum
        LOOP
            v_expr := CASE
                WHEN v_col.name = v_key THEN quote_literal(v_copy) || '::uuid'
                WHEN v_plan.deferred_columns IS NOT NULL AND v_col.name = ANY (v_plan.deferred_columns) THEN 'NULL'
                WHEN v_plan.tbl = 'schools' AND v_col.name = 'slug' THEN quote_literal('demo-' || v_short)
                WHEN v_plan.tbl = 'schools' AND v_col.name = 'status' THEN '''active''::public.school_status'
                WHEN v_plan.tbl = 'academic_years' AND v_col.name = 'label' THEN
                    format('(extract(year FROM t.starts_on + %1$s)::int::text || ''/'' || extract(year FROM t.ends_on + %1$s - 1)::int::text)', v_days)
                -- A CHECK that orders two uuids (student_a_id < student_b_id) does not survive a mapping
                -- that reorders them, so the mapped pair is put back in order.
                WHEN v_plan.tbl = 'duplicate_candidates' AND v_col.name = 'student_a_id' THEN
                    format('least(app.demo_map(%1$L::bytea, t.student_a_id), app.demo_map(%1$L::bytea, t.student_b_id))', v_salt)
                WHEN v_plan.tbl = 'duplicate_candidates' AND v_col.name = 'student_b_id' THEN
                    format('greatest(app.demo_map(%1$L::bytea, t.student_a_id), app.demo_map(%1$L::bytea, t.student_b_id))', v_salt)
                WHEN v_plan.tbl = 'invitations' AND v_col.name = 'token_hash' THEN
                    format('sha256(%L::bytea || t.token_hash)', v_salt)
                -- 006: a charge's month is the first of a month; it moves by whole months, never by days,
                -- so that two months never fold into one (D006).
                WHEN v_plan.tbl = 'charges' AND v_col.name = 'period_month' THEN
                    format('(t.period_month + make_interval(months => round(%s / 30.4375)::int))::date', v_days)
                WHEN v_col.typ = 'uuid' THEN format('app.demo_map(%L::bytea, t.%I)', v_salt, v_col.name)
                WHEN v_col.typ = 'uuid[]' THEN
                    format('CASE WHEN t.%2$I IS NULL THEN NULL ELSE coalesce((SELECT array_agg(app.demo_map(%1$L::bytea, u) ORDER BY o) '
                           'FROM unnest(t.%2$I) WITH ORDINALITY AS x(u, o)), ARRAY[]::uuid[]) END', v_salt, v_col.name)
                WHEN v_col.typ IN ('date', 'timestamp with time zone', 'timestamp without time zone') THEN
                    format('t.%I + %s', v_col.name, CASE WHEN v_col.typ = 'date' THEN v_days::text ELSE format('interval ''%s days''', v_days) END)
                WHEN v_col.typ = 'daterange' THEN
                    format('CASE WHEN t.%1$I IS NULL OR isempty(t.%1$I) THEN t.%1$I ELSE daterange(lower(t.%1$I) + %2$s, upper(t.%1$I) + %2$s, '
                           'CASE WHEN lower_inc(t.%1$I) THEN ''['' ELSE ''('' END || CASE WHEN upper_inc(t.%1$I) THEN '']'' ELSE '')'' END) END',
                           v_col.name, v_days)
                WHEN v_col.typ = 'tstzrange' THEN
                    format('CASE WHEN t.%1$I IS NULL OR isempty(t.%1$I) THEN t.%1$I ELSE tstzrange(lower(t.%1$I) + interval ''%2$s days'', upper(t.%1$I) + interval ''%2$s days'', '
                           'CASE WHEN lower_inc(t.%1$I) THEN ''['' ELSE ''('' END || CASE WHEN upper_inc(t.%1$I) THEN '']'' ELSE '')'' END) END',
                           v_col.name, v_days)
                WHEN v_col.typ = 'jsonb' THEN format('app.demo_map_json(%L::bytea, %s, t.%I)', v_salt, v_days, v_col.name)
                ELSE format('t.%I', v_col.name)
            END;
            v_list := concat_ws(', ', v_list, quote_ident(v_col.name));
            v_exprs := concat_ws(', ', v_exprs, v_expr);
        END LOOP;
        EXECUTE format('INSERT INTO public.%1$I (%2$s) SELECT %3$s FROM public.%1$I t WHERE t.%4$I = $1',
                       v_plan.tbl, v_list, v_exprs, v_key)
          USING v_tpl.school_id;

        IF v_plan.tbl = 'schools' THEN
            INSERT INTO demo_copies (school_id, template_version, week_shift, salt)
            VALUES (v_copy, v_tpl.version, v_shift, v_salt);
            INSERT INTO demo_visits (token_hash, school_id) VALUES (p_visit_hash, v_copy);
        END IF;
    END LOOP;

    -- Second step of a cycle: the columns left NULL get their mapped value.
    FOR v_plan IN SELECT p.tbl, p.deferred_columns FROM app.demo_copy_plan(false) p WHERE p.deferred_columns IS NOT NULL
    LOOP
        FOR v_key IN SELECT unnest(v_plan.deferred_columns) LOOP
            EXECUTE format('UPDATE public.%1$I c SET %2$I = app.demo_map(%3$L::bytea, t.%2$I) '
                           'FROM public.%1$I t WHERE t.school_id = $1 AND c.school_id = $2 AND c.id = app.demo_map(%3$L::bytea, t.id)',
                           v_plan.tbl, v_key, v_salt)
              USING v_tpl.school_id, v_copy;
        END LOOP;
    END LOOP;

    -- The deferred checks run now, as this definer, and not at commit as the caller: a check written
    -- as an invoker function (check_self_link) would read the copy's rows under the caller's
    -- row-level security, with no request context, and find nothing.
    SET CONSTRAINTS ALL IMMEDIATE;

    PERFORM app.demo_count('created');
    RETURN v_copy;
END
$$;
