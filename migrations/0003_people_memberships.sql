-- 0003: persons, accounts and memberships (feature 001 T019; data-model.md Person, Account,
-- Membership).

CREATE TABLE persons (
    id           uuid PRIMARY KEY,
    school_id    uuid NOT NULL REFERENCES schools (id),
    name_ar      text CHECK (name_ar IS NULL OR btrim(name_ar) <> ''),
    name_latin   text CHECK (name_latin IS NULL OR btrim(name_latin) <> ''),
    -- arabic::normalise(name_ar) || ' ' || lower(name_latin). The normalisation lives in Rust
    -- (crates/arabic), so the database cannot generate it: crates/db computes it on every write
    -- (persons.rs). Stored exactly as entered in name_ar / name_latin; this column is for search only.
    name_search  text NOT NULL,
    email        citext,
    archived_at  timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, email),
    CONSTRAINT persons_named CHECK (name_ar IS NOT NULL OR name_latin IS NOT NULL)
);
CREATE INDEX persons_name_search_trgm ON persons USING gin (name_search gin_trgm_ops);

SELECT app.enable_tenant_rls('persons');
GRANT SELECT, INSERT ON persons TO manbitna_app;
GRANT UPDATE (name_ar, name_latin, name_search, email, archived_at) ON persons TO manbitna_app;

-- The sign-in identity of a human across schools. Global: no grants to manbitna_app, reached only
-- through the SECURITY DEFINER functions of 0007. RLS is on with no policy, as a second wall.
CREATE TABLE accounts (
    id                  uuid PRIMARY KEY,
    email               citext NOT NULL UNIQUE,
    preferred_language  text CHECK (preferred_language IS NULL OR preferred_language IN ('ar', 'fr', 'en')),
    appearance          text NOT NULL DEFAULT 'system' CHECK (appearance IN ('system', 'light', 'dark')),
    created_at          timestamptz NOT NULL DEFAULT now(),
    disabled_at         timestamptz
);
ALTER TABLE accounts ENABLE ROW LEVEL SECURITY;

CREATE TABLE memberships (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    person_id     uuid NOT NULL,
    account_id    uuid REFERENCES accounts (id),
    role          role NOT NULL,
    status        membership_status NOT NULL DEFAULT 'invited',
    starts_on     date NOT NULL,
    -- Half-open [starts_on, ends_on): the first day without the role.
    ends_on       date,
    ended_reason  text,
    -- The membership that created this one. NULL for the first director of a school, who is
    -- provisioned by the platform (the audit trail names that actor).
    created_by    uuid,
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT memberships_range CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CONSTRAINT memberships_ended CHECK (status <> 'ended'
        OR (ends_on IS NOT NULL AND ended_reason IS NOT NULL AND btrim(ended_reason) <> '')),
    CONSTRAINT memberships_active_has_account CHECK (status <> 'active' OR account_id IS NOT NULL)
);
-- At most one non-ended membership per (school, person, role); a person may hold several roles.
CREATE UNIQUE INDEX memberships_one_open_per_role ON memberships (school_id, person_id, role)
    WHERE status <> 'ended';
CREATE INDEX memberships_account ON memberships (account_id) WHERE account_id IS NOT NULL;

SELECT app.enable_tenant_rls('memberships');
GRANT SELECT, INSERT ON memberships TO manbitna_app;
GRANT UPDATE (status, ends_on, ended_reason) ON memberships TO manbitna_app;

-- FR-019: a commit may not leave an active school without an active membership holding
-- manage_roles. The holding is an unrevoked, unexpired manage_roles grant (directors receive one
-- on invitation, data-model.md Permission grant). Deferred, so a transaction may move through
-- intermediate states. SECURITY DEFINER so the check sees the school whatever the context.
-- permission_grants is created in 0004, which attaches the same trigger there.
CREATE FUNCTION app.guard_school_manager(p_school_id uuid) RETURNS void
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
          AND g.permission = 'manage_roles'
          AND g.revoked_at IS NULL
          AND (g.ends_at IS NULL OR g.ends_at > now())
    ) THEN
        RAISE EXCEPTION 'school % would be left without an active membership holding manage_roles', p_school_id
            USING ERRCODE = '23514', CONSTRAINT = 'school_has_manager';
    END IF;
END
$$;

CREATE FUNCTION app.guard_school_manager_trigger() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    -- `schools` carries its own id; every other guarded table carries school_id.
    IF TG_TABLE_NAME = 'schools' THEN
        IF TG_OP <> 'INSERT' THEN PERFORM app.guard_school_manager(OLD.id); END IF;
        IF TG_OP <> 'DELETE' THEN PERFORM app.guard_school_manager(NEW.id); END IF;
    ELSE
        IF TG_OP <> 'INSERT' THEN PERFORM app.guard_school_manager(OLD.school_id); END IF;
        IF TG_OP <> 'DELETE' THEN PERFORM app.guard_school_manager(NEW.school_id); END IF;
    END IF;
    RETURN NULL;
END
$$;

CREATE CONSTRAINT TRIGGER memberships_school_manager
    AFTER INSERT OR UPDATE OR DELETE ON memberships
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION app.guard_school_manager_trigger();
CREATE CONSTRAINT TRIGGER schools_school_manager
    AFTER INSERT OR UPDATE OF status ON schools
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION app.guard_school_manager_trigger();
