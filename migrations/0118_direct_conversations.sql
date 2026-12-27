-- 054: direct messages are a third kind of school conversation, between two memberships, and a logged
-- review of one by the office (005 FR-014). No new app.* SQL functions.

ALTER TABLE conversations
    ADD COLUMN direct_low uuid,
    ADD COLUMN direct_high uuid,
    ALTER COLUMN name DROP NOT NULL,
    ALTER COLUMN moderator_membership_id DROP NOT NULL,
    DROP CONSTRAINT conversations_kind_check,
    DROP CONSTRAINT conversations_check,
    ADD CONSTRAINT conversations_kind_check CHECK (kind IN ('notice_discussion', 'group_room', 'direct')),
    ADD CONSTRAINT conversations_shape CHECK (
        CASE kind
            WHEN 'direct' THEN notice_id IS NULL AND name IS NULL AND moderator_membership_id IS NULL
                AND direct_low IS NOT NULL AND direct_high IS NOT NULL AND direct_low <> direct_high
            ELSE name IS NOT NULL AND moderator_membership_id IS NOT NULL
                AND direct_low IS NULL AND direct_high IS NULL
                AND (kind = 'notice_discussion') = (notice_id IS NOT NULL)
        END
    ),
    ADD FOREIGN KEY (school_id, direct_low) REFERENCES memberships (school_id, id),
    ADD FOREIGN KEY (school_id, direct_high) REFERENCES memberships (school_id, id);

-- One per unordered pair: a demo copy remaps the ids, so their order is not kept.
CREATE UNIQUE INDEX conversations_direct_pair
    ON conversations (school_id, (least(direct_low, direct_high)), (greatest(direct_low, direct_high)))
    WHERE kind = 'direct';
CREATE INDEX conversations_direct_low ON conversations (school_id, direct_low) WHERE kind = 'direct';
CREATE INDEX conversations_direct_high ON conversations (school_id, direct_high) WHERE kind = 'direct';

CREATE TABLE conversation_reviews (
    id                  uuid PRIMARY KEY,
    school_id           uuid NOT NULL REFERENCES schools (id),
    conversation_id     uuid NOT NULL,
    actor_membership_id uuid NOT NULL,
    reason              text NOT NULL CHECK (btrim(reason) <> '' AND char_length(reason) <= 500),
    up_to_post_pos      bigint NOT NULL CHECK (up_to_post_pos >= 0),
    recorded_at         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, conversation_id) REFERENCES conversations (school_id, id),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX conversation_reviews_conv ON conversation_reviews (school_id, conversation_id, recorded_at DESC);

SELECT app.enable_tenant_rls('conversation_reviews');
GRANT SELECT, INSERT ON conversation_reviews TO manbitna_app;
