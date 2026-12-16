//! Programmes (feature 003 T027; data-model.md `Programme`, FR-002).
//!
//! A programme has a school-chosen name, unique among the enabled ones, and teaching days: `None` is
//! the school's default (every day except the weekend), otherwise an explicit set that may include
//! weekend days. A disabled programme takes no new groups; the groups it has continue.

use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions, classify};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Programme {
    pub id: Uuid,
    pub name: String,
    /// `None`: the school default.
    pub teaching_days: Option<Vec<i16>>,
    pub enabled: bool,
}

impl Programme {
    /// The days the programme teaches in a school with this weekend, ordered ascending.
    pub fn effective_days(&self, weekend_days: &[i16]) -> Vec<i16> {
        domain::calendar::teaching_days_for(self.teaching_days.as_deref(), weekend_days)
    }
}

/// What a person typed for a programme, already checked by `domain::calendar`.
#[derive(Clone, Debug)]
pub struct ProgrammeInput {
    pub name: String,
    pub teaching_days: Option<Vec<i16>>,
    /// `None` keeps the current value (enabled for a new programme).
    pub enabled: Option<bool>,
}

const COLUMNS: &str = "id, name, teaching_days, enabled";

fn from_row(r: &tokio_postgres::Row) -> Result<Programme> {
    Ok(Programme {
        id: r.try_get(0)?,
        name: r.try_get(1)?,
        teaching_days: r.try_get(2)?,
        enabled: r.try_get(3)?,
    })
}

fn days_json(days: &Option<Vec<i16>>) -> Value {
    days.as_ref().map_or(Value::Null, |d| json!(d))
}

/// The programmes, enabled ones first, by name.
pub async fn list(tx: &impl GenericClient, include_disabled: bool) -> Result<Vec<Programme>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM programmes WHERE enabled OR $1 ORDER BY NOT enabled, name, id"),
            &[(&include_disabled, Type::BOOL)],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

/// One programme.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<Programme>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM programmes WHERE id = $1"),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first().map(from_row).transpose()
}

/// Adds a programme (`programme.created`), enabled unless the input says otherwise.
pub async fn create(req: &Request<'_>, id: Uuid, input: &ProgrammeInput) -> Outcome<Programme> {
    let enabled = input.enabled.unwrap_or(true);
    let rows = req
        .tx
        .query_typed(
            &format!(
                "INSERT INTO programmes (id, school_id, name, teaching_days, enabled) \
                 VALUES ($1, $2, $3, $4, $5) RETURNING {COLUMNS}"
            ),
            &[
                (&id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&input.name, Type::TEXT),
                (&input.teaching_days, Type::INT2_ARRAY),
                (&enabled, Type::BOOL),
            ],
        )
        .await
        .map_err(|e| classify(e, "name", "name"))?;
    let programme = from_row(&rows[0])?;
    let event = AuditEvent::new(actions::PROGRAMME_CREATED, "programme", id)
        .change("name", Value::Null, json!(programme.name))
        .change(
            "teaching_days",
            Value::Null,
            days_json(&programme.teaching_days),
        )
        .change("enabled", Value::Null, json!(programme.enabled));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(programme)
}

/// Renames a programme, sets its teaching days, enables or disables it (`programme.updated`, with
/// the fields that changed). Nothing is written when nothing changed.
pub async fn update(req: &Request<'_>, id: Uuid, input: &ProgrammeInput) -> Outcome<Programme> {
    let old = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    let enabled = input.enabled.unwrap_or(old.enabled);
    if old.name == input.name && old.teaching_days == input.teaching_days && old.enabled == enabled
    {
        return Ok(old);
    }
    let rows = req
        .tx
        .query_typed(
            &format!("UPDATE programmes SET name = $2, teaching_days = $3, enabled = $4 WHERE id = $1 RETURNING {COLUMNS}"),
            &[
                (&id, Type::UUID),
                (&input.name, Type::TEXT),
                (&input.teaching_days, Type::INT2_ARRAY),
                (&enabled, Type::BOOL),
            ],
        )
        .await
        .map_err(|e| classify(e, "name", "name"))?;
    let programme = from_row(rows.first().ok_or(Refusal::NotFound)?)?;
    let mut event = AuditEvent::new(actions::PROGRAMME_UPDATED, "programme", id);
    if old.name != programme.name {
        event = event.change("name", json!(old.name), json!(programme.name));
    }
    if old.teaching_days != programme.teaching_days {
        event = event.change(
            "teaching_days",
            days_json(&old.teaching_days),
            days_json(&programme.teaching_days),
        );
    }
    if old.enabled != programme.enabled {
        event = event.change("enabled", json!(old.enabled), json!(programme.enabled));
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(programme)
}
