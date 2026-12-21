-- 0084: the guardians of named pupils and child-specific items (005 FR-029–FR-036, amended 2026-12-20).
-- A child-specific item is one ordinary notice per pupil, so inbox_recipients' uniqueness gives each
-- guardian one copy per pupil and FR-005's merge never joins two pupils. No new app.* SQL functions.

ALTER TABLE inbox_notices DROP CONSTRAINT inbox_notices_audience_kind_check;
ALTER TABLE inbox_notices ADD CONSTRAINT inbox_notices_audience_kind_check CHECK (audience_kind IN
    ('groups', 'all_guardians', 'all_staff', 'selected_staff', 'teachers_only', 'attendance', 'pupils'));
-- A shared discussion would show one family to another (FR-031).
ALTER TABLE inbox_notices ADD CONSTRAINT inbox_notices_no_pupils_discussion
    CHECK (NOT (audience_kind = 'pupils' AND discussion_enabled));

-- The draft keeps the selected pupils and, for a child-specific item, the item type's settings
-- (type, urgent, event, category, narrowing) that the publication copies to each item.
ALTER TABLE inbox_drafts DROP CONSTRAINT inbox_drafts_mode_check;
ALTER TABLE inbox_drafts ADD CONSTRAINT inbox_drafts_mode_check CHECK (mode IN
    ('groups', 'all_guardians', 'all_staff', 'selected_staff', 'teachers_only', 'pupils'));
ALTER TABLE inbox_drafts
    ADD COLUMN student_ids uuid[] NOT NULL DEFAULT '{}',
    ADD COLUMN item jsonb,
    ADD CONSTRAINT inbox_drafts_pupils CHECK (mode = 'pupils' OR (cardinality(student_ids) = 0 AND item IS NULL)),
    ADD CONSTRAINT inbox_drafts_item_object CHECK (item IS NULL OR jsonb_typeof(item) = 'object'),
    ADD CONSTRAINT inbox_drafts_no_pupils_discussion CHECK (NOT (mode = 'pupils' AND discussion_enabled));
GRANT UPDATE (student_ids, item) ON inbox_drafts TO manbitna_app;

-- FR-030: each tick or untick the office makes in the preview, kept with the send. Insert-only;
-- the latest row per pupil and guardian wins.
CREATE TABLE inbox_pupil_choices (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    draft_id uuid NOT NULL,
    student_id uuid NOT NULL,
    guardian_id uuid NOT NULL,
    ticked boolean NOT NULL,
    actor_id uuid NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, draft_id) REFERENCES inbox_drafts (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX inbox_pupil_choices_draft ON inbox_pupil_choices (school_id, draft_id, student_id, guardian_id, recorded_at DESC, id DESC);

-- FR-032: a child-specific item is one notice about one pupil, of a type a later feature defines.
-- The event and category are the 037 inventory row its own pushes use; closing is set once.
CREATE TABLE inbox_child_items (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    notice_id uuid NOT NULL,
    draft_id uuid NOT NULL,
    student_id uuid NOT NULL,
    item_type text NOT NULL CHECK (item_type ~ '^[a-z][a-z0-9_]{0,62}$'),
    urgent boolean NOT NULL,
    event text NOT NULL CHECK (event ~ '^[a-z][a-z_]{0,62}$'),
    category text NOT NULL CHECK (category IN (
        'essential_notices', 'cover_action', 'school_notices', 'private_messages', 'register_reminders',
        'attendance', 'conversations', 'suggestions', 'student_progress',
        'urgent_presence_requests', 'teacher_notes', 'extra_sessions'
    )),
    -- FR-032: the teacher a private reply goes to when the item type names one (040: the note's
    -- author); otherwise the sender, as for any notice.
    reply_to uuid,
    closed_at timestamptz,
    closed_by uuid,
    UNIQUE (school_id, id),
    UNIQUE (school_id, notice_id),
    FOREIGN KEY (school_id, reply_to) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id),
    FOREIGN KEY (school_id, draft_id) REFERENCES inbox_drafts (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, closed_by) REFERENCES memberships (school_id, id),
    CHECK (closed_by IS NULL OR closed_at IS NOT NULL)
);
CREATE INDEX inbox_child_items_student ON inbox_child_items (school_id, student_id, notice_id);

SELECT app.enable_tenant_rls(t::regclass) FROM unnest(ARRAY['inbox_pupil_choices', 'inbox_child_items']) AS t;
GRANT SELECT, INSERT ON inbox_pupil_choices, inbox_child_items TO manbitna_app;
GRANT UPDATE (closed_at, closed_by) ON inbox_child_items TO manbitna_app;

-- An item closes once; nothing else about it changes (constitution IV).
CREATE FUNCTION app.inbox_child_items_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    IF OLD.closed_at IS NOT NULL
       OR (to_jsonb(NEW) - 'closed_at' - 'closed_by') IS DISTINCT FROM (to_jsonb(OLD) - 'closed_at' - 'closed_by') THEN
        RAISE EXCEPTION 'a child-specific item closes once and is otherwise unchanged'
            USING ERRCODE = '42501', CONSTRAINT = 'inbox_child_items_closed_once';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.inbox_child_items_guard() FROM PUBLIC;
CREATE TRIGGER inbox_child_items_guard BEFORE UPDATE ON inbox_child_items
    FOR EACH ROW EXECUTE FUNCTION app.inbox_child_items_guard();
