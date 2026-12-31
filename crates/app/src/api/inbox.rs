//! Feature 005's role-scoped inbox contract.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::inbox::{self, AudienceOptions, Draft, Notice, NoticeView, ReceiptEvent};
use domain::directory_views::opened as has_opened;
use domain::inbox::{Content, Flags, GroupRecipients, Selection};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::inbox::{attribution, delivery, problem};
use crate::jobs::EventsQueue;
use crate::page::translator_for_actor;
use crate::{
    Config,
    api::{read_json, reply},
    auth::Auth,
    http::{Db, Problem, ProblemCode},
};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/inbox/links/{locator}", get(link))
        .route(
            "/api/v1/m/{membershipId}/inbox/child-items",
            get(child_items),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/drafts/{draftId}/guardians",
            axum::routing::put(choose_guardian),
        )
        .route(
            "/api/v1/m/{membershipId}/notification-preferences",
            get(notification_categories).put(set_notification_category),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/preferences",
            get(preferences),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/preferences/email",
            axum::routing::put(email_preference),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/devices",
            post(register_device),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/devices/{registrationId}",
            axum::routing::delete(revoke_device),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}/reminders",
            post(remind),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/settings",
            get(get_settings).put(set_settings),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}/history",
            get(history),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}/corrections",
            post(correct),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}/archive",
            post(archive),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}/recipients",
            get(recipients),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/threads",
            get(threads).post(start_thread),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/threads/{threadId}",
            get(thread),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/threads/{threadId}/messages",
            post(send_thread),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/threads/{threadId}/assignment",
            axum::routing::put(assign_thread),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/threads/{threadId}/resolve",
            post(resolve_thread),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/threads/{threadId}/reviews",
            post(review_thread),
        )
        .route("/api/v1/m/{membershipId}/inbox/options", get(options))
        .route("/api/v1/m/{membershipId}/inbox/notices/{noticeId}/recipients/print", post(print_recipients))
        .route(
            "/api/v1/m/{membershipId}/inbox/drafts",
            get(list_drafts).post(create),
        )
        .route("/api/v1/m/{membershipId}/inbox/drafts/rows", get(draft_rows))
        .route("/api/v1/m/{membershipId}/inbox/drafts/rows/print", post(print_drafts))
        .route(
            "/api/v1/m/{membershipId}/inbox/drafts/{draftId}",
            get(draft).put(save),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/drafts/{draftId}/preview",
            post(preview),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/drafts/{draftId}/publish",
            post(publish),
        )
        .route("/api/v1/m/{membershipId}/inbox/notices", get(list))
        .route("/api/v1/m/{membershipId}/inbox/notices/print", post(print_notices))
        .route("/api/v1/m/{membershipId}/inbox/threads/print", post(print_threads))
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}",
            get(notice),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}/opened",
            post(opened),
        )
        .route(
            "/api/v1/m/{membershipId}/inbox/notices/{noticeId}/acknowledgements",
            post(acknowledge),
        )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SelectionInput {
    mode: String,
    #[serde(default)]
    group_ids: Vec<Uuid>,
    #[serde(default)]
    staff_membership_ids: Vec<Uuid>,
    group_recipients: Option<String>,
    #[serde(default)]
    student_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FlagsInput {
    important: bool,
    request_acknowledgement: bool,
    pin_until: Option<String>,
    #[serde(default)]
    discussion_enabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentInput {
    #[serde(default)]
    title: Option<String>,
    body: String,
    selection: SelectionInput,
    flags: FlagsInput,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Edit {
    expected_revision: i32,
    content: ContentInput,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Publish {
    draft_revision: i32,
    audience_digest: String,
    /// FR-030: the sender confirms publishing although a selected pupil has no recipient.
    #[serde(default)]
    confirm_no_recipient: bool,
}

impl ContentInput {
    fn parse(self, auth: &Auth) -> Result<Content, Problem> {
        let invalid = || auth.problem(ProblemCode::ValidationFailed);
        let s = self.selection;
        let wrong_groups = !s.group_ids.is_empty() || s.group_recipients.is_some();
        let wrong_staff = !s.staff_membership_ids.is_empty();
        let has_pupils = !s.student_ids.is_empty();
        let selection = match s.mode.as_str() {
            // A client that drops `studentIds` must not silently empty a per-pupil draft.
            "pupils" if !wrong_groups && !wrong_staff && has_pupils => Selection::Pupils {
                ids: s.student_ids,
                item: None,
            },
            _ if has_pupils => return Err(invalid()),
            "all_staff" if !wrong_groups && !wrong_staff => Selection::AllStaff,
            "teachers_only" if !wrong_groups && !wrong_staff => Selection::TeachersOnly,
            "all_guardians" if !wrong_groups && !wrong_staff => Selection::AllGuardians,
            "selected_staff" if !wrong_groups => Selection::SelectedStaff(s.staff_membership_ids),
            "groups" if !wrong_staff => Selection::Groups {
                ids: s.group_ids,
                recipients: s
                    .group_recipients
                    .as_deref()
                    .map(|value| GroupRecipients::parse(value).ok_or_else(invalid))
                    .transpose()?,
            },
            _ => return Err(invalid()),
        };
        let pin_until = self
            .flags
            .pin_until
            .as_deref()
            .map(|d| domain::calendar::parse_date(d).map_err(|_| invalid()))
            .transpose()?;
        Ok(Content {
            title: domain::inbox::title(self.title.as_deref()).map_err(|()| invalid())?,
            body: self.body,
            selection,
            flags: Flags {
                important: self.flags.important,
                request_acknowledgement: self.flags.request_acknowledgement,
                pin_until,
                discussion_enabled: self.flags.discussion_enabled,
            },
        })
    }
}

fn flags_json(flags: &Flags) -> Value {
    json!({ "important": flags.important, "requestAcknowledgement": flags.request_acknowledgement,
        "pinUntil": flags.pin_until.map(|d| d.to_string()),
        "discussionEnabled": flags.discussion_enabled })
}

pub(crate) fn draft_json(d: &Draft) -> Value {
    let c = &d.content;
    let mut selection = json!({ "mode": c.selection.mode(), "groupIds": c.selection.group_ids(),
        "staffMembershipIds": c.selection.staff_ids(), "groupRecipients": c.selection.group_recipients().map(GroupRecipients::as_str) });
    // Only per-pupil drafts carry the key, so clients generated before FR-029 keep decoding the others.
    if matches!(c.selection, Selection::Pupils { .. }) {
        selection["studentIds"] = json!(c.selection.student_ids());
    }
    let mut content = json!({ "body": c.body, "selection": selection, "flags": flags_json(&c.flags) });
    titled(&mut content, c.title.as_deref());
    json!({ "id": d.id, "revision": d.revision, "content": content })
}

fn preview_json(name: &str, p: &inbox::Preview) -> Value {
    let mut out = json!({"schoolName": name, "classLabels": p.class_labels, "recipientCount": p.recipient_count,
        "draftRevision": p.draft_revision, "audienceDigest": p.audience_digest });
    // FR-037. Only when somebody is left out, so clients generated before it keep decoding the rest.
    if p.excluded_unverified > 0 {
        out["excludedUnverifiedCount"] = json!(p.excluded_unverified);
    }
    if !p.pupils.is_empty() {
        out["pupils"] = p.pupils.iter().map(|pupil| {
            json!({ "studentId": pupil.student_id, "label": pupil.label, "recipientCount": pupil.recipient_count,
                "flagged": pupil.flagged(),
                "guardians": pupil.guardians.as_ref().map(|rows| rows.iter().map(|g| json!({
                    "guardianId": g.guardian_id, "label": g.label, "relationship": g.relationship, "ticked": g.ticked,
                })).collect::<Vec<_>>()) })
        }).collect();
    }
    out
}

/// Present only when there is one, so clients generated before 050 keep decoding the rest.
fn titled(value: &mut Value, title: Option<&str>) {
    if let Some(title) = title {
        value["title"] = json!(title);
    }
}

fn notice_json(n: &Notice, tr: i18n::Translator) -> Value {
    let mut out = json!({ "id": n.reference.id, "sequence": n.reference.sequence,
        "publishedAt": n.published_at.to_rfc3339(), "summary": n.body.chars().take(160).collect::<String>(),
        "attribution": { "kind": n.attribution_kind, "label": attribution(n, tr) },
        "flags": flags_json(&n.flags), "classLabels": n.class_labels, "state": n.state,
        "archived": n.archived, "pinned": n.pinned, "correctedAt": n.corrected_at.map(|t| t.to_rfc3339()), "lastRemindedAt": n.last_reminded_at.map(|t| t.to_rfc3339())
    });
    titled(&mut out, n.title.as_deref());
    if let Some(author) = &n.author {
        out["author"] = json!(author);
    }
    out
}

fn id(params: &HashMap<String, String>, name: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get(name)
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn command(headers: &HeaderMap, auth: &Auth) -> Result<Uuid, Problem> {
    headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
}

fn query_uuid(
    query: &HashMap<String, String>,
    name: &str,
    auth: &Auth,
) -> Result<Option<Uuid>, Problem> {
    query
        .get(name)
        .map(|v| Uuid::parse_str(v).map_err(|_| auth.problem(ProblemCode::ValidationFailed)))
        .transpose()
}

fn page(query: &HashMap<String, String>, auth: &Auth) -> Result<(Option<Uuid>, i64), Problem> {
    let cursor = query_uuid(query, "cursor", auth)?;
    let limit = query
        .get("limit")
        .map(|v| {
            v.parse::<i64>()
                .ok()
                .filter(|n| (1..=50).contains(n))
                .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
        })
        .transpose()?
        .unwrap_or(25);
    Ok((cursor, limit))
}

async fn options(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let (cursor, limit) = page(&q, &auth)?;
    let kind = q.get("kind").map_or("groups", String::as_str);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if kind == "families" {
        let group = query_uuid(&q, "groupId", &auth)?;
        let rows = inbox::family_options(&req, group, cursor, limit + 1)
            .await
            .map_err(|e| problem(&auth, e))?;
        let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1].cursor);
        let families: Vec<_> = rows
            .iter()
            .take(limit as usize)
            .map(|row| {
                json!({
                    "child": {"id": row.child.id, "label": row.child.label},
                    "guardian": {"id": row.guardian.id, "label": row.guardian.label},
                })
            })
            .collect();
        let name = req.actor.school.name_ar.clone();
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(reply(
            StatusCode::OK,
            &json!({
                "schoolName": name, "groups": [], "staff": [], "families": families, "nextCursor": next,
            }),
        ));
    }
    let staff = match kind {
        "groups" => false,
        "staff" => true,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let result = inbox::options(&req, staff, cursor, limit + 1)
        .await
        .map_err(|e| problem(&auth, e))?;
    let mut groups = vec![];
    let mut staff = vec![];
    let next = match result {
        AudienceOptions::Groups(rows) => {
            groups = rows
                .iter()
                .take(limit as usize)
                .map(|r| json!({"id": r.id, "label": r.label}))
                .collect();
            (rows.len() > limit as usize).then(|| rows[limit as usize - 1].id)
        }
        AudienceOptions::Staff(rows) => {
            staff = rows
                .iter()
                .take(limit as usize)
                .map(|r| {
                    json!({"membershipId": r.membership_id,
                "personId": r.person_id, "role": r.role, "label": r.label})
                })
                .collect();
            (rows.len() > limit as usize).then(|| rows[limit as usize - 1].membership_id)
        }
    };
    let name = req.actor.school.name_ar.clone();
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({"schoolName": name, "groups": groups, "staff": staff, "families": [], "nextCursor": next}),
    ))
}

async fn list_drafts(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let (cursor, limit) = page(&q, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let rows = inbox::list_drafts(&req, cursor, limit + 1)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1].id);
    Ok(reply(
        StatusCode::OK,
        &json!({"items": rows.iter().take(limit as usize).map(draft_json).collect::<Vec<_>>(), "nextCursor": next}),
    ))
}

/// The drafts as the data view (046 T018): the same drafts, with the line each row shows.
async fn draft_rows(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !(req.actor.role == domain::Role::Teacher || req.actor.role.is_office()) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let answer = crate::web::inbox::drafts::answer(&req, translator_for_actor(&req.actor), &q)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &answer))
}

async fn print_drafts(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    crate::web::inbox::drafts::print_list(auth, &db, &services, &crate::queue::print_form(&body)).await
}

async fn create(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: ContentInput = read_json(&headers, &body)?;
    let key = command(&headers, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let draft = inbox::create_draft(&req, key, &input.parse(&auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &draft_json(&draft)))
}

async fn draft(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let draft = inbox::get_draft(&req, id(&p, "draftId", &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &draft_json(&draft)))
}

async fn save(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let edit: Edit = read_json(&headers, &body)?;
    let key = command(&headers, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let draft = inbox::save_draft(
        &req,
        id(&p, "draftId", &auth)?,
        edit.expected_revision,
        key,
        &edit.content.parse(&auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &draft_json(&draft)))
}

async fn preview(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let p = inbox::preview(&req, id(&p, "draftId", &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    let name = req.actor.school.name_ar.clone();
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &preview_json(&name, &p)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GuardianChoiceInput {
    student_id: Uuid,
    guardian_id: Uuid,
    ticked: bool,
}

/// FR-030: the office ticks or unticks one guardian of a selected pupil; returns the new preview.
async fn choose_guardian(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: GuardianChoiceInput = read_json(&headers, &body)?;
    let draft = id(&p, "draftId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::choose_guardian(&req, draft, input.student_id, input.guardian_id, input.ticked)
        .await
        .map_err(|e| problem(&auth, e))?;
    let preview = inbox::preview(&req, draft)
        .await
        .map_err(|e| problem(&auth, e))?;
    let name = req.actor.school.name_ar.clone();
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &preview_json(&name, &preview)))
}

/// FR-033: the guardian's child-specific items, for Home (`state=open`) and the child's page.
async fn child_items(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student = query_uuid(&q, "studentId", &auth)?;
    let open_only = match q.get("state").map(String::as_str) {
        None | Some("all") => false,
        Some("open") => true,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let rows = inbox::child_items(&req, student, open_only)
        .await
        .map_err(|e| problem(&auth, e))?;
    // 040 FR-014: the kind and the praise tell two notes apart; never the text or a motive (FR-031). Asked for,
    // because the iPhone apps already installed refuse a key they do not know.
    let notes = if q.get("kinds").map(String::as_str) == Some("true") {
        let ids: Vec<Uuid> = rows.iter().filter(|i| i.item_type == db::behaviour::ITEM_TYPE).map(|i| i.notice_id).collect();
        db::behaviour::read::family_notes(&req, &ids).await.unwrap_or_default()
    } else {
        Vec::new()
    };
    let tr = translator_for_actor(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let items: Vec<Value> = rows
        .iter()
        .map(|i| {
            let mut item = json!({ "noticeId": i.notice_id, "studentId": i.student_id, "itemType": i.item_type,
                "urgent": i.urgent, "state": if i.open { "open" } else { "closed" }, "title": i.title,
                "sentAt": i.sent_at.to_rfc3339(), "closedAt": i.closed_at.map(|t| t.to_rfc3339()),
                "acknowledgementRequested": i.acknowledgement_requested, "acknowledged": i.acknowledged,
                "lastRemindedAt": i.last_reminded_at.map(|t| t.to_rfc3339()) });
            if let Some((_, note)) = notes.iter().find(|(id, _)| *id == i.notice_id) {
                let kind = note.current().kind;
                item["kindLabel"] = json!(crate::web::behaviour::kind_view(tr, kind).word);
                item["praise"] = json!(kind == db::behaviour::Kind::Praise);
            }
            item
        })
        .collect();
    Ok(reply(StatusCode::OK, &json!({ "items": items })))
}

async fn publish(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: Publish = read_json(&headers, &body)?;
    let key = command(&headers, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let n = inbox::publish_confirmed(
        &req,
        id(&p, "draftId", &auth)?,
        input.draft_revision,
        &input.audience_digest,
        key,
        input.confirm_no_recipient,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let intents = inbox::dispatch::publication_intents(&req, n.id)
        .await
        .map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce_all(queue.as_ref().map(|q| &q.0), school, intents).await;
    Ok(reply(
        StatusCode::CREATED,
        &json!({"id": n.id, "sequence": n.sequence}),
    ))
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let (cursor, limit) = page(&q, &auth)?;
    let child = query_uuid(&q, "childId", &auth)?;
    let view = match q.get("view").map(String::as_str) {
        None | Some("received") => NoticeView::Received,
        Some("unread") => NoticeView::Unread,
        Some("sent") => NoticeView::Sent,
        Some("archived") => NoticeView::Archived,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let list = inbox::list_notices(&req, view, child, cursor, limit)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({"items": list.items.iter().map(|item| notice_json(item, tr)).collect::<Vec<_>>(),
        "nextCursor": list.next_cursor, "unreadCount": list.unread_count}),
    ))
}

async fn notice(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let n = inbox::get_notice(&req, id(&p, "noticeId", &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let children: Vec<_> = if n.is_recipient && !n.archived {
        inbox::question_children(&req)
            .await
            .map_err(|e| problem(&auth, e))?
            .into_iter()
            .filter(|c| n.children.contains(&c.id))
            .map(|c| json!({"id": c.id, "label": c.label}))
            .collect()
    } else {
        Vec::new()
    };
    let staff_reply = n.is_recipient
        && !n.archived
        && n.attribution_kind == "office"
        && !matches!(
            req.actor.role,
            domain::Role::Guardian | domain::Role::Student
        );
    let reply_threads: Vec<Value> = inbox::reply_threads(&req, n.reference.id)
        .await
        .map_err(|e| problem(&auth, e))?
        .into_iter()
        .map(|(child, thread)| json!({ "childId": child, "threadId": thread }))
        .collect();
    let office = req.actor.role.is_office();
    let can_view_status = office || (req.actor.role == domain::Role::Teacher && n.is_sender);
    // Only for a client that asks: the installed apps refuse keys they do not know.
    let desk = if q.contains_key("actions") {
        let now = crate::web::attendance_ui::now_utc(&config);
        crate::web::office::attendance::cover::notice_day(&req, n.reference.id, now).await.map_err(|e| auth.internal(e))?
    } else {
        None
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    let mut body = json!({
            "item": notice_json(&n, tr), "body": n.body,
            "canOpen": n.is_recipient && !n.archived && n.state == "not_opened",
            // One acknowledgement also records a missing opening (015 FR-026), so it no longer waits for one.
            "canAcknowledge": n.is_recipient && !n.archived && n.flags.request_acknowledgement && n.state != "acknowledged",
            "canViewStatus": can_view_status,
            "canCorrect": !n.archived && n.can_correct,
            "canArchive": !n.archived && office,
            "replyThreads": reply_threads,
            "replyChildren": children, "canReplyToOfficeWithoutChild": staff_reply,
            "discussionConversationId": n.discussion_conversation_id,
    });
    if let Some(day) = desk {
        body["action"] = json!({ "route": "cover_desk", "date": day.to_string() });
    }
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReceiptInput {
    sequence: i32,
}

async fn receipt(
    auth: Auth,
    db: Db,
    p: HashMap<String, String>,
    headers: HeaderMap,
    body: Bytes,
    event: ReceiptEvent,
    queue: Option<Extension<EventsQueue>>,
) -> Result<Response, Problem> {
    let input: ReceiptInput = read_json(&headers, &body)?;
    let key = command(&headers, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let notice = id(&p, "noticeId", &auth)?;
    let state = inbox::record_receipt(&req, notice, input.sequence, key, event)
        .await
        .map_err(|e| problem(&auth, e))?;
    // 040 behaviour notes: an acknowledgement alerts the note's author (040 FR-035).
    let alerts = if event == ReceiptEvent::Acknowledged {
        crate::behaviour::family_answered(&req, Some(notice), None).await.map_err(|e| auth.internal(e))?
    } else {
        Vec::new()
    };
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    if event == ReceiptEvent::Acknowledged {
        crate::obs::biz(crate::obs::BizEvent::NoticeAcknowledged, None, 1);
    }
    delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, alerts).await;
    Ok(reply(
        StatusCode::OK,
        &json!({"sequence": input.sequence, "state": state.as_str()}),
    ))
}

async fn opened(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    receipt(auth, db, p, headers, body, ReceiptEvent::Opened, None).await
}

async fn acknowledge(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    receipt(auth, db, p, headers, body, ReceiptEvent::Acknowledged, queue).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThreadInput {
    #[serde(default)]
    title: Option<String>,
    kind: String,
    notice_id: Option<Uuid>,
    child_id: Option<Uuid>,
    guardian_id: Option<Uuid>,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MessageInput {
    body: String,
}

pub(crate) fn thread_json(t: &inbox::ThreadSummary, tr: i18n::Translator) -> Value {
    let (label, detail) = crate::inbox::thread_lines(t, tr);
    let mut out = json!({ "id": t.id, "label": label, "detail": detail, "unreadCount": t.unread,
        "sentByViewer": t.own && t.kind != "contact", "state": if t.unassigned { "unassigned" } else if t.resolved { "resolved" } else { "open" },
        "updatedAt": t.updated_at.to_rfc3339(), "canReply": t.can_reply, "canAssign": t.can_assign, "canResolve": t.can_resolve });
    titled(&mut out, t.title.as_deref());
    let texts = [("counterpart", &t.counterpart), ("subject", &t.subject), ("childName", &t.child), ("lastMessage", &t.last_message)];
    for (key, text) in texts.into_iter().filter_map(|(key, text)| Some((key, text.as_ref()?))) {
        out[key] = json!(text);
    }
    if !t.kind.is_empty() {
        out["kind"] = json!(t.kind);
    }
    if let Some(notice) = t.notice {
        out["noticeId"] = json!(notice);
    }
    if let (Some(id), Some(name)) = (t.assignee_id, &t.assignee) {
        out["assignee"] = json!({ "membershipId": id, "name": name });
    }
    out
}

async fn threads(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let (cursor, limit) = page(&q, &auth)?;
    let view = inbox::ThreadView::parse(q.get("view").map_or("mine", String::as_str))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let rows = inbox::list_thread_view(&req, view, cursor, limit + 1)
        .await
        .map_err(|e| problem(&auth, e))?;
    let tr = translator_for_actor(&req.actor);
    let mut body = json!({
        "items": rows.iter().take(limit as usize).map(|t| thread_json(t, tr)).collect::<Vec<_>>(),
        "nextCursor": (rows.len() > limit as usize).then(|| rows[limit as usize - 1].id),
    });
    if view == inbox::ThreadView::Mine && cursor.is_none() {
        let children = inbox::question_children(&req)
            .await
            .map_err(|e| problem(&auth, e))?;
        body["questionChildren"] = json!(
            children
                .iter()
                .map(|child| json!({"id": child.id, "label": child.label}))
                .collect::<Vec<_>>()
        );
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn thread(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let (cursor, limit) = page(&q, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let detail = inbox::get_thread(&req, id(&p, "threadId", &auth)?, cursor, limit)
        .await
        .map_err(|e| problem(&auth, e))?;
    let tr = translator_for_actor(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(thread_reply(&detail, tr))
}

fn thread_reply(detail: &inbox::ThreadDetail, tr: i18n::Translator) -> Response {
    let entries: Vec<_> = detail
        .entries
        .iter()
        .map(|e| {
            json!({"kind": e.kind, "at": e.at.to_rfc3339(),
        "actor": e.actor, "mine": e.mine, "text": e.text})
        })
        .collect();
    reply(
        StatusCode::OK,
        &json!({ "thread": thread_json(&detail.thread, tr), "items": entries, "nextCursor": detail.next_cursor }),
    )
}

async fn start_thread(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: ThreadInput = read_json(&headers, &body)?;
    let target = match (
        input.kind.as_str(),
        input.notice_id,
        input.child_id,
        input.guardian_id,
    ) {
        ("notice_reply", Some(notice), child, None) => {
            inbox::NewThread::NoticeReply { notice, child }
        }
        ("office_enquiry", None, Some(child), None) => inbox::NewThread::OfficeEnquiry { child },
        ("teacher_contact", None, Some(child), Some(guardian)) => {
            inbox::NewThread::TeacherContact { child, guardian }
        }
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let notice = match &target {
        inbox::NewThread::NoticeReply { notice, .. } => Some(*notice),
        _ => None,
    };
    let id = inbox::start_thread(&req, target, &input.body, input.title.as_deref(), command(&headers, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    // 040 behaviour notes: a family's private reply alerts the note's author (040 FR-035).
    let alerts = match notice {
        Some(n) => crate::behaviour::family_answered(&req, Some(n), None).await.map_err(|e| auth.internal(e))?,
        None => Vec::new(),
    };
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, alerts).await;
    Ok(reply(StatusCode::CREATED, &json!({ "id": id })))
}

async fn send_thread(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: MessageInput = read_json(&headers, &body)?;
    let id = id(&p, "threadId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::send_thread_message(&req, id, &input.body, command(&headers, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    // 040 behaviour notes: a family's reply in a note's thread alerts the note's author (040 FR-035).
    let alerts = crate::behaviour::family_answered(&req, None, Some(id)).await.map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, alerts).await;
    Ok(reply(StatusCode::CREATED, &json!({ "id": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AssignmentInput {
    membership_id: Uuid,
}

async fn assign_thread(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: AssignmentInput = read_json(&headers, &body)?;
    thread_change(
        auth,
        db,
        p,
        headers,
        inbox::ThreadAction::Assign(input.membership_id),
    )
    .await
}

async fn resolve_thread(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    thread_change(auth, db, p, headers, inbox::ThreadAction::Resolve).await
}

async fn thread_change(
    auth: Auth,
    db: Db,
    p: HashMap<String, String>,
    headers: HeaderMap,
    action: inbox::ThreadAction,
) -> Result<Response, Problem> {
    let id = id(&p, "threadId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::change_thread(&req, id, action, command(&headers, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({"id": id})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewInput {
    reason: String,
    cursor: Option<Uuid>,
}

async fn review_thread(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id(&p, "threadId", &auth)?;
    let input: ReviewInput = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let detail = inbox::review_thread(
        &req,
        id,
        input.cursor,
        &input.reason,
        command(&headers, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let tr = translator_for_actor(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(thread_reply(&detail, tr))
}

/// Who a notice reached. `view` (`unopened`, `opened` or `all`) narrows and counts it (046).
async fn recipients(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let (cursor, limit) = page(&q, &auth)?;
    let notice = id(&p, "noticeId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let mut rows = inbox::recipient_status(&req, notice, None, crate::web::inbox::ALL)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let read = rows.iter().filter(|p| has_opened(&p.state)).count();
    let views = json!([{"key": "unopened", "count": rows.len() - read}, {"key": "opened", "count": read}, {"key": "all", "count": rows.len()}]);
    match q.get("view").map(String::as_str) {
        Some("unopened") => rows.retain(|p| !has_opened(&p.state)),
        Some("opened") => rows.retain(|p| has_opened(&p.state)),
        _ => {}
    }
    if let Some(text) = q.get("q") {
        rows.retain(|p| crate::web::inbox::finds(p, text));
    }
    let total = rows.len();
    rows.retain(|p| cursor.is_none_or(|after| p.id > after));
    let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1].id);
    let items: Vec<_> = rows
        .iter()
        .take(limit as usize)
        .map(|p| {
            json!({"id": p.id, "label": p.label,
        "role": p.role, "pupils": p.pupils, "state": p.state, "active": p.active, "canCall": false, "callChildren": []})
        })
        .collect();
    let mut body = json!({"items": items, "nextCursor": next});
    // Only for a client that asks for a view: the installed apps refuse keys they do not know.
    if q.contains_key("view") {
        body["views"] = views;
        body["total"] = json!(total);
    }
    Ok(reply(StatusCode::OK, &body))
}

async fn print_recipients(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(p): Path<HashMap<String, String>>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let notice = id(&p, "noticeId", &auth)?;
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::inbox::print_recipients(auth, &db, &services, notice, &form).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CorrectionInput {
    /// Absent keeps the title, blank removes it.
    #[serde(default)]
    title: Option<String>,
    sequence: i32,
    kind: String,
    body: String,
    reason: String,
    fresh_acknowledgement: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveInput {
    sequence: i32,
    reason: String,
}

async fn correct(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let n: CorrectionInput = read_json(&headers, &body)?;
    let significant = match n.kind.as_str() {
        "significant_correction" => true,
        "minor_correction" => false,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let id = id(&p, "noticeId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let outcome = inbox::change_notice(
        &req,
        id,
        n.sequence,
        command(&headers, &auth)?,
        &n.reason,
        inbox::Change::Correct {
            title: n.title.as_deref(),
            body: &n.body,
            significant,
            fresh_acknowledgement: n.fresh_acknowledgement,
        },
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let intent = inbox::dispatch::intent_for_revision(&req, id, outcome.sequence)
        .await
        .map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce(queue.as_ref().map(|q| &q.0), school, intent).await;
    Ok(reply(
        StatusCode::CREATED,
        &json!({ "id": outcome.id, "sequence": outcome.sequence }),
    ))
}

async fn archive(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let n: ArchiveInput = read_json(&headers, &body)?;
    let id = id(&p, "noticeId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let outcome = inbox::change_notice(
        &req,
        id,
        n.sequence,
        command(&headers, &auth)?,
        &n.reason,
        inbox::Change::Archive,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({ "id": outcome.id, "sequence": outcome.sequence }),
    ))
}

async fn history(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let cursor = q
        .get("cursor")
        .map(|v| {
            v.parse::<i32>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
        })
        .transpose()?;
    let limit = q
        .get("limit")
        .map(|v| {
            v.parse::<i64>()
                .ok()
                .filter(|n| (1..=50).contains(n))
                .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
        })
        .transpose()?
        .unwrap_or(25);
    let id = id(&p, "noticeId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let versions = inbox::history(&req, id, cursor, limit + 1)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let more = (versions.len() > limit as usize)
        .then(|| versions[limit as usize - 1].sequence.to_string());
    let items: Vec<_> = versions
        .iter()
        .take(limit as usize)
        .map(|v| {
            json!({"sequence": v.sequence, "kind": v.kind,
        "body": v.body, "at": v.at.to_rfc3339()})
        })
        .collect();
    Ok(reply(
        StatusCode::OK,
        &json!({ "items": items, "nextCursor": more }),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AgeBand {
    minimum_years: i32,
    maximum_years: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SettingsInput {
    office_primary: Option<Uuid>,
    office_backup: Option<Uuid>,
    urgent_primary: Option<Uuid>,
    urgent_backup: Option<Uuid>,
    student_question_ages: Vec<AgeBand>,
    sender_corrections: bool,
}

fn json_settings(s: &inbox::Settings) -> Value {
    let ages: Vec<_> = s
        .student_question_ages
        .iter()
        .map(|(first, last)| json!({"minimumYears": first, "maximumYears": last}))
        .collect();
    json!({"officePrimary": s.office_primary, "officeBackup": s.office_backup,
        "urgentPrimary": s.urgent_primary, "urgentBackup": s.urgent_backup, "studentQuestionAges": ages,
        "senderCorrections": s.sender_corrections})
}

async fn get_settings(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let settings = inbox::get_settings(&req)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json_settings(&settings)))
}

async fn set_settings(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: SettingsInput = read_json(&headers, &body)?;
    let options = inbox::Settings {
        office_primary: input.office_primary,
        office_backup: input.office_backup,
        urgent_primary: input.urgent_primary,
        urgent_backup: input.urgent_backup,
        student_question_ages: input
            .student_question_ages
            .into_iter()
            .map(|b| (b.minimum_years, b.maximum_years))
            .collect(),
        sender_corrections: input.sender_corrections,
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let settings = inbox::set_settings(&req, &options, command(&headers, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json_settings(&settings)))
}

async fn remind(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: ReceiptInput = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let reminder = inbox::remind(
        &req,
        id(&p, "noticeId", &auth)?,
        input.sequence,
        command(&headers, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce(queue.as_ref().map(|q| &q.0), school, reminder.intent_id).await;
    Ok(reply(
        StatusCode::CREATED,
        &json!({"id": reminder.id, "targetCount": reminder.target_count}),
    ))
}

async fn link(
    Extension(db): Extension<Db>,
    Path(locator): Path<String>,
    request: axum::extract::Request,
) -> Result<Response, Problem> {
    let (parts, _) = request.into_parts();
    let dispatch_id = delivery::parse_dispatch_query(parts.uri.query());
    let (auth, recipient) = delivery::link_auth(&parts, &locator)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let membership = req.actor.membership_id;
    let target = if let Some(notice) = inbox::dispatch::linked_notice(&req, recipient)
        .await.map_err(|e| auth.internal(e))?
    {
        if let Some(att) = inbox::dispatch::linked_attendance_target(&req, notice)
            .await.map_err(|e| auth.internal(e))?
        {
            let mut target = json!({
                "membershipId": membership,
                "destination": att.destination,
                "destinationId": att.id,
            });
            if let Some(date) = att.date {
                target["destinationDate"] = json!(date.to_string());
            }
            target
        } else {
            let item = inbox::child_item_ref(&req, notice)
                .await
                .map_err(|e| problem(&auth, e))?;
            json!({"membershipId": membership, "noticeId": notice,
                "childItem": item.map(|(student, kind)| json!({"studentId": student, "itemType": kind}))})
        }
    } else if let Some((kind, id)) = inbox::dispatch::linked_feature(&req, recipient)
        .await.map_err(|e| auth.internal(e))?
    {
        let mut target = json!({"membershipId": membership, "destination": kind});
        // 064: the week of the changed lesson.
        if matches!(kind.as_str(), "family_week" | "teacher_week")
            && let Some(date) = db::inbox::lesson_alert::linked_date(&req, recipient).await.map_err(|e| auth.internal(e))?
        {
            target["destinationDate"] = json!(date.to_string());
        }
        if let Some(id) = id {
            target["destinationId"] = json!(id);
            if kind == "voice_lesson"
                && let Some(child) = inbox::dispatch::linked_feature_pupil(&req, recipient)
                    .await.map_err(|e| auth.internal(e))?
            {
                let path = crate::school_host::school_path(
                    &req.actor.school.slug,
                    format_args!("/{}/voice-lessons/{id}?child={child}", req.actor.role.as_str()),
                );
                target["webPath"] = json!(path);
            }
        }
        target
    } else {
        let Some((route, target)) = db::staff_alerts::linked_staff_alert(&req, recipient)
            .await
            .map_err(|e| problem(&auth, e))?
        else {
            delivery::record_and_log_open(&req, &parts, dispatch_id, recipient, "not_found").await;
            return Err(auth.problem(ProblemCode::NotFound));
        };
        json!({"membershipId": membership, "staffAlert": {"route": route, "id": target}})
    };
    delivery::record_and_log_open(&req, &parts, dispatch_id, recipient, "ok").await;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &target))
}

async fn preferences(
    auth: Auth,
    Extension(db): Extension<Db>,
    public_key: Option<Extension<delivery::WebPushPublicKey>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let prefs = inbox::dispatch::preferences(&req)
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "emailEnabled": prefs.email_enabled, "pushRegistered": !prefs.registrations.is_empty(),
            "webPushPublicKey": public_key.map(|key| key.0.0), "demo": cfg!(feature = "demo"),
        }),
    ))
}

/// Demo workspaces mail to their mailbox; elsewhere email needs a sign-in address (050 FR-006).
pub(crate) fn email_available(actor: &db::context::Actor) -> bool {
    cfg!(feature = "demo") || !actor.account_email.is_empty()
}

/// The categories the role's settings list (a category appears once its delivery exists, 037
/// FR-002), with the effective push and email values. Mandatory push is always on.
async fn category_list(req: &db::context::Request<'_>, auth: &Auth, config: &Config) -> Result<Value, Problem> {
    let voice_offered = crate::web::voice_lessons::offered(config, req.actor.school_id).await;
    let push = db::notifications::preferences(req)
        .await
        .map_err(|e| problem(auth, e))?;
    let email = db::notifications::email_preferences(req)
        .await
        .map_err(|e| problem(auth, e))?;
    let categories: Vec<Value> = domain::notifications::Category::ALL
        .into_iter()
        .filter(|category| crate::web::voice_lessons::notification_available(*category, req.actor.role, voice_offered))
        .map(|category| {
            let value = push.iter().find(|(key, _)| *key == category).map(|(_, enabled)| *enabled);
            json!({"category": category.code(), "mandatory": category.mandatory(), "enabled": category.enabled(value),
                "emailEnabled": email.contains(&(category, true))})
        })
        .collect();
    Ok(json!({"categories": categories, "emailAvailable": email_available(&req.actor)}))
}

async fn notification_categories(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let body = category_list(&req, &auth, &config).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Channel {
    #[default]
    Push,
    Email,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NotificationCategoryInput {
    category: String,
    enabled: bool,
    #[serde(default)]
    channel: Channel,
}

async fn set_notification_category(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: NotificationCategoryInput = read_json(&headers, &body)?;
    let invalid = || {
        reply(
            StatusCode::BAD_REQUEST,
            &json!({"code": "invalid_notification_category"}),
        )
    };
    // Only push is locked for a mandatory category (050 FR-004).
    let Some(category) = domain::notifications::Category::parse(&input.category)
        .filter(|c| input.channel == Channel::Email || !c.mandatory())
    else {
        return Ok(invalid());
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // A category the settings do not list for this role cannot be changed either (037 FR-002).
    if !crate::web::voice_lessons::notification_available(category, req.actor.role, crate::web::voice_lessons::offered(&config, req.actor.school_id).await) {
        return Ok(invalid());
    }
    match input.channel {
        Channel::Push => db::notifications::set_preference(&req, category, input.enabled).await,
        // Turning email off always works.
        Channel::Email if input.enabled && !email_available(&req.actor) => {
            return Ok(reply(StatusCode::CONFLICT, &json!({"code": "email_unavailable"})));
        }
        Channel::Email => db::notifications::set_email_preference(&req, category, input.enabled).await,
    }
    .map_err(|e| problem(&auth, e))?;
    let body = category_list(&req, &auth, &config).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmailPreference {
    enabled: bool,
}

async fn email_preference(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: EmailPreference = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::dispatch::set_email(&req, input.enabled, command(&headers, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(axum::response::IntoResponse::into_response((
        StatusCode::NO_CONTENT,
        [(axum::http::header::CACHE_CONTROL, "no-store")],
    )))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum DeviceInput {
    Fcm {
        token: String,
    },
    Apns {
        token: String,
    },
    WebPush {
        endpoint: String,
        p256dh: String,
        auth: String,
    },
    Demo,
}

impl DeviceInput {
    fn validated(&self) -> Option<inbox::dispatch::Device<'_>> {
        use inbox::dispatch::Device;
        match self {
            Self::Demo if cfg!(feature = "demo") => Some(Device::Demo),
            Self::Fcm { token } if !cfg!(feature = "demo") && delivery::valid_fcm_token(token) => {
                Some(Device::Fcm(token))
            }
            Self::Apns { token }
                if !cfg!(feature = "demo") && delivery::valid_apns_token(token) =>
            {
                Some(Device::Apns(token))
            }
            Self::WebPush {
                endpoint,
                p256dh,
                auth,
            } if !cfg!(feature = "demo") && delivery::valid_web_push(endpoint, p256dh, auth) => {
                Some(Device::WebPush {
                    endpoint,
                    p256dh,
                    auth,
                })
            }
            _ => None,
        }
    }
}

async fn register_device(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input: DeviceInput = read_json(&headers, &body)?;
    let device = input
        .validated()
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let registration = inbox::dispatch::register(&req, device, command(&headers, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::CREATED,
        &json!({"registrationId": registration}),
    ))
}

async fn revoke_device(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::dispatch::revoke(
        &req,
        id(&p, "registrationId", &auth)?,
        command(&headers, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(axum::response::IntoResponse::into_response((
        StatusCode::NO_CONTENT,
        [(axum::http::header::CACHE_CONTROL, "no-store")],
    )))
}

async fn print_notices(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::inbox::print_notices(auth, &db, &services, &form).await
}

async fn print_threads(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::inbox::threads::print_threads(auth, &db, &services, &form).await
}
