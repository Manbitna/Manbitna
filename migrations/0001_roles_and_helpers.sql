-- 0001: roles, extensions, schema `app`, helpers and enumerations (feature 001 T017; research R3, R15).
-- Runs as manbitna_owner. Forward-only.

-- Login roles. On Neon, OpenTofu has already created both (research R15); on a local or CI cluster
-- they are created here, without a password (set one out of band if the cluster needs it).
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'manbitna_owner') THEN
        CREATE ROLE manbitna_owner LOGIN;
    END IF;
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'manbitna_app') THEN
        CREATE ROLE manbitna_app LOGIN;
    END IF;
END
$$;

-- The app role is an ordinary role: it must never bypass row-level security. Roles created through
-- the Neon API are members of neon_superuser, which has BYPASSRLS, so the membership goes first.
DO $$
BEGIN
    IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'neon_superuser')
       AND pg_has_role('manbitna_app', 'neon_superuser', 'MEMBER') THEN
        REVOKE neon_superuser FROM manbitna_app;
    END IF;
    IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'manbitna_app'
               AND (rolbypassrls OR rolsuper OR rolcreaterole OR rolcreatedb OR rolreplication)) THEN
        ALTER ROLE manbitna_app NOSUPERUSER NOBYPASSRLS NOCREATEROLE NOCREATEDB NOREPLICATION;
    END IF;
    -- Fail the migration if the role can still bypass RLS, directly or through any role it is in.
    IF EXISTS (SELECT FROM pg_roles r
               WHERE (r.rolbypassrls OR r.rolsuper)
                 AND pg_has_role('manbitna_app', r.oid, 'MEMBER')) THEN
        RAISE EXCEPTION 'manbitna_app can bypass row-level security (BYPASSRLS, superuser or membership of such a role)';
    END IF;
END
$$;

-- Extensions (trusted: a database owner may create them). btree_gist serves the range exclusion
-- constraints of features 002-004; citext holds email addresses; pg_trgm serves person name search.
CREATE EXTENSION IF NOT EXISTS btree_gist;
CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS pg_trgm;

REVOKE CREATE ON SCHEMA public FROM PUBLIC;

CREATE SCHEMA IF NOT EXISTS app;
GRANT USAGE ON SCHEMA app TO manbitna_app;
-- Functions are executable only by those named in a GRANT (the default would be PUBLIC).
ALTER DEFAULT PRIVILEGES IN SCHEMA app REVOKE EXECUTE ON FUNCTIONS FROM PUBLIC;

-- The school of the current transaction, set by app.begin_request / app.begin_job with a
-- transaction-local setting. NULL when unset, so a missing context shows nothing.
CREATE FUNCTION app.current_school_id() RETURNS uuid
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$ SELECT nullif(current_setting('app.school_id', true), '')::uuid $$;
GRANT EXECUTE ON FUNCTION app.current_school_id() TO manbitna_app;

-- Time-ordered UUIDv7 for rows created inside database functions. Everywhere else ids are
-- generated in Rust (research R13).
CREATE FUNCTION app.uuid_v7() RETURNS uuid
    LANGUAGE sql VOLATILE PARALLEL SAFE
    AS $$
        SELECT encode(
            set_bit(
                set_bit(
                    overlay(uuid_send(gen_random_uuid())
                            PLACING substring(int8send((extract(epoch FROM clock_timestamp()) * 1000)::bigint) FROM 3)
                            FROM 1 FOR 6),
                    52, 1),
                53, 1),
            'hex')::uuid
    $$;
GRANT EXECUTE ON FUNCTION app.uuid_v7() TO manbitna_app;

-- Turns on tenant isolation for a table (data-model.md Conventions): ENABLE + FORCE, the policy
-- `school_id = app.current_school_id()` (the table's own id for `schools`), and a policy for the
-- owner role. SECURITY DEFINER functions run as the owner and read across schools on purpose
-- (sign-in, the context switcher); FORCE would otherwise blind them. manbitna_app cannot become
-- the owner, so the extra policy gives it nothing.
CREATE FUNCTION app.enable_tenant_rls(p_table regclass, p_key text DEFAULT 'school_id') RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', p_table);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', p_table);
    EXECUTE format('CREATE POLICY tenant_isolation ON %s USING (%I = app.current_school_id()) WITH CHECK (%I = app.current_school_id())',
                   p_table, p_key, p_key);
    EXECUTE format('CREATE POLICY owner_all ON %s TO manbitna_owner USING (true) WITH CHECK (true)', p_table);
END
$$;

-- Enumerations (data-model.md Enumerations).
CREATE TYPE role AS ENUM ('director', 'administrator', 'teacher', 'student', 'guardian', 'finance_officer');
CREATE TYPE permission AS ENUM ('manage_roles', 'tuition', 'salary_visibility', 'contact_visibility', 'cover_announcements');
CREATE TYPE school_status AS ENUM ('provisioning', 'active', 'suspended', 'closed');
CREATE TYPE membership_status AS ENUM ('invited', 'active', 'ended');
CREATE TYPE invitation_status AS ENUM ('pending', 'accepted', 'expired', 'revoked');
CREATE TYPE digit_system AS ENUM ('arab', 'latn');
CREATE TYPE month_names AS ENUM ('maghreb', 'mashreq', 'egyptian');
CREATE TYPE calendar_display AS ENUM ('gregorian', 'hijri', 'both');
CREATE TYPE attendance_mode AS ENUM ('daily', 'per_session');
CREATE TYPE client_kind AS ENUM ('web', 'android');
CREATE TYPE actor_kind AS ENUM ('user', 'operator', 'system');
