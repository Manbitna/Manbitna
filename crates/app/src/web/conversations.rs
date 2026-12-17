//! Server-rendered Arabic RTL school conversations workspace (feature 031, FR-001–FR-011).
//!
//! Routes:
//! - `GET/POST /s/{slug}/{role}/conversations` (list + create room)
//! - `POST /s/{slug}/{role}/conversations/settings` (school opt-in toggles)
//! - `GET /s/{slug}/{role}/conversations/{id}` (conversation detail: group chat or notice discussion)
//! - `POST /s/{slug}/{role}/conversations/{id}/posts` (send message / question / answer / poll)
//! - `POST /s/{slug}/{role}/conversations/{id}/me` (mute / mark read)
//! - `POST /s/{slug}/{role}/conversations/{id}/vote` (useful / like / poll vote)
//! - `POST /s/{slug}/{role}/conversations/{id}/reports` (report post)
//! - `POST /s/{slug}/{role}/conversations/{id}/actions` (moderation & linked corrections)
//!
//! All state mutations work without JavaScript via standard POST + 303 redirects, and progressively
//! enhance with `static/js/conversations.js` (isolated in-memory drafts, optimistic pending/retry,
//! live reach preview, and `manbitna.live.v1` WebSocket refresh).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::conversations::{
    self, Refusal,
    moderation::{ActionInput, CreateReportInput, Report},
    posts::{CreatePostInput, Post, VoteInput},
    rooms::{ConversationSummary, CreateRoomInput, OrganiserOptions},
    settings::{self, Settings},
};
use domain::Action;
use domain::conversations::{
    ConversationKind, ConversationState, ModerationAction, SegmentRule, VoteKind,
};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::conversations::live::LiveHandle;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::Tab;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    const BASE: &str = "/s/{slug}/{role}/conversations";
    Router::new()
        .route(BASE, get(list).post(create_room))
        .route(&format!("{BASE}/preview"), post(preview_room_web))
        .route(&format!("{BASE}/settings"), post(update_settings))
        .route(&format!("{BASE}/{{id}}"), get(detail))
        .route(&format!("{BASE}/{{id}}/posts"), post(create_post))
        .route(&format!("{BASE}/{{id}}/me"), post(update_me))
        .route(&format!("{BASE}/{{id}}/vote"), post(vote_post))
        .route(&format!("{BASE}/{{id}}/reports"), post(create_report))
        .route(&format!("{BASE}/{{id}}/actions"), post(perform_action))
}

fn base(req: &Request<'_>) -> String {
    school_path(
        &req.actor.school.slug,
        format_args!("/{}/conversations", req.actor.role.as_str()),
    )
}

fn inbox_base(req: &Request<'_>) -> String {
    school_path(
        &req.actor.school.slug,
        format_args!("/{}/inbox", req.actor.role.as_str()),
    )
}

fn enc(s: &str) -> String {
    form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn secret(services: Option<&Services>) -> String {
    services
        .map(|s| s.settings.otp_pepper.clone())
        .unwrap_or_else(|| "dev-conversations-secret".to_string())
}

fn refusal_message(tr: Translator, err: &Refusal) -> String {
    match err {
        Refusal::Closed | Refusal::Disabled => tr.t("conversations-error-closed"),
        Refusal::PreviewChanged | Refusal::KeyReused | Refusal::Conflict => {
            tr.t("conversations-error-conflict")
        }
        Refusal::Forbidden | Refusal::Missing => tr.t("conversations-error-denied"),
        Refusal::Invalid | Refusal::Db(_) => tr.t("conversations-error-invalid"),
    }
}

struct SummaryRow {
    id: Uuid,
    href: String,
    icon: &'static str,
    tile_class: &'static str,
    selected: bool,
    name: String,
    excerpt: String,
    updated: String,
    updated_full: String,
    unread_count: i64,
}

struct SearchRow {
    href: String,
    conversation_name: String,
    author_label: String,
    excerpt: String,
    when: String,
}

struct PollOptRow {
    id: Uuid,
    label: String,
    votes: i64,
    percent: i64,
    selected: bool,
}

struct PostRow {
    id: Uuid,
    post_pos: i64,
    author_label: String,
    avatar_initial: String,
    avatar_class: &'static str,
    is_own: bool,
    is_official_answer: bool,
    body: String,
    when: String,
    when_full: String,
    useful_count: i64,
    useful_voted: bool,
    like_count: i64,
    liked: bool,
    quoted_post_id: Option<Uuid>,
    quoted_author: Option<String>,
    quoted_body: Option<String>,
    corrects_post_id: Option<Uuid>,
    poll_options: Vec<PollOptRow>,
    poll_total: i64,
    answers: Vec<PostRow>,
}

struct ReportRow {
    reason: String,
    status: String,
    when: String,
}

struct ActiveConversation {
    summary: ConversationSummary,
    icon: &'static str,
    tile_class: &'static str,
    detail_base: String,
    inbox_notice_href: Option<String>,
    notice_body: Option<String>,
    notice_author: Option<String>,
    notice_when: Option<String>,
    is_discussion: bool,
    is_room: bool,
    total_posts: usize,
    state_banner: Option<String>,
    posts: Vec<PostRow>,
    reports: Vec<ReportRow>,
    staff_options: Vec<db::conversations::rooms::StaffMemberOption>,
}

#[derive(Template)]
#[template(path = "conversations/workspace.html")]
struct WorkspacePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    detail_mode: bool,
    base: String,
    membership_id: Uuid,
    school_slug: String,
    role_str: String,
    notice: Option<String>,
    problem: Option<String>,
    tabs: Vec<Tab>,
    query: String,
    items: Vec<SummaryRow>,
    search_hits: Vec<SearchRow>,
    active: Option<ActiveConversation>,
    options: OrganiserOptions,
    settings: Settings,
    can_manage_settings: bool,
    live_enabled: bool,
    client_id: Uuid,
}

fn state_label(tr: Translator, state: ConversationState) -> String {
    match state {
        ConversationState::Active => String::new(),
        ConversationState::Paused => tr.t("conversations-paused-banner"),
        ConversationState::Closed => tr.t("conversations-closed-banner"),
        ConversationState::Archived => tr.t("conversations-archived-banner"),
    }
}

fn initial_char(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "م".to_string())
}

fn avatar_class(name: &str) -> &'static str {
    let hash = name.bytes().fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    match hash % 5 {
        0 => "conv-c0",
        1 => "conv-c1",
        2 => "conv-c2",
        3 => "conv-c3",
        _ => "conv-c4",
    }
}

fn conversation_visual(s: &ConversationSummary) -> (&'static str, &'static str) {
    if s.kind == ConversationKind::NoticeDiscussion {
        ("bell", "conv-c5")
    } else if s.includes_guardians {
        ("school", "conv-c3")
    } else {
        ("users", "conv-c0")
    }
}

fn relative_time(tr: Translator, now_ms: u64, at: chrono::DateTime<chrono::Utc>) -> String {
    let now_secs = (now_ms / 1000) as i64;
    let diff = now_secs - at.timestamp();
    if diff < 10 {
        tr.t("conversations-time-now")
    } else if diff < 60 {
        tr.t_args("conversations-time-secs", &Args::new().num("n", diff))
    } else if diff < 3600 {
        tr.t_args("conversations-time-mins", &Args::new().num("n", diff / 60))
    } else if diff < 86_400 {
        tr.t_args("conversations-time-hours", &Args::new().num("n", diff / 3600))
    } else {
        tr.t_args("conversations-time-days", &Args::new().num("n", diff / 86_400))
    }
}

fn shape_post(p: &Post, fmt: &SchoolFormat, tr: Translator, now_ms: u64) -> PostRow {
    let poll_total: i64 = p.poll_options.iter().map(|o| o.votes).sum();
    let poll_options = p
        .poll_options
        .iter()
        .map(|o| PollOptRow {
            id: o.id,
            label: o.label.clone(),
            votes: o.votes,
            percent: if poll_total > 0 {
                (o.votes * 100) / poll_total
            } else {
                0
            },
            selected: o.selected,
        })
        .collect();
    PostRow {
        id: p.id,
        post_pos: p.post_pos,
        avatar_initial: initial_char(&p.author_label),
        avatar_class: avatar_class(&p.author_label),
        author_label: p.author_label.clone(),
        is_own: p.is_own,
        is_official_answer: p.is_official_answer,
        body: p.body.clone(),
        when: relative_time(tr, now_ms, p.created_at),
        when_full: fmt.datetime(p.created_at),
        useful_count: p.useful_count,
        useful_voted: p.useful_voted,
        like_count: p.like_count,
        liked: p.liked,
        quoted_post_id: p.quoted_post.as_ref().map(|q| q.post_id),
        quoted_author: p.quoted_post.as_ref().map(|q| q.author_label.clone()),
        quoted_body: p.quoted_post.as_ref().map(|q| {
            let mut chars = q.body.chars();
            let head: String = chars.by_ref().take(160).collect();
            if chars.next().is_some() { format!("{head}…") } else { head }
        }),
        corrects_post_id: p.corrects_post_id,
        poll_options,
        poll_total,
        answers: vec![],
    }
}

async fn render_workspace(
    auth: Auth,
    db: Db,
    live: Option<Extension<LiveHandle>>,
    cfg: Config,
    headers: HeaderMap,
    q: HashMap<String, String>,
    requested_id: Option<Uuid>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }

    let filter = q.get("kind").map(String::as_str).unwrap_or("all");
    let kind = match filter {
        "notice_discussion" => Some(ConversationKind::NoticeDiscussion),
        "group_room" => Some(ConversationKind::GroupRoom),
        _ => None,
    };
    let search_q = q.get("q").cloned().unwrap_or_default();

    let conv_base = base(&req);
    let inb_base = inbox_base(&req);
    let now_ms = (cfg.now_ms)();
    let (tr, layout, shell) = chrome(&req, &auth, "conversations-title").await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let guardian_label = tr.t("conversations-guardian-label");

    let summaries = conversations::rooms::list(&req, kind, false)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    let opts = conversations::rooms::get_options(&req)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    let conv_settings = settings::get(&req)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    let can_manage = settings::can_manage(&req);

    let search_hits = if !search_q.trim().is_empty() {
        conversations::search::search(&req, &search_q, 25, &guardian_label)
            .await
            .map_err(|e| auth.internal(format!("{e:?}")))?
            .into_iter()
            .map(|h| SearchRow {
                href: format!("{conv_base}/{}", h.conversation_id),
                conversation_name: h.conversation_name,
                author_label: h.author_label,
                excerpt: h.excerpt,
                when: relative_time(tr, now_ms, h.created_at),
            })
            .collect()
    } else {
        vec![]
    };

    // On desktop /conversations (no explicit id), pre-load the first eligible conversation so the
    // split-pane opens immediately to live content just like the prototype.
    let active_id = requested_id.or_else(|| summaries.first().map(|s| s.id));
    let membership_id = req.actor.membership_id;

    let active = match active_id {
        Some(cid) => {
            let page_data = match conversations::posts::get_changes(&req, cid, None, 50, &guardian_label).await {
                Ok(p) => p,
                Err(Refusal::Missing | Refusal::Forbidden) if requested_id.is_some() => {
                    return Err(auth.problem(ProblemCode::NotFound));
                }
                Err(_) => return Ok(see_other(&conv_base)),
            };
            if requested_id.is_some() && page_data.conversation.last_post_pos > 0 {
                let _ = conversations::posts::update_participation(
                    &req,
                    cid,
                    Some(page_data.conversation.last_post_pos),
                    None,
                )
                .await;
            }
            let reports: Vec<ReportRow> = if page_data.conversation.can_moderate {
                conversations::moderation::list_reports(&req, cid)
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .map(|r: Report| ReportRow {
                        reason: r.reason,
                        status: r.status,
                        when: fmt.datetime(r.created_at),
                    })
                    .collect()
            } else {
                vec![]
            };
            let (notice_body, notice_author, notice_when) = match page_data.conversation.notice_id {
                Some(nid) => match db::inbox::get_notice(&req, nid).await {
                    Ok(Some(n)) => (
                        Some(n.body),
                        Some(n.attribution_label),
                        Some(fmt.datetime(n.published_at)),
                    ),
                    _ => (None, None, None),
                },
                None => (None, None, None),
            };
            let is_discussion = page_data.conversation.kind == ConversationKind::NoticeDiscussion;
            let is_room = !is_discussion;
            let total_posts = page_data.posts.len();
            let mut posts: Vec<PostRow> = Vec::new();
            if is_discussion {
                let mut by_parent: HashMap<Uuid, Vec<PostRow>> = HashMap::new();
                let mut roots = Vec::new();
                for p in &page_data.posts {
                    if let Some(pid) = p.parent_post_id {
                        by_parent.entry(pid).or_default().push(shape_post(p, &fmt, tr, now_ms));
                    } else {
                        roots.push(shape_post(p, &fmt, tr, now_ms));
                    }
                }
                for mut root in roots {
                    if let Some(ans) = by_parent.remove(&root.id) {
                        root.answers = ans;
                    }
                    posts.push(root);
                }
            } else {
                posts = page_data.posts.iter().map(|p| shape_post(p, &fmt, tr, now_ms)).collect();
            }
            let state_banner = match page_data.conversation.state {
                ConversationState::Active if !page_data.conversation.can_post => {
                    Some(tr.t("conversations-disabled-banner"))
                }
                ConversationState::Active => None,
                other => Some(state_label(tr, other)),
            };
            let (icon, tile_class) = conversation_visual(&page_data.conversation);
            let inbox_notice_href = page_data
                .conversation
                .notice_id
                .map(|nid| format!("{inb_base}/notices/{nid}"));
            let staff_options = if page_data.conversation.can_moderate {
                opts.staff.clone()
            } else {
                vec![]
            };
            Some(ActiveConversation {
                summary: page_data.conversation,
                icon,
                tile_class,
                detail_base: format!("{conv_base}/{cid}"),
                inbox_notice_href,
                notice_body,
                notice_author,
                notice_when,
                is_discussion,
                is_room,
                total_posts,
                state_banner,
                posts,
                reports,
                staff_options,
            })
        }
        None => None,
    };

    let school_slug = req.actor.school.slug.clone();
    let role_str = req.actor.role.as_str().to_string();
    req.commit().await.map_err(|e| auth.internal(e))?;

    let selected_id = active.as_ref().map(|a| a.summary.id);
    let items: Vec<SummaryRow> = summaries
        .into_iter()
        .map(|s| {
            let (icon, tile_class) = conversation_visual(&s);
            let is_sel = selected_id == Some(s.id);
            let unread = if is_sel && requested_id.is_some() { 0 } else { s.unread_count };
            SummaryRow {
                id: s.id,
                href: format!("{conv_base}/{}", s.id),
                icon,
                tile_class,
                selected: is_sel,
                name: s.name,
                excerpt: s.latest_excerpt.unwrap_or(s.purpose),
                updated: relative_time(tr, now_ms, s.updated_at),
                updated_full: fmt.datetime(s.updated_at),
                unread_count: unread,
            }
        })
        .collect();

    let tabs = vec![
        Tab {
            label: tr.t("conversations-filter-all"),
            href: conv_base.clone(),
            selected: filter == "all",
            badge: String::new(),
        },
        Tab {
            label: tr.t("conversations-filter-notices"),
            href: format!("{conv_base}?kind=notice_discussion"),
            selected: filter == "notice_discussion",
            badge: String::new(),
        },
        Tab {
            label: tr.t("conversations-filter-groups"),
            href: format!("{conv_base}?kind=group_room"),
            selected: filter == "group_room",
            badge: String::new(),
        },
    ];

    let notice = q.get("saved").map(|code| match code.as_str() {
        "settings" => tr.t("conversations-settings-saved"),
        "reported" => tr.t("conversations-report-sent"),
        _ => tr.t("conversations-create-btn"),
    });
    let problem = q.get("err").cloned();

    let page = WorkspacePage {
        layout,
        tr,
        shell,
        detail_mode: requested_id.is_some(),
        base: conv_base,
        membership_id,
        school_slug,
        role_str,
        notice,
        problem,
        tabs,
        query: search_q,
        items,
        search_hits,
        active,
        options: opts,
        settings: conv_settings,
        can_manage_settings: can_manage,
        live_enabled: live.as_ref().is_some_and(|l| l.0.is_enabled()),
        client_id: uuid_v7((cfg.now_ms)()),
    };
    render(StatusCode::OK, &page, &headers).map(no_store)
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    live: Option<Extension<LiveHandle>>,
    State(cfg): State<Config>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    render_workspace(auth, db, live, cfg, headers, q, None).await
}

async fn preview_room_web(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Seg {
        kind: String,
        group_id: Option<Uuid>,
        membership_id: Option<Uuid>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Body {
        segments: Vec<Seg>,
    }
    let input: Body = crate::api::read_json(&headers, &body)?;
    let segments: Option<Vec<SegmentRule>> = input
        .segments
        .into_iter()
        .map(|s| match s.kind.as_str() {
            "all_staff" => Some(SegmentRule::AllStaff),
            "teachers_only" => Some(SegmentRule::TeachersOnly),
            "group_teachers" => Some(SegmentRule::GroupTeachers(s.group_id?)),
            "group_guardians" => Some(SegmentRule::GroupGuardians(s.group_id?)),
            "committee_member" => Some(SegmentRule::CommitteeMember(s.membership_id?)),
            _ => None,
        })
        .collect();
    let segments = segments.ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;

    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::CreateConversationRoom) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let prev = conversations::rooms::preview_room(&req, &segments, None)
        .await
        .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(crate::api::reply(
        StatusCode::OK,
        &serde_json::json!({
            "uniqueReach": prev.unique_reach,
            "previewToken": prev.preview_token,
        }),
    ))
}

async fn create_room(
    auth: Auth,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    State(cfg): State<Config>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::CreateConversationRoom) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let school_id = req.actor.school_id;
    let tr = crate::page::translator_for_actor(&req.actor);
    let conv_base = base(&req);

    let client_id = form
        .get("client_id")
        .and_then(|s| Uuid::parse_str(s).ok())
        .unwrap_or_else(|| uuid_v7((cfg.now_ms)()));
    let return_id = form
        .get("return_id")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());
    let name = form.get("name").unwrap_or_default().to_string();
    let purpose = form.get("purpose").unwrap_or_default().to_string();
    let moderator = form
        .get("moderator_membership_id")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());

    let mut segments = Vec::new();
    if form.get("seg_all_staff").is_some() {
        segments.push(SegmentRule::AllStaff);
    }
    if form.get("seg_teachers_only").is_some() {
        segments.push(SegmentRule::TeachersOnly);
    }
    for gid in form.all("seg_group_teachers") {
        if let Ok(id) = Uuid::parse_str(gid) {
            segments.push(SegmentRule::GroupTeachers(id));
        }
    }
    for gid in form.all("seg_group_guardians") {
        if let Ok(id) = Uuid::parse_str(gid) {
            segments.push(SegmentRule::GroupGuardians(id));
        }
    }
    for mid in form.all("seg_committee") {
        if let Ok(id) = Uuid::parse_str(mid) {
            segments.push(SegmentRule::CommitteeMember(id));
        }
    }

    // For no-JS form POSTs without a precomputed preview_token, compute the preview in the same tx.
    let preview_token = match form.get("preview_token").filter(|s| !s.is_empty()) {
        Some(tok) => tok.to_string(),
        None => match conversations::rooms::preview_room(&req, &segments, moderator).await {
            Ok(p) => p.preview_token,
            Err(e) => {
                let msg = refusal_message(tr, &e);
                return Ok(see_other(&format!("{conv_base}?err={}", enc(&msg))));
            }
        },
    };

    match conversations::rooms::create_room(
        &req,
        CreateRoomInput {
            client_id,
            name,
            purpose,
            segments,
            moderator_membership_id: moderator,
            preview_token,
        },
    )
    .await
    {
        Ok(summary) => {
            let wake_memberships = conversations::rooms::wake_members(&req, summary.id)
                .await
                .unwrap_or_default();
            req.commit().await.map_err(|e| auth.internal(e))?;
            if let Some(Extension(hub)) = live {
                let sec = secret(services.as_ref().map(|s| &s.0));
                hub.wake_members(&sec, school_id, &wake_memberships).await;
            }
            let target = match return_id {
                Some(id) => format!("{conv_base}/{id}"),
                None => conv_base,
            };
            Ok(see_other(&target))
        }
        Err(e) => {
            let msg = refusal_message(tr, &e);
            Ok(see_other(&format!("{conv_base}?err={}", enc(&msg))))
        }
    }
}

async fn update_settings(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageConversationSettings) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let conv_base = base(&req);
    let client_id = form
        .get("client_id")
        .and_then(|s| Uuid::parse_str(s).ok())
        .unwrap_or_else(|| uuid_v7((cfg.now_ms)()));
    let reason = form.get("reason").unwrap_or_default();
    let next = Settings {
        group_chat_enabled: form.get("group_chat_enabled").is_some(),
        notice_discussions_enabled: form.get("notice_discussions_enabled").is_some(),
    };

    match settings::update(&req, client_id, next, reason).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{conv_base}?saved=settings")))
        }
        Err(e) => {
            let msg = refusal_message(tr, &e);
            Ok(see_other(&format!("{conv_base}?err={}", enc(&msg))))
        }
    }
}

async fn detail(
    auth: Auth,
    Extension(db): Extension<Db>,
    live: Option<Extension<LiveHandle>>,
    State(cfg): State<Config>,
    headers: HeaderMap,
    Path((_, _, conversation_id)): Path<(String, String, Uuid)>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    render_workspace(auth, db, live, cfg, headers, q, Some(conversation_id)).await
}

async fn create_post(
    auth: Auth,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    State(cfg): State<Config>,
    Path((_, _, conversation_id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let guardian_label = tr.t("conversations-guardian-label");
    let target = format!("{}/{conversation_id}", base(&req));
    let school_id = req.actor.school_id;

    let client_id = form
        .get("client_id")
        .and_then(|s| Uuid::parse_str(s).ok())
        .unwrap_or_else(|| uuid_v7((cfg.now_ms)()));
    let text = form.get("text").unwrap_or_default().to_string();
    let parent_post_id = form
        .get("parent_post_id")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());
    let quoted_post_id = form
        .get("quoted_post_id")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());
    let poll_options: Vec<String> = form
        .all("poll_option")
        .into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let poll_options = if poll_options.is_empty() {
        None
    } else {
        Some(poll_options)
    };

    match conversations::posts::create_post(
        &req,
        conversation_id,
        CreatePostInput {
            client_id,
            text,
            parent_post_id,
            quoted_post_id,
            poll_options,
        },
        &guardian_label,
    )
    .await
    {
        Ok(created) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            if let Some(Extension(hub)) = live {
                let sec = secret(services.as_ref().map(|s| &s.0));
                hub.wake_members(&sec, school_id, &created.wake_memberships)
                    .await;
            }
            Ok(see_other(&target))
        }
        Err(e) => {
            let msg = refusal_message(tr, &e);
            Ok(see_other(&format!("{target}?err={}", enc(&msg))))
        }
    }
}

async fn update_me(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, conversation_id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let target = format!("{}/{conversation_id}", base(&req));
    let muted = form.get("muted").map(|v| v == "1" || v == "true");
    let last_read = form.get("last_read_pos").and_then(|v| v.parse::<i64>().ok());
    let _ = conversations::posts::update_participation(&req, conversation_id, last_read, muted).await;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&target))
}

async fn vote_post(
    auth: Auth,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    State(cfg): State<Config>,
    Path((_, _, conversation_id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let target = format!("{}/{conversation_id}", base(&req));
    let school_id = req.actor.school_id;

    let Some(post_id) = form.get("post_id").and_then(|s| Uuid::parse_str(s).ok()) else {
        return Ok(see_other(&target));
    };
    let Some(vote_kind) = form.get("vote_kind").and_then(VoteKind::parse) else {
        return Ok(see_other(&target));
    };
    let active = form.get("active").map(|v| v == "1" || v == "true");
    let poll_option_id = form
        .get("poll_option_id")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());
    let client_id = uuid_v7((cfg.now_ms)());

    if let Ok(res) = conversations::posts::vote(
        &req,
        conversation_id,
        post_id,
        VoteInput {
            client_id,
            vote_kind,
            active,
            poll_option_id,
        },
    )
    .await
    {
        req.commit().await.map_err(|e| auth.internal(e))?;
        if let Some(Extension(hub)) = live {
            let sec = secret(services.as_ref().map(|s| &s.0));
            hub.wake_members(&sec, school_id, &res.wake_memberships)
                .await;
        }
    }
    Ok(see_other(&target))
}

async fn create_report(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path((_, _, conversation_id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let target = format!("{}/{conversation_id}", base(&req));
    let Some(post_id) = form.get("post_id").and_then(|s| Uuid::parse_str(s).ok()) else {
        return Ok(see_other(&target));
    };
    let reason = form.get("reason").unwrap_or_default().to_string();
    let client_id = uuid_v7((cfg.now_ms)());

    match conversations::moderation::create_report(
        &req,
        conversation_id,
        CreateReportInput {
            client_id,
            post_id,
            reason,
        },
    )
    .await
    {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{target}?saved=reported")))
        }
        Err(e) => {
            let msg = refusal_message(tr, &e);
            Ok(see_other(&format!("{target}?err={}", enc(&msg))))
        }
    }
}

async fn perform_action(
    auth: Auth,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
    live: Option<Extension<LiveHandle>>,
    State(cfg): State<Config>,
    Path((_, _, conversation_id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let guardian_label = tr.t("conversations-guardian-label");
    let target = format!("{}/{conversation_id}", base(&req));
    let school_id = req.actor.school_id;

    let Some(action) = form.get("action").and_then(ModerationAction::parse) else {
        return Ok(see_other(&target));
    };
    let target_post_id = form
        .get("target_post_id")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());
    let moderator_membership_id = form
        .get("moderator_membership_id")
        .filter(|s| !s.is_empty())
        .and_then(|s| Uuid::parse_str(s).ok());
    let correction_text = form
        .get("correction_text")
        .filter(|s| !s.is_empty())
        .map(String::from);
    let reason = form.get("reason").unwrap_or_default().to_string();
    let client_id = uuid_v7((cfg.now_ms)());

    match conversations::moderation::perform_action(
        &req,
        conversation_id,
        ActionInput {
            client_id,
            action,
            target_post_id,
            moderator_membership_id,
            correction_text,
            reason,
        },
        &guardian_label,
    )
    .await
    {
        Ok(res) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            if let Some(Extension(hub)) = live {
                let sec = secret(services.as_ref().map(|s| &s.0));
                hub.wake_members(&sec, school_id, &res.wake_memberships)
                    .await;
            }
            Ok(see_other(&target))
        }
        Err(e) => {
            let msg = refusal_message(tr, &e);
            Ok(see_other(&format!("{target}?err={}", enc(&msg))))
        }
    }
}
