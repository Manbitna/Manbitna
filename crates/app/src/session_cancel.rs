//! Cancelling a session from anywhere (038 FR-047 to FR-062): the one confirmation the web page, the JSON
//! API and MCP show, the words of the families' notice, and the write with its optional group request in
//! one transaction. Who may act is `domain::session_cancel`; the writes are `db::session_cancel`.

use chrono::{Datelike, NaiveDate, NaiveTime};
use db::context::{Actor, Request};
use db::presence::{GroupPupil, GroupSent};
use db::session_cancel::{self as store, Cancel, Done, Refusal, View};
use domain::extra_sessions::Channel;
use domain::session_cancel::{self as rules, Offer, Reason};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::extra_sessions::Pending;
use crate::http::{Db, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::presence as words;
use crate::render::SchoolFormat;

/// What the confirmation shows. Reading it writes nothing.
pub struct Preview {
    pub view: View,
    /// «الأولى أ · الأربعاء 23 ديسمبر · 08:00–09:00».
    pub label: String,
    pub refusal: Option<rules::Refusal>,
    pub offer: Offer,
    /// The notice families would read, in the school's language.
    pub notice: Option<String>,
    /// The pupils a group request would cover, when calling the guardians is possible.
    pub pupils: Option<Vec<GroupPupil>>,
    pub can_restore: bool,
    pub can_call_after: bool,
}

pub fn label(tr: Translator, fmt: &SchoolFormat, group: &str, date: NaiveDate, start: NaiveTime, end: NaiveTime) -> String {
    let day = tr.t(&format!("weekday-{}", date.weekday().number_from_monday()));
    format!("{group} · {day} {} · \u{2066}{}\u{2069}", fmt.date(date), crate::schedule::span(fmt, start, end))
}

/// The confirmation of one session for the actor; `None` when the school has no such session.
pub async fn preview(req: &Request<'_>, tr: Translator, session: Uuid) -> db::Result<Option<Preview>> {
    let Some(view) = store::view(req, session).await? else {
        return Ok(None);
    };
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let refusal = rules::may_cancel(view.facts).err();
    let offer = rules::offer(view.facts);
    let can_call_after = rules::may_call_after(view.facts);
    let pupils = if can_call_after || (refusal.is_none() && offer.call) {
        match db::presence::group_preview(req, session).await {
            Ok(p) => Some(p),
            Err(db::presence::Refusal::Db(e)) => return Err(e),
            Err(_) => None,
        }
    } else {
        None
    };
    let school_tr = words::school_translator(&req.actor);
    let notice = (refusal.is_none() && offer.notice).then(|| {
        let school_fmt = SchoolFormat::new(&req.actor.school, school_tr);
        notice_body(
            school_tr,
            false,
            &view.group_label,
            &school_fmt.date(view.date),
            &school_fmt.digits(&hm(view.start)),
            &school_fmt.digits(&hm(view.end)),
            view.date,
        )
    });
    Ok(Some(Preview {
        label: label(tr, &fmt, &view.group_label, view.date, view.start, view.end),
        refusal,
        offer,
        notice,
        pupils,
        can_restore: rules::may_restore(view.facts),
        can_call_after,
        view,
    }))
}

pub fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// FR-056, FR-059: the group, the day, the date and the time, and that the session is cancelled or takes
/// place again. Its first line is the title. Never the reason, a teacher or a pupil.
#[allow(clippy::too_many_arguments)]
pub fn notice_body(tr: Translator, restored: bool, group: &str, date: &str, start: &str, end: &str, on: NaiveDate) -> String {
    let (title, body) = if restored {
        ("session-cancel-notice-restored-title", "session-cancel-notice-restored-body")
    } else {
        ("session-cancel-notice-title", "session-cancel-notice-body")
    };
    let day = tr.t(&format!("weekday-{}", on.weekday().number_from_monday()));
    [
        tr.t_args(title, &Args::new().str("group", group.to_string())),
        tr.t_args(body, &Args::new().str("day", day).str("date", date.to_string()).str("start", start.to_string()).str("to", end.to_string())),
        tr.t("session-cancel-notice-week"),
    ]
    .join("\n")
}

/// The reason in the reader's words: the choice, or what was typed.
pub fn reason_label(tr: Translator, reason: Reason, text: Option<&str>) -> String {
    match (reason, text) {
        (Reason::Other, Some(text)) => text.to_string(),
        _ => tr.t(reason.key()),
    }
}

/// One confirm, already parsed.
pub struct Input<'a> {
    pub id: Uuid,
    pub revision: &'a str,
    pub channel: Channel,
    pub reason: Option<(Reason, Option<String>)>,
    pub notify_families: bool,
    pub call_guardians: bool,
    pub waiting_place: Option<&'a str>,
    pub now_ms: u64,
}

/// A refused write.
pub enum Failure {
    Cancel(Refusal),
    /// Only the direction calls the guardians (403 `session_cancel_call_forbidden`).
    CallForbidden,
    /// Calling is over: the session ended, is not today, or the guardians were already called.
    CallClosed,
    Presence(db::presence::Refusal),
}

impl From<Refusal> for Failure {
    fn from(r: Refusal) -> Self {
        Failure::Cancel(r)
    }
}
impl From<db::Error> for Failure {
    fn from(e: db::Error) -> Self {
        Failure::Cancel(Refusal::Db(e))
    }
}

impl Failure {
    /// The problem code, or the cause of an internal failure.
    pub fn code(self) -> Result<ProblemCode, String> {
        Ok(match self {
            Failure::Cancel(Refusal::Db(e)) | Failure::Presence(db::presence::Refusal::Db(e)) => {
                return Err(e.to_string());
            }
            Failure::Cancel(Refusal::NotFound) => ProblemCode::NotFound,
            Failure::Cancel(Refusal::Changed) => ProblemCode::SessionChanged,
            Failure::Cancel(Refusal::Clash) => ProblemCode::SlotClash,
            Failure::Cancel(Refusal::Rule(r)) => match r {
                rules::Refusal::Forbidden => ProblemCode::SessionCancelForbidden,
                rules::Refusal::AlreadyCancelled => ProblemCode::SessionAlreadyCancelled,
                rules::Refusal::HasMarks => ProblemCode::SessionHasMarks,
                rules::Refusal::Started => ProblemCode::SessionStarted,
                rules::Refusal::NotEditable => ProblemCode::SessionNotEditable,
            },
            Failure::CallForbidden => ProblemCode::SessionCancelCallForbidden,
            Failure::CallClosed | Failure::Presence(db::presence::Refusal::Closed) => ProblemCode::PresenceClosed,
            Failure::Presence(db::presence::Refusal::NotHandler) => ProblemCode::SessionCancelCallForbidden,
            Failure::Presence(db::presence::Refusal::NoRecipient) => ProblemCode::PresenceNoRecipient,
            Failure::Presence(_) => ProblemCode::ValidationFailed,
        })
    }
}

/// What to announce once the transaction is committed.
#[derive(Default)]
pub struct Sent {
    pub pending: Option<Pending>,
    pub group: Option<GroupSent>,
    pub escalation_minutes: i16,
}

/// Cancels and, when asked, calls the guardians in the same transaction (FR-062). The caller commits, drops
/// its connection, then calls [`announce`].
pub async fn cancel(req: &Request<'_>, session: Uuid, input: Input<'_>) -> Result<Sent, Failure> {
    if input.call_guardians && !req.actor.role.is_office() {
        return Err(Failure::CallForbidden);
    }
    let school_tr = words::school_translator(&req.actor);
    let note = input.reason.as_ref().map(|(r, t)| reason_label(school_tr, *r, t.as_deref()));
    let why = input.reason.as_ref().map_or(domain::presence::Reason::SessionCancelled, |(r, _)| r.presence());
    let done = store::cancel(
        req,
        session,
        &Cancel {
            id: input.id,
            revision: input.revision,
            channel: input.channel,
            reason: input.reason,
            note: note.as_deref(),
            notify_families: input.notify_families,
            now: chrono::DateTime::from_timestamp_millis(i64::try_from(input.now_ms).unwrap_or(i64::MAX)).unwrap_or_default(),
        },
    )
    .await?;
    if done.replayed {
        return Ok(Sent::default());
    }
    let group = if input.call_guardians { send_group(req, session, why, input.waiting_place, input.now_ms).await? } else { None };
    finish(req, done, group).await
}

/// Calls the guardians of a session already cancelled (FR-057).
pub async fn call_guardians(req: &Request<'_>, session: Uuid, place: Option<&str>, now_ms: u64) -> Result<Sent, Failure> {
    if !req.actor.role.is_office() {
        return Err(Failure::CallForbidden);
    }
    store::lock(req, session).await?;
    let view = store::view(req, session).await?.ok_or(Refusal::NotFound)?;
    if !rules::may_call_after(view.facts) {
        return Err(Failure::CallClosed);
    }
    let group = send_group(req, session, call_reason(&view), place, now_ms).await?;
    Ok(Sent { pending: None, group, escalation_minutes: db::presence::escalation_minutes(&req.tx).await? })
}

/// What guardians called after a cancellation are told (FR-054): the absence only when that was the reason.
pub fn call_reason(view: &View) -> domain::presence::Reason {
    let absent = match &view.last {
        Some(last) => last.reason == Some(Reason::TeacherAbsence),
        None => view.cancel_reason.as_deref() == Some("teacher_absence"),
    };
    if absent { domain::presence::Reason::TeacherAbsent } else { domain::presence::Reason::SessionCancelled }
}

/// Restores a session (FR-059).
pub async fn restore(req: &Request<'_>, session: Uuid, channel: Channel) -> Result<Sent, Failure> {
    let done = store::restore(req, session, channel).await?;
    finish(req, done, None).await
}

async fn finish(req: &Request<'_>, done: Done, group: Option<GroupSent>) -> Result<Sent, Failure> {
    // An extra session queues its own notice and staff alerts (039).
    let mut pending = crate::extra_sessions::pending(&req.tx).await?;
    pending.outbox.extend(done.outbox);
    for id in done.alerts {
        if !pending.alerts.contains(&id) {
            pending.alerts.push(id);
        }
    }
    let escalation_minutes = if group.is_some() { db::presence::escalation_minutes(&req.tx).await? } else { 0 };
    Ok(Sent { pending: Some(pending), group, escalation_minutes })
}

async fn send_group(req: &Request<'_>, session: Uuid, why: domain::presence::Reason, place: Option<&str>, now_ms: u64) -> Result<Option<GroupSent>, Failure> {
    let tr = words::school_translator(&req.actor);
    let place = place.map(str::trim).filter(|p| !p.is_empty());
    let body = group_body(tr, why, place);
    db::presence::group_send(req, session, why, place, &body, uuid_v7(now_ms)).await.map_err(Failure::Presence)
}

/// The text of the group request's 005 item: its title, then what guardians are asked to do.
pub fn group_body(tr: Translator, why: domain::presence::Reason, place: Option<&str>) -> String {
    format!("{}\n{}", words::notice_body(tr, true, None), words::group_message(tr, why, place))
}

/// After the commit, with the connection dropped: the families' notice, the staff alerts, the group
/// request's pushes and its escalation checks. A lost message is re-sent by the sweeps (FR-062).
pub async fn announce(db: &Db, queue: Option<&EventsQueue>, school: Uuid, sent: Sent, now_ms: u64) {
    if let Some(p) = sent.pending {
        crate::extra_sessions::announce(db, queue, school, p, now_ms).await;
    }
    if let Some(g) = sent.group {
        words::after_send(queue, school, g.intents, &g.requests, sent.escalation_minutes).await;
    }
}

/// The confirmation's address for one session.
pub fn cancel_href(actor: &Actor, session: Uuid) -> String {
    crate::school_host::school_path(&actor.school.slug, format_args!("/{}/sessions/{session}/cancel", actor.role.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_names_the_session_and_nothing_else() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        let on = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        for restored in [false, true] {
            let text = notice_body(tr, restored, "الأولى أ", "2026-12-23", "08:00", "09:00", on);
            for part in ["الأولى أ", "الأربعاء", "2026-12-23", "08:00", "09:00"] {
                assert!(text.contains(part), "{part}: {text}");
            }
            assert!(!text.contains("session-cancel"), "{text}");
        }
        assert!(notice_body(tr, false, "أ", "", "", "", on).contains("أُلغيت"));
    }

    #[test]
    fn guardians_are_told_of_an_absence_only_when_that_is_the_reason() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        assert!(group_body(tr, Reason::TeacherAbsence.presence(), None).contains("غياب الأستاذ"));
        for r in [Reason::SchoolCircumstance, Reason::TooFewPupils, Reason::Other] {
            let text = group_body(tr, r.presence(), None);
            assert!(text.contains("أُلغيت الحصة") && !text.contains("غياب"), "{text}");
        }
    }
}
