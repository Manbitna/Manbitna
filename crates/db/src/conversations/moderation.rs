//! Reporting, moderation actions, and linked corrections (031 FR-006, FR-011, Constitution IV).

use chrono::{DateTime, Utc};
use domain::conversations::{
    ConversationState, ModerationAction, PostKind, valid_post_body, valid_reason,
};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::conversations::access::{eligible_membership_ids, require_access};
use crate::conversations::outbox::enqueue_in_tx;
use crate::conversations::posts::{Post, load_visible_posts};
use crate::conversations::rooms::{ConversationSummary, get_summary};
use crate::conversations::{Refusal, actions, reserve_receipt};

#[derive(Clone, Debug)]
pub struct Report {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub post_id: Uuid,
    pub reason: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub struct CreateReportInput {
    pub client_id: Uuid,
    pub post_id: Uuid,
    pub reason: String,
}

pub struct ActionInput {
    pub client_id: Uuid,
    pub action: ModerationAction,
    pub target_post_id: Option<Uuid>,
    pub moderator_membership_id: Option<Uuid>,
    pub correction_text: Option<String>,
    pub reason: String,
}

pub struct ActionResult {
    pub conversation: ConversationSummary,
    pub post: Option<Post>,
    pub wake_memberships: Vec<Uuid>,
}

pub async fn create_report(
    req: &Request<'_>,
    conversation_id: Uuid,
    input: CreateReportInput,
) -> Result<Report, Refusal> {
    let access = require_access(req, conversation_id).await?;
    if !valid_reason(&input.reason) {
        return Err(Refusal::Invalid);
    }

    let exists = req
        .tx
        .query_typed(
            "SELECT id FROM conversation_posts
             WHERE school_id = app.current_school_id()
               AND conversation_id = $1 AND id = $2
               AND hidden_at IS NULL AND post_pos >= $3",
            &[
                (&conversation_id, Type::UUID),
                (&input.post_id, Type::UUID),
                (&access.history_from_pos, Type::INT8),
            ],
        )
        .await?;
    if exists.is_empty() {
        return Err(Refusal::Missing);
    }

    let payload = json!([input.post_id, input.reason.trim()]);
    let new_id: Uuid = req.tx.query_typed("SELECT app.uuid_v7()", &[]).await?[0].get(0);
    let receipt = reserve_receipt(
        req,
        input.client_id,
        "conversations.report",
        Some(conversation_id),
        &payload,
        new_id,
    )
    .await?;

    if !receipt.replay {
        req.tx
            .query_typed(
                "INSERT INTO conversation_reports (
                    id, school_id, conversation_id, post_id, reporter_membership_id, reason
                 )
                 VALUES ($1, app.current_school_id(), $2, $3, app.current_membership_id(), $4)",
                &[
                    (&receipt.id, Type::UUID),
                    (&conversation_id, Type::UUID),
                    (&input.post_id, Type::UUID),
                    (&input.reason.trim(), Type::TEXT),
                ],
            )
            .await?;
    }

    let row = req
        .tx
        .query_typed(
            "SELECT id, conversation_id, post_id, reason, status, created_at
             FROM conversation_reports
             WHERE school_id = app.current_school_id() AND id = $1",
            &[(&receipt.id, Type::UUID)],
        )
        .await?;
    let row = &row[0];
    Ok(Report {
        id: row.get(0),
        conversation_id: row.get(1),
        post_id: row.get(2),
        reason: row.get(3),
        status: row.get(4),
        created_at: row.get(5),
    })
}

pub async fn list_reports(req: &Request<'_>, conversation_id: Uuid) -> Result<Vec<Report>, Refusal> {
    let access = require_access(req, conversation_id).await?;
    if !access.can_moderate {
        return Err(Refusal::Forbidden);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT id, conversation_id, post_id, reason, status, created_at
             FROM conversation_reports
             WHERE school_id = app.current_school_id()
               AND conversation_id = $1
             ORDER BY (status = 'open') DESC, created_at DESC
             LIMIT 100",
            &[(&conversation_id, Type::UUID)],
        )
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| Report {
            id: r.get(0),
            conversation_id: r.get(1),
            post_id: r.get(2),
            reason: r.get(3),
            status: r.get(4),
            created_at: r.get(5),
        })
        .collect())
}

pub async fn perform_action(
    req: &Request<'_>,
    conversation_id: Uuid,
    input: ActionInput,
    guardian_label: &str,
) -> Result<ActionResult, Refusal> {
    let access = require_access(req, conversation_id).await?;
    if !valid_reason(&input.reason) {
        return Err(Refusal::Invalid);
    }

    // A direct conversation has no moderator and no moderation actions (054).
    if access.kind == domain::conversations::ConversationKind::Direct {
        return Err(Refusal::Forbidden);
    }

    let is_correction = input.action == ModerationAction::Correction;
    if !is_correction && !access.can_moderate {
        // Notice publisher may also close/reopen their own notice discussion.
        let publisher_toggle = access.is_publisher
            && matches!(input.action, ModerationAction::Close | ModerationAction::Reopen);
        if !publisher_toggle {
            return Err(Refusal::Forbidden);
        }
    }

    let payload = json!([
        input.action.as_str(),
        input.target_post_id,
        input.moderator_membership_id,
        input.correction_text.as_deref().map(str::trim),
        input.reason.trim()
    ]);
    let new_id: Uuid = req.tx.query_typed("SELECT app.uuid_v7()", &[]).await?[0].get(0);
    let receipt = reserve_receipt(
        req,
        input.client_id,
        "conversations.action",
        Some(conversation_id),
        &payload,
        new_id,
    )
    .await?;

    if receipt.replay {
        let summary = get_summary(req, conversation_id).await?;
        let post = if is_correction {
            load_visible_posts(
                req,
                conversation_id,
                access.history_from_pos,
                Some(&[receipt.id]),
                guardian_label,
            )
            .await?
            .pop()
        } else {
            None
        };
        return Ok(ActionResult {
            conversation: summary,
            post,
            wake_memberships: vec![],
        });
    }

    // Lock conversation row for monotonic change allocation.
    let _ = req
        .tx
        .query_typed(
            "SELECT id FROM conversations
             WHERE school_id = app.current_school_id() AND id = $1
             FOR UPDATE",
            &[(&conversation_id, Type::UUID)],
        )
        .await?;

    let mut created_post_id: Option<Uuid> = None;
    let change_pos: i64;
    let change_kind: &'static str;
    let mut change_post_id = input.target_post_id;
    let mut audit_action = actions::MODERATED;
    let mut audit_changes = json!({"action": input.action.as_str()});

    match input.action {
        ModerationAction::HidePost => {
            let target_id = input.target_post_id.ok_or(Refusal::Invalid)?;
            let updated = req
                .tx
                .query_typed(
                    "UPDATE conversation_posts
                     SET hidden_at = now(),
                         hidden_by_membership_id = app.current_membership_id(),
                         hidden_reason = $3
                     WHERE school_id = app.current_school_id()
                       AND conversation_id = $1 AND id = $2 AND hidden_at IS NULL
                     RETURNING id",
                    &[
                        (&conversation_id, Type::UUID),
                        (&target_id, Type::UUID),
                        (&input.reason.trim(), Type::TEXT),
                    ],
                )
                .await?;
            if updated.is_empty() {
                return Err(Refusal::Missing);
            }
            // Also clear pin if this hidden post was pinned, and mark open reports reviewed.
            change_pos = req
                .tx
                .query_typed(
                    "UPDATE conversations
                     SET pinned_post_id = CASE WHEN pinned_post_id = $2 THEN NULL ELSE pinned_post_id END,
                         pinned_text = CASE WHEN pinned_post_id = $2 THEN NULL ELSE pinned_text END,
                         last_change_pos = last_change_pos + 1,
                         updated_at = now()
                     WHERE school_id = app.current_school_id() AND id = $1
                     RETURNING last_change_pos",
                    &[(&conversation_id, Type::UUID), (&target_id, Type::UUID)],
                )
                .await?[0]
                .get(0);
            req.tx
                .query_typed(
                    "UPDATE conversation_reports
                     SET status = 'reviewed', reviewed_by_membership_id = app.current_membership_id(),
                         review_note = $3, reviewed_at = now()
                     WHERE school_id = app.current_school_id()
                       AND conversation_id = $1 AND post_id = $2 AND status = 'open'",
                    &[
                        (&conversation_id, Type::UUID),
                        (&target_id, Type::UUID),
                        (&input.reason.trim(), Type::TEXT),
                    ],
                )
                .await?;
            change_kind = "post_hidden";
            audit_changes = json!({"action": "hide_post", "post_id": target_id});
        }
        ModerationAction::PinPost => {
            let target_id = input.target_post_id.ok_or(Refusal::Invalid)?;
            let post_rows = req
                .tx
                .query_typed(
                    "SELECT left(body, 500) FROM conversation_posts
                     WHERE school_id = app.current_school_id()
                       AND conversation_id = $1 AND id = $2 AND hidden_at IS NULL",
                    &[(&conversation_id, Type::UUID), (&target_id, Type::UUID)],
                )
                .await?;
            let snippet: String = post_rows.first().ok_or(Refusal::Missing)?.get(0);
            change_pos = req
                .tx
                .query_typed(
                    "UPDATE conversations
                     SET pinned_post_id = $2, pinned_text = $3,
                         last_change_pos = last_change_pos + 1, updated_at = now()
                     WHERE school_id = app.current_school_id() AND id = $1
                     RETURNING last_change_pos",
                    &[
                        (&conversation_id, Type::UUID),
                        (&target_id, Type::UUID),
                        (&snippet, Type::TEXT),
                    ],
                )
                .await?[0]
                .get(0);
            change_kind = "pin_updated";
            audit_changes = json!({"action": "pin_post", "post_id": target_id});
        }
        ModerationAction::UnpinPost => {
            change_pos = req
                .tx
                .query_typed(
                    "UPDATE conversations
                     SET pinned_post_id = NULL, pinned_text = NULL,
                         last_change_pos = last_change_pos + 1, updated_at = now()
                     WHERE school_id = app.current_school_id() AND id = $1
                     RETURNING last_change_pos",
                    &[(&conversation_id, Type::UUID)],
                )
                .await?[0]
                .get(0);
            change_kind = "pin_updated";
            change_post_id = None;
        }
        ModerationAction::Close | ModerationAction::Reopen | ModerationAction::Archive => {
            let next_state = match input.action {
                ModerationAction::Close => ConversationState::Closed,
                ModerationAction::Reopen => {
                    if !access.moderator_active {
                        return Err(Refusal::Conflict);
                    }
                    ConversationState::Active
                }
                ModerationAction::Archive => ConversationState::Archived,
                _ => unreachable!(),
            };
            change_pos = req
                .tx
                .query_typed(
                    "UPDATE conversations
                     SET state = $2, last_change_pos = last_change_pos + 1, updated_at = now()
                     WHERE school_id = app.current_school_id() AND id = $1
                     RETURNING last_change_pos",
                    &[(&conversation_id, Type::UUID), (&next_state.as_str(), Type::TEXT)],
                )
                .await?[0]
                .get(0);
            change_kind = "state_changed";
            change_post_id = None;
            audit_changes = json!({"state": [access.state.as_str(), next_state.as_str()]});
        }
        ModerationAction::AssignModerator => {
            let new_mod = input.moderator_membership_id.ok_or(Refusal::Invalid)?;
            let valid_staff = req
                .tx
                .query_typed(
                    "SELECT m.id FROM memberships m
                     JOIN schools s ON s.id = m.school_id
                     WHERE m.school_id = app.current_school_id() AND m.id = $1
                       AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
                       AND m.status = 'active'
                       AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE s.timezone)::date",
                    &[(&new_mod, Type::UUID)],
                )
                .await?;
            if valid_staff.is_empty() {
                return Err(Refusal::Invalid);
            }
            change_pos = req
                .tx
                .query_typed(
                    "UPDATE conversations
                     SET moderator_membership_id = $2,
                         state = CASE WHEN state = 'paused' THEN 'active' ELSE state END,
                         access_generation = access_generation + 1,
                         last_change_pos = last_change_pos + 1,
                         updated_at = now()
                     WHERE school_id = app.current_school_id() AND id = $1
                     RETURNING last_change_pos",
                    &[(&conversation_id, Type::UUID), (&new_mod, Type::UUID)],
                )
                .await?[0]
                .get(0);
            change_kind = "moderator_changed";
            change_post_id = None;
            audit_changes = json!({"moderator_membership_id": [access.moderator_membership_id, new_mod]});
        }
        ModerationAction::Correction => {
            let target_id = input.target_post_id.ok_or(Refusal::Invalid)?;
            let text = input.correction_text.as_deref().unwrap_or("").trim();
            if !valid_post_body(text) {
                return Err(Refusal::Invalid);
            }
            let target_rows = req
                .tx
                .query_typed(
                    "SELECT author_membership_id FROM conversation_posts
                     WHERE school_id = app.current_school_id()
                       AND conversation_id = $1 AND id = $2
                       AND hidden_at IS NULL AND post_pos >= $3",
                    &[
                        (&conversation_id, Type::UUID),
                        (&target_id, Type::UUID),
                        (&access.history_from_pos, Type::INT8),
                    ],
                )
                .await?;
            let orig_author: Uuid = target_rows.first().ok_or(Refusal::Missing)?.get(0);
            if orig_author != req.actor.membership_id && !access.can_moderate {
                return Err(Refusal::Forbidden);
            }
            if access.state != ConversationState::Active && !access.can_moderate {
                return Err(Refusal::Closed);
            }

            let pos_row = req
                .tx
                .query_typed(
                    "UPDATE conversations
                     SET last_post_pos = last_post_pos + 1,
                         last_change_pos = last_change_pos + 1,
                         updated_at = now()
                     WHERE school_id = app.current_school_id() AND id = $1
                     RETURNING last_post_pos, last_change_pos",
                    &[(&conversation_id, Type::UUID)],
                )
                .await?;
            let post_pos: i64 = pos_row[0].get(0);
            change_pos = pos_row[0].get(1);

            let author_name: String = req
                .tx
                .query_typed(
                    "SELECT coalesce(name_ar, name_latin, '') FROM persons
                     WHERE school_id = app.current_school_id() AND id = app.current_person_id()",
                    &[],
                )
                .await?[0]
                .get(0);
            let body_norm = arabic::normalise(text);
            req.tx
                .query_typed(
                    "INSERT INTO conversation_posts (
                        id, school_id, conversation_id, post_pos, kind,
                        author_membership_id, author_role, author_name_snapshot,
                        corrects_post_id, body, body_norm
                     )
                     VALUES ($1, app.current_school_id(), $2, $3, $4,
                             app.current_membership_id(), app.current_actor_role()::role, $5,
                             $6, $7, $8)",
                    &[
                        (&receipt.id, Type::UUID),
                        (&conversation_id, Type::UUID),
                        (&post_pos, Type::INT8),
                        (&PostKind::Correction.as_str(), Type::TEXT),
                        (&author_name, Type::TEXT),
                        (&target_id, Type::UUID),
                        (&text, Type::TEXT),
                        (&body_norm, Type::TEXT),
                    ],
                )
                .await?;
            created_post_id = Some(receipt.id);
            change_post_id = Some(receipt.id);
            change_kind = "post_corrected";
            audit_action = actions::CORRECTED;
            audit_changes = json!({"corrects_post_id": target_id, "correction_post_id": receipt.id});
        }
    }

    req.tx
        .query_typed(
            "INSERT INTO conversation_changes (school_id, conversation_id, change_pos, change_kind, post_id)
             VALUES (app.current_school_id(), $1, $2, $3, $4)",
            &[
                (&conversation_id, Type::UUID),
                (&change_pos, Type::INT8),
                (&change_kind, Type::TEXT),
                (&change_post_id, Type::UUID),
            ],
        )
        .await?;

    req.tx
        .query_typed(
            "INSERT INTO conversation_moderation_events (
                id, school_id, conversation_id, action, target_post_id, actor_membership_id, reason
             )
             VALUES (app.uuid_v7(), app.current_school_id(), $1, $2, $3, app.current_membership_id(), $4)",
            &[
                (&conversation_id, Type::UUID),
                (&input.action.as_str(), Type::TEXT),
                (&change_post_id, Type::UUID),
                (&input.reason.trim(), Type::TEXT),
            ],
        )
        .await?;

    let event = AuditEvent {
        action: audit_action.to_string(),
        entity_type: "conversation".to_string(),
        entity_id: conversation_id,
        reason: Some(input.reason.trim().to_string()),
        changes: audit_changes,
    };
    audit(&req.tx, req, req.request_id, &event).await?;

    enqueue_in_tx(&req.tx, conversation_id, change_pos).await?;
    let wake_memberships =
        eligible_membership_ids(&req.tx, conversation_id, false, Some(req.actor.membership_id), 50)
            .await?;

    let summary = get_summary(req, conversation_id).await?;
    let post = match created_post_id {
        Some(pid) => load_visible_posts(
            req,
            conversation_id,
            access.history_from_pos,
            Some(&[pid]),
            guardian_label,
        )
        .await?
        .pop(),
        None => None,
    };

    Ok(ActionResult {
        conversation: summary,
        post,
        wake_memberships,
    })
}
