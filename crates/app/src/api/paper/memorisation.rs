//! Recitation and start sheets for the apps (061 US3, US4): the pupils in the sheet's order, what each
//! was shown, and the save that records them all or none.

use db::context::Request;
use db::{paper, progress};
use domain::paper::Kind;
use domain::progress::{self as rules, Unit, warsh};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::{summary, words};
use crate::auth::Auth;
use crate::http::{Problem, ProblemCode};
use crate::paper::recitation::{self, Errors, Grade, RecitationRow, Refused, StartRow};
use crate::paper::{Standing, students_of};
use crate::web::progress::passage_text;

/// The classes whose memorisation sheets a phone prints: those already working on passages.
pub(super) async fn classes(req: &Request<'_>, auth: &Auth, wanted: bool, staff: &[Uuid]) -> Result<Vec<Uuid>, Problem> {
    if !wanted {
        return Ok(Vec::new());
    }
    let today = req.actor.school.today;
    let staff = match staff.is_empty() {
        false => staff.to_vec(),
        true => paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?.into_iter().filter(|t| t.on_paper).map(|t| t.staff_id).collect(),
    };
    let classes = paper::classes(&req.tx, &staff, today).await.map_err(|e| auth.internal(e))?;
    Ok(classes.into_iter().filter(|c| c.2).map(|c| c.0).collect())
}

async fn names(req: &Request<'_>, auth: &Auth, found: &Standing) -> Result<Vec<(Uuid, String)>, Problem> {
    let sheet = &found.sheet;
    let groups: Vec<Uuid> = sheet.group_id.into_iter().collect();
    let enrolments = paper::enrolments(&req.tx, &groups, sheet.starts_on, sheet.ends_on).await.map_err(|e| auth.internal(e))?;
    Ok(students_of(sheet).iter().filter_map(|id| Some((*id, enrolments.iter().find(|e| e.student_id == *id)?.name.clone()))).collect())
}

pub(super) async fn entry(req: &Request<'_>, auth: &Auth, found: &Standing) -> Result<Value, Problem> {
    let (tr, fmt) = words(req);
    let start = found.sheet.kind == Kind::Start;
    let session = (!start).then(|| recitation::session_of(found, req.actor.school.today));
    let listed = students_of(&found.sheet);
    let absent = match &session {
        Some(Ok(s)) => progress::absent_on(&req.tx, &listed, s.date).await.map_err(|e| auth.internal(e))?,
        _ => Default::default(),
    };
    let chosen = progress::chosen_of(&req.tx, &listed).await.map_err(|e| auth.internal(e))?;
    let closed = session.as_ref().and_then(|s| s.as_ref().err()).map(|key| tr.t(key));
    let students: Vec<Value> = names(req, auth, found)
        .await?
        .into_iter()
        .map(|(id, name)| {
            let shown = recitation::printed(&found.sheet.content, id);
            let mut out = json!({ "id": id, "name": name, "open": closed.is_none() && !absent.contains(&id) });
            if absent.contains(&id) {
                out["note"] = json!(tr.t("paper-error-absent"));
            }
            let mut suggested = Map::new();
            if let Some(p) = shown.new {
                suggested.insert("new".into(), passage_text(tr, &fmt, p).into());
            }
            if let Some(p) = shown.review {
                suggested.insert("review".into(), passage_text(tr, &fmt, p).into());
            }
            if let Some((_, asked)) = shown.owed {
                suggested.insert("owed".into(), asked.into());
            }
            if !suggested.is_empty() {
                out["suggested"] = suggested.into();
            }
            if let (true, Some(c)) = (start, chosen.get(&id)) {
                out["row"] = json!({ "student_id": id, "unit": { "unit": c.preference.unit.as_str(), "size": c.preference.size } });
            }
            out
        })
        .collect();
    let option = |value: String, label: String| json!({ "value": value, "label": label });
    let words = ["mastered", "memorized", "revision"].map(|w| option(w.into(), tr.t(&format!("paper-word-{w}"))));
    let surahs: Vec<Value> = warsh::SURAH_NAMES.iter().enumerate().map(|(i, n)| option((i + 1).to_string(), format!("{} · {n}", fmt.digits(&(i + 1).to_string())))).collect();
    Ok(json!({
        "sheet": summary(req, found),
        "students": students,
        "note": closed,
        "words": words,
        "units": Unit::ALL.map(|u| option(u.as_str().into(), tr.t(&format!("progress-unit-choice-{}", u.as_str())))),
        "surahs": surahs,
    }))
}

fn count(value: &Value, key: &'static str) -> Result<Option<u32>, &'static str> {
    match value {
        Value::Null => Ok(None),
        v => v.as_u64().and_then(|n| u32::try_from(n).ok()).map(Some).ok_or(key),
    }
}

fn grade(value: &Value) -> Result<Option<Grade>, &'static str> {
    if value.is_null() {
        return Ok(None);
    }
    let typed = match (value["word"].as_str(), value["mark"].as_u64()) {
        (_, Some(mark)) => mark.to_string(),
        (Some(word), None) => word.to_string(),
        (None, None) => return Ok(Some(Grade::default())),
    };
    Grade::parse(&typed).map_err(|()| "paper-error-mark")
}

fn recitation_row(student: Uuid, row: &Value) -> Result<RecitationRow, &'static str> {
    let other = match row["others"].as_array().map(Vec::as_slice) {
        None | Some([]) => None,
        Some([one]) => {
            let number = |key: &str| one["passage"][key].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("paper-error-passage");
            let passage = rules::verses(number("surah")?, number("from")?, number("to")?).ok_or("paper-error-passage")?;
            let kind = one["kind"].as_str().and_then(rules::Kind::parse).ok_or("paper-error-passage")?;
            Some((passage, kind, grade(&one["grade"])?))
        }
        Some(_) => return Err("paper-error-passage"),
    };
    Ok(RecitationRow {
        student,
        done: count(&row["done"], "paper-error-done")?,
        new: grade(&row["new"])?,
        review: grade(&row["review"])?,
        repeat: count(&row["repeat"], "paper-error-repeat")?,
        other,
    })
}

fn start_row(student: Uuid, row: &Value) -> Result<StartRow, &'static str> {
    let unit = match row["unit"]["unit"].as_str() {
        None => None,
        Some(name) => Some(Unit::ALL.into_iter().find(|u| u.as_str() == name).ok_or("paper-error-unit")?),
    };
    let start = count(&row["start"]["surah"], "paper-error-passage")?
        .map(|s| Ok::<_, &str>((s, count(&row["start"]["verse"], "paper-error-passage")?.unwrap_or(1))))
        .transpose()?;
    Ok(StartRow { student, unit, size: count(&row["unit"]["size"], "paper-error-unit")?, start })
}

/// `None` when the sheet was saved; else what is wrong, by pupil, and nothing is written.
pub(super) async fn save(
    req: &Request<'_>,
    auth: &Auth,
    found: &Standing,
    input: &Map<String, Value>,
    uuid: impl Fn() -> Uuid,
) -> Result<Option<Value>, Problem> {
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let batch = input.get("batch_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid)?;
    let rows = input.get("rows").and_then(Value::as_array).filter(|r| r.len() <= 100).ok_or_else(invalid)?;
    let rows: Vec<(Uuid, &Value)> = rows
        .iter()
        .map(|r| r["student_id"].as_str().and_then(|s| Uuid::parse_str(s).ok()).map(|id| (id, r)).ok_or_else(invalid))
        .collect::<Result<_, _>>()?;
    let from_photo = input.get("from_photo").and_then(Value::as_bool).unwrap_or(false);
    let mut errors = Errors::new();
    let done = if found.sheet.kind == Kind::Start {
        let mut typed = Vec::new();
        for (student, row) in rows {
            match start_row(student, row) {
                Ok(row) => typed.push(row),
                Err(key) => errors.push((Some(student), key)),
            }
        }
        match errors.is_empty() {
            true => recitation::save_start(req, found, &typed, from_photo, uuid).await,
            false => Err(Refused::Rows(errors)),
        }
    } else {
        let mut typed = Vec::new();
        for (student, row) in rows {
            match recitation_row(student, row) {
                Ok(row) => typed.push(row),
                Err(key) => errors.push((Some(student), key)),
            }
        }
        let keep = input.get("keep_open").and_then(Value::as_bool).unwrap_or(false);
        match errors.is_empty() {
            true => recitation::save(req, found, &typed, batch, keep, from_photo, uuid).await,
            false => Err(Refused::Rows(errors)),
        }
    };
    let errors = match done {
        Ok(()) => return Ok(None),
        Err(Refused::Db(e)) => return Err(auth.internal(e)),
        Err(Refused::Rows(errors)) => errors,
    };
    let (tr, _) = words(req);
    let names = names(req, auth, found).await?;
    let errors: Vec<(Option<Uuid>, String)> = errors.into_iter().map(|(who, key)| (who, tr.t(key))).collect();
    // A phone shows the title: the first fault, with whose line it is.
    let title = errors.first().map(|(who, message)| match names.iter().find(|(id, _)| Some(*id) == *who) {
        Some((_, name)) => format!("{name}: {message}"),
        None => message.clone(),
    });
    Ok(Some(json!({
        "title": title,
        "errors": errors.iter().map(|(who, message)| json!({ "student_id": who, "field": "row", "message": message })).collect::<Vec<_>>(),
    })))
}
