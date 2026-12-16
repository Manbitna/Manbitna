-- 0081: school conversations (feature 031, FR-001–FR-011).
-- Tenant-isolated rooms, opt-in notice discussions, append-only posts/moderation/changes,
-- idempotent write receipts, and transactional delivery outbox. No new app.* SQL functions.

ALTER TABLE inbox_drafts
    ADD COLUMN discussion_enabled boolean NOT NULL DEFAULT false;
GRANT UPDATE (discussion_enabled) ON inbox_drafts TO manbitna_app;

ALTER TABLE inbox_notices
    ADD COLUMN discussion_enabled boolean NOT NULL DEFAULT false;
ALTER TABLE inbox_notices
    ADD CONSTRAINT inbox_notices_no_attendance_discussion
    CHECK (NOT (audience_kind = 'attendance' AND discussion_enabled));

CREATE TABLE conversation_settings (
    school_id                  uuid PRIMARY KEY REFERENCES schools (id),
    group_chat_enabled         boolean NOT NULL DEFAULT false,
    notice_discussions_enabled boolean NOT NULL DEFAULT false,
    updated_at                 timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE conversations (
    id                       uuid PRIMARY KEY,
    school_id                uuid NOT NULL REFERENCES schools (id),
    kind                     text NOT NULL CHECK (kind IN ('notice_discussion', 'group_room')),
    notice_id                uuid,
    name                     text NOT NULL CHECK (btrim(name) <> '' AND char_length(name) <= 80),
    purpose                  text NOT NULL DEFAULT '' CHECK (char_length(purpose) <= 300),
    created_by_membership_id uuid NOT NULL,
    moderator_membership_id  uuid NOT NULL,
    state                    text NOT NULL DEFAULT 'active' CHECK (state IN ('active', 'paused', 'closed', 'archived')),
    access_generation        bigint NOT NULL DEFAULT 1 CHECK (access_generation >= 1),
    last_change_pos          bigint NOT NULL DEFAULT 0 CHECK (last_change_pos >= 0),
    last_post_pos            bigint NOT NULL DEFAULT 0 CHECK (last_post_pos >= 0),
    pinned_post_id           uuid,
    pinned_text              text CHECK (pinned_text IS NULL OR char_length(pinned_text) <= 500),
    created_at               timestamptz NOT NULL DEFAULT now(),
    updated_at               timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, notice_id),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id),
    FOREIGN KEY (school_id, created_by_membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, moderator_membership_id) REFERENCES memberships (school_id, id),
    CHECK ((kind = 'notice_discussion' AND notice_id IS NOT NULL)
        OR (kind = 'group_room' AND notice_id IS NULL))
);

CREATE INDEX conversations_school_updated ON conversations (school_id, updated_at DESC, id DESC);
CREATE INDEX conversations_school_notice ON conversations (school_id, notice_id) WHERE notice_id IS NOT NULL;

CREATE TABLE conversation_segments (
    id                     uuid PRIMARY KEY,
    school_id              uuid NOT NULL REFERENCES schools (id),
    conversation_id        uuid NOT NULL,
    segment_kind           text NOT NULL CHECK (segment_kind IN (
        'all_staff', 'teachers_only', 'group_teachers', 'group_guardians', 'committee_member'
    )),
    group_id               uuid,
    membership_id          uuid,
    starts_on              date NOT NULL,
    ends_on                date,
    added_by_membership_id uuid NOT NULL,
    created_at             timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, added_by_membership_id) REFERENCES memberships (school_id, id),
    CHECK (ends_on IS NULL OR ends_on > starts_on),
    CHECK ((segment_kind IN ('group_teachers', 'group_guardians') AND group_id IS NOT NULL AND membership_id IS NULL)
        OR (segment_kind = 'committee_member' AND membership_id IS NOT NULL AND group_id IS NULL)
        OR (segment_kind IN ('all_staff', 'teachers_only') AND group_id IS NULL AND membership_id IS NULL))
);

CREATE INDEX conversation_segments_conv ON conversation_segments (school_id, conversation_id);

CREATE TABLE conversation_member_windows (
    school_id        uuid NOT NULL REFERENCES schools (id),
    conversation_id  uuid NOT NULL,
    membership_id    uuid NOT NULL,
    joined_at        timestamptz NOT NULL DEFAULT now(),
    history_from_pos bigint NOT NULL DEFAULT 0 CHECK (history_from_pos >= 0),
    last_verified_at timestamptz NOT NULL DEFAULT now(),
    ended_at         timestamptz,
    PRIMARY KEY (school_id, conversation_id, membership_id),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);

CREATE TABLE conversation_posts (
    id                      uuid PRIMARY KEY,
    school_id               uuid NOT NULL REFERENCES schools (id),
    conversation_id         uuid NOT NULL,
    post_pos                bigint NOT NULL CHECK (post_pos > 0),
    kind                    text NOT NULL CHECK (kind IN ('message', 'question', 'answer', 'poll', 'correction')),
    author_membership_id    uuid NOT NULL,
    author_role             role NOT NULL CHECK (author_role <> 'student'),
    author_name_snapshot    text NOT NULL CHECK (btrim(author_name_snapshot) <> ''),
    parent_post_id          uuid,
    quoted_post_id          uuid,
    corrects_post_id        uuid,
    is_official_answer      boolean NOT NULL DEFAULT false,
    body                    text NOT NULL CHECK (btrim(body) <> '' AND char_length(body) <= 2000),
    body_norm               text NOT NULL,
    hidden_at               timestamptz,
    hidden_by_membership_id uuid,
    hidden_reason           text CHECK (hidden_reason IS NULL OR (btrim(hidden_reason) <> '' AND char_length(hidden_reason) <= 500)),
    created_at              timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, conversation_id, post_pos),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, author_membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, parent_post_id) REFERENCES conversation_posts (school_id, id),
    FOREIGN KEY (school_id, quoted_post_id) REFERENCES conversation_posts (school_id, id),
    FOREIGN KEY (school_id, corrects_post_id) REFERENCES conversation_posts (school_id, id),
    FOREIGN KEY (school_id, hidden_by_membership_id) REFERENCES memberships (school_id, id),
    CHECK ((kind = 'answer' AND parent_post_id IS NOT NULL) OR (kind <> 'answer' AND parent_post_id IS NULL)),
    CHECK ((kind = 'correction' AND corrects_post_id IS NOT NULL) OR (kind <> 'correction' AND corrects_post_id IS NULL)),
    CHECK (NOT is_official_answer OR kind = 'answer'),
    CHECK ((hidden_at IS NULL AND hidden_by_membership_id IS NULL AND hidden_reason IS NULL)
        OR (hidden_at IS NOT NULL AND hidden_by_membership_id IS NOT NULL AND hidden_reason IS NOT NULL))
);

CREATE INDEX conversation_posts_stream ON conversation_posts (school_id, conversation_id, post_pos);
CREATE INDEX conversation_posts_parent ON conversation_posts (school_id, parent_post_id) WHERE parent_post_id IS NOT NULL;
CREATE INDEX conversation_posts_search ON conversation_posts (school_id, conversation_id) WHERE hidden_at IS NULL;

CREATE TABLE conversation_poll_options (
    id           uuid PRIMARY KEY,
    school_id    uuid NOT NULL REFERENCES schools (id),
    post_id      uuid NOT NULL,
    option_index smallint NOT NULL CHECK (option_index BETWEEN 0 AND 5),
    label        text NOT NULL CHECK (btrim(label) <> '' AND char_length(label) <= 120),
    UNIQUE (school_id, id),
    UNIQUE (school_id, post_id, option_index),
    FOREIGN KEY (school_id, post_id) REFERENCES conversation_posts (school_id, id)
);

CREATE TABLE conversation_votes (
    school_id       uuid NOT NULL REFERENCES schools (id),
    conversation_id uuid NOT NULL,
    post_id         uuid NOT NULL,
    membership_id   uuid NOT NULL,
    vote_kind       text NOT NULL CHECK (vote_kind IN ('useful', 'like', 'poll')),
    poll_option_id  uuid,
    active          boolean NOT NULL DEFAULT true,
    updated_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, post_id, membership_id, vote_kind),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, post_id) REFERENCES conversation_posts (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, poll_option_id) REFERENCES conversation_poll_options (school_id, id),
    CHECK ((vote_kind = 'poll' AND (NOT active OR poll_option_id IS NOT NULL))
        OR (vote_kind <> 'poll' AND poll_option_id IS NULL))
);

CREATE INDEX conversation_votes_post ON conversation_votes (school_id, conversation_id, post_id) WHERE active;

CREATE TABLE conversation_changes (
    school_id       uuid NOT NULL REFERENCES schools (id),
    conversation_id uuid NOT NULL,
    change_pos      bigint NOT NULL CHECK (change_pos > 0),
    change_kind     text NOT NULL CHECK (change_kind IN (
        'post_created', 'post_hidden', 'post_corrected', 'vote_updated',
        'poll_updated', 'pin_updated', 'state_changed', 'moderator_changed'
    )),
    post_id         uuid,
    recorded_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, conversation_id, change_pos),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, post_id) REFERENCES conversation_posts (school_id, id)
);

CREATE TABLE conversation_participation (
    school_id       uuid NOT NULL REFERENCES schools (id),
    conversation_id uuid NOT NULL,
    membership_id   uuid NOT NULL,
    last_read_pos   bigint NOT NULL DEFAULT 0 CHECK (last_read_pos >= 0),
    muted           boolean NOT NULL DEFAULT false,
    updated_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, conversation_id, membership_id),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);

CREATE TABLE conversation_reports (
    id                        uuid PRIMARY KEY,
    school_id                 uuid NOT NULL REFERENCES schools (id),
    conversation_id           uuid NOT NULL,
    post_id                   uuid NOT NULL,
    reporter_membership_id    uuid NOT NULL,
    reason                    text NOT NULL CHECK (btrim(reason) <> '' AND char_length(reason) <= 500),
    status                    text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'reviewed', 'dismissed')),
    reviewed_by_membership_id uuid,
    review_note               text CHECK (review_note IS NULL OR char_length(review_note) <= 500),
    created_at                timestamptz NOT NULL DEFAULT now(),
    reviewed_at               timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, post_id) REFERENCES conversation_posts (school_id, id),
    FOREIGN KEY (school_id, reporter_membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, reviewed_by_membership_id) REFERENCES memberships (school_id, id)
);

CREATE INDEX conversation_reports_open ON conversation_reports (school_id, conversation_id, created_at DESC)
    WHERE status = 'open';

CREATE TABLE conversation_moderation_events (
    id                  uuid PRIMARY KEY,
    school_id           uuid NOT NULL REFERENCES schools (id),
    conversation_id     uuid NOT NULL,
    action              text NOT NULL CHECK (action IN (
        'hide_post', 'pin_post', 'unpin_post', 'close', 'reopen', 'pause',
        'archive', 'assign_moderator', 'report_reviewed', 'correction'
    )),
    target_post_id      uuid,
    actor_membership_id uuid NOT NULL,
    reason              text NOT NULL CHECK (btrim(reason) <> '' AND char_length(reason) <= 500),
    recorded_at         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, target_post_id) REFERENCES conversation_posts (school_id, id),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id)
);

CREATE INDEX conversation_moderation_conv ON conversation_moderation_events (school_id, conversation_id, recorded_at DESC);

CREATE TABLE conversation_write_receipts (
    school_id       uuid NOT NULL REFERENCES schools (id),
    membership_id   uuid NOT NULL,
    client_id       uuid NOT NULL,
    operation       text NOT NULL CHECK (btrim(operation) <> ''),
    conversation_id uuid,
    payload_digest  bytea NOT NULL CHECK (octet_length(payload_digest) = 32),
    result_id       uuid NOT NULL,
    result_pos      bigint NOT NULL DEFAULT 0,
    created_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, membership_id, client_id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id)
);

CREATE TABLE conversation_delivery_outbox (
    id                   uuid PRIMARY KEY,
    school_id            uuid NOT NULL REFERENCES schools (id),
    conversation_id      uuid NOT NULL,
    change_pos           bigint NOT NULL CHECK (change_pos > 0),
    channel              text NOT NULL CHECK (channel IN ('live', 'push')),
    cursor_membership_id uuid,
    attempts             smallint NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    complete             boolean NOT NULL DEFAULT false,
    last_enqueued_at     timestamptz,
    created_at           timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, conversation_id, change_pos, channel),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id)
);

CREATE INDEX conversation_delivery_pending
    ON conversation_delivery_outbox (school_id, created_at, id)
    WHERE NOT complete;

SELECT app.enable_tenant_rls(t::regclass) FROM unnest(ARRAY[
    'conversation_settings',
    'conversations',
    'conversation_segments',
    'conversation_member_windows',
    'conversation_posts',
    'conversation_poll_options',
    'conversation_votes',
    'conversation_changes',
    'conversation_participation',
    'conversation_reports',
    'conversation_moderation_events',
    'conversation_write_receipts',
    'conversation_delivery_outbox'
]) AS t;

GRANT SELECT, INSERT, UPDATE (group_chat_enabled, notice_discussions_enabled, updated_at)
    ON conversation_settings TO manbitna_app;

GRANT SELECT, INSERT, UPDATE (
    moderator_membership_id, state, access_generation, last_change_pos, last_post_pos,
    pinned_post_id, pinned_text, updated_at
) ON conversations TO manbitna_app;

GRANT SELECT, INSERT, UPDATE (ends_on) ON conversation_segments TO manbitna_app;

GRANT SELECT, INSERT, UPDATE (joined_at, history_from_pos, last_verified_at, ended_at)
    ON conversation_member_windows TO manbitna_app;

-- Posts are append-only: body is never updated; hiding stamps hidden_* while preserving original text.
GRANT SELECT, INSERT, UPDATE (hidden_at, hidden_by_membership_id, hidden_reason)
    ON conversation_posts TO manbitna_app;

GRANT SELECT, INSERT ON conversation_poll_options TO manbitna_app;

GRANT SELECT, INSERT, UPDATE (poll_option_id, active, updated_at)
    ON conversation_votes TO manbitna_app;

GRANT SELECT, INSERT ON conversation_changes TO manbitna_app;

GRANT SELECT, INSERT, UPDATE (last_read_pos, muted, updated_at)
    ON conversation_participation TO manbitna_app;

GRANT SELECT, INSERT, UPDATE (status, reviewed_by_membership_id, review_note, reviewed_at)
    ON conversation_reports TO manbitna_app;

GRANT SELECT, INSERT ON conversation_moderation_events TO manbitna_app;

GRANT SELECT, INSERT ON conversation_write_receipts TO manbitna_app;

GRANT SELECT, INSERT, UPDATE (cursor_membership_id, attempts, complete, last_enqueued_at)
    ON conversation_delivery_outbox TO manbitna_app;
