//! The progress pages as JSON for the Android and iPhone apps (FR-031, contracts/openapi.yaml). Each
//! answer is built by the same code as the web page, with the same access check and the same wording,
//! so the web and the apps cannot disagree (SC-006). What the apps record is in `recitation`.

use std::collections::HashMap;

use axum::http::StatusCode;
use axum::response::Response;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Subject, Typed, absences_page, maps, office, positions, report, subject};
use crate::api::reply;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::web::no_store;

fn who(s: &Subject) -> Value {
    json!({ "id": s.id, "name": s.name })
}

/// الحصيلة: the period's results beside the previous period's, goals, note, homework and recitations.
pub(crate) async fn report_json(auth: Auth, db: Db, student: Uuid, query: HashMap<String, String>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let subject = subject(&req, &auth, student).await?;
    let student = who(&subject);
    let (page, _) = report(&req, &auth, subject, None, None, Typed::default(), &query).await?;
    // The results come in a fixed order: the absences only where the reader receives attendance.
    let keys: &[&str] = if page.attendance { &["absence", "memorization", "repetition"] } else { &["memorization", "repetition"] };
    let results: Vec<Value> = page
        .stats
        .iter()
        .zip(&page.hero)
        .zip(keys)
        .enumerate()
        .map(|(i, ((s, tile), key))| json!({ "key": key, "label": s.label, "value": s.value, "short": tile.value, "detail": Some(&tile.detail).filter(|d| !d.is_empty()), "previous": page.previous_stats.get(i).map(|p| p.value.clone()) }))
        .collect();
    let lessons: Vec<Value> = page
        .rows
        .iter()
        .zip(&page.entries)
        .map(|(r, e)| {
            let text = |i: usize| r.cells.get(i).map(|c| c.text.clone()).unwrap_or_default();
            let mut row = json!({
                "passage": text(0),
                "corrected": r.cells.first().is_some_and(|c| !c.chip_kind.is_empty()),
                "date": text(1),
                "kind": text(2),
                "mark": text(3),
                "slips": text(4),
                "repetition": text(5),
            });
            if page.can_record {
                row["lessonId"] = json!(e.root_id);
                row["values"] = json!({
                    "date": e.lesson.taught_on.to_string(),
                    "kind": e.lesson.kind.as_str(),
                    "passage": positions(e.lesson.passage),
                    "mark": e.lesson.mark,
                    "errors": e.lesson.errors,
                    "prompts": e.lesson.prompts,
                    "target": e.lesson.target,
                    "done": e.done,
                });
            }
            row
        })
        .collect();
    let body = json!({
        "student": student,
        "attendance": page.attendance,
        "canRecord": page.can_record,
        "unit": page.unit_label,
        "period": page.period_json,
        "previousLabel": Some(page.previous_label.clone()).filter(|l| !l.is_empty()),
        "results": results,
        "goals": page.goal_bars.iter().map(|(label, done, target)| json!({ "label": label, "done": done, "target": target })).collect::<Vec<_>>(),
        "awards": page.goals.awards.iter().map(|(label, _)| label.clone()).collect::<Vec<_>>(),
        "note": page.note.as_ref().map(|n| json!({ "feedback": n.feedback, "homeActivity": n.home_activity })),
        "subjects": page.subjects,
        "outstanding": page.owed,
        "lessons": lessons,
    });
    Ok(no_store(reply(StatusCode::OK, &body)))
}

/// الغياب: the period's counts and its missed days, newest first. Refused where the reader's link
/// receives no attendance, as on the web.
pub(crate) async fn absences_json(auth: Auth, db: Db, student: Uuid, query: HashMap<String, String>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let subject = subject(&req, &auth, student).await?;
    let student = who(&subject);
    let page = absences_page(&req, &auth, subject, &query).await?;
    let body = json!({
        "student": student,
        "period": page.period_json,
        "counts": page.counts.iter().map(|(label, value)| json!({ "label": label, "value": value })).collect::<Vec<_>>(),
        "days": page.days.iter().zip(&page.excused).map(|((date, label), excused)| json!({ "date": date, "label": label, "excused": excused })).collect::<Vec<_>>(),
    });
    Ok(no_store(reply(StatusCode::OK, &body)))
}

/// خريطة الحفظ or خريطة التكرار (`map`), at `hizb`, in the reader's unit or a preview of another.
pub(crate) async fn map_json(auth: Auth, db: Db, student: Uuid, repetition: bool, query: HashMap<String, String>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let subject = subject(&req, &auth, student).await?;
    let (student, attendance) = (who(&subject), subject.attendance);
    let map = if repetition { maps::Map::Repetition } else { maps::Map::Memorization };
    let page = maps::build(&req, &auth, subject, map, &query).await?;
    let mut body = maps::json(&page);
    body["student"] = student;
    body["attendance"] = json!(attendance);
    Ok(no_store(reply(StatusCode::OK, &body)))
}

/// The one-pupil A4 report, the same document the web prints (FR-004, SC-003).
pub(crate) async fn print_document(auth: Auth, db: Db, services: crate::services::Services, student: Uuid, query: HashMap<String, String>) -> Result<Response, Problem> {
    let params = HashMap::from([("student_id".to_string(), student.to_string())]);
    office::print(auth, db, services, params, query, None).await
}
