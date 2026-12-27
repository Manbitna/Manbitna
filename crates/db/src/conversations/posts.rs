//! Posts, notice questions/answers, quoted replies, polls, votes, participation, and cursor sync
//! (031 FR-002–003, FR-005, FR-009–011).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use domain::Role;
use domain::conversations::{
    ChangeCursor, ConversationKind, ConversationState, MAX_CHANGE_PAGE, PostKind, VoteKind,
    format_author_label, normalise_poll_options, valid_post_body,
};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::conversations::direct;
use crate::conversations::access::{
    eligible_membership_ids, enforce_active_moderator, require_access,
};
use crate::conversations::outbox::enqueue_in_tx;
use crate::conversations::rooms::{ConversationSummary, get_summary};
use crate::conversations::{Refusal, reserve_receipt, settings};

#[derive(Clone, Debug)]
pub struct PollOptionSummary {
    pub id: Uuid,
    pub index: i16,
    pub label: String,
    pub votes: i64,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct QuotedPostPreview {
    pub post_id: Uuid,
    pub author_label: String,
    pub body: String,
}

#[derive(Clone, Debug)]
pub struct Post {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub post_pos: i64,
    pub kind: PostKind,
    pub author_label: String,
    pub author_role: Role,
    pub is_own: bool,
    pub parent_post_id: Option<Uuid>,
    pub quoted_post: Option<QuotedPostPreview>,
    pub corrects_post_id: Option<Uuid>,
    pub is_official_answer: bool,
    pub body: String,
    pub useful_count: i64,
    pub useful_voted: bool,
    pub like_count: i64,
    pub liked: bool,
    pub poll_options: Vec<PollOptionSummary>,
    pub hidden: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct ChangeEvent {
    pub change_pos: i64,
    pub change_kind: String,
    pub post_id: Option<Uuid>,
    pub recorded_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct ChangesPage {
    pub conversation: ConversationSummary,
    pub posts: Vec<Post>,
    pub changes: Vec<ChangeEvent>,
    pub next_cursor: Option<ChangeCursor>,
    pub has_more: bool,
    pub reset_required: bool,
}

pub struct CreatePostInput {
    pub client_id: Uuid,
    pub text: String,
    pub parent_post_id: Option<Uuid>,
    pub quoted_post_id: Option<Uuid>,
    pub poll_options: Option<Vec<String>>,
}

pub struct CreatedPost {
    pub post: Post,
    pub wake_memberships: Vec<Uuid>,
}

#[derive(Clone, Debug)]
pub struct ParticipationState {
    pub last_read_pos: i64,
    pub muted: bool,
}

pub struct VoteInput {
    pub client_id: Uuid,
    pub vote_kind: VoteKind,
    pub active: Option<bool>,
    pub poll_option_id: Option<Uuid>,
}

#[derive(Clone, Debug)]
pub struct VoteResult {
    pub post_id: Uuid,
    pub useful_count: i64,
    pub useful_voted: bool,
    pub like_count: i64,
    pub liked: bool,
    pub poll_options: Vec<PollOptionSummary>,
    pub wake_memberships: Vec<Uuid>,
}

pub async fn get_changes(
    req: &Request<'_>,
    conversation_id: Uuid,
    since: Option<ChangeCursor>,
    limit: usize,
    guardian_label: &str,
) -> Result<ChangesPage, Refusal> {
    let access = require_access(req, conversation_id).await?;
    let _ = enforce_active_moderator(req, &access).await?;
    let summary = get_summary(req, conversation_id).await?;
    let page_size = limit.clamp(1, MAX_CHANGE_PAGE) as i64;

    if let Some(c) = since
        && !c.matches_scope(
            req.actor.school_id,
            req.actor.membership_id,
            req.actor.role,
            conversation_id,
            access.access_generation,
        )
    {
        return Ok(ChangesPage {
            conversation: summary,
            posts: vec![],
            changes: vec![],
            next_cursor: None,
            has_more: false,
            reset_required: true,
        });
    }

    let since_pos = since.map_or(0, |c| c.change_pos);
    let change_rows = req
        .tx
        .query_typed(
            "SELECT change_pos, change_kind, post_id, recorded_at
             FROM conversation_changes
             WHERE school_id = app.current_school_id()
               AND conversation_id = $1
               AND change_pos > $2
             ORDER BY change_pos ASC
             LIMIT $3",
            &[
                (&conversation_id, Type::UUID),
                (&since_pos, Type::INT8),
                (&(page_size + 1), Type::INT8),
            ],
        )
        .await?;

    let has_more = change_rows.len() as i64 > page_size;
    let changes: Vec<ChangeEvent> = change_rows
        .into_iter()
        .take(page_size as usize)
        .map(|r| ChangeEvent {
            change_pos: r.get(0),
            change_kind: r.get(1),
            post_id: r.get(2),
            recorded_at: r.get(3),
        })
        .collect();

    let next_pos = changes
        .last()
        .map_or(since_pos.max(access.last_change_pos), |c| c.change_pos);

    let posts = if since.is_none() {
        load_visible_posts(req, conversation_id, access.history_from_pos, None, guardian_label).await?
    } else {
        let mut post_ids: Vec<Uuid> = changes.iter().filter_map(|c| c.post_id).collect();
        post_ids.sort_unstable();
        post_ids.dedup();
        if post_ids.is_empty() {
            vec![]
        } else {
            load_visible_posts(
                req,
                conversation_id,
                access.history_from_pos,
                Some(&post_ids),
                guardian_label,
            )
            .await?
        }
    };

    let next_cursor = Some(ChangeCursor {
        school_id: req.actor.school_id,
        membership_id: req.actor.membership_id,
        conversation_id,
        role: req.actor.role,
        access_generation: access.access_generation,
        change_pos: next_pos,
    });

    Ok(ChangesPage {
        conversation: summary,
        posts,
        changes,
        next_cursor,
        has_more,
        reset_required: false,
    })
}

pub async fn create_post(
    req: &Request<'_>,
    conversation_id: Uuid,
    input: CreatePostInput,
    guardian_label: &str,
) -> Result<CreatedPost, Refusal> {
    let access = require_access(req, conversation_id).await?;
    let effective_state = enforce_active_moderator(req, &access).await?;

    // Determine post kind strictly from conversation kind & request fields.
    let kind = match access.kind {
        ConversationKind::NoticeDiscussion => {
            if input.poll_options.is_some() || input.quoted_post_id.is_some() {
                return Err(Refusal::Invalid);
            }
            if input.parent_post_id.is_some() {
                PostKind::Answer
            } else {
                PostKind::Question
            }
        }
        ConversationKind::GroupRoom => {
            if input.parent_post_id.is_some() {
                return Err(Refusal::Invalid);
            }
            if input.poll_options.is_some() {
                PostKind::Poll
            } else {
                PostKind::Message
            }
        }
        ConversationKind::Direct => {
            if input.parent_post_id.is_some() || input.poll_options.is_some() {
                return Err(Refusal::Invalid);
            }
            PostKind::Message
        }
    };

    if !kind.allowed_in(access.kind) || !valid_post_body(&input.text) {
        return Err(Refusal::Invalid);
    }

    let poll_options = match &input.poll_options {
        Some(raw) => Some(normalise_poll_options(raw).ok_or(Refusal::Invalid)?),
        None => None,
    };

    let payload = json!([
        kind.as_str(),
        input.text.trim(),
        input.parent_post_id,
        input.quoted_post_id,
        poll_options
    ]);
    let new_id = req
        .tx
        .query_typed("SELECT app.uuid_v7()", &[])
        .await?[0]
        .get::<_, Uuid>(0);
    let receipt = reserve_receipt(
        req,
        input.client_id,
        "conversations.create_post",
        Some(conversation_id),
        &payload,
        new_id,
    )
    .await?;

    if receipt.replay {
        let mut posts = load_visible_posts(
            req,
            conversation_id,
            access.history_from_pos,
            Some(&[receipt.id]),
            guardian_label,
        )
        .await?;
        let post = posts.pop().ok_or(Refusal::Missing)?;
        return Ok(CreatedPost {
            post,
            wake_memberships: vec![],
        });
    }

    // Enforce open state and school opt-in flag after replay check so valid replays still succeed
    // only while access holds, whereas new writes obey current closure/settings.
    if effective_state != ConversationState::Active {
        return Err(Refusal::Closed);
    }
    let cfg = settings::get(req).await?;
    let enabled = match access.kind {
        ConversationKind::GroupRoom => cfg.group_chat_enabled,
        ConversationKind::NoticeDiscussion => cfg.notice_discussions_enabled,
        // FR-012: no school switch; FR-005: who may still write is re-checked at every send.
        ConversationKind::Direct => {
            if !direct::may_converse(req, &direct::peer(req, conversation_id).await?).await? {
                return Err(Refusal::Forbidden);
            }
            true
        }
    };
    if !enabled {
        return Err(Refusal::Disabled);
    }

    // Lock the conversation row for monotonic post_pos and change_pos allocation.
    let locked = req
        .tx
        .query_typed(
            "SELECT state FROM conversations
             WHERE school_id = app.current_school_id() AND id = $1
             FOR UPDATE",
            &[(&conversation_id, Type::UUID)],
        )
        .await?;
    let locked_state = locked
        .first()
        .and_then(|r| ConversationState::parse(r.get::<_, &str>(0)))
        .ok_or(Refusal::Missing)?;
    if locked_state != ConversationState::Active {
        return Err(Refusal::Closed);
    }

    // Verify parent question (one-level depth) or quoted post (same conversation, visible, >= floor).
    if let Some(parent_id) = input.parent_post_id {
        let ok = req
            .tx
            .query_typed(
                "SELECT id FROM conversation_posts
                 WHERE school_id = app.current_school_id()
                   AND conversation_id = $1 AND id = $2
                   AND kind = 'question' AND hidden_at IS NULL",
                &[(&conversation_id, Type::UUID), (&parent_id, Type::UUID)],
            )
            .await?;
        if ok.is_empty() {
            return Err(Refusal::Invalid);
        }
    }
    if let Some(quoted_id) = input.quoted_post_id {
        let ok = req
            .tx
            .query_typed(
                "SELECT id FROM conversation_posts
                 WHERE school_id = app.current_school_id()
                   AND conversation_id = $1 AND id = $2
                   AND hidden_at IS NULL AND post_pos >= $3",
                &[
                    (&conversation_id, Type::UUID),
                    (&quoted_id, Type::UUID),
                    (&access.history_from_pos, Type::INT8),
                ],
            )
            .await?;
        if ok.is_empty() {
            return Err(Refusal::Invalid);
        }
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
    let change_pos: i64 = pos_row[0].get(1);

    let author_name: String = req
        .tx
        .query_typed(
            "SELECT coalesce(name_ar, name_latin, '') FROM persons
             WHERE school_id = app.current_school_id() AND id = app.current_person_id()",
            &[],
        )
        .await?[0]
        .get(0);
    let trimmed = input.text.trim();
    let body_norm = arabic::normalise(trimmed);
    let is_official = kind == PostKind::Answer && access.is_publisher;

    req.tx
        .query_typed(
            "INSERT INTO conversation_posts (
                id, school_id, conversation_id, post_pos, kind,
                author_membership_id, author_role, author_name_snapshot,
                parent_post_id, quoted_post_id, is_official_answer, body, body_norm
             )
             VALUES ($1, app.current_school_id(), $2, $3, $4,
                     app.current_membership_id(), app.current_actor_role()::role, $5,
                     $6, $7, $8, $9, $10)",
            &[
                (&receipt.id, Type::UUID),
                (&conversation_id, Type::UUID),
                (&post_pos, Type::INT8),
                (&kind.as_str(), Type::TEXT),
                (&author_name, Type::TEXT),
                (&input.parent_post_id, Type::UUID),
                (&input.quoted_post_id, Type::UUID),
                (&is_official, Type::BOOL),
                (&trimmed, Type::TEXT),
                (&body_norm, Type::TEXT),
            ],
        )
        .await?;

    if let Some(opts) = &poll_options {
        for (idx, label) in opts.iter().enumerate() {
            req.tx
                .query_typed(
                    "INSERT INTO conversation_poll_options (id, school_id, post_id, option_index, label)
                     VALUES (app.uuid_v7(), app.current_school_id(), $1, $2, $3)",
                    &[
                        (&receipt.id, Type::UUID),
                        (&(idx as i16), Type::INT2),
                        (label, Type::TEXT),
                    ],
                )
                .await?;
        }
    }

    req.tx
        .query_typed(
            "INSERT INTO conversation_changes (school_id, conversation_id, change_pos, change_kind, post_id)
             VALUES (app.current_school_id(), $1, $2, 'post_created', $3)",
            &[
                (&conversation_id, Type::UUID),
                (&change_pos, Type::INT8),
                (&receipt.id, Type::UUID),
            ],
        )
        .await?;

    // Advance author's own read marker so their own post does not count as unread.
    req.tx
        .query_typed(
            "INSERT INTO conversation_participation (
                school_id, conversation_id, membership_id, last_read_pos, muted, updated_at
             )
             VALUES (app.current_school_id(), $1, app.current_membership_id(), $2, false, now())
             ON CONFLICT (school_id, conversation_id, membership_id) DO UPDATE SET
                last_read_pos = GREATEST(conversation_participation.last_read_pos, excluded.last_read_pos),
                updated_at = now()",
            &[(&conversation_id, Type::UUID), (&post_pos, Type::INT8)],
        )
        .await?;

    enqueue_in_tx(&req.tx, conversation_id, change_pos).await?;

    let wake_memberships =
        eligible_membership_ids(&req.tx, conversation_id, false, Some(req.actor.membership_id), 50)
            .await?;

    let mut posts = load_visible_posts(
        req,
        conversation_id,
        access.history_from_pos,
        Some(&[receipt.id]),
        guardian_label,
    )
    .await?;
    let post = posts.pop().ok_or(Refusal::Missing)?;

    Ok(CreatedPost {
        post,
        wake_memberships,
    })
}

pub async fn update_participation(
    req: &Request<'_>,
    conversation_id: Uuid,
    last_read_pos: Option<i64>,
    muted: Option<bool>,
) -> Result<ParticipationState, Refusal> {
    let access = require_access(req, conversation_id).await?;
    let clamped_read = last_read_pos.map(|p| p.clamp(0, access.last_post_pos));

    let row = req
        .tx
        .query_typed(
            "INSERT INTO conversation_participation (
                school_id, conversation_id, membership_id, last_read_pos, muted, push_opted_in, updated_at
             )
             VALUES (
                app.current_school_id(), $1, app.current_membership_id(),
                coalesce($2, 0), coalesce($3, false), coalesce(NOT $3, false), now()
             )
             ON CONFLICT (school_id, conversation_id, membership_id) DO UPDATE SET
                last_read_pos = CASE
                    WHEN $2::bigint IS NULL THEN conversation_participation.last_read_pos
                    ELSE GREATEST(conversation_participation.last_read_pos, $2)
                END,
                muted = coalesce($3, conversation_participation.muted),
                push_opted_in = coalesce(NOT $3, conversation_participation.push_opted_in),
                updated_at = now()
             RETURNING last_read_pos, muted OR ($4 AND NOT push_opted_in)",
            &[
                (&conversation_id, Type::UUID),
                (&clamped_read, Type::INT8),
                (&muted, Type::BOOL),
                (&(access.kind == ConversationKind::NoticeDiscussion), Type::BOOL),
            ],
        )
        .await?;
    Ok(ParticipationState {
        last_read_pos: row[0].get(0),
        muted: row[0].get(1),
    })
}

pub async fn vote(
    req: &Request<'_>,
    conversation_id: Uuid,
    post_id: Uuid,
    input: VoteInput,
) -> Result<VoteResult, Refusal> {
    let access = require_access(req, conversation_id).await?;
    let effective_state = enforce_active_moderator(req, &access).await?;

    let post_rows = req
        .tx
        .query_typed(
            "SELECT kind FROM conversation_posts
             WHERE school_id = app.current_school_id()
               AND conversation_id = $1 AND id = $2
               AND hidden_at IS NULL AND post_pos >= $3",
            &[
                (&conversation_id, Type::UUID),
                (&post_id, Type::UUID),
                (&access.history_from_pos, Type::INT8),
            ],
        )
        .await?;
    let post_kind = post_rows
        .first()
        .and_then(|r| PostKind::parse(r.get::<_, &str>(0)))
        .ok_or(Refusal::Missing)?;

    match (input.vote_kind, post_kind, access.kind) {
        (VoteKind::Useful, PostKind::Question, ConversationKind::NoticeDiscussion) => {}
        (VoteKind::Like, PostKind::Message | PostKind::Poll | PostKind::Correction, ConversationKind::GroupRoom) => {}
        (VoteKind::Poll, PostKind::Poll, ConversationKind::GroupRoom) => {
            if effective_state != ConversationState::Active {
                return Err(Refusal::Closed);
            }
            let opt_id = input.poll_option_id.ok_or(Refusal::Invalid)?;
            let exists = req
                .tx
                .query_typed(
                    "SELECT id FROM conversation_poll_options
                     WHERE school_id = app.current_school_id() AND post_id = $1 AND id = $2",
                    &[(&post_id, Type::UUID), (&opt_id, Type::UUID)],
                )
                .await?;
            if exists.is_empty() {
                return Err(Refusal::Invalid);
            }
        }
        _ => return Err(Refusal::Invalid),
    }

    let active = input.active.unwrap_or(true);
    let payload = json!([post_id, input.vote_kind.as_str(), active, input.poll_option_id]);
    let receipt = reserve_receipt(
        req,
        input.client_id,
        "conversations.vote",
        Some(conversation_id),
        &payload,
        post_id,
    )
    .await?;

    let mut wake_memberships = vec![];
    if !receipt.replay {
        let change_pos: i64 = req
            .tx
            .query_typed(
                "UPDATE conversations
                 SET last_change_pos = last_change_pos + 1
                 WHERE school_id = app.current_school_id() AND id = $1
                 RETURNING last_change_pos",
                &[(&conversation_id, Type::UUID)],
            )
            .await?[0]
            .get(0);

        let opt_for_db = if input.vote_kind == VoteKind::Poll && active {
            input.poll_option_id
        } else {
            None
        };
        req.tx
            .query_typed(
                "INSERT INTO conversation_votes (
                    school_id, conversation_id, post_id, membership_id, vote_kind,
                    poll_option_id, active, updated_at
                 )
                 VALUES (app.current_school_id(), $1, $2, app.current_membership_id(), $3, $4, $5, now())
                 ON CONFLICT (school_id, post_id, membership_id, vote_kind) DO UPDATE SET
                    poll_option_id = excluded.poll_option_id,
                    active = excluded.active,
                    updated_at = now()",
                &[
                    (&conversation_id, Type::UUID),
                    (&post_id, Type::UUID),
                    (&input.vote_kind.as_str(), Type::TEXT),
                    (&opt_for_db, Type::UUID),
                    (&active, Type::BOOL),
                ],
            )
            .await?;

        let change_kind = if input.vote_kind == VoteKind::Poll {
            "poll_updated"
        } else {
            "vote_updated"
        };
        req.tx
            .query_typed(
                "INSERT INTO conversation_changes (school_id, conversation_id, change_pos, change_kind, post_id)
                 VALUES (app.current_school_id(), $1, $2, $3, $4)",
                &[
                    (&conversation_id, Type::UUID),
                    (&change_pos, Type::INT8),
                    (&change_kind, Type::TEXT),
                    (&post_id, Type::UUID),
                ],
            )
            .await?;
        enqueue_in_tx(&req.tx, conversation_id, change_pos).await?;
        wake_memberships =
            eligible_membership_ids(&req.tx, conversation_id, false, Some(req.actor.membership_id), 50)
                .await?;
    }

    let aggregates = load_post_aggregates(req, conversation_id, &[post_id]).await?;
    let agg = aggregates.get(&post_id);
    Ok(VoteResult {
        post_id,
        useful_count: agg.map_or(0, |a| a.useful_count),
        useful_voted: agg.is_some_and(|a| a.useful_voted),
        like_count: agg.map_or(0, |a| a.like_count),
        liked: agg.is_some_and(|a| a.liked),
        poll_options: agg.map_or_else(Vec::new, |a| a.poll_options.clone()),
        wake_memberships,
    })
}

pub(crate) struct PostAggregates {
    pub useful_count: i64,
    pub useful_voted: bool,
    pub like_count: i64,
    pub liked: bool,
    pub poll_options: Vec<PollOptionSummary>,
}

pub(crate) async fn load_post_aggregates(
    req: &Request<'_>,
    conversation_id: Uuid,
    post_ids: &[Uuid],
) -> Result<HashMap<Uuid, PostAggregates>, Refusal> {
    let mut map: HashMap<Uuid, PostAggregates> = HashMap::new();
    if post_ids.is_empty() {
        return Ok(map);
    }

    let vote_rows = req
        .tx
        .query_typed(
            "SELECT post_id,
                    count(*) FILTER (WHERE vote_kind = 'useful' AND active) AS useful_count,
                    bool_or(vote_kind = 'useful' AND active AND membership_id = app.current_membership_id()) AS useful_voted,
                    count(*) FILTER (WHERE vote_kind = 'like' AND active) AS like_count,
                    bool_or(vote_kind = 'like' AND active AND membership_id = app.current_membership_id()) AS liked
             FROM conversation_votes
             WHERE school_id = app.current_school_id()
               AND conversation_id = $1
               AND post_id = ANY($2::uuid[])
             GROUP BY post_id",
            &[(&conversation_id, Type::UUID), (&post_ids, Type::UUID_ARRAY)],
        )
        .await?;
    for r in vote_rows {
        let pid: Uuid = r.get(0);
        map.insert(
            pid,
            PostAggregates {
                useful_count: r.get(1),
                useful_voted: r.get::<_, Option<bool>>(2).unwrap_or(false),
                like_count: r.get(3),
                liked: r.get::<_, Option<bool>>(4).unwrap_or(false),
                poll_options: vec![],
            },
        );
    }

    let poll_rows = req
        .tx
        .query_typed(
            "SELECT o.post_id, o.id, o.option_index, o.label,
                    count(v.membership_id) FILTER (WHERE v.active) AS votes,
                    coalesce(bool_or(v.active AND v.membership_id = app.current_membership_id()), false) AS selected
             FROM conversation_poll_options o
             LEFT JOIN conversation_votes v
               ON v.school_id = o.school_id AND v.post_id = o.post_id
              AND v.vote_kind = 'poll' AND v.poll_option_id = o.id
             WHERE o.school_id = app.current_school_id()
               AND o.post_id = ANY($1::uuid[])
             GROUP BY o.post_id, o.id, o.option_index, o.label
             ORDER BY o.post_id, o.option_index",
            &[(&post_ids, Type::UUID_ARRAY)],
        )
        .await?;
    for r in poll_rows {
        let pid: Uuid = r.get(0);
        let entry = map.entry(pid).or_insert_with(|| PostAggregates {
            useful_count: 0,
            useful_voted: false,
            like_count: 0,
            liked: false,
            poll_options: vec![],
        });
        entry.poll_options.push(PollOptionSummary {
            id: r.get(1),
            index: r.get(2),
            label: r.get(3),
            votes: r.get(4),
            selected: r.get(5),
        });
    }

    Ok(map)
}

pub(crate) async fn load_visible_posts(
    req: &Request<'_>,
    conversation_id: Uuid,
    history_from_pos: i64,
    only_ids: Option<&[Uuid]>,
    guardian_label: &str,
) -> Result<Vec<Post>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT p.id, p.conversation_id, p.post_pos, p.kind,
                    p.author_membership_id, p.author_role::text, p.author_name_snapshot,
                    p.parent_post_id, p.quoted_post_id, p.corrects_post_id,
                    p.is_official_answer, p.body, p.hidden_at IS NOT NULL AS hidden, p.created_at,
                    q.id AS q_id, q.author_role::text AS q_role, q.author_name_snapshot AS q_name, q.body AS q_body
             FROM conversation_posts p
             LEFT JOIN conversation_posts q
               ON q.school_id = p.school_id AND q.id = p.quoted_post_id
              AND q.hidden_at IS NULL AND q.post_pos >= $2
             WHERE p.school_id = app.current_school_id()
               AND p.conversation_id = $1
               AND p.post_pos >= $2
               AND ($3::uuid[] IS NULL OR p.id = ANY($3::uuid[]))
               AND ($3::uuid[] IS NOT NULL OR p.hidden_at IS NULL)
             ORDER BY p.post_pos ASC
             LIMIT 200",
            &[
                (&conversation_id, Type::UUID),
                (&history_from_pos, Type::INT8),
                (&only_ids, Type::UUID_ARRAY),
            ],
        )
        .await?;

    let ids: Vec<Uuid> = rows.iter().map(|r| r.get(0)).collect();
    let aggregates = load_post_aggregates(req, conversation_id, &ids).await?;

    let mut posts = Vec::with_capacity(rows.len());
    for r in rows {
        let id: Uuid = r.get(0);
        let kind = PostKind::parse(r.get::<_, &str>(3)).ok_or(Refusal::Invalid)?;
        let author_mid: Uuid = r.get(4);
        let author_role = Role::parse(r.get::<_, &str>(5)).ok_or(Refusal::Invalid)?;
        let author_name: String = r.get(6);
        let hidden: bool = r.get(12);
        let agg = aggregates.get(&id);

        let quoted_post = if !hidden {
            r.get::<_, Option<Uuid>>(14).and_then(|qid| {
                let q_role = Role::parse(r.get::<_, Option<&str>>(15)?)?;
                let q_name = r.get::<_, Option<String>>(16)?;
                let q_body = r.get::<_, Option<String>>(17)?;
                Some(QuotedPostPreview {
                    post_id: qid,
                    author_label: format_author_label(&q_name, q_role, req.actor.role, guardian_label),
                    body: q_body,
                })
            })
        } else {
            None
        };

        posts.push(Post {
            id,
            conversation_id: r.get(1),
            post_pos: r.get(2),
            kind,
            author_label: format_author_label(&author_name, author_role, req.actor.role, guardian_label),
            author_role,
            is_own: author_mid == req.actor.membership_id,
            parent_post_id: r.get(7),
            quoted_post,
            corrects_post_id: r.get(9),
            is_official_answer: r.get(10),
            // Hidden posts never expose their original body in sync deltas.
            body: if hidden { String::new() } else { r.get(11) },
            useful_count: agg.map_or(0, |a| a.useful_count),
            useful_voted: agg.is_some_and(|a| a.useful_voted),
            like_count: agg.map_or(0, |a| a.like_count),
            liked: agg.is_some_and(|a| a.liked),
            poll_options: if hidden {
                vec![]
            } else {
                agg.map_or_else(Vec::new, |a| a.poll_options.clone())
            },
            hidden,
            created_at: r.get(13),
        });
    }
    Ok(posts)
}
