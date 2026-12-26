-- 053 FR-001: schools no longer grant support access; only operators open one. Open grants end now,
-- on the record, and none can be added or changed again. Past grants and their audit entries stay.

WITH ended AS (
    UPDATE support_grants SET revoked_at = now()
     WHERE revoked_at IS NULL AND ends_at > now()
    RETURNING id, school_id
)
INSERT INTO audit_events (school_id, actor_kind, action, entity_type, entity_id, reason, request_id)
SELECT school_id, 'system', 'support_grant.revoked', 'support_grant', id,
       'Support grants were removed from the product', app.uuid_v7()
  FROM ended;

REVOKE INSERT, UPDATE ON support_grants FROM manbitna_app;

-- Nothing enters a school on a grant any more. `app.support_operators` stays: the history a school
-- reads names its operators through it.
DROP FUNCTION app.begin_operator_request(bytea, uuid);
DROP TYPE app.operator_access;
