//! The class recitation sheet and what the apps record (feature 029; FR-031 to FR-036). The sheet, its JSON
//! and every write go through the functions of the pupil's page, so the rules are the same everywhere. One
//! query per source for the whole class, never one per pupil.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Request;
use db::progress;
use domain::attendance::Mark;
use domain::progress::{self as rules, Interval, Kind, Preference, Unit, warsh};
use domain::{Action, Resource};
use i18n::{Args, Translator};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Messages, Stored, Values, limited, maps, passage_text, picked, positions, recorder, store_lesson, store_practice, store_void, surah_name};
use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::attendance_ui::{allow_action, mark_label};
use crate::web::students::common::{chrome, date_cfg};
use crate::web::{no_store, render, see_other};

pub(super) fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/groups/{id}/recitation", get(sheet).post(save))
}

pub(crate) fn href(slug: &str, group: Uuid) -> String {
    school_path(slug, format_args!("/teacher/groups/{group}/recitation"))
}

/// Only a teacher assigned to the group today (FR-021); each write asks again for the pupil.
async fn may_record(req: &Request<'_>, auth: &Auth, group: Uuid) -> Result<(), Problem> {
    let resource = Resource::Group { school_id: req.actor.school_id, group_id: group };
    if allow_action(req, Action::RecordProgress, &resource, req.actor.school.today).await { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// One pupil of the sheet.
struct Pupil {
    id: Uuid,
    name: String,
    /// `None` until someone chooses one.
    preference: Option<Preference>,
    /// Recorded absent on the date, whether or not families see it yet.
    absent: bool,
    suggested: Option<Interval>,
    /// `(lesson, passage, mark)` of the date, newest first.
    recorded: Vec<(Uuid, String, Option<String>)>,
}

struct Class {
    label: String,
    pupils: Vec<Pupil>,
    /// The pupil after the one asked for.
    following: Option<Uuid>,
}

/// The pupils enrolled today, or one of them, with what `date` holds.
async fn class(req: &Request<'_>, auth: &Auth, tr: Translator, fmt: &SchoolFormat, group: Uuid, date: NaiveDate, only: Option<Uuid>) -> Result<Class, Problem> {
    let (row, mut roster) = progress::group_roster(&req.tx, group, req.actor.school.today)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut following = None;
    if let Some(only) = only {
        let at = roster.iter().position(|p| p.student_id == only).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        following = roster.get(at + 1).map(|p| p.student_id);
        roster = vec![roster.swap_remove(at)];
    }
    let ids: Vec<Uuid> = roster.iter().map(|p| p.student_id).collect();
    let (lessons, units, absent) = progress::sheet_of(&req.tx, &ids, date).await.map_err(|e| auth.internal(e))?;
    let mut history: HashMap<Uuid, Vec<_>> = HashMap::new();
    for (student, entry) in &lessons {
        history.entry(*student).or_default().push(entry);
    }
    let pupils = roster
        .into_iter()
        .map(|p| {
            let entries = history.get(&p.student_id).map_or(&[][..], Vec::as_slice);
            let chosen = units.get(&p.student_id).copied();
            let preference = chosen.map(|c| c.preference);
            Pupil {
                id: p.student_id,
                name: p.name,
                preference,
                absent: absent.contains(&p.student_id),
                suggested: chosen.and_then(|c| rules::suggested(entries.iter().map(|e| &e.lesson), c.preference, c.start)),
                recorded: entries
                    .iter()
                    .filter(|e| e.lesson.taught_on == date)
                    .map(|e| (e.root_id, passage_text(tr, fmt, e.lesson.passage), e.lesson.mark.map(|m| mark_text(tr, fmt, m))))
                    .collect(),
            }
        })
        .collect();
    Ok(Class { label: row.label, pupils, following })
}

fn mark_text(tr: Translator, fmt: &SchoolFormat, mark: u32) -> String {
    let digits = |n: u32| fmt.digits(&n.to_string());
    tr.t_args("progress-mark-value", &Args::new().str("mark", digits(mark)).str("max", digits(rules::MAX_MARK)))
}

fn unit_label(tr: Translator, fmt: &SchoolFormat, preference: Option<Preference>) -> String {
    match preference {
        Some(p) => tr.t_args("progress-unit-current", &Args::new().str("unit", maps::unit_name(tr, fmt, p))),
        None => tr.t("progress-unit-missing"),
    }
}

/// The date of the sheet: a missing, unreadable or future one is today.
fn day(raw: &str, today: NaiveDate) -> NaiveDate {
    raw.parse().ok().filter(|d| *d <= today).unwrap_or(today)
}

// ---------------------------------------------------------------------------------------------
// Web

/// One pupil's form on the page.
struct RowView {
    student: Uuid,
    name: String,
    unit: String,
    /// The school's word for a pupil who missed the date; no fields then.
    absent: String,
    recorded: Vec<(Uuid, String, Option<String>)>,
    /// Made with the form: sending it twice records one lesson (FR-035).
    id: Uuid,
    form: Values,
    passage: String,
    previous: bool,
    next: bool,
    /// The page and verse fields are open.
    choosing: bool,
    /// The form comes back as it was sent.
    touched: bool,
    /// Just saved: the next pupil's mark takes the focus.
    saved: bool,
    errors: Messages,
    /// The id was already used for something else.
    warning: String,
}

impl RowView {
    /// Keeps the ids of the fields apart from the other pupils'.
    fn uid(&self) -> String {
        format!("{}-", self.student)
    }

    /// The fields are on show: an absent pupil has none, and what is recorded comes first.
    fn open(&self) -> bool {
        self.fields() && (self.recorded.is_empty() || self.touched)
    }

    /// A pupil marked absent while the form was open keeps what was typed, beside the refusal.
    fn fields(&self) -> bool {
        self.absent.is_empty() || !self.errors.0.is_empty()
    }
}

/// What a POST that saved nothing gives back to its row.
struct Kept {
    id: Uuid,
    form: Values,
    choosing: bool,
    errors: super::Errors,
    warning: String,
}

struct Words<'a> {
    tr: Translator,
    fmt: &'a SchoolFormat,
    absent: String,
    date: NaiveDate,
    now_ms: u64,
}

fn row_view(words: &Words<'_>, p: Pupil, kept: Option<Kept>) -> RowView {
    let (tr, fmt) = (words.tr, words.fmt);
    let touched = kept.is_some();
    let kept = kept.unwrap_or_else(|| Kept {
        id: uuid_v7(words.now_ms),
        form: Values { passage: p.suggested.map(positions).unwrap_or_default(), ..Values::blank(words.date) },
        choosing: false,
        errors: super::Errors::new(),
        warning: String::new(),
    });
    let passage = picked(&kept.form.passage);
    RowView {
        student: p.id,
        name: p.name,
        unit: unit_label(tr, fmt, p.preference),
        absent: if p.absent { words.absent.clone() } else { String::new() },
        recorded: p.recorded,
        id: kept.id,
        passage: passage.map(|i| passage_text(tr, fmt, i)).unwrap_or_default(),
        previous: passage.is_some_and(|i| p.preference.is_some_and(|u| u.before(i).is_some())),
        next: passage.is_some_and(|i| p.preference.is_some_and(|u| u.after(i).is_some())),
        choosing: kept.choosing,
        touched,
        saved: false,
        errors: Messages(kept.errors.into_iter().map(|(field, key)| (field, limited(tr, key))).collect()),
        warning: kept.warning,
        form: kept.form,
    }
}

#[derive(Template)]
#[template(path = "progress/recitation.html")]
#[allow(dead_code)]
struct SheetPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    group: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    action: String,
    date: String,
    date_cfg: DateCfg,
    kinds: Vec<Choice>,
    surahs: Vec<Choice>,
    rows: Vec<RowView>,
}

/// One row alone, for htmx.
#[derive(Template)]
#[template(path = "progress/_recitation_row.html")]
struct RowFragment {
    tr: Translator,
    action: String,
    kinds: Vec<Choice>,
    surahs: Vec<Choice>,
    r: RowView,
}

fn kind_choices(tr: Translator) -> Vec<Choice> {
    Kind::ALL.map(|k| Choice::new(k.as_str(), tr.t(&format!("progress-kind-{}", k.as_str())))).to_vec()
}

fn surah_choices(tr: Translator, fmt: &SchoolFormat) -> Vec<Choice> {
    std::iter::once(Choice::new("", tr.t("progress-surah-none")))
        .chain((1..=rules::SURAHS).map(|n| Choice::new(n.to_string(), format!("{} · {}", fmt.digits(&n.to_string()), surah_name(n)))))
        .collect()
}

async fn page(req: &Request<'_>, auth: &Auth, words: &Words<'_>, group: Uuid, status: StatusCode, mut kept: Option<(Uuid, Kept)>) -> Result<Response, Problem> {
    let actor = &req.actor;
    let class = class(req, auth, words.tr, words.fmt, group, words.date, None).await?;
    let (tr, layout, shell) = chrome(req, auth, &words.tr.t("recitation-title")).await?;
    let rows = class
        .pupils
        .into_iter()
        .map(|p| {
            let kept = kept.take_if(|(student, _)| *student == p.id).map(|(_, kept)| kept);
            row_view(words, p, kept)
        })
        .collect();
    let page = SheetPage {
        layout,
        tr,
        shell,
        title: tr.t("recitation-title"),
        group: class.label,
        actions: Vec::new(),
        back_href: super::back(actor, Some(group)),
        action: href(&actor.school.slug, group),
        date: words.date.to_string(),
        date_cfg: date_cfg(actor, tr),
        kinds: kind_choices(tr),
        surahs: surah_choices(tr, words.fmt),
        rows,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

fn group_of(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params.get(name).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// The school's own word for an absent pupil (004 FR-013).
async fn absent_word(req: &Request<'_>, auth: &Auth, tr: Translator) -> Result<String, Problem> {
    let stored = db::attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?;
    Ok(mark_label(&tr, &stored.settings.mark_labels, Mark::Absent))
}

async fn sheet(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let group = group_of(&auth, &params, "id")?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_record(&req, &auth, group).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let date = day(query.get("date").map_or("", String::as_str), req.actor.school.today);
    let words = Words { tr, fmt: &fmt, absent: absent_word(&req, &auth, tr).await?, date, now_ms: (config.now_ms)() };
    page(&req, &auth, &words, group, StatusCode::OK, None).await
}

/// Saves one pupil, or moves the passage of its form (`step`). The answer is the row for htmx; otherwise the
/// page, at the next pupil once saved.
async fn save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let group = group_of(&auth, &params, "id")?;
    let form = Form::parse(&body);
    let id_of = |name: &str| Uuid::parse_str(&form.text(name)).map_err(|_| auth.problem(ProblemCode::NotFound));
    let (student, id) = (id_of("student")?, id_of("id")?);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_record(&req, &auth, group).await?;
    recorder(&req, &auth, student).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let date = day(&form.text("date"), req.actor.school.today);
    let words = Words { tr, fmt: &fmt, absent: absent_word(&req, &auth, tr).await?, date, now_ms: (config.now_ms)() };
    // The pupil is one of this group's, whatever else the teacher teaches.
    let before = class(&req, &auth, tr, &fmt, group, date, Some(student)).await?;
    let unit = before.pupils.first().and_then(|p| p.preference);

    let mut values = Values::of(&form);
    // A page or verses typed in the open chooser replace the proposed passage.
    let typed = [&values.page, &values.surah, &values.from, &values.to].iter().any(|v| !v.is_empty());
    let step = form.text("step");
    let mut kept = Kept { id, form: Values::default(), choosing: typed || form.optional("choosing").is_some(), errors: super::Errors::new(), warning: String::new() };
    let mut status = StatusCode::OK;
    let moved = match (step.as_str(), picked(&values.passage)) {
        ("previous", Some(i)) => unit.and_then(|u| u.before(i)),
        ("next", Some(i)) => unit.and_then(|u| u.after(i)),
        _ => None,
    };
    if let Some(passage) = moved {
        values.passage = positions(passage);
    } else if step == "other" {
        kept.choosing = true;
    } else if step.is_empty() {
        if typed {
            values.passage.clear();
        }
        match store_lesson(&req, &auth, id, student, None, &values).await {
            Ok(Ok(_)) => return saved(req, &auth, &words, group, student, before.following, &headers).await,
            Ok(Err(errors)) => {
                kept.choosing |= errors.contains_key("page");
                kept.errors = errors;
                status = StatusCode::UNPROCESSABLE_ENTITY;
            }
            // Sent before with other values: show what is recorded and start a fresh form.
            Err(problem) if problem.code == ProblemCode::InboxKeyReused => {
                kept.id = uuid_v7(words.now_ms);
                kept.warning = tr.t("recitation-reused");
                status = StatusCode::CONFLICT;
            }
            Err(problem) => return Err(problem),
        }
    }
    kept.form = values;
    if headers.contains_key("hx-request") {
        let pupil = before.pupils.into_iter().next().ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        return fragment(&req, group, &words, row_view(&words, pupil, Some(kept)), status);
    }
    page(&req, &auth, &words, group, status, Some((student, kept))).await
}

async fn saved(req: Request<'_>, auth: &Auth, words: &Words<'_>, group: Uuid, student: Uuid, following: Option<Uuid>, headers: &HeaderMap) -> Result<Response, Problem> {
    let response = if headers.contains_key("hx-request") {
        let after = class(&req, auth, words.tr, words.fmt, group, words.date, Some(student)).await?;
        let pupil = after.pupils.into_iter().next().ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        fragment(&req, group, words, RowView { saved: true, ..row_view(words, pupil, None) }, StatusCode::OK)?
    } else {
        see_other(&format!("{}?date={}#pupil-{}", href(&req.actor.school.slug, group), words.date, following.unwrap_or(student)))
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}

fn fragment(req: &Request<'_>, group: Uuid, words: &Words<'_>, r: RowView, status: StatusCode) -> Result<Response, Problem> {
    let surahs = if r.choosing { surah_choices(words.tr, words.fmt) } else { Vec::new() };
    let row = RowFragment { tr: words.tr, action: href(&req.actor.school.slug, group), kinds: kind_choices(words.tr), surahs, r };
    Ok(no_store(render(status, &row, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Apps (contracts/openapi.yaml)

fn kinds_json(tr: Translator) -> Value {
    Kind::ALL.iter().map(|k| json!({ "key": k.as_str(), "label": tr.t(&format!("progress-kind-{}", k.as_str())) })).collect()
}

fn surahs_json() -> Value {
    (1..=rules::SURAHS).zip(warsh::SURAH_NAMES).map(|(n, name)| json!({ "number": n, "name": name, "verses": rules::surah_length(n) })).collect()
}

/// A passage with the units before and after it.
fn choice_json(tr: Translator, fmt: &SchoolFormat, preference: Option<Preference>, passage: Interval) -> Value {
    let one = |i: Interval| json!({ "passage": positions(i), "label": passage_text(tr, fmt, i) });
    let mut choice = one(passage);
    choice["previous"] = preference.and_then(|u| u.before(passage)).map_or(Value::Null, one);
    choice["next"] = preference.and_then(|u| u.after(passage)).map_or(Value::Null, one);
    choice
}

pub(crate) async fn sheet_json(auth: Auth, db: Db, group: Uuid, query: HashMap<String, String>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_record(&req, &auth, group).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let today = req.actor.school.today;
    let date = day(query.get("date").map_or("", String::as_str), today);
    let class = class(&req, &auth, tr, &fmt, group, date, None).await?;
    let pupils: Vec<Value> = class
        .pupils
        .iter()
        .map(|p| {
            json!({
                "studentId": p.id,
                "name": p.name,
                "unitLabel": unit_label(tr, &fmt, p.preference),
                "absent": p.absent,
                "suggested": p.suggested.map(|i| choice_json(tr, &fmt, p.preference, i)),
                "recorded": p.recorded.iter().map(|(id, label, mark)| json!({ "lessonId": id, "label": label, "mark": mark })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let missing = class.pupils.iter().filter(|p| p.preference.is_none()).count();
    let missing = match missing {
        0 => String::new(),
        n => tr.t_args("progress-group-missing", &Args::new().num("count", i64::try_from(n).unwrap_or(0)).str("shown", fmt.digits(&n.to_string()))),
    };
    let units: Vec<Value> = Unit::ALL.iter().map(|u| json!({ "value": u.as_str(), "label": tr.t(&format!("progress-unit-choice-{}", u.as_str())) })).collect();
    let body = json!({
        "missing": missing,
        "unitChoices": units,
        "date": date.to_string(),
        "today": today.to_string(),
        "groupLabel": class.label,
        "absentLabel": absent_word(&req, &auth, tr).await?,
        "kinds": kinds_json(tr),
        "surahs": surahs_json(),
        "pupils": pupils,
    });
    Ok(no_store(reply(StatusCode::OK, &body)))
}

/// What a record form offers for one pupil, at a passage or at the one to propose.
pub(crate) async fn options_json(auth: Auth, db: Db, student: Uuid, query: HashMap<String, String>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let chosen = progress::preference(&req.tx, student).await.map_err(|e| auth.internal(e))?;
    let preference = chosen.map(|c| c.preference);
    let selected = match query.get("passage") {
        Some(raw) => Some(picked(raw).ok_or_else(|| invalid(&auth, tr, super::Errors::from([("page", "progress-error-passage")])))?),
        None => {
            let lessons = progress::lessons(&req.tx, student).await.map_err(|e| auth.internal(e))?;
            chosen.and_then(|c| rules::suggested(lessons.iter().map(|e| &e.lesson), c.preference, c.start))
        }
    };
    let body = json!({
        "today": req.actor.school.today.to_string(),
        "unitLabel": unit_label(tr, &fmt, preference),
        "kinds": kinds_json(tr),
        "surahs": surahs_json(),
        "selected": selected.map(|i| choice_json(tr, &fmt, preference, i)),
    });
    Ok(no_store(reply(StatusCode::OK, &body)))
}

/// openapi `LessonInput` and `CorrectionInput`. Numbers stay as sent, for the form's own checks to refuse.
#[derive(Default, Deserialize)]
#[serde(default)]
struct LessonBody {
    id: Option<Uuid>,
    reason: Option<String>,
    date: Option<String>,
    kind: Option<String>,
    passage: Option<String>,
    page: Option<i64>,
    surah: Option<i64>,
    from: Option<i64>,
    to: Option<i64>,
    mark: Option<i64>,
    errors: Option<i64>,
    prompts: Option<i64>,
    target: Option<i64>,
}

fn said(text: Option<String>) -> String {
    text.map(|t| t.trim().to_owned()).unwrap_or_default()
}

impl From<LessonBody> for Values {
    fn from(b: LessonBody) -> Values {
        let number = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
        Values {
            date: said(b.date),
            kind: said(b.kind),
            page: number(b.page),
            surah: number(b.surah),
            from: number(b.from),
            to: number(b.to),
            mark: number(b.mark),
            errors: number(b.errors),
            prompts: number(b.prompts),
            target: number(b.target),
            reason: said(b.reason),
            passage: said(b.passage),
        }
    }
}

/// openapi `VoidInput` and `PracticeInput`.
#[derive(Deserialize)]
struct ChangeBody {
    id: Uuid,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    count: Option<i64>,
    #[serde(default)]
    date: Option<String>,
}

/// The refused fields under the names of the contract.
fn invalid(auth: &Auth, tr: Translator, errors: super::Errors) -> Problem {
    let mut problem = auth.problem(ProblemCode::ValidationFailed);
    for (field, key) in errors {
        let field = match field {
            "page" => "passage",
            "practice-date" => "date",
            "practice-reason" => "reason",
            other => other,
        };
        problem.errors.insert(field.into(), limited(tr, key));
    }
    problem
}

/// Ends a write of an app: `first` is the status when it added something, 200 when it was already there.
async fn finish(req: Request<'_>, auth: &Auth, lesson: Uuid, first: StatusCode, stored: Stored) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let new = stored?.map_err(|errors| invalid(auth, tr, errors))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(reply(if new { first } else { StatusCode::OK }, &json!({ "lessonId": lesson }))))
}

pub(crate) async fn record_json(auth: Auth, db: Db, student: Uuid, lesson: Uuid, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let values: Values = read_json::<LessonBody>(&headers, &body)?.into();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let stored = store_lesson(&req, &auth, lesson, student, None, &values).await;
    finish(req, &auth, lesson, StatusCode::CREATED, stored).await
}

pub(crate) async fn correct_json(auth: Auth, db: Db, student: Uuid, lesson: Uuid, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let body = read_json::<LessonBody>(&headers, &body)?;
    let id = body.id.ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let stored = store_lesson(&req, &auth, id, student, Some(lesson), &body.into()).await;
    finish(req, &auth, lesson, StatusCode::OK, stored).await
}

pub(crate) async fn void_json(auth: Auth, db: Db, student: Uuid, lesson: Uuid, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let body = read_json::<ChangeBody>(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let stored = store_void(&req, &auth, body.id, student, lesson, &said(body.reason)).await;
    finish(req, &auth, lesson, StatusCode::OK, stored).await
}

pub(crate) async fn practice_json(auth: Auth, db: Db, student: Uuid, lesson: Uuid, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let body = read_json::<ChangeBody>(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    recorder(&req, &auth, student).await?;
    let typed = (body.count.map(|c| c.to_string()).unwrap_or_default(), said(body.date), said(body.reason));
    let stored = store_practice(&req, &auth, body.id, student, lesson, &typed).await;
    finish(req, &auth, lesson, StatusCode::OK, stored).await
}
