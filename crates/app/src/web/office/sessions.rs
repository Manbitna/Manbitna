//! The sessions of a period and the dialogs that draft a one-off change (feature 003 US5 T100;
//! contracts/web-routes.md "One-off changes"; FR-014, FR-015).
//!
//! `GET …/office/sessions` lists a day or a week with the status chips, the filters and a "تعديل" link on each
//! session that can still change. `…/sessions/{id}/change` is the change dialog as a page (it works without
//! JavaScript): room, time, teacher, cancel or restore, with a required reason. `…/sessions/new` drafts an extra
//! one-off session. A change is only a **draft**: it touches no session until it is published from the
//! drafts-to-publish page (`changes.rs`). Every page here is the office's; a teacher, a student and a guardian
//! get the 403 page.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::timetable::reads::{Filter, SessionView};
use domain::Action;
use domain::calendar::{exclusive_end, inclusive_end, parse_date};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::calendar::Refused;
use crate::changes::{self, ChangeForm};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::schedule::{self, Day, Row};
use crate::school_host::school_path;
use crate::timetable::Failed;
use crate::ui::{HeaderAction, Tab};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::office::staff::FormView;
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{no_store, render, see_other};

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, $action)?;
    };
}
pub(crate) use begin;

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{o}/sessions"), get(list))
        .route(&format!("{o}/sessions/week"), get(week))
        .route(
            &format!("{o}/sessions/new"),
            get(new_form).post(create_extra),
        )
        .route(&format!("{o}/sessions/{{id}}"), get(detail))
        .route(&format!("{o}/sessions/{{id}}/change"), get(change_form))
        .route(
            &format!("{o}/sessions/{{id}}/changes"),
            axum::routing::post(draft_change),
        )
        .route(
            &format!("{o}/sessions/{{id}}/apply"),
            axum::routing::post(apply),
        )
}

#[derive(Template)]
#[template(path = "office/sessions_week.html")]
#[allow(dead_code)]
struct SessionsWeekPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    ops_tabs: Vec<Tab>,
    grid: crate::ui::WeekGrid,
}

async fn week(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("sessions-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::timetable::today(&req)
        .await
        .map_err(|e| auth.internal(e))?;
    let root = office_root(actor);
    let base = format!("{root}/sessions/week");
    let w = crate::web::teacher::schedule::window(
        actor,
        tr,
        today,
        query.get("week").map(String::as_str),
        &base,
    );
    let views = db::timetable::reads::office_sessions(&req.tx, w.from, w.to, &Filter::default())
        .await
        .map_err(|e| auth.internal(e))?;
    let calendar = db::timetable::reads::week_calendar(
        &req,
        db::timetable::reads::CalendarViewer::Office,
        w.from,
        w.to,
        None,
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let grid = schedule::week_grid_with_holidays(
        &views,
        &calendar,
        w.from,
        today,
        query.get("day").map(String::as_str),
        &base,
        tr,
        &fmt,
        |v| {
            crate::page::with_return(
                &school_path(
                    &actor.school.slug,
                    format_args!("/{}/sessions/{}/register", actor.role.as_str(), v.id),
                ),
                &format!("{base}?week={}", w.from),
            )
            .into()
        },
        true,
    );
    let page = SessionsWeekPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!("{root}/sessions"),
        ops_tabs: super::daily_ops_tabs(actor, tr, "sessions"),
        grid,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

#[derive(Template)]
#[template(path = "office/session_detail.html")]
#[allow(dead_code)]
struct SessionDetailPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    date: String,
    row: Row,
    group_href: String,
    teacher_href: String,
    room_href: String,
}

async fn detail(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let id = id_of(&params, "id", &auth)?;
    let view = db::timetable::reads::office_session(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("wg-session-details");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let root = office_root(actor);
    let date = fmt.date(view.date);
    let group_href = format!(
        "{root}/groups/{}/timetable?week={}",
        view.group_id, view.date
    );
    let teacher_href = view.teacher_id.map_or_else(String::new, |id| {
        format!("{root}/staff/{id}/timetable?week={}", view.date)
    });
    let room_href = view.room_id.map_or_else(String::new, |id| {
        format!("{root}/rooms/{id}?week={}", view.date)
    });
    let row = schedule::row(&view, tr, &fmt, &format!("{root}/sessions/{id}/change"));
    let page = SessionDetailPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!("{root}/sessions/week?week={}", view.date),
        date,
        row,
        group_href,
        teacher_href,
        room_href,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Helpers shared with the other office pages of this story

pub(crate) fn office_root(actor: &Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/office", actor.role.as_str()),
    )
}

pub(crate) fn id_of(
    params: &HashMap<String, String>,
    key: &str,
    auth: &Auth,
) -> Result<Uuid, Problem> {
    params
        .get(key)
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// A refusal as the status, the messages next to fields and a banner.
pub(crate) struct Shown {
    pub status: StatusCode,
    pub errors: BTreeMap<String, String>,
    pub banner: String,
}

pub(crate) fn shown(failed: Failed, tr: Translator, auth: &Auth) -> Result<Shown, Problem> {
    let mut s = Shown {
        status: StatusCode::UNPROCESSABLE_ENTITY,
        errors: BTreeMap::new(),
        banner: String::new(),
    };
    match failed {
        Failed::Refused(Refused::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Failed::Refused(Refused::Internal(cause)) => return Err(auth.internal(cause)),
        Failed::Refused(Refused::Invalid(errors)) => {
            s.banner = tr.t("problem-validation-failed");
            s.errors = errors
                .iter()
                .map(|(f, k)| ((*f).to_string(), tr.t(k)))
                .collect();
        }
        Failed::Refused(Refused::Code { code, field }) => {
            s.status = code.status();
            s.banner = tr.t(code.title_key());
            if let Some(field) = field {
                s.errors.insert(field.to_string(), tr.t(code.title_key()));
            }
        }
        Failed::Clash(_) => {
            s.status = ProblemCode::SlotClash.status();
            s.banner = tr.t(ProblemCode::SlotClash.title_key());
        }
        Failed::Blocked(_) | Failed::Orphans(_) => {
            s.status = ProblemCode::PublicationBlocked.status();
            s.banner = tr.t(ProblemCode::PublicationBlocked.title_key());
        }
    }
    Ok(s)
}

/// A blank first option, then one per value.
fn with_blank(label: String, rest: Vec<Choice>) -> Vec<Choice> {
    let mut all = vec![Choice::new("", label)];
    all.extend(rest);
    all
}

struct Choices {
    groups: Vec<Choice>,
    teachers: Vec<Choice>,
    rooms: Vec<Choice>,
}

async fn load_choices(
    req: &Request<'_>,
    today: NaiveDate,
    on: NaiveDate,
    blank: [String; 3],
) -> db::Result<Choices> {
    let groups = db::groups::list(
        &req.tx,
        &db::groups::GroupQuery {
            limit: 300,
            ..Default::default()
        },
        today,
    )
    .await?;
    let teachers = db::staff::directory::list(
        &req.tx,
        &db::staff::Query {
            q: None,
            kind: None,
            directory: None,
            active_on: Some(on.max(today)),
            limit: 300,
            offset: 0,
        },
        today,
    )
    .await?;
    let rooms = db::calendar::rooms::list(&req.tx, None, false).await?;
    let [bg, bt, br] = blank;
    Ok(Choices {
        groups: with_blank(
            bg,
            groups
                .iter()
                .filter(|g| !g.archived)
                .map(|g| {
                    Choice::new(
                        g.id.to_string(),
                        format!("{} · {}", g.label, g.period_label()),
                    )
                })
                .collect(),
        ),
        teachers: with_blank(
            bt,
            teachers
                .iter()
                .map(|t| Choice::new(t.id.to_string(), t.name()))
                .collect(),
        ),
        rooms: with_blank(
            br,
            rooms
                .iter()
                .map(|r| Choice::new(r.id.to_string(), r.name.clone()))
                .collect(),
        ),
    })
}

// ---------------------------------------------------------------------------------------------
// The list

#[derive(Template)]
#[template(path = "office/sessions.html")]
#[allow(dead_code)]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    ops_tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    changes_href: String,
    drafts_count: i64,
    drafts_count_text: String,
    drafts_count_label: String,
    new_href: String,
    action: String,
    date_cfg: DateCfg,
    from_value: String,
    to_value: String,
    groups: Vec<Choice>,
    group_value: String,
    teachers: Vec<Choice>,
    teacher_value: String,
    rooms: Vec<Choice>,
    room_value: String,
    statuses: Vec<Choice>,
    status_value: String,
    days: Vec<Day>,
    /// What was typed in the live search (FR-005), and the address that resets everything to today.
    q: String,
    reset_href: String,
    /// Open the room and status filters when one is set.
    more_open: bool,
    result_count: String,
}

fn uuid_param(query: &HashMap<String, String>, key: &str) -> Option<Uuid> {
    query.get(key).and_then(|v| Uuid::parse_str(v.trim()).ok())
}

/// Whether `needle` is in `haystack`, ignoring what Arabic spelling varies (hamza, ta marbuta, diacritics,
/// digit forms) and case (FR-005); both sides go through `arabic::normalise`.
fn matches_text(haystack: &str, needle: &str) -> bool {
    arabic::normalise(haystack)
        .to_lowercase()
        .contains(&arabic::normalise(needle).to_lowercase())
}

async fn list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("sessions-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let today = db::timetable::today(&req).await.map_err(internal)?;
    let from = query
        .get("from")
        .and_then(|d| parse_date(d).ok())
        .unwrap_or(today);
    // The form asks for the last covered day; the window is half-open and at most 31 days.
    let to = query
        .get("from_to")
        .and_then(|d| parse_date(d).ok())
        .map(exclusive_end)
        .filter(|to| *to > from)
        // Today only until the office asks for more (FR-005).
        .unwrap_or(from + chrono::Duration::days(1))
        .min(from + chrono::Duration::days(31));
    let filter = Filter {
        group_id: uuid_param(&query, "group"),
        teacher_id: uuid_param(&query, "teacher"),
        room_id: uuid_param(&query, "room"),
        status: query
            .get("status")
            .filter(|s| ["scheduled", "changed", "cancelled", "taught"].contains(&s.as_str()))
            .cloned(),
    };
    let mut views = db::timetable::reads::office_sessions(&req.tx, from, to, &filter)
        .await
        .map_err(internal)?;
    // The group or the teacher, as the office types it (FR-005): Arabic spelling variants match.
    let q = query
        .get("q")
        .map(|q| q.trim().to_string())
        .unwrap_or_default();
    if !q.is_empty() {
        views.retain(|v| {
            matches_text(&v.group_label, &q)
                || v.teacher_name
                    .as_deref()
                    .is_some_and(|t| matches_text(t, &q))
        });
    }
    let root = office_root(actor);
    let role_root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let now = crate::web::attendance_ui::now_utc(&config);
    let registers = schedule::RegisterIndex::new(
        &db::registers::day_states(&req.tx, from, to, now)
            .await
            .map_err(internal)?,
    );
    // This page's own address with its query: the return of every row, and what a reload restores.
    let mut here = format!(
        "{role_root}/office/sessions?from={from}&from_to={}",
        inclusive_end(to)
    );
    for (key, value) in [
        ("q", q.clone()),
        (
            "group",
            filter.group_id.map(|g| g.to_string()).unwrap_or_default(),
        ),
        (
            "teacher",
            filter.teacher_id.map(|g| g.to_string()).unwrap_or_default(),
        ),
        (
            "room",
            filter.room_id.map(|g| g.to_string()).unwrap_or_default(),
        ),
        ("status", filter.status.clone().unwrap_or_default()),
    ] {
        if !value.is_empty() {
            here.push_str(&format!("&{key}={}", crate::forms::url_encode(&value)));
        }
    }
    let mut days = schedule::days(&views, from, to, today, tr, &fmt, |_: &SessionView| {
        String::new()
    });
    let by_id: HashMap<String, &SessionView> =
        views.iter().map(|v| (v.id.to_string(), v)).collect();
    let now_local = fmt.local(now);
    for day in &mut days {
        day.rows = day
            .rows
            .iter()
            .filter_map(|r| by_id.get(&r.id))
            .map(|v| {
                schedule::office_row(v, tr, &fmt, &role_root, &here, registers.of(v), now_local)
            })
            .collect();
    }
    let session_count = views.iter().filter(|v| !v.is_holiday()).count() as i64;
    let choices = load_choices(
        &req,
        today,
        from,
        [
            tr.t("sessions-all-groups"),
            tr.t("sessions-all-teachers"),
            tr.t("sessions-all-rooms"),
        ],
    )
    .await
    .map_err(internal)?;
    let (changes_n, exceptions_n) = db::changes::drafts::draft_counts(&req.tx)
        .await
        .map_err(internal)?;
    let drafts = changes_n + exceptions_n;
    let statuses = with_blank(
        tr.t("sessions-all-statuses"),
        ["scheduled", "changed", "cancelled", "taught"]
            .iter()
            .map(|s| Choice::new(*s, tr.t(&format!("session-status-{s}"))))
            .collect(),
    );
    let page = ListPage {
        layout,
        tr,
        shell,
        title: tr.t("nav-sessions-search"),
        no_actions: vec![HeaderAction {
            icon: "plus".into(),
            label: tr.t("changes-new-session"),
            href: format!("{root}/sessions/new"),
        }],
        back_href: String::new(),
        ops_tabs: super::daily_ops_tabs(actor, tr, "sessions"),
        notice: query.get("notice").and_then(|n| notice_text(tr, n)),
        problem: None,
        changes_href: format!("{root}/changes"),
        drafts_count: drafts,
        drafts_count_text: fmt.digits(&drafts.to_string()),
        drafts_count_label: tr.t("changes-drafts-count-label"),
        new_href: format!("{root}/sessions/new"),
        action: format!("{root}/sessions"),
        date_cfg: date_cfg(actor, tr),
        from_value: from.to_string(),
        to_value: inclusive_end(to).to_string(),
        groups: choices.groups,
        group_value: filter.group_id.map(|g| g.to_string()).unwrap_or_default(),
        teachers: choices.teachers,
        teacher_value: filter.teacher_id.map(|g| g.to_string()).unwrap_or_default(),
        rooms: choices.rooms,
        room_value: filter.room_id.map(|g| g.to_string()).unwrap_or_default(),
        statuses,
        status_value: filter.status.clone().unwrap_or_default(),
        days,
        more_open: filter.room_id.is_some() || filter.status.is_some(),
        q,
        reset_href: format!("{root}/sessions"),
        result_count: tr.t_args(
            "sessions-result-count",
            &i18n::Args::new().str("count", fmt.digits(&session_count.to_string())),
        ),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

fn notice_text(tr: Translator, key: &str) -> Option<String> {
    match key {
        "drafted" => Some(tr.t("changes-notice-drafted")),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// The change dialog

#[derive(Template)]
#[template(path = "office/session_change_dialog.html")]
#[allow(dead_code)]
struct DialogPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    session: Option<Row>,
    session_label: String,
    no_kinds: bool,
    adding: bool,
    form_title: String,
    form: FormView,
    date_cfg: DateCfg,
    kinds: Vec<Choice>,
    groups: Vec<Choice>,
    teachers: Vec<Choice>,
    rooms: Vec<Choice>,
    /// What the page showed when it opened: a write against another state is refused (FR-009).
    seen: String,
    can_apply: bool,
    /// Where "save as a draft" posts, to be published with other changes in one go.
    draft_action: String,
}

/// The kinds a session can be given now: the three field changes only while it has not started, a cancel
/// while it is editable (even after its date), a restore for a cancel by the office.
fn kinds_for(state: &db::sessions::SessionState, tr: Translator) -> Vec<Choice> {
    let pick = |k: &str| Choice::new(k, tr.t(&format!("changes-kind-{k}")));
    if state.editable() {
        if state.not_started {
            vec![pick("room"), pick("time"), pick("teacher"), pick("cancel")]
        } else {
            vec![pick("cancel")]
        }
    } else if state.status == "cancelled"
        && state.cancel_reason.as_deref() == Some("office")
        && !state.locked
        && !state.taught
        && state.not_started
    {
        vec![pick("restore")]
    } else {
        Vec::new()
    }
}

#[allow(clippy::too_many_arguments)]
async fn build_dialog(
    req: &Request<'_>,
    auth: &Auth,
    session_id: Option<Uuid>,
    typed: Option<(&Form, BTreeMap<String, String>)>,
    problem: Option<String>,
) -> Result<DialogPage, Problem> {
    let actor = &req.actor;
    let tr0 = crate::page::translator_for_actor(actor);
    let adding = session_id.is_none();
    let title = tr0.t(if adding {
        "changes-new-title"
    } else {
        "changes-change-title"
    });
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let today = db::timetable::today(req).await.map_err(internal)?;
    let root = office_root(actor);
    let (view, state) = match session_id {
        Some(id) => {
            let view = db::timetable::reads::office_session(&req.tx, id)
                .await
                .map_err(internal)?
                .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            let state = db::sessions::state(&req.tx, id, false)
                .await
                .map_err(internal)?
                .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            (Some(view), Some(state))
        }
        None => (None, None),
    };
    let on = view.as_ref().map_or(today, |v| v.date);
    let choices = load_choices(
        req,
        today,
        on,
        [
            tr.t("changes-choose-group"),
            tr.t("changes-no-teacher"),
            tr.t("changes-no-room"),
        ],
    )
    .await
    .map_err(internal)?;
    let kinds = state.as_ref().map(|s| kinds_for(s, tr)).unwrap_or_default();
    let defaults: Vec<(&str, String)> = vec![
        (
            "kind",
            kinds
                .first()
                .map(|k| k.value.clone())
                .unwrap_or_else(|| "add".into()),
        ),
        (
            "room_id",
            view.as_ref()
                .and_then(|v| v.room_id)
                .map(|r| r.to_string())
                .unwrap_or_default(),
        ),
        (
            "start_time",
            view.as_ref()
                .map(|v| domain::timetable::format_time(v.start))
                .unwrap_or_default(),
        ),
        (
            "end_time",
            view.as_ref()
                .map(|v| domain::timetable::format_time(v.end))
                .unwrap_or_default(),
        ),
        (
            "teacher_id",
            view.as_ref()
                .and_then(|v| v.teacher_id)
                .map(|r| r.to_string())
                .unwrap_or_default(),
        ),
        ("group_id", String::new()),
        ("session_date", String::new()),
        ("reason", String::new()),
    ];
    let can_apply = session_id.is_some() && crate::page::may(actor, Action::PublishChanges);
    let action = match session_id {
        Some(id) if can_apply => format!("{root}/sessions/{id}/apply"),
        Some(id) => format!("{root}/sessions/{id}/changes"),
        None => format!("{root}/sessions/new"),
    };
    let mut form = FormView::new("", action, &defaults);
    if let Some((typed_form, errors)) = typed {
        form = FormView::new(
            "",
            form.action.clone(),
            &defaults
                .iter()
                .map(|(k, _)| (*k, typed_form.text(k)))
                .collect::<Vec<_>>(),
        );
        form.errors = errors;
    }
    let row = view.as_ref().map(|v| schedule::row(v, tr, &fmt, ""));
    Ok(DialogPage {
        layout,
        tr,
        shell,
        title: title.clone(),
        no_actions: Vec::new(),
        back_href: session_id.map_or_else(
            || format!("{root}/sessions"),
            |id| {
                school_path(
                    &actor.school.slug,
                    format_args!("/{}/sessions/{id}/register", actor.role.as_str()),
                )
            },
        ),
        problem,
        draft_action: session_id
            .map(|id| format!("{root}/sessions/{id}/changes"))
            .unwrap_or_default(),
        seen: view.as_ref().map(seen_of).unwrap_or_default(),
        can_apply,
        session_label: view
            .as_ref()
            .map(|v| format!("{} · {}", fmt.date(v.date), v.group_label))
            .unwrap_or_default(),
        session: row,
        no_kinds: !adding && kinds.is_empty(),
        adding,
        form_title: tr.t(if adding {
            "changes-new-title"
        } else {
            "changes-form-title"
        }),
        form,
        date_cfg: date_cfg(actor, tr),
        kinds,
        groups: choices.groups,
        teachers: choices.teachers,
        rooms: choices.rooms,
    })
}

/// The state of a session as the dialog saw it: another change or a cancellation in between makes the page stale.
fn seen_of(v: &SessionView) -> String {
    format!(
        "{}|{:?}|{:?}|{}|{}",
        v.status, v.room_id, v.teacher_id, v.start, v.end
    )
}

/// Drafts and publishes one change in one transaction (FR-009): the clash, availability and authority checks of
/// the publication run now, and a refusal keeps nothing. A page opened before another change is refused.
async fn apply(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<crate::jobs::TimetableQueue>,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = id_of(&params, "id", &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSessionChanges)?;
    allow(&auth, &req.actor, Action::PublishChanges)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let now = (config.now_ms)();
    let done_to = crate::web::teacher::attendance::registers::register_path(
        &auth,
        &req.actor,
        session_id,
        "?notice=session-changed-notice",
    );
    let view = db::timetable::reads::office_session(&req.tx, session_id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let refused = if seen_of(&view) != form.text("seen") {
        drop(req);
        Some((StatusCode::CONFLICT, BTreeMap::new(), tr.t("session-stale")))
    } else {
        let id = uuid_v7(now);
        let input = change_form_of(&form, &form.text("kind"), session_id.to_string());
        match changes::draft(&req, id, &input).await {
            Err(failed) => {
                drop(req);
                let s = shown(failed, tr, &auth)?;
                Some((s.status, s.errors, s.banner))
            }
            Ok(_) => {
                let set = changes::SetForm {
                    session_change_ids: vec![id.to_string()],
                    calendar_exception_ids: Vec::new(),
                };
                match changes::publish(req, queue.as_ref(), uuid_v7(now + 1), &set).await {
                    Ok(_) => return Ok(see_other(&done_to)),
                    Err(failed) => {
                        let s = shown(failed, tr, &auth)?;
                        let req = auth.begin(&mut conn).await?;
                        let page = build_dialog(
                            &req,
                            &auth,
                            Some(session_id),
                            Some((&form, s.errors)),
                            Some(s.banner),
                        )
                        .await?;
                        return Ok(no_store(render(s.status, &page, &HeaderMap::new())?));
                    }
                }
            }
        }
    };
    let (status, errors, banner) = refused.expect("only a refusal reaches here");
    let req = auth.begin(&mut conn).await?;
    let page = build_dialog(
        &req,
        &auth,
        Some(session_id),
        Some((&form, errors)),
        Some(banner),
    )
    .await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn change_form(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let page = build_dialog(&req, &auth, Some(id), None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn new_form(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let page = build_dialog(&req, &auth, None, None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

fn change_form_of(form: &Form, kind: &str, session_id: String) -> ChangeForm {
    ChangeForm {
        kind: kind.to_string(),
        session_id,
        reason: form.text("reason"),
        room_id: form.get("room_id").map(|v| v.trim().to_string()),
        start_time: form.text("start_time"),
        end_time: form.text("end_time"),
        teacher_id: form.get("teacher_id").map(|v| v.trim().to_string()),
        group_id: form.text("group_id"),
        session_date: form.text("session_date"),
    }
}

/// Drafts the change in its own request; a refusal comes back on the dialog with the messages next to the fields.
async fn submit(
    auth: Auth,
    db: Db,
    session_id: Option<Uuid>,
    id: Uuid,
    input: ChangeForm,
    form: Form,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageSessionChanges)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let root = office_root(&req.actor);
    match changes::draft(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{root}/changes?notice=drafted")))
        }
        Err(failed) => {
            drop(req);
            let s = shown(failed, tr, &auth)?;
            let req = auth.begin(&mut conn).await?;
            let page = build_dialog(
                &req,
                &auth,
                session_id,
                Some((&form, s.errors)),
                Some(s.banner),
            )
            .await?;
            Ok(no_store(render(s.status, &page, &HeaderMap::new())?))
        }
    }
}

async fn draft_change(
    auth: Auth,
    axum::extract::State(config): axum::extract::State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = id_of(&params, "id", &auth)?;
    let form = Form::parse(&body);
    let input = change_form_of(&form, &form.text("kind"), session_id.to_string());
    submit(
        auth,
        db,
        Some(session_id),
        uuid_v7((config.now_ms)()),
        input,
        form,
    )
    .await
}

async fn create_extra(
    auth: Auth,
    axum::extract::State(config): axum::extract::State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let input = change_form_of(&form, "add", String::new());
    submit(auth, db, None, uuid_v7((config.now_ms)()), input, form).await
}
