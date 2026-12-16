//! Terms (feature 003 T026; data-model.md `Term`, FR-001).
//!
//! A term lies inside its academic year (checked here on save), never overlaps another term of the
//! school (the exclusion constraint `terms_no_overlap`), and cannot be moved away from a taught
//! session of one of its groups (research R12).

use chrono::NaiveDate;
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions, classify, years};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// A term. `ends_on` is exclusive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub id: Uuid,
    pub academic_year_id: Uuid,
    pub label: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

/// What a person typed for a term, already checked by `domain::calendar`.
#[derive(Clone, Debug)]
pub struct TermInput {
    pub label: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

const COLUMNS: &str = "id, academic_year_id, label, starts_on, ends_on";

fn from_row(r: &tokio_postgres::Row) -> Result<Term> {
    Ok(Term {
        id: r.try_get(0)?,
        academic_year_id: r.try_get(1)?,
        label: r.try_get(2)?,
        starts_on: r.try_get(3)?,
        ends_on: r.try_get(4)?,
    })
}

/// The school's terms, oldest first.
pub async fn list(tx: &impl GenericClient) -> Result<Vec<Term>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM terms ORDER BY starts_on, label"),
            &[],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

/// One term.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<Term>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM terms WHERE id = $1"),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first().map(from_row).transpose()
}

/// Adds a term to a year (`term.created`).
pub async fn create(
    req: &Request<'_>,
    id: Uuid,
    year_id: Uuid,
    input: &TermInput,
) -> Outcome<Term> {
    let year = years::get(&req.tx, year_id)
        .await?
        .ok_or(Refusal::NotFound)?;
    if !domain::calendar::range_inside(input.starts_on, input.ends_on, year.starts_on, year.ends_on)
    {
        return Err(Refusal::TermOutsideYear);
    }
    let rows = req
        .tx
        .query_typed(
            &format!(
                "INSERT INTO terms (id, school_id, academic_year_id, label, starts_on, ends_on) \
                 VALUES ($1, $2, $3, $4, $5, $6) RETURNING {COLUMNS}"
            ),
            &[
                (&id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&year_id, Type::UUID),
                (&input.label, Type::TEXT),
                (&input.starts_on, Type::DATE),
                (&input.ends_on, Type::DATE),
            ],
        )
        .await
        .map_err(|e| classify(e, "label", "label"))?;
    let term = from_row(&rows[0])?;
    let event = AuditEvent::new(actions::TERM_CREATED, "term", id)
        .change(
            "academic_year_id",
            serde_json::Value::Null,
            json!(year_id.to_string()),
        )
        .change("label", serde_json::Value::Null, json!(term.label))
        .change(
            "starts_on",
            serde_json::Value::Null,
            json!(term.starts_on.to_string()),
        )
        .change(
            "ends_on",
            serde_json::Value::Null,
            json!(term.ends_on.to_string()),
        );
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(term)
}

/// Changes a term (`term.updated`). The new dates stay inside the year, and no taught session of a
/// group of the term may fall outside them (research R12). Nothing is written when nothing changed.
pub async fn update(req: &Request<'_>, id: Uuid, input: &TermInput) -> Outcome<Term> {
    let old = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if old.label == input.label && old.starts_on == input.starts_on && old.ends_on == input.ends_on
    {
        return Ok(old);
    }
    let year = years::get(&req.tx, old.academic_year_id)
        .await?
        .ok_or(Refusal::NotFound)?;
    if !domain::calendar::range_inside(input.starts_on, input.ends_on, year.starts_on, year.ends_on)
    {
        return Err(Refusal::TermOutsideYear);
    }
    let taught = req
        .tx
        .query_typed(
            "SELECT 1 FROM sessions s JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
              WHERE g.term_id = $1 AND s.status = 'taught' \
                AND (s.session_date < $2 OR s.session_date >= $3) LIMIT 1",
            &[(&id, Type::UUID), (&input.starts_on, Type::DATE), (&input.ends_on, Type::DATE)],
        )
        .await?;
    if !taught.is_empty() {
        return Err(Refusal::TermHasTaughtSessions);
    }
    let rows = req
        .tx
        .query_typed(
            &format!("UPDATE terms SET label = $2, starts_on = $3, ends_on = $4 WHERE id = $1 RETURNING {COLUMNS}"),
            &[
                (&id, Type::UUID),
                (&input.label, Type::TEXT),
                (&input.starts_on, Type::DATE),
                (&input.ends_on, Type::DATE),
            ],
        )
        .await
        .map_err(|e| classify(e, "label", "label"))?;
    let term = from_row(rows.first().ok_or(Refusal::NotFound)?)?;
    let mut event = AuditEvent::new(actions::TERM_UPDATED, "term", id);
    if old.label != term.label {
        event = event.change("label", json!(old.label), json!(term.label));
    }
    if old.starts_on != term.starts_on {
        event = event.change(
            "starts_on",
            json!(old.starts_on.to_string()),
            json!(term.starts_on.to_string()),
        );
    }
    if old.ends_on != term.ends_on {
        event = event.change(
            "ends_on",
            json!(old.ends_on.to_string()),
            json!(term.ends_on.to_string()),
        );
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(term)
}
