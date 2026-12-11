-- Feature 006, family tuition (web and API milestone): the tuition ledger.
-- specs/006-family-tuition/data-model.md, research R1 to R8.
--
-- Money rows are insert-only: no UPDATE or DELETE grant on charges, instalments, adjustments,
-- payments or allocations. Balances and statuses are never stored; app.tuition_charge_balances and
-- app.tuition_payer_accounts derive them on a given school-local day. The multi-row writes run in
-- SECURITY INVOKER functions (row-level security applies) that lock the payer and check the ledger
-- rules. The audit row of each write is added by crates/db/src/tuition in the same transaction.
--
-- Errors: a refused write raises SQLSTATE 22023 with the problem code of
-- contracts/openapi.yaml as its message, P0002 'not_found' for an unknown or unreadable id, and
-- 42501 'forbidden' for a caller without the right role or grant.

CREATE TYPE charge_kind AS ENUM ('tuition', 'opening_balance', 'other');
CREATE TYPE charge_adjustment_kind AS ENUM ('discount', 'waiver', 'cancellation', 'correction');
CREATE TYPE payment_kind AS ENUM ('payment', 'reversal', 'refund');
CREATE TYPE payment_method AS ENUM ('cash', 'transfer');

-- The school-local date, for the policies and the reads (never current_date, the UTC day).
CREATE FUNCTION app.tuition_today() RETURNS date
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT (now() AT TIME ZONE s.timezone)::date FROM public.schools s WHERE s.id = (SELECT app.current_school_id())
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_today() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_today() TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- tuition_settings: one row per school (data-model.md tuition_settings).
CREATE TABLE tuition_settings (
    school_id       uuid PRIMARY KEY REFERENCES schools (id),
    approval_limit  bigint NOT NULL DEFAULT 0 CONSTRAINT tuition_settings_limit CHECK (approval_limit >= 0),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    updated_by      uuid,
    FOREIGN KEY (school_id, updated_by) REFERENCES memberships (school_id, id)
);
SELECT app.enable_tenant_rls('tuition_settings');
GRANT SELECT ON tuition_settings TO manbitna_app;
GRANT UPDATE (approval_limit, updated_at, updated_by) ON tuition_settings TO manbitna_app;
-- FR-004: the director or the finance officer sets the limit (founder decision 2026-12-10).
CREATE POLICY tuition_settings_director ON tuition_settings AS RESTRICTIVE FOR UPDATE TO manbitna_app
    USING ((SELECT app.current_actor_role()) IN ('director', 'finance_officer'))
    WITH CHECK ((SELECT app.current_actor_role()) IN ('director', 'finance_officer'));

CREATE FUNCTION app.schools_tuition_trigger() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.id) THEN
        RETURN NEW;
    END IF;
    INSERT INTO public.tuition_settings (school_id) VALUES (NEW.id) ON CONFLICT DO NOTHING;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.schools_tuition_trigger() FROM PUBLIC;
CREATE TRIGGER schools_tuition_insert AFTER INSERT ON schools
    FOR EACH ROW EXECUTE FUNCTION app.schools_tuition_trigger();
INSERT INTO tuition_settings (school_id) SELECT id FROM schools ON CONFLICT DO NOTHING;

-- ---------------------------------------------------------------------------------------------
-- fee_schedules (data-model.md fee_schedules).
CREATE TABLE fee_schedules (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    name          text NOT NULL CONSTRAINT fee_schedules_name CHECK (char_length(btrim(name)) BETWEEN 1 AND 80),
    amount        bigint NOT NULL CONSTRAINT fee_schedules_amount CHECK (amount > 0),
    due_day       smallint NOT NULL CONSTRAINT fee_schedules_due_day CHECK (due_day BETWEEN 1 AND 28),
    programme_id  uuid,
    group_id      uuid,
    archived_at   timestamptz,
    archived_by   uuid,
    created_by    uuid NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, programme_id) REFERENCES programmes (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, archived_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT fee_schedules_one_target CHECK ((programme_id IS NULL) <> (group_id IS NULL)),
    CONSTRAINT fee_schedules_archived CHECK ((archived_at IS NULL) = (archived_by IS NULL))
);

-- ---------------------------------------------------------------------------------------------
-- charges (data-model.md charges).
CREATE TABLE charges (
    id                 uuid PRIMARY KEY,
    school_id          uuid NOT NULL REFERENCES schools (id),
    student_id         uuid NOT NULL,
    payer_guardian_id  uuid NOT NULL,
    kind               charge_kind NOT NULL,
    description        text NOT NULL CONSTRAINT charges_description CHECK (char_length(btrim(description)) BETWEEN 1 AND 120),
    period_month       date CONSTRAINT charges_period_month CHECK (period_month IS NULL OR extract(day FROM period_month) = 1),
    amount             bigint NOT NULL CONSTRAINT charges_amount CHECK (amount > 0),
    fee_schedule_id    uuid,
    source_reference   text CONSTRAINT charges_source_reference CHECK (source_reference IS NULL OR btrim(source_reference) <> ''),
    created_by         uuid NOT NULL,
    created_at         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, payer_guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, fee_schedule_id) REFERENCES fee_schedules (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT charges_tuition_month CHECK (kind <> 'tuition' OR period_month IS NOT NULL),
    CONSTRAINT charges_opening_reference CHECK (kind <> 'opening_balance' OR source_reference IS NOT NULL),
    CONSTRAINT charges_generated_month CHECK (fee_schedule_id IS NULL OR period_month IS NOT NULL)
);
-- Generating a month twice is harmless (research R7). It also covers cancelled charges.
CREATE UNIQUE INDEX charges_generated_once ON charges (school_id, student_id, fee_schedule_id, period_month)
    WHERE fee_schedule_id IS NOT NULL;
CREATE INDEX charges_payer ON charges (school_id, payer_guardian_id);
CREATE INDEX charges_student ON charges (school_id, student_id);

-- charge_instalments (data-model.md charge_instalments).
CREATE TABLE charge_instalments (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    charge_id   uuid NOT NULL,
    seq         smallint NOT NULL CONSTRAINT charge_instalments_seq CHECK (seq >= 1),
    amount      bigint NOT NULL CONSTRAINT charge_instalments_amount CHECK (amount > 0),
    due_on      date NOT NULL,
    UNIQUE (school_id, id),
    UNIQUE (charge_id, seq),
    FOREIGN KEY (school_id, charge_id) REFERENCES charges (school_id, id)
);

-- charge_adjustments (data-model.md charge_adjustments).
CREATE TABLE charge_adjustments (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    charge_id      uuid NOT NULL,
    kind           charge_adjustment_kind NOT NULL,
    amount         bigint NOT NULL CONSTRAINT charge_adjustments_amount CHECK (amount <> 0),
    reason         text NOT NULL CONSTRAINT charge_adjustments_reason CHECK (char_length(btrim(reason)) >= 3),
    approved_by    uuid NOT NULL,
    approver_role  role NOT NULL CONSTRAINT charge_adjustments_approver CHECK (approver_role IN ('director', 'finance_officer', 'administrator')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, charge_id) REFERENCES charges (school_id, id),
    FOREIGN KEY (school_id, approved_by) REFERENCES memberships (school_id, id),
    CONSTRAINT charge_adjustments_sign CHECK (kind = 'correction' OR amount < 0)
);
CREATE INDEX charge_adjustments_charge ON charge_adjustments (charge_id);

-- payments (data-model.md payments).
CREATE TABLE payments (
    id                 uuid PRIMARY KEY,
    school_id          uuid NOT NULL REFERENCES schools (id),
    payer_guardian_id  uuid NOT NULL,
    kind               payment_kind NOT NULL,
    received_on        date NOT NULL,
    method             payment_method NOT NULL,
    reference          text CONSTRAINT payments_reference CHECK (reference IS NULL OR char_length(btrim(reference)) BETWEEN 1 AND 80),
    amount             bigint NOT NULL CONSTRAINT payments_amount CHECK (amount > 0),
    reverses_id        uuid UNIQUE,
    replaces_id        uuid,
    reason             text CONSTRAINT payments_reason CHECK (reason IS NULL OR char_length(btrim(reason)) >= 3),
    created_by         uuid NOT NULL,
    created_at         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, payer_guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, reverses_id) REFERENCES payments (school_id, id),
    FOREIGN KEY (school_id, replaces_id) REFERENCES payments (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT payments_reversal CHECK ((kind = 'reversal') = (reverses_id IS NOT NULL)),
    CONSTRAINT payments_reason_required CHECK (kind = 'payment' OR reason IS NOT NULL),
    CONSTRAINT payments_replaces CHECK (replaces_id IS NULL OR kind = 'payment')
);
CREATE INDEX payments_payer ON payments (school_id, payer_guardian_id);
CREATE INDEX payments_received ON payments (school_id, received_on);

-- payment_allocations (data-model.md payment_allocations).
CREATE TABLE payment_allocations (
    id                      uuid PRIMARY KEY,
    school_id               uuid NOT NULL REFERENCES schools (id),
    payment_id              uuid NOT NULL,
    charge_id               uuid NOT NULL,
    amount                  bigint NOT NULL CONSTRAINT payment_allocations_amount CHECK (amount <> 0),
    reverses_allocation_id  uuid UNIQUE,
    created_by              uuid NOT NULL,
    created_at              timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, payment_id) REFERENCES payments (school_id, id),
    FOREIGN KEY (school_id, charge_id) REFERENCES charges (school_id, id),
    FOREIGN KEY (school_id, reverses_allocation_id) REFERENCES payment_allocations (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT payment_allocations_sign CHECK ((amount < 0) = (reverses_allocation_id IS NOT NULL))
);
CREATE INDEX payment_allocations_payment ON payment_allocations (payment_id);
CREATE INDEX payment_allocations_charge ON payment_allocations (charge_id);

-- ---------------------------------------------------------------------------------------------
-- Row-level security (research R8). Tenant isolation first, then restrictive policies: finance with
-- the `tuition` grant; a guardian through the payer or a `can_see_charges` link today; nobody else.
SELECT app.enable_tenant_rls('fee_schedules');
SELECT app.enable_tenant_rls('charges');
SELECT app.enable_tenant_rls('charge_instalments');
SELECT app.enable_tenant_rls('charge_adjustments');
SELECT app.enable_tenant_rls('payments');
SELECT app.enable_tenant_rls('payment_allocations');

GRANT SELECT, INSERT ON fee_schedules, charges, charge_instalments, charge_adjustments, payments,
    payment_allocations TO manbitna_app;
GRANT UPDATE (archived_at, archived_by) ON fee_schedules TO manbitna_app;

DO $$
DECLARE
    v_finance constant text :=
        '((SELECT app.current_actor_role()) IN (''director'', ''administrator'', ''finance_officer'') '
        'AND ''tuition'' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])))';
    v_guardian constant text := '(SELECT app.current_actor_role()) = ''guardian''';
    v_own_payer constant text :=
        'EXISTS (SELECT FROM public.guardians g WHERE g.id = %s AND g.person_id = (SELECT app.current_person_id()))';
    t text;
BEGIN
    -- Writes: finance only, on every table.
    FOREACH t IN ARRAY ARRAY['fee_schedules', 'charges', 'charge_instalments', 'charge_adjustments', 'payments',
                             'payment_allocations'] LOOP
        EXECUTE format('CREATE POLICY tuition_write ON %I AS RESTRICTIVE FOR INSERT TO manbitna_app WITH CHECK (%s)',
                       t, v_finance);
    END LOOP;
    EXECUTE format('CREATE POLICY tuition_archive ON fee_schedules AS RESTRICTIVE FOR UPDATE TO manbitna_app '
                   'USING (%1$s) WITH CHECK (%1$s)', v_finance);

    -- Reads. Fee schedules: finance only.
    EXECUTE format('CREATE POLICY tuition_read ON fee_schedules AS RESTRICTIVE FOR SELECT TO manbitna_app USING (%s)',
                   v_finance);
    -- Charges: finance, the billed payer, or a guardian with a can_see_charges or is_payer link to the
    -- student today (a co-payer reads the child's charges; founder decision 2026-12-10).
    EXECUTE format(
        'CREATE POLICY tuition_read ON charges AS RESTRICTIVE FOR SELECT TO manbitna_app USING (%s OR (%s AND (%s OR '
        'EXISTS (SELECT FROM public.guardian_links l JOIN public.guardians g ON g.id = l.guardian_id '
                 'WHERE l.student_id = charges.student_id AND (l.can_see_charges OR l.is_payer) '
                   'AND g.person_id = (SELECT app.current_person_id()) '
                   'AND l.starts_on <= (SELECT app.tuition_today()) '
                   'AND (l.ends_on IS NULL OR (SELECT app.tuition_today()) < l.ends_on)))))',
        v_finance, v_guardian, format(v_own_payer, 'charges.payer_guardian_id'));
    -- What hangs off a charge is readable by whoever reads the charge (its policy applies in the subquery).
    FOREACH t IN ARRAY ARRAY['charge_instalments', 'charge_adjustments', 'payment_allocations'] LOOP
        EXECUTE format('CREATE POLICY tuition_read ON %1$I AS RESTRICTIVE FOR SELECT TO manbitna_app USING '
                       '(EXISTS (SELECT FROM public.charges c WHERE c.id = %1$I.charge_id))', t);
    END LOOP;
    -- Payments: finance or the payer only (never a guardian who may only see one child's charges).
    EXECUTE format('CREATE POLICY tuition_read ON payments AS RESTRICTIVE FOR SELECT TO manbitna_app USING (%s OR (%s AND %s))',
                   v_finance, v_guardian, format(v_own_payer, 'payments.payer_guardian_id'));
END
$$;

-- ---------------------------------------------------------------------------------------------
-- Internal checks shared by the functions (not callable by the application).
CREATE FUNCTION app.tuition_require_finance() RETURNS void
    LANGUAGE plpgsql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF (SELECT app.current_actor_role()) IS NULL
       OR (SELECT app.current_actor_role()) NOT IN ('director', 'administrator', 'finance_officer')
       OR NOT ('tuition' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[]))) THEN
        RAISE EXCEPTION 'forbidden' USING ERRCODE = '42501';
    END IF;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_require_finance() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_require_finance() TO manbitna_app;

CREATE FUNCTION app.tuition_lock_payer(p_payer uuid) RETURNS void
    LANGUAGE sql
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT pg_advisory_xact_lock(hashtextextended('tuition:' || p_payer::text, 0)) $$;
REVOKE EXECUTE ON FUNCTION app.tuition_lock_payer(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_lock_payer(uuid) TO manbitna_app;

-- One charge's allocations and adjustments, serialised (two payers of one child may reach it at once).
CREATE FUNCTION app.tuition_lock_charge(p_charge uuid) RETURNS void
    LANGUAGE sql
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT pg_advisory_xact_lock(hashtextextended('tuition-charge:' || p_charge::text, 0)) $$;
REVOKE EXECUTE ON FUNCTION app.tuition_lock_charge(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_lock_charge(uuid) TO manbitna_app;

-- Whether the guardian holds an is_payer link, current today, to the charge's student.
CREATE FUNCTION app.tuition_is_copayer(p_guardian uuid, p_charge uuid) RETURNS boolean
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT EXISTS (
        SELECT FROM public.guardian_links l JOIN public.charges c ON c.student_id = l.student_id
         WHERE c.id = p_charge AND l.guardian_id = p_guardian AND l.is_payer
           AND l.starts_on <= app.tuition_today() AND (l.ends_on IS NULL OR app.tuition_today() < l.ends_on))
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_is_copayer(uuid, uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_is_copayer(uuid, uuid) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Dated reads (research R1, R5). SECURITY INVOKER: each caller sees what its policies allow.
CREATE FUNCTION app.tuition_charge_balances(p_on date)
    RETURNS TABLE (charge_id uuid, student_id uuid, payer_guardian_id uuid, kind charge_kind, description text,
                   period_month date, fee_schedule_id uuid, amount bigint, adjusted_amount bigint, paid_amount bigint,
                   outstanding bigint, overdue_amount bigint, next_due_on date, status text)
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    WITH adj AS (
        SELECT a.charge_id, sum(a.amount)::bigint AS total FROM public.charge_adjustments a GROUP BY a.charge_id
    ), paid AS (
        SELECT p.charge_id, sum(p.amount)::bigint AS total FROM public.payment_allocations p GROUP BY p.charge_id
    ), base AS (
        SELECT c.*, coalesce(adj.total, 0) AS adj_total, coalesce(paid.total, 0) AS paid_total
          FROM public.charges c
          LEFT JOIN adj ON adj.charge_id = c.id
          LEFT JOIN paid ON paid.charge_id = c.id
    ), inst AS (
        -- Cumulative amounts in due order: payments and reductions fill the earliest instalments first.
        SELECT i.charge_id, i.due_on,
               sum(i.amount) OVER (PARTITION BY i.charge_id ORDER BY i.due_on, i.seq)::bigint AS cum
          FROM public.charge_instalments i
    ), cover AS (
        SELECT b.id,
               b.amount + b.adj_total AS adjusted,
               b.paid_total + greatest(-b.adj_total, 0) AS covered,
               coalesce((SELECT max(x.cum) FROM inst x WHERE x.charge_id = b.id AND x.due_on < p_on), 0) AS due_before,
               (SELECT min(x.due_on) FROM inst x
                 WHERE x.charge_id = b.id AND x.cum > b.paid_total + greatest(-b.adj_total, 0)) AS next_due
          FROM base b
    )
    SELECT b.id, b.student_id, b.payer_guardian_id, b.kind, b.description, b.period_month, b.fee_schedule_id,
           b.amount, c.adjusted, b.paid_total, c.adjusted - b.paid_total,
           greatest(0, least(
               -- A net increase (a correction upwards) is due with the last instalment.
               c.due_before + CASE WHEN c.due_before = b.amount THEN greatest(b.adj_total, 0) ELSE 0 END - c.covered,
               c.adjusted - b.paid_total))::bigint,
           CASE WHEN c.adjusted - b.paid_total > 0 THEN coalesce(c.next_due, (SELECT max(x.due_on) FROM inst x WHERE x.charge_id = b.id)) END,
           CASE
               WHEN c.adjusted = 0 AND b.paid_total = 0 THEN 'waived'
               WHEN c.adjusted - b.paid_total <= 0 THEN 'paid'
               WHEN c.due_before + CASE WHEN c.due_before = b.amount THEN greatest(b.adj_total, 0) ELSE 0 END > c.covered THEN 'overdue'
               ELSE 'due'
           END
      FROM base b
      JOIN cover c ON c.id = b.id
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_charge_balances(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_charge_balances(date) TO manbitna_app;

CREATE FUNCTION app.tuition_payer_accounts(p_on date)
    RETURNS TABLE (payer_guardian_id uuid, charged bigint, paid bigint, outstanding bigint, overdue bigint, credit bigint)
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    WITH bal AS (
        SELECT b.payer_guardian_id, sum(b.adjusted_amount)::bigint AS charged, sum(b.paid_amount)::bigint AS paid,
               sum(b.outstanding)::bigint AS outstanding, sum(b.overdue_amount)::bigint AS overdue
          FROM app.tuition_charge_balances(p_on) b GROUP BY b.payer_guardian_id
    ), money AS (
        -- Received minus refunded, each net of its reversals.
        SELECT p.payer_guardian_id,
               sum(CASE p.kind WHEN 'payment' THEN p.amount WHEN 'refund' THEN -p.amount
                               ELSE CASE (SELECT o.kind FROM public.payments o WHERE o.id = p.reverses_id)
                                        WHEN 'payment' THEN -p.amount ELSE p.amount END END)::bigint AS net
          FROM public.payments p GROUP BY p.payer_guardian_id
    ), applied AS (
        SELECT p.payer_guardian_id, sum(a.amount)::bigint AS total
          FROM public.payment_allocations a JOIN public.payments p ON p.id = a.payment_id
         GROUP BY p.payer_guardian_id
    )
    SELECT coalesce(bal.payer_guardian_id, money.payer_guardian_id),
           coalesce(bal.charged, 0), coalesce(bal.paid, 0), coalesce(bal.outstanding, 0), coalesce(bal.overdue, 0),
           coalesce(money.net, 0) - coalesce(applied.total, 0)
      FROM bal
      FULL JOIN money ON money.payer_guardian_id = bal.payer_guardian_id
      LEFT JOIN applied ON applied.payer_guardian_id = coalesce(bal.payer_guardian_id, money.payer_guardian_id)
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_payer_accounts(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_payer_accounts(date) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Generation (research R6, R7). The preview writes nothing; every row carries the same hash, which
-- the post compares so that finance posts exactly what they saw.
CREATE FUNCTION app.tuition_preview_charges(p_schedule uuid, p_month date)
    RETURNS TABLE (student_id uuid, student_name text, payer_guardian_id uuid, payer_name text, amount bigint,
                   due_on date, state text, hash text)
    LANGUAGE plpgsql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_s public.fee_schedules;
    v_month date := date_trunc('month', p_month)::date;
BEGIN
    PERFORM app.tuition_require_finance();
    SELECT * INTO v_s FROM public.fee_schedules f WHERE f.id = p_schedule AND f.archived_at IS NULL;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    RETURN QUERY
    WITH pupils AS (
        SELECT DISTINCT e.student_id
          FROM public.group_enrolments e
          JOIN public.groups g ON g.id = e.group_id
         WHERE e.starts_on <= v_month AND (e.ends_on IS NULL OR v_month < e.ends_on)
           AND (g.id = v_s.group_id OR g.programme_id = v_s.programme_id)
    ), rows AS (
        SELECT p.student_id,
               coalesce(sp.name_ar, sp.name_latin, '') AS student_name,
               payer.guardian_id AS payer_id,
               coalesce(gp.name_ar, gp.name_latin) AS payer_name,
               v_s.amount AS amount,
               make_date(extract(year FROM v_month)::int, extract(month FROM v_month)::int, v_s.due_day) AS due_on,
               CASE
                   WHEN EXISTS (SELECT FROM public.charges c WHERE c.student_id = p.student_id
                                   AND c.fee_schedule_id = v_s.id AND c.period_month = v_month) THEN 'already_charged'
                   WHEN payer.guardian_id IS NULL THEN 'no_payer'
                   ELSE 'new'
               END AS state
          FROM pupils p
          JOIN public.students st ON st.id = p.student_id
          JOIN public.persons sp ON sp.id = st.person_id
          LEFT JOIN LATERAL (
              SELECT l.guardian_id FROM public.guardian_links l
               WHERE l.student_id = p.student_id AND l.is_payer
                 AND l.starts_on <= v_month AND (l.ends_on IS NULL OR v_month < l.ends_on)
               ORDER BY l.priority, l.starts_on DESC
               LIMIT 1) payer ON true
          LEFT JOIN public.guardians gd ON gd.id = payer.guardian_id
          LEFT JOIN public.persons gp ON gp.id = gd.person_id
    )
    SELECT r.student_id, r.student_name, r.payer_id, r.payer_name, r.amount, r.due_on, r.state,
           md5(string_agg(concat_ws('|', r.student_id, r.payer_id, r.amount, r.due_on, r.state), ';')
                   OVER (ORDER BY r.student_id ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING))
      FROM rows r
     ORDER BY r.student_name, r.student_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_preview_charges(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_preview_charges(uuid, date) TO manbitna_app;

CREATE FUNCTION app.tuition_post_charges(p_schedule uuid, p_month date, p_hash text) RETURNS integer
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_month date := date_trunc('month', p_month)::date;
    v_name text;
    v_hash text;
    v_count integer := 0;
    v_charge uuid;
    r record;
BEGIN
    PERFORM app.tuition_require_finance();
    SELECT coalesce(max(t.hash), '') INTO v_hash FROM app.tuition_preview_charges(p_schedule, v_month) t;
    IF v_hash <> coalesce(p_hash, '') THEN
        RAISE EXCEPTION 'preview_changed' USING ERRCODE = '22023';
    END IF;
    SELECT f.name INTO v_name FROM public.fee_schedules f WHERE f.id = p_schedule;
    FOR r IN SELECT * FROM app.tuition_preview_charges(p_schedule, v_month) t WHERE t.state = 'new' ORDER BY t.student_id LOOP
        v_charge := app.uuid_v7();
        INSERT INTO public.charges (id, school_id, student_id, payer_guardian_id, kind, description, period_month,
                                    amount, fee_schedule_id, created_by)
        VALUES (v_charge, app.current_school_id(), r.student_id, r.payer_guardian_id, 'tuition', v_name, v_month,
                r.amount, p_schedule, app.current_membership_id())
        ON CONFLICT DO NOTHING;
        IF FOUND THEN
            INSERT INTO public.charge_instalments (id, school_id, charge_id, seq, amount, due_on)
            VALUES (app.uuid_v7(), app.current_school_id(), v_charge, 1, r.amount, r.due_on);
            v_count := v_count + 1;
        END IF;
    END LOOP;
    RETURN v_count;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_post_charges(uuid, date, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_post_charges(uuid, date, text) TO manbitna_app;

-- One charge or opening balance, with optional instalments that add up to its amount (FR-001, FR-002, FR-005).
-- p: {studentId, payerId, kind, description, periodMonth?, amount, dueOn?, instalments?: [{amount, dueOn}],
-- sourceReference?}. Returns the charge id.
CREATE FUNCTION app.tuition_add_charge(p jsonb) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_id uuid := app.uuid_v7();
    v_student uuid := (p->>'studentId')::uuid;
    v_payer uuid := (p->>'payerId')::uuid;
    v_amount bigint := (p->>'amount')::bigint;
    v_inst jsonb := coalesce(p->'instalments', '[]'::jsonb);
    v_sum bigint;
    v_month date := date_trunc('month', (p->>'periodMonth')::date)::date;
BEGIN
    PERFORM app.tuition_require_finance();
    IF v_amount IS NULL OR v_amount <= 0 THEN
        RAISE EXCEPTION 'amount_invalid' USING ERRCODE = '22023';
    END IF;
    -- The payer is a guardian of this student (any period: an opening balance may name a former payer).
    IF NOT EXISTS (SELECT FROM public.guardian_links l WHERE l.student_id = v_student AND l.guardian_id = v_payer) THEN
        RAISE EXCEPTION 'no_payer' USING ERRCODE = '22023';
    END IF;
    PERFORM app.tuition_lock_payer(v_payer);
    IF jsonb_array_length(v_inst) = 0 THEN
        IF p->>'dueOn' IS NULL THEN
            RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
        END IF;
        v_inst := jsonb_build_array(jsonb_build_object('amount', v_amount, 'dueOn', p->>'dueOn'));
    END IF;
    SELECT sum((e->>'amount')::bigint) INTO v_sum FROM jsonb_array_elements(v_inst) e;
    IF v_sum IS DISTINCT FROM v_amount
       OR EXISTS (SELECT FROM jsonb_array_elements(v_inst) e WHERE (e->>'amount')::bigint <= 0 OR e->>'dueOn' IS NULL) THEN
        RAISE EXCEPTION 'instalments_mismatch' USING ERRCODE = '22023';
    END IF;
    INSERT INTO public.charges (id, school_id, student_id, payer_guardian_id, kind, description, period_month, amount,
                                source_reference, created_by)
    VALUES (v_id, app.current_school_id(), v_student, v_payer, (p->>'kind')::public.charge_kind, btrim(p->>'description'),
            v_month, v_amount, nullif(btrim(p->>'sourceReference'), ''), app.current_membership_id());
    INSERT INTO public.charge_instalments (id, school_id, charge_id, seq, amount, due_on)
    SELECT app.uuid_v7(), app.current_school_id(), v_id, e.n::smallint, (e.v->>'amount')::bigint, (e.v->>'dueOn')::date
      FROM jsonb_array_elements(v_inst) WITH ORDINALITY AS e(v, n);
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_add_charge(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_add_charge(jsonb) TO manbitna_app;

-- An adjustment (FR-004, research R4). p_amount is signed as it changes the charge.
CREATE FUNCTION app.tuition_adjust_charge(p_charge uuid, p_kind text, p_amount bigint, p_reason text) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_id uuid := app.uuid_v7();
    v_role text := (SELECT app.current_actor_role());
    v_payer uuid;
    v_limit bigint;
    v_b record;
BEGIN
    -- Director, finance officer or administrator with `tuition` (FR-004, founder decision 2026-12-10).
    PERFORM app.tuition_require_finance();
    SELECT c.payer_guardian_id INTO v_payer FROM public.charges c WHERE c.id = p_charge;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    IF p_amount IS NULL OR p_amount = 0 OR (p_kind <> 'correction' AND p_amount > 0) THEN
        RAISE EXCEPTION 'amount_invalid' USING ERRCODE = '22023';
    END IF;
    IF p_reason IS NULL OR char_length(btrim(p_reason)) < 3 THEN
        RAISE EXCEPTION 'reason_required' USING ERRCODE = '22023';
    END IF;
    PERFORM app.tuition_lock_payer(v_payer);
    PERFORM app.tuition_lock_charge(p_charge);
    SELECT s.approval_limit INTO v_limit FROM public.tuition_settings s WHERE s.school_id = app.current_school_id();
    IF abs(p_amount) > coalesce(v_limit, 0) AND v_role <> 'director' THEN
        RAISE EXCEPTION 'above_approval_limit' USING ERRCODE = '22023';
    END IF;
    SELECT b.adjusted_amount, b.paid_amount INTO v_b
      FROM app.tuition_charge_balances(app.tuition_today()) b WHERE b.charge_id = p_charge;
    IF v_b.adjusted_amount + p_amount < v_b.paid_amount OR v_b.adjusted_amount + p_amount < 0 THEN
        RAISE EXCEPTION 'adjustment_below_paid' USING ERRCODE = '22023';
    END IF;
    INSERT INTO public.charge_adjustments (id, school_id, charge_id, kind, amount, reason, approved_by, approver_role)
    VALUES (v_id, app.current_school_id(), p_charge, p_kind::public.charge_adjustment_kind, p_amount, btrim(p_reason),
            app.current_membership_id(), v_role::public.role);
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_adjust_charge(uuid, text, bigint, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_adjust_charge(uuid, text, bigint, text) TO manbitna_app;

-- Allocates part of a payment to the payer's charges (FR-007). Called under the payer's lock.
CREATE FUNCTION app.tuition_allocate(p_payment uuid, p_allocations jsonb) RETURNS void
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_p public.payments;
    v_left bigint;
    v_open bigint;
    v_charge_payer uuid;
    a record;
BEGIN
    PERFORM app.tuition_require_finance();
    SELECT * INTO v_p FROM public.payments p WHERE p.id = p_payment;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    PERFORM app.tuition_lock_payer(v_p.payer_guardian_id);
    IF v_p.kind <> 'payment' THEN
        RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
    END IF;
    IF EXISTS (SELECT FROM public.payments r WHERE r.reverses_id = v_p.id) THEN
        RAISE EXCEPTION 'already_reversed' USING ERRCODE = '22023';
    END IF;
    SELECT v_p.amount - coalesce(sum(x.amount), 0) INTO v_left FROM public.payment_allocations x WHERE x.payment_id = v_p.id;
    -- Charges in id order, each under its own lock: a co-payer's payment and the billed payer's may
    -- reach the same charge at once, under different payer locks.
    FOR a IN SELECT (e->>'chargeId')::uuid AS charge_id, (e->>'amount')::bigint AS amount
               FROM jsonb_array_elements(coalesce(p_allocations, '[]'::jsonb)) e ORDER BY 1 LOOP
        IF a.amount IS NULL OR a.amount <= 0 THEN
            RAISE EXCEPTION 'amount_invalid' USING ERRCODE = '22023';
        END IF;
        SELECT c.payer_guardian_id INTO v_charge_payer FROM public.charges c WHERE c.id = a.charge_id;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
        END IF;
        -- The billed payer, or a current payer of the charge's student (founder decision 2026-12-10).
        IF v_charge_payer <> v_p.payer_guardian_id AND NOT app.tuition_is_copayer(v_p.payer_guardian_id, a.charge_id) THEN
            RAISE EXCEPTION 'allocation_wrong_payer' USING ERRCODE = '22023';
        END IF;
        PERFORM app.tuition_lock_charge(a.charge_id);
        IF a.amount > v_left THEN
            RAISE EXCEPTION 'allocation_exceeds_payment' USING ERRCODE = '22023';
        END IF;
        SELECT b.outstanding INTO v_open FROM app.tuition_charge_balances(app.tuition_today()) b WHERE b.charge_id = a.charge_id;
        IF a.amount > v_open THEN
            RAISE EXCEPTION 'allocation_exceeds_outstanding' USING ERRCODE = '22023';
        END IF;
        INSERT INTO public.payment_allocations (id, school_id, payment_id, charge_id, amount, created_by)
        VALUES (app.uuid_v7(), app.current_school_id(), v_p.id, a.charge_id, a.amount, app.current_membership_id());
        v_left := v_left - a.amount;
    END LOOP;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_allocate(uuid, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_allocate(uuid, jsonb) TO manbitna_app;

-- A payment with its allocations; the rest is unapplied credit (FR-006, FR-007). p: {payerId, receivedOn,
-- method, reference?, amount, allocations?: [{chargeId, amount}], replacesId?}. Returns the payment id.
CREATE FUNCTION app.tuition_record_payment(p jsonb) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_id uuid := app.uuid_v7();
    v_payer uuid := (p->>'payerId')::uuid;
    v_amount bigint := (p->>'amount')::bigint;
    v_replaces uuid := (p->>'replacesId')::uuid;
BEGIN
    PERFORM app.tuition_require_finance();
    IF v_amount IS NULL OR v_amount <= 0 THEN
        RAISE EXCEPTION 'amount_invalid' USING ERRCODE = '22023';
    END IF;
    IF NOT EXISTS (SELECT FROM public.guardians g WHERE g.id = v_payer) THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    PERFORM app.tuition_lock_payer(v_payer);
    -- A replacement corrects a reversed payment of the same payer, once (US3).
    IF v_replaces IS NOT NULL AND NOT EXISTS (
            SELECT FROM public.payments o
             WHERE o.id = v_replaces AND o.kind = 'payment' AND o.payer_guardian_id = v_payer
               AND EXISTS (SELECT FROM public.payments r WHERE r.reverses_id = o.id)
               AND NOT EXISTS (SELECT FROM public.payments x WHERE x.replaces_id = o.id)) THEN
        RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
    END IF;
    INSERT INTO public.payments (id, school_id, payer_guardian_id, kind, received_on, method, reference, amount,
                                 replaces_id, created_by)
    VALUES (v_id, app.current_school_id(), v_payer, 'payment', (p->>'receivedOn')::date,
            (p->>'method')::public.payment_method, nullif(btrim(p->>'reference'), ''), v_amount, v_replaces,
            app.current_membership_id());
    PERFORM app.tuition_allocate(v_id, p->'allocations');
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_record_payment(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_record_payment(jsonb) TO manbitna_app;

-- Reverses a payment or a refund, with a reason (FR-010, research R3). The payment's allocations get
-- compensating rows, so the charges they paid are open again. Returns the reversal's id.
CREATE FUNCTION app.tuition_reverse_payment(p_payment uuid, p_reason text) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_id uuid := app.uuid_v7();
    v_p public.payments;
BEGIN
    PERFORM app.tuition_require_finance();
    SELECT * INTO v_p FROM public.payments p WHERE p.id = p_payment;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    IF p_reason IS NULL OR char_length(btrim(p_reason)) < 3 THEN
        RAISE EXCEPTION 'reason_required' USING ERRCODE = '22023';
    END IF;
    PERFORM app.tuition_lock_payer(v_p.payer_guardian_id);
    IF v_p.kind = 'reversal' OR EXISTS (SELECT FROM public.payments r WHERE r.reverses_id = v_p.id) THEN
        RAISE EXCEPTION 'already_reversed' USING ERRCODE = '22023';
    END IF;
    INSERT INTO public.payments (id, school_id, payer_guardian_id, kind, received_on, method, reference, amount,
                                 reverses_id, reason, created_by)
    VALUES (v_id, app.current_school_id(), v_p.payer_guardian_id, 'reversal', app.tuition_today(), v_p.method,
            v_p.reference, v_p.amount, v_p.id, btrim(p_reason), app.current_membership_id());
    INSERT INTO public.payment_allocations (id, school_id, payment_id, charge_id, amount, reverses_allocation_id, created_by)
    SELECT app.uuid_v7(), app.current_school_id(), a.payment_id, a.charge_id, -a.amount, a.id, app.current_membership_id()
      FROM public.payment_allocations a
     WHERE a.payment_id = v_p.id AND a.amount > 0
       AND NOT EXISTS (SELECT FROM public.payment_allocations x WHERE x.reverses_allocation_id = a.id);
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_reverse_payment(uuid, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_reverse_payment(uuid, text) TO manbitna_app;

-- Pays money back out of the payer's unapplied credit, with a reason (FR-010). Returns the refund's id.
CREATE FUNCTION app.tuition_refund(p_payer uuid, p_amount bigint, p_method text, p_reason text, p_on date) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_id uuid := app.uuid_v7();
    v_credit bigint;
BEGIN
    PERFORM app.tuition_require_finance();
    IF p_amount IS NULL OR p_amount <= 0 THEN
        RAISE EXCEPTION 'amount_invalid' USING ERRCODE = '22023';
    END IF;
    IF p_reason IS NULL OR char_length(btrim(p_reason)) < 3 THEN
        RAISE EXCEPTION 'reason_required' USING ERRCODE = '22023';
    END IF;
    IF NOT EXISTS (SELECT FROM public.guardians g WHERE g.id = p_payer) THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    PERFORM app.tuition_lock_payer(p_payer);
    SELECT a.credit INTO v_credit FROM app.tuition_payer_accounts(p_on) a WHERE a.payer_guardian_id = p_payer;
    IF p_amount > coalesce(v_credit, 0) THEN
        RAISE EXCEPTION 'refund_exceeds_credit' USING ERRCODE = '22023';
    END IF;
    INSERT INTO public.payments (id, school_id, payer_guardian_id, kind, received_on, method, amount, reason, created_by)
    VALUES (v_id, app.current_school_id(), p_payer, 'refund', p_on, p_method::public.payment_method, p_amount,
            btrim(p_reason), app.current_membership_id());
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_refund(uuid, bigint, text, text, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_refund(uuid, bigint, text, text, date) TO manbitna_app;
