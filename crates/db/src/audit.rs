//! The audit trail, written in the same transaction as the change (research R8, constitution IV).
//!
//! `audit_events` is append-only: `manbitna_app` can only insert and select, and a trigger rejects
//! UPDATE, DELETE and TRUNCATE. A correction is a new event.

use serde_json::{Map, Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::{Actor, Job, Request};
use crate::{Error, Result};

/// Who did it.
#[derive(Clone, Copy, Debug)]
pub struct AuditActor {
    pub school_id: Uuid,
    /// `user`, `operator` or `system`.
    pub kind: &'static str,
    pub account_id: Option<Uuid>,
    pub membership_id: Option<Uuid>,
}

impl From<&Actor> for AuditActor {
    fn from(a: &Actor) -> Self {
        AuditActor {
            school_id: a.school_id,
            kind: "user",
            account_id: Some(a.account_id),
            membership_id: Some(a.membership_id),
        }
    }
}

impl From<&Request<'_>> for AuditActor {
    fn from(r: &Request<'_>) -> Self {
        AuditActor::from(&r.actor)
    }
}

impl From<&Job<'_>> for AuditActor {
    fn from(j: &Job<'_>) -> Self {
        AuditActor {
            school_id: j.school_id,
            kind: "system",
            account_id: None,
            membership_id: None,
        }
    }
}

/// One event.
#[derive(Clone, Debug)]
pub struct AuditEvent {
    /// e.g. `membership.ended`, `grant.created`, `settings.updated`.
    pub action: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    /// Required for ends, revocations and corrections.
    pub reason: Option<String>,
    /// `{field: [old, new]}`. Never put tokens or codes here.
    pub changes: Value,
}

impl AuditEvent {
    pub fn new(action: &str, entity_type: &str, entity_id: Uuid) -> Self {
        AuditEvent {
            action: action.to_string(),
            entity_type: entity_type.to_string(),
            entity_id,
            reason: None,
            changes: Value::Object(Map::new()),
        }
    }

    pub fn reason(mut self, reason: &str) -> Self {
        self.reason = Some(reason.to_string());
        self
    }

    /// Records a field change as `field: [old, new]`.
    pub fn change(mut self, field: &str, old: Value, new: Value) -> Self {
        if let Value::Object(map) = &mut self.changes {
            map.insert(field.to_string(), json!([old, new]));
        }
        self
    }

    fn validate(&self) -> Result<()> {
        let needs_reason = ["ended", "revoked", "corrected"]
            .iter()
            .any(|suffix| self.action.ends_with(&format!(".{suffix}")));
        let has_reason = self.reason.as_deref().is_some_and(|r| !r.trim().is_empty());
        if needs_reason && !has_reason {
            return Err(Error::Data(format!(
                "audit event `{}` needs a reason",
                self.action
            )));
        }
        if !self.changes.is_object() {
            return Err(Error::Data("audit changes must be a JSON object".into()));
        }
        Ok(())
    }
}

/// Writes one event.
pub async fn audit(
    tx: &impl GenericClient,
    actor: impl Into<AuditActor>,
    request_id: Uuid,
    event: &AuditEvent,
) -> Result<()> {
    audit_many(tx, actor, request_id, std::slice::from_ref(event)).await
}

/// Writes several events in one statement.
pub async fn audit_many(
    tx: &impl GenericClient,
    actor: impl Into<AuditActor>,
    request_id: Uuid,
    events: &[AuditEvent],
) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    for event in events {
        event.validate()?;
    }
    let actor = actor.into();
    let actions: Vec<&str> = events.iter().map(|e| e.action.as_str()).collect();
    let entity_types: Vec<&str> = events.iter().map(|e| e.entity_type.as_str()).collect();
    let entity_ids: Vec<Uuid> = events.iter().map(|e| e.entity_id).collect();
    let reasons: Vec<Option<&str>> = events.iter().map(|e| e.reason.as_deref()).collect();
    let changes: Vec<&Value> = events.iter().map(|e| &e.changes).collect();
    tx.query_typed(
        "INSERT INTO audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, \
                                   action, entity_type, entity_id, reason, changes, request_id) \
         SELECT $1, $2::text::actor_kind, $3, $4, e.action, e.entity_type, e.entity_id, e.reason, e.changes, $10 \
           FROM unnest($5::text[], $6::text[], $7::uuid[], $8::text[], $9::jsonb[]) \
                AS e(action, entity_type, entity_id, reason, changes)",
        &[
            (&actor.school_id, Type::UUID),
            (&actor.kind, Type::TEXT),
            (&actor.account_id, Type::UUID),
            (&actor.membership_id, Type::UUID),
            (&actions, Type::TEXT_ARRAY),
            (&entity_types, Type::TEXT_ARRAY),
            (&entity_ids, Type::UUID_ARRAY),
            (&reasons, Type::TEXT_ARRAY),
            (&changes, Type::JSONB_ARRAY),
            (&request_id, Type::UUID),
        ],
    )
    .await?;
    Ok(())
}
