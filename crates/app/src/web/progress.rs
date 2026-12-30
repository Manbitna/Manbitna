//! Student progress (feature 029; contracts/web-routes.md). One page for every reader: the three
//! results of a month, term or year, which are never combined (FR-010), and the recitations. An assigned
//! teacher also records, corrects, voids and adds practice; `?lesson=` opens one of them. Guardians
//! reach a child through `…/family/progress/{student}`, everyone else through
//! `…/students/{student}/progress`. Forms work without JavaScript.

mod goals;
mod homework;
mod json;
mod maps;
mod office;
mod periods;
mod recitation;

pub(crate) use office::{Standing, class_standings, group_unit_json};
pub(crate) use json::{absences_json, map_json, print_document, report_json};
pub(crate) use recitation::{correct_json, href as recitation_href, options_json, practice_json, record_json, sheet_json, void_json};

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::progress::{self, Entry, Refusal};
use domain::progress::{self as rules, Interval, Kind, Lesson, LessonError, warsh};
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use periods::{Nav, Periods, Results};

use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, Empty, Filter, ListDef, ListState, Row};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, display_name, home_path};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::{Cell, Stat, Tab, TableRow};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::attendance_ui::allow_action;
use crate::web::students::common::{chrome, date_cfg};
use crate::web::{listing, no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let staff = "/s/{slug}/{role}/students/{student_id}/progress";
    Router::new()
        .route(staff, get(staff_page))
        .route("/s/{slug}/{role}/family/progress/{student_id}", get(family_page))
        .route(&format!("{staff}/lessons"), post(save_lesson))
        .route(&format!("{staff}/lessons/print"), post(lessons_print))
        .route("/s/{slug}/{role}/family/progress/{student_id}/lessons/print", post(lessons_print))
        .route(&format!("{staff}/absences/print"), post(absences_print))
        .route("/s/{slug}/{role}/family/progress/{student_id}/absences/print", post(absences_print))
        .route(&format!("{staff}/lessons/{{lesson_id}}/void"), post(void_lesson))
        .route(&format!("{staff}/practice"), post(add_practice))
        .route(&format!("{staff}/note"), post(save_note))
        .route(&format!("{staff}/absences"), get(staff_absences))
        .route("/s/{slug}/{role}/family/progress/{student_id}/absences", get(family_absences))
        .merge(maps::routes())
        .merge(office::routes())
        .merge(homework::routes())
        .merge(goals::routes())
        .merge(recitation::routes())
}

/// The four destinations of a pupil's progress (FR-014). `map` builds the address of a map, so the maps
/// keep their place when switching; `period` keeps the chosen one (FR-015).
fn destinations(tr: Translator, base: &str, attendance: bool, current: &str, period: &str, map: impl Fn(maps::Map) -> String) -> Vec<Tab> {
    let kept = |path: String| if period.is_empty() { path } else { format!("{path}?{period}") };
    [
        ("", "progress-report", kept(base.to_string())),
        ("absences", "progress-absence", kept(format!("{base}/absences"))),
        ("memorization", "progress-map-memorization", map(maps::Map::Memorization)),
        ("repetition", "progress-map-repetition", map(maps::Map::Repetition)),
    ]
    .into_iter()
    .filter(|(path, _, _)| attendance || *path != "absences")
    .map(|(path, key, href)| Tab { label: tr.t(key), href, selected: path == current, badge: String::new() })
    .collect()
}

fn map_links(base: &str, period: String) -> impl Fn(maps::Map) -> String + '_ {
    move |m| if period.is_empty() { format!("{base}/{}", m.path()) } else { format!("{base}/{}?{period}", m.path()) }
}

fn surah_name(surah: u32) -> &'static str {
    warsh::SURAH_NAMES.get(surah.saturating_sub(1) as usize).copied().unwrap_or_default()
}

/// The page of a pupil's progress for this role.
pub(crate) fn href(actor_slug: &str, role: Role, student: Uuid) -> String {
    let rest = match role {
        Role::Guardian => format!("/{}/family/progress/{student}", role.as_str()),
        _ => format!("/{}/students/{student}/progress", role.as_str()),
    };
    school_path(actor_slug, format_args!("{rest}"))
}

/// Where a pupil's page goes back to: the group it was opened from (FR-037), or Home.
fn back(actor: &Actor, group: Option<Uuid>) -> String {
    let role = actor.role.as_str();
    match (actor.role, group) {
        (Role::Teacher, Some(group)) => school_path(&actor.school.slug, format_args!("/{role}/groups/{group}")),
        (Role::Director | Role::Administrator, Some(group)) => school_path(&actor.school.slug, format_args!("/{role}/office/groups/{group}")),
        _ => home_path(&actor.school.slug, actor.role),
    }
}

fn student_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("student_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn may(req: &Request<'_>, action: Action, student: Uuid) -> bool {
    let resource = Resource::Student { school_id: req.actor.school_id, student_id: student };
    allow_action(req, action, &resource, req.actor.school.today).await
}

/// Who the page is about, once the reader is known to be allowed.
struct Subject {
    id: Uuid,
    name: String,
    /// A guardian sees the absences only on a link that receives attendance.
    attendance: bool,
}

async fn subject(req: &Request<'_>, auth: &Auth, student: Uuid) -> Result<Subject, Problem> {
    let forbidden = || auth.problem(ProblemCode::Forbidden);
    let (record, attendance) = if req.actor.role == Role::Guardian {
        // The link and the record in one statement (002).
        match crate::family::load_child(req, student).await.map_err(|e| auth.internal(e))? {
            Ok(child) => (child.record, child.attendance),
            Err(_) => return Err(forbidden()),
        }
    } else {
        if !may(req, Action::ViewProgress, student).await {
            return Err(forbidden());
        }
        let record = db::students::get(&req.tx, student).await.map_err(|e| auth.internal(e))?;
        (record.ok_or_else(|| auth.problem(ProblemCode::NotFound))?, true)
    };
    let name = display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    Ok(Subject { id: student, name, attendance })
}

/// What a lesson form holds, as typed.
#[derive(Default)]
struct Values {
    date: String,
    kind: String,
    page: String,
    surah: String,
    from: String,
    to: String,
    mark: String,
    errors: String,
    prompts: String,
    target: String,
    reason: String,
    /// `from-to` in positions: a passage picked from a map, or one the other fields cannot say.
    passage: String,
}

type Errors = BTreeMap<&'static str, &'static str>;

impl Values {
    fn of(form: &Form) -> Values {
        Values {
            date: form.text("date"),
            kind: form.text("kind"),
            page: form.text("page"),
            surah: form.text("surah"),
            from: form.text("from"),
            to: form.text("to"),
            mark: form.text("mark"),
            errors: form.text("errors"),
            prompts: form.text("prompts"),
            target: form.text("target"),
            reason: form.text("reason"),
            passage: form.text("passage"),
        }
    }

    fn blank(today: NaiveDate) -> Values {
        Values { date: today.to_string(), kind: Kind::New.as_str().into(), ..Values::default() }
    }

    fn saved(l: &Lesson) -> Values {
        let (first, last) = rules::ends(l.passage);
        let page = rules::as_page(l.passage);
        // A page, or whole verses of one surah, have fields; anything else keeps its positions.
        let typed = page.is_some() || (first.surah == last.surah && !first.partial && !last.partial);
        let verse = |v: u32| if page.is_some() || !typed { String::new() } else { v.to_string() };
        Values {
            date: l.taught_on.to_string(),
            kind: l.kind.as_str().into(),
            page: page.map(|p| p.to_string()).unwrap_or_default(),
            surah: verse(first.surah),
            from: verse(first.verse),
            to: verse(last.verse),
            mark: l.mark.map(|m| m.to_string()).unwrap_or_default(),
            errors: l.errors.to_string(),
            prompts: l.prompts.to_string(),
            target: l.target.to_string(),
            reason: String::new(),
            passage: if typed { String::new() } else { positions(l.passage) },
        }
    }

    /// The validated lesson, or the message key of each refused field.
    fn check(&self, today: NaiveDate) -> Result<Lesson, Errors> {
        let mut errors = Errors::new();
        let number = |raw: &str| arabic::digits::fold_digits(raw.trim()).parse::<u32>().ok();
        // A blank count is none; anything else must be a number.
        let mut count = |field: &'static str, raw: &str, key: &'static str| {
            if raw.is_empty() {
                return 0;
            }
            number(raw).unwrap_or_else(|| {
                errors.insert(field, key);
                0
            })
        };
        let slips = count("errors", &self.errors, "progress-error-slips");
        let prompts = count("prompts", &self.prompts, "progress-error-slips");
        let target = count("target", &self.target, "progress-error-target");
        let mark = if self.mark.is_empty() {
            None
        } else {
            let mark = number(&self.mark);
            if mark.is_none() {
                errors.insert("mark", "progress-error-mark");
            }
            mark
        };
        // A page or a surah with its verses, never both.
        let by_verses = !(self.surah.is_empty() && self.from.is_empty() && self.to.is_empty());
        let passage = match (self.page.is_empty(), by_verses) {
            _ if !self.passage.is_empty() => picked(&self.passage).filter(|_| self.page.is_empty() && !by_verses),
            (false, false) => number(&self.page).and_then(rules::page),
            (true, true) => match (number(&self.surah), number(&self.from), number(&self.to)) {
                (Some(s), Some(a), Some(b)) => rules::verses(s, a, b),
                _ => None,
            },
            _ => None,
        };
        if passage.is_none() {
            errors.insert("page", "progress-error-passage");
        }
        let date = self.date.parse::<NaiveDate>().ok();
        if date.is_none() {
            errors.insert("date", "progress-error-date");
        }
        let kind = Kind::parse(&self.kind);
        if kind.is_none() {
            errors.insert("kind", "progress-error-kind");
        }
        let (Some(passage), Some(taught_on), Some(kind)) = (passage, date, kind) else { return Err(errors) };
        let lesson = Lesson { passage, taught_on, kind, mark, errors: slips, prompts, target };
        if let Err(e) = lesson.validate(today) {
            let (field, key) = match e {
                LessonError::Passage => ("page", "progress-error-passage"),
                LessonError::Future => ("date", "progress-error-date"),
                LessonError::Mark => ("mark", "progress-error-mark"),
                LessonError::Errors => ("errors", "progress-error-slips"),
                LessonError::Prompts => ("prompts", "progress-error-slips"),
                LessonError::Target => ("target", "progress-error-target"),
            };
            errors.insert(field, key);
        }
        if errors.is_empty() { Ok(lesson) } else { Err(errors) }
    }
}

/// A passage sent as `from-to`: only one a teacher could pick.
fn picked(raw: &str) -> Option<Interval> {
    let (from, to) = raw.split_once('-')?;
    let passage = Interval { from: from.parse().ok()?, to: to.parse().ok()? };
    rules::is_passage(passage).then_some(passage)
}

/// The same positions `picked` reads.
fn positions(passage: Interval) -> String {
    format!("{}-{}", passage.from, passage.to)
}

fn reason_ok(reason: &str) -> bool {
    (3..=rules::MAX_REASON).contains(&reason.chars().count())
}

/// A message with its limits as arguments, so the numbers follow the school's digits.
fn limited(tr: Translator, key: &str) -> String {
    let (min, max) = match key {
        "progress-mark" | "progress-error-mark" => (0, rules::MAX_MARK),
        "progress-error-slips" => (0, rules::MAX_SLIPS),
        "progress-error-target" => (0, rules::MAX_REPETITIONS),
        "progress-error-note-long" => (0, u32::try_from(rules::MAX_NOTE).unwrap_or(u32::MAX)),
        "progress-error-reason" => (3, u32::try_from(rules::MAX_REASON).unwrap_or(u32::MAX)),
        _ => return tr.t(key),
    };
    tr.t_args(key, &Args::new().num("min", min.into()).num("max", max.into()))
}

/// The passage in words: «صفحة ٥٦٢ · الملك ١ – ١٢».
pub(crate) fn passage_text(tr: Translator, fmt: &SchoolFormat, passage: Interval) -> String {
    let range = verses_text(tr, fmt, passage);
    match rules::as_page(passage) {
        Some(page) => tr.t_args("progress-passage-page", &Args::new().str("page", fmt.digits(&page.to_string())).str("range", range)),
        None => range,
    }
}

/// A passage by its surahs and verses alone, where the page is already shown beside it.
fn verses_text(tr: Translator, fmt: &SchoolFormat, passage: Interval) -> String {
    let (first, last) = rules::ends(passage);
    let name = surah_name;
    let verse = |v: u32| fmt.digits(&v.to_string());
    // A boundary inside a verse is labelled (FR-019).
    let end = |v: rules::Verse, key: &str| match v.partial {
        true => tr.t_args(key, &Args::new().str("verse", verse(v.verse))),
        false => verse(v.verse),
    };
    let args = Args::new().str("surah", name(first.surah)).str("from", end(first, "progress-verse-rest")).str("to", end(last, "progress-verse-start"));
    let one = first.verse == last.verse && !first.partial && !last.partial;
    match (first.surah == last.surah, one) {
        (true, true) => tr.t_args("progress-verse-one", &args),
        (true, false) => tr.t_args("progress-verse-range", &args),
        (false, _) => tr.t_args("progress-verse-across", &args.str("other", name(last.surah))),
    }
}

/// The message of each refused field.
struct Messages(HashMap<&'static str, String>);

impl Messages {
    fn get(&self, field: &str) -> String {
        self.0.get(field).cloned().unwrap_or_default()
    }
}

struct Selected {
    id: Uuid,
    passage: String,
    practice_count: String,
    practice_date: String,
    practice_reason: String,
    void_action: String,
    /// A zero target is unassigned: there is nothing to practise.
    assigned: bool,
    done: String,
}

/// One result at the head of the page: short, with an optional second line (FR-010).
struct Tile {
    label: String,
    value: String,
    detail: String,
    href: String,
}

#[derive(Template)]
#[template(path = "progress/report.html")]
#[allow(dead_code)]
struct ReportPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    period: Nav,
    notice: Option<String>,
    stats: Vec<Stat>,
    office_desktop: bool,
    absence_counts: Vec<(String, String)>,
    /// The three results with the page each one opens.
    hero: Vec<Tile>,
    /// `(label, this period, the one before)`.
    compare: Vec<(String, String, String)>,
    initial: String,
    lessons_count: String,
    previous_label: String,
    previous_stats: Vec<Stat>,
    print_href: String,
    note: Option<progress::Note>,
    can_write_note: bool,
    note_action: String,
    note_open: bool,
    /// `(feedback, home activity)` of the note form.
    note_typed: (String, String),
    digits_style: &'static str,
    /// The newest 100, for the apps.
    rows: Vec<TableRow>,
    /// The lessons of `rows`, in the same order.
    entries: Vec<Entry>,
    list: DataView,
    can_record: bool,
    lessons_action: String,
    practice_action: String,
    page_href: String,
    selected: Option<Selected>,
    form: Values,
    date_cfg: DateCfg,
    kinds: Vec<Choice>,
    surahs: Vec<Choice>,
    mark_label: String,
    errors: Messages,
    open: bool,
    tabs: Vec<Tab>,
    goals: goals::Section,
    /// One line per subject of the period's homework, and what is still owed (029 FR-002).
    subjects: Vec<String>,
    owed: Vec<String>,
    unit_label: String,
    /// The passage of the open form, when it was picked rather than typed.
    picked: String,
    period_json: serde_json::Value,
    attendance: bool,
    goal_bars: Vec<(String, u32, u32)>,
}

/// What a refused POST gives back to the page.
#[derive(Default)]
struct Typed {
    form: Option<Values>,
    /// `(count, date, reason)` of the practice form.
    practice: Option<(String, String, String)>,
    /// `(feedback, home activity)` of the note form.
    note: Option<(String, String)>,
    errors: Errors,
}

/// Two lists of a pupil's pages: the period (`period`, `on`) stays in their state, without a field.
const LESSONS: ListDef<'static> = ListDef { views: &[], filters: &["period", "on", "date", "group"], aliases: &[] };
const ABSENCES: ListDef<'static> = ListDef { views: &[], filters: &["period", "on", "group"], aliases: &[] };

fn state_of(def: ListDef<'_>, query: &HashMap<String, String>) -> ListState {
    ListState::parse(def, query.iter().map(|(k, v)| (k.as_str(), v.as_str())))
}

/// The recitations of the period, or of one day of it, newest first. An assigned teacher's rows open.
fn lesson_list(tr: Translator, fmt: &SchoolFormat, base: &str, query: &HashMap<String, String>, lessons: &[(Uuid, NaiveDate, TableRow)]) -> DataView {
    let state = state_of(LESSONS, query);
    let day = state.filter("date").parse::<NaiveDate>().ok();
    let clear = state.without(base, "date");
    let mut list = listing::empty_list(tr, "lessons", tr.t("progress-lessons"), base.to_string(), &state, tr.t("progress-empty"));
    list.print = format!("{base}/lessons/print");
    list.empty = if day.is_some() { Empty { action_href: clear.clone(), ..list.empty } } else { Empty { title: tr.t("progress-empty"), ..Empty::default() } };
    list.clear_href.clone_from(&clear);
    list.filters = vec![Filter { name: "date".into(), label: tr.t("progress-date"), date: true, value: day.map(|d| d.to_string()).unwrap_or_default(), remove_href: clear, ..Filter::default() }];
    list.filters.iter_mut().for_each(|f| f.write_day(fmt));
    list.columns = [("passage", "progress-passage", 0), ("date", "progress-date", 16), ("kind", "progress-kind", 14), ("mark", "progress-mark-short", 12), ("slips", "progress-slips", 18), ("repetition", "progress-repetition", 14)]
        .map(|(key, label, width)| listing::column(tr, key, label, width))
        .into();
    list.rows = lessons
        .iter()
        .filter(|(_, on, _)| day.is_none_or(|d| d == *on))
        .map(|(id, _, row)| {
            let mut cells: Vec<Cell> = row.cells.iter().map(|c| Cell::plain(c.text.clone())).collect();
            if !row.cells[0].chip_label.is_empty() {
                cells[0].text = format!("{} · {}", cells[0].text, row.cells[0].chip_label);
            }
            Row {
                id: id.to_string(),
                name: cells[0].text.clone(),
                href: row.cells[0].href.clone(),
                second: format!("{} · {} · {}", cells[1].text, cells[2].text, cells[3].text),
                cells,
                ..Row::default()
            }
        })
        .collect();
    list
}

async fn lessons_print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path(params): Path<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    print_lessons(auth, &db, &services, student, &Form::parse(&body)).await
}

/// The document of a pupil's recitations, for the web and the API, for whoever may read the page.
pub(crate) async fn print_lessons(auth: Auth, db: &Db, services: &Services, student: Uuid, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let subject = subject(&req, &auth, student).await?;
    let query: HashMap<String, String> = form.pairs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let (page, _) = report(&req, &auth, subject, None, None, Typed::default(), &query).await?;
    listing::print_about(req, &auth, services, &format!("{} · {}", page.title, page.period.label), page.list, &state_of(LESSONS, &query), ("lessons", "progress-lessons"), form).await
}

async fn absences_print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path(params): Path<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    print_absences(auth, &db, &services, student, &Form::parse(&body)).await
}

/// The document of a pupil's missed days, for the web and the API; refused as the page is.
pub(crate) async fn print_absences(auth: Auth, db: &Db, services: &Services, student: Uuid, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let subject = subject(&req, &auth, student).await?;
    let query: HashMap<String, String> = form.pairs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let page = absences_page(&req, &auth, subject, &query).await?;
    listing::print_about(req, &auth, services, &format!("{} · {}", page.title, page.period.label), page.list, &state_of(ABSENCES, &query), ("absences", "progress-absent-days"), form).await
}

async fn respond(
    req: &Request<'_>,
    auth: &Auth,
    subject: Subject,
    lesson: Option<Uuid>,
    notice: Option<&str>,
    typed: Typed,
    query: &HashMap<String, String>,
) -> Result<Response, Problem> {
    let (mut page, status) = report(req, auth, subject, lesson, notice, typed, query).await?;
    page.list = listing::paged(page.list, &state_of(LESSONS, query), &SchoolFormat::new(&req.actor.school, page.tr));
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// The report page, before it is rendered: the web shows it, the apps read it as JSON (FR-031).
async fn report(
    req: &Request<'_>,
    auth: &Auth,
    subject: Subject,
    lesson: Option<Uuid>,
    notice: Option<&str>,
    typed: Typed,
    query: &HashMap<String, String>,
) -> Result<(ReportPage, StatusCode), Problem> {
    let actor: &Actor = &req.actor;
    let today = actor.school.today;
    let (tr, layout, shell) = chrome(req, auth, &subject.name).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let can_record = actor.role == Role::Teacher;
    let digits = |n: u32| fmt.digits(&n.to_string());

    let periods = Periods::load(req, tr, &fmt, query).await.map_err(|e| auth.internal(e))?;
    let both = periods.both();
    let records = progress::results_of(&req.tx, &[subject.id], both.from, both.to).await.map_err(|e| auth.internal(e))?;
    let entries: Vec<Entry> = records.lessons.into_iter().map(|(_, e)| e).collect();
    let results = |range| Results::of(entries.iter(), records.days.iter().map(|d| (d.1, d.2)), records.deduction, range);
    let shown = periods.range();
    let current = results(shown);
    let stats = current.stats(tr, &fmt, subject.attendance);
    let absence_counts = if subject.attendance {
        [("progress-unexcused", current.unexcused), ("progress-excused", current.excused), ("progress-deducted", current.deducted)]
            .into_iter().map(|(key, value)| (tr.t(key), digits(value))).collect()
    } else {
        Vec::new()
    };
    let (previous_label, previous_stats) = periods.previous.as_ref().map_or_else(Default::default, |p| {
        (tr.t_args("progress-period-before", &Args::new().str("period", p.label.clone())), results(p.range).stats(tr, &fmt, subject.attendance))
    });
    let note = progress::note(&req.tx, subject.id, &periods.terms_within()).await.map_err(|e| auth.internal(e))?;
    // A note is written for the term that is running.
    let can_write_note = can_record && periods.term_today().is_some();

    let earned = goals::load(req, &subject, &periods, &entries, &records.days).await.map_err(|e| auth.internal(e))?;
    let can_set_goals = may(req, Action::SetProgressGoals, subject.id).await;
    let section = goals::section(tr, &fmt, &earned, &periods, &href(&actor.school.slug, actor.role, subject.id), can_set_goals);
    let earned_bars = section.bars.clone();
    let (subjects, owed) = homework_lines(tr, &fmt, records.homework.iter().filter(|h| shown.contains(h.due_on)), today);
    let page_href = href(&actor.school.slug, actor.role, subject.id);
    let in_group = periods.group.map(|g| format!("&group={g}")).unwrap_or_default();
    let all: Vec<(Uuid, NaiveDate, TableRow)> = entries
        .iter()
        .filter(|e| shown.contains(e.lesson.taught_on))
        .map(|e| {
            let l = &e.lesson;
            let passage = passage_text(tr, &fmt, l.passage);
            let passage = match can_record {
                true => Cell::link(passage, format!("{page_href}?lesson={}{in_group}", e.root_id)),
                false => Cell::plain(passage),
            };
            let repetitions = match l.target {
                0 => tr.t("progress-unassigned"),
                _ => tr.t_args("progress-repeat-value", &Args::new().str("done", digits(e.done)).str("target", digits(l.target))),
            };
            let row = TableRow {
                cells: vec![
                    Cell {
                        chip_kind: if e.corrected { "neutral".into() } else { String::new() },
                        chip_label: if e.corrected { tr.t("progress-corrected") } else { String::new() },
                        ..passage
                    },
                    Cell::plain(fmt.date(l.taught_on)),
                    Cell::plain(tr.t(&format!("progress-kind-{}", l.kind.as_str()))),
                    Cell::plain(l.mark.map_or_else(|| tr.t("progress-no-mark"), digits)),
                    Cell::plain(tr.t_args("progress-slips-value", &Args::new().str("errors", digits(l.errors)).str("prompts", digits(l.prompts)))),
                    Cell::plain(repetitions),
                ],
                ..TableRow::default()
            };
            (e.root_id, l.taught_on, row)
        })
        .collect();
    let list = lesson_list(tr, &fmt, &page_href, query, &all);
    let rows: Vec<TableRow> = all.into_iter().take(100).map(|(_, _, row)| row).collect();

    let selected_entry = lesson.filter(|_| can_record).and_then(|id| entries.iter().find(|e| e.root_id == id));
    let (practice_count, practice_date, practice_reason) = typed.practice.unwrap_or_else(|| (String::new(), today.to_string(), String::new()));
    let selected = selected_entry.map(|e| Selected {
        id: e.root_id,
        passage: passage_text(tr, &fmt, e.lesson.passage),
        practice_count,
        practice_date,
        practice_reason,
        void_action: format!("{page_href}/lessons/{}/void", e.root_id),
        assigned: e.lesson.target > 0,
        done: tr.t_args("progress-repeat-value", &Args::new().str("done", digits(e.done)).str("target", digits(e.lesson.target))),
    });
    let preference = progress::preference(&req.tx, subject.id).await.map_err(|e| auth.internal(e))?;
    let open = typed.form.is_some() && selected.is_none();
    let status = if typed.errors.is_empty() { StatusCode::OK } else { StatusCode::UNPROCESSABLE_ENTITY };
    let form = typed.form.unwrap_or_else(|| selected_entry.map_or_else(|| Values::blank(today), |e| Values::saved(&e.lesson)));
    let picked_passage = picked(&form.passage).map(|p| passage_text(tr, &fmt, p)).unwrap_or_default();
    let mut surahs = vec![Choice::new("", tr.t("progress-surah-none"))];
    if can_record {
        surahs.extend((1..=rules::SURAHS).zip(warsh::SURAH_NAMES).map(|(n, name)| Choice::new(n.to_string(), format!("{} · {name}", digits(n)))));
    }
    let tabs = destinations(tr, &page_href, subject.attendance, "", &periods.query(), map_links(&page_href, periods.query()));
    // The destinations after the report are, in order, those of the results.
    let mut hero: Vec<Tile> =
        stats.iter().zip(tabs.iter().skip(1)).map(|(s, t)| Tile { label: s.label.clone(), value: s.value.clone(), detail: String::new(), href: t.href.clone() }).collect();
    if let Some(tile) = hero.first_mut().filter(|_| subject.attendance) {
        (tile.value, tile.detail) = current.absence_tile(tr, &fmt);
    }
    let here = periods.group.map_or_else(|| page_href.clone(), |g| format!("{page_href}?group={g}"));
    let compare = stats.iter().zip(&previous_stats).map(|(s, p)| (s.label.clone(), s.value.clone(), p.value.clone())).collect();
    let lessons_count = digits(u32::try_from(rows.len()).unwrap_or(0));
    let page = ReportPage {
        office_desktop: matches!(actor.role, Role::Director | Role::Administrator),
        absence_counts,
        hero,
        compare,
        lessons_count,
        initial: subject.name.chars().next().map(String::from).unwrap_or_default(),
        layout,
        tr,
        shell,
        title: subject.name.clone(),
        actions: Vec::new(),
        back_href: if selected.is_some() { here.clone() } else { back(actor, periods.group) },
        tabs,
        period: Nav::new(&periods, tr, &page_href),
        previous_label,
        previous_stats,
        print_href: match periods.query() {
            q if q.is_empty() => format!("{page_href}/print"),
            q => format!("{page_href}/print?{q}"),
        },
        note_action: format!("{page_href}/note"),
        note_open: typed.note.is_some(),
        note_typed: typed.note.unwrap_or_else(|| note.as_ref().map(|n| (n.feedback.clone(), n.home_activity.clone())).unwrap_or_default()),
        note,
        can_write_note,
        digits_style: fmt.digits.code(),
        unit_label: match preference {
            Some(c) => tr.t_args("progress-unit-current", &Args::new().str("unit", maps::unit_name(tr, &fmt, c.preference))),
            None => tr.t("progress-unit-missing"),
        },
        picked: picked_passage,
        notice: notice.map(|key| tr.t(key)),
        goals: section,
        subjects,
        owed,
        stats,
        rows,
        list,
        can_record,
        lessons_action: format!("{page_href}/lessons"),
        practice_action: format!("{page_href}/practice"),
        page_href: here,
        entries: entries.iter().filter(|e| shown.contains(e.lesson.taught_on)).take(100).cloned().collect(),
        selected,
        form,
        date_cfg: date_cfg(actor, tr),
        kinds: Kind::ALL.map(|k| Choice::new(k.as_str(), tr.t(&format!("progress-kind-{}", k.as_str())))).to_vec(),
        surahs,
        mark_label: limited(tr, "progress-mark"),
        errors: Messages(typed.errors.into_iter().map(|(field, key)| (field, limited(tr, key))).collect()),
        open,
        period_json: periods.json(),
        attendance: subject.attendance,
        goal_bars: earned_bars,
    };
    Ok((page, status))
}

/// «subject: handed in N of M» per subject, and one line per outstanding exercise (FR-027).
fn homework_lines<'a>(
    tr: Translator,
    fmt: &SchoolFormat,
    homework: impl Iterator<Item = &'a progress::Homework>,
    today: NaiveDate,
) -> (Vec<String>, Vec<String>) {
    let digits = |n: u32| fmt.digits(&n.to_string());
    let mut counts: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    let mut owed = Vec::new();
    for h in homework {
        let count = counts.entry(&h.subject).or_default();
        count.1 += 1;
        count.0 += u32::from(h.received);
        if rules::outstanding(h.due_on, today, h.received) {
            owed.push(format!("{} · {} · {}", h.title, h.subject, fmt.date(h.due_on)));
        }
    }
    let subjects = counts
        .into_iter()
        .map(|(name, (done, all))| {
            tr.t_args("progress-subject-count", &Args::new().str("subject", name.to_string()).str("done", digits(done)).str("all", digits(all)))
        })
        .collect();
    (subjects, owed)
}

async fn show(auth: Auth, db: Db, params: HashMap<String, String>, query: HashMap<String, String>, headers: HeaderMap, family: bool) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // The apps have one address for both.
    if family != (req.actor.role == Role::Guardian) && !headers.contains_key(listing::ROWS) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let subject = subject(&req, &auth, student).await?;
    let lesson = query.get("lesson").and_then(|l| Uuid::parse_str(l).ok());
    let notice = match query.get("notice").map(String::as_str) {
        Some("recorded") => Some("progress-notice-recorded"),
        Some("corrected") => Some("progress-notice-corrected"),
        Some("voided") => Some("progress-notice-voided"),
        Some("practised") => Some("progress-notice-practised"),
        Some("noted") => Some("progress-notice-noted"),
        Some("goals") => Some("progress-notice-goals"),
        _ => None,
    };
    // «Record» on a map opens the form with its passage (FR-018).
    let form = query.get("passage").filter(|p| picked(p).is_some()).map(|p| {
        let mut values = Values::blank(req.actor.school.today);
        values.passage.clone_from(p);
        values
    });
    let (mut page, status) = report(&req, &auth, subject, lesson, notice, Typed { form, ..Typed::default() }, &query).await?;
    page.list = listing::paged(page.list, &state_of(LESSONS, &query), &SchoolFormat::new(&req.actor.school, page.tr));
    if listing::wants_list(&headers) {
        return listing::fragment(page.list, &headers);
    }
    Ok(no_store(render(status, &page, &headers)?))
}

async fn absences(auth: Auth, db: Db, params: HashMap<String, String>, query: HashMap<String, String>, headers: HeaderMap, family: bool) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // The apps have one address for both.
    if family != (req.actor.role == Role::Guardian) && !headers.contains_key(listing::ROWS) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let subject = subject(&req, &auth, student).await?;
    let mut page = absences_page(&req, &auth, subject, &query).await?;
    page.list = listing::paged(page.list, &state_of(ABSENCES, &query), &SchoolFormat::new(&req.actor.school, page.tr));
    if listing::wants_list(&headers) {
        return listing::fragment(page.list, &headers);
    }
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn absences_page(req: &Request<'_>, auth: &Auth, subject: Subject, query: &HashMap<String, String>) -> Result<AbsencesPage, Problem> {
    let (req, auth) = (req, auth);
    if !subject.attendance {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let actor = &req.actor;
    let (tr, layout, shell) = chrome(req, auth, &subject.name).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let periods = Periods::load(req, tr, &fmt, query).await.map_err(|e| auth.internal(e))?;
    let range = periods.range();
    let days = progress::absences(&req.tx, subject.id, range.from, range.to).await.map_err(|e| auth.internal(e))?;
    let base = href(&actor.school.slug, actor.role, subject.id);
    let per_day = progress::results_of(&req.tx, &[subject.id], range.from, range.to).await.map_err(|e| auth.internal(e))?.deduction;
    let results = Results::of(std::iter::empty(), days.iter().copied(), per_day, range);
    let digits = |n: u32| fmt.digits(&n.to_string());
    let page = AbsencesPage {
        counts: [("progress-excused", results.excused), ("progress-unexcused", results.unexcused), ("progress-deducted", results.deducted)]
            .map(|(key, n)| (tr.t(key), digits(n))),
        layout,
        tr,
        shell,
        title: subject.name.clone(),
        actions: Vec::new(),
        back_href: back(actor, periods.group),
        tabs: destinations(tr, &base, true, "absences", &periods.query(), map_links(&base, periods.query())),
        period: Nav::new(&periods, tr, &format!("{base}/absences")),
        list: {
            let base = format!("{base}/absences");
            let mut list = listing::empty_list(tr, "absences", tr.t("progress-absent-days"), base, &state_of(ABSENCES, query), String::new());
            list.empty = Empty { title: tr.t("progress-no-absence"), ..Empty::default() };
            list.columns = vec![listing::column(tr, "date", "progress-date", 0), listing::column(tr, "status", "ui-col-status", 40)];
            list.rows = days
                .iter()
                .rev()
                .map(|(day, excused)| {
                    let (date, status) = (fmt.date(*day), tr.t(if *excused { "progress-excused" } else { "progress-unexcused" }));
                    Row { id: listing::dated_id(*day, None, 0).to_string(), name: date.clone(), second: status.clone(), cells: vec![Cell::plain(date), Cell::plain(status)], ..Row::default() }
                })
                .collect();
            list
        },
        excused: days.iter().map(|d| d.1).rev().collect(),
        days: dated(tr, &fmt, days),
        period_json: periods.json(),
    };
    Ok(page)
}

/// The missed days in words, the latest first.
fn dated(tr: Translator, fmt: &SchoolFormat, days: Vec<(NaiveDate, bool)>) -> Vec<(String, String)> {
    days.into_iter().rev().map(|(day, excused)| (fmt.date(day), tr.t(if excused { "progress-excused" } else { "progress-unexcused" }))).collect()
}

#[derive(Template)]
#[template(path = "progress/absences.html")]
#[allow(dead_code)]
struct AbsencesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    tabs: Vec<Tab>,
    period: Nav,
    list: DataView,
    days: Vec<(String, String)>,
    /// Whether each of `days` was excused, in the same order.
    excused: Vec<bool>,
    counts: [(String, String); 3],
    period_json: serde_json::Value,
}

pub(crate) async fn staff_absences(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    absences(auth, db, params, query, headers, false).await
}

async fn family_absences(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    absences(auth, db, params, query, headers, true).await
}

pub(crate) async fn staff_page(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    show(auth, db, params, query, headers, false).await
}

async fn family_page(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    show(auth, db, params, query, headers, true).await
}

/// A write asks `RecordProgress` again, at today's date (FR-021).
async fn recorder(req: &Request<'_>, auth: &Auth, student: Uuid) -> Result<(), Problem> {
    if may(req, Action::RecordProgress, student).await { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// The field a refusal belongs to, or the problem page it is.
fn refused(auth: &Auth, refusal: Refusal) -> Result<Errors, Problem> {
    let (field, key) = match refusal {
        Refusal::Absent => ("date", "progress-error-absent"),
        Refusal::OutOfTarget => ("count", "progress-error-count"),
        Refusal::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        Refusal::Reused => return Err(auth.problem(ProblemCode::InboxKeyReused)),
        Refusal::Db(e) => return Err(auth.internal(e)),
    };
    Ok(Errors::from([(field, key)]))
}

fn done(req: &Request<'_>, student: Uuid, notice: &str) -> String {
    format!("{}?notice={notice}", href(&req.actor.school.slug, req.actor.role, student))
}

/// The period a map's form was posted from, checked, to go back to it.
fn kept_period(form: &Form) -> String {
    let kind = rules::PeriodKind::parse(&form.text("period"));
    let on = form.text("on").parse::<NaiveDate>().ok();
    match (kind, on) {
        (Some(kind), Some(on)) => format!("&period={}&on={on}", kind.as_str()),
        _ => String::new(),
    }
}

/// What a write stored (`true`) or found already stored, or the message key of each refused field.
type Stored = Result<Result<bool, Errors>, Problem>;

/// Records a lesson, or corrects `root`: the forms, the class sheet and the apps all end here.
async fn store_lesson(req: &Request<'_>, auth: &Auth, id: Uuid, student: Uuid, root: Option<Uuid>, values: &Values) -> Stored {
    let mut checked = values.check(req.actor.school.today);
    if root.is_some() && !reason_ok(&values.reason) {
        let mut errors = checked.err().unwrap_or_default();
        errors.insert("reason", "progress-error-reason");
        checked = Err(errors);
    }
    let lesson = match checked {
        Ok(lesson) => lesson,
        Err(errors) => return Ok(Err(errors)),
    };
    let saved = match root {
        Some(root) => progress::correct(req, id, student, root, &lesson, &values.reason).await,
        None => progress::record(req, id, student, &lesson).await,
    };
    saved.map_or_else(|refusal| refused(auth, refusal).map(Err), |new| Ok(Ok(new)))
}

async fn store_void(req: &Request<'_>, auth: &Auth, id: Uuid, student: Uuid, root: Uuid, reason: &str) -> Stored {
    if !reason_ok(reason) {
        return Ok(Err(Errors::from([("reason", "progress-error-reason")])));
    }
    progress::void(req, id, student, root, reason).await.map_or_else(|refusal| refused(auth, refusal).map(Err), |new| Ok(Ok(new)))
}

/// `typed` is `(count, date, reason)`.
async fn store_practice(req: &Request<'_>, auth: &Auth, id: Uuid, student: Uuid, root: Uuid, typed: &(String, String, String)) -> Stored {
    let (count, date, reason) = typed;
    let count = arabic::digits::fold_digits(count).parse::<i32>().ok().filter(|c| *c != 0);
    let date = date.parse::<NaiveDate>().ok().filter(|d| *d <= req.actor.school.today);
    let mut errors = Errors::new();
    if count.is_none() {
        errors.insert("count", "progress-error-count");
    }
    if date.is_none() {
        errors.insert("practice-date", "progress-error-date");
    }
    if count.is_some_and(|c| c < 0) && !reason_ok(reason) || reason.chars().count() > rules::MAX_REASON {
        errors.insert("practice-reason", "progress-error-reason");
    }
    let (true, Some(count), Some(date)) = (errors.is_empty(), count, date) else { return Ok(Err(errors)) };
    let why = Some(reason.as_str()).filter(|r| !r.is_empty());
    progress::practise(req, id, student, root, count, date, why).await.map_or_else(|refusal| refused(auth, refusal).map(Err), |new| Ok(Ok(new)))
}

/// Records a lesson, or corrects the one named by the hidden `lesson` field.
async fn save_lesson(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let form = Form::parse(&body);
    let root = match form.optional("lesson") {
        Some(raw) => Some(Uuid::parse_str(&raw).map_err(|_| auth.problem(ProblemCode::NotFound))?),
        None => None,
    };
    let values = Values::of(&form);
    let errors = match store_lesson(&req, &auth, uuid_v7((config.now_ms)()), student, root, &values).await? {
        Err(errors) => errors,
        Ok(_) => {
            let to = done(&req, student, if root.is_some() { "corrected" } else { "recorded" });
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&to));
        }
    };
    let subject = subject(&req, &auth, student).await?;
    respond(&req, &auth, subject, root, None, Typed { form: Some(values), errors, ..Typed::default() }, &auth.filters).await
}

async fn void_lesson(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let root = params.get("lesson_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let reason = Form::parse(&body).text("reason");
    // The dialog asks for three characters; the server checks again.
    if store_void(&req, &auth, uuid_v7((config.now_ms)()), student, root, &reason).await?.is_err() {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let to = done(&req, student, "voided");
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

async fn add_practice(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let form = Form::parse(&body);
    let root = Uuid::parse_str(&form.text("lesson")).map_err(|_| auth.problem(ProblemCode::NotFound))?;
    let typed = (form.text("count"), form.text("date"), form.text("reason"));
    let errors = match store_practice(&req, &auth, uuid_v7((config.now_ms)()), student, root, &typed).await? {
        Err(errors) => errors,
        Ok(_) => {
            // From the repetition map, go back to it; only a number is taken from the form.
            let to = match form.text("back").as_str() {
                "repetition" => {
                    let hizb = form.text("hizb").parse::<u32>().ok().filter(|h| (1..=60).contains(h)).unwrap_or(1);
                    format!("{}/repetition?hizb={hizb}&notice=practised{}", href(&req.actor.school.slug, req.actor.role, student), kept_period(&form))
                }
                _ => done(&req, student, "practised"),
            };
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&to));
        }
    };
    let subject = subject(&req, &auth, student).await?;
    let typed = Typed { practice: Some(typed), errors, ..Typed::default() };
    respond(&req, &auth, subject, Some(root), None, typed, &auth.filters).await
}

/// The teacher's feedback and suggested activity for the running term (FR-028).
async fn save_note(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let form = Form::parse(&body);
    let note = progress::Note { feedback: form.text("feedback"), home_activity: form.text("home_activity") };
    let mut errors = Errors::new();
    for (field, text) in [("feedback", &note.feedback), ("home_activity", &note.home_activity)] {
        // A line break arrives as two characters and counts as one.
        if text.replace("\r\n", "\n").chars().count() > rules::MAX_NOTE {
            errors.insert(field, "progress-error-note-long");
        }
    }
    if note.feedback.is_empty() && note.home_activity.is_empty() {
        errors.insert("feedback", "progress-error-note-empty");
    }
    if !errors.is_empty() {
        let subject = subject(&req, &auth, student).await?;
        let typed = Typed { note: Some((note.feedback, note.home_activity)), errors, ..Typed::default() };
        return respond(&req, &auth, subject, None, None, typed, &auth.filters).await;
    }
    let terms = db::calendar::terms::list(&req.tx).await.map_err(|e| auth.internal(e))?;
    let today = req.actor.school.today;
    let term = terms.iter().find(|t| t.starts_on <= today && today < t.ends_on).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let note = progress::Note { feedback: note.feedback.replace("\r\n", "\n"), home_activity: note.home_activity.replace("\r\n", "\n") };
    progress::write_note(&req, uuid_v7((config.now_ms)()), student, term.id, &note).await.map_err(|e| auth.internal(e))?;
    let to = done(&req, student, "noted");
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
