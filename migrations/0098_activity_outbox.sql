-- 0098: school activities (047), enum value. `ALTER TYPE ... ADD VALUE` cannot be used in the
-- transaction that adds it, so it comes alone. Payload is ids only: {activity_id, ...}.
ALTER TYPE outbox_kind ADD VALUE IF NOT EXISTS 'activity.notify';
