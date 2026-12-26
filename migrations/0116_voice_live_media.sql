ALTER TABLE voice_lessons
    ADD COLUMN realtime boolean NOT NULL DEFAULT false,
    ADD COLUMN provider_meeting_id uuid,
    ADD COLUMN media_live_at timestamptz,
    ADD COLUMN media_inactive boolean NOT NULL DEFAULT false,
    ADD COLUMN media_operation uuid,
    ADD COLUMN host_provider_id uuid,
    ADD COLUMN host_provider_alias uuid,
    ADD CONSTRAINT voice_media_matches_mode CHECK (
        realtime OR (provider_meeting_id IS NULL AND media_live_at IS NULL
            AND NOT media_inactive AND media_operation IS NULL AND host_provider_id IS NULL
            AND host_provider_alias IS NULL)
    ),
    ADD CONSTRAINT voice_media_live_meeting CHECK (media_live_at IS NULL OR provider_meeting_id IS NOT NULL),
    ADD CONSTRAINT voice_host_provider_alias CHECK ((host_provider_id IS NULL) = (host_provider_alias IS NULL));
ALTER TABLE voice_invitees ADD COLUMN provider_id uuid, ADD COLUMN provider_alias uuid,
    ADD CONSTRAINT voice_pupil_provider_alias CHECK ((provider_id IS NULL) = (provider_alias IS NULL));
CREATE INDEX voice_media_due ON voice_lessons (school_id, deadline)
    WHERE provider_meeting_id IS NOT NULL AND NOT media_inactive;
GRANT UPDATE (provider_meeting_id, media_live_at, media_inactive, media_operation,
    host_provider_id, host_provider_alias, started_at, deadline) ON voice_lessons TO manbitna_app;
GRANT UPDATE (provider_id, provider_alias) ON voice_invitees TO manbitna_app;
