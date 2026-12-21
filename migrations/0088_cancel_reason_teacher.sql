-- 0088: 039 exceptional extra session, enum values (research R5, R8).
--
-- `ALTER TYPE ... ADD VALUE` cannot be used in the transaction that adds it, so the values 0089 and the
-- application need come in their own migration:
--   * cancel_reason `teacher`: a teacher cancels an extra session she added (039 FR-026). Office cancels
--     keep `office`; `reinstate` only lifts the reason it is given, so the two stay apart.
--   * outbox_kind `extra_session.notify`: an extra session went live, moved or was cancelled; the queue
--     consumer builds the families' notice and the staff pushes (039 FR-028 to FR-034). Payload is ids
--     only: {session_id, change_id?}.

ALTER TYPE cancel_reason ADD VALUE IF NOT EXISTS 'teacher';
ALTER TYPE outbox_kind ADD VALUE IF NOT EXISTS 'extra_session.notify';
