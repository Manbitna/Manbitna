//! The group roster, the one-pupil printout and the school's deduction (feature 029, slice 3; FR-004,
//! FR-011). The roster computes every pupil from one query per source.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::progress::{self, Entry};
use domain::progress::{MAX_DEDUCTION, Preference, Unit};
use domain::{Action, Resource, Role};
use domain::directory_views::absent_twice;
use i18n::{Args, Translator};
use uuid::Uuid;

use super::periods::{Nav, Periods, Results};
use super::{dated, href, passage_text, student_of, subject};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, home_path};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::data_view::{Action as RowAction, DataView, DvColumn, Filter, ListDef, ListState, Row, RowActions};
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::listing;
use crate::web::attendance_ui::allow_action;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/groups/{id}/progress", get(roster))
        .route("/s/{slug}/{role}/groups/{id}/progress/print", post(print_roster))
        .route("/s/{slug}/{role}/groups/{id}/progress/unit", post(save_group_unit))
        .route("/s/{slug}/{role}/students/{student_id}/progress/print", get(staff_print))
        .route("/s/{slug}/{role}/family/progress/{student_id}/print", get(family_print))
        .route("/s/{slug}/{role}/office/progress-settings", get(settings).post(save_settings))
}

/// The narrowing a class progress list keeps from its older filters.
const FILTERS: [&str; 3] = ["incomplete", "homework", "absent"];

const ROSTER: ListDef<'static> = ListDef { views: &["all", "attention"], filters: &["filter", "period", "on"], aliases: &[] };

/// Where one pupil of a group stands in a period: what the class lists are built from.
pub(crate) struct Standing {
    pub student: Uuid,
    pub name: String,
    pub report: String,
    /// Absences, memorization and repetition, as words.
    pub results: [String; 3],
    pub incomplete: bool,
    pub homework: bool,
    pub absences: u32,
}

impl Standing {
    pub(crate) fn needs_attention(&self) -> bool {
        self.incomplete || self.homework || absent_twice(self.absences)
    }
}

/// The group's pupils with their standing in the current month, for the teacher's class roster.
/// The caller has decided the teacher reaches the group.
pub(crate) async fn class_standings(req: &Request<'_>, tr: Translator, group: Uuid) -> db::Result<Vec<Standing>> {
    let periods = Periods::load(req, tr, &SchoolFormat::new(&req.actor.school, tr), &HashMap::new()).await?;
    Ok(standings(req, tr, group, &periods).await?.map(|(_, pupils)| pupils).unwrap_or_default())
}

/// The group's label and pupils, by name; `None` for a group of another school or none.
async fn standings(req: &Request<'_>, tr: Translator, group: Uuid, periods: &Periods) -> db::Result<Option<(String, Vec<Standing>)>> {
    let actor = &req.actor;
    let today = actor.school.today;
    let Some((row, pupils)) = progress::group_roster(&req.tx, group, today).await? else { return Ok(None) };
    let fmt = SchoolFormat::new(&actor.school, tr);
    let range = periods.range();
    let ids: Vec<Uuid> = pupils.iter().map(|p| p.student_id).collect();
    let records = progress::results_of(&req.tx, &ids, range.from, range.to).await?;
    let mut lessons: HashMap<Uuid, Vec<&Entry>> = HashMap::new();
    for (student, entry) in &records.lessons {
        lessons.entry(*student).or_default().push(entry);
    }
    let mut days: HashMap<Uuid, Vec<_>> = HashMap::new();
    for (student, day, excused) in &records.days {
        days.entry(*student).or_default().push((*day, *excused));
    }
    let owing: std::collections::HashSet<Uuid> =
        records.homework.iter().filter(|h| domain::progress::outstanding(h.due_on, today, h.received)).map(|h| h.student).collect();
    let kept = periods.query();
    let kept = if kept.is_empty() { kept } else { format!("&{kept}") };
    let pupils = pupils
        .into_iter()
        .map(|p| {
            let results = Results::of(
                lessons.get(&p.student_id).into_iter().flatten().copied(),
                days.get(&p.student_id).into_iter().flatten().copied(),
                records.deduction,
                range,
            );
            let report = href(&actor.school.slug, actor.role, p.student_id);
            Standing {
                report: format!("{report}?group={group}{kept}"),
                results: [results.absence(tr, &fmt), results.mark(tr, &fmt), results.repetition(tr, &fmt)],
                incomplete: results.totals.credited < results.totals.assigned,
                homework: owing.contains(&p.student_id),
                absences: results.unexcused + results.excused,
                student: p.student_id,
                name: p.name,
            }
        })
        .collect();
    Ok(Some((row.label, pupils)))
}

#[derive(Template)]
#[template(path = "progress/roster.html")]
#[allow(dead_code)]
struct RosterPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    /// Empty for a reader who does not record.
    recitation_href: String,
    exercises_href: String,
    /// The pupils nobody chose a unit for, as a sentence; empty when all have one (061 FR-031).
    missing: String,
    unit_action: String,
    units: Vec<crate::ui_forms::Choice>,
    notice: Option<String>,
    period: Nav,
    list: DataView,
}

fn roster_state<'p>(pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let mut state = ListState::parse(ROSTER, pairs);
    if !FILTERS.contains(&state.filter("filter")) {
        state.drop_filter("filter");
    }
    state
}

/// The policy decides who reads a class's progress.
async fn may_roster(req: &Request<'_>, auth: &Auth, group: Uuid) -> Result<(), Problem> {
    let resource = Resource::Group { school_id: req.actor.school_id, group_id: group };
    if allow_action(req, Action::ViewProgress, &resource, req.actor.school.today).await { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// The class progress as one data view, with every row of the state or of the selection.
async fn roster_list(req: &Request<'_>, auth: &Auth, group: Uuid, state: &ListState, ids: Option<&[Uuid]>) -> Result<(String, Periods, DataView), Problem> {
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let query: HashMap<String, String> = state.pairs().into_iter().collect();
    let periods = Periods::load(req, tr, &fmt, &query).await.map_err(|e| auth.internal(e))?;
    let (title, mut pupils) = standings(req, tr, group, &periods)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    match state.filter("filter") {
        "incomplete" => pupils.retain(|p| p.incomplete),
        "homework" => pupils.retain(|p| p.homework),
        "absent" => pupils.retain(|p| absent_twice(p.absences)),
        _ => {}
    }
    let attention = pupils.iter().filter(|p| p.needs_attention()).count();
    let counts = [("all", tr.t("dv-all"), pupils.len()), ("attention", tr.t("progress-view-attention"), attention)];
    let path = school_path(&actor.school.slug, format_args!("/{}/groups/{group}/progress", actor.role.as_str()));
    let mut list = listing::empty_list(tr, "progress", title.clone(), path.clone(), state, tr.t("progress-roster-empty"));
    list.views = listing::views(state, &path, &fmt, &counts);
    list.filters = vec![Filter {
        name: "filter".into(),
        label: tr.t("progress-filter-label"),
        choices: FILTERS.iter().map(|f| (f.to_string(), tr.t(&format!("progress-filter-{f}")))).collect(),
        value: state.filter("filter").to_string(),
        remove_href: state.without(&path, "filter"),
        ..Filter::default()
    }];
    pupils.retain(|p| (state.view != "attention" || p.needs_attention()) && listing::chosen(ids, p.student));
    if state.sort == "name" {
        pupils.sort_by(|a, b| a.name.cmp(&b.name));
        if state.desc {
            pupils.reverse();
        }
    }
    list.columns = vec![
        listing::column(tr, "name", "ui-col-name", 30),
        DvColumn { optional: true, ..listing::column(tr, "absence", "progress-absence", 34) },
        DvColumn { optional: true, ..listing::column(tr, "memorization", "progress-memorization", 18) },
        DvColumn { optional: true, ..listing::column(tr, "repetition", "progress-repetition", 18) },
    ];
    list.rows = pupils
        .into_iter()
        .map(|p| {
            let [absence, mark, repetition] = p.results;
            Row {
                id: p.student.to_string(),
                name: p.name.clone(),
                second: format!("{absence} · {mark} · {repetition}"),
                cells: vec![Cell::plain(p.name), Cell::plain(absence), Cell::plain(mark), Cell::plain(repetition)],
                actions: RowActions { button: None, items: vec![RowAction::link("file-text", tr.t("progress-open-report"), p.report.clone())] },
                href: p.report,
                testid: format!("pupil-{}", p.student),
                ..Row::default()
            }
        })
        .collect();
    Ok((title, periods, list))
}

fn group_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// Every pupil of the group today, whatever the list is filtered to.
async fn group_pupils(req: &Request<'_>, auth: &Auth, group: Uuid) -> Result<Vec<Uuid>, Problem> {
    let (_, pupils) = progress::group_roster(&req.tx, group, req.actor.school.today)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok(pupils.iter().map(|p| p.student_id).collect())
}

/// One unit for the group's pupils who have none (061 FR-032): the office or an assigned teacher.
async fn save_group_unit(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let group = group_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_roster(&req, &auth, group).await?;
    let form = Form::parse(&body);
    let number = |k: &str| arabic::digits::fold_digits(form.text(k).trim()).parse::<u32>().ok();
    let unit = number("unit").and_then(Unit::from_number);
    let size = number("size").filter(|s| (1..=domain::progress::MAX_GROUP).contains(s));
    let (Some(unit), Some(size)) = (unit, size) else { return Err(auth.problem(ProblemCode::ValidationFailed)) };
    let pupils = group_pupils(&req, &auth, group).await?;
    progress::set_missing_preference(&req, &pupils, Preference { unit, size }, || uuid_v7((config.now_ms)()))
        .await
        .map_err(|e| auth.internal(e))?;
    let to = school_path(&req.actor.school.slug, format_args!("/{}/groups/{group}/progress?notice=unit", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// The same for the phone apps.
pub(crate) async fn group_unit_json(config: Config, auth: Auth, db: Db, group: Uuid, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    #[derive(serde::Deserialize)]
    struct Body {
        unit: String,
        size: Option<u32>,
    }
    let asked: Body = crate::api::read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_roster(&req, &auth, group).await?;
    // Only verses are counted; every other unit is one.
    let size = Some(asked.size.unwrap_or(1)).filter(|s| (1..=domain::progress::MAX_GROUP).contains(s));
    let unit = Unit::ALL.into_iter().find(|u| u.as_str() == asked.unit);
    let (Some(unit), Some(size)) = (unit, size) else { return Err(auth.problem(ProblemCode::ValidationFailed)) };
    let pupils = group_pupils(&req, &auth, group).await?;
    let changed = progress::set_missing_preference(&req, &pupils, Preference { unit, size }, || uuid_v7((config.now_ms)()))
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(crate::api::reply(StatusCode::OK, &serde_json::json!({ "changed": changed })))
}

async fn roster(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let group = group_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_roster(&req, &auth, group).await?;
    let state = roster_state(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (title, periods, list) = roster_list(&req, &auth, group, &state, None).await?;
    let actor = &req.actor;
    let list = listing::paged(list, &state, &SchoolFormat::new(&actor.school, list_translator(actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let missing = progress::without_unit(&req.tx, &group_pupils(&req, &auth, group).await?).await.map_err(|e| auth.internal(e))?.len();
    let missing = match missing {
        0 => String::new(),
        n => tr.t_args("progress-group-missing", &Args::new().num("count", i64::try_from(n).unwrap_or(0)).str("shown", fmt.digits(&n.to_string()))),
    };
    let mut nav = Nav::new(&periods, tr, &list.action);
    // The period switcher keeps the view and the filter.
    let kept: String = state.pairs().iter().filter(|(k, _)| matches!(k.as_str(), "view" | "filter")).map(|(k, v)| format!("&{k}={v}")).collect();
    for link in nav.tabs.iter_mut().map(|t| &mut t.href).chain([&mut nav.earlier, &mut nav.later]) {
        if !link.is_empty() {
            link.push_str(&kept);
        }
    }
    let page = RosterPage {
        layout,
        tr,
        shell,
        title,
        actions: Vec::new(),
        missing,
        unit_action: school_path(&actor.school.slug, format_args!("/{}/groups/{group}/progress/unit", actor.role.as_str())),
        units: Unit::ALL.map(|u| crate::ui_forms::Choice::new(u.number().to_string(), tr.t(&format!("progress-unit-choice-{}", u.as_str())))).to_vec(),
        notice: query.get("notice").filter(|n| *n == "unit").map(|_| tr.t("progress-notice-group-unit")),
        recitation_href: if actor.role == Role::Teacher { super::recitation::href(&actor.school.slug, group) } else { String::new() },
        exercises_href: school_path(&actor.school.slug, format_args!("/{}/groups/{group}/exercises", actor.role.as_str())),
        back_href: super::back(actor, Some(group)),
        period: nav,
        list,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

fn list_translator(actor: &db::context::Actor) -> Translator {
    crate::page::translator_for_actor(actor)
}

async fn print_roster(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let group = group_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_roster(&req, &auth, group).await?;
    let form = Form::parse(&body);
    let state = roster_state(form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(&form);
    let (_, periods, list) = roster_list(&req, &auth, group, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, list_translator(&req.actor));
    let mut table = listing::printed(&list, &state, &fmt, "class_progress", "progress-roster", Vec::new(), ids.is_some());
    table.chips.splice(0..0, [list.label.clone()].into_iter().chain(periods.current.as_ref().map(|p| p.label.clone())));
    listing::print(req, &auth, &services, &form, table).await
}

/// One line of a result on paper.
struct Line {
    label: String,
    current: String,
    previous: String,
}

/// What fits on one A4 page beside the results and the note.
const PRINTED_ABSENCES: usize = 12;
const PRINTED_LESSONS: usize = 10;

#[derive(Template)]
#[template(path = "print/report.html")]
struct PrintPage {
    head: crate::pdf::Head,
    tr: Translator,
    title: String,
    period: String,
    previous_label: String,
    lines: Vec<Line>,
    absences: Vec<(String, String)>,
    lessons: Vec<String>,
    /// How many more there are than the page holds.
    more_absences: String,
    more_lessons: String,
    attendance: bool,
    note: Option<progress::Note>,
}

/// `family` is the web address used (staff or family); the API has one address for every reader (`None`).
pub(super) async fn print(auth: Auth, db: Db, services: crate::services::Services, params: HashMap<String, String>, query: HashMap<String, String>, family: Option<bool>) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if family.is_some_and(|family| family != (req.actor.role == Role::Guardian)) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let subject = subject(&req, &auth, student).await?;
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let digits = |n: usize| fmt.digits(&n.to_string());
    let periods = Periods::load(&req, tr, &fmt, &query).await.map_err(|e| auth.internal(e))?;
    let (range, both) = (periods.range(), periods.both());
    let records = progress::results_of(&req.tx, &[student], both.from, both.to).await.map_err(|e| auth.internal(e))?;
    let entries: Vec<Entry> = records.lessons.into_iter().map(|(_, e)| e).collect();
    let results = |range| Results::of(entries.iter(), records.days.iter().map(|d| (d.1, d.2)), records.deduction, range);
    let current = results(range).stats(tr, &fmt, subject.attendance);
    let previous = periods.previous.as_ref().map(|p| results(p.range).stats(tr, &fmt, subject.attendance));
    let lines = current
        .into_iter()
        .enumerate()
        .map(|(i, s)| Line {
            label: s.label,
            current: s.value,
            previous: previous.as_ref().and_then(|p| p.get(i)).map(|s| s.value.clone()).unwrap_or_default(),
        })
        .collect();

    let days: Vec<_> = records.days.iter().filter(|d| subject.attendance && range.contains(d.1)).map(|d| (d.1, d.2)).collect();
    let within: Vec<&Entry> = entries.iter().filter(|e| range.contains(e.lesson.taught_on)).collect();
    let more = |total: usize, shown: usize| match total.saturating_sub(shown) {
        0 => String::new(),
        n => tr.t_args("progress-print-more", &Args::new().num("count", n as i64).str("shown", digits(n))),
    };
    let (more_absences, more_lessons) = (more(days.len(), PRINTED_ABSENCES), more(within.len(), PRINTED_LESSONS));
    let mut absences = dated(tr, &fmt, days);
    absences.truncate(PRINTED_ABSENCES);
    let lessons = within
        .iter()
        .take(PRINTED_LESSONS)
        .map(|e| {
            let l = &e.lesson;
            let mut parts = vec![fmt.date(l.taught_on), passage_text(tr, &fmt, l.passage)];
            if let Some(mark) = l.mark {
                parts.push(tr.t_args("progress-mark-value", &Args::new().str("mark", digits(mark as usize)).str("max", digits(domain::progress::MAX_MARK as usize))));
            }
            if l.target > 0 {
                parts.push(tr.t_args("progress-repeat-value", &Args::new().str("done", digits(e.done as usize)).str("target", digits(l.target as usize))));
            }
            parts.join(" · ")
        })
        .collect();
    let note = progress::note(&req.tx, student, &periods.terms_within()).await.map_err(|e| auth.internal(e))?;

    let page = PrintPage {
        head: crate::pdf::head(&req, &services).await,
        tr,
        title: subject.name,
        period: periods.current.as_ref().map(|p| p.label.clone()).unwrap_or_else(|| tr.t("progress-no-period")),
        previous_label: periods.previous.as_ref().map(|p| p.label.clone()).unwrap_or_default(),
        lines,
        absences,
        lessons,
        more_absences,
        more_lessons,
        attendance: subject.attendance,
        note,
    };
    let html = page.render().map_err(|e| auth.internal(e))?;
    let bytes = match crate::pdf::render(&req, &services, &html).await {
        Ok(bytes) => bytes,
        Err(error) => return Err(crate::pdf::refuse(&auth, req, error).await),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(crate::pdf::file(bytes, "progress"))
}

async fn staff_print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    print(auth, db, services, params, query, Some(false)).await
}

async fn family_print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    print(auth, db, services, params, query, Some(true)).await
}

#[derive(Template)]
#[template(path = "progress/settings.html")]
#[allow(dead_code)]
struct SettingsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    action: String,
    deduction: String,
    help: String,
    error: String,
}

async fn may_configure(req: &Request<'_>, auth: &Auth) -> Result<(), Problem> {
    let resource = Resource::School(req.actor.school_id);
    if allow_action(req, Action::ManageProgressSettings, &resource, req.actor.school.today).await {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

async fn settings_page(req: &Request<'_>, auth: &Auth, saved: bool, typed: Option<String>) -> Result<Response, Problem> {
    let actor = &req.actor;
    let tr_title = crate::page::translator_for_actor(actor).t("progress-settings");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let max = || Args::new().str("max", fmt.digits(&MAX_DEDUCTION.to_string()));
    let (status, error) = match typed {
        Some(_) => (StatusCode::UNPROCESSABLE_ENTITY, tr.t_args("progress-error-deduction", &max())),
        None => (StatusCode::OK, String::new()),
    };
    let deduction = match typed {
        Some(typed) => typed,
        None => progress::deduction(&req.tx).await.map_err(|e| auth.internal(e))?.to_string(),
    };
    let page = SettingsPage {
        layout,
        tr,
        shell,
        title: tr_title,
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        notice: saved.then(|| tr.t("progress-notice-settings")),
        action: school_path(&actor.school.slug, format_args!("/{}/office/progress-settings", actor.role.as_str())),
        deduction,
        help: tr.t_args("progress-deduction-help", &max()),
        error,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn settings(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_configure(&req, &auth).await?;
    settings_page(&req, &auth, query.contains_key("saved"), None).await
}

async fn save_settings(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_configure(&req, &auth).await?;
    let typed = Form::parse(&body).text("deduction");
    let points = arabic::digits::fold_digits(&typed).parse::<u32>().ok().filter(|p| *p <= MAX_DEDUCTION);
    let Some(points) = points else { return settings_page(&req, &auth, false, Some(typed)).await };
    progress::set_deduction(&req, uuid_v7((config.now_ms)()), points).await.map_err(|e| auth.internal(e))?;
    let to = school_path(&req.actor.school.slug, format_args!("/{}/office/progress-settings?saved=1", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
