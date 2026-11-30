-- 0004: invitations and permission grants (feature 001 T020; data-model.md Invitation,
-- Permission grant).

CREATE TABLE invitations (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    membership_id  uuid NOT NULL,
    email          citext NOT NULL,
    -- SHA-256 of the 32-byte token. The token itself is never stored.
    token_hash     bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    status         invitation_status NOT NULL DEFAULT 'pending',
    created_at     timestamptz NOT NULL DEFAULT now(),
    -- created_at + 7 days; the caller sets it from the domain rule.
    expires_at     timestamptz NOT NULL,
    -- Set when the daily email quota is used (research R5).
    queued_until   timestamptz,
    sent_at        timestamptz,
    accepted_at    timestamptz,
    revoked_at     timestamptz,
    -- Memberships. created_by is NULL when the platform sends the first director's invitation.
    created_by     uuid,
    revoked_by     uuid,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, revoked_by) REFERENCES memberships (school_id, id),
    CONSTRAINT invitations_expiry CHECK (expires_at > created_at),
    CONSTRAINT invitations_accepted CHECK (status <> 'accepted' OR accepted_at IS NOT NULL),
    CONSTRAINT invitations_revoked CHECK (status <> 'revoked' OR revoked_at IS NOT NULL)
);
CREATE INDEX invitations_membership ON invitations (school_id, membership_id);

SELECT app.enable_tenant_rls('invitations');
GRANT SELECT, INSERT ON invitations TO manbitna_app;
GRANT UPDATE (status, expires_at, queued_until, sent_at, revoked_at, revoked_by) ON invitations TO manbitna_app;

CREATE TABLE permission_grants (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    membership_id  uuid NOT NULL,
    permission     permission NOT NULL,
    -- Reserved (e.g. cover_announcements for one group, feature 004).
    scope          jsonb,
    -- Must hold manage_roles (enforced by the policy crate, with the cover-desk exception of
    -- data-model.md). NULL for the role defaults given when the platform provisions a school's
    -- first director, who has no granter yet.
    granted_by     uuid,
    granted_at     timestamptz NOT NULL DEFAULT now(),
    ends_at        timestamptz,
    -- The reason the grant was made (required) and, separately, the reason it was revoked
    -- (required once revoked), so that revoking never overwrites the history of the grant.
    reason         text NOT NULL CHECK (btrim(reason) <> ''),
    revoked_at     timestamptz,
    revoked_by     uuid,
    revoked_reason text,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, granted_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, revoked_by) REFERENCES memberships (school_id, id),
    CONSTRAINT permission_grants_ends CHECK (ends_at IS NULL OR ends_at > granted_at),
    CONSTRAINT permission_grants_revoked CHECK (revoked_at IS NULL
        OR (revoked_reason IS NOT NULL AND btrim(revoked_reason) <> ''))
);
CREATE INDEX permission_grants_membership ON permission_grants (school_id, membership_id);

SELECT app.enable_tenant_rls('permission_grants');
GRANT SELECT, INSERT ON permission_grants TO manbitna_app;
GRANT UPDATE (ends_at, revoked_at, revoked_by, revoked_reason) ON permission_grants TO manbitna_app;

-- FR-019 guard (function and the memberships and schools triggers are in 0003).
CREATE CONSTRAINT TRIGGER permission_grants_school_manager
    AFTER INSERT OR UPDATE OR DELETE ON permission_grants
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION app.guard_school_manager_trigger();
