//! School conversations JSON API (`/api/v1/m/{membershipId}/conversations/...`, feature 031).
//! Implements every operation in `specs/031-school-conversations/contracts/openapi.yaml`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use db::conversations::{
    self, Refusal,
    direct::{self, Audience, Opened},
    messages,
    moderation::{ActionInput, CreateReportInput, Report},
    posts::{CreatePostInput, Post, VoteInput},
    rooms::{ConversationSummary, CreateRoomInput},
    settings::{self, Settings},
};
use domain::Action;
use domain::conversations::{
    ConversationKind, ModerationAction, SegmentRule, VoteKind,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::conversations::live::{LiveHandle, sign_cursor, verify_cursor};
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::services::Services;

pub fn routes() -> Router<Config> {
    const BASE: &str = "/api/v1/m/{membershipId}/conversations";
    Router::new()
        .route(BASE, get(list).post(create_room))
        .route(&format!("{BASE}/settings"), get(get_settings).put(update_settings))
        .route(&format!("{BASE}/options"), get(options))
        .route(&format!("{BASE}/preview"), post(preview_room))
        .route(&format!("{BASE}/search"), get(search))
        .route(&format!("{BASE}/direct"), post(open_direct))
        .route(&format!("{BASE}/reports"), get(direct_reports))
        .route(&format!("{BASE}/reports/{{reportId}}"), post(close_direct_report))
        .route(&format!("{BASE}/{{conversationId}}/review"), post(review_direct))
        .route("/api/v1/m/{membershipId}/messages", get(all_messages))
        .route("/api/v1/m/{membershipId}/messages/search", get(search_messages))
        .route("/api/v1/m/{membershipId}/messages/recipients", get(recipients))
        .route(&format!("{BASE}/{{conversationId}}/changes"), get(changes))
        .route(&format!("{BASE}/{{conversationId}}/posts"), post(create_post))
        .route(&format!("{BASE}/{{conversationId}}/me"), put(update_me))
        .route(
            &format!("{BASE}/{{conversationId}}/posts/{{postId}}/vote"),
            put(vote_post),
        )
        .route(
            &format!("{BASE}/{{conversationId}}/reports"),
            get(list_reports).post(create_report),
        )
        .route(
            &format!("{BASE}/{{conversationId}}/actions"),
            post(perform_action),
        )
}

fn secret(services: Option<&Services>) -> String {
    services
        .map(|s| s.settings.otp_pepper.clone())
        .unwrap_or_else(|| "dev-conversations-secret".to_string())
}

fn map_refusal(auth: &Auth, err: Refusal) -> Problem {
    match err {
        Refusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        Refusal::Missing => auth.problem(ProblemCode::NotFound),
        Refusal::Invalid => auth.problem(ProblemCode::ValidationFailed),
        Refusal::PreviewChanged => auth.problem(ProblemCode::InboxAudienceChanged),
        Refusal::KeyReused => auth.problem(ProblemCode::InboxKeyReused),
        Refusal::Closed | Refusal::Disabled | Refusal::Conflict => {
            auth.problem(ProblemCode::InboxRevisionConflict)
        }
        Refusal::Db(e) => auth.internal(e),
    }
}

fn summary_json(actor: &db::context::Actor, s: &ConversationSummary) -> Value {
    json!({
        "id": s.id,
        "kind": s.kind.as_str(),
        "noticeId": s.notice_id,
        "name": s.name,
        "purpose": s.purpose,
        "state": s.state.as_str(),
        "moderatorLabel": s.moderator_label,
        "memberCount": s.member_count,
        "unreadCount": s.unread_count,
        "muted": s.muted,
        "canPost": s.can_post,
        "canModerate": s.can_moderate,
        "isPublisher": s.is_publisher,
        "includesGuardians": s.includes_guardians,
        "pinnedPostId": s.pinned_post_id,
        "pinnedText": s.pinned_text,
        "latestExcerpt": s.latest_excerpt,
        "lastPostPos": s.last_post_pos,
        "lastChangePos": s.last_change_pos,
        "updatedAt": s.updated_at.to_rfc3339(),
        "peer": s.peer.as_ref().map(|p| json!({
            "personId": p.person_id, "name": p.name, "role": p.role.as_str(),
            "profile": crate::web::conversations::profile(actor, p).map(|(kind, id)| json!({"kind": kind, "id": id})),
        })),
        "reviews": s.reviews.iter().map(|r| json!({"at": r.at.to_rfc3339(), "actor": r.actor, "reason": r.reason})).collect::<Vec<_>>(),
    })
}

fn recipient_json(r: &direct::Recipient) -> Value {
    json!({
        "personId": r.person_id,
        "name": r.name,
        "as": r.audience.as_str(),
        "role": r.role.map(|role| role.as_str()),
        "joined": r.joined,
        "phone": r.phone,
    })
}

fn hit_json(h: &conversations::search::SearchHit) -> Value {
    json!({
        "conversationId": h.conversation_id,
        "conversationName": h.conversation_name,
        "conversationKind": h.conversation_kind.as_str(),
        "postId": h.post_id,
        "postPos": h.post_pos,
        "authorLabel": h.author_label,
        "excerpt": h.excerpt,
        "createdAt": h.created_at.to_rfc3339(),
    })
}

fn post_json(p: &Post) -> Value {
    json!({
        "id": p.id,
        "conversationId": p.conversation_id,
        "postPos": p.post_pos,
        "kind": p.kind.as_str(),
        "authorLabel": p.author_label,
        "authorRole": p.author_role.as_str(),
        "isOwn": p.is_own,
        "parentPostId": p.parent_post_id,
        "quotedPost": p.quoted_post.as_ref().map(|q| json!({
            "postId": q.post_id,
            "authorLabel": q.author_label,
            "body": q.body,
        })),
        "correctsPostId": p.corrects_post_id,
        "isOfficialAnswer": p.is_official_answer,
        "body": p.body,
        "usefulCount": p.useful_count,
        "usefulVoted": p.useful_voted,
        "likeCount": p.like_count,
        "liked": p.liked,
        "pollOptions": p.poll_options.iter().map(|o| json!({
            "id": o.id,
            "index": o.index,
            "label": o.label,
            "votes": o.votes,
            "selected": o.selected,
        })).collect::<Vec<_>>(),
        "hidden": p.hidden,
        "createdAt": p.created_at.to_rfc3339(),
    })
}

fn report_json(r: &Report) -> Value {
    json!({
        "id": r.id,
        "conversationId": r.conversation_id,
        "postId": r.post_id,
        "reason": r.reason,
        "status": r.status,
        "createdAt": r.created_at.to_rfc3339(),
    })
}

/// 054 FR-016: a row of the one list, either a conversation or an older private thread.
fn item_json(actor: &db::context::Actor, item: &messages::Item) -> Value {
    match item {
        messages::Item::Conversation(c) => {
            json!({"type": "conversation", "updatedAt": c.updated_at.to_rfc3339(), "conversation": summary_json(actor, c)})
        }
        messages::Item::Thread(t) => {
            let mut thread = crate::api::inbox::thread_json(t);
            // A guardian's own name says nothing about who the thread is with: show its subject.
            if actor.role.as_str() == "guardian" {
                let fallback = translator_for_actor(actor).t("conversations-kind-thread");
                thread["label"] = json!(t.title.as_deref().filter(|v| !v.is_empty()).unwrap_or(&fallback));
                thread["title"] = Value::Null;
            }
            json!({"type": "thread", "updatedAt": t.updated_at.to_rfc3339(), "thread": thread})
        }
    }
}

#[derive(Deserialize)]
struct MessagesQuery {
    kind: Option<String>,
    only: Option<String>,
    before: Option<String>,
}

async fn all_messages(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<MessagesQuery>,
) -> Result<Response, Problem> {
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let kind = match query.kind.as_deref() {
        None => messages::Kind::All,
        Some(value) => messages::Kind::parse(value).ok_or_else(invalid)?,
    };
    let only = match query.only.as_deref() {
        None => None,
        Some(value) => Some(messages::Only::parse(value).ok_or_else(invalid)?),
    };
    let before = match query.before.as_deref() {
        None => None,
        Some(value) => Some(chrono::DateTime::parse_from_rfc3339(value).map_err(|_| invalid())?.to_utc()),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    let mut page = messages::list(&req, kind, only, before)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    if only == Some(messages::Only::Handover) {
        let label = translator_for_actor(&req.actor).t("inbox-office-enquiry");
        for item in &mut page.items {
            if let messages::Item::Thread(t) = item {
                t.label = label.clone();
            }
        }
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "items": page.items.iter().map(|i| item_json(&actor, i)).collect::<Vec<_>>(),
            "nextBefore": page.next_before.map(|at| at.to_rfc3339()),
            "filters": {"enquiries": page.enquiries, "handover": page.handover},
        }),
    ))
}

async fn search_messages(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let text = query.get("q").map(String::as_str).unwrap_or_default();
    if text.chars().count() > 200 || text.contains('\0') {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    let guardian = translator_for_actor(&req.actor).t("conversations-guardian-label");
    let found = messages::search(&req, text, &guardian)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "conversations": found.conversations.iter().map(|i| item_json(&actor, i)).collect::<Vec<_>>(),
            "people": found.people.iter().map(recipient_json).collect::<Vec<_>>(),
            "posts": found.posts.iter().map(hit_json).collect::<Vec<_>>(),
        }),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateSettingsBody {
    client_id: Uuid,
    group_chat_enabled: bool,
    notice_discussions_enabled: bool,
    reason: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SegmentDto {
    kind: String,
    group_id: Option<Uuid>,
    membership_id: Option<Uuid>,
}

impl SegmentDto {
    fn into_rule(self) -> Option<SegmentRule> {
        match self.kind.as_str() {
            "all_staff" if self.group_id.is_none() && self.membership_id.is_none() => {
                Some(SegmentRule::AllStaff)
            }
            "teachers_only" if self.group_id.is_none() && self.membership_id.is_none() => {
                Some(SegmentRule::TeachersOnly)
            }
            "group_teachers" => Some(SegmentRule::GroupTeachers(self.group_id?)),
            "group_guardians" => Some(SegmentRule::GroupGuardians(self.group_id?)),
            "committee_member" => Some(SegmentRule::CommitteeMember(self.membership_id?)),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewRoomBody {
    segments: Vec<SegmentDto>,
    moderator_membership_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateRoomBody {
    client_id: Uuid,
    name: String,
    #[serde(default)]
    purpose: String,
    segments: Vec<SegmentDto>,
    moderator_membership_id: Option<Uuid>,
    preview_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreatePostBody {
    client_id: Uuid,
    text: String,
    parent_post_id: Option<Uuid>,
    quoted_post_id: Option<Uuid>,
    poll_options: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateMeBody {
    last_read_pos: Option<i64>,
    muted: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VoteBody {
    client_id: Uuid,
    vote_kind: String,
    active: Option<bool>,
    poll_option_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateReportBody {
    client_id: Uuid,
    post_id: Uuid,
    reason: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ActionBody {
    client_id: Uuid,
    action: String,
    target_post_id: Option<Uuid>,
    moderator_membership_id: Option<Uuid>,
    correction_text: Option<String>,
    reason: String,
}

async fn get_settings(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let cfg = settings::get(&req).await.map_err(|e| map_refusal(&auth, e))?;
    let can_manage = settings::can_manage(&req);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "groupChatEnabled": cfg.group_chat_enabled,
            "noticeDiscussionsEnabled": cfg.notice_discussions_enabled,
            "canManage": can_manage,
        }),
    ))
}

async fn update_settings(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: UpdateSettingsBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageConversationSettings) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let cfg = settings::update(
        &req,
        input.client_id,
        Settings {
            group_chat_enabled: input.group_chat_enabled,
            notice_discussions_enabled: input.notice_discussions_enabled,
        },
        &input.reason,
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "groupChatEnabled": cfg.group_chat_enabled,
            "noticeDiscussionsEnabled": cfg.notice_discussions_enabled,
            "canManage": true,
        }),
    ))
}

async fn options(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let opts = conversations::rooms::get_options(&req)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "canCreateRoom": opts.can_create_room,
            "canTargetAllStaff": opts.can_target_all_staff,
            "canTargetTeachersOnly": opts.can_target_teachers_only,
            "groups": opts.groups.iter().map(|g| json!({"id": g.id, "label": g.label})).collect::<Vec<_>>(),
            "staff": opts.staff.iter().map(|s| json!({"membershipId": s.membership_id, "label": s.label, "role": s.role})).collect::<Vec<_>>(),
            "groupChatEnabled": opts.settings.group_chat_enabled,
            "noticeDiscussionsEnabled": opts.settings.notice_discussions_enabled,
        }),
    ))
}

async fn preview_room(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: PreviewRoomBody = read_json(&headers, &body)?;
    let segments: Option<Vec<SegmentRule>> =
        input.segments.into_iter().map(SegmentDto::into_rule).collect();
    let segments = segments.ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;

    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::CreateConversationRoom) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let prev = conversations::rooms::preview_room(&req, &segments, input.moderator_membership_id)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "uniqueReach": prev.unique_reach,
            "segmentLabels": prev.segment_labels,
            "moderatorMembershipId": prev.moderator_membership_id,
            "moderatorLabel": prev.moderator_label,
            "includesGuardians": prev.includes_guardians,
            "previewToken": prev.preview_token,
        }),
    ))
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    live: Option<Extension<LiveHandle>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let kind = match q.get("kind").map(String::as_str) {
        None | Some("") | Some("all") => None,
        Some(other) => Some(
            ConversationKind::parse(other)
                .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?,
        ),
    };
    let include_archived = q.get("includeArchived").is_some_and(|v| v == "true");
    let items = conversations::rooms::list(&req, kind, include_archived)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    let cfg = settings::get(&req).await.map_err(|e| map_refusal(&auth, e))?;
    let can_manage = settings::can_manage(&req);
    req.commit().await.map_err(|e| auth.internal(e))?;
    // 054: installed apps decode `kind` as a closed enum, so private conversations are only listed on request.
    let include_direct = q.get("includeDirect").is_some_and(|v| v == "true");
    Ok(reply(
        StatusCode::OK,
        &json!({
            "items": items.iter().filter(|s| include_direct || s.kind != ConversationKind::Direct).map(|s| summary_json(&actor, s)).collect::<Vec<_>>(),
            "settings": {
                "groupChatEnabled": cfg.group_chat_enabled,
                "noticeDiscussionsEnabled": cfg.notice_discussions_enabled,
                "canManage": can_manage,
            },
            "liveEnabled": live.as_ref().is_some_and(|l| l.0.is_enabled()),
        }),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OpenDirectBody {
    person_id: Uuid,
    #[serde(rename = "as")]
    audience: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloseReportBody {
    status: String,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewBody {
    reason: String,
    key: Uuid,
}

async fn open_direct(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let input: OpenDirectBody = read_json(&headers, &body)?;
    let audience = Audience::parse(&input.audience).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let opened = direct::open(&req, input.person_id, audience).await.map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &match opened {
            Opened::Conversation(id) => json!({"status": "opened", "conversationId": id}),
            Opened::NotJoined => json!({"status": "not_joined"}),
        },
    ))
}

async fn recipients(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    const LIMIT: usize = 50;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    // `ids`: which of the people on a phone's page may be written to; person, staff or guardian ids.
    if let Some(ids) = q.get("ids") {
        let ids: Vec<Uuid> = ids.split(',').filter_map(|v| Uuid::parse_str(v.trim()).ok()).take(200).collect();
        let records: HashMap<Uuid, Uuid> = direct::record_persons(&req).await.map_err(|e| map_refusal(&auth, e))?.into_iter().collect();
        let found = direct::recipients(&req, "", usize::MAX).await.map_err(|e| map_refusal(&auth, e))?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        let items: Vec<Value> = ids
            .iter()
            .flat_map(|id| {
                let person = records.get(id).copied().unwrap_or(*id);
                found.iter().filter(move |r| r.joined && r.person_id == person).map(move |r| {
                    let mut item = recipient_json(r);
                    item["requestedId"] = json!(id);
                    item
                })
            })
            .collect();
        return Ok(reply(StatusCode::OK, &json!({ "items": items, "hasMore": false })));
    }
    let query = q.get("q").map(String::as_str).unwrap_or_default();
    let mut found = direct::recipients(&req, query, LIMIT + 1).await.map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let has_more = found.len() > LIMIT;
    found.truncate(LIMIT);
    Ok(reply(
        StatusCode::OK,
        &json!({
            "items": found.iter().map(recipient_json).collect::<Vec<_>>(),
            "hasMore": has_more,
        }),
    ))
}

async fn direct_reports(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let found = direct::reports(&req).await.map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({"items": found.iter().map(|r| json!({
            "id": r.id,
            "conversationId": r.conversation_id,
            "participants": r.participants,
            "reason": r.reason,
            "createdAt": r.created_at.to_rfc3339(),
        })).collect::<Vec<_>>()}),
    ))
}

async fn close_direct_report(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path((_, report_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: CloseReportBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    direct::close_report(&req, report_id, &input.status, input.note.as_deref()).await.map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({"id": report_id, "status": input.status})))
}

async fn review_direct(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path((_, conversation_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: ReviewBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let guardian_label = translator_for_actor(&req.actor).t("conversations-guardian-label");
    let page = direct::review(&req, conversation_id, &input.reason, input.key, &guardian_label)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({"participants": page.participants, "posts": page.posts.iter().map(post_json).collect::<Vec<_>>()}),
    ))
}

async fn create_room(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: CreateRoomBody = read_json(&headers, &body)?;
    let segments: Option<Vec<SegmentRule>> =
        input.segments.into_iter().map(SegmentDto::into_rule).collect();
    let segments = segments.ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;

    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    if !may(&req.actor, Action::CreateConversationRoom) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let school_id = req.actor.school_id;
    let summary = conversations::rooms::create_room(
        &req,
        CreateRoomInput {
            client_id: input.client_id,
            name: input.name,
            purpose: input.purpose,
            segments,
            moderator_membership_id: input.moderator_membership_id,
            preview_token: input.preview_token,
        },
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    let wake_memberships = conversations::rooms::wake_members(&req, summary.id)
        .await
        .unwrap_or_default();
    req.commit().await.map_err(|e| auth.internal(e))?;
    if let Some(Extension(hub)) = live {
        let sec = secret(services.as_ref().map(|s| &s.0));
        hub.wake_members(&sec, school_id, &wake_memberships).await;
    }
    Ok(reply(StatusCode::CREATED, &summary_json(&actor, &summary)))
}

async fn changes(
    auth: Auth,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    Path((_, conversation_id)): Path<(Uuid, Uuid)>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let sec = secret(services.as_ref().map(|s| &s.0));
    let tr = translator_for_actor(&req.actor);
    let guardian_label = tr.t("conversations-guardian-label");

    let limit = q
        .get("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(50);

    // If a cursor parameter was provided and fails signature/decode, instruct the client to reset.
    let raw_cursor = q.get("cursor").filter(|s| !s.is_empty());
    let parsed_cursor = match raw_cursor {
        Some(tok) => match verify_cursor(&sec, tok) {
            Some(c) => Some(c),
            None => {
                // Verify access before returning resetRequired so revoked callers still get 404.
                let summary = conversations::rooms::get_summary(&req, conversation_id)
                    .await
                    .map_err(|e| map_refusal(&auth, e))?;
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(reply(
                    StatusCode::OK,
                    &json!({
                        "conversation": summary_json(&actor, &summary),
                        "posts": [],
                        "changes": [],
                        "nextCursor": null,
                        "hasMore": false,
                        "resetRequired": true,
                    }),
                ));
            }
        },
        None => None,
    };

    let page = conversations::posts::get_changes(
        &req,
        conversation_id,
        parsed_cursor,
        limit,
        &guardian_label,
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let next_cursor = page.next_cursor.map(|c| sign_cursor(&sec, &c));
    Ok(reply(
        StatusCode::OK,
        &json!({
            "conversation": summary_json(&actor, &page.conversation),
            "posts": page.posts.iter().map(post_json).collect::<Vec<_>>(),
            "changes": page.changes.iter().map(|c| json!({
                "changePos": c.change_pos,
                "changeKind": c.change_kind,
                "postId": c.post_id,
                "recordedAt": c.recorded_at.to_rfc3339(),
            })).collect::<Vec<_>>(),
            "nextCursor": next_cursor,
            "hasMore": page.has_more,
            "resetRequired": page.reset_required,
        }),
    ))
}

async fn create_post(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    Path((_, conversation_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: CreatePostBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let school_id = req.actor.school_id;
    let tr = translator_for_actor(&req.actor);
    let guardian_label = tr.t("conversations-guardian-label");

    let created = conversations::posts::create_post(
        &req,
        conversation_id,
        CreatePostInput {
            client_id: input.client_id,
            text: input.text,
            parent_post_id: input.parent_post_id,
            quoted_post_id: input.quoted_post_id,
            poll_options: input.poll_options,
        },
        &guardian_label,
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    if let Some(Extension(hub)) = live {
        let sec = secret(services.as_ref().map(|s| &s.0));
        hub.wake_members(&sec, school_id, &created.wake_memberships)
            .await;
    }

    Ok(reply(StatusCode::CREATED, &post_json(&created.post)))
}

async fn update_me(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path((_, conversation_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: UpdateMeBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = conversations::posts::update_participation(
        &req,
        conversation_id,
        input.last_read_pos,
        input.muted,
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "lastReadPos": state.last_read_pos,
            "muted": state.muted,
        }),
    ))
}

async fn vote_post(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    Path((_, conversation_id, post_id)): Path<(Uuid, Uuid, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: VoteBody = read_json(&headers, &body)?;
    let vote_kind = VoteKind::parse(&input.vote_kind)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;

    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let school_id = req.actor.school_id;
    let res = conversations::posts::vote(
        &req,
        conversation_id,
        post_id,
        VoteInput {
            client_id: input.client_id,
            vote_kind,
            active: input.active,
            poll_option_id: input.poll_option_id,
        },
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    if let Some(Extension(hub)) = live {
        let sec = secret(services.as_ref().map(|s| &s.0));
        hub.wake_members(&sec, school_id, &res.wake_memberships)
            .await;
    }

    Ok(reply(
        StatusCode::OK,
        &json!({
            "postId": res.post_id,
            "usefulCount": res.useful_count,
            "usefulVoted": res.useful_voted,
            "likeCount": res.like_count,
            "liked": res.liked,
            "pollOptions": res.poll_options.iter().map(|o| json!({
                "id": o.id,
                "index": o.index,
                "label": o.label,
                "votes": o.votes,
                "selected": o.selected,
            })).collect::<Vec<_>>(),
        }),
    ))
}

async fn create_report(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path((_, conversation_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: CreateReportBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let rep = conversations::moderation::create_report(
        &req,
        conversation_id,
        CreateReportInput {
            client_id: input.client_id,
            post_id: input.post_id,
            reason: input.reason,
        },
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &report_json(&rep)))
}

async fn list_reports(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, conversation_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let reps = conversations::moderation::list_reports(&req, conversation_id)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({ "items": reps.iter().map(report_json).collect::<Vec<_>>() }),
    ))
}

async fn perform_action(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    Path((_, conversation_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: ActionBody = read_json(&headers, &body)?;
    let action = ModerationAction::parse(&input.action)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;

    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = req.actor.clone();
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let school_id = req.actor.school_id;
    let tr = translator_for_actor(&req.actor);
    let guardian_label = tr.t("conversations-guardian-label");

    let res = conversations::moderation::perform_action(
        &req,
        conversation_id,
        ActionInput {
            client_id: input.client_id,
            action,
            target_post_id: input.target_post_id,
            moderator_membership_id: input.moderator_membership_id,
            correction_text: input.correction_text,
            reason: input.reason,
        },
        &guardian_label,
    )
    .await
    .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    if let Some(Extension(hub)) = live {
        let sec = secret(services.as_ref().map(|s| &s.0));
        hub.wake_members(&sec, school_id, &res.wake_memberships)
            .await;
    }

    Ok(reply(
        StatusCode::OK,
        &json!({
            "conversation": summary_json(&actor, &res.conversation),
            "post": res.post.as_ref().map(post_json),
        }),
    ))
}

async fn search(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let query = q.get("q").map(String::as_str).unwrap_or("");
    let limit = q
        .get("limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(25);
    let tr = translator_for_actor(&req.actor);
    let guardian_label = tr.t("conversations-guardian-label");
    let hits = conversations::search::search(&req, query, limit, &guardian_label)
        .await
        .map_err(|e| map_refusal(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "items": hits.iter().map(hit_json).collect::<Vec<_>>(),
        }),
    ))
}
