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

use std::collections::{HashMap, HashSet};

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
    direct::{self, Audience, Opened},
    messages,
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
        .route(&format!("{BASE}/direct"), post(open_direct))
        .route(&format!("{BASE}/write"), get(write))
        .route(&format!("{BASE}/reports/{{report_id}}"), post(close_direct_report))
        .route(&format!("{BASE}/{{id}}"), get(detail))
        .route(&format!("{BASE}/{{id}}/review"), post(review_direct))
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
    kind_label: String,
    excerpt: String,
    /// A private thread's last message, on its own line: its second line already says what it is about.
    last: String,
    updated: String,
    updated_full: String,
    unread_count: i64,
}

struct FilterRow {
    href: String,
    label: String,
    icon: &'static str,
    selected: bool,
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

struct ReviewNotice {
    text: String,
}

/// 054: a person in the new-message picker.
struct PersonRow {
    person_id: Uuid,
    name: String,
    audience: &'static str,
    detail: String,
    joined: bool,
    phone: Option<String>,
}

struct Picker {
    query: String,
    sections: Vec<(String, Vec<PersonRow>)>,
    more: bool,
    /// 054 FR-022: the announcement composer, for the roles that write one.
    notice_href: Option<String>,
}

/// 054: an open report on a private conversation, for the director and administrators.
struct DirectReportRow {
    id: Uuid,
    conversation_id: Uuid,
    participants: String,
    reason: String,
    when: String,
    key: Uuid,
}

/// 054 FR-008: one reading of a reported conversation. Nothing links back to it.
struct ReviewView {
    participants: String,
    posts: Vec<PostRow>,
}

/// The side panels 054 adds to the workspace.
#[derive(Default)]
struct Extra {
    review: Option<(Uuid, String, Uuid)>,
}

struct ActiveConversation {
    summary: ConversationSummary,
    is_direct: bool,
    peer_role: String,
    profile_href: Option<String>,
    reviews: Vec<ReviewNotice>,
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
    search_rows: Vec<SummaryRow>,
    search_people: Vec<PersonRow>,
    filters: Vec<FilterRow>,
    only: String,
    next_href: Option<String>,
    active: Option<ActiveConversation>,
    /// Text the message field opens with; the person edits and sends it.
    draft: String,
    options: OrganiserOptions,
    settings: Settings,
    can_manage_settings: bool,
    live_enabled: bool,
    client_id: Uuid,
    can_write: bool,
    enquiry_href: Option<String>,
    picker: Option<Picker>,
    can_review: bool,
    open_reports: usize,
    reports: Option<Vec<DirectReportRow>>,
    review: Option<ReviewView>,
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
    if s.kind == ConversationKind::Direct {
        ("message-circle", "conv-c1")
    } else if s.kind == ConversationKind::NoticeDiscussion {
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
    extra: Extra,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }

    let filter = q.get("kind").and_then(|v| messages::Kind::parse(v).map(|k| (v.as_str(), k)));
    let (filter, kind) = filter.unwrap_or(("all", messages::Kind::All));
    let only = q.get("only").and_then(|v| messages::Only::parse(v));
    let only_value = only.and(q.get("only")).cloned().unwrap_or_default();
    let before = q.get("before").and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok()).map(|at| at.to_utc());
    let search_q = q.get("q").cloned().unwrap_or_default();

    let conv_base = base(&req);
    let inb_base = inbox_base(&req);
    let now_ms = (cfg.now_ms)();
    let (tr, layout, shell) = chrome(&req, &auth, "conversations-title").await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let guardian_label = tr.t("conversations-guardian-label");

    let listing = messages::list(&req, kind, only, before)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    let unread_total = conversations::rooms::unread_total(&req)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    let opts = conversations::rooms::get_options(&req)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    let conv_settings = settings::get(&req)
        .await
        .map_err(|e| auth.internal(format!("{e:?}")))?;
    let can_manage = settings::can_manage(&req);

    let found = if search_q.trim().is_empty() {
        None
    } else {
        Some(messages::search(&req, &search_q, &guardian_label).await.map_err(|e| auth.internal(format!("{e:?}")))?)
    };

    // On desktop /conversations (no explicit id), pre-load the first eligible conversation so the
    // split-pane opens immediately to live content just like the prototype.
    let picking = q.contains_key("new");
    let can_write = !matches!(req.actor.role, domain::Role::Guardian | domain::Role::Student);
    let can_review = req.actor.role.is_office();
    let direct_reports = if can_review {
        direct::reports(&req).await.map_err(|e| auth.internal(format!("{e:?}")))?
    } else {
        Vec::new()
    };
    let showing_reports = can_review && q.contains_key("reports");
    let review = match extra.review {
        Some((id, reason, key)) => {
            let page = direct::review(&req, id, &reason, key, &guardian_label).await.map_err(|e| match e {
                Refusal::Missing | Refusal::Forbidden => auth.problem(ProblemCode::NotFound),
                Refusal::Invalid => auth.problem(ProblemCode::ValidationFailed),
                e => auth.internal(format!("{e:?}")),
            })?;
            Some(ReviewView {
                participants: page.participants,
                posts: page.posts.iter().map(|p| shape_post(p, &fmt, tr, now_ms)).collect(),
            })
        }
        None => None,
    };
    let picker = if picking && can_write {
        const LIMIT: usize = 50;
        let query = q.get("rq").cloned().unwrap_or_default();
        let mut found = direct::recipients(&req, &query, LIMIT + 1)
            .await
            .map_err(|e| auth.internal(format!("{e:?}")))?;
        let more = found.len() > LIMIT;
        found.truncate(LIMIT);
        let (guardians, staff): (Vec<_>, Vec<_>) = found.into_iter().partition(|r| r.audience == Audience::Guardian);
        let sections = [("conversations-direct-staff", staff), ("conversations-direct-guardians", guardians)]
            .into_iter()
            .filter(|(_, rows)| !rows.is_empty())
            .map(|(key, rows)| (tr.t(key), rows.into_iter().map(|r| person_row(tr, r)).collect()))
            .collect();
        let notice_href = crate::web::inbox::composer(&req.actor).then(|| format!("{}/compose", crate::web::inbox::base(&req.actor)));
        Some(Picker { query, sections, more, notice_href })
    } else {
        None
    };

    // Reading a report is its own pane: it must not also open a conversation of the reviewer's.
    let active_id = if showing_reports || review.is_some() {
        None
    } else {
        requested_id.or_else(|| {
            listing.items.iter().find_map(|item| match item {
                messages::Item::Conversation(c) => Some(c.id),
                messages::Item::Thread(_) => None,
            })
        })
    };
    let membership_id = req.actor.membership_id;

    let is_operator = req.actor.operator.is_some();
    let active_data = match active_id {
        Some(cid) => match conversations::posts::get_changes(&req, cid, None, 50, &guardian_label).await {
            Ok(p) => Some((cid, p)),
            Err(Refusal::Missing | Refusal::Forbidden) if requested_id.is_some() => {
                return Err(auth.problem(ProblemCode::NotFound));
            }
            Err(Refusal::Db(e)) => return Err(auth.internal(e)),
            Err(_) if requested_id.is_some() => return Ok(see_other(&conv_base)),
            Err(_) => None,
        },
        None => None,
    };

    let active = match active_data {
        Some((cid, page_data)) => {
            if requested_id.is_some() && !is_operator && page_data.conversation.last_post_pos > 0 {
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
            let is_direct = page_data.conversation.kind == ConversationKind::Direct;
            let peer_role = page_data.conversation.peer.as_ref().map(|p| crate::page::role_title(tr, p.role, p.form_of_address.as_deref())).unwrap_or_default();
            let reviews = page_data
                .conversation
                .reviews
                .iter()
                .map(|r| ReviewNotice {
                    text: tr.t_args(
                        "conversations-review-notice",
                        &Args::new().str("actor", r.actor.clone()).str("when", fmt.datetime(r.at)).str("reason", r.reason.clone()),
                    ),
                })
                .collect();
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
                ConversationState::Active if !page_data.conversation.can_post && is_direct => {
                    Some(tr.t("conversations-direct-readonly"))
                }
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
            let profile_href = page_data.conversation.peer.as_ref().and_then(|p| profile(&req.actor, p)).map(|(kind, id)| {
                let school = format!("/s/{}/{}", req.actor.school.slug, req.actor.role.as_str());
                if kind == "guardian" { format!("{school}/guardians/{id}") } else { format!("{school}/office/staff/{id}") }
            });
            Some(ActiveConversation {
                profile_href,
                summary: page_data.conversation,
                is_direct,
                peer_role,
                reviews,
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

    let reassigned = crate::web::inbox::threads::reassigned(&req, tr, q.get("assigned")).await.map_err(|e| crate::inbox::problem(&auth, e))?;
    // 054 FR-023: a guardian's button is the enquiry to the office about a child.
    let enquiry_href = if req.actor.role == domain::Role::Guardian {
        let children = db::inbox::question_children(&req).await.map_err(|e| crate::inbox::problem(&auth, e))?;
        (!children.is_empty()).then(|| format!("{inb_base}/threads#office-enquiry"))
    } else {
        None
    };
    let school_slug = req.actor.school.slug.clone();
    let role_str = req.actor.role.as_str().to_string();
    req.commit().await.map_err(|e| auth.internal(e))?;

    let selected_id = active.as_ref().map(|a| a.summary.id);
    let row = |item: messages::Item| match item {
        messages::Item::Conversation(c) => {
            let s = *c;
            let (icon, tile_class) = conversation_visual(&s);
            let is_sel = selected_id == Some(s.id);
            let kind_label = match (&s.peer, s.kind) {
                (Some(p), _) => crate::page::role_title(tr, p.role, p.form_of_address.as_deref()),
                (None, ConversationKind::NoticeDiscussion) => tr.t("conversations-kind-discussion"),
                (None, _) => tr.t("conversations-kind-room"),
            };
            SummaryRow {
                id: s.id,
                href: format!("{conv_base}/{}", s.id),
                icon,
                tile_class,
                selected: is_sel,
                name: s.name,
                kind_label,
                excerpt: s.latest_excerpt.unwrap_or(s.purpose),
                last: String::new(),
                updated: relative_time(tr, now_ms, s.updated_at),
                updated_full: fmt.datetime(s.updated_at),
                unread_count: if is_sel && requested_id.is_some() && !is_operator { 0 } else { s.unread_count },
            }
        }
        // An older private thread, under its own rules.
        messages::Item::Thread(t) => {
            let (name, kind_label) = crate::inbox::thread_lines(&t, tr);
            SummaryRow {
                id: t.id,
                href: format!("{inb_base}/threads/{}", t.id),
                icon: "mail",
                tile_class: "conv-c1",
                selected: false,
                name,
                kind_label,
                excerpt: String::new(),
                last: t.last_message.unwrap_or_default(),
                updated: relative_time(tr, now_ms, t.updated_at),
                updated_full: fmt.datetime(t.updated_at),
                unread_count: t.unread,
            }
        }
    };
    let next_href = listing.next_before.map(|at| {
        format!("{conv_base}?kind={filter}&only={only_value}&before={}", enc(&at.to_rfc3339()))
    });
    let filters = [
        ("unread", "conversations-filter-unread-only", "bell", unread_total > 0),
        ("enquiries", "conversations-filter-enquiries", "mail", listing.enquiries),
        ("handover", "conversations-filter-handover", "users", listing.handover),
    ]
    .into_iter()
    .filter(|(value, _, _, has)| *has || *value == only_value)
    .map(|(value, key, icon, _)| FilterRow {
        href: format!("{conv_base}?kind={filter}&only={value}"),
        label: tr.t(key),
        icon,
        selected: value == only_value,
    })
    .collect();
    let items: Vec<SummaryRow> = listing.items.into_iter().map(&row).collect();
    let (search_rows, search_people, search_hits) = match found {
        None => (Vec::new(), Vec::new(), Vec::new()),
        Some(found) => (
            found.conversations.into_iter().map(&row).collect(),
            found.people.into_iter().map(|r| person_row(tr, r)).collect(),
            found
                .posts
                .into_iter()
                .map(|h| SearchRow {
                    href: format!("{conv_base}/{}", h.conversation_id),
                    conversation_name: h.conversation_name,
                    author_label: h.author_label,
                    excerpt: h.excerpt,
                    when: relative_time(tr, now_ms, h.created_at),
                })
                .collect(),
        ),
    };

    let tabs = [
        ("all", "conversations-filter-all"),
        ("private", "conversations-filter-private"),
        ("groups", "conversations-filter-groups"),
        ("discussions", "conversations-filter-notices"),
    ]
    .into_iter()
    .map(|(value, key)| Tab {
        label: tr.t(key),
        href: format!("{conv_base}?kind={value}&only={only_value}"),
        selected: filter == value,
        badge: String::new(),
    })
    .collect();

    let notice = reassigned.or_else(|| q.get("saved").map(|code| match code.as_str() {
        "settings" => tr.t("conversations-settings-saved"),
        "reported" => tr.t("conversations-report-sent"),
        "closed" => tr.t("conversations-direct-report-closed"),
        _ => tr.t("conversations-create-btn"),
    }));
    let problem = q.get("err").cloned();
    let open_reports = direct_reports.len();
    let reports = showing_reports.then(|| {
        direct_reports
            .into_iter()
            .map(|r| DirectReportRow {
                id: r.id,
                conversation_id: r.conversation_id,
                participants: r.participants,
                reason: r.reason,
                when: fmt.datetime(r.created_at),
                key: uuid_v7((cfg.now_ms)()),
            })
            .collect()
    });

    let page = WorkspacePage {
        layout,
        tr,
        shell,
        detail_mode: requested_id.is_some() || showing_reports || review.is_some() || picking,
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
        search_rows,
        search_people,
        filters,
        only: only_value.clone(),
        next_href,
        draft: q.get("draft").map(|d| d.chars().take(2000).collect()).unwrap_or_default(),
        active,
        options: opts,
        settings: conv_settings,
        can_manage_settings: can_manage,
        live_enabled: live.as_ref().is_some_and(|l| l.0.is_enabled()),
        client_id: uuid_v7((cfg.now_ms)()),
        can_write,
        enquiry_href,
        picker,
        can_review,
        open_reports,
        reports,
        review,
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
    render_workspace(auth, db, live, cfg, headers, q, None, Extra::default()).await
}

fn person_row(tr: Translator, r: direct::Recipient) -> PersonRow {
    let children: Vec<String> = r.pupils.iter().map(|p| std::iter::once(p.name.as_str()).chain(p.class.as_deref()).collect::<Vec<_>>().join(" · ")).collect();
    let role = r.role.map(|role| crate::page::role_title(tr, role, r.form_of_address.as_deref())).unwrap_or_default();
    PersonRow {
        person_id: r.person_id,
        name: r.name,
        audience: r.audience.as_str(),
        // Teachers know pupils, not parents (054 FR-022).
        detail: if children.is_empty() { role } else { tr.t_args("inbox-thread-guardian-of", &Args::new().str("child", children.join("، "))) },
        joined: r.joined,
        phone: r.phone,
    }
}

/// FR-015: the record of the other person, when the viewer may open it.
pub(crate) fn profile(actor: &db::context::Actor, p: &direct::Peer) -> Option<(&'static str, Uuid)> {
    match (p.role, p.guardian_id, p.staff_id) {
        (domain::Role::Guardian, Some(id), _) if may(actor, Action::SearchGuardians) => Some(("guardian", id)),
        (role, _, Some(id)) if role != domain::Role::Guardian && actor.role.is_office() => Some(("staff", id)),
        _ => None,
    }
}

/// 054 FR-014: the «مراسلة» links of a page, one per person the viewer may write to and who has
/// joined. A person who has not joined keeps the page's own call action (FR-011).
pub(crate) struct Writer {
    base: String,
    label: String,
    allowed: HashSet<(Uuid, Audience)>,
    records: HashMap<Uuid, Uuid>,
}

impl Writer {
    pub(crate) async fn load(req: &Request<'_>) -> db::Result<Self> {
        let allowed = if may(&req.actor, Action::ViewConversations) {
            let found = match direct::recipients(req, "", usize::MAX).await {
                Ok(found) => found,
                Err(Refusal::Db(e)) => return Err(e),
                Err(_) => Vec::new(),
            };
            found.into_iter().filter(|r| r.joined).map(|r| (r.person_id, r.audience)).collect()
        } else {
            HashSet::new()
        };
        let tr = crate::page::translator_for_actor(&req.actor);
        let records = if allowed.is_empty() {
            HashMap::new()
        } else {
            match direct::record_persons(req).await {
                Ok(found) => found.into_iter().collect(),
                Err(Refusal::Db(e)) => return Err(e),
                Err(_) => HashMap::new(),
            }
        };
        Ok(Self { base: base(req), label: tr.t("conversations-write"), allowed, records })
    }

    /// `id` is a person, staff record or guardian record.
    fn href(&self, id: Uuid, audience: Audience) -> Option<String> {
        let person = self.records.get(&id).copied().unwrap_or(id);
        self.allowed.contains(&(person, audience)).then(|| format!("{}/write?person={person}&as={}", self.base, audience.as_str()))
    }

    /// [`Self::href`] with `draft` in the message field: text to edit, never sent by itself (006 FR-014).
    pub(crate) fn draft_href(&self, id: Uuid, audience: Audience, draft: &str) -> Option<String> {
        self.href(id, audience).map(|href| if draft.is_empty() { href } else { format!("{href}&draft={}", enc(draft)) })
    }

    /// The person behind `id` when the viewer may write to them.
    pub(crate) fn person(&self, id: Uuid, audience: Audience) -> Option<Uuid> {
        self.href(id, audience).map(|_| self.records.get(&id).copied().unwrap_or(id))
    }

    pub(crate) fn allows(&self, id: Uuid, guardian: bool) -> bool {
        self.href(id, if guardian { Audience::Guardian } else { Audience::Staff }).is_some()
    }

    pub(crate) fn row(&self, person: Uuid, audience: Audience) -> Option<crate::data_view::Action> {
        self.href(person, audience).map(|href| crate::data_view::Action::link("message-circle", self.label.clone(), href))
    }

    pub(crate) fn header(&self, person: Uuid, audience: Audience) -> Option<crate::ui::HeaderAction> {
        self.href(person, audience).map(|href| crate::ui::HeaderAction { icon: "message-circle".into(), label: self.label.clone(), href })
    }

    /// `(href, label)` for a page's own markup.
    pub(crate) fn link(&self, person: Uuid, audience: Audience) -> Option<(String, String)> {
        self.href(person, audience).map(|href| (href, self.label.clone()))
    }
}

/// The link form of [`open_direct`]. A GET may do it: opening is idempotent and an empty conversation is
/// seen by its opener alone (FR-007). Another site still cannot send a visitor here.
async fn write(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    if headers.get("sec-fetch-site").is_some_and(|v| v == "cross-site") {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let person = q.get("person").and_then(|v| Uuid::parse_str(v).ok());
    let audience = q.get("as").and_then(|v| Audience::parse(v));
    open_and_go(auth, db, person, audience, q.get("draft").map_or("", String::as_str)).await
}

async fn open_direct(
    auth: Auth,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let person = form.get("person_id").and_then(|v| Uuid::parse_str(v).ok());
    let audience = form.get("as").and_then(Audience::parse);
    open_and_go(auth, db, person, audience, "").await
}

async fn open_and_go(auth: Auth, db: Db, person: Option<Uuid>, audience: Option<Audience>, draft: &str) -> Result<Response, Problem> {
    let (Some(person), Some(audience)) = (person, audience) else {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let conv_base = base(&req);
    let tr = crate::page::translator_for_actor(&req.actor);
    let target = match direct::open(&req, person, audience).await {
        Ok(Opened::Conversation(id)) if draft.is_empty() => format!("{conv_base}/{id}"),
        Ok(Opened::Conversation(id)) => format!("{conv_base}/{id}?draft={}", enc(draft)),
        Ok(Opened::NotJoined) => format!("{conv_base}?new=1&err={}", enc(&tr.t("conversations-direct-not-joined-error"))),
        Err(Refusal::Db(e)) => return Err(auth.internal(e)),
        Err(_) => return Err(auth.problem(ProblemCode::NotFound)),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&target))
}

async fn close_direct_report(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, report_id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewConversations) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let conv_base = base(&req);
    let tr = crate::page::translator_for_actor(&req.actor);
    let target = match direct::close_report(&req, report_id, form.get("status").unwrap_or_default(), None).await {
        Ok(()) => format!("{conv_base}?reports=1&saved=closed"),
        Err(Refusal::Db(e)) => return Err(auth.internal(e)),
        Err(e) => format!("{conv_base}?reports=1&err={}", enc(&refusal_message(tr, &e))),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&target))
}

async fn review_direct(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    headers: HeaderMap,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let reason = form.get("reason").unwrap_or_default().to_string();
    let key = form.get("key").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let extra = Extra { review: Some((id, reason, key)) };
    render_workspace(auth, db, None, cfg, headers, HashMap::new(), None, extra).await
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
    render_workspace(auth, db, live, cfg, headers, q, Some(conversation_id), Extra::default()).await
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
