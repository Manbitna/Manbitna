//! Web entry for exercises, end-of-term and availability sheets, plus the school's nine choices
//! settings page (061 US5).

use std::collections::HashSet;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Extension, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use db::paper;
use db::progress;
use db::staff::availability;
use domain::paper::{Kind, valid_choices};
use i18n::Translator;
use uuid::Uuid;

use super::{base, open, state_label};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::paper::extras::{self, ExerciseRow, NewExerciseInput, TermRow};
use crate::paper::recitation::{Errors, Refused};
use crate::paper::{Standing, students_of, warnings};
use crate::render::SchoolFormat;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

struct ExerciseCol {
    id: Uuid,
    title: String,
    due: String,
}

struct ExCell {
    ex_id: Uuid,
    done: bool,
    checked: bool,
}

struct ExLine {
    id: Uuid,
    name: String,
    errors: Vec<String>,
    cells: Vec<ExCell>,
}

struct TermLine {
    id: Uuid,
    name: String,
    errors: Vec<String>,
    choices: Vec<bool>,
    feedback: String,
    home: String,
    goal_new: String,
    goal_review: String,
    preview: String,
}

struct AvailRow {
    weekday: i16,
    label: String,
    hours: Vec<(u32, bool)>,
}

#[derive(Template)]
#[template(path = "paper/extras.html")]
pub(super) struct ExtrasView {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    action: String,
    sheet_id: Uuid,
    sheets_base: String,
    photo_i18n: String,
    from_photo: bool,
    subtitle: String,
    state: String,
    kind: &'static str,
    saved: bool,
    errors: Vec<String>,
    warnings: Vec<String>,
    batch: Uuid,
    keep: bool,
    // Exercises
    exercises: Vec<ExerciseCol>,
    ex_lines: Vec<ExLine>,
    new_slots: Vec<usize>,
    // Term
    labels: Vec<String>,
    prefix_well: String,
    prefix_improve: String,
    term_lines: Vec<TermLine>,
    // Availability
    avail_hours: Vec<(u32, String)>,
    avail_rows: Vec<AvailRow>,
}

#[derive(Template)]
#[template(path = "paper/choices.html")]
struct ChoicesView {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    action: String,
    labels: Vec<String>,
    saved: bool,
    error: String,
}

pub(super) async fn choices_page(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let labels = paper::choices(&req.tx).await.map_err(|e| auth.internal(e))?;
    let (tr, layout, shell) = chrome(&req, &auth, &crate::page::translator_for_actor(&req.actor).t("paper-choices-title")).await?;
    let page = ChoicesView {
        title: tr.t("paper-choices-title"),
        actions: Vec::new(),
        back_href: base(&req),
        action: format!("{}/choices", base(&req)),
        labels: labels.into(),
        saved: query.contains_key("saved"),
        error: String::new(),
        layout,
        tr,
        shell,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &page, &HeaderMap::new())?))
}

pub(super) async fn choices_save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let form = Form::parse(&body);
    let raw: Vec<String> = (0..9).map(|i| form.text(&format!("label_{i}")).trim().to_string()).collect();
    if !valid_choices(&raw) {
        let (tr, layout, shell) = chrome(&req, &auth, &crate::page::translator_for_actor(&req.actor).t("paper-choices-title")).await?;
        let page = ChoicesView {
            title: tr.t("paper-choices-title"),
            actions: Vec::new(),
            back_href: base(&req),
            action: format!("{}/choices", base(&req)),
            labels: raw,
            saved: false,
            error: tr.t("paper-choices-error"),
            layout,
            tr,
            shell,
        };
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(no_store(render(axum::http::StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?));
    }
    let labels: [String; 9] = raw.try_into().expect("9 labels validated");
    paper::set_choices(&req, uuid_v7((config.now_ms)()), &labels).await.map_err(|e| auth.internal(e))?;
    let to = format!("{}/choices?saved=1", base(&req));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

pub(super) async fn view(
    req: &db::context::Request<'_>,
    auth: &Auth,
    config: &Config,
    found: &Standing,
    typed: &Form,
    errors: &[(Option<Uuid>, &'static str)],
    saved: bool,
) -> Result<ExtrasView, Problem> {
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t("paper-title")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let sheet = &found.sheet;
    let today = req.actor.school.today;
    let groups: Vec<Uuid> = sheet.group_id.into_iter().collect();
    let enrolments = if groups.is_empty() {
        Vec::new()
    } else {
        paper::enrolments(&req.tx, &groups, sheet.starts_on, sheet.ends_on).await.map_err(|e| auth.internal(e))?
    };
    let students = students_of(sheet);
    let prefix_well = tr.t("paper-term-group-well");
    let prefix_improve = tr.t("paper-term-group-improve");

    let mut exercises = Vec::new();
    let mut ex_lines = Vec::new();
    let mut labels = Vec::new();
    let mut term_lines = Vec::new();
    let mut avail_hours = Vec::new();
    let mut avail_rows = Vec::new();

    match sheet.kind {
        Kind::Exercises => {
            let printed_ex = extras::printed_exercises(&sheet.content);
            let group_ex = match sheet.group_id {
                Some(g) => progress::exercises(&req.tx, g).await.map_err(|e| auth.internal(e))?,
                None => Vec::new(),
            };
            let received: HashSet<(Uuid, Uuid)> = progress::received_of(&req.tx, &printed_ex).await.map_err(|e| auth.internal(e))?.into_iter().collect();
            for eid in &printed_ex {
                if let Some(e) = group_ex.iter().find(|x| x.root_id == *eid) {
                    exercises.push(ExerciseCol { id: e.root_id, title: e.title.clone(), due: fmt.date(e.due_on) });
                }
            }
            for id in &students {
                let Some(e) = enrolments.iter().find(|x| x.student_id == *id) else { continue };
                let posted: HashSet<&str> = typed.all(&format!("ex_{id}")).into_iter().collect();
                let cells = exercises
                    .iter()
                    .map(|col| {
                        let done = received.contains(&(col.id, *id));
                        ExCell { ex_id: col.id, done, checked: done || posted.contains(col.id.to_string().as_str()) }
                    })
                    .collect();
                ex_lines.push(ExLine {
                    id: *id,
                    name: e.name.clone(),
                    errors: errors.iter().filter(|(who, _)| *who == Some(*id)).map(|(_, k)| tr.t(k)).collect(),
                    cells,
                });
            }
        }
        Kind::Term => {
            let lbls = extras::printed_labels(&sheet.content).unwrap_or_else(|| domain::paper::DEFAULT_CHOICES.map(String::from));
            labels = lbls.to_vec();
            for id in &students {
                let Some(e) = enrolments.iter().find(|x| x.student_id == *id) else { continue };
                let posted: HashSet<usize> = typed.all(&format!("ch_{id}")).into_iter().filter_map(|v| v.parse().ok()).collect();
                let choices: Vec<bool> = (0..9).map(|i| posted.contains(&i)).collect();
                let chosen_idx: Vec<usize> = posted.into_iter().collect();
                let feedback = typed.text(&format!("fb_{id}"));
                let home = typed.text(&format!("hm_{id}"));
                let preview = domain::paper::compose_term_note(&lbls, [&prefix_well, &prefix_improve], &chosen_idx, &feedback, &home)
                    .map(|(f, h)| if h.is_empty() { f } else if f.is_empty() { h } else { format!("{f} / {h}") })
                    .unwrap_or_else(|| tr.t("paper-error-note-long"));
                term_lines.push(TermLine {
                    id: *id,
                    name: e.name.clone(),
                    errors: errors.iter().filter(|(who, _)| *who == Some(*id)).map(|(_, k)| tr.t(k)).collect(),
                    choices,
                    feedback,
                    home,
                    goal_new: typed.text(&format!("gn_{id}")),
                    goal_review: typed.text(&format!("gr_{id}")),
                    preview,
                });
            }
        }
        Kind::Availability => {
            let existing = availability::list(&req.tx, sheet.staff_id).await.map_err(|e| auth.internal(e))?;
            let selected: HashSet<(i16, u32)> = if typed.text("batch").is_empty() {
                extras::windows_to_slots(&existing).into_iter().collect()
            } else {
                typed
                    .all("slot")
                    .into_iter()
                    .filter_map(|s| {
                        let (d, h) = s.split_once(':')?;
                        Some((d.parse().ok()?, h.parse().ok()?))
                    })
                    .collect()
            };
            avail_hours = extras::AVAIL_HOURS.map(|h| (h, fmt.digits(&format!("{h:02}")))).collect();
            avail_rows = extras::AVAIL_DAYS
                .iter()
                .map(|&day| AvailRow {
                    weekday: day,
                    label: tr.t(&format!("weekday-{day}")),
                    hours: extras::AVAIL_HOURS.map(|h| (h, selected.contains(&(day, h)))).collect(),
                })
                .collect();
        }
        _ => {}
    }

    let kind_str = sheet.kind.as_str();
    let title_key = format!("paper-sheet-{kind_str}");
    Ok(ExtrasView {
        actions: Vec::new(),
        title: format!("{} {}", tr.t("paper-sheet"), fmt.digits(&format!("{:04}", sheet.number))),
        subtitle: if sheet.group_label.is_empty() {
            format!("{} · {}", sheet.teacher, tr.t(&title_key))
        } else {
            format!("{} · {} · {}", sheet.teacher, sheet.group_label, tr.t(&title_key))
        },
        state: state_label(tr, found.state),
        back_href: base(req),
        action: format!("{}/{}/enter", base(req), sheet.id),
        sheet_id: sheet.id,
        sheets_base: base(req),
        photo_i18n: super::photo_i18n_json(tr),
        from_photo: typed.text("from_photo") == "1",
        kind: kind_str,
        saved,
        errors: errors.iter().filter(|(who, _)| who.is_none()).map(|(_, k)| tr.t(k)).collect(),
        warnings: warnings(found, today).into_iter().map(|k| tr.t(k)).collect(),
        batch: Uuid::parse_str(&typed.text("batch")).unwrap_or_else(|_| uuid_v7((config.now_ms)())),
        keep: typed.text("keep") == "1",
        exercises,
        ex_lines,
        new_slots: (0..extras::MAX_NEW_EXERCISES).collect(),
        labels,
        prefix_well,
        prefix_improve,
        term_lines,
        avail_hours,
        avail_rows,
        layout,
        tr,
        shell,
    })
}

fn opt_u32(form: &Form, name: &str) -> Result<Option<u32>, &'static str> {
    let raw = form.text(name);
    if raw.is_empty() {
        return Ok(None);
    }
    arabic::digits::fold_digits(&raw).parse().map(Some).map_err(|_| "paper-error-mark")
}

pub(super) async fn save(req: &db::context::Request<'_>, found: &Standing, form: &Form, uuid: impl Fn() -> Uuid) -> Result<(), Refused> {
    let batch = Uuid::parse_str(&form.text("batch")).map_err(|_| Refused::Rows(vec![(None, "paper-error-not-allowed")]))?;
    let keep = form.text("keep") == "1";
    let from_photo = form.text("from_photo") == "1";
    match found.sheet.kind {
        Kind::Exercises => {
            let students = students_of(&found.sheet);
            let rows: Vec<ExerciseRow> = students
                .into_iter()
                .map(|student| ExerciseRow {
                    student,
                    handed_in: form.all(&format!("ex_{student}")).into_iter().filter_map(|v| Uuid::parse_str(v).ok()).collect(),
                })
                .collect();
            let mut new_ex = Vec::new();
            for i in 0..extras::MAX_NEW_EXERCISES {
                let title = form.text(&format!("nt_{i}"));
                let subject = form.text(&format!("ns_{i}"));
                let due = form.text(&format!("nd_{i}"));
                if title.is_empty() && subject.is_empty() && due.is_empty() {
                    continue;
                }
                let Ok(due_on) = due.parse() else {
                    return Err(Refused::Rows(vec![(None, "paper-error-exercise")]));
                };
                new_ex.push(NewExerciseInput { title, subject, due_on });
            }
            extras::save_exercises(req, found, &rows, &new_ex, batch, keep, from_photo, uuid).await
        }
        Kind::Term => {
            let tr = crate::page::translator_for_actor(&req.actor);
            let prefixes = [tr.t("paper-term-group-well"), tr.t("paper-term-group-improve")];
            let mut errors = Errors::new();
            let mut rows = Vec::new();
            for student in students_of(&found.sheet) {
                let choices: Vec<usize> = form.all(&format!("ch_{student}")).into_iter().filter_map(|v| v.parse().ok()).collect();
                let goal_new = match opt_u32(form, &format!("gn_{student}")) {
                    Ok(v) => v,
                    Err(k) => {
                        errors.push((Some(student), k));
                        None
                    }
                };
                let goal_review = match opt_u32(form, &format!("gr_{student}")) {
                    Ok(v) => v,
                    Err(k) => {
                        errors.push((Some(student), k));
                        None
                    }
                };
                rows.push(TermRow {
                    student,
                    choices,
                    feedback: form.text(&format!("fb_{student}")),
                    home_activity: form.text(&format!("hm_{student}")),
                    goal_new,
                    goal_review,
                });
            }
            if !errors.is_empty() {
                return Err(Refused::Rows(errors));
            }
            extras::save_term(req, found, [&prefixes[0], &prefixes[1]], &rows, batch, keep, from_photo, uuid).await
        }
        Kind::Availability => {
            let slots: Vec<(i16, u32)> = form
                .all("slot")
                .into_iter()
                .filter_map(|s| {
                    let (d, h) = s.split_once(':')?;
                    Some((d.parse().ok()?, h.parse().ok()?))
                })
                .collect();
            let windows = extras::slots_to_windows(&slots);
            extras::save_availability(req, found, &windows, keep, from_photo, uuid).await
        }
        _ => Err(Refused::Rows(vec![(None, "paper-error-not-allowed")])),
    }
}
