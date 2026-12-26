-- 053: an operator opens a school with no approval and no time limit, until the operator or the
-- school ends it (constitution II, data-model.md). The tables, who may write them, and the two rules
-- no code path can get around: the audit trail names the operator, and no operator account enters a
-- school.

CREATE TABLE operator_accesses (
    id                      uuid PRIMARY KEY,
    school_id               uuid NOT NULL REFERENCES schools (id),
    operator_account_id     uuid NOT NULL REFERENCES accounts (id),
    -- The school's "Manbitna support" membership of this operator.
    membership_id           uuid NOT NULL,
    level                   text NOT NULL CHECK (level IN ('read', 'act')),
    -- Shown to the school.
    reason                  text NOT NULL CHECK (char_length(btrim(reason)) BETWEEN 3 AND 500),
    opened_at               timestamptz NOT NULL DEFAULT now(),
    ended_at                timestamptz,
    ended_by_membership_id  uuid,
    ended_by_account_id     uuid REFERENCES accounts (id),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, ended_by_membership_id) REFERENCES memberships (school_id, id),
    CONSTRAINT operator_accesses_ended CHECK (
        (ended_at IS NULL) = (ended_by_membership_id IS NULL AND ended_by_account_id IS NULL))
);
CREATE UNIQUE INDEX operator_accesses_one_open ON operator_accesses (school_id, operator_account_id)
    WHERE ended_at IS NULL;
CREATE INDEX operator_accesses_operator ON operator_accesses (operator_account_id);
SELECT app.enable_tenant_rls('operator_accesses');
-- Read only: every write goes through the functions of 0112.
GRANT SELECT ON operator_accesses TO manbitna_app;

-- 60 second, single-use tickets from the console to a school's address. Owner only.
CREATE TABLE operator_entry_tickets (
    token_hash     bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    school_id      uuid NOT NULL,
    access_id      uuid NOT NULL,
    membership_id  uuid NOT NULL,
    expires_at     timestamptz NOT NULL DEFAULT now() + interval '60 seconds',
    used_at        timestamptz,
    FOREIGN KEY (school_id, access_id) REFERENCES operator_accesses (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);
ALTER TABLE operator_entry_tickets ENABLE ROW LEVEL SECURITY;

-- What the school must be told, written by the transaction that does the thing (FR-003).
CREATE TABLE operator_access_notices (
    id             uuid PRIMARY KEY DEFAULT app.uuid_v7(),
    school_id      uuid NOT NULL REFERENCES schools (id),
    access_id      uuid NOT NULL,
    membership_id  uuid NOT NULL,
    kind           text NOT NULL CHECK (kind IN ('opened', 'ended', 'address_changed', 'permissions_changed')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    -- The person an operator changed (`address_changed`, `permissions_changed`), and the address to
    -- write to when it is the one they had before.
    subject_person_id uuid,
    old_address    citext,
    attempts       smallint NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    processed_at   timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, access_id) REFERENCES operator_accesses (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);
CREATE UNIQUE INDEX operator_access_notices_once ON operator_access_notices (access_id, membership_id, kind)
    WHERE kind IN ('opened', 'ended');
SELECT app.enable_tenant_rls('operator_access_notices');
-- The sender reads them and marks them done; only functions create them.
GRANT SELECT, UPDATE (attempts, processed_at) ON operator_access_notices TO manbitna_app;

-- A session bound to an access opens exactly its membership.
ALTER TABLE auth_sessions ADD COLUMN operator_access_id uuid REFERENCES operator_accesses (id);
ALTER TABLE auth_sessions DROP CONSTRAINT auth_sessions_mcp_scope;
ALTER TABLE auth_sessions ADD CONSTRAINT auth_sessions_scope CHECK (
    (client = 'mcp' AND scoped_membership_id IS NOT NULL AND operator_access_id IS NULL)
    OR (client <> 'mcp' AND (scoped_membership_id IS NOT NULL) = (operator_access_id IS NOT NULL)));
CREATE INDEX auth_sessions_operator_access ON auth_sessions (operator_access_id)
    WHERE operator_access_id IS NOT NULL;

ALTER TABLE memberships DROP CONSTRAINT memberships_active_has_account;
ALTER TABLE memberships ADD CONSTRAINT memberships_active_has_account
    CHECK (status <> 'active' OR account_id IS NOT NULL OR role = 'support');
ALTER TABLE memberships ADD CONSTRAINT memberships_support_has_no_account
    CHECK (role <> 'support' OR account_id IS NULL);

-- 001 FR-019: support never counts as the school's manager.
CREATE OR REPLACE FUNCTION app.guard_school_manager(p_school_id uuid) RETURNS void
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM public.schools WHERE id = p_school_id AND status = 'active') THEN
        RETURN;
    END IF;
    IF NOT EXISTS (
        SELECT FROM public.memberships m
        JOIN public.permission_grants g ON g.school_id = m.school_id AND g.membership_id = m.id
        WHERE m.school_id = p_school_id
          AND m.status = 'active'
          AND m.role <> 'support'
          AND g.permission = 'manage_roles'
          AND g.revoked_at IS NULL
          AND (g.ends_at IS NULL OR g.ends_at > now())
    ) THEN
        RAISE EXCEPTION 'school % would be left without an active membership holding manage_roles', p_school_id
            USING ERRCODE = '23514', CONSTRAINT = 'school_has_manager';
    END IF;
END
$$;

-- The access of the current transaction, on the context and on every audit event.
ALTER TABLE app.request_context
    ADD COLUMN operator_access_id uuid,
    ADD COLUMN operator_account_id uuid;
ALTER TABLE audit_events ADD COLUMN operator_access_id uuid;
-- The school's list of accesses reads who was acted as from here.
CREATE INDEX audit_events_operator_access ON audit_events (school_id, operator_access_id)
    WHERE operator_access_id IS NOT NULL;

-- 053 FR-017: under an access the actor is the operator, whatever the writer said. The membership
-- stays, so the trail reads "operator as member".
CREATE FUNCTION app.audit_operator() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_context app.request_context;
BEGIN
    SELECT * INTO v_context FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned();
    IF v_context.operator_access_id IS NOT NULL THEN
        NEW.operator_access_id := v_context.operator_access_id;
        NEW.actor_kind := 'operator';
        NEW.actor_account_id := v_context.operator_account_id;
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER audit_events_operator BEFORE INSERT ON audit_events
    FOR EACH ROW EXECUTE FUNCTION app.audit_operator();

-- 053 FR-010: under an access, no platform operator's account gets an address, a membership or a
-- permission in the school.
CREATE FUNCTION app.refuse_operator_account() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_refused boolean := false;
BEGIN
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NEW;
    END IF;
    IF NOT EXISTS (SELECT FROM app.request_context c
                    WHERE c.xid = pg_current_xact_id_if_assigned() AND c.operator_access_id IS NOT NULL) THEN
        RETURN NEW;
    END IF;
    IF TG_TABLE_NAME IN ('persons', 'invitations') THEN
        v_refused := EXISTS (SELECT FROM public.platform_operators o
                               JOIN public.accounts a ON a.id = o.account_id
                              WHERE a.email = NEW.email);
    ELSIF TG_TABLE_NAME = 'memberships' THEN
        v_refused := EXISTS (SELECT FROM public.platform_operators o WHERE o.account_id = NEW.account_id);
    ELSE
        v_refused := EXISTS (SELECT FROM public.memberships m
                               JOIN public.platform_operators o ON o.account_id = m.account_id
                              WHERE m.school_id = NEW.school_id AND m.id = NEW.membership_id);
    END IF;
    IF v_refused THEN
        RAISE EXCEPTION 'an operator account gets nothing in a school' USING ERRCODE = '42501';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER persons_no_operator BEFORE INSERT OR UPDATE OF email ON persons
    FOR EACH ROW EXECUTE FUNCTION app.refuse_operator_account();
CREATE TRIGGER invitations_no_operator BEFORE INSERT OR UPDATE OF email ON invitations
    FOR EACH ROW EXECUTE FUNCTION app.refuse_operator_account();
CREATE TRIGGER memberships_no_operator BEFORE INSERT ON memberships
    FOR EACH ROW EXECUTE FUNCTION app.refuse_operator_account();
CREATE TRIGGER permission_grants_no_operator BEFORE INSERT ON permission_grants
    FOR EACH ROW EXECUTE FUNCTION app.refuse_operator_account();

REVOKE ALL ON FUNCTION app.audit_operator(), app.refuse_operator_account() FROM PUBLIC;

-- "Manbitna support" does the office's work, so it designates a cover coordinator as a director does (FR-006).
CREATE OR REPLACE FUNCTION app.cover_coordinators_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'a cover coordinator designation is never deleted'
            USING ERRCODE = '42501', CONSTRAINT = 'cover_coordinators_no_delete';
    ELSIF TG_OP = 'INSERT' THEN
        IF NOT EXISTS (SELECT FROM public.memberships m
                        WHERE m.school_id = NEW.school_id AND m.id = NEW.membership_id
                          AND m.status = 'active' AND m.role NOT IN ('guardian', 'student')) THEN
            RAISE EXCEPTION 'the cover coordinator must be an active member of staff'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_coordinators_member_is_staff';
        END IF;
        IF NOT EXISTS (SELECT FROM public.memberships m
                        WHERE m.school_id = NEW.school_id AND m.id = NEW.designated_by
                          AND m.role IN ('director', 'administrator', 'support')) THEN
            RAISE EXCEPTION 'the cover coordinator is designated by the director or an administrator'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_coordinators_designated_by_office';
        END IF;
    ELSE
        IF OLD.ends_on IS NOT NULL
           OR NEW.membership_id IS DISTINCT FROM OLD.membership_id OR NEW.starts_on IS DISTINCT FROM OLD.starts_on
           OR NEW.designated_by IS DISTINCT FROM OLD.designated_by OR NEW.school_id IS DISTINCT FROM OLD.school_id
           OR NEW.id IS DISTINCT FROM OLD.id THEN
            RAISE EXCEPTION 'a designation only ends, and only once'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_coordinators_frozen';
        END IF;
    END IF;
    RETURN NEW;
END
$$;

-- A phone or browser registered while acting as a member would keep receiving their alerts (FR-016).
CREATE FUNCTION app.refuse_operator_device() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NEW;
    END IF;
    IF EXISTS (SELECT FROM app.request_context c
                WHERE c.xid = pg_current_xact_id_if_assigned() AND c.operator_access_id IS NOT NULL) THEN
        RAISE EXCEPTION 'no device is registered from an operator access' USING ERRCODE = '42501';
    END IF;
    RETURN NEW;
END
$$;
REVOKE ALL ON FUNCTION app.refuse_operator_device() FROM PUBLIC;
CREATE TRIGGER inbox_devices_operator BEFORE INSERT OR UPDATE ON inbox_devices
    FOR EACH ROW EXECUTE FUNCTION app.refuse_operator_device();
