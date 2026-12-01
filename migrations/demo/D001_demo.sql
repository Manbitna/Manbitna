-- D001: the demo school (feature 010 T007, T008; research R1, R2, R3, R4, R5, R8; data-model.md "Demo
-- migration D001"). Applied only by `migrate up --demo`: a production or staging database never has
-- these tables or functions, so no wrong setting can open a no-password entrance into a real school.
--
-- The demo template and its copies are ordinary schools. Everything below either describes them
-- (the template row, the copies, the personas, the visits, the mailbox) or moves them (copy, erase).
--
-- Every function is SECURITY DEFINER with an explicit search_path, is revoked from PUBLIC, and is
-- granted to manbitna_app only where the application calls it (access_tests::DEMO_APP_CALLABLE_FUNCTIONS).
-- All of them run in UTC, so "N weeks" is exactly N * 7 * 24 hours and a date is a date.

-- ---------------------------------------------------------------------------------------------
-- Tables
-- ---------------------------------------------------------------------------------------------

-- The one template school. At most one row.
CREATE TABLE demo_template (
    singleton    boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    school_id    uuid NOT NULL UNIQUE REFERENCES schools (id),
    -- Bumped by `seed demo-template` when the content changes (research R9).
    version      integer NOT NULL CHECK (version >= 1),
    -- The first teaching day of the template's anchor week: every copy moves by whole weeks from it.
    anchor_week  date NOT NULL,
    written_at   timestamptz NOT NULL DEFAULT now()
);
ALTER TABLE demo_template ENABLE ROW LEVEL SECURITY;

-- A visitor's copy of the template.
CREATE TABLE demo_copies (
    school_id         uuid PRIMARY KEY REFERENCES schools (id),
    template_version  integer NOT NULL CHECK (template_version >= 1),
    -- Weeks added to every date of the template (research R3).
    week_shift        integer NOT NULL,
    -- The input of app.demo_map for this copy.
    salt              bytea NOT NULL CHECK (octet_length(salt) = 16),
    created_at        timestamptz NOT NULL DEFAULT now()
);
ALTER TABLE demo_copies ENABLE ROW LEVEL SECURITY;

-- The roles a visitor can enter as (tenant: the template's rows are copied with the school).
CREATE TABLE demo_personas (
    school_id      uuid NOT NULL REFERENCES schools (id),
    key            text NOT NULL CHECK (key IN ('director', 'administrator', 'finance_officer', 'teacher',
                                                 'guardian', 'student', 'adult_learner')),
    membership_id  uuid NOT NULL,
    -- The order of the entrance page, and the `<n>` of the persona's account address.
    sort           smallint NOT NULL CHECK (sort BETWEEN 1 AND 20),
    PRIMARY KEY (school_id, key),
    UNIQUE (school_id, sort),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);
SELECT app.enable_tenant_rls('demo_personas');
-- No grant to manbitna_app: read only through app.demo_enter and app.demo_personas.

-- The cookie of a visit points at the visitor's copy. No personal data.
CREATE TABLE demo_visits (
    -- SHA-256 of the 32-byte `mb_demo` cookie.
    token_hash  bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    school_id   uuid NOT NULL REFERENCES demo_copies (school_id),
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX demo_visits_school ON demo_visits (school_id);
ALTER TABLE demo_visits ENABLE ROW LEVEL SECURITY;

-- What the copy would have sent (tenant). Written only by app.demo_store_message.
CREATE TABLE demo_mailbox (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    -- `invitation`, `sign_in_code`, and the kinds later features add.
    kind        text NOT NULL CHECK (kind ~ '^[a-z][a-z_]{2,39}$'),
    -- As typed in the copy; never used to send anything.
    recipient   text NOT NULL CHECK (btrim(recipient) <> '' AND char_length(recipient) <= 320),
    subject     text NOT NULL,
    body        text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id)
);
CREATE INDEX demo_mailbox_school_time ON demo_mailbox (school_id, created_at DESC);
SELECT app.enable_tenant_rls('demo_mailbox');
GRANT SELECT ON demo_mailbox TO manbitna_app;

-- New copies per network address and hour (research R8). The address is only ever stored hashed,
-- with the day's salt, and rows older than 24 hours are deleted.
CREATE TABLE demo_entry_counts (
    address_hash  bytea NOT NULL CHECK (octet_length(address_hash) = 32),
    hour          timestamptz NOT NULL,
    copies        integer NOT NULL CHECK (copies >= 1),
    PRIMARY KEY (address_hash, hour)
);
ALTER TABLE demo_entry_counts ENABLE ROW LEVEL SECURITY;

CREATE TABLE demo_salt (
    day   date PRIMARY KEY,
    salt  bytea NOT NULL CHECK (octet_length(salt) = 32)
);
ALTER TABLE demo_salt ENABLE ROW LEVEL SECURITY;

-- Anonymous counts for the operator console.
CREATE TABLE demo_daily (
    day      date PRIMARY KEY,
    created  integer NOT NULL DEFAULT 0 CHECK (created >= 0),
    erased   integer NOT NULL DEFAULT 0 CHECK (erased >= 0),
    -- Refused because the demo was full.
    busy     integer NOT NULL DEFAULT 0 CHECK (busy >= 0),
    -- Refused because one address made 10 copies in an hour.
    limited  integer NOT NULL DEFAULT 0 CHECK (limited >= 0)
);
ALTER TABLE demo_daily ENABLE ROW LEVEL SECURITY;

-- ---------------------------------------------------------------------------------------------
-- Mapping helpers
-- ---------------------------------------------------------------------------------------------

-- A deterministic UUID (version 8) from SHA-256(salt || id): references between copied rows stay
-- consistent without a mapping table, and two copies (two salts) share no id.
CREATE FUNCTION app.demo_map(p_salt bytea, p_id uuid) RETURNS uuid
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT encode(
                   set_byte(set_byte(substring(d FROM 1 FOR 16), 6, (get_byte(d, 6) & 15) | 128),
                            8, (get_byte(d, 8) & 63) | 128),
                   'hex')::uuid
          FROM (SELECT sha256(p_salt || uuid_send(p_id)) AS d) x
    $$;

-- The same for every uuid written as text inside a jsonb value, and for every `YYYY-MM-DD` date
-- (moved by p_days). session_changes.after and audit_events.changes hold such values.
CREATE FUNCTION app.demo_map_json(p_salt bytea, p_days integer, p_value jsonb) RETURNS jsonb
    LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_text text;
    v_hit text;
BEGIN
    IF p_value IS NULL THEN
        RETURN NULL;
    END IF;
    v_text := p_value::text;
    FOR v_hit IN
        SELECT DISTINCT m[1] FROM regexp_matches(
            v_text, '([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})', 'g') AS m
    LOOP
        v_text := replace(v_text, v_hit, app.demo_map(p_salt, v_hit::uuid)::text);
    END LOOP;
    FOR v_hit IN
        SELECT DISTINCT m[1] FROM regexp_matches(v_text, '"([0-9]{4}-[0-9]{2}-[0-9]{2})"', 'g') AS m
    LOOP
        v_text := replace(v_text, '"' || v_hit || '"', '"' || ((v_hit::date + p_days)::text) || '"');
    END LOOP;
    RETURN v_text::jsonb;
END
$$;

-- The tables a copy does not carry. Import batches and rows are a visitor's own work, support grants
-- name platform operators, and the demo platform tables describe the copies themselves.
CREATE FUNCTION app.demo_copy_excluded() RETURNS text[]
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT ARRAY['import_batches', 'import_rows', 'support_grants',
                     'demo_template', 'demo_copies', 'demo_visits']
    $$;

-- The tables with a school_id, in foreign-key order (parents first), read from the catalog: no
-- hand-kept list, so a table a later feature adds is copied with no change here (FR-014).
--
--   * Only foreign keys that are not INITIALLY DEFERRED order the tables: a deferred one is checked
--     at commit, when every row is in.
--   * A self-reference is satisfied inside the one statement that copies the table.
--   * A cycle of immediate foreign keys is broken at a table whose blocking foreign key columns are
--     nullable: they are inserted NULL and set afterwards (`deferred_columns`, two steps).
--
-- p_erase includes the tables a copy never carries (a visitor's imports), because erasing must leave
-- 0 rows with the school's id; the demo platform tables are always left out (the erase functions
-- delete them themselves).
CREATE FUNCTION app.demo_copy_plan(p_erase boolean DEFAULT false)
    RETURNS TABLE (seq integer, tbl text, deferred_columns text[])
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_tables text[];
    v_done text[] := ARRAY[]::text[];
    v_ready text[];
    v_pick text;
    v_cand text;
    v_cols text[];
    v_seq integer := 0;
    v_excluded text[];
BEGIN
    v_excluded := CASE WHEN p_erase THEN ARRAY['demo_template', 'demo_copies', 'demo_visits']
                       ELSE app.demo_copy_excluded() END;
    SELECT array_agg(c.relname::text ORDER BY c.relname) INTO v_tables
      FROM pg_class c
      JOIN pg_namespace n ON n.oid = c.relnamespace
      JOIN pg_attribute a ON a.attrelid = c.oid AND a.attname = 'school_id' AND NOT a.attisdropped
                         AND a.atttypid = 'uuid'::regtype
     WHERE n.nspname = 'public' AND c.relkind = 'r' AND c.relname <> ALL (v_excluded);

    WHILE cardinality(v_tables) > cardinality(v_done) LOOP
        -- The tables whose foreign keys to other copied tables are all satisfied.
        SELECT array_agg(t ORDER BY t) INTO v_ready
          FROM unnest(v_tables) AS t
         WHERE t <> ALL (v_done)
           AND NOT EXISTS (
                SELECT FROM pg_constraint k
                  JOIN pg_class child ON child.oid = k.conrelid
                  JOIN pg_class parent ON parent.oid = k.confrelid
                 WHERE k.contype = 'f' AND child.relname = t AND child.relnamespace = 'public'::regnamespace
                   AND NOT k.condeferred
                   AND parent.relname <> t
                   AND parent.relname = ANY (v_tables)
                   AND parent.relname <> ALL (v_done));
        IF v_ready IS NOT NULL THEN
            FOREACH v_pick IN ARRAY v_ready LOOP
                v_seq := v_seq + 1;
                v_done := v_done || v_pick;
                seq := v_seq; tbl := v_pick; deferred_columns := NULL;
                RETURN NEXT;
            END LOOP;
            CONTINUE;
        END IF;

        -- A cycle: take the first table whose blocking foreign keys all have a nullable column.
        v_pick := NULL;
        FOR v_cand IN SELECT t FROM unnest(v_tables) AS t WHERE t <> ALL (v_done) ORDER BY t LOOP
            IF EXISTS (SELECT FROM pg_constraint k
                         JOIN pg_class child ON child.oid = k.conrelid
                         JOIN pg_class parent ON parent.oid = k.confrelid
                        WHERE k.contype = 'f' AND child.relname = v_cand AND child.relnamespace = 'public'::regnamespace
                          AND NOT k.condeferred AND parent.relname <> v_cand
                          AND parent.relname = ANY (v_tables) AND parent.relname <> ALL (v_done))
               AND NOT EXISTS (SELECT FROM pg_constraint k
                                 JOIN pg_class child ON child.oid = k.conrelid
                                 JOIN pg_class parent ON parent.oid = k.confrelid
                                WHERE k.contype = 'f' AND child.relname = v_cand AND child.relnamespace = 'public'::regnamespace
                                  AND NOT k.condeferred AND parent.relname <> v_cand
                                  AND parent.relname = ANY (v_tables) AND parent.relname <> ALL (v_done)
                                  AND NOT EXISTS (SELECT FROM pg_attribute att
                                                   WHERE att.attrelid = k.conrelid AND att.attnum = ANY (k.conkey)
                                                     AND NOT att.attnotnull)) THEN
                SELECT array_agg(DISTINCT att.attname::text) INTO v_cols
                  FROM pg_constraint k
                  JOIN pg_class child ON child.oid = k.conrelid
                  JOIN pg_class parent ON parent.oid = k.confrelid
                  JOIN pg_attribute att ON att.attrelid = k.conrelid AND att.attnum = ANY (k.conkey)
                 WHERE k.contype = 'f' AND child.relname = v_cand AND child.relnamespace = 'public'::regnamespace
                   AND NOT k.condeferred AND parent.relname <> v_cand
                   AND parent.relname = ANY (v_tables) AND parent.relname <> ALL (v_done)
                   AND NOT att.attnotnull;
                v_pick := v_cand;
                EXIT;
            END IF;
        END LOOP;
        IF v_pick IS NULL THEN
            RAISE EXCEPTION 'a cycle of foreign keys among the tables with a school_id cannot be broken: every table of it has a not-null column in the cycle'
                USING ERRCODE = '55000';
        END IF;
        v_seq := v_seq + 1;
        v_done := v_done || v_pick;
        seq := v_seq; tbl := v_pick; deferred_columns := v_cols;
        RETURN NEXT;
    END LOOP;
END
$$;

-- The school's first teaching day on or before p_day: the latest day of the last seven that is not a
-- weekend day while the day before it is one (Sunday for a Friday-Saturday weekend). Friday and
-- Saturday therefore map to the week just ended. A school with no weekend starts its week on Monday.
CREATE FUNCTION app.demo_week_start(p_school_id uuid, p_day date) RETURNS date
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT coalesce(
            (SELECT max(d::date)
               FROM schools s, generate_series(p_day - 6, p_day, interval '1 day') AS d
              WHERE s.id = p_school_id
                AND cardinality(s.weekend_days) > 0
                AND NOT (extract(isodow FROM d)::smallint = ANY (s.weekend_days))
                AND (extract(isodow FROM d - interval '1 day')::smallint = ANY (s.weekend_days))),
            (SELECT max(d::date) FROM generate_series(p_day - 6, p_day, interval '1 day') AS d
              WHERE extract(isodow FROM d) = 1))
    $$;

-- The last use of a copy: the newest sign-in activity of its accounts, or its creation (research R5).
CREATE FUNCTION app.demo_last_use(p_school_id uuid) RETURNS timestamptz
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT greatest(c.created_at,
                        coalesce((SELECT max(s.last_seen_at)
                                    FROM auth_sessions s
                                   WHERE s.account_id IN (SELECT m.account_id FROM memberships m
                                                           WHERE m.school_id = p_school_id
                                                             AND m.account_id IS NOT NULL)),
                                 c.created_at))
          FROM demo_copies c WHERE c.school_id = p_school_id
    $$;

-- The day's salt for hashing network addresses, made on first use.
CREATE FUNCTION app.demo_day_salt() RETURNS bytea
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_salt bytea;
BEGIN
    INSERT INTO demo_salt (day, salt) VALUES (current_date, uuid_send(gen_random_uuid()) || uuid_send(gen_random_uuid()))
    ON CONFLICT DO NOTHING;
    SELECT s.salt INTO v_salt FROM demo_salt s WHERE s.day = current_date;
    RETURN v_salt;
END
$$;

-- Adds one to a counter of today's row of demo_daily.
CREATE FUNCTION app.demo_count(p_column text, p_by integer DEFAULT 1) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
BEGIN
    IF p_column NOT IN ('created', 'erased', 'busy', 'limited') THEN
        RAISE EXCEPTION 'unknown counter %', p_column USING ERRCODE = '22023';
    END IF;
    EXECUTE format('INSERT INTO demo_daily (day, %1$I) VALUES (current_date, $1) '
                   'ON CONFLICT (day) DO UPDATE SET %1$I = demo_daily.%1$I + $1', p_column)
      USING p_by;
END
$$;

-- ---------------------------------------------------------------------------------------------
-- Copy and erase
-- ---------------------------------------------------------------------------------------------

-- Makes a copy of the template for the visit and returns the copy's school id. No limit is applied
-- here (app.demo_new_copy and app.demo_start_over apply them). Private.
--
-- One transaction, in a maintenance window of the new school (the guards also refuse inserts such as
-- the slots of a published timetable). For each table of app.demo_copy_plan(), one INSERT ... SELECT
-- from the template's rows:
--   * school_id becomes the copy's id;
--   * every other uuid (and each element of a uuid array, and each uuid written inside a jsonb value)
--     goes through app.demo_map with the copy's salt;
--   * every date, timestamptz, daterange and tstzrange moves by the copy's week shift, in whole weeks;
--     time and timerange values do not move;
--   * the school's slug, status and the accounts' addresses are the copy's own; the academic year
--     label is recomputed from the moved dates; an invitation's token hash is re-derived so that it
--     stays unique.
CREATE FUNCTION app.demo_make_copy(p_visit_hash bytea, p_today date) RETURNS uuid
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

-- Erases a school and everything that belongs to it, in a maintenance window: its rows in reverse
-- foreign-key order, then its accounts and their sessions, its visits and the school row. Private.
CREATE FUNCTION app.demo_erase_school(p_school_id uuid) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_plan record;
    v_column text;
    v_accounts uuid[];
BEGIN
    PERFORM app.begin_school_maintenance(p_school_id);

    SELECT array_agg(DISTINCT x.account_id) INTO v_accounts
      FROM (SELECT m.account_id FROM memberships m WHERE m.school_id = p_school_id AND m.account_id IS NOT NULL
            UNION
            SELECT e.actor_account_id FROM audit_events e WHERE e.school_id = p_school_id AND e.actor_account_id IS NOT NULL) x;

    -- Only accounts that belong to this school alone go (a copy's always do; a fixture school's person
    -- may hold a role elsewhere).
    SELECT array_agg(a) INTO v_accounts FROM unnest(v_accounts) AS a
     WHERE NOT EXISTS (SELECT FROM memberships m WHERE m.account_id = a AND m.school_id <> p_school_id)
       AND NOT EXISTS (SELECT FROM audit_events e WHERE e.actor_account_id = a AND e.school_id <> p_school_id);

    DELETE FROM demo_visits WHERE school_id = p_school_id;
    DELETE FROM auth_sessions WHERE account_id = ANY (v_accounts);

    -- A cycle broken in two steps on the way in is broken the same way on the way out.
    FOR v_plan IN SELECT p.tbl, p.deferred_columns FROM app.demo_copy_plan(true) p WHERE p.deferred_columns IS NOT NULL
    LOOP
        FOREACH v_column IN ARRAY v_plan.deferred_columns LOOP
            EXECUTE format('UPDATE public.%I SET %I = NULL WHERE school_id = $1', v_plan.tbl, v_column) USING p_school_id;
        END LOOP;
    END LOOP;
    FOR v_plan IN SELECT p.tbl FROM app.demo_copy_plan(true) p ORDER BY p.seq DESC
    LOOP
        EXECUTE format('DELETE FROM public.%I WHERE school_id = $1', v_plan.tbl) USING p_school_id;
    END LOOP;

    DELETE FROM demo_copies WHERE school_id = p_school_id;
    DELETE FROM demo_template WHERE school_id = p_school_id;
    DELETE FROM accounts WHERE id = ANY (v_accounts);
    DELETE FROM schools WHERE id = p_school_id;
END
$$;

-- Erases one copy (and counts it). Internal: called by start over, the cleanup and the capacity rule.
CREATE FUNCTION app.demo_erase_copy(p_school_id uuid) RETURNS boolean
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM demo_copies c WHERE c.school_id = p_school_id) THEN
        RETURN false;
    END IF;
    PERFORM app.demo_erase_school(p_school_id);
    PERFORM app.demo_count('erased');
    RETURN true;
END
$$;

-- ---------------------------------------------------------------------------------------------
-- The calls of the entrance
-- ---------------------------------------------------------------------------------------------

-- A first visit: applies the per-address limit and the capacity, then copies the template. The
-- refusals are answers, not errors, so that their counts are kept. `status` is `ok`, `busy` (the
-- demo is full and no copy has been idle for a day) or `rate_limited` (p_per_hour, 10 by default, new
-- copies an hour from one address). p_address is the network address as the application read it; only its salted hash
-- is kept, for 24 hours (FR-016).
CREATE FUNCTION app.demo_new_copy(p_visit_hash bytea, p_address bytea, p_today date, p_max_copies integer DEFAULT 150,
                                  p_per_hour integer DEFAULT 10)
    RETURNS TABLE (status text, school_id uuid)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_address bytea := sha256(app.demo_day_salt() || p_address);
    v_hour timestamptz := date_trunc('hour', now());
    v_used integer;
    v_victim uuid;
    v_copy uuid;
BEGIN
    -- One creation at a time: the capacity and the limit are read and then used.
    PERFORM pg_advisory_xact_lock(hashtextextended('manbitna.demo.new_copy', 0));

    SELECT e.copies INTO v_used FROM demo_entry_counts e WHERE e.address_hash = v_address AND e.hour = v_hour;
    IF coalesce(v_used, 0) >= p_per_hour THEN
        PERFORM app.demo_count('limited');
        RETURN QUERY SELECT 'rate_limited'::text, NULL::uuid;
        RETURN;
    END IF;

    IF (SELECT count(*) FROM demo_copies) >= p_max_copies THEN
        SELECT c.school_id INTO v_victim FROM demo_copies c
         WHERE app.demo_last_use(c.school_id) < now() - interval '24 hours'
         ORDER BY app.demo_last_use(c.school_id), c.school_id
         LIMIT 1;
        IF v_victim IS NULL THEN
            PERFORM app.demo_count('busy');
            RETURN QUERY SELECT 'busy'::text, NULL::uuid;
            RETURN;
        END IF;
        PERFORM app.demo_erase_copy(v_victim);
    END IF;

    v_copy := app.demo_make_copy(p_visit_hash, p_today);
    INSERT INTO demo_entry_counts (address_hash, hour, copies) VALUES (v_address, v_hour, 1)
    ON CONFLICT (address_hash, hour) DO UPDATE SET copies = demo_entry_counts.copies + 1;
    RETURN QUERY SELECT 'ok'::text, v_copy;
END
$$;

-- Enters the visit's copy as a persona: an ordinary auth_sessions row for the persona's account
-- (research R5), so every rule of the product applies unchanged. The sessions that the copy's
-- accounts had are revoked ("demo role change"). `status` is `ok`, `copy_ended` (no copy for this
-- visit) or `unknown_persona`. Returns what the application needs to send the visitor home.
CREATE FUNCTION app.demo_enter(p_visit_hash bytea, p_persona text, p_session_hash bytea,
                               p_client public.client_kind, p_device_label text DEFAULT NULL)
    RETURNS TABLE (status text, membership_id uuid, school_id uuid, school_slug text, role text)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_school uuid;
    v_membership uuid;
    v_account uuid;
    v_role text;
    v_slug text;
BEGIN
    SELECT v.school_id INTO v_school FROM demo_visits v WHERE v.token_hash = p_visit_hash;
    IF v_school IS NULL THEN
        RETURN QUERY SELECT 'copy_ended'::text, NULL::uuid, NULL::uuid, NULL::text, NULL::text;
        RETURN;
    END IF;
    SELECT m.id, m.account_id, m.role::text, s.slug INTO v_membership, v_account, v_role, v_slug
      FROM demo_personas dp
      JOIN memberships m ON m.school_id = dp.school_id AND m.id = dp.membership_id
      JOIN schools s ON s.id = dp.school_id
     WHERE dp.school_id = v_school AND dp.key = p_persona AND m.account_id IS NOT NULL;
    IF v_membership IS NULL THEN
        RETURN QUERY SELECT 'unknown_persona'::text, NULL::uuid, NULL::uuid, NULL::text, NULL::text;
        RETURN;
    END IF;

    UPDATE auth_sessions s SET revoked_at = now(), revoked_reason = 'demo role change'
     WHERE s.revoked_at IS NULL
       AND s.account_id IN (SELECT m.account_id FROM memberships m
                             WHERE m.school_id = v_school AND m.account_id IS NOT NULL);
    INSERT INTO auth_sessions (id, account_id, token_hash, client, device_label, expires_at, idle_timeout)
    VALUES (app.uuid_v7(), v_account, p_session_hash, p_client, p_device_label,
            now() + interval '30 days', interval '30 days');
    RETURN QUERY SELECT 'ok'::text, v_membership, v_school, v_slug, v_role;
END
$$;

-- Start over: erases the visit's copy and makes a fresh one for the same visit. The address limit
-- applies, and is checked first, so a refused start over keeps the copy. The capacity needs no check:
-- one copy leaves as one arrives. `status` is `ok`, `rate_limited` or `copy_ended`.
CREATE FUNCTION app.demo_start_over(p_visit_hash bytea, p_address bytea, p_today date, p_per_hour integer DEFAULT 10)
    RETURNS TABLE (status text, school_id uuid)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_address bytea := sha256(app.demo_day_salt() || p_address);
    v_hour timestamptz := date_trunc('hour', now());
    v_used integer;
    v_old uuid;
    v_copy uuid;
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended('manbitna.demo.new_copy', 0));
    SELECT v.school_id INTO v_old FROM demo_visits v WHERE v.token_hash = p_visit_hash;
    IF v_old IS NULL THEN
        RETURN QUERY SELECT 'copy_ended'::text, NULL::uuid;
        RETURN;
    END IF;
    SELECT e.copies INTO v_used FROM demo_entry_counts e WHERE e.address_hash = v_address AND e.hour = v_hour;
    IF coalesce(v_used, 0) >= p_per_hour THEN
        PERFORM app.demo_count('limited');
        RETURN QUERY SELECT 'rate_limited'::text, NULL::uuid;
        RETURN;
    END IF;
    PERFORM app.demo_erase_copy(v_old);
    v_copy := app.demo_make_copy(p_visit_hash, p_today);
    INSERT INTO demo_entry_counts (address_hash, hour, copies) VALUES (v_address, v_hour, 1)
    ON CONFLICT (address_hash, hour) DO UPDATE SET copies = demo_entry_counts.copies + 1;
    RETURN QUERY SELECT 'ok'::text, v_copy;
END
$$;

-- What the copy would have sent: stored in the mailbox of the request's school, which must be a copy.
-- Called by the demo mailer. Nothing is sent.
CREATE FUNCTION app.demo_store_message(p_kind text, p_recipient text, p_subject text, p_body text) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_id uuid := app.uuid_v7();
BEGIN
    IF v_school IS NULL THEN
        RAISE EXCEPTION 'no request context' USING ERRCODE = '42501';
    END IF;
    IF NOT EXISTS (SELECT FROM demo_copies c WHERE c.school_id = v_school) THEN
        RAISE EXCEPTION 'the demo mailbox exists only in a demo copy' USING ERRCODE = '42501';
    END IF;
    INSERT INTO demo_mailbox (id, school_id, kind, recipient, subject, body)
    VALUES (v_id, v_school, p_kind, p_recipient, p_subject, p_body);
    RETURN v_id;
END
$$;

-- The cleanup (every tick of the cron dispatch table): erases up to p_max copies idle for 7 days,
-- prunes the counts and salts older than a day, and returns the number erased (FR-010, FR-016).
CREATE FUNCTION app.demo_erase_expired(p_max integer) RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_copy uuid;
    v_erased integer := 0;
BEGIN
    FOR v_copy IN
        SELECT c.school_id FROM demo_copies c
         WHERE app.demo_last_use(c.school_id) < now() - interval '7 days'
         ORDER BY app.demo_last_use(c.school_id), c.school_id
         LIMIT greatest(p_max, 0)
    LOOP
        PERFORM app.demo_erase_copy(v_copy);
        v_erased := v_erased + 1;
    END LOOP;
    DELETE FROM demo_entry_counts WHERE hour < now() - interval '24 hours';
    DELETE FROM demo_salt WHERE day < current_date - 1;
    RETURN v_erased;
END
$$;

-- The template's personas for the entrance page: key, order, the person's name and the role. When a
-- visit is given, `has_copy` says whether its copy is still there (so the entrance can say "continue").
CREATE FUNCTION app.demo_personas(p_visit_hash bytea DEFAULT NULL)
    RETURNS TABLE (key text, sort smallint, name_ar text, name_latin text, role text, has_copy boolean)
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT dp.key, dp.sort, pn.name_ar, pn.name_latin, m.role::text,
               p_visit_hash IS NOT NULL
                   AND EXISTS (SELECT FROM demo_visits v WHERE v.token_hash = p_visit_hash)
          FROM demo_template t
          JOIN demo_personas dp ON dp.school_id = t.school_id
          JOIN memberships m ON m.school_id = dp.school_id AND m.id = dp.membership_id
          JOIN persons pn ON pn.school_id = m.school_id AND pn.id = m.person_id
         ORDER BY dp.sort
    $$;

-- The anonymous counts for the operator console, and the number of live copies. The console's own
-- context (an operator with no school) is required, as for app.operator_schools.
CREATE FUNCTION app.demo_counts(p_from date, p_to date)
    RETURNS TABLE (day date, created integer, erased integer, busy integer, limited integer, live_copies bigint)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_operator_console();
    RETURN QUERY
    SELECT d.day, d.created, d.erased, d.busy, d.limited, (SELECT count(*) FROM demo_copies)
      FROM demo_daily d
     WHERE d.day >= p_from AND d.day < p_to
     ORDER BY d.day;
END
$$;

-- The startup guard of a demo build (research R1): true only when every school of the database is the
-- demo template or a demo copy. A demo build refuses to start against a database that holds a real school.
CREATE FUNCTION app.demo_check_database() RETURNS boolean
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT NOT EXISTS (SELECT FROM schools s
                            WHERE NOT EXISTS (SELECT FROM demo_template t WHERE t.school_id = s.id)
                              AND NOT EXISTS (SELECT FROM demo_copies c WHERE c.school_id = s.id))
    $$;

-- ---------------------------------------------------------------------------------------------
-- Privileges: nothing is executable by PUBLIC; the application role gets exactly the calls it makes
-- ---------------------------------------------------------------------------------------------

DO $$
DECLARE
    f regprocedure;
BEGIN
    FOR f IN SELECT p.oid::regprocedure FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
              WHERE n.nspname = 'app' AND p.proname LIKE 'demo\_%'
    LOOP
        EXECUTE format('REVOKE EXECUTE ON FUNCTION %s FROM PUBLIC', f);
        EXECUTE format('REVOKE EXECUTE ON FUNCTION %s FROM manbitna_app', f);
    END LOOP;
END
$$;

GRANT EXECUTE ON FUNCTION
    app.demo_new_copy(bytea, bytea, date, integer, integer),
    app.demo_enter(bytea, text, bytea, public.client_kind, text),
    app.demo_start_over(bytea, bytea, date, integer),
    app.demo_store_message(text, text, text, text),
    app.demo_erase_expired(integer),
    app.demo_personas(bytea),
    app.demo_counts(date, date),
    app.demo_check_database()
    TO manbitna_app;
