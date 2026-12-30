//! Private conversations use the same authorization and audit path as the JSON API.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::inbox::{self, AudienceOptions, NewThread, ThreadAction, ThreadDetail, ThreadView};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::inbox::{problem, thread_lines};
use crate::web::{no_store, render, see_other, students::common::chrome};
use crate::{
    Config,
    auth::Auth,
    forms::Form,
    http::{Db, Problem, ProblemCode, uuid_v7},
    layout::Layout,
    page::Shell,
    render::SchoolFormat,
    ui::{HeaderAction, Tab},
};

use crate::data_view::{Action as RowAction, DataView, ListDef, ListState, Row, RowActions, ViewTab};
use crate::services::Services;
use crate::ui::Cell;
use crate::web::listing;

use super::{ALL, BASE, Choice, PAGE_SIZE, base, command, path_id};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{BASE}/threads"), get(list).post(start))
        .route(&format!("{BASE}/threads/print"), post(print))
        .route(&format!("{BASE}/threads/{{id}}"), get(detail))
        .route(&format!("{BASE}/threads/{{id}}/messages"), post(message))
        .route(&format!("{BASE}/threads/{{id}}/assignment"), post(assign))
        .route(&format!("{BASE}/threads/{{id}}/resolve"), post(resolve))
        .route(&format!("{BASE}/threads/{{id}}/reviews"), post(review))
}

#[derive(Template)]
#[template(path = "inbox/threads.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    settings: Vec<Tab>,
    title: String,
    action: String,
    back: String,
    command: Uuid,
    list: DataView,
    children: Vec<Choice>,
    teacher: bool,
    families: Vec<Choice>,
    families_next: Option<String>,
}

/// The office also has its queue and the threads to take over; everyone else has their own threads.
fn state_of<'p>(office: bool, pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let views: &[&str] = if office { &["mine", "office", "handover"] } else { &["mine"] };
    ListState::parse(ListDef { views, ..listing::PLAIN }, pairs)
}

/// The threads of the state's view. A thread to take over opens nothing and names nobody.
async fn thread_list(req: &Request<'_>, tr: Translator, state: &ListState, now_ms: u64) -> Result<DataView, inbox::Refusal> {
    let view = ThreadView::parse(&state.view).unwrap_or(ThreadView::Mine);
    let action = format!("{}/threads", base(&req.actor));
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let handover = view == ThreadView::Handover;
    // shortcut: a view is read whole, up to the rows of a document; past that it needs paging in SQL.
    let threads = inbox::list_thread_view(req, view, None, ALL).await?;
    let mut list = listing::empty_list(tr, "threads", tr.t("inbox-threads"), action.clone(), state, tr.t("inbox-no-threads"));
    if req.actor.role.is_office() {
        list.views = [("mine", "inbox-threads"), ("office", "inbox-office-queue"), ("handover", "inbox-handover")]
            .map(|(key, label)| ViewTab { label: tr.t(label), count: String::new(), href: state.with_view(&action, key), selected: key == state.view })
            .into();
    }
    list.columns = vec![listing::column(tr, "name", "ui-col-name", 0), listing::column(tr, "about", "inbox-thread-col-about", 30), listing::column(tr, "status", "ui-col-status", 24), listing::column(tr, "when", "records-when", 22)];
    list.rows = threads
        .iter()
        .map(|t| {
            let (name, detail) = thread_lines(t, tr);
            let when = fmt.datetime(t.updated_at);
            let mut status = tr.t(if t.resolved { "inbox-thread-resolved" } else { "inbox-thread-open" });
            if t.unread > 0 {
                status = format!("{status} · {}", tr.t_args("inbox-unread", &Args::new().str("count", fmt.digits(&t.unread.to_string()))));
            }
            let href = format!("{action}/{}", t.id);
            let claim = handover.then(|| RowAction {
                icon: "circle-check".into(),
                label: tr.t("inbox-claim-thread"),
                post: format!("{href}/assignment"),
                fields: vec![("command".into(), uuid_v7(now_ms).to_string()), ("assignee".into(), req.actor.membership_id.to_string())],
                ..RowAction::default()
            });
            Row {
                id: t.id.to_string(),
                name: name.clone(),
                second: [detail.as_str(), &when, &status].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · "),
                cells: vec![Cell::plain(name), Cell::plain(detail), Cell::plain(status), Cell::plain(when)],
                href: if handover { String::new() } else { href },
                actions: RowActions { button: claim, items: Vec::new() },
                ..Row::default()
            }
        })
        .collect();
    Ok(list)
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_threads(auth, &db, &services, &Form::parse(&body)).await
}

/// The document of a posted view and selection, for the web and the API.
pub(crate) async fn print_threads(auth: Auth, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let state = state_of(req.actor.role.is_office(), form.pairs());
    let list = thread_list(&req, crate::page::translator_for_actor(&req.actor), &state, 0).await.map_err(|e| problem(&auth, e))?;
    listing::print_rows(req, &auth, services, list, &state, "threads", "inbox-threads", form).await
}

/// Where a thread's reader finds their threads: the one conversation list (054 FR-016), or this page for a
/// student, who has no other.
fn threads_home(a: &db::context::Actor) -> String {
    if a.role == domain::Role::Student {
        format!("{}/threads", base(a))
    } else {
        crate::school_host::school_path(&a.school.slug, format_args!("/{}/conversations", a.role.as_str()))
    }
}

/// FR-015: the person the actor has just given the thread to, for the list they return to.
pub(crate) async fn reassigned(req: &Request<'_>, tr: Translator, thread: Option<&String>) -> Result<Option<String>, inbox::Refusal> {
    let Some(id) = thread.and_then(|v| Uuid::parse_str(v).ok()) else { return Ok(None) };
    Ok(inbox::assigned_to(req, id).await?.map(|name| tr.t_args("inbox-thread-reassigned", &Args::new().str("name", name))))
}

fn optional_id(raw: Option<&str>, auth: &Auth) -> Result<Option<Uuid>, Problem> {
    raw.filter(|v| !v.is_empty())
        .map(|v| Uuid::parse_str(v).map_err(|_| auth.problem(ProblemCode::ValidationFailed)))
        .transpose()
}

pub(crate) async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = state_of(req.actor.role.is_office(), q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = thread_list(&req, tr, &state, (cfg.now_ms)()).await.map_err(|e| problem(&auth, e))?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, tr));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = tr.t("inbox-threads");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let action = format!("{}/threads", base(&req.actor));
    let back = if req.actor.role == domain::Role::Student { base(&req.actor) } else { threads_home(&req.actor) };
    let selected_child = optional_id(q.get("child").map(String::as_str), &auth)?;
    let children = if state.view != "mine" {
        vec![]
    } else {
        inbox::question_children(&req)
            .await
            .map_err(|e| problem(&auth, e))?
            .into_iter()
            .map(|child| Choice {
                value: child.id.to_string(),
                label: child.label,
                checked: Some(child.id) == selected_child,
            })
            .collect()
    };
    if selected_child.is_some() && !children.iter().any(|c| c.checked) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let mut families = Vec::new();
    let mut families_next = None;
    if q.contains_key("contact") {
        let after = optional_id(q.get("familyCursor").map(String::as_str), &auth)?;
        let options = inbox::family_options(&req, None, after, PAGE_SIZE + 1)
            .await
            .map_err(|e| problem(&auth, e))?;
        families_next = (options.len() > PAGE_SIZE as usize).then(|| {
            format!(
                "{action}?contact=1&familyCursor={}",
                options[PAGE_SIZE as usize - 1].cursor
            )
        });
        families = options
            .iter()
            .take(PAGE_SIZE as usize)
            .map(|item| Choice {
                value: format!("{}:{}", item.child.id, item.guardian.id),
                label: format!("{} · {}", item.child.label, item.guardian.label),
                checked: false,
            })
            .collect();
    }
    let page = ListPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        // Only a student has this page among their folders; everyone else comes from the conversation list.
        tabs: if req.actor.role == domain::Role::Student { super::tabs(&req.actor, tr, "threads") } else { Vec::new() },
        settings: super::settings_links(&req.actor, tr),
        title,
        action,
        back,
        command: uuid_v7((cfg.now_ms)()),
        list,
        children,
        teacher: req.actor.role == domain::Role::Teacher,
        families,
        families_next,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn start(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<crate::jobs::EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let child = optional_id(form.get("child"), &auth)?;
    let notice = optional_id(form.get("notice"), &auth)?;
    let target = match (notice, child, form.get("family")) {
        (Some(notice), child, None) => NewThread::NoticeReply { notice, child },
        (None, Some(child), None) => NewThread::OfficeEnquiry { child },
        (None, None, Some(family)) => {
            let (child, guardian) = family
                .split_once(':')
                .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
            let parse = |value| {
                Uuid::parse_str(value).map_err(|_| auth.problem(ProblemCode::ValidationFailed))
            };
            NewThread::TeacherContact {
                child: parse(child)?,
                guardian: parse(guardian)?,
            }
        }
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let id = inbox::start_thread(
        &req,
        target,
        form.get("body").unwrap_or_default(),
        form.get("title"),
        command(&form, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    // 040 behaviour notes: a family's private reply alerts the note's author (040 FR-035).
    let alerts = match notice {
        Some(n) => crate::behaviour::family_answered(&req, Some(n), None).await.map_err(|e| auth.internal(e))?,
        None => Vec::new(),
    };
    let school = req.actor.school_id;
    let path = format!("{}/threads/{id}", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, alerts).await;
    Ok(no_store(see_other(&path)))
}

struct Entry {
    message: bool,
    mine: bool,
    label: String,
    actor: String,
    when: String,
    text: Option<String>,
}

#[derive(Template)]
#[template(path = "inbox/thread.html")]
struct ThreadPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    title: String,
    back: String,
    action: String,
    command: Uuid,
    review: bool,
    review_cursor: Option<Uuid>,
    requested_review: bool,
    /// Who it is with, then its kind, subject and child (FR-043).
    about: Option<(String, String)>,
    /// `(label, href)` of the notice it answers, when the reader may open it.
    notice: Option<(String, String)>,
    sent_to: Option<String>,
    entries: Vec<Entry>,
    staff: Vec<Choice>,
    assignee: Option<String>,
    can_reply: bool,
    can_resolve: bool,
    next: Option<String>,
}

async fn page(
    auth: &Auth,
    req: &Request<'_>,
    cfg: &Config,
    id: Uuid,
    loaded: Option<ThreadDetail>,
    review: bool,
    cursor: Option<Uuid>,
) -> Result<ThreadPage, Problem> {
    let title = crate::page::translator_for_actor(&req.actor).t("inbox-thread");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let action = format!("{}/threads/{id}", base(&req.actor));
    let back = threads_home(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut entries = vec![];
    let mut staff = vec![];
    let mut about = None;
    let mut notice = None;
    let mut sent_to = None;
    let mut assignee = None;
    let mut can_reply = false;
    let mut can_resolve = false;
    let mut next = None;
    let mut review_cursor = cursor;
    let requested_review = review && loaded.is_none();
    if let Some(detail) = loaded {
        can_reply = detail.thread.can_reply;
        can_resolve = detail.thread.can_resolve;
        about = Some(thread_lines(&detail.thread, tr));
        notice = detail.thread.notice.map(|n| {
            let subject = detail.thread.subject.clone().unwrap_or_default();
            (tr.t_args("inbox-thread-from-notice", &Args::new().str("subject", subject)), format!("{}/notices/{n}", base(&req.actor)))
        });
        if detail.thread.own && detail.thread.kind != "contact" {
            sent_to = Some(match &detail.thread.counterpart {
                Some(name) => tr.t_args("inbox-thread-sent-person", &Args::new().str("name", name.clone())),
                None => tr.t("inbox-thread-sent-office"),
            });
        }
        if detail.thread.can_assign {
            assignee = detail.thread.assignee.map(|name| tr.t_args("inbox-current-assignee", &Args::new().str("name", name)));
        }
        if detail.thread.can_assign
            && let AudienceOptions::Staff(rows) = inbox::options(req, true, None, i64::MAX)
                .await
                .map_err(|e| problem(auth, e))?
        {
            staff = rows
                .into_iter()
                .map(|s| Choice {
                    value: s.membership_id.to_string(),
                    label: s.label,
                    checked: detail.thread.assignee_id == Some(s.membership_id),
                })
                .collect();
        }
        entries = detail
            .entries
            .into_iter()
            .rev()
            .map(|e| Entry {
                message: e.kind == "message",
                mine: e.mine,
                label: tr.t(match e.kind.as_str() {
                    "message" => "inbox-post",
                    "reviewed" => "inbox-thread-reviewed",
                    "resolved" => "inbox-thread-resolved",
                    "assigned" => "inbox-thread-assigned",
                    _ => "inbox-thread-opened",
                }),
                actor: e.actor,
                when: fmt.datetime(e.at),
                text: e.text,
            })
            .collect();
        if review {
            review_cursor = detail.next_cursor;
        } else {
            next = detail.next_cursor.map(|c| format!("{action}?cursor={c}"));
        }
    }
    Ok(ThreadPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        title,
        back,
        action,
        command: uuid_v7((cfg.now_ms)()),
        review,
        review_cursor,
        requested_review,
        about,
        notice,
        sent_to,
        entries,
        staff,
        assignee,
        can_reply,
        can_resolve,
        next,
    })
}

async fn detail(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    // Displaying a thread moves the reader's unread position: a page fetched ahead of any tap must not.
    if super::is_speculative(&headers) {
        return Ok(no_store(axum::response::IntoResponse::into_response(StatusCode::TOO_EARLY)));
    }
    let id = path_id(&p, &auth)?;
    let cursor = optional_id(q.get("cursor").map(String::as_str), &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let review = q.contains_key("review");
    let loaded = if review {
        if !req.actor.role.is_office() {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
        None
    } else {
        Some(
            inbox::get_thread(&req, id, cursor, PAGE_SIZE)
                .await
                .map_err(|e| problem(&auth, e))?,
        )
    };
    let page = page(&auth, &req, &cfg, id, loaded, review, cursor).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn review(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let cursor = optional_id(form.get("cursor"), &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let loaded = inbox::review_thread(
        &req,
        id,
        cursor,
        &form.text("reason"),
        command(&form, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let page = page(&auth, &req, &cfg, id, Some(loaded), true, None).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn message(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    queue: Option<Extension<crate::jobs::EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::send_thread_message(
        &req,
        id,
        form.get("body").unwrap_or_default(),
        command(&form, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    // 040 behaviour notes: a family's reply in a note's thread alerts the note's author (040 FR-035).
    let alerts = crate::behaviour::family_answered(&req, None, Some(id)).await.map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    let path = format!("{}/threads/{id}", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, alerts).await;
    Ok(no_store(see_other(&path)))
}

async fn change(
    auth: Auth,
    db: Db,
    p: HashMap<String, String>,
    form: Form,
    action: ThreadAction,
    list: bool,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::change_thread(&req, id, action, command(&form, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?;
    let base = base(&req.actor);
    let back = threads_home(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let path = if list {
        format!("{back}?assigned={id}")
    } else {
        format!("{base}/threads/{id}")
    };
    Ok(no_store(see_other(&path)))
}

async fn assign(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let assignee = optional_id(form.get("assignee"), &auth)?
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    change(auth, db, p, form, ThreadAction::Assign(assignee), true).await
}

async fn resolve(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    change(
        auth,
        db,
        p,
        Form::parse(&body),
        ThreadAction::Resolve,
        false,
    )
    .await
}
