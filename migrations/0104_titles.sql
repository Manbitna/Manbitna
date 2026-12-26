-- 050 FR-019 to FR-022: an optional title on notices, private threads and suggestions, so a
-- notification can name the item. Existing rows stay untitled; old apps send none.
DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['inbox_drafts', 'inbox_notice_revisions', 'inbox_threads', 'suggestions'] LOOP
        EXECUTE format(
            'ALTER TABLE %I ADD COLUMN title text CONSTRAINT %I CHECK (title IS NULL OR (title = btrim(title) AND char_length(title) BETWEEN 1 AND 120))',
            t, t || '_title_length');
    END LOOP;
END $$;
-- The other three tables already grant INSERT on every column; drafts grant UPDATE by column.
GRANT UPDATE (title) ON inbox_drafts TO manbitna_app;
