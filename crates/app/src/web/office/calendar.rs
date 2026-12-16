//! The calendar and structure of the school, web (feature 003 US1, T029; contracts/web-routes.md
//! "Calendar and structure"; FR-001 to FR-003).
//!
//! `GET …/office/calendar` shows four tabs: academic years with their terms, holidays and closures
//! (drafts marked مسودة), programmes with their teaching days, and rooms. Every form posts to its
//! own route and answers with a redirect back to the tab and a notice, or, when it is refused, the
//! page again with the message next to the field. Forms work without JavaScript.
//!
//! The office (director, administrator) manages; a teacher reads. A holiday or closure is only
//! drafted, changed and discarded here: publishing it, and withdrawing a published one, are the
//! one-off changes story's (US5). The same rules run for the Android app through
//! `crate::api::calendar`; both call `crate::calendar`.
//!
//! Several forms of one kind share a page, so each form's fields carry the form's key as a prefix
//! (`year-new_label`, `term-<id>_starts_on`) and the handler reads them back with `Form::scoped`.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::calendar::{CalendarException, Programme, Room};
use db::context::{Actor, Request};
use domain::Action;
use domain::calendar::{exclusive_end, inclusive_end, week_order};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::{Auth, Target};
use crate::calendar::{self, ExceptionForm, ProgrammeForm, RangeInput, Refused, RoomForm};
use crate::forms::Form;
use crate::http::{Db, Lease, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let office = "/s/{slug}/{role}/office";
    let cal = format!("{office}/calendar");
    Router::new()
        .route(&cal, get(show))
        .route(&format!("{cal}/years"), post(create_year))
        .route(&format!("{cal}/years/{{id}}"), post(update_year))
        .route(&format!("{cal}/years/{{id}}/terms"), post(create_term))
        .route(
            &format!("{cal}/years/{{id}}/terms/{{term_id}}"),
            post(update_term),
        )
        .route(&format!("{cal}/exceptions"), post(draft_exception))
        .route(&format!("{cal}/exceptions/{{id}}"), post(update_exception))
        .route(
            &format!("{cal}/exceptions/{{id}}/discard"),
            post(discard_exception),
        )
        .route(
            &format!("{cal}/exceptions/{{id}}/withdraw"),
            post(withdraw_exception),
        )
        .route(&format!("{office}/programmes"), post(create_programme))
        .route(
            &format!("{office}/programmes/{{id}}"),
            post(update_programme),
        )
        .route(&format!("{office}/rooms"), post(create_room))
        .route(
            &format!("{office}/rooms/{{id}}"),
            get(crate::web::subject_week::room_week).post(update_room),
        )
        .route(
            &format!("{office}/rooms/{{id}}/archive"),
            post(archive_room),
        )
}

// ---------------------------------------------------------------------------------------------
// Views

/// One form of the page: where it posts, the values it shows and the messages next to its fields.
/// Its fields are named `{prefix}_{field}`.
#[derive(Clone, Debug, Default)]
pub struct FormState {
    pub prefix: String,
    pub action: String,
    values: BTreeMap<String, String>,
    errors: BTreeMap<String, String>,
    /// A form that was refused is shown open.
    pub open: bool,
}

impl FormState {
    fn new(prefix: impl Into<String>, action: String, defaults: &[(&str, String)]) -> FormState {
        FormState {
            prefix: prefix.into(),
            action,
            values: defaults
                .iter()
                .map(|(k, v)| ((*k).to_string(), v.clone()))
                .collect(),
            ..FormState::default()
        }
    }

    /// The name (and id) of the field `field` of this form.
    pub fn name(&self, field: &str) -> String {
        format!("{}_{field}", self.prefix)
    }

    /// The value shown in `field`.
    pub fn v(&self, field: &str) -> String {
        self.values.get(field).cloned().unwrap_or_default()
    }

    /// The message next to `field`, or empty.
    pub fn e(&self, field: &str) -> String {
        self.errors.get(field).cloned().unwrap_or_default()
    }

    /// Whether `value` is one of the comma-separated values of `field` (a group of checkboxes).
    pub fn has(&self, field: &str, value: &str) -> bool {
        self.values
            .get(field)
            .is_some_and(|v| v.split(',').any(|x| x == value))
    }

    /// Whether `field` holds a value that is not empty (a single checkbox).
    pub fn on(&self, field: &str) -> bool {
        self.values.get(field).is_some_and(|v| !v.is_empty())
    }

    /// What the person typed over the saved values, when this is the form that was refused.
    fn overlay(mut self, view: &View) -> FormState {
        if view.target != self.prefix {
            return self;
        }
        let Some(form) = &view.form else { return self };
        let keys: Vec<String> = self.values.keys().cloned().collect();
        for key in keys {
            let value = match key.as_str() {
                "days" => form.all("days").join(","),
                "enabled" => {
                    if form.get("enabled").is_some() {
                        "1".to_string()
                    } else {
                        String::new()
                    }
                }
                _ => form.text(&key),
            };
            self.values.insert(key, value);
        }
        self.errors = view.errors.clone();
        self.open = true;
        self
    }
}

pub struct TermView {
    pub label: String,
    pub range: String,
    pub start: String,
    pub end: String,
    pub state: &'static str,
    pub state_label: String,
    pub edit: FormState,
}

pub struct YearView {
    pub label: String,
    pub range: String,
    pub state_label: String,
    pub current: bool,
    pub term_sheet: String,
    pub edit: FormState,
    pub terms: Vec<TermView>,
    pub add_term: FormState,
}

pub struct ExceptionView {
    /// A published exception can be withdrawn with a reason (US5).
    pub withdrawable: bool,
    pub withdraw_id: String,
    pub withdraw_action: String,
    pub kind: String,
    pub label: String,
    pub range: String,
    pub start: String,
    pub end: String,
    pub programme: String,
    pub draft: bool,
    pub status_label: String,
    pub edit: Option<FormState>,
    pub discard_id: String,
    pub discard_action: String,
}

pub struct ProgrammeView {
    pub name: String,
    /// The days it teaches, from the school's first teaching day.
    pub days: String,
    pub default_days: bool,
    pub enabled: bool,
    pub edit: FormState,
}

pub struct RoomView {
    pub name: String,
    /// The room's week (feature 019), empty when the viewer may not open it.
    pub href: String,
    pub campus: String,
    pub archived: bool,
    pub edit: Option<FormState>,
    pub archive_action: String,
}

/// A day of the programme form's checkboxes.
pub struct DayOption {
    pub value: String,
    pub label: String,
}

#[derive(Template)]
#[template(path = "office/calendar.html")]
#[allow(dead_code)]
struct CalendarPage {
    sheet_close_href: String,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    tab: &'static str,
    manage: bool,
    date_cfg: DateCfg,
    years: Vec<YearView>,
    new_year: FormState,
    exceptions: Vec<ExceptionView>,
    new_exception: FormState,
    kinds: Vec<Choice>,
    programme_choices: Vec<Choice>,
    programmes: Vec<ProgrammeView>,
    new_programme: FormState,
    day_options: Vec<DayOption>,
    rooms: Vec<RoomView>,
    new_room: FormState,
    campus_choices: Vec<Choice>,
    has_campuses: bool,
}

/// What a request brings to the page besides the saved rows.
#[derive(Default)]
struct View {
    tab: &'static str,
    notice: Option<&'static str>,
    problem: Option<String>,
    /// The key of the form that was refused, and what it held.
    target: String,
    form: Option<Form>,
    errors: BTreeMap<String, String>,
}

const TABS: [(&str, &str); 4] = [
    ("years", "calendar-tab-years"),
    ("exceptions", "calendar-tab-exceptions"),
    ("programmes", "calendar-tab-programmes"),
    ("rooms", "calendar-tab-rooms"),
];

fn tab_of(value: Option<&str>) -> &'static str {
    TABS.iter()
        .map(|(id, _)| *id)
        .find(|id| Some(*id) == value)
        .unwrap_or("years")
}

fn notice_key(value: &str) -> Option<&'static str> {
    [
        "year-added",
        "year-saved",
        "term-added",
        "term-saved",
        "exception-drafted",
        "exception-saved",
        "exception-discarded",
        "programme-added",
        "programme-saved",
        "room-added",
        "room-saved",
        "room-archived",
    ]
    .into_iter()
    .find(|k| *k == value)
}

fn office(actor: &Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/office", actor.role.as_str()),
    )
}

fn range_text(
    tr: Translator,
    fmt: &SchoolFormat,
    from: chrono::NaiveDate,
    ends_on: chrono::NaiveDate,
) -> String {
    tr.t_args(
        "calendar-range",
        &Args::new()
            .str("from", fmt.date(from))
            .str("to", fmt.date(inclusive_end(ends_on))),
    )
}

/// The weekdays of the school from its first teaching day, every one of them (the checkboxes).
fn week_days(actor: &Actor) -> Vec<i16> {
    week_order(&actor.school.weekend_days, &[1, 2, 3, 4, 5, 6, 7])
}

#[allow(clippy::too_many_lines)]
async fn build(req: &Request<'_>, auth: &Auth, view: &View) -> Result<CalendarPage, Problem> {
    let actor = &req.actor;
    let internal = |e: db::Error| auth.internal(e);
    let tr_title = crate::page::translator_for_actor(actor).t("calendar-title");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let manage = may(actor, Action::ManageCalendar);
    let b = office(actor);
    let cal = format!("{b}/calendar");

    let tabs = TABS
        .iter()
        .map(|(id, key)| Tab {
            label: tr.t(key),
            href: format!("{cal}?tab={id}"),
            selected: *id == view.tab,
            badge: String::new(),
        })
        .collect();

    let tx = &req.tx;
    let programmes = db::calendar::programmes::list(tx, true)
        .await
        .map_err(internal)?;
    let programme_name = |id: Option<Uuid>| match id {
        None => tr.t("calendar-all-programmes"),
        Some(id) => programmes
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_default(),
    };

    let today = db::calendar::today(req).await.map_err(internal)?;
    let state_of = |from: chrono::NaiveDate, to: chrono::NaiveDate| {
        if today < from {
            "upcoming"
        } else if today >= to {
            "past"
        } else {
            "current"
        }
    };
    // Years and their terms.
    let mut years_view = Vec::new();
    if view.tab == "years" {
        let years = db::calendar::years::list(tx).await.map_err(internal)?;
        let terms = db::calendar::terms::list(tx).await.map_err(internal)?;
        for y in &years {
            let own: Vec<_> = terms
                .iter()
                .filter(|t| t.academic_year_id == y.id)
                .collect();
            let key = format!("year-{}", y.id);
            let edit = FormState::new(
                &key,
                format!("{cal}/years/{}", y.id),
                &[
                    ("label", y.label.clone()),
                    ("starts_on", y.starts_on.to_string()),
                    ("ends_on", inclusive_end(y.ends_on).to_string()),
                ],
            )
            .overlay(view);
            let add_key = format!("term-new-{}", y.id);
            let add_term = FormState::new(
                &add_key,
                format!("{cal}/years/{}/terms", y.id),
                &[
                    ("label", String::new()),
                    ("starts_on", String::new()),
                    ("ends_on", String::new()),
                ],
            )
            .overlay(view);
            years_view.push(YearView {
                label: y.label.clone(),
                range: range_text(tr, &fmt, y.starts_on, y.ends_on),
                state_label: tr.t(&format!(
                    "calendar-state-{}",
                    state_of(y.starts_on, y.ends_on)
                )),
                current: state_of(y.starts_on, y.ends_on) == "current",
                term_sheet: format!("new-term-{}", years_view.len()),
                edit,
                terms: own
                    .iter()
                    .map(|t| TermView {
                        label: t.label.clone(),
                        range: range_text(tr, &fmt, t.starts_on, t.ends_on),
                        start: fmt.date(t.starts_on),
                        end: fmt.date(inclusive_end(t.ends_on)),
                        state: state_of(t.starts_on, t.ends_on),
                        state_label: tr.t(&format!(
                            "calendar-state-{}",
                            state_of(t.starts_on, t.ends_on)
                        )),
                        edit: FormState::new(
                            format!("term-{}", t.id),
                            format!("{cal}/years/{}/terms/{}", y.id, t.id),
                            &[
                                ("label", t.label.clone()),
                                ("starts_on", t.starts_on.to_string()),
                                ("ends_on", inclusive_end(t.ends_on).to_string()),
                            ],
                        )
                        .overlay(view),
                    })
                    .collect(),
                add_term,
            });
        }
    }
    let new_year = FormState::new(
        "year-new",
        format!("{cal}/years"),
        &[
            ("label", String::new()),
            ("starts_on", String::new()),
            ("ends_on", String::new()),
        ],
    )
    .overlay(view);

    // Holidays and closures.
    let mut exceptions_view = Vec::new();
    if view.tab == "exceptions" {
        // Drafts are the office's: anyone else reads the published holidays and closures only.
        let shown = if may(actor, Action::ViewDraftTimetable) {
            None
        } else {
            Some("published")
        };
        let list = db::calendar::exceptions::list(tx, shown, None, None)
            .await
            .map_err(internal)?;
        for e in &list {
            exceptions_view.push(exception_view(
                e,
                view,
                &cal,
                tr,
                &fmt,
                manage,
                &programme_name(e.programme_id),
            ));
        }
    }
    let new_exception = FormState::new(
        "exception-new",
        format!("{cal}/exceptions"),
        &[
            ("kind", "holiday".to_string()),
            ("label", String::new()),
            ("starts_on", String::new()),
            ("ends_on", String::new()),
            ("programme_id", String::new()),
        ],
    )
    .overlay(view);
    let kinds = db::calendar::exceptions::KINDS
        .iter()
        .map(|k| Choice::new(*k, tr.t(&format!("calendar-kind-{k}"))))
        .collect();
    let mut programme_choices = vec![Choice::new("", tr.t("calendar-all-programmes"))];
    programme_choices.extend(
        programmes
            .iter()
            .filter(|p| p.enabled)
            .map(|p| Choice::new(p.id.to_string(), p.name.clone())),
    );

    // Programmes.
    let programmes_view = if view.tab == "programmes" {
        programmes
            .iter()
            .map(|p| programme_view(p, view, &b, tr, actor))
            .collect()
    } else {
        Vec::new()
    };
    let new_programme = FormState::new(
        "programme-new",
        format!("{b}/programmes"),
        &[("name", String::new()), ("days", String::new())],
    )
    .overlay(view);
    let day_options = week_days(actor)
        .into_iter()
        .map(|d| DayOption {
            value: d.to_string(),
            label: tr.t(&format!("weekday-{d}")),
        })
        .collect();

    // Rooms.
    let campuses = db::settings::list_campuses(tx).await.map_err(internal)?;
    let active_campuses: Vec<_> = campuses
        .iter()
        .filter(|c| c.archived_at.is_none())
        .collect();
    let mut rooms_view = Vec::new();
    if view.tab == "rooms" {
        let rooms = db::calendar::rooms::list(tx, None, true)
            .await
            .map_err(internal)?;
        for r in &rooms {
            let campus = r
                .campus_id
                .and_then(|id| campuses.iter().find(|c| c.id == id))
                .map(|c| c.name.clone())
                .unwrap_or_default();
            let mut row = room_view(r, view, &b, manage, campus);
            // 019 FR-001: a room's page is its week, for whoever may read every session.
            if may(actor, Action::ViewSchedule) {
                row.href = format!("{b}/rooms/{}", r.id);
            }
            rooms_view.push(row);
        }
    }
    let new_room = FormState::new(
        "room-new",
        format!("{b}/rooms"),
        &[("name", String::new()), ("campus_id", String::new())],
    )
    .overlay(view);
    let mut campus_choices = vec![Choice::new("", tr.t("calendar-room-no-campus"))];
    campus_choices.extend(
        active_campuses
            .iter()
            .map(|c| Choice::new(c.id.to_string(), c.name.clone())),
    );

    Ok(CalendarPage {
        sheet_close_href: format!("{cal}?tab={}", view.tab),
        layout,
        tr,
        shell,
        title: tr.t("calendar-title"),
        no_actions: if manage {
            // The header names the tab: a term on the years tab (of the current year), a holiday on closures, a programme, a room.
            let (id, key) = match view.tab {
                "years" if years_view.is_empty() => ("new-year".to_string(), "calendar-year-add"),
                "years" => (
                    years_view[years_view.iter().position(|y| y.current).unwrap_or(0)]
                        .term_sheet
                        .clone(),
                    "calendar-term-add",
                ),
                "exceptions" => ("new-exception".to_string(), "calendar-exception-add"),
                "programmes" => ("new-programme".to_string(), "calendar-programme-add"),
                _ => ("new-room".to_string(), "calendar-room-add"),
            };
            vec![HeaderAction {
                href: format!("#{id}"),
                icon: "plus".into(),
                label: tr.t(key),
            }]
        } else {
            Vec::new()
        },
        back_href: String::new(),
        tabs,
        notice: view.notice.map(|k| tr.t(&format!("calendar-notice-{k}"))),
        problem: view.problem.clone(),
        tab: view.tab,
        manage,
        date_cfg: date_cfg(actor, tr),
        years: years_view,
        new_year,
        exceptions: exceptions_view,
        new_exception,
        kinds,
        programme_choices,
        programmes: programmes_view,
        new_programme,
        day_options,
        rooms: rooms_view,
        new_room,
        has_campuses: !active_campuses.is_empty(),
        campus_choices,
    })
}

fn exception_view(
    e: &CalendarException,
    view: &View,
    cal: &str,
    tr: Translator,
    fmt: &SchoolFormat,
    manage: bool,
    programme: &str,
) -> ExceptionView {
    let draft = e.status == "draft";
    let edit = (draft && manage).then(|| {
        FormState::new(
            format!("exception-{}", e.id),
            format!("{cal}/exceptions/{}", e.id),
            &[
                ("kind", e.kind.clone()),
                ("label", e.label.clone()),
                ("starts_on", e.starts_on.to_string()),
                ("ends_on", inclusive_end(e.ends_on).to_string()),
                (
                    "programme_id",
                    e.programme_id.map(|p| p.to_string()).unwrap_or_default(),
                ),
            ],
        )
        .overlay(view)
    });
    ExceptionView {
        withdrawable: e.status == "published" && manage,
        withdraw_id: format!("withdraw-{}", e.id),
        withdraw_action: format!("{cal}/exceptions/{}/withdraw", e.id),
        kind: tr.t(&format!("calendar-kind-{}", e.kind)),
        label: e.label.clone(),
        range: range_text(tr, fmt, e.starts_on, e.ends_on),
        start: fmt.date(e.starts_on),
        end: fmt.date(inclusive_end(e.ends_on)),
        programme: programme.to_string(),
        draft,
        status_label: tr.t(&format!("calendar-status-{}", e.status)),
        edit,
        discard_id: format!("discard-{}", e.id),
        discard_action: format!("{cal}/exceptions/{}/discard", e.id),
    }
}

fn programme_view(
    p: &Programme,
    view: &View,
    b: &str,
    tr: Translator,
    actor: &Actor,
) -> ProgrammeView {
    let taught = p.effective_days(&actor.school.weekend_days);
    let days = week_days(actor)
        .into_iter()
        .filter(|d| taught.contains(d))
        .map(|d| tr.t(&format!("weekday-{d}")))
        .collect::<Vec<_>>()
        .join("، ");
    let ticked = p
        .teaching_days
        .as_ref()
        .map(|d| d.iter().map(i16::to_string).collect::<Vec<_>>().join(","))
        .unwrap_or_default();
    ProgrammeView {
        name: p.name.clone(),
        days,
        default_days: p.teaching_days.is_none(),
        enabled: p.enabled,
        edit: FormState::new(
            format!("programme-{}", p.id),
            format!("{b}/programmes/{}", p.id),
            &[
                ("name", p.name.clone()),
                ("days", ticked),
                (
                    "enabled",
                    if p.enabled {
                        "1".to_string()
                    } else {
                        String::new()
                    },
                ),
            ],
        )
        .overlay(view),
    }
}

fn room_view(r: &Room, view: &View, b: &str, manage: bool, campus: String) -> RoomView {
    RoomView {
        name: r.name.clone(),
        href: String::new(),
        campus,
        archived: r.archived,
        edit: (manage && !r.archived).then(|| {
            FormState::new(
                format!("room-{}", r.id),
                format!("{b}/rooms/{}", r.id),
                &[
                    ("name", r.name.clone()),
                    (
                        "campus_id",
                        r.campus_id.map(|c| c.to_string()).unwrap_or_default(),
                    ),
                ],
            )
            .overlay(view)
        }),
        archive_action: format!("{b}/rooms/{}/archive", r.id),
    }
}

// ---------------------------------------------------------------------------------------------
// Reading

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewCalendar)?;
    let view = View {
        tab: tab_of(query.get("tab").map(String::as_str)),
        notice: query.get("notice").and_then(|n| notice_key(n)),
        ..View::default()
    };
    let page = build(&req, &auth, &view).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Writing

/// What a write handler needs to answer: where to go back to, and what the refused form held.
struct Spec {
    tab: &'static str,
    /// The key of the form (its field-name prefix).
    key: String,
    notice: &'static str,
    form: Form,
    /// The form has no field of its own to show a message on (the discard dialog): the banner says it.
    banner_only: bool,
}

fn spec(tab: &'static str, key: impl Into<String>, notice: &'static str, form: &Form) -> Spec {
    let key = key.into();
    Spec {
        tab,
        form: form.scoped(&format!("{key}_")),
        key,
        notice,
        banner_only: false,
    }
}

/// Commits a request whose write succeeded; a refused write is rolled back (dropping the request),
/// so a constraint violation does not leave the page's own reads in an aborted transaction.
async fn settle<T>(
    auth: &Auth,
    req: Request<'_>,
    result: calendar::Result<T>,
) -> Result<Result<(), Refused>, Problem> {
    match result {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(Ok(()))
        }
        Err(refused) => {
            drop(req);
            Ok(Err(refused))
        }
    }
}

fn url_after(auth: &Auth, tab: &str, notice: &str) -> String {
    match &auth.target {
        Target::Role { slug, role } => school_path(
            slug,
            format_args!(
                "/{}/office/calendar?tab={tab}&notice={notice}",
                role.as_str()
            ),
        ),
        Target::Membership(_) => String::new(),
    }
}

/// Redirects after a write, or shows the page again with what was refused.
async fn respond(
    auth: &Auth,
    conn: &mut Lease,
    outcome: Result<(), Refused>,
    spec: Spec,
) -> Result<Response, Problem> {
    let refused = match outcome {
        Ok(()) => return Ok(see_other(&url_after(auth, spec.tab, spec.notice))),
        Err(r) => r,
    };
    let (status, errors, banner): (
        StatusCode,
        BTreeMap<&'static str, &'static str>,
        Option<&'static str>,
    ) = match refused {
        Refused::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        Refused::Internal(cause) => return Err(auth.internal(cause)),
        Refused::Invalid(errors) => (StatusCode::UNPROCESSABLE_ENTITY, errors, None),
        Refused::Code { code, field } => {
            let mut errors = BTreeMap::new();
            if let Some(field) = field {
                errors.insert(field, code.title_key());
            }
            (
                code.status(),
                errors,
                field.is_none().then(|| code.title_key()),
            )
        }
    };
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let first = errors.values().next().copied();
    let view = View {
        tab: spec.tab,
        problem: Some(match (banner, first, spec.banner_only) {
            (Some(key), _, _) => tr.t(key),
            (None, Some(key), true) => tr.t(key),
            _ => tr.t("problem-validation-failed"),
        }),
        target: spec.key.clone(),
        form: Some(spec.form),
        errors: errors
            .iter()
            .map(|(field, key)| ((*field).to_string(), tr.t(key)))
            .collect(),
        ..View::default()
    };
    let page = build(&req, auth, &view).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

fn range_of(form: &Form) -> RangeInput {
    // The page asks for the last covered day; the rules take the exclusive end.
    let last = form.text("ends_on");
    let ends_on =
        domain::calendar::parse_date(&last).map_or(last, |d| exclusive_end(d).to_string());
    RangeInput {
        label: form.text("label"),
        starts_on: form.text("starts_on"),
        ends_on,
    }
}

fn programme_of(form: &Form, creating: bool) -> ProgrammeForm {
    let days = form.all("days");
    ProgrammeForm {
        name: form.text("name"),
        // A day ticked that is not a weekday number is refused by the rules; none ticked is the default.
        teaching_days: if days.is_empty() {
            None
        } else {
            Some(
                days.iter()
                    .filter_map(|d| d.trim().parse::<i16>().ok().or(Some(0)))
                    .collect(),
            )
        },
        enabled: if creating {
            None
        } else {
            Some(form.get("enabled").is_some())
        },
    }
}

fn id_of(params: &HashMap<String, String>, name: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get(name)
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, $action)?;
    };
}

async fn create_year(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec("years", "year-new", "year-added", &Form::parse(&body));
    let result = calendar::create_year(&req, uuid_v7((config.now_ms)()), &range_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_year(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec(
        "years",
        format!("year-{id}"),
        "year-saved",
        &Form::parse(&body),
    );
    let result = calendar::update_year(&req, id, &range_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn create_term(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let year_id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec(
        "years",
        format!("term-new-{year_id}"),
        "term-added",
        &Form::parse(&body),
    );
    let result = calendar::create_term(
        &req,
        uuid_v7((config.now_ms)()),
        year_id,
        &range_of(&s.form),
    )
    .await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_term(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let term_id = id_of(&params, "term_id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let s = spec(
        "years",
        format!("term-{term_id}"),
        "term-saved",
        &Form::parse(&body),
    );
    let result = calendar::update_term(&req, term_id, &range_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

fn exception_of(form: &Form) -> ExceptionForm {
    ExceptionForm {
        kind: form.text("kind"),
        range: range_of(form),
        programme_id: form.text("programme_id"),
    }
}

async fn draft_exception(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let s = spec(
        "exceptions",
        "exception-new",
        "exception-drafted",
        &Form::parse(&body),
    );
    let result =
        calendar::draft_exception(&req, uuid_v7((config.now_ms)()), &exception_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_exception(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let s = spec(
        "exceptions",
        format!("exception-{id}"),
        "exception-saved",
        &Form::parse(&body),
    );
    let result = calendar::update_exception(&req, id, &exception_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn discard_exception(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let form = Form::parse(&body);
    let s = Spec {
        tab: "exceptions",
        key: format!("discard-{id}"),
        notice: "exception-discarded",
        form: form.clone(),
        banner_only: true,
    };
    let result = calendar::discard_exception(&req, id, &form.text("reason")).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

/// Withdraws a published holiday or closure with a reason (US5, FR-014): the sessions it cancelled return.
async fn withdraw_exception(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<crate::jobs::TimetableQueue>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::PublishChanges);
    let form = Form::parse(&body);
    let s = Spec {
        tab: "exceptions",
        key: format!("withdraw-{id}"),
        notice: "exception-withdrawn",
        form: form.clone(),
        banner_only: true,
    };
    match crate::changes::withdraw_exception(
        req,
        queue.as_ref(),
        uuid_v7((config.now_ms)()),
        id,
        &form.text("reason"),
    )
    .await
    {
        Ok(done) => Ok(see_other(&format!(
            "{}/publications/{}?notice=changes-published",
            office_of(&auth),
            done.publication.id
        ))),
        Err(failed) => {
            let refused = match failed {
                crate::timetable::Failed::Refused(r) => r,
                _ => Refused::Internal("an exception withdrawal cannot clash".into()),
            };
            respond(&auth, &mut conn, Err(refused), s).await
        }
    }
}

fn office_of(auth: &Auth) -> String {
    match &auth.target {
        Target::Role { slug, role } => school_path(slug, format_args!("/{}/office", role.as_str())),
        Target::Membership(_) => String::new(),
    }
}

async fn create_programme(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageProgrammes);
    let s = spec(
        "programmes",
        "programme-new",
        "programme-added",
        &Form::parse(&body),
    );
    let result = calendar::create_programme(
        &req,
        uuid_v7((config.now_ms)()),
        &programme_of(&s.form, true),
    )
    .await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_programme(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageProgrammes);
    let s = spec(
        "programmes",
        format!("programme-{id}"),
        "programme-saved",
        &Form::parse(&body),
    );
    let result = calendar::update_programme(&req, id, &programme_of(&s.form, false)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

fn room_of(form: &Form) -> RoomForm {
    RoomForm {
        name: form.text("name"),
        campus_id: form.text("campus_id"),
    }
}

async fn create_room(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageRooms);
    let s = spec("rooms", "room-new", "room-added", &Form::parse(&body));
    let result = calendar::create_room(&req, uuid_v7((config.now_ms)()), &room_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn update_room(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageRooms);
    let s = spec(
        "rooms",
        format!("room-{id}"),
        "room-saved",
        &Form::parse(&body),
    );
    let result = calendar::update_room(&req, id, &room_of(&s.form)).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

async fn archive_room(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageRooms);
    let s = Spec {
        tab: "rooms",
        key: format!("room-{id}"),
        notice: "room-archived",
        form: Form::default(),
        banner_only: true,
    };
    let result = calendar::archive_room(&req, id).await;
    let outcome = settle(&auth, req, result).await?;
    respond(&auth, &mut conn, outcome, s).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_state_names_its_fields_by_prefix_and_shows_typed_values_after_a_refusal() {
        let state = FormState::new(
            "year-new",
            "/x".into(),
            &[("label", String::new()), ("days", String::new())],
        );
        assert_eq!(state.name("label"), "year-new_label");
        assert_eq!(state.v("label"), "");
        assert!(!state.open);

        let typed = Form::parse(b"label=2026&days=1&days=6").scoped("");
        let view = View {
            target: "year-new".into(),
            form: Some(typed),
            errors: BTreeMap::from([("label".to_string(), "taken".to_string())]),
            ..View::default()
        };
        let refused = state.clone().overlay(&view);
        assert!(refused.open);
        assert_eq!(refused.v("label"), "2026");
        assert_eq!(refused.e("label"), "taken");
        assert!(refused.has("days", "6") && refused.has("days", "1") && !refused.has("days", "3"));

        // Another form of the page is untouched.
        let other =
            FormState::new("year-7", "/y".into(), &[("label", "saved".into())]).overlay(&view);
        assert!(!other.open);
        assert_eq!(other.v("label"), "saved");
        assert_eq!(other.e("label"), "");
    }

    #[test]
    fn the_last_day_typed_becomes_the_exclusive_end() {
        let form = Form::parse(b"label=x&starts_on=2027-03-10&ends_on=2027-03-14");
        let range = range_of(&form);
        assert_eq!(range.ends_on, "2027-03-15");
        // Something that is not a date goes through as typed, for the rules to refuse.
        assert_eq!(range_of(&Form::parse(b"ends_on=soon")).ends_on, "soon");
        assert_eq!(range_of(&Form::parse(b"ends_on=")).ends_on, "");
    }

    #[test]
    fn a_programme_with_no_day_ticked_uses_the_school_default() {
        assert_eq!(
            programme_of(&Form::parse(b"name=x"), true).teaching_days,
            None
        );
        assert_eq!(
            programme_of(&Form::parse(b"name=x&days=6&days=1"), true).teaching_days,
            Some(vec![6, 1])
        );
        assert_eq!(
            programme_of(&Form::parse(b"name=x&days=nope"), true).teaching_days,
            Some(vec![0])
        );
        assert_eq!(
            programme_of(&Form::parse(b"name=x"), false).enabled,
            Some(false)
        );
        assert_eq!(
            programme_of(&Form::parse(b"name=x&enabled=1"), false).enabled,
            Some(true)
        );
        assert_eq!(programme_of(&Form::parse(b"name=x"), true).enabled, None);
    }

    #[test]
    fn unknown_tabs_and_notices_fall_back() {
        assert_eq!(tab_of(Some("rooms")), "rooms");
        assert_eq!(tab_of(Some("../etc")), "years");
        assert_eq!(tab_of(None), "years");
        assert_eq!(notice_key("room-added"), Some("room-added"));
        assert_eq!(notice_key("<script>"), None);
    }
}
