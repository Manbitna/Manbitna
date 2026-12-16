//! Academic years (feature 003 T026; data-model.md `Academic year`, FR-001).

use chrono::NaiveDate;
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions, classify};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// An academic year. `ends_on` is exclusive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcademicYear {
    pub id: Uuid,
    pub label: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

/// What a person typed for a year, already checked by `domain::calendar`.
#[derive(Clone, Debug)]
pub struct YearInput {
    pub label: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

const COLUMNS: &str = "id, label, starts_on, ends_on";

fn from_row(r: &tokio_postgres::Row) -> Result<AcademicYear> {
    Ok(AcademicYear {
        id: r.try_get(0)?,
        label: r.try_get(1)?,
        starts_on: r.try_get(2)?,
        ends_on: r.try_get(3)?,
    })
}

/// The school's years, the latest first.
pub async fn list(tx: &impl GenericClient) -> Result<Vec<AcademicYear>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM academic_years ORDER BY starts_on DESC, label"),
            &[],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

/// One year.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<AcademicYear>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM academic_years WHERE id = $1"),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first().map(from_row).transpose()
}

/// Adds a year (`academic_year.created`). `id` comes from the caller (UUIDv7). The label is unique
/// in the school.
pub async fn create(req: &Request<'_>, id: Uuid, input: &YearInput) -> Outcome<AcademicYear> {
    let rows = req
        .tx
        .query_typed(
            &format!(
                "INSERT INTO academic_years (id, school_id, label, starts_on, ends_on, created_by) \
                 VALUES ($1, $2, $3, $4, $5, $6) RETURNING {COLUMNS}"
            ),
            &[
                (&id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&input.label, Type::TEXT),
                (&input.starts_on, Type::DATE),
                (&input.ends_on, Type::DATE),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await
        .map_err(|e| classify(e, "label", "label"))?;
    let year = from_row(&rows[0])?;
    let event = AuditEvent::new(actions::YEAR_CREATED, "academic_year", id)
        .change("label", serde_json::Value::Null, json!(year.label))
        .change(
            "starts_on",
            serde_json::Value::Null,
            json!(year.starts_on.to_string()),
        )
        .change(
            "ends_on",
            serde_json::Value::Null,
            json!(year.ends_on.to_string()),
        );
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(year)
}

/// Changes a year (`academic_year.updated`, with the fields that changed). The terms of the year
/// must stay inside its new dates. Nothing is written when nothing changed.
pub async fn update(req: &Request<'_>, id: Uuid, input: &YearInput) -> Outcome<AcademicYear> {
    let rows = req
        .tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM academic_years WHERE id = $1 FOR UPDATE"),
            &[(&id, Type::UUID)],
        )
        .await?;
    let old = from_row(rows.first().ok_or(Refusal::NotFound)?)?;
    if old.label == input.label && old.starts_on == input.starts_on && old.ends_on == input.ends_on
    {
        return Ok(old);
    }
    let outside = req
        .tx
        .query_typed(
            "SELECT 1 FROM terms WHERE academic_year_id = $1 AND (starts_on < $2 OR ends_on > $3) LIMIT 1",
            &[(&id, Type::UUID), (&input.starts_on, Type::DATE), (&input.ends_on, Type::DATE)],
        )
        .await?;
    if !outside.is_empty() {
        return Err(Refusal::YearExcludesTerms);
    }
    let outside = req
        .tx
        .query_typed(
            "SELECT 1 FROM groups WHERE academic_year_id = $1 AND (active_from < $2 OR active_until > $3) LIMIT 1",
            &[(&id, Type::UUID), (&input.starts_on, Type::DATE), (&input.ends_on, Type::DATE)],
        )
        .await?;
    if !outside.is_empty() {
        return Err(Refusal::YearExcludesGroups);
    }
    let rows = req
        .tx
        .query_typed(
            &format!("UPDATE academic_years SET label = $2, starts_on = $3, ends_on = $4 WHERE id = $1 RETURNING {COLUMNS}"),
            &[
                (&id, Type::UUID),
                (&input.label, Type::TEXT),
                (&input.starts_on, Type::DATE),
                (&input.ends_on, Type::DATE),
            ],
        )
        .await
        .map_err(|e| classify(e, "label", "label"))?;
    let year = from_row(rows.first().ok_or(Refusal::NotFound)?)?;
    let mut event = AuditEvent::new(actions::YEAR_UPDATED, "academic_year", id);
    if old.label != year.label {
        event = event.change("label", json!(old.label), json!(year.label));
    }
    if old.starts_on != year.starts_on {
        event = event.change(
            "starts_on",
            json!(old.starts_on.to_string()),
            json!(year.starts_on.to_string()),
        );
    }
    if old.ends_on != year.ends_on {
        event = event.change(
            "ends_on",
            json!(old.ends_on.to_string()),
            json!(year.ends_on.to_string()),
        );
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(year)
}
