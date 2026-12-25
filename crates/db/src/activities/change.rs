//! Changing and cancelling (047 US6). Nothing is rewritten: a new day or time opens a new round, so
//! earlier answers stay in history, and the old invitations are closed and sent again (FR-022,
//! FR-024, FR-031).

use domain::notifications::Event;

use super::*;
use super::invite::{send, uninvited};
use super::supervise::alert_supervisors;
use crate::inbox;

/// The live pupils or supervisors of an activity.
async fn chosen(req: &Request<'_>, id: Uuid, column: &str, table: &str) -> Result<Vec<Uuid>> {
    let rows = req
        .tx
        .query_typed(&format!("SELECT {column} FROM {table} WHERE activity_id = $1 AND removed_at IS NULL"), &[(&id, Type::UUID)])
        .await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// Closes the invitations of these pupils, or of all, and returns who had one.
async fn close_invitations(req: &Request<'_>, id: Uuid, only: Option<&[Uuid]>) -> Outcome<(Vec<Uuid>, Vec<Uuid>)> {
    let rows = req
        .tx
        .query_typed(
            "SELECT student_id, notice_id FROM activity_students \
              WHERE activity_id = $1 AND notice_id IS NOT NULL AND ($2::uuid[] IS NULL OR student_id = ANY($2))",
            &[(&id, Type::UUID), (&only, Type::UUID_ARRAY)],
        )
        .await?;
    let mut pupils = Vec::new();
    let mut notices = Vec::new();
    for row in &rows {
        pupils.push(row.try_get(0)?);
        notices.push(row.try_get(1)?);
    }
    inbox::close_child_items(req, &notices).await?;
    Ok((pupils, notices))
}

/// Supervisors who were asked, or whose reply the office recorded.
async fn told_supervisors(req: &Request<'_>, id: Uuid) -> Result<Vec<Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "UPDATE activity_supervisors v SET asked_at = coalesce(v.asked_at, now()) \
              WHERE v.activity_id = $1 AND v.removed_at IS NULL AND (v.asked_at IS NOT NULL \
                 OR EXISTS (SELECT FROM activity_supervisor_replies r WHERE r.school_id = v.school_id AND r.supervisor_id = v.id)) \
             RETURNING v.id",
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// Saves the form over a draft or a published activity (FR-001, FR-022). A new day or time asks
/// everyone again: `body` words the new invitations and `key` is new for each save. Anything else
/// leaves the answers as they are. Saving the same form twice sends nothing the second time.
pub async fn update(req: &Request<'_>, id: Uuid, d: &Details, people: &People, key: Uuid, body: impl FnOnce(&Activity) -> String + Send) -> Outcome<Sent> {
    direction(req)?;
    let state = locked(req, id).await?;
    let before = get(req, id).await?;
    match state {
        State::Draft => {}
        State::Published if before.day >= req.actor.school.today => {
            if d.day < req.actor.school.today {
                return Err(Refusal::DayPassed);
            }
        }
        _ => return Err(Refusal::Closed),
    }
    let old_pupils = chosen(req, id, "student_id", "activity_students").await?;
    let old_supervisors = chosen(req, id, "person_id", "activity_supervisors").await?;
    req.tx
        .query_typed(
            "UPDATE activities SET name = $2, place = $3, day = $4, starts = $5, ends = $6, description = $7, \
                    bring = $8, consent_required = $9, reply_by = $10 WHERE id = $1",
            &[
                (&id, Type::UUID),
                (&d.name, Type::TEXT),
                (&d.place, Type::TEXT),
                (&d.day, Type::DATE),
                (&d.starts, Type::TIME),
                (&d.ends, Type::TIME),
                (&d.description, Type::TEXT),
                (&d.bring, Type::TEXT),
                (&d.consent_required, Type::BOOL),
                (&d.reply_by, Type::DATE),
            ],
        )
        .await?;
    let (pupils, supervisors) = set_people(req, id, people).await?;
    // The earlier values stay readable (FR-024).
    let old = json!({
        "name": before.name, "place": before.place, "day": before.day.to_string(), "starts": before.starts.to_string(),
        "ends": before.ends.to_string(), "description": before.description, "bring": before.bring,
        "consent_required": before.consent_required, "reply_by": before.reply_by.map(|d| d.to_string()),
    });
    record(req, id, "updated", actions::UPDATED, json!({ "students": pupils, "supervisors": supervisors, "before": old })).await?;
    if state == State::Draft {
        return Ok(Sent::default());
    }
    if pupils == 0 {
        return Err(Refusal::NoStudents);
    }

    let new_pupils = chosen(req, id, "student_id", "activity_students").await?;
    let new_supervisors = chosen(req, id, "person_id", "activity_supervisors").await?;
    let gone: Vec<Uuid> = old_pupils.iter().filter(|s| !new_pupils.contains(s)).copied().collect();
    if !gone.is_empty() {
        close_invitations(req, id, Some(&gone)).await?;
        // Added back later, they are invited afresh.
        req.tx
            .query_typed(
                "UPDATE activity_students SET notice_id = NULL WHERE activity_id = $1 AND student_id = ANY($2)",
                &[(&id, Type::UUID), (&gone, Type::UUID_ARRAY)],
            )
            .await?;
    }
    for (kind, from, to) in [
        ("student_added", &new_pupils, &old_pupils),
        ("student_removed", &old_pupils, &new_pupils),
        ("supervisor_added", &new_supervisors, &old_supervisors),
        ("supervisor_removed", &old_supervisors, &new_supervisors),
    ] {
        let ids: Vec<Uuid> = from.iter().filter(|x| !to.contains(x)).copied().collect();
        if !ids.is_empty() {
            record(req, id, kind, actions::UPDATED, json!({ "ids": ids })).await?;
        }
    }
    if (d.day, d.starts, d.ends) == (before.day, before.starts, before.ends) {
        return Ok(Sent::default());
    }

    req.tx.query_typed("UPDATE activities SET round = round + 1 WHERE id = $1", &[(&id, Type::UUID)]).await?;
    record(req, id, "rescheduled", actions::UPDATED, json!({ "day": before.day.to_string(), "starts": before.starts.to_string(), "ends": before.ends.to_string() })).await?;
    let (invited, _) = close_invitations(req, id, None).await?;
    req.tx.query_typed("UPDATE activity_students SET notice_id = NULL WHERE activity_id = $1", &[(&id, Type::UUID)]).await?;
    let asked = told_supervisors(req, id).await?;
    let mut intents = alert_supervisors(req, &asked, "activity_changed", Event::ActivityChanged).await?;
    let again: Vec<Uuid> = uninvited(req, id, d.day).await?.into_iter().filter(|s| invited.contains(s)).collect();
    let mut count = 0;
    if !again.is_empty() {
        let sent = send(req, id, again, Event::ActivityChanged, &body(&get(req, id).await?), key).await?;
        count = sent.count;
        intents.extend(sent.intents);
    }
    Ok(Sent { count, intents })
}

/// Cancels a published activity with a reason and tells everyone invited or asked (FR-023). The
/// activity stays readable, takes no answer, and cancelling again sends nothing.
pub async fn cancel(req: &Request<'_>, id: Uuid, reason: &str) -> Outcome<Sent> {
    direction(req)?;
    let reason = rules::cancel_reason(reason).map_err(|_| Refusal::Reason)?;
    match locked(req, id).await? {
        State::Cancelled => return Ok(Sent::default()),
        State::Published if get(req, id).await?.day >= req.actor.school.today => {}
        _ => return Err(Refusal::Closed),
    }
    req.tx
        .query_typed("UPDATE activities SET state = 'cancelled', cancel_reason = $2 WHERE id = $1", &[(&id, Type::UUID), (&reason, Type::TEXT)])
        .await?;
    let rows = req
        .tx
        .query_typed(
            "SELECT notice_id FROM activity_students WHERE activity_id = $1 AND removed_at IS NULL AND notice_id IS NOT NULL",
            &[(&id, Type::UUID)],
        )
        .await?;
    let notices: Vec<Uuid> = rows.iter().map(|r| r.try_get(0)).collect::<std::result::Result<_, _>>()?;
    let mut intents = inbox::remind_items(req, &notices, Event::ActivityCancelled).await?;
    let count = intents.len() as i64;
    // The items keep their place on the child's page, where they read as cancelled.
    inbox::close_child_items(req, &notices).await?;
    let asked = told_supervisors(req, id).await?;
    intents.extend(alert_supervisors(req, &asked, "activity_cancelled", Event::ActivityCancelled).await?);
    record(req, id, "cancelled", actions::CANCELLED, json!({})).await?;
    Ok(Sent { count, intents })
}
