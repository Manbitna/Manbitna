//! Typing a recitation or a start sheet (061 US3, US4): the sheet's rows in the sheet's order,
//! saved whole or not at all.

use askama::Template;
use db::context::Request;
use db::paper;
use db::progress;
use domain::paper::Kind;
use domain::progress::{self as rules, Unit, warsh};
use i18n::Translator;
use uuid::Uuid;

use super::{base, state_label};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Problem, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::paper::recitation::{self, Errors, Grade, RecitationRow, Refused, StartRow};
use crate::paper::{Standing, students_of, warnings};
use crate::render::SchoolFormat;
use crate::web::progress::passage_text;
use crate::web::students::common::chrome;

struct Choice {
    value: String,
    label: String,
}

struct Line {
    id: Uuid,
    name: String,
    /// Why nothing can be typed for this pupil.
    closed: String,
    errors: Vec<String>,
    new: String,
    review: String,
    owed: String,
    /// What was typed, by field.
    typed: Vec<(&'static str, String)>,
}

impl Line {
    fn value(&self, field: &str) -> &str {
        self.typed.iter().find(|(k, _)| *k == field).map_or("", |(_, v)| v)
    }
}

#[derive(Template)]
#[template(path = "paper/memorise.html")]
pub(super) struct MemoriseView {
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
    saved: bool,
    /// The errors that are about the whole sheet.
    errors: Vec<String>,
    warnings: Vec<String>,
    start: bool,
    batch: Uuid,
    keep: bool,
    lines: Vec<Line>,
    words: Vec<Choice>,
    units: Vec<Choice>,
    surahs: Vec<Choice>,
    kinds: Vec<Choice>,
    all_unit: String,
    all_size: String,
}

const RECITATION: [&str; 11] = ["done", "new", "newmark", "rev", "revmark", "repeat", "osurah", "ofrom", "oto", "okind", "oword"];
const START: [&str; 4] = ["unit", "size", "surah", "verse"];

pub(super) async fn view(
    req: &Request<'_>,
    auth: &Auth,
    config: &Config,
    found: &Standing,
    typed: &Form,
    errors: &[(Option<Uuid>, &'static str)],
    saved: bool,
) -> Result<MemoriseView, Problem> {
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t("paper-title")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let sheet = &found.sheet;
    let start = sheet.kind == Kind::Start;
    let today = req.actor.school.today;
    let students = students_of(sheet);
    let groups: Vec<Uuid> = sheet.group_id.into_iter().collect();
    let enrolments = paper::enrolments(&req.tx, &groups, sheet.starts_on, sheet.ends_on).await.map_err(|e| auth.internal(e))?;
    let date = if start { Err("") } else { recitation::session_of(found, today).map(|s| s.date) };
    let absent = match date {
        Ok(date) => progress::absent_on(&req.tx, &students, date).await.map_err(|e| auth.internal(e))?,
        Err(_) => Default::default(),
    };
    let chosen = progress::chosen_of(&req.tx, &students).await.map_err(|e| auth.internal(e))?;
    let lines = students
        .iter()
        .filter_map(|id| {
            let name = enrolments.iter().find(|e| e.student_id == *id)?.name.clone();
            let shown = recitation::printed(&sheet.content, *id);
            let closed = if absent.contains(id) { tr.t("paper-error-absent") } else { String::new() };
            let fields: &[&'static str] = if start { &START } else { &RECITATION };
            let mut values: Vec<(&'static str, String)> = fields.iter().map(|f| (*f, typed.text(&format!("{f}_{id}")))).collect();
            // A start sheet opens on what each pupil already has.
            if start && typed.text("batch").is_empty() {
                if let Some(c) = chosen.get(id) {
                    values[0].1 = c.preference.unit.number().to_string();
                    values[1].1 = if c.preference.unit == Unit::Verses { c.preference.size.to_string() } else { String::new() };
                }
            }
            Some(Line {
                id: *id,
                name,
                closed,
                errors: errors.iter().filter(|(who, _)| *who == Some(*id)).map(|(_, k)| tr.t(k)).collect(),
                new: shown.new.map_or_else(String::new, |p| passage_text(tr, &fmt, p)),
                review: shown.review.map_or_else(String::new, |p| passage_text(tr, &fmt, p)),
                owed: shown.owed.map_or_else(String::new, |(_, n)| fmt.digits(&n.to_string())),
                typed: values,
            })
        })
        .collect();
    let choice = |value: &str, label: String| Choice { value: value.to_string(), label };
    Ok(MemoriseView {
        actions: Vec::new(),
        title: format!("{} {}", tr.t("paper-sheet"), fmt.digits(&format!("{:04}", sheet.number))),
        subtitle: format!("{} · {} · {}", sheet.teacher, sheet.group_label, tr.t(if start { "paper-sheet-start" } else { "paper-sheet-recitation" })),
        state: state_label(tr, found.state),
        back_href: base(req),
        action: format!("{}/{}/enter", base(req), sheet.id),
        sheet_id: sheet.id,
        sheets_base: base(req),
        photo_i18n: super::photo_i18n_json(tr),
        from_photo: typed.text("from_photo") == "1",
        saved,
        errors: errors
            .iter()
            .filter(|(who, _)| who.is_none())
            .map(|(_, k)| tr.t(k))
            .chain(date.err().filter(|k| !k.is_empty()).map(|k| tr.t(k)))
            .collect(),
        warnings: warnings(found, today).into_iter().map(|k| tr.t(k)).collect(),
        start,
        batch: Uuid::parse_str(&typed.text("batch")).unwrap_or_else(|_| uuid_v7((config.now_ms)())),
        keep: typed.text("keep") == "1",
        lines,
        words: ["mastered", "memorized", "revision"].map(|w| choice(w, tr.t(&format!("paper-word-{w}")))).into(),
        units: Unit::ALL.map(|u| choice(&u.number().to_string(), tr.t(&format!("progress-unit-choice-{}", u.as_str())))).into(),
        surahs: warsh::SURAH_NAMES.iter().enumerate().map(|(i, name)| choice(&(i + 1).to_string(), format!("{} · {name}", fmt.digits(&(i + 1).to_string())))).collect(),
        kinds: rules::Kind::ALL.map(|k| choice(k.as_str(), tr.t(&format!("progress-kind-{}", k.as_str())))).into(),
        all_unit: typed.text("all_unit"),
        all_size: typed.text("all_size"),
        layout,
        tr,
        shell,
    })
}

/// A typed number, in either digits; `Err` when something else was typed.
fn number(form: &Form, name: &str) -> Result<Option<u32>, ()> {
    let typed = form.text(name);
    if typed.is_empty() {
        return Ok(None);
    }
    arabic::digits::fold_digits(&typed).parse().map(Some).map_err(|_| ())
}

fn recitation_row(form: &Form, student: Uuid) -> Result<RecitationRow, &'static str> {
    let field = |name: &str| format!("{name}_{student}");
    let count = |name: &str, key| number(form, &field(name)).map_err(|()| key);
    // A typed mark wins over the word picked beside it.
    let grade = |mark: &str, word: &str| {
        let mark = form.text(&field(mark));
        let typed = if mark.is_empty() { form.text(&field(word)) } else { mark };
        Grade::parse(&typed).map_err(|()| "paper-error-mark")
    };
    let other = match count("osurah", "paper-error-passage")? {
        None => None,
        Some(surah) => {
            let from = count("ofrom", "paper-error-passage")?.unwrap_or(1);
            let to = count("oto", "paper-error-passage")?.unwrap_or(from);
            let passage = rules::verses(surah, from, to).ok_or("paper-error-passage")?;
            let kind = rules::Kind::parse(&form.text(&field("okind"))).unwrap_or(rules::Kind::New);
            Some((passage, kind, Grade::parse(&form.text(&field("oword"))).map_err(|()| "paper-error-mark")?))
        }
    };
    Ok(RecitationRow {
        student,
        done: count("done", "paper-error-done")?,
        new: grade("newmark", "new")?,
        review: grade("revmark", "rev")?,
        repeat: count("repeat", "paper-error-repeat")?,
        other,
    })
}

/// One line of a start sheet. What was chosen for the whole class fills a line left blank.
fn start_row(form: &Form, student: Uuid, has_unit: bool) -> Result<StartRow, &'static str> {
    let field = |name: &str| format!("{name}_{student}");
    let count = |name: String, key| number(form, &name).map_err(|()| key);
    let mut unit = count(field("unit"), "paper-error-unit")?;
    let mut size = count(field("size"), "paper-error-unit")?;
    if unit.is_none() && !has_unit {
        unit = count("all_unit".into(), "paper-error-unit")?;
        size = size.or(count("all_size".into(), "paper-error-unit")?);
    }
    let surah = count(field("surah"), "paper-error-passage")?;
    let verse = count(field("verse"), "paper-error-passage")?;
    Ok(StartRow { student, unit: unit.and_then(Unit::from_number), size, start: surah.map(|s| (s, verse.unwrap_or(1))) })
}

/// Saves the posted sheet as the teacher's.
pub(super) async fn save(req: &Request<'_>, found: &Standing, form: &Form, uuid: impl Fn() -> Uuid) -> Result<(), Refused> {
    let batch = Uuid::parse_str(&form.text("batch")).map_err(|_| Refused::Rows(vec![(None, "paper-error-not-allowed")]))?;
    let from_photo = form.text("from_photo") == "1";
    let students = students_of(&found.sheet);
    let mut errors = Errors::new();
    if found.sheet.kind == Kind::Start {
        let chosen = progress::chosen_of(&req.tx, &students).await?;
        let mut rows = Vec::new();
        for student in students {
            match start_row(form, student, chosen.contains_key(&student)) {
                Ok(row) => rows.push(row),
                Err(key) => errors.push((Some(student), key)),
            }
        }
        if !errors.is_empty() {
            return Err(Refused::Rows(errors));
        }
        return recitation::save_start(req, found, &rows, from_photo, uuid).await;
    }
    let mut rows = Vec::new();
    for student in students {
        match recitation_row(form, student) {
            Ok(row) => rows.push(row),
            Err(key) => errors.push((Some(student), key)),
        }
    }
    if !errors.is_empty() {
        return Err(Refused::Rows(errors));
    }
    recitation::save(req, found, &rows, batch, form.text("keep") == "1", from_photo, uuid).await
}
