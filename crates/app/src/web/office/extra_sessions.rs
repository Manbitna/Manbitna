//! The exceptional extra session, the direction's web pages (feature 039 T036, T054, T061, T062;
//! contracts/web-routes.md "Direction"; FR-002, FR-005a, FR-014, FR-019 to FR-021, FR-024 to FR-026, FR-035).
//!
//! - `GET …/office/extra-sessions?period=&filter=&week=`: the «الحصص الإضافية» daily tab. Period and filter are
//!   chips with a school-tint selected state; the week summary (count, how many by teachers, total time);
//!   uniform rows. A row opens the session in a sheet (htmx: a centred modal from 600 px, a bottom sheet
//!   below), and is a link to the same detail as a full page without JavaScript.
//! - `GET …/extra-sessions/{id}`: facts, the reason or «لم يذكر المعلّم سببًا», the full check with names, the
//!   history and the actions (seen, edit, cancel, open the session).
//! - `POST …/{id}/seen`, `POST …/seen-all`: «اطّلعت» for the current member.
//! - `POST …/check`: the check fragment with every name and the teacher picker, free teachers first.
//! - `GET …/{id}/edit`, `POST …/{id}`: edit (teacher included); cancelling is 038's confirmation.
//! - 003's `GET|POST …/office/sessions/new` is [`new_form`] and [`create`]: type, note, optional reason, the
//!   live check, «تأكيد التغيير» (live) or «حفظ المسودّة» (a draft for «مسودّات للنشر»).
//! - `…/admin/settings/extra-session-types`: rename, add, hide, show (1 to 12 active).
//!
//! The director and the administrators only (`ViewSchedule` to read, `ManageSessionChanges` to write); the
//! database re-checks the role. Nothing here logs a reason, a note or a name.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::extra_sessions::check::Input;
use db::extra_sessions::list::{self, Filter};
use db::extra_sessions::{Refusal, add, edit, seen, types};
use domain::Action;
use domain::extra_sessions::Channel;
use domain::extra_sessions::check::Viewer;
use i18n::Translator;
use uuid::Uuid;

use super::sessions::{begin, id_of, office_root};
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action as Button, DataView, Fragment, ListDef, ListState, Row, RowActions};
use crate::services::Services;
use crate::ui::Cell;
use crate::web::listing;
use crate::extra_sessions::{self as xs, CheckLine, HistoryLine, Period};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, may, translator_for_actor};
use crate::queue::{self, Item, Spec};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Detail as Fact, HeaderAction};
use crate::web::students::common::{allow, chrome};
use crate::web::teacher::extra_sessions::{
    Mode, Queue, WhereFragment, announce_after, change_of, commit_for_announce, form_page, not_editable, notice_text, shown_fields, shown_refusal, typed_of,
    typed_of_session, where_view,
};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office/extra-sessions";
    let t = "/s/{slug}/{role}/admin/settings/extra-session-types";
    Router::new()
        .route(o, get(list_page))
        .route(&format!("{o}/check"), post(check))
        .route(&format!("{o}/print"), post(print))
        .route(&format!("{o}/seen-all"), post(seen_all))
        .route(&format!("{o}/{{id}}"), get(detail).post(save_edit))
        .route(&format!("{o}/{{id}}/edit"), get(edit_form))
        .route(&format!("{o}/{{id}}/seen"), post(seen_one))
        .route(t, get(types_page).post(type_add))
        .route(&format!("{t}/{{id}}"), post(type_rename))
        .route(&format!("{t}/{{id}}/hide"), post(type_hide))
        .route(&format!("{t}/{{id}}/show"), post(type_show))
        .route(&format!("{t}/print"), post(types_print))
}

/// The page of a staff alert about an extra session (R13): the direction opens it in the list's sheet, a
/// teacher opens the dated session page.
pub(crate) fn staff_alert_path(actor: &db::context::Actor, session_id: Uuid) -> String {
    if actor.role.is_office() {
        format!("{}/{session_id}", list_base(actor))
    } else {
        school_path(&actor.school.slug, format_args!("/{}/sessions/{session_id}/register", actor.role.as_str()))
    }
}

fn list_base(actor: &db::context::Actor) -> String {
    format!("{}/extra-sessions", office_root(actor))
}

/// A return address on the list, or the list itself.
fn back_to(actor: &db::context::Actor, back: &str) -> String {
    let base = list_base(actor);
    if back.starts_with(&format!("{base}?")) || back == base { back.to_string() } else { base }
}

// ---------------------------------------------------------------------------------------------
// The list

#[derive(Template)]
#[template(path = "extra_sessions/list.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    notice: String,
    unseen: bool,
    seen_all_action: String,
    here: String,
    list: DataView,
}

const SORTS: [&str; 2] = ["date", "group"];
pub(crate) const DEF: ListDef<'static> = ListDef {
    views: &["upcoming", "unseen", "past"],
    filters: &["date", "group", "filter", "period", "week"],
    // 039's chip for the sessions not yet seen; [`state_of`] then forgets the chip.
    aliases: &[("filter", "unseen", "view", "unseen")],
};

/// The list's state. An old address asks for the unseen sessions with a filter no row carries: only its view is kept.
fn state_of<'p>(pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let mut state = ListState::parse(DEF, pairs);
    if state.filter("filter") == Filter::Unseen.as_str() {
        state.drop_filter("filter");
    }
    state
}

pub(crate) fn spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "extra",
        base,
        title_key: "extra-list-title",
        views: vec![
            ("upcoming", tr.t("extra-view-upcoming")),
            ("unseen", tr.t("extra-filter-unseen")),
            ("past", tr.t("extra-view-past")),
        ],
        filters: vec![
            ("date", tr.t("ui-col-date")),
            ("group", tr.t("extra-col-group")),
            ("filter", tr.t("extra-filter-by")),
        ],
        columns: vec![
            ("date", tr.t("extra-col-when"), 14),
            ("time", tr.t("ui-col-time"), 12),
            ("group", tr.t("extra-col-group"), 12),
            ("teacher", tr.t("extra-col-teacher"), 14),
            ("type", tr.t("extra-col-type"), 12),
            ("status", tr.t("extra-col-state"), 12),
        ],
        search_label: None,
        empty: tr.t("extra-empty"),
    }
}

/// The extra sessions of the state as list items: upcoming ones first and soonest first, then the past
/// ones, latest first. An old `period=` address still narrows to its week or month.
pub(crate) async fn items(
    req: &db::context::Request<'_>,
    tr: Translator,
    state: &ListState,
) -> db::Result<(Vec<Item>, Vec<xs::Item>)> {
    let actor = &req.actor;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::timetable::today(req).await?;
    let (from, to) = match state.filter("period") {
        "week" | "month" => {
            let anchor =
                NaiveDate::parse_from_str(state.filter("week"), "%Y-%m-%d").unwrap_or(today);
            Period::parse(state.filter("period")).range(
                anchor,
                crate::schedule::week_start(&actor.school.weekend_days),
            )
        }
        _ => (None, None),
    };
    let mut rows = list::list_for(
        req,
        &list::Query {
            from,
            to,
            ..list::Query::default()
        },
    )
    .await?;
    match state.filter("filter") {
        "teachers" => rows.retain(|r| r.added_by_role == "teacher"),
        "office" => rows.retain(|r| r.added_by_role == "office"),
        "cancelled" => rows.retain(|r| r.status == "cancelled"),
        _ => {}
    }
    rows.sort_by_key(|r| (r.date < today, r.date, r.start));
    let past = rows.partition_point(|r| r.date < today);
    rows[past..].reverse();
    let base = list_base(actor);
    let manage = may(actor, Action::ManageSessionChanges);
    let here = state.href(&base);
    let shown: Vec<xs::Item> = rows
        .into_iter()
        .map(|r| xs::item(r, tr, &fmt, true, actor.membership_id))
        .collect();
    let items = shown
        .iter()
        .map(|i| {
            let r = &i.row;
            let id = r.session_id;
            let day = fmt.session_day(r.date);
            let teacher = r
                .teacher_name
                .clone()
                .unwrap_or_else(|| tr.t("ui-empty-cell"));
            let chip = match i.state {
                "cancelled" => "neutral",
                "new" | "needs_decision" => "late",
                _ => "extra",
            };
            let button = (!r.seen).then(|| Button {
                icon: "circle-check".into(),
                label: tr.t("extra-seen"),
                post: format!("{base}/{id}/seen"),
                fields: vec![("back".into(), here.clone())],
                ..Button::default()
            });
            let mut menu = Vec::new();
            if i.editable && manage {
                menu.push(Button::link(
                    "pencil",
                    tr.t("extra-edit"),
                    format!("{base}/{id}/edit"),
                ));
                let mut cancel = Button::link(
                    "x",
                    tr.t("session-cancel-action"),
                    crate::page::with_return(&crate::session_cancel::cancel_href(actor, id), &here),
                );
                cancel.danger = true;
                menu.push(cancel);
            }
            let mut views = vec![if r.date < today { "past" } else { "upcoming" }];
            if !r.seen {
                views.push("unseen");
            }
            let mut filters = vec![
                ("date", r.date.to_string(), day.clone()),
                ("group", r.group_id.to_string(), r.group_label.clone()),
            ];
            filters.extend(
                [
                    ("teachers", "extra-filter-teachers"),
                    ("office", "extra-filter-office"),
                    ("cancelled", "extra-filter-cancelled"),
                ]
                .into_iter()
                .filter(|(v, _)| match *v {
                    "cancelled" => r.status == "cancelled",
                    "teachers" => r.added_by_role == "teacher",
                    _ => r.added_by_role == "office",
                })
                .map(|(v, key)| ("filter", v.to_string(), tr.t(key))),
            );
            Item {
                id,
                views,
                filters,
                sort: vec![
                    ("date", format!("{} {}", r.date, r.start)),
                    ("group", r.group_label.clone()),
                ],
                row: Row {
                    name: format!("{} {day}", r.group_label),
                    href: crate::page::with_return(&format!("{base}/{id}"), &here),
                    cells: vec![
                        Cell::plain(day.clone()),
                        Cell::ltr_text(i.time.clone()),
                        Cell::plain(r.group_label.clone()),
                        Cell::plain(teacher.clone()),
                        Cell::plain(i.type_label.clone()),
                        Cell::chip(chip, i.state_label.clone()),
                    ],
                    second: format!("{day} · {} · {teacher}", i.time),
                    actions: RowActions {
                        button,
                        items: menu,
                    },
                    testid: "extra-row".into(),
                    data_state: i.state.into(),
                    ..Row::default()
                },
                ..Item::default()
            }
        })
        .collect();
    Ok((items, shown))
}

/// The choices of the bar: the dates and groups of the rows, and who added.
fn data_view(
    tr: Translator,
    fmt: &SchoolFormat,
    state: &ListState,
    base: String,
    items: &[Item],
) -> DataView {
    let mut choices: Vec<Item> = items
        .iter()
        .map(|i| Item {
            filters: i
                .filters
                .iter()
                .filter(|f| f.0 == "group")
                .cloned()
                .collect(),
            ..Item::default()
        })
        .collect();
    choices.extend(
        [
            ("teachers", "extra-filter-teachers"),
            ("office", "extra-filter-office"),
            ("cancelled", "extra-filter-cancelled"),
        ]
        .map(|(v, key)| Item {
            filters: vec![("filter", v.to_string(), tr.t(key))],
            ..Item::default()
        }),
    );
    let spec = spec(tr, base);
    let mut all = queue::kept(state, items);
    queue::sorted(fmt, state, &spec, &mut all);
    let offset = usize::try_from(state.offset()).unwrap_or(0).min(all.len());
    let page = all.iter().skip(offset).take(queue::PAGE).copied().collect();
    let paged = queue::Paged {
        offset,
        total: all.len(),
        counts: queue::counts(state, items, &spec.views),
    };
    queue::view_of(tr, fmt, state, &spec, page, paged, &choices)
}

async fn list_page(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let state = state_of(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (items, _) = items(&req, tr, &state)
        .await
        .map_err(|e| auth.internal(e))?;
    let base = list_base(actor);
    let list = data_view(tr, &fmt, &state, base.clone(), &items);
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(
            StatusCode::OK,
            &Fragment { v: list },
            &headers,
        )?));
    }
    let title = tr.t("extra-list-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let mut actions = vec![HeaderAction {
        icon: "plus".into(),
        label: tr.t("extra-add-action"),
        href: format!("{}/sessions/new", office_root(actor)),
    }];
    if may(actor, Action::ManageSessionChanges) {
        actions.push(HeaderAction {
            icon: "settings".into(),
            label: tr.t("extra-types-title"),
            href: school_path(
                &actor.school.slug,
                format_args!(
                    "/{}/admin/settings/extra-session-types",
                    actor.role.as_str()
                ),
            ),
        });
    }
    let page = ListPage {
        layout,
        tr,
        shell,
        title,
        actions,
        back_href: String::new(),
        notice: notice_text(
            tr,
            query.iter().find(|(k, _)| k == "notice").map(|(_, v)| v),
        ),
        unseen: items.iter().any(|i| i.views.contains(&"unseen")),
        seen_all_action: format!("{base}/seen-all"),
        here: state.href(&base),
        list,
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    print_list(auth, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(
    auth: Auth,
    db: &Db,
    services: &crate::services::Services,
    form: &Form,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let tr = translator_for_actor(&req.actor);
    let state = state_of(form.pairs());
    let (items, _) = items(&req, tr, &state)
        .await
        .map_err(|e| auth.internal(e))?;
    queue::print(
        req,
        &auth,
        services,
        form,
        &state,
        &spec(tr, String::new()),
        &items,
    )
    .await
}

// ---------------------------------------------------------------------------------------------
// One session: the sheet (htmx) or a page

pub(crate) struct Detail {
    pub id: String,
    pub heading: String,
    pub state: &'static str,
    pub state_label: String,
    pub added_by: String,
    pub needs_decision: bool,
    pub facts: Vec<Fact>,
    pub reason: String,
    pub note: String,
    pub check_ran: bool,
    pub check: Vec<CheckLine>,
    pub history: Vec<HistoryLine>,
    pub seen_action: String,
    pub edit_href: String,
    pub cancel_href: String,
    pub open_href: String,
    pub back: String,
}

#[derive(Template)]
#[template(source = "{% import \"extra_sessions/_detail.html\" as dt %}{% call dt::detail(d) %}{% endcall %}", ext = "html")]
struct DetailFragment {
    tr: Translator,
    d: Detail,
}

#[derive(Template)]
#[template(path = "extra_sessions/detail.html")]
#[allow(dead_code)]
struct DetailPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    d: Detail,
}

async fn detail(auth: Auth, headers: HeaderMap, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let row = list::get_for(&req, id).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let open = row.open && row.status != "cancelled";
    let check = if open {
        let checked = db::extra_sessions::check::run(
            &req.tx,
            &Input { group_id: row.group_id, date: row.date, start: row.start, end: row.end, teacher_id: row.teacher_id, room_id: row.room_id, ignore: Some(id) },
        )
        .await
        .map_err(internal)?;
        Some(xs::check_view(&checked, Viewer::Office, tr))
    } else {
        None
    };
    let events = db::extra_sessions::events::history(&req.tx, id).await.map_err(internal)?;
    let i = xs::item(row, tr, &fmt, true, actor.membership_id);
    let base = list_base(actor);
    let back = back_to(actor, &auth.return_to(&actor.school.slug).map(|r| r.href).unwrap_or_default());
    let r = &i.row;
    let mut facts = vec![
        Fact { label: tr.t("extra-col-when"), value: format!("{} · {}", i.date, i.time), ltr: false },
        Fact { label: tr.t("extra-col-group"), value: r.group_label.clone(), ltr: false },
        Fact { label: tr.t("extra-col-teacher"), value: r.teacher_name.clone().unwrap_or_else(|| tr.t("ui-empty-cell")), ltr: false },
    ];
    if let Some(room) = &r.room_name {
        facts.push(Fact { label: tr.t("extra-field-room"), value: room.clone(), ltr: false });
    }
    facts.push(Fact { label: tr.t("extra-detail-type"), value: i.type_label.clone(), ltr: false });
    let d = Detail {
        id: id.to_string(),
        heading: format!("{} · {}", r.group_label, i.date),
        state: i.state,
        state_label: i.state_label.clone(),
        added_by: i.added_by.clone(),
        needs_decision: r.needs_decision && r.status != "cancelled",
        facts,
        reason: r.reason.trim().to_string(),
        note: r.note.clone().unwrap_or_default(),
        check_ran: check.is_some(),
        check: check.map(|c| c.lines).unwrap_or_default(),
        history: xs::history(events, tr, &fmt),
        seen_action: if r.seen { String::new() } else { format!("{base}/{id}/seen") },
        edit_href: if i.editable && may(actor, Action::ManageSessionChanges) { format!("{base}/{id}/edit") } else { String::new() },
        cancel_href: if i.editable && may(actor, Action::ManageSessionChanges) {
            crate::page::with_return(&crate::session_cancel::cancel_href(actor, id), &back)
        } else {
            String::new()
        },
        open_href: school_path(&actor.school.slug, format_args!("/{}/sessions/{id}/register", actor.role.as_str())),
        back: back.clone(),
    };
    if headers.contains_key("hx-request") {
        return Ok(no_store(render(StatusCode::OK, &DetailFragment { tr, d }, &HeaderMap::new())?));
    }
    let title = d.heading.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let page = DetailPage { layout, tr, shell, title, no_actions: Vec::new(), back_href: back, d };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn seen_one(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    let f = Form::parse(&body);
    begin!(auth, db, conn, req, Action::ViewSchedule);
    match seen::mark(&req, Channel::Web, id).await {
        Ok(()) => {}
        Err(Refusal::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Err(Refusal::NotReachable) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(other) => {
            return Err(auth.internal(format!("extra session seen refused: {}", refusal_kind(&other))));
        }
    }
    let to = back_to(&req.actor, &f.text("back"));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

async fn seen_all(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let f = Form::parse(&body);
    begin!(auth, db, conn, req, Action::ViewSchedule);
    match seen::mark_all(&req, Channel::Web).await {
        Ok(_) => {}
        Err(Refusal::NotReachable) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(other) => {
            return Err(auth.internal(format!("extra sessions seen-all refused: {}", refusal_kind(&other))));
        }
    }
    let to = back_to(&req.actor, &f.text("back"));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// A refusal's name for a log line: never its data (constitution, observability).
fn refusal_kind(r: &Refusal) -> &'static str {
    match r {
        Refusal::NotReachable => "not_reachable",
        Refusal::NotFound => "not_found",
        Refusal::NotEditable => "not_editable",
        Refusal::TypeInactive => "type_inactive",
        Refusal::TypesLimit => "types_limit",
        Refusal::Blocked(_) => "blocked",
        Refusal::Invalid(..) => "invalid",
        Refusal::Timetable(_) => "timetable",
        Refusal::Db(_) => "db",
    }
}

// ---------------------------------------------------------------------------------------------
// Add (003's sessions/new), check, edit, cancel

async fn check(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let f = Form::parse(&body);
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let tr = translator_for_actor(&req.actor);
    let action = format!("{}/check", list_base(&req.actor));
    let ignore = Uuid::parse_str(f.text("session_id").trim()).ok();
    let w = where_view(&req, tr, action, &typed_of(&f), ignore, &BTreeMap::new()).await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &WhereFragment { tr, w }, &HeaderMap::new())?))
}

/// `GET …/office/sessions/new` (003, extended by 039 T061).
pub(crate) async fn new_form(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let of = |name: &str| query.get(name).cloned().unwrap_or_default();
    let typed = xs::Form { group_id: of("group"), date: of("date"), start: of("start"), end: of("end"), teacher_id: of("teacher"), room_id: of("room"), ..xs::Form::default() };
    let page = form_page(&req, &auth, Mode::OfficeNew, &typed, BTreeMap::new(), None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// `POST …/office/sessions/new`: live («تأكيد التغيير», needs the right to publish) or a draft.
pub(crate) async fn create(auth: Auth, State(config): State<Config>, queue: Queue, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let f = Form::parse(&body);
    let typed = typed_of(&f);
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    if !typed.draft {
        allow(&auth, &req.actor, Action::PublishChanges)?;
    }
    let tr = translator_for_actor(&req.actor);
    let refused = match xs::parse(&typed) {
        Err(errors) => shown_fields(errors, tr),
        Ok(new) => match add::add(&req, Channel::Web, &new).await {
            Ok(added) => {
                let base = list_base(&req.actor);
                let to = match added {
                    add::Added::Live { .. } => format!("{base}?period=week&week={}&notice=extra-added-office", new.date),
                    add::Added::Draft { .. } => {
                        format!("{}/changes?notice=drafted", office_root(&req.actor))
                    }
                };
                let done = commit_for_announce(req, &auth).await?;
                drop(conn);
                announce_after(&db, &queue, done, (config.now_ms)()).await;
                return Ok(see_other(&to));
            }
            Err(r) => shown_refusal(r, Viewer::Office, tr, &auth)?,
        },
    };
    req.rollback().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let page = form_page(&req, &auth, Mode::OfficeNew, &typed, refused.errors, Some(refused.banner)).await?;
    Ok(no_store(render(refused.status, &page, &HeaderMap::new())?))
}

async fn edit_form(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let typed = typed_of_session(&req, &auth, id).await?;
    let problem = not_editable(&req, &auth, id, translator_for_actor(&req.actor)).await?;
    let page = form_page(&req, &auth, Mode::OfficeEdit(id), &typed, BTreeMap::new(), problem).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn save_edit(auth: Auth, State(config): State<Config>, queue: Queue, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    let f = Form::parse(&body);
    let typed = typed_of(&f);
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let tr = translator_for_actor(&req.actor);
    let refused = match xs::parse(&typed) {
        Err(errors) => shown_fields(errors, tr),
        Ok(new) => match edit::edit(&req, Channel::Web, id, &change_of(&new, true)).await {
            Ok(()) => {
                let to = format!("{}?period=week&week={}&notice=extra-updated", list_base(&req.actor), new.date);
                let done = commit_for_announce(req, &auth).await?;
                drop(conn);
                announce_after(&db, &queue, done, (config.now_ms)()).await;
                return Ok(see_other(&to));
            }
            Err(r) => shown_refusal(r, Viewer::Office, tr, &auth)?,
        },
    };
    req.rollback().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let page = form_page(&req, &auth, Mode::OfficeEdit(id), &typed, refused.errors, Some(refused.banner)).await?;
    Ok(no_store(render(refused.status, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// The session types (FR-005a)

struct TypeView {
    sheet: String,
    value: String,
    rename_action: String,
    error: String,
}

#[derive(Template)]
#[template(path = "extra_sessions/types.html")]
#[allow(dead_code)]
struct TypesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: String,
    list: DataView,
    rows: Vec<TypeView>,
    add_action: String,
    add_value: String,
    add_error: String,
}

fn types_base(actor: &db::context::Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/admin/settings/extra-session-types", actor.role.as_str()))
}

/// What a refused type write shows: the banner, or the message next to the label of `on` (`None`: the add form).
struct TypeRefused {
    status: StatusCode,
    problem: String,
    on: Option<Uuid>,
    error: String,
    typed: String,
}

const TYPES: ListDef<'static> = ListDef { views: &[], filters: &[], aliases: &[] };

/// The session types as one data view (046): those of the state or of the selection, with what their
/// rename sheets hold.
async fn type_list(auth: &Auth, req: &db::context::Request<'_>, state: &ListState, ids: Option<&[Uuid]>, refused: Option<&TypeRefused>) -> Result<(DataView, Vec<TypeView>), Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let base = types_base(actor);
    let mut all = types::list(&req.tx, true).await.map_err(|e| auth.internal(e))?;
    all.retain(|t| listing::chosen(ids, t.id));
    if state.sort == "name" {
        all.sort_by_key(|t| arabic::normalise(&xs::type_row_label(tr, t)));
        if state.desc {
            all.reverse();
        }
    }
    let mut list = listing::empty_list(tr, "extra-types", tr.t("extra-types-title"), base.clone(), state, tr.t("extra-types-empty"));
    let mut status = listing::column(tr, "status", "ui-col-status", 20);
    status.trail = true;
    list.columns = vec![listing::column(tr, "name", "extra-types-label", 40), status];
    let mut sheets = Vec::new();
    for t in all {
        let label = xs::type_row_label(tr, &t);
        let mine = refused.filter(|r| r.on == Some(t.id));
        let sheet = format!("rename-{}", t.id);
        let toggle = Button {
            label: tr.t(if t.active { "extra-types-hide" } else { "extra-types-show" }),
            icon: if t.active { "eye-off" } else { "eye" }.into(),
            post: format!("{base}/{}/{}", t.id, if t.active { "hide" } else { "show" }),
            ..Button::default()
        };
        let chip = if t.active { Cell::chip("present", tr.t("calendar-room-in-use")) } else { Cell::chip("neutral", tr.t("extra-types-hidden")) };
        list.rows.push(Row {
            id: t.id.to_string(),
            name: label.clone(),
            href: format!("#{sheet}"),
            cells: vec![Cell::plain(label.clone()), chip],
            actions: RowActions { button: None, items: vec![Button::link("pencil", tr.t("extra-types-rename"), format!("#{sheet}")), toggle] },
            testid: "extra-type".into(),
            data_state: if t.active { "active" } else { "hidden" }.into(),
            ..Row::default()
        });
        sheets.push(TypeView {
            sheet,
            value: mine.map_or(label, |r| r.typed.clone()),
            rename_action: format!("{base}/{}", t.id),
            error: mine.map(|r| r.error.clone()).unwrap_or_default(),
        });
    }
    list.total = list.rows.len() as i64;
    list.counted(&SchoolFormat::new(&actor.school, tr));
    Ok((list, sheets))
}

async fn types_print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    types_document(req, &auth, &services, &Form::parse(&body)).await
}

/// The session types on paper; the API's print calls it too.
pub(crate) async fn types_document(req: db::context::Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    crate::web::students::common::allow(auth, &req.actor, Action::ManageSessionChanges)?;
    let state = ListState::parse(TYPES, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, _) = type_list(auth, &req, &state, ids.as_deref(), None).await?;
    let fmt = SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "extra_session_types", "extra-types-title", Vec::new(), ids.is_some());
    listing::print(req, auth, services, form, table).await
}

async fn types_response(auth: &Auth, req: &db::context::Request<'_>, refused: Option<TypeRefused>, state: &ListState) -> Result<Response, Problem> {
    let actor = &req.actor;
    let title = translator_for_actor(actor).t("extra-types-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let base = types_base(actor);
    let r = refused.as_ref();
    let (list, rows) = type_list(auth, req, state, None, r).await?;
    let list = listing::paged(list, state, &SchoolFormat::new(&actor.school, tr));
    let adding = r.filter(|r| r.on.is_none());
    let page = TypesPage {
        layout,
        tr,
        shell,
        title,
        no_actions: vec![HeaderAction { href: "#new-type".into(), icon: "plus".into(), label: tr.t("extra-types-add") }],
        back_href: list_base(actor),
        problem: r.map(|r| r.problem.clone()).unwrap_or_default(),
        list,
        rows,
        add_action: base,
        add_value: adding.map(|r| r.typed.clone()).unwrap_or_default(),
        add_error: adding.map(|r| r.error.clone()).unwrap_or_default(),
    };
    let status = r.map_or(StatusCode::OK, |r| r.status);
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn types_page(auth: Auth, Extension(db): Extension<Db>, axum::extract::Query(query): axum::extract::Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let state = ListState::parse(TYPES, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    types_response(&auth, &req, None, &state).await
}

#[derive(Clone, Copy)]
enum TypeWrite {
    Add,
    Rename(Uuid),
    Active(Uuid, bool),
}

async fn type_write(auth: Auth, db: Db, write: TypeWrite, body: Bytes) -> Result<Response, Problem> {
    let f = Form::parse(&body);
    let typed = f.text("label");
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let tr = translator_for_actor(&req.actor);
    let on = match write {
        TypeWrite::Rename(id) | TypeWrite::Active(id, _) => Some(id),
        TypeWrite::Add => None,
    };
    let label = match write {
        TypeWrite::Active(..) => Ok(String::new()),
        _ => domain::extra_sessions::types::label(&typed),
    };
    let outcome = match (label, write) {
        (Err(key), _) => Err(TypeRefused { status: StatusCode::UNPROCESSABLE_ENTITY, problem: tr.t("problem-validation-failed"), on, error: tr.t(key), typed: typed.clone() }),
        (Ok(l), TypeWrite::Add) => types::add(&req, &l).await.map(|_| ()).map_err(|r| type_refused(r, tr, on, &typed)),
        (Ok(l), TypeWrite::Rename(id)) => types::rename(&req, id, &l).await.map(|_| ()).map_err(|r| type_refused(r, tr, on, &typed)),
        (Ok(_), TypeWrite::Active(id, active)) => types::set_active(&req, id, active).await.map(|_| ()).map_err(|r| type_refused(r, tr, None, "")),
    };
    match outcome {
        Ok(()) => {
            let to = types_base(&req.actor);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(refused) => match refused.status {
            StatusCode::FORBIDDEN => Err(auth.problem(ProblemCode::Forbidden)),
            StatusCode::NOT_FOUND => Err(auth.problem(ProblemCode::NotFound)),
            StatusCode::INTERNAL_SERVER_ERROR => Err(auth.internal(refused.problem)),
            _ => {
                req.rollback().await.map_err(|e| auth.internal(e))?;
                let req = auth.begin(&mut conn).await?;
                types_response(&auth, &req, Some(refused), &ListState::parse(TYPES, [])).await
            }
        },
    }
}

fn type_refused(r: Refusal, tr: Translator, on: Option<Uuid>, typed: &str) -> TypeRefused {
    let (status, problem) = match r {
        Refusal::TypesLimit => (StatusCode::CONFLICT, tr.t("extra-error-types-limit")),
        Refusal::NotReachable => (StatusCode::FORBIDDEN, String::new()),
        Refusal::NotFound => (StatusCode::NOT_FOUND, String::new()),
        Refusal::Invalid(_, key) => (StatusCode::UNPROCESSABLE_ENTITY, tr.t(key)),
        other => (StatusCode::INTERNAL_SERVER_ERROR, format!("extra session type write refused: {}", refusal_kind(&other))),
    };
    TypeRefused { status, error: if status == StatusCode::UNPROCESSABLE_ENTITY { problem.clone() } else { String::new() }, problem, on, typed: typed.to_string() }
}

async fn type_add(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    type_write(auth, db, TypeWrite::Add, body).await
}

async fn type_rename(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    type_write(auth, db, TypeWrite::Rename(id), body).await
}

async fn type_hide(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    type_write(auth, db, TypeWrite::Active(id, false), body).await
}

async fn type_show(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    type_write(auth, db, TypeWrite::Active(id, true), body).await
}
