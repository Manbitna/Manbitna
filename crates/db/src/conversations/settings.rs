//! Per-school opt-in settings for group chat and notice discussions (031 FR-011).

use domain::{Permission, conversations::valid_reason};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::conversations::{Refusal, actions, reserve_receipt};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Settings {
    pub group_chat_enabled: bool,
    pub notice_discussions_enabled: bool,
}

pub fn can_manage(req: &Request<'_>) -> bool {
    req.actor.role.is_office() && req.actor.has_permission(Permission::ManageRoles)
}

pub async fn get(req: &Request<'_>) -> Result<Settings, Refusal> {
    if req.actor.role == domain::Role::Student {
        return Err(Refusal::Forbidden);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT group_chat_enabled, notice_discussions_enabled
             FROM conversation_settings
             WHERE school_id = app.current_school_id()",
            &[],
        )
        .await?;
    Ok(rows.first().map_or_else(Settings::default, |r| Settings {
        group_chat_enabled: r.get(0),
        notice_discussions_enabled: r.get(1),
    }))
}

pub async fn update(
    req: &Request<'_>,
    client_id: Uuid,
    next: Settings,
    reason: &str,
) -> Result<Settings, Refusal> {
    if !can_manage(req) {
        return Err(Refusal::Forbidden);
    }
    if !valid_reason(reason) {
        return Err(Refusal::Invalid);
    }
    let payload = json!([next.group_chat_enabled, next.notice_discussions_enabled, reason.trim()]);
    let receipt = reserve_receipt(
        req,
        client_id,
        "conversations.settings",
        None,
        &payload,
        req.actor.school_id,
    )
    .await?;
    if receipt.replay {
        return get(req).await;
    }

    let previous = get(req).await?;
    req.tx
        .query_typed(
            "INSERT INTO conversation_settings (
                school_id, group_chat_enabled, notice_discussions_enabled, updated_at
             )
             VALUES (app.current_school_id(), $1, $2, now())
             ON CONFLICT (school_id) DO UPDATE SET
                group_chat_enabled = excluded.group_chat_enabled,
                notice_discussions_enabled = excluded.notice_discussions_enabled,
                updated_at = now()",
            &[
                (&next.group_chat_enabled, Type::BOOL),
                (&next.notice_discussions_enabled, Type::BOOL),
            ],
        )
        .await?;

    let event = AuditEvent::new(actions::SETTINGS_UPDATED, "conversation_settings", req.actor.school_id)
        .reason(reason.trim())
        .change(
            "group_chat_enabled",
            json!(previous.group_chat_enabled),
            json!(next.group_chat_enabled),
        )
        .change(
            "notice_discussions_enabled",
            json!(previous.notice_discussions_enabled),
            json!(next.notice_discussions_enabled),
        );
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(next)
}
