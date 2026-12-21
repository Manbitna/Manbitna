//! The director's export (FR-031a, research §9): the notes of a feed filter or a pupil's tab, at most
//! 200, with one `behaviour_note.exported` audit row naming the notes and the purpose, never their
//! text. The app words the CSV.

use uuid::Uuid;

use domain::behaviour::{EXPORT_MAX, REASON_MAX, required_text};

use super::read::{Filter, list};
use super::{NoteRow, Refusal};
use crate::context::Request;

pub const EXPORTED: &str = "behaviour_note.exported";

pub async fn export(req: &Request<'_>, filter: &Filter, purpose: &str, export_id: Uuid) -> Result<Vec<NoteRow>, Refusal> {
    if req.actor.role != domain::Role::Director {
        return Err(Refusal::Forbidden);
    }
    let purpose = required_text(Some(purpose), REASON_MAX).ok_or(Refusal::Invalid("purpose"))?;
    let mut rows = Vec::new();
    let mut page = list(req, &Filter { before: None, ..filter.clone() }).await?;
    loop {
        rows.append(&mut page.rows);
        if rows.len() > EXPORT_MAX {
            return Err(Refusal::TooMany);
        }
        let Some(next) = page.next else { break };
        page = list(req, &Filter { before: Some(next), ..filter.clone() }).await?;
    }
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let event = crate::audit::AuditEvent::new(EXPORTED, "behaviour_note_export", export_id)
        .reason(&purpose)
        .change("note_ids", serde_json::Value::Null, serde_json::json!(ids));
    crate::audit::audit(&req.tx, &req.actor, req.request_id, &event).await?;
    Ok(rows)
}
