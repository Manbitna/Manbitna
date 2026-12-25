//! Insurance status (feature 049; data-model.md `insurance_marks`). Insert-only: the latest mark of
//! a person is their status. Callers check `Action::ManageInsurance` before reading or writing.

use std::collections::HashMap;

use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::audit::{AuditEvent, audit_many};
use crate::context::Request;

pub const SET: &str = "insurance.set";

/// The status of the person `{alias}.{column}` as SQL, for a list's filter.
pub(crate) fn insured_sql(school: &str, person: &str) -> String {
    format!(
        "coalesce((SELECT im.insured FROM insurance_marks im WHERE im.school_id = {school} AND im.person_id = {person} \
         ORDER BY im.set_at DESC, im.id DESC LIMIT 1), false)"
    )
}

/// What a list's row ids are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rows {
    Students,
    Staff,
    Persons,
}

/// The person and status behind a row. Only students and staff can be insured: any other row is
/// absent from the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub person_id: Uuid,
    pub insured: bool,
}

/// The status of each row, keyed by the row's id.
pub async fn statuses(tx: &impl GenericClient, rows: Rows, ids: &[Uuid]) -> Result<HashMap<Uuid, Status>> {
    let (from, person) = match rows {
        Rows::Students => ("students t WHERE t.id = ANY($1)", "t.person_id"),
        Rows::Staff => ("staff t WHERE t.id = ANY($1)", "t.person_id"),
        Rows::Persons => (
            "persons t WHERE t.id = ANY($1) AND (EXISTS (SELECT 1 FROM students s WHERE s.school_id = t.school_id AND s.person_id = t.id) \
             OR EXISTS (SELECT 1 FROM staff f WHERE f.school_id = t.school_id AND f.person_id = t.id))",
            "t.id",
        ),
    };
    let insured = insured_sql("t.school_id", person);
    let found = tx.query_typed(&format!("SELECT t.id, {person}, {insured} FROM {from}"), &[(&ids, Type::UUID_ARRAY)]).await?;
    found.iter().map(|r| Ok((r.try_get(0)?, Status { person_id: r.try_get(1)?, insured: r.try_get(2)? }))).collect()
}

/// Marks the persons, writing only where the status changes, and answers how many changed.
pub async fn set(req: &Request<'_>, persons: &[Uuid], insured: bool) -> Result<usize> {
    let current = insured_sql("p.school_id", "p.id");
    let changed = req
        .tx
        .query_typed(
            &format!(
                "INSERT INTO insurance_marks (id, school_id, person_id, insured, set_by) \
                 SELECT gen_random_uuid(), p.school_id, p.id, $2, $3 FROM persons p \
                  WHERE p.id = ANY($1) AND {current} <> $2 \
                    AND (EXISTS (SELECT 1 FROM students s WHERE s.school_id = p.school_id AND s.person_id = p.id) \
                         OR EXISTS (SELECT 1 FROM staff f WHERE f.school_id = p.school_id AND f.person_id = p.id)) \
                 RETURNING person_id"
            ),
            &[(&persons, Type::UUID_ARRAY), (&insured, Type::BOOL), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let events = changed
        .iter()
        .map(|r| Ok(AuditEvent::new(SET, "person", r.try_get(0)?).change("insured", json!(!insured), json!(insured))))
        .collect::<Result<Vec<_>>>()?;
    audit_many(&req.tx, req, req.request_id, &events).await?;
    Ok(events.len())
}
