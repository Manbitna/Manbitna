//! Arabic-first server-rendered inbox, composer and audience confirmation.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::inbox::{self, AudienceOptions, Draft, NoticeView, Preview, ReceiptEvent, Refusal};
use domain::{
    Role,
    inbox::{Content, Flags, GroupRecipients, Selection},
};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::data_view::{DataView, Empty, Filter, ListDef, ListState, Row, ViewTab};
use crate::inbox::{attribution, problem};
use crate::services::Services;
use crate::ui::Cell;
use crate::web::listing;
use crate::web::{
    no_store, render, see_other,
    students::common::chrome,
};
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

pub(crate) mod drafts;
mod followup;
pub(crate) use followup::{finds, print_recipients};
mod history;
mod preferences;

use crate::inbox::delivery;
use crate::jobs::EventsQueue;
mod settings;
pub(crate) mod threads;

const BASE: &str = "/s/{slug}/{role}/inbox";
const PAGE_SIZE: i64 = 25;

pub fn routes() -> Router<Config> {
    Router::new()
        .merge(drafts::routes())
        .merge(threads::routes())
        .merge(followup::routes())
        .merge(history::routes())
        .merge(settings::routes())
        .merge(preferences::routes())
        .route("/inbox/open/{locator}", get(link))
        .route(BASE, get(list))
        .route(&format!("{BASE}/print"), post(print))
        .route(&format!("{BASE}/drafts"), get(drafts))
        .route(&format!("{BASE}/compose"), get(compose_unsaved).post(create_from))
        .route(&format!("{BASE}/drafts/{{id}}"), get(compose).post(save))
        .route(&format!("{BASE}/drafts/{{id}}/preview"), post(preview))
        .route(&format!("{BASE}/drafts/{{id}}/publish"), post(publish))
        .route(&format!("{BASE}/drafts/{{id}}/guardians"), post(choose_guardian))
        .route(&format!("{BASE}/notices/{{id}}"), get(notice))
        .route(&format!("{BASE}/notices/{{id}}/opened"), post(opened))
        .route(
            &format!("{BASE}/notices/{{id}}/acknowledgements"),
            post(acknowledge),
        )
}

pub(crate) fn base(a: &Actor) -> String {
    school_path(&a.school.slug, format_args!("/{}/inbox", a.role.as_str()))
}

/// 054 FR-014: from a group page, a notice to the guardians of that class.
pub(crate) fn class_notice(a: &Actor, tr: Translator, group: Uuid) -> HeaderAction {
    HeaderAction { icon: "send".into(), label: tr.t("inbox-notice-to-class"), href: format!("{}/compose?groups={group}&recipients=guardians", base(a)) }
}

pub(crate) fn composer(a: &Actor) -> bool {
    a.role == Role::Teacher || a.role.is_office()
}

fn tabs(a: &Actor, tr: Translator, active: &str) -> Vec<Tab> {
    let prefix = base(a);
    // Named, because without a view an office with nothing received opens on what it sent.
    let mut destinations = vec![("received", "inbox-received", if a.role.is_office() { format!("{prefix}?view=received") } else { prefix.clone() })];
    if composer(a) {
        destinations.push(("sent", "inbox-sent", format!("{prefix}?view=sent")));
        destinations.push(("drafts", "inbox-drafts", format!("{prefix}/drafts")));
    }
    // 054 FR-016: private threads are in the conversation list; a student has none, so keeps them here.
    if a.role == Role::Student {
        destinations.push(("threads", "inbox-threads", format!("{prefix}/threads")));
    }
    destinations
        .into_iter()
        .map(|(id, key, href)| Tab {
            label: tr.t(key),
            href,
            selected: id == active,
            badge: String::new(),
        })
        .collect()
}

fn path_id(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get("id")
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn command(form: &Form, auth: &Auth) -> Result<Uuid, Problem> {
    form.get("command")
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
}

fn revision(form: &Form, auth: &Auth) -> Result<i32, Problem> {
    form.get("revision")
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
}

#[derive(Template)]
#[template(path = "inbox/list.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    title: String,
    base: String,
    tabs: Vec<Tab>,
    can_compose: bool,
    list: DataView,
    settings: Vec<Tab>,
}

/// Notification and mailbox settings: kept below the folders, not among them (FR-025).
pub(super) fn settings_links(a: &Actor, tr: Translator) -> Vec<Tab> {
    let prefix = base(a);
    let mut links = vec![("inbox-alert-preferences", format!("{prefix}/preferences"))];
    if a.role.is_office() && a.has_permission(domain::Permission::ManageRoles) {
        links.insert(0, ("inbox-settings", format!("{prefix}/settings")));
    }
    links
        .into_iter()
        .map(|(key, href)| Tab { label: tr.t(key), href, selected: false, badge: String::new() })
        .collect()
}

/// What was received (all, unread, archived), and the sender's own folder.
const LIST: ListDef<'static> = ListDef { views: &["received", "unread", "archived", "sent"], filters: &["childId"], aliases: &[] };

/// The notices of a state, `limit` from its cursor. A guardian narrows them to one child.
async fn notice_list(req: &Request<'_>, tr: Translator, state: &ListState, limit: i64) -> Result<DataView, Refusal> {
    // A chosen heading sorts the whole list, not one page of the query.
    let sorting = !state.sort.is_empty() && limit != ALL;
    let limit = if sorting { ALL } else { limit };
    let view = match state.view.as_str() {
        "sent" => NoticeView::Sent,
        "unread" => NoticeView::Unread,
        "archived" => NoticeView::Archived,
        _ => NoticeView::Received,
    };
    let prefix = base(&req.actor);
    let children = inbox::children(req).await?;
    let child = Uuid::parse_str(state.filter("childId")).ok();
    let after = state.cursor.as_deref().filter(|_| !sorting).and_then(|c| Uuid::parse_str(c).ok());
    let page = inbox::list_notices(req, view, child, after, limit).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let empty = view.as_str().replace("unread", "received");
    let mut list = listing::empty_list(tr, "notices", tr.t("inbox-title"), prefix.clone(), state, String::new());
    if !state.narrowed() {
        list.empty = Empty { title: tr.t(&format!("inbox-empty-{empty}")), detail: tr.t(&format!("inbox-empty-{empty}-hint")), ..Empty::default() };
    }
    if view != NoticeView::Sent {
        let unread = fmt.digits(&page.unread_count.to_string());
        list.views = [("unread", "inbox-view-unread", unread), ("received", "dv-all", String::new()), ("archived", "inbox-archive", String::new())]
            .map(|(key, label, count)| ViewTab {
                label: tr.t(label),
                count: if view == NoticeView::Archived { String::new() } else { count },
                href: state.with_view(&prefix, key),
                selected: key == state.view,
            })
            .into();
    }
    if !children.is_empty() {
        list.filters = vec![Filter {
            name: "childId".into(),
            label: tr.t("inbox-filter-child"),
            any: tr.t("inbox-all-children"),
            choices: children.into_iter().map(|c| (c.id.to_string(), c.label)).collect(),
            value: child.map(|c| c.to_string()).unwrap_or_default(),
            remove_href: state.without(&prefix, "childId"),
            ..Filter::default()
        }];
    }
    list.columns = vec![
        listing::column(tr, "notice", "records-notice", 0),
        listing::column(tr, "status", "ui-col-status", 22),
        listing::column(tr, "by", "records-person", 18),
        listing::column(tr, "when", "records-when", 18),
    ];
    list.rows = page
        .items
        .iter()
        .map(|n| {
            let state_key = match n.state.as_str() {
                _ if n.archived => "inbox-archived",
                _ if !n.is_recipient => "inbox-published",
                "acknowledged" => "inbox-acknowledged",
                "opened" => "inbox-opened",
                _ => "inbox-not-opened",
            };
            let status = [(true, state_key), (n.flags.important, "inbox-important"), (n.pinned, "inbox-pinned"), (n.last_reminded_at.is_some(), "inbox-reminded")]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, key)| tr.t(key))
                .collect::<Vec<_>>()
                .join(" · ");
            let text: String = n.title.clone().unwrap_or_else(|| n.body.chars().take(120).collect());
            let (by, when) = (n.author.clone().filter(|_| view == NoticeView::Sent).unwrap_or_else(|| attribution(n, tr)), fmt.datetime(n.published_at));
            Row {
                id: n.reference.id.to_string(),
                name: text.clone(),
                href: format!("{prefix}/notices/{}", n.reference.id),
                second: format!("{by} · {when} · {status}"),
                cells: vec![Cell::plain(text), Cell::plain(status), Cell::plain(by), Cell::plain(when)],
                ..Row::default()
            }
        })
        .collect();
    list.total = page.total;
    list.next_href = page.next_cursor.map(|c| state.with_cursor(&prefix, &c.to_string()));
    if sorting {
        list.next_href = None;
        return Ok(listing::paged(list, state, &fmt));
    }
    list.link_headings(state);
    list.counted(&fmt);
    Ok(list)
}

pub(crate) async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let mut state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let mut list = notice_list(&req, tr, &state, PAGE_SIZE).await.map_err(|e| problem(&auth, e))?;
    // FR-041: the office mostly writes; its announcements open on what was sent when nothing was received.
    if query.is_empty() && req.actor.role.is_office() && list.total == 0 {
        state.view = "sent".into();
        list = notice_list(&req, tr, &state, PAGE_SIZE).await.map_err(|e| problem(&auth, e))?;
    }
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let (tr, layout, shell) = chrome(&req, &auth, &tr.t("inbox-title")).await?;
    let page = ListPage {
        layout,
        tr,
        shell,
        no_actions: vec![],
        title: tr.t("inbox-title"),
        base: base(&req.actor),
        tabs: tabs(&req.actor, tr, if state.view == "sent" { "sent" } else { "received" }),
        can_compose: composer(&req.actor),
        list,
        settings: settings_links(&req.actor, tr),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_notices(auth, &db, &services, &Form::parse(&body)).await
}

/// The document of a posted state and selection, for the web and the API.
pub(crate) async fn print_notices(auth: Auth, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let mut state = ListState::parse(LIST, form.pairs());
    state.cursor = None;
    let list = notice_list(&req, crate::page::translator_for_actor(&req.actor), &state, ALL).await.map_err(|e| problem(&auth, e))?;
    listing::print_rows(req, &auth, services, list, &state, "notices", "inbox-title", form).await
}

#[derive(Template)]
#[template(path = "inbox/drafts.html")]
struct DraftList {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    title: String,
    base: String,
    tabs: Vec<Tab>,
    list: crate::data_view::DataView,
    notice: Option<String>,
    problem: Option<String>,
    settings: Vec<Tab>,
}

/// The most rows a list built whole reads: one more than a document prints.
pub(crate) const ALL: i64 = crate::web::directory_print::MAX_ROWS as i64 + 1;

async fn drafts(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (tr, layout, shell) = chrome(
        &req,
        &auth,
        &crate::page::translator_for_actor(&req.actor).t("inbox-drafts"),
    )
    .await?;
    let (items, _) = drafts::load(&req, tr).await.map_err(|e| problem(&auth, e))?;
    let list = drafts::view(&req, tr, &q, &items);
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(StatusCode::OK, &crate::data_view::Fragment { v: list }, &headers)?));
    }
    let number = |name: &str| q.iter().find(|(k, _)| k == name).and_then(|(_, v)| v.parse::<i64>().ok());
    let notice = number("sent").zip(number("of")).map(|(sent, of)| tr.t_args("inbox-drafts-sent", &Args::new().num("sent", sent).num("total", of)));
    let problem = number("none").map(|_| tr.t("dv-nothing-selected"));
    let page = DraftList {
        layout,
        tr,
        shell,
        no_actions: vec![],
        title: tr.t("inbox-drafts"),
        base: base(&req.actor),
        tabs: tabs(&req.actor, tr, "drafts"),
        settings: settings_links(&req.actor, tr),
        list,
        notice,
        problem,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

/// 005 FR-038: the empty composer, and 044 FR-017, FR-018: the one Spotlight opens with its groups and
/// recipient type, or a pupil. Nothing is saved on open; the first save creates the draft (`create_from`).
async fn compose_unsaved(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !composer(&req.actor) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let ids = |key: &str| -> Vec<Uuid> {
        q.get(key).map(|v| v.split(',').filter_map(|id| Uuid::parse_str(id.trim()).ok()).collect()).unwrap_or_default()
    };
    let (groups, pupils) = (ids("groups"), ids("student"));
    let selection = if !pupils.is_empty() {
        Selection::Pupils { ids: pupils, item: None }
    } else if !groups.is_empty() || !req.actor.role.is_office() {
        Selection::Groups {
            ids: groups,
            recipients: Some(q.get("recipients").and_then(|r| GroupRecipients::parse(r)).unwrap_or(GroupRecipients::Guardians)),
        }
    } else {
        NO_AUDIENCE
    };
    let prefilled = selection.is_complete();
    let draft = Draft { id: Uuid::nil(), revision: 0, content: Content { title: None, body: String::new(), selection, flags: Flags { discussion_enabled: q.contains_key("discussion"), ..Flags::default() } } };
    let mut page = compose_page(&req, &auth, &cfg, draft, None, None).await?;
    page.action = format!("{}/compose", base(&req.actor));
    // A prefilled composer has no recovery key, or an older unsent text would replace the prefill; its
    // autosave starts on the draft page the first save opens.
    if prefilled {
        page.recovery_key = String::new();
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The first save of the unsaved composer: one draft per `command`, so a repeated save makes no second one.
async fn create_from(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let command = command(&form, &auth)?;
    let content = form_content(&form, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let draft = inbox::create_draft(&req, command, &content).await.map_err(|e| problem(&auth, e))?;
    let suffix = if form.get("intent") == Some("preview") { "?preview=1" } else { "" };
    let path = format!("{}/drafts/{}", base(&req.actor), draft.id);
    req.commit().await.map_err(|e| auth.internal(e))?;
    if headers.contains_key("x-inbox-autosave") {
        return Ok(crate::api::reply(
            StatusCode::OK,
            &serde_json::json!({ "id": draft.id, "revision": draft.revision, "command": uuid_v7((cfg.now_ms)()), "action": path }),
        ));
    }
    let path = format!("{path}{suffix}");
    Ok(no_store(see_other(&path)))
}

/// FR-038: a notice whose sender has chosen nobody yet.
const NO_AUDIENCE: Selection = Selection::Groups { ids: Vec::new(), recipients: None };

struct Choice {
    value: String,
    label: String,
    checked: bool,
}

struct Summary {
    title: String,
    school: String,
    /// FR-039: recipient type and classes.
    audience: String,
    body: String,
    count: String,
    recipients: i64,
    /// FR-037: nobody would receive it, so there is nothing to confirm.
    blocked: bool,
    excluded: Option<String>,
    digest: String,
    revision: i32,
    pupils: Vec<PupilSummary>,
    needs_confirmation: bool,
}

/// FR-030: a selected pupil in the preview, with guardian rows for school administration only.
struct PupilSummary {
    id: Uuid,
    label: String,
    count: String,
    flagged: bool,
    guardians: Vec<GuardianRow>,
}

struct GuardianRow {
    id: Uuid,
    label: String,
    relationship: String,
    ticked: bool,
}

#[derive(Template)]
#[template(path = "inbox/compose.html")]
struct ComposePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    title: String,
    action: String,
    back: String,
    draft: Draft,
    groups: Vec<Choice>,
    staff: Vec<Choice>,
    pupils: Vec<Choice>,
    modes: Vec<Choice>,
    recipient_types: Vec<Choice>,
    pin_until: String,
    command: Uuid,
    publish_key: Uuid,
    summary: Option<Summary>,
    error: Option<String>,
    /// Shown beside the audience field: nothing was chosen (FR-038).
    audience_error: bool,
    /// Where the office verifies guardian links (FR-037).
    verify_href: Option<String>,
    recovery_key: String,
    discussions_allowed: bool,
    /// 054 FR-025: announcement or official discussion, chosen first.
    kinds: Vec<Kind>,
    kind: &'static str,
    settings_href: String,
}

struct Kind {
    value: &'static str,
    label: String,
    disabled: bool,
}

fn choices<'a>(
    values: impl IntoIterator<Item = (&'a str, &'a str)>,
    selected: &str,
    tr: Translator,
) -> Vec<Choice> {
    values
        .into_iter()
        .map(|(value, key)| Choice {
            value: value.to_string(),
            label: tr.t(key),
            checked: value == selected,
        })
        .collect()
}

async fn compose_page(
    req: &Request<'_>,
    auth: &Auth,
    cfg: &Config,
    draft: Draft,
    summary: Option<Preview>,
    error: Option<String>,
) -> Result<ComposePage, Problem> {
    let (tr, layout, shell) = chrome(
        req,
        auth,
        &crate::page::translator_for_actor(&req.actor).t("inbox-compose"),
    )
    .await?;
    let selection = &draft.content.selection;
    let group_rows = inbox::options(req, false, None, i64::MAX)
        .await
        .map_err(|e| problem(auth, e))?;
    let groups = match group_rows {
        AudienceOptions::Groups(rows) => rows
            .into_iter()
            .map(|r| Choice {
                value: r.id.to_string(),
                label: r.label,
                checked: selection.group_ids().contains(&r.id),
            })
            .collect(),
        _ => unreachable!("asked for group options"),
    };
    // FR-038: an office notice starts with no audience; a teacher only has their own classes and pupils.
    let unchosen = matches!(selection, Selection::Groups { ids, recipients: None } if ids.is_empty()) && req.actor.role.is_office();
    let mut modes = if unchosen { vec![("", "inbox-choose-recipients")] } else { Vec::new() };
    modes.extend([("groups", "inbox-groups"), ("pupils", "inbox-pupils")]);
    let pupils = inbox::pupil_options(req)
        .await
        .map_err(|e| problem(auth, e))?
        .into_iter()
        .map(|r| Choice {
            value: r.id.to_string(),
            label: r.label,
            checked: selection.student_ids().contains(&r.id),
        })
        .collect();
    let mut staff = Vec::new();
    if req.actor.role.is_office() {
        modes.extend([
            ("all_staff", "inbox-all-staff"),
            ("teachers_only", "inbox-teachers-only"),
            ("selected_staff", "inbox-selected-staff"),
            ("all_guardians", "inbox-all-guardians"),
        ]);
        if let AudienceOptions::Staff(rows) = inbox::options(req, true, None, i64::MAX)
            .await
            .map_err(|e| problem(auth, e))?
        {
            staff = rows
                .into_iter()
                .map(|r| Choice {
                    value: r.membership_id.to_string(),
                    label: Role::parse(&r.role).map_or_else(
                        || r.label.clone(),
                        |role| format!("{} · {}", r.label, tr.t(role.message_key())),
                    ),
                    checked: selection.staff_ids().contains(&r.membership_id),
                })
                .collect();
        }
    }
    let recipient_types = choices(
        [
            ("guardians", "inbox-guardians"),
            ("students", "inbox-students"),
            ("both", "inbox-both"),
        ],
        selection
            .group_recipients()
            .map(GroupRecipients::as_str)
            .unwrap_or_default(),
        tr,
    );
    let modes_c = choices(modes, if unchosen { "" } else { selection.mode() }, tr);
    let audience_label = recipient_types.iter().chain(&modes_c).find(|m| m.checked).map(|m| m.label.clone()).unwrap_or_default();
    let draft_body = draft.content.body.clone();
    let draft_title = draft.content.title.clone();
    let path = format!("{}/drafts", base(&req.actor));
    let discussions_allowed = db::conversations::settings::get(req)
        .await
        .is_ok_and(|s| s.notice_discussions_enabled);
    let kinds = vec![
        Kind { value: "", label: tr.t("conversations-new-notice"), disabled: false },
        Kind { value: "on", label: tr.t("conversations-kind-discussion"), disabled: !discussions_allowed },
    ];
    let kind = if draft.content.flags.discussion_enabled && discussions_allowed { "on" } else { "" };
    let may_verify = req.actor.role.is_office().then(|| {
        school_path(&req.actor.school.slug, format_args!("/{}/students?attention=unverified_link", req.actor.role.as_str()))
    });
    Ok(ComposePage {
        kinds,
        kind,
        settings_href: school_path(&req.actor.school.slug, format_args!("/{}/conversations", req.actor.role.as_str())),
        layout,
        tr,
        shell,
        no_actions: vec![],
        title: tr.t("inbox-compose"),
        action: format!("{path}/{}", draft.id),
        back: path,
        groups,
        staff,
        pupils,
        modes: modes_c,
        recipient_types,
        pin_until: draft
            .content
            .flags
            .pin_until
            .map(|d| d.to_string())
            .unwrap_or_default(),
        draft,
        command: uuid_v7((cfg.now_ms)()),
        publish_key: uuid_v7((cfg.now_ms)()),
        summary: summary.map(|p| Summary {
            title: draft_title.unwrap_or_else(|| draft_body.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(80).collect()),
            school: req.actor.school.name_ar.clone(),
            audience: std::iter::once(audience_label).chain((!p.class_labels.is_empty()).then(|| p.class_labels.join("، "))).collect::<Vec<_>>().join(" · "),
            body: draft_body.clone(),
            recipients: p.recipient_count,
            blocked: p.recipient_count == 0 && p.pupils.is_empty(),
            excluded: (p.excluded_unverified > 0).then(|| tr.t_args("inbox-excluded-unverified", &Args::new().num("count", p.excluded_unverified))),
            count: tr.t_args(
                "inbox-preview-count",
                &Args::new().num("count", p.recipient_count),
            ),
            digest: p.audience_digest,
            revision: p.draft_revision,
            needs_confirmation: p.pupils.iter().any(|pupil| pupil.flagged()),
            pupils: p
                .pupils
                .into_iter()
                .map(|pupil| PupilSummary {
                    id: pupil.student_id,
                    flagged: pupil.flagged(),
                    count: tr.t_args(
                        "inbox-preview-count",
                        &Args::new().num("count", pupil.recipient_count),
                    ),
                    label: pupil.label,
                    guardians: pupil
                        .guardians
                        .unwrap_or_default()
                        .into_iter()
                        .map(|g| GuardianRow {
                            id: g.guardian_id,
                            relationship: tr.t(domain::students::Relationship::parse(&g.relationship)
                                .map_or("relationship-other", domain::students::Relationship::message_key)),
                            label: g.label,
                            ticked: g.ticked,
                        })
                        .collect(),
                })
                .collect(),
        }),
        error,
        audience_error: false,
        verify_href: may_verify,
        recovery_key: auth.token.inbox_draft_key(req.actor.membership_id),
        discussions_allowed,
    })
}

async fn draw_compose(
    auth: &Auth,
    db: &Db,
    cfg: &Config,
    id: Uuid,
    with_preview: bool,
    warning: Option<ProblemCode>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let draft = inbox::get_draft(&req, id)
        .await
        .map_err(|e| problem(auth, e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let audience_error = with_preview && !draft.content.selection.is_complete();
    let (summary, error) = if with_preview {
        match inbox::preview(&req, id).await {
            Ok(p) => (Some(p), None),
            Err(Refusal::Invalid) if audience_error && !draft.content.body.trim().is_empty() => (None, None),
            Err(Refusal::Invalid | Refusal::GroupUnavailable) => {
                (None, Some(tr.t("inbox-preview-unavailable")))
            }
            Err(e) => return Err(problem(auth, e)),
        }
    } else {
        (None, None)
    };
    let error = warning.map(|code| tr.t(code.title_key())).or(error);
    let mut page = compose_page(&req, auth, cfg, draft, summary, error).await?;
    page.audience_error = audience_error;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn compose(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    draw_compose(
        &auth,
        &db,
        &cfg,
        path_id(&p, &auth)?,
        q.contains_key("preview"),
        None,
    )
    .await
}

async fn preview(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    draw_compose(&auth, &db, &cfg, path_id(&p, &auth)?, true, None).await
}

fn form_content(form: &Form, auth: &Auth) -> Result<Content, Problem> {
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let ids = |name| {
        form.all(name)
            .iter()
            .map(|v| Uuid::parse_str(v).map_err(|_| invalid()))
            .collect::<Result<Vec<_>, _>>()
    };
    let selection = match form.get("mode") {
        Some("") => NO_AUDIENCE,
        Some("all_staff") => Selection::AllStaff,
        Some("teachers_only") => Selection::TeachersOnly,
        Some("all_guardians") => Selection::AllGuardians,
        Some("selected_staff") => Selection::SelectedStaff(ids("staff")?),
        Some("pupils") => Selection::Pupils {
            ids: ids("pupil")?,
            item: None,
        },
        Some("groups") => Selection::Groups {
            ids: ids("group")?,
            recipients: form
                .get("group_recipients")
                .and_then(GroupRecipients::parse),
        },
        _ => return Err(invalid()),
    };
    let pin_until = form
        .optional("pin_until")
        .as_deref()
        .map(|v| domain::calendar::parse_date(v).map_err(|_| invalid()))
        .transpose()?;
    Ok(Content {
        title: domain::inbox::title(form.get("title")).map_err(|()| invalid())?,
        body: form.get("body").unwrap_or_default().into(),
        selection,
        flags: Flags {
            important: form.get("important").is_some(),
            request_acknowledgement: form.get("request_acknowledgement").is_some(),
            pin_until,
            discussion_enabled: form.get("discussion_enabled") == Some("on"),
        },
    })
}

async fn save(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let draft = inbox::save_draft(
        &req,
        id,
        revision(&form, &auth)?,
        command(&form, &auth)?,
        &form_content(&form, &auth)?,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    let path = format!("{}/drafts/{id}", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    if headers.contains_key("x-inbox-autosave") {
        return Ok(crate::api::reply(
            StatusCode::OK,
            &serde_json::json!({
                "revision": draft.revision, "command": uuid_v7((cfg.now_ms)())
            }),
        ));
    }
    let suffix = if form.get("intent") == Some("preview") {
        "?preview=1"
    } else {
        ""
    };
    Ok(no_store(see_other(&format!("{path}{suffix}"))))
}

async fn publish(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let draft_id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let outcome = inbox::publish_confirmed(
        &req,
        draft_id,
        revision(&form, &auth)?,
        &form.text("digest"),
        command(&form, &auth)?,
        form.get("confirm_no_recipient").is_some(),
    )
    .await;
    match outcome {
        Ok(n) => {
            // FR-040: the notice page confirms how many people it went to, as the review counted them.
            let path = format!("{}/notices/{}?sent={}", base(&req.actor), n.id, form.get("recipients").and_then(|v| v.parse::<i64>().ok()).unwrap_or_default());
            let school = req.actor.school_id;
            let intents = inbox::dispatch::publication_intents(&req, n.id)
                .await
                .map_err(|e| auth.internal(e))?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            delivery::announce_all(queue.as_ref().map(|q| &q.0), school, intents).await;
            Ok(no_store(see_other(&path)))
        }
        Err(error @ (Refusal::AudienceChanged | Refusal::Revision)) => {
            let code = if matches!(error, Refusal::AudienceChanged) {
                ProblemCode::InboxAudienceChanged
            } else {
                ProblemCode::InboxRevisionConflict
            };
            req.rollback().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            let mut response = draw_compose(&auth, &db, &cfg, draft_id, true, Some(code)).await?;
            *response.status_mut() = StatusCode::CONFLICT;
            Ok(response)
        }
        // FR-037: the redrawn review says why itself.
        Err(error @ (Refusal::PupilsUnconfirmed | Refusal::NoRecipients)) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            let warning = matches!(error, Refusal::PupilsUnconfirmed).then_some(ProblemCode::ValidationFailed);
            let mut response = draw_compose(&auth, &db, &cfg, draft_id, true, warning).await?;
            *response.status_mut() = StatusCode::UNPROCESSABLE_ENTITY;
            Ok(response)
        }
        Err(e) => Err(problem(&auth, e)),
    }
}

/// FR-030: the office ticks or unticks one guardian in the preview, then sees the new preview.
async fn choose_guardian(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let field = |name| {
        form.get(name)
            .and_then(|v| Uuid::parse_str(v).ok())
            .ok_or_else(invalid)
    };
    let (student, guardian) = (field("student")?, field("guardian")?);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::choose_guardian(&req, id, student, guardian, form.get("ticked") == Some("1"))
        .await
        .map_err(|e| problem(&auth, e))?;
    let path = format!("{}/drafts/{id}?preview=1", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other(&path)))
}

#[derive(Template)]
#[template(path = "inbox/notice.html")]
struct NoticePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back: String,
    notice: db::inbox::Notice,
    author: String,
    when: String,
    corrected: Option<String>,
    reminded: Option<String>,
    command: Uuid,
    action: String,
    reply_children: Vec<Choice>,
    staff_reply: bool,
    /// FR-042: `(label, href)` of the conversations this notice already has with its reader.
    reply_threads: Vec<(String, String)>,
    can_correct: bool,
    can_archive: bool,
    discussion_href: Option<String>,
    /// «فتح مكتب التعويض», on the notice of a reported absence (005 FR-028).
    desk_href: Option<String>,
    /// FR-040: what was just done, said once.
    done: Option<String>,
}

/// A request a browser makes on its own guess, ahead of any tap: a prefetch or prerender from the
/// speculation rules every page carries, or a link preview. `Sec-Purpose` is the standard header; the
/// others are what older browsers and previewers send.
pub(super) fn is_speculative(headers: &HeaderMap) -> bool {
    let named = |name: &str| {
        headers
            .get_all(name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .map(|token| token.trim().to_ascii_lowercase())
            .any(|token| matches!(token.as_str(), "prefetch" | "prerender" | "preview"))
    };
    ["sec-purpose", "purpose", "x-purpose", "x-moz"].into_iter().any(named)
}

/// Whether this request is somebody going to the page: a `GET` (a `HEAD` shows nothing) that a browser
/// made as a document navigation. A request that says it is a script's `fetch` or a frame is not, and
/// a client that says nothing about itself (a browser without fetch metadata, a plain HTTP client)
/// is taken at its word.
fn is_navigation(method: &Method, headers: &HeaderMap) -> bool {
    let says = |name: &str, want: &str| {
        headers.get(name).and_then(|v| v.to_str().ok()).is_none_or(|v| v.eq_ignore_ascii_case(want))
    };
    *method == Method::GET && !is_speculative(headers) && says("sec-fetch-mode", "navigate") && says("sec-fetch-dest", "document")
}

async fn notice(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
    method: Method,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    // A page fetched ahead of any tap is not a display. It must never become an opening, and it must
    // not be kept to stand in for the display that is: declining it here means the real navigation
    // always reaches this handler, which is the only place that records (015 FR-026).
    if is_speculative(&headers) {
        return Ok(no_store(StatusCode::TOO_EARLY.into_response()));
    }
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let mut row = inbox::get_notice(&req, path_id(&p, &auth)?)
        .await
        .map_err(|e| problem(&auth, e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    // 040 behaviour notes: a guardian's behaviour-note item opens the note's own page, which records the
    // opening (040 FR-016, SC-005).
    if req.actor.role == domain::Role::Guardian
        && inbox::child_item_ref(&req, row.reference.id).await.map_err(|e| problem(&auth, e))?
            .is_some_and(|(_, t)| t == db::behaviour::ITEM_TYPE)
    {
        return Ok(no_store(see_other(&crate::web::behaviour::family_href(&req.actor, row.reference.id))));
    }
    // Displaying the current revision to one of its recipients is what an opening is. Access was just
    // read in this transaction and the record repeats the check, so what is recorded is what was
    // shown; a revisit finds the opening there and writes nothing; it never acknowledges. If the
    // revision moved on in between, this display records nothing and the next one will.
    if is_navigation(&method, &headers) && row.is_recipient && !row.archived && row.state == "not_opened" {
        let key = uuid_v7((cfg.now_ms)());
        match inbox::record_receipt(&req, row.reference.id, row.reference.sequence, key, ReceiptEvent::Opened).await {
            Ok(event) => row.state = event.as_str().to_string(),
            Err(Refusal::Revision | Refusal::Missing | Refusal::AcknowledgementUnavailable) => {}
            Err(e) => return Err(problem(&auth, e)),
        }
    }
    let (tr, layout, shell) = chrome(
        &req,
        &auth,
        &crate::page::translator_for_actor(&req.actor).t("inbox-notice"),
    )
    .await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let threads = inbox::reply_threads(&req, row.reference.id).await.map_err(|e| problem(&auth, e))?;
    let mut reply_children: Vec<Choice> = if row.is_recipient && !row.archived {
        inbox::question_children(&req)
            .await
            .map_err(|e| problem(&auth, e))?
            .into_iter()
            .filter(|child| row.children.contains(&child.id))
            .map(|child| Choice {
                value: child.id.to_string(),
                label: child.label,
                checked: false,
            })
            .collect()
    } else {
        Vec::new()
    };
    let named = threads.len() + reply_children.len() > 1;
    let reply_threads = threads
        .iter()
        .map(|(child, thread)| {
            let child = child.filter(|_| named).and_then(|id| reply_children.iter().find(|c| c.value == id.to_string()));
            let label = [Some(tr.t("inbox-open-thread")), child.map(|c| c.label.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            (label, format!("{}/threads/{thread}", base(&req.actor)))
        })
        .collect();
    reply_children.retain(|c| !threads.iter().any(|(child, _)| child.is_some_and(|id| id.to_string() == c.value)));
    let staff_reply = threads.is_empty()
        && row.is_recipient
        && !row.archived
        && row.attribution_kind == "office"
        && !matches!(req.actor.role, Role::Guardian | Role::Student);
    let desk = crate::web::office::attendance::cover::notice_day(&req, row.reference.id, crate::web::attendance_ui::now_utc(&cfg)).await.map_err(|e| auth.internal(e))?;
    let sent = q.get("sent").and_then(|v| v.parse::<i64>().ok()).filter(|n| row.is_sender && *n >= 0);
    let page = NoticePage {
        desk_href: desk.map(|day| format!("{}?date={day}", crate::web::office::attendance::cover::cover_root(&req.actor))),
        done: sent.map(|n| tr.t_args("inbox-sent-to", &Args::new().num("count", n))),
        reply_children,
        staff_reply,
        reply_threads,
        can_correct: !row.archived && row.can_correct,
        can_archive: !row.archived && req.actor.role.is_office(),
        layout,
        tr,
        shell,
        title: tr.t("inbox-notice"),
        no_actions: vec![],
        back: base(&req.actor),
        author: row.author.clone().map_or_else(|| attribution(&row, tr), |name| format!("{} · {}", attribution(&row, tr), tr.t_args("inbox-written-by", &Args::new().str("name", name)))),
        when: fmt.datetime(row.published_at),
        corrected: row.corrected_at.map(|at| fmt.datetime(at)),
        reminded: row.last_reminded_at.map(|at| fmt.datetime(at)),
        action: format!("{}/notices/{}", base(&req.actor), row.reference.id),
        command: uuid_v7((cfg.now_ms)()),
        discussion_href: row.discussion_conversation_id.map(|cid| {
            school_path(
                &req.actor.school.slug,
                format_args!("/{}/conversations/{cid}", req.actor.role.as_str()),
            )
        }),
        notice: row,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn apply_receipt(
    auth: Auth,
    db: Db,
    p: HashMap<String, String>,
    body: Bytes,
    event: ReceiptEvent,
    queue: Option<Extension<EventsQueue>>,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    inbox::record_receipt(
        &req,
        id,
        revision(&form, &auth)?,
        command(&form, &auth)?,
        event,
    )
    .await
    .map_err(|e| problem(&auth, e))?;
    // 040 behaviour notes: an acknowledgement alerts the note's author (040 FR-035).
    let alerts = if event == ReceiptEvent::Acknowledged {
        crate::behaviour::family_answered(&req, Some(id), None).await.map_err(|e| auth.internal(e))?
    } else {
        Vec::new()
    };
    let school = req.actor.school_id;
    let path = format!("{}/notices/{id}", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    if event == ReceiptEvent::Acknowledged {
        crate::obs::biz(crate::obs::BizEvent::NoticeAcknowledged, None, 1);
    }
    delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, alerts).await;
    Ok(no_store(see_other(&path)))
}

async fn opened(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    apply_receipt(auth, db, p, body, ReceiptEvent::Opened, None).await
}

async fn acknowledge(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    apply_receipt(auth, db, p, body, ReceiptEvent::Acknowledged, queue).await
}

const RESUME_COOKIE: &str = "__Host-mb_inbox_resume";

pub(crate) fn resume_link(headers: &axum::http::HeaderMap) -> Option<String> {
    let cookies = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    let locator = cookies
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == RESUME_COOKIE).then_some(value))?;
    delivery::decode_locator(locator)?;
    Some(format!("/inbox/open/{locator}"))
}

fn resume_cookie(locator: &str, max_age: u32) -> String {
    format!("{RESUME_COOKIE}={locator}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age={max_age}")
}

#[derive(Template)]
#[template(path = "inbox/link_account.html")]
struct LinkAccount {
    layout: Layout,
    tr: Translator,
    demo: bool,
}

async fn link(
    Extension(db): Extension<Db>,
    Path(locator): Path<String>,
    request: axum::extract::Request,
) -> Result<Response, Problem> {
    use crate::web::see_other_with_cookie;
    let (parts, _) = request.into_parts();
    let dispatch_id = delivery::parse_dispatch_query(parts.uri.query());
    let sign_in = || {
        no_store(see_other_with_cookie(
            "/sign-in",
            &resume_cookie(&locator, 600),
        ))
    };
    let (auth, recipient) = match delivery::link_auth(&parts, &locator) {
        Ok(pair) => pair,
        Err(p) if p.code == ProblemCode::Unauthenticated => return Ok(sign_in()),
        Err(p) => return Err(p),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    // 050 US3: a live session with no role left is told so, not sent to sign in again.
    let signed_in = db::account::my_account(&*conn, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?
        .is_some();
    let req = match auth.begin(&mut conn).await {
        Ok(req) => req,
        Err(p) if p.code == ProblemCode::Unauthenticated && !signed_in => return Ok(sign_in()),
        Err(p) if matches!(p.code, ProblemCode::Forbidden | ProblemCode::Unauthenticated) => {
            let tr = auth.translator;
            let page = LinkAccount {
                layout: crate::page::layout_public(tr, tr.t("inbox-alert-open")),
                tr,
                demo: cfg!(feature = "demo"),
            };
            let mut response = no_store(render(StatusCode::FORBIDDEN, &page, &parts.headers)?);
            if !page.demo
                && let Ok(cookie) = axum::http::HeaderValue::from_str(&resume_cookie(&locator, 600))
            {
                response
                    .headers_mut()
                    .append(axum::http::header::SET_COOKIE, cookie);
            }
            return Ok(response);
        }
        Err(p) => return Err(p),
    };
    let notice = inbox::dispatch::linked_notice(&req, recipient)
        .await
        .map_err(|e| auth.internal(e))?;
    let path = match notice {
        // 038 FR-020: a presence request opens its own page, never الرسائل.
        Some(notice)
            if inbox::child_item_ref(&req, notice)
                .await
                .map_err(|e| crate::inbox::problem(&auth, e))?
                .is_some_and(|(_, t)| t == domain::presence::ITEM_TYPE) =>
        {
            school_path(&req.actor.school.slug, format_args!("/{}/presence/{notice}", req.actor.role.as_str()))
        }
        // 047: an activity invitation opens the activity's page, never الرسائل.
        Some(notice)
            if inbox::child_item_ref(&req, notice)
                .await
                .map_err(|e| crate::inbox::problem(&auth, e))?
                .is_some_and(|(_, t)| t == domain::activities::ITEM_TYPE) =>
        {
            school_path(&req.actor.school.slug, format_args!("/{}/activities/{notice}", req.actor.role.as_str()))
        }
        Some(notice) => {
            if let Some(att) = inbox::dispatch::linked_attendance_target(&req, notice)
                .await
                .map_err(|e| auth.internal(e))?
            {
                let school = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
                match att.destination {
                    "register" => format!("{school}/sessions/{}/register", att.id),
                    "office_absence" | "my_absence" => format!("{school}/absences/{}", att.id),
                    "cover_desk" => match att.date {
                        Some(d) => format!("{school}/cover?date={d}"),
                        None => format!("{school}/cover"),
                    },
                    "family_attendance" => format!("{school}/child/{}/attendance", att.id),
                    _ => format!("{}/notices/{notice}", base(&req.actor)),
                }
            } else {
                format!("{}/notices/{notice}", base(&req.actor))
            }
        }
        None => {
            if let Some((kind, id)) = inbox::dispatch::linked_feature(&req, recipient)
                .await
                .map_err(|e| auth.internal(e))?
            {
                let inbox = base(&req.actor);
                let school = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
                match (kind.as_str(), id) {
                    ("thread", Some(id)) => format!("{inbox}/threads/{id}"),
                    // 066 FR-033: the changed lesson in the child's or the teacher's week.
                    ("family_week" | "teacher_week", child) => {
                        let week = db::inbox::lesson_alert::linked_date(&req, recipient).await.map_err(|e| auth.internal(e))?
                            .map(|d| format!("?week={d}")).unwrap_or_default();
                        match child {
                            Some(child) => format!("{school}/child/{child}/schedule{week}"),
                            None => format!("{school}/schedule{week}"),
                        }
                    }
                    ("handover", None) => format!("{inbox}/threads?view=handover"),
                    ("conversation", Some(id)) => format!("{school}/conversations/{id}"),
                    ("suggestions", None) => format!("{school}/suggestions"),
                    ("progress", Some(id)) => format!("{school}/family/progress/{id}"),
                    ("activity", Some(id)) => format!("{school}/activities/supervising/{id}"),
                    ("activity_office", Some(id)) => format!("{school}/activities/{id}"),
                    ("statement", Some(_)) => format!("{school}/statement"),
                    ("voice_lesson", Some(lesson)) => {
                        let child = inbox::dispatch::linked_feature_pupil(&req, recipient)
                            .await.map_err(|e| auth.internal(e))?
                            .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
                        format!("{school}/voice-lessons/{lesson}?child={child}")
                    }
                    _ => return Err(auth.problem(ProblemCode::NotFound)),
                }
            } else {
                let Some((route, target)) = db::staff_alerts::linked_staff_web_alert(&req, recipient)
                    .await
                    .map_err(|e| problem(&auth, e))?
                else {
                    delivery::record_and_log_open(&req, &parts, dispatch_id, recipient, "not_found").await;
                    return Err(auth.problem(ProblemCode::NotFound));
                };
                staff_alert_path(&req.actor, &route, target)
            }
        }
    };
    delivery::record_and_log_open(&req, &parts, dispatch_id, recipient, "ok").await;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other_with_cookie(
        &path,
        &resume_cookie("", 0),
    )))
}

/// Foundation 038–040 (2026-12-20): staff alerts. The web page of a staff alert's route, registered
/// by the feature that owns it (038 `presence_request`, 039 `extra_session`, 040 `behaviour_note`).
/// An unknown route opens the role's home.
const STAFF_ALERT_ROUTES: &[(&str, fn(&Actor, Uuid) -> String)] = &[
    // 038 guardian presence request: the escalation opens the request's tracking page.
    ("presence_request", |actor, id| school_path(&actor.school.slug, format_args!("/{}/presence/{id}", actor.role.as_str()))),
    // 039 exceptional session
    ("extra_session", crate::web::office::extra_sessions::staff_alert_path),
    // 038 FR-058: a dated session opens its register; a teacher-cancelled session alert opens its review/cancel page.
    ("session", |actor, id| school_path(&actor.school.slug, format_args!("/{}/sessions/{id}/register", actor.role.as_str()))),
    ("session_cancellation", |actor, id| school_path(&actor.school.slug, format_args!("/{}/sessions/{id}/cancel", actor.role.as_str()))),
    // 059: the pupil's announced absences, and fallback student record for teachers when no session exists.
    (db::pupil_absences::ROUTE, crate::web::pupil_absences::path),
    ("student", |actor, id| school_path(&actor.school.slug, format_args!("/{}/students/{id}", actor.role.as_str()))),
    // 040 behaviour notes: the note's detail page.
    (db::behaviour::alerts::ROUTE, |a: &Actor, id: Uuid| crate::behaviour::web_href(&a.school.slug, a.role, id)),
];

pub(crate) fn staff_alert_path(actor: &Actor, route: &str, target: Uuid) -> String {
    STAFF_ALERT_ROUTES
        .iter()
        .find(|(key, _)| *key == route)
        .map_or_else(
            || crate::page::home_path(&actor.school.slug, actor.role),
            |(_, page)| page(actor, target),
        )
}
