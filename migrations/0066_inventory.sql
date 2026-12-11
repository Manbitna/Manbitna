-- 0066: the school inventory (feature 021, data-model.md). One row per physical object. History is the
-- audit trail; nothing is deleted (no DELETE grant), an item is retired.

CREATE TABLE inventory_items (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    number        integer NOT NULL CHECK (number BETWEEN 1 AND 999999),
    kind          text NOT NULL CHECK (btrim(kind) <> '' AND char_length(kind) <= 60),
    room_id       uuid,
    needs_repair  boolean NOT NULL DEFAULT false,
    note          text CHECK (char_length(note) <= 200),
    retired_at    timestamptz,
    UNIQUE (school_id, id),
    -- Retired items keep their number (FR-002).
    CONSTRAINT inventory_items_number_taken UNIQUE (school_id, number),
    FOREIGN KEY (school_id, room_id) REFERENCES rooms (school_id, id)
);
CREATE INDEX inventory_items_room ON inventory_items (school_id, room_id);

SELECT app.enable_tenant_rls('inventory_items');
GRANT SELECT, INSERT ON inventory_items TO manbitna_app;
GRANT UPDATE (number, kind, room_id, needs_repair, note, retired_at) ON inventory_items TO manbitna_app;
