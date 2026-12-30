//! Exercises, end-of-term and availability sheets for the apps (061 US5).

use chrono::NaiveTime;
use db::context::Request;
use db::staff::availability;
use db::{paper, progress};
use domain::paper::Kind;
use domain::staff::Window;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::{summary, words};
use crate::auth::Auth;
use crate::http::{Problem, ProblemCode};
use crate::paper::extras::{self, ExerciseRow, NewExerciseInput, TermRow};
use crate::paper::recitation::{Errors, Refused};
use crate::paper::{Standing, students_of};

/// Active groups of the chosen paper teachers (for exercises and term printing).
pub(super) async fn active_classes(req: &Request<'_>, auth: &Auth, wanted: bool, staff: &[Uuid]) -> Result<Vec<Uuid>, Problem> {
    if !wanted {
        return Ok(Vec::new());
    }
    let today = req.actor.school.today;
    let staff = match staff.is_empty() {
        false => staff.to_vec(),
        true => paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?.into_iter().filter(|t| t.on_paper).map(|t| t.staff_id).collect(),
    };
    let classes = paper::classes(&req.tx, &staff, today).await.map_err(|e| auth.internal(e))?;
    Ok(classes.into_iter().map(|c| c.0).collect())
}

async fn names(req: &Request<'_>, auth: &Auth, found: &Standing) -> Result<Vec<(Uuid, String)>, Problem> {
    let sheet = &found.sheet;
    let groups: Vec<Uuid> = sheet.group_id.into_iter().collect();
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let enrolments = paper::enrolments(&req.tx, &groups, sheet.starts_on, sheet.ends_on).await.map_err(|e| auth.internal(e))?;
    Ok(students_of(sheet).iter().filter_map(|id| Some((*id, enrolments.iter().find(|e| e.student_id == *id)?.name.clone()))).collect())
}

pub(super) async fn entry(req: &Request<'_>, auth: &Auth, found: &Standing) -> Result<Value, Problem> {
    let (tr, fmt) = words(req);
    let mut out = json!({
        "sheet": summary(req, found),
        "students": [],
    });
    match found.sheet.kind {
        Kind::Exercises => {
            let group = found.sheet.group_id;
            let printed_ex = extras::printed_exercises(&found.sheet.content);
            let group_ex = match group {
                Some(g) => progress::exercises(&req.tx, g).await.map_err(|e| auth.internal(e))?,
                None => Vec::new(),
            };
            let received = progress::received_of(&req.tx, &printed_ex).await.map_err(|e| auth.internal(e))?;
            let exercises: Vec<Value> = printed_ex
                .iter()
                .filter_map(|id| {
                    let e = group_ex.iter().find(|x| x.root_id == *id)?;
                    Some(json!({ "id": e.root_id, "title": e.title, "subject": e.subject, "due": e.due_on.to_string() }))
                })
                .collect();
            let students: Vec<Value> = names(req, auth, found)
                .await?
                .into_iter()
                .map(|(id, name)| {
                    let handed: Vec<Uuid> = received.iter().filter(|(_, s)| *s == id).map(|(e, _)| *e).collect();
                    json!({
                        "id": id,
                        "name": name,
                        "open": true,
                        "row": { "student_id": id, "handed_in": handed },
                    })
                })
                .collect();
            out["exercises"] = json!(exercises);
            out["students"] = json!(students);
        }
        Kind::Term => {
            let labels = extras::printed_labels(&found.sheet.content).unwrap_or_else(|| domain::paper::DEFAULT_CHOICES.map(String::from));
            let students: Vec<Value> = names(req, auth, found)
                .await?
                .into_iter()
                .map(|(id, name)| json!({ "id": id, "name": name, "open": true }))
                .collect();
            out["labels"] = json!(labels);
            out["group_prefixes"] = json!([tr.t("paper-term-group-well"), tr.t("paper-term-group-improve"), tr.t("paper-term-group-home")]);
            out["students"] = json!(students);
        }
        Kind::Availability => {
            let windows = availability::list(&req.tx, found.sheet.staff_id).await.map_err(|e| auth.internal(e))?;
            let window_json: Vec<Value> = windows
                .iter()
                .map(|w| json!({ "weekday": w.weekday, "start": w.start.format("%H:%M").to_string(), "end": w.end.format("%H:%M").to_string() }))
                .collect();
            let days: Vec<Value> = extras::AVAIL_DAYS.iter().map(|d| json!({ "weekday": d, "label": tr.t(&format!("weekday-{d}")) })).collect();
            let hours: Vec<Value> = extras::AVAIL_HOURS.map(|h| json!({ "hour": h, "label": fmt.digits(&format!("{h:02}")) })).collect();
            out["windows"] = json!(window_json);
            out["days"] = json!(days);
            out["hours"] = json!(hours);
        }
        _ => {}
    }
    Ok(out)
}

fn parse_time(value: Option<&Value>) -> Option<NaiveTime> {
    let s = value?.as_str()?;
    NaiveTime::parse_from_str(s, "%H:%M").or_else(|_| NaiveTime::parse_from_str(s, "%H:%M:%S")).ok()
}

/// `None` when saved; `Some(RowErrors)` when refused (422).
pub(super) async fn save(
    req: &Request<'_>,
    auth: &Auth,
    found: &Standing,
    input: &Map<String, Value>,
    uuid: impl Fn() -> Uuid,
) -> Result<Option<Value>, Problem> {
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let batch = input.get("batch_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid)?;
    let keep = input.get("keep_open").and_then(Value::as_bool).unwrap_or(false);
    let from_photo = input.get("from_photo").and_then(Value::as_bool).unwrap_or(false);
    let (tr, _) = words(req);
    let done = match found.sheet.kind {
        Kind::Exercises => {
            let rows_val = input.get("rows").and_then(Value::as_array).ok_or_else(invalid)?;
            let mut rows = Vec::with_capacity(rows_val.len());
            for r in rows_val {
                let student = r.get("student_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid)?;
                let handed_in: Vec<Uuid> = r
                    .get("handed_in")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid))
                    .collect::<Result<_, _>>()?;
                rows.push(ExerciseRow { student, handed_in });
            }
            let new_val = input.get("new_exercises").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            if new_val.len() > extras::MAX_NEW_EXERCISES {
                return Err(invalid());
            }
            let mut new_ex = Vec::with_capacity(new_val.len());
            for e in new_val {
                let title = e.get("title").and_then(Value::as_str).unwrap_or("").to_string();
                let subject = e.get("subject").and_then(Value::as_str).unwrap_or("").to_string();
                let due_on = e.get("due").and_then(Value::as_str).and_then(|s| s.parse().ok()).ok_or_else(invalid)?;
                new_ex.push(NewExerciseInput { title, subject, due_on });
            }
            extras::save_exercises(req, found, &rows, &new_ex, batch, keep, from_photo, uuid).await
        }
        Kind::Term => {
            let rows_val = input.get("rows").and_then(Value::as_array).ok_or_else(invalid)?;
            let mut rows = Vec::with_capacity(rows_val.len());
            for r in rows_val {
                let student = r.get("student_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid)?;
                let choices: Vec<usize> = r
                    .get("choices")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|v| v.as_u64().and_then(|n| usize::try_from(n).ok()))
                    .collect();
                let feedback = r.get("feedback").and_then(Value::as_str).unwrap_or("").to_string();
                let home_activity = r.get("home_activity").and_then(Value::as_str).unwrap_or("").to_string();
                let goal_new = r.get("goal_new").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                let goal_review = r.get("goal_review").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                rows.push(TermRow { student, choices, feedback, home_activity, goal_new, goal_review });
            }
            let prefixes = [tr.t("paper-term-group-well"), tr.t("paper-term-group-improve")];
            extras::save_term(req, found, [&prefixes[0], &prefixes[1]], &rows, batch, keep, from_photo, uuid).await
        }
        Kind::Availability => {
            let windows_val = input.get("windows").and_then(Value::as_array).ok_or_else(invalid)?;
            let mut windows = Vec::with_capacity(windows_val.len());
            for w in windows_val {
                let weekday = w.get("weekday").and_then(Value::as_i64).and_then(|n| i16::try_from(n).ok()).ok_or_else(invalid)?;
                let start = parse_time(w.get("start")).ok_or_else(invalid)?;
                let end = parse_time(w.get("end")).ok_or_else(invalid)?;
                windows.push(Window { weekday, start, end });
            }
            extras::save_availability(req, found, &windows, keep, from_photo, uuid).await
        }
        _ => return Err(auth.problem(ProblemCode::NotFound)),
    };
    let errors: Errors = match done {
        Ok(()) => return Ok(None),
        Err(Refused::Db(e)) => return Err(auth.internal(e)),
        Err(Refused::Rows(errors)) => errors,
    };
    let names = names(req, auth, found).await?;
    let errors: Vec<(Option<Uuid>, String)> = errors.into_iter().map(|(who, key)| (who, tr.t(key))).collect();
    let title = errors.first().map(|(who, message)| match names.iter().find(|(id, _)| Some(*id) == *who) {
        Some((_, name)) => format!("{name}: {message}"),
        None => message.clone(),
    });
    Ok(Some(json!({
        "title": title,
        "errors": errors.iter().map(|(who, message)| json!({ "student_id": who, "field": "row", "message": message })).collect::<Vec<_>>(),
    })))
}
