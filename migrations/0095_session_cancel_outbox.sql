-- 0095: 038 amendment 2026-12-22, enum value. `ALTER TYPE ... ADD VALUE` cannot be used in the
-- transaction that adds it, so it comes before 0096. Payload is an id only: {cancellation_id}.
ALTER TYPE outbox_kind ADD VALUE IF NOT EXISTS 'session_cancel.notify';
