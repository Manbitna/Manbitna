//! One-off session changes, holidays and publishing them on their own: the rules the web pages and the JSON API
//! share (feature 003 US5 T097 to T102; FR-014 to FR-016; research R5, R7, R9, R16).
//!
//! A page or an API handler reads its request into [`ChangeForm`] or [`SetForm`] (times as `HH:MM`, dates as ISO
//! text, ids as text), calls one function and gets the stored row or a [`Failed`]. What was typed is checked
//! here with `domain::timetable` and `domain::groups`; what only the database can decide (a session that was
//! taught, locked or has started, a teacher not active that day, a clash at publish) comes back as
//! `db::timetable::Refusal` and is worded once by `crate::timetable`'s conversion, so both surfaces refuse the
//! same way. Drafts are the office's: the handlers check `Action::ManageSessionChanges` and
//! `Action::PublishChanges` first.
//!
//! [`publish`] and [`withdraw_exception`] commit and **then** send the further generation windows of a long
//! holiday to the queue, like the timetable publish; a lost message is repaired by the daily catch-up.

use chrono::NaiveDate;
use db::changes::drafts::{self, ChangeRow, NewChange};
use db::changes::exceptions::{self as exceptions_db, Withdrawn};
use db::changes::publish::{self as publish_db, Applied, ChangeSet};
use db::changes::Kind;
use db::context::Request;
use db::registers::RegisterMarks;
use domain::calendar as calendar_rules;
use domain::timetable as rules;
use uuid::Uuid;

use crate::calendar::{Errors, Refused};
pub use crate::extra_sessions::Pending;
use crate::jobs::{TimetableJobs, send_windows};
use crate::timetable::{Failed, Outcome};

fn invalid(errors: Errors) -> Outcome<()> {
    if errors.is_empty() { Ok(()) } else { Err(Failed::Refused(Refused::Invalid(errors))) }
}

fn internal(what: &str) -> Failed {
    Failed::Refused(Refused::Internal(what.to_string()))
}

/// What a person asked for when drafting a change. Blank text is "not given"; for a room or a teacher an
/// **explicit** blank is a value ("no room", "no teacher"): `room_id` and `teacher_id` are `None` when the field
/// was not sent at all and `Some("")` when it was sent empty.
#[derive(Clone, Debug, Default)]
pub struct ChangeForm {
    pub kind: String,
    pub session_id: String,
    pub reason: String,
    pub room_id: Option<String>,
    pub start_time: String,
    pub end_time: String,
    pub teacher_id: Option<String>,
    pub group_id: String,
    pub session_date: String,
}

fn optional_id(text: &Option<String>, field: &'static str, errors: &mut Errors) -> Option<Option<Uuid>> {
    let text = text.as_deref()?.trim();
    if text.is_empty() {
        return Some(None);
    }
    match Uuid::parse_str(text) {
        Ok(id) => Some(Some(id)),
        Err(_) => {
            errors.insert(field, "validation-choice-invalid");
            None
        }
    }
}

fn required_id(text: &str, field: &'static str, errors: &mut Errors) -> Option<Uuid> {
    let text = text.trim();
    if text.is_empty() {
        errors.insert(field, "validation-required");
        return None;
    }
    Uuid::parse_str(text).map_err(|_| errors.insert(field, "validation-choice-invalid")).ok()
}

/// Drafts a change after checking what was typed; the database then checks the session.
pub async fn draft(req: &Request<'_>, id: Uuid, form: &ChangeForm) -> Outcome<ChangeRow> {
    let mut errors = Errors::new();
    let kind = Kind::parse(&form.kind).or_else(|| {
        errors.insert("kind", if form.kind.trim().is_empty() { "validation-required" } else { "validation-choice-invalid" });
        None
    });
    let reason = domain::groups::reason(&form.reason).map_err(|key| errors.insert("reason", key)).ok();
    let Some(kind) = kind else {
        invalid(errors)?;
        return Err(internal("checked above"));
    };
    let session_id = if kind == Kind::Add { None } else { required_id(&form.session_id, "session_id", &mut errors) };
    let mut new = NewChange { id, kind, session_id, reason: reason.clone().unwrap_or_default(), room_id: None, times: None, teacher_id: None, group_id: None, session_date: None };
    match kind {
        Kind::Room => {
            // A room change always states the room: blank means "no room".
            new.room_id = Some(optional_id(&Some(form.room_id.clone().unwrap_or_default()), "room_id", &mut errors).flatten());
        }
        Kind::Teacher => {
            new.teacher_id = Some(optional_id(&Some(form.teacher_id.clone().unwrap_or_default()), "teacher_id", &mut errors).flatten());
        }
        Kind::Time => {
            new.times = rules::slot_times(&form.start_time, &form.end_time).map_err(|(field, key)| errors.insert(field, key)).ok();
        }
        Kind::Add => {
            new.group_id = required_id(&form.group_id, "group_id", &mut errors);
            new.session_date = calendar_rules::parse_date(&form.session_date).map_err(|key| errors.insert("session_date", key)).ok();
            new.times = rules::slot_times(&form.start_time, &form.end_time).map_err(|(field, key)| errors.insert(field, key)).ok();
            new.teacher_id = optional_id(&form.teacher_id, "teacher_id", &mut errors);
            new.room_id = optional_id(&form.room_id, "room_id", &mut errors);
        }
        Kind::Cancel | Kind::Restore => {}
    }
    invalid(errors)?;
    let marks = RegisterMarks::new(&req.tx);
    Ok(drafts::create(req, &marks, &new).await?)
}

/// Throws a drafted change away.
pub async fn discard(req: &Request<'_>, id: Uuid) -> Outcome<ChangeRow> {
    Ok(drafts::discard(req, id).await?)
}

/// The drafts a person ticked: ids as text.
#[derive(Clone, Debug, Default)]
pub struct SetForm {
    pub session_change_ids: Vec<String>,
    pub calendar_exception_ids: Vec<String>,
    /// Tell the guardians of the affected groups (FR-025); the teachers always are.
    pub notify_families: bool,
}

fn set_of(form: &SetForm) -> Outcome<ChangeSet> {
    let mut errors = Errors::new();
    let parse = |list: &[String], field: &'static str, errors: &mut Errors| -> Vec<Uuid> {
        list.iter()
            .filter(|t| !t.trim().is_empty())
            .filter_map(|t| Uuid::parse_str(t.trim()).map_err(|_| errors.insert(field, "validation-choice-invalid")).ok())
            .collect()
    };
    let set = ChangeSet {
        session_changes: parse(&form.session_change_ids, "session_change_ids", &mut errors),
        exceptions: parse(&form.calendar_exception_ids, "calendar_exception_ids", &mut errors),
    };
    if set.is_empty() && errors.is_empty() {
        errors.insert("session_change_ids", "changes-error-empty");
    }
    invalid(errors)?;
    Ok(set)
}

/// What publishing the chosen drafts would do. Nothing is written.
pub async fn preview(req: &Request<'_>, form: &SetForm) -> Outcome<Applied> {
    let set = set_of(form)?;
    let today = db::timetable::today(req).await?;
    let marks = RegisterMarks::new(&req.tx);
    Ok(publish_db::preview(req, &marks, today, &set).await?)
}

/// Publishes the chosen drafts as one publication, commits, and sends the further generation windows of a
/// long holiday to the queue. The request is consumed: a refusal drops it and nothing is kept. The caller drops its
/// connection, then hands what is left to tell to [`announce`].
pub async fn publish(req: Request<'_>, queue: &dyn TimetableJobs, publication_id: Uuid, form: &SetForm) -> Outcome<(Applied, Pending)> {
    let applied = async {
        let set = set_of(form)?;
        let today = db::timetable::today(&req).await?;
        let marks = RegisterMarks::new(&req.tx);
        let applied = publish_db::publish(&req, &marks, publication_id, today, &set).await?;
        let told = db::changes::notices::announce(&req, publication_id, form.notify_families).await?;
        // A drafted extra session published here has 039's own notice and alerts.
        let mut pending = crate::extra_sessions::pending(&req.tx).await?;
        pending.outbox.extend(told.outbox);
        pending.alerts.extend(told.alerts.into_iter().filter(|id| !pending.alerts.contains(id)).collect::<Vec<_>>());
        Ok((applied, pending))
    }
    .await;
    let school = req.actor.school_id;
    let (applied, pending) = crate::timetable::settle(req, applied).await?;
    let _ = send_windows(queue, school, applied.publication.id, &applied.windows).await;
    Ok((applied, pending))
}

/// After the commit, with the connection given back: the staff alerts and the families' notices (FR-025). What is
/// missed here is sent by the sweeps.
pub async fn announce(db: &crate::http::Db, queue: Option<&crate::jobs::EventsQueue>, school: Uuid, pending: Pending, now_ms: u64) {
    crate::extra_sessions::announce(db, queue, school, pending, now_ms).await;
}

/// Withdraws a published holiday or closure (the reason is required), commits, and queues the generation
/// windows of the dates it gives back.
pub async fn withdraw_exception(req: Request<'_>, queue: &dyn TimetableJobs, publication_id: Uuid, id: Uuid, reason: &str) -> Outcome<Withdrawn> {
    let done = async {
        let reason = domain::groups::reason(reason).map_err(|key| Failed::Refused(Refused::Invalid(Errors::from([("reason", key)]))))?;
        let today = db::timetable::today(&req).await?;
        Ok(exceptions_db::withdraw(&req, id, publication_id, today, &reason).await?)
    }
    .await;
    let school = req.actor.school_id;
    let done = crate::timetable::settle(req, done).await?;
    let _ = send_windows(queue, school, done.publication.id, &done.windows).await;
    Ok(done)
}

/// The first day of a week for a date, on the school's first teaching day: `week_start` is an ISO weekday.
pub fn week_of(date: NaiveDate, week_start: i16) -> (NaiveDate, NaiveDate) {
    use chrono::Datelike;
    let offset = (date.weekday().number_from_monday() as i64 - week_start as i64).rem_euclid(7);
    let from = date - chrono::Duration::days(offset);
    (from, from + chrono::Duration::days(7))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn a_week_starts_on_the_schools_first_day() {
        // 2027-03-10 is a Wednesday.
        assert_eq!(week_of(d(2027, 3, 10), 1), (d(2027, 3, 8), d(2027, 3, 15)));
        // A Saturday-first school: the week of that Wednesday starts the Saturday before.
        assert_eq!(week_of(d(2027, 3, 10), 6), (d(2027, 3, 6), d(2027, 3, 13)));
        assert_eq!(week_of(d(2027, 3, 6), 6), (d(2027, 3, 6), d(2027, 3, 13)));
    }

    #[test]
    fn nothing_ticked_is_refused() {
        assert!(set_of(&SetForm::default()).is_err());
        let one = SetForm { session_change_ids: vec![Uuid::nil().to_string()], ..SetForm::default() };
        assert!(set_of(&one).is_ok());
        let bad = SetForm { calendar_exception_ids: vec!["nope".into()], ..SetForm::default() };
        assert!(set_of(&bad).is_err());
    }
}
