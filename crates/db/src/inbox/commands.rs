use serde_json::Value;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::Refusal;

pub(super) struct Receipt {
    pub id: Uuid,
    pub revision: i32,
    pub replay: bool,
}

/// The inserted reservation and mutation share the request transaction. On refusal the caller
/// rolls that transaction back. A concurrent duplicate waits on the unique index.
pub(super) async fn reserve(
    req: &Request<'_>,
    operation: &str,
    key: Uuid,
    payload: &Value,
    target: Option<Uuid>,
    revision: i32,
) -> Result<Receipt, Refusal> {
    let rows = req.tx.query_typed(
        "INSERT INTO inbox_command_receipts (id, school_id, membership_id, operation, command_key,
                                             request_digest, result_id, result_revision)
         VALUES (app.uuid_v7(), app.current_school_id(), app.current_membership_id(), $1, $2,
                 sha256(convert_to($3::jsonb::text, 'UTF8')), coalesce($4, app.uuid_v7()), $5)
         ON CONFLICT (school_id, membership_id, operation, command_key) DO NOTHING
         RETURNING result_id, result_revision",
        &[(&operation, Type::TEXT), (&key, Type::UUID), (payload, Type::JSONB),
          (&target, Type::UUID), (&revision, Type::INT4)],
    ).await?;
    if let Some(row) = rows.first() {
        return Ok(Receipt {
            id: row.get(0),
            revision: row.get(1),
            replay: false,
        });
    }

    let rows = req.tx.query_typed(
        "SELECT result_id, result_revision, request_digest = sha256(convert_to($3::jsonb::text, 'UTF8'))
         FROM inbox_command_receipts
         WHERE school_id = app.current_school_id() AND membership_id = app.current_membership_id()
           AND operation = $1 AND command_key = $2",
        &[(&operation, Type::TEXT), (&key, Type::UUID), (payload, Type::JSONB)],
    ).await?;
    let row = &rows[0];
    if !row.get::<_, bool>(2) {
        return Err(Refusal::KeyReused);
    }
    Ok(Receipt {
        id: row.get(0),
        revision: row.get(1),
        replay: true,
    })
}
