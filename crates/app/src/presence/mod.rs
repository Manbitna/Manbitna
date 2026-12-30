//! Guardian presence requests (038): the words and JSON of the three projections (office, guardian,
//! MCP; data-model.md Projections), the notice text of the 005 item, what happens after a commit
//! (announce the pushes, schedule the escalation checks) and the office's «يحتاج انتباهك» cards.
//! Nothing here logs a pupil name, reason or note (FR-003, SC-005).

pub mod cards;

use chrono::{DateTime, Utc};
use db::presence::{AnswerRow, GuardianState, HistoryRow, OfficeDetail, RequestView, RowState, Summary};
use domain::presence::{AnswerKind, Reason, SlotPolicy, State};
use i18n::{Args, Gender};
use serde_json::{Value, json};
use uuid::Uuid;

use i18n::Translator;
use crate::inbox::delivery::{self, Work};
use crate::jobs::EventsQueue;
use crate::render::SchoolFormat;

/// Who reads a projection: the reason is dropped for MCP callers on every urgent request (FR-039).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Viewer {
    Office,
    Mcp,
}

/// The school's own language: the item text guardians of any language share (005 stores one body).
pub fn school_translator(actor: &db::context::Actor) -> Translator {
    Translator::new(
        i18n::Lang::parse(&actor.school.default_language).unwrap_or(i18n::Lang::DEFAULT),
        arabic::DigitSystem::from_code(&actor.school.digit_system).unwrap_or(arabic::DigitSystem::Latn),
    )
}

pub fn gender(form: Option<&str>) -> Gender {
    if form == Some("f") { Gender::Female } else { Gender::Male }
}

pub fn relationship(tr: Translator, code: &str) -> String {
    tr.t(&format!("relationship-{}", code.replace('_', "-")))
}

pub fn reason_label(tr: Translator, reason: Reason) -> String {
    tr.t(reason.label_key())
}

/// «مكتب الإدارة» when no place was typed (FR-010).
pub fn waiting_place(tr: Translator, place: Option<&str>) -> String {
    place.map_or_else(|| tr.t("presence-waiting-place-default"), str::to_string)
}

/// The item's text in the school language: its first line is the guardian's Home card title
/// (005 FR-033). No reason, no note: the detail shows those.
pub fn notice_body(tr: Translator, urgent: bool, subject: Option<&str>) -> String {
    if urgent { tr.t("presence-title-urgent") } else { subject.map_or_else(|| tr.t("presence-title-meeting"), str::to_string) }
}

pub fn title(tr: Translator, r: &RequestView) -> String {
    notice_body(tr, r.urgent, r.subject.as_deref())
}

/// The guardian's in-app text of a group request (FR-010 preview).
pub fn group_message(tr: Translator, why: Reason, place: Option<&str>) -> String {
    tr.t_args(
        "presence-group-message",
        &Args::new()
            .str("reason", reason_label(tr, why))
            .str("place", waiting_place(tr, place)),
    )
}

pub fn slot_label(fmt: &SchoolFormat, tr: Translator, starts_at: DateTime<Utc>, minutes: i16) -> String {
    tr.t_args(
        "presence-slot",
        &Args::new().str("when", fmt.datetime(starts_at)).num("minutes", i64::from(minutes)),
    )
}

/// An answer as the office and co-guardians read it, gendered by the guardian (FR-013, FR-016).
pub fn answer_label(tr: Translator, fmt: &SchoolFormat, a: &AnswerRow, g: Gender, slots: &[db::presence::Slot]) -> String {
    let args = Args::new().gender(g);
    match a.kind {
        AnswerKind::Coming => match a.eta_min {
            Some(m) => tr.t_args("presence-answer-coming", &args.num("minutes", i64::from(m))),
            None => tr.t_args("presence-answer-coming-no-eta", &args),
        },
        AnswerKind::SomeoneElse => tr.t_args(
            "presence-answer-someone-else",
            &args
                .str("name", a.other_name.clone().unwrap_or_default())
                .str("relationship", a.other_relationship.clone().unwrap_or_default())
                .num("minutes", i64::from(a.eta_min.unwrap_or(0))),
        ),
        AnswerKind::CallMe => tr.t_args("presence-answer-call-me", &args),
        AnswerKind::Slot => {
            let slot = slots.iter().find(|s| Some(s.id) == a.slot_id);
            tr.t_args(
                "presence-answer-slot",
                &args.str("slot", slot.map(|s| slot_label(fmt, tr, s.starts_at, s.duration_min)).unwrap_or_default()),
            )
        }
        AnswerKind::Propose => tr.t_args(
            "presence-answer-propose",
            &args.str("when", a.proposed_at.map(|t| fmt.datetime(t)).unwrap_or_default()),
        ),
    }
}

pub fn row_state_label(tr: Translator, s: RowState) -> String {
    tr.t(match s {
        RowState::CallMe => "presence-row-call-me",
        RowState::NoGuardian => "presence-row-no-guardian",
        RowState::NotReached => "presence-row-not-reached",
        RowState::NoAnswer => "presence-row-no-answer",
        RowState::Coming => "presence-row-coming",
        RowState::SomeoneElse => "presence-row-someone-else",
        RowState::Answered => "presence-row-answered",
        RowState::HandedOver => "presence-row-handed-over",
        RowState::Cancelled => "presence-row-cancelled",
        RowState::Closed => "presence-row-closed",
    })
}

pub fn state_label(tr: Translator, s: State) -> String {
    tr.t(match s {
        State::Open => "presence-state-open",
        State::HandedOver => "presence-state-handed-over",
        State::Closed => "presence-state-closed",
        State::Cancelled => "presence-state-cancelled",
    })
}

/// A waiting time as people read it: minutes under an hour, hours and minutes under a day, then days,
/// each with its Fluent plural.
pub fn duration_label(tr: Translator, minutes: i64) -> String {
    let m = minutes.max(0);
    let count = |key: &str, n: i64| tr.t_args(key, &Args::new().num("count", n));
    match m {
        0..60 => count("presence-duration-minutes", m),
        60..1440 => {
            let hours = count("presence-duration-hours", m / 60);
            match m % 60 {
                0 => hours,
                rest => tr.t_args(
                    "presence-duration-and",
                    &Args::new().str("first", hours).str("second", count("presence-duration-minutes", rest)),
                ),
            }
        }
        _ => count("presence-duration-days", m / 1440),
    }
}

/// What a reminder did, in words (FR-065); empty when everybody had already answered.
pub fn reminded_label(tr: Translator, told: db::presence::Reminded) -> String {
    let args = Args::new().num("total", told.reminded).num("unreachable", told.unreachable);
    match (told.reminded, told.unreachable) {
        (0, 0) => String::new(),
        (0, _) => tr.t("presence-app-remind-nobody"),
        (_, 0) => tr.t_args("presence-app-reminded", &args),
        _ => tr.t_args("presence-app-reminded-some", &args),
    }
}

/// «ردود الأولياء 13/18» (FR-022).
pub fn replies_label(tr: Translator, answered: i64, total: i64) -> String {
    tr.t_args("presence-replies", &Args::new().num("answered", answered).num("total", total))
}

/// A guardian row's words: the answer if any, else the state.
pub fn guardian_label(tr: Translator, fmt: &SchoolFormat, g: &GuardianState, r: &RequestView) -> String {
    match (&g.answer, r.state) {
        (Some(a), State::Open) => answer_label(tr, fmt, a, gender(g.form.as_deref()), &r.slots),
        _ => row_state_label(tr, g.row_state(r.state)),
    }
}

fn answer_json(tr: Translator, fmt: &SchoolFormat, a: &AnswerRow, g: Gender, slots: &[db::presence::Slot]) -> Value {
    json!({
        "kind": a.kind.json(), "label": answer_label(tr, fmt, a, g, slots), "etaMin": a.eta_min,
        "otherName": a.other_name, "otherRelationship": a.other_relationship, "slotId": a.slot_id,
        "proposedAt": a.proposed_at.map(|t| t.to_rfc3339()), "at": a.at.to_rfc3339(),
    })
}

fn minutes_since(at: DateTime<Utc>, now: DateTime<Utc>) -> i64 {
    (now - at).num_minutes().max(0)
}

/// Counts by answer for a set of pupils (FR-021).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    pub coming: i64,
    pub someone_else: i64,
    pub call_me: i64,
    pub no_guardian: i64,
    pub no_answer: i64,
    pub not_reached: i64,
    pub handed_over: i64,
    pub answered: i64,
    pub total: i64,
}

impl Counts {
    pub fn of(rows: &[Summary]) -> Counts {
        let mut c = Counts::default();
        for s in rows.iter().filter(|s| s.request.state != State::Cancelled) {
            c.total += 1;
            c.answered += i64::from(s.answered());
            match s.state {
                RowState::Coming => c.coming += 1,
                RowState::SomeoneElse => c.someone_else += 1,
                RowState::CallMe => c.call_me += 1,
                RowState::NoAnswer => c.no_answer += 1,
                RowState::NoGuardian => c.no_guardian += 1,
                RowState::NotReached => c.not_reached += 1,
                RowState::HandedOver => c.handed_over += 1,
                _ => {}
            }
        }
        c
    }

    pub fn json(&self) -> Value {
        json!({"coming": self.coming, "someoneElse": self.someone_else, "callMe": self.call_me,
               "noAnswer": self.no_answer, "notReached": self.not_reached, "noGuardian": self.no_guardian, "handedOver": self.handed_over,
               "answered": self.answered, "total": self.total})
    }
}

/// One list row (openapi `TrackingRow`).
pub fn row_json(tr: Translator, fmt: &SchoolFormat, s: &Summary, now: DateTime<Utc>) -> Value {
    let first = s.guardians.first();
    let answer = s.guardians.iter().find_map(|g| {
        g.answer.as_ref().map(|a| answer_label(tr, fmt, a, gender(g.form.as_deref()), &s.request.slots))
    });
    json!({
        "requestId": s.request.id, "groupId": s.request.group_id, "studentId": s.request.student_id,
        "studentName": s.request.student_name, "urgent": s.request.urgent,
        "firstGuardian": first.map(|g| format!("{} ({})", g.name, relationship(tr, &g.relationship))),
        "state": s.state.json(), "noGuardian": s.state == RowState::NoGuardian,
        "stateLabel": row_state_label(tr, s.state), "answerLabel": answer,
        "minutesSince": minutes_since(s.request.sent_at, now),
        "sinceLabel": duration_label(tr, minutes_since(s.request.sent_at, now)),
        "answered": s.answered(), "escalated": s.escalated(),
    })
}

fn slots_json(fmt: &SchoolFormat, tr: Translator, r: &RequestView) -> Value {
    json!(r.slots.iter().map(|s| json!({
        "id": s.id, "startsAt": s.starts_at.to_rfc3339(), "durationMin": s.duration_min,
        "label": slot_label(fmt, tr, s.starts_at, s.duration_min),
    })).collect::<Vec<_>>())
}

fn handover_json(tr: Translator, r: &RequestView) -> Value {
    r.handover.as_ref().map_or(Value::Null, |h| {
        let rel = h.relationship.as_deref().map(|rel| if h.guardian_relationship_code { relationship(tr, rel) } else { rel.to_string() });
        json!({
            "collector": match rel { Some(rel) => format!("{} ({rel})", h.collector), None => h.collector.clone() },
            "at": h.at.to_rfc3339(), "recordedBy": h.recorded_by,
        })
    })
}

/// The fields every projection shares; `reason` only when `show_reason`.
fn base_json(tr: Translator, fmt: &SchoolFormat, r: &RequestView, show_reason: bool, viewer: &str) -> Value {
    let reason = r.reason.filter(|_| show_reason);
    json!({
        "id": r.id, "viewer": viewer, "studentId": r.student_id, "studentName": r.student_name,
        "title": title(tr, r), "urgency": if r.urgent { "urgent" } else { "nonUrgent" },
        // Left out for `session_cancelled`: installed iPhone apps refuse an enum value they do not know (R18).
        "reason": reason.filter(|r| *r != Reason::SessionCancelled).map(Reason::json), "reasonLabel": reason.map(|x| reason_label(tr, x)),
        "note": r.note, "waitingPlace": r.urgent.then(|| waiting_place(tr, r.waiting_place.as_deref())),
        "subject": r.subject, "message": r.message, "slots": slots_json(fmt, tr, r),
        "slotPolicy": r.slot_policy.map(SlotPolicy::json), "replyBy": r.reply_by.map(|d| d.to_string()),
        "state": r.state.json(), "stateLabel": state_label(tr, r.state), "sentAt": r.sent_at.to_rfc3339(),
        "sentBy": r.sent_by, "groupId": r.group_id, "escalated": r.escalation_level > 0,
        "handover": handover_json(tr, r), "cancelReason": r.cancel_reason,
    })
}

/// One history line (openapi `HistoryEvent`); the reason is never in it.
pub fn history_line(tr: Translator, fmt: &SchoolFormat, h: &HistoryRow, r: &RequestView) -> String {
    let args = Args::new();
    match h.kind.as_str() {
        "answered" => match &h.answer {
            Some((who, a)) => tr.t_args(
                "presence-history-answered",
                &args.str("who", who.clone()).str("answer", answer_label(tr, fmt, a, Gender::Male, &r.slots)),
            ),
            None => tr.t("presence-history-answered-plain"),
        },
        "escalated" => tr.t_args(
            "presence-history-escalated",
            &args.str("name", h.data["targetName"].as_str().unwrap_or_default().to_string()),
        ),
        "reminded" => tr.t_args("presence-history-reminded", &args.num("count", h.data["count"].as_i64().unwrap_or(0))),
        "cancelled" => tr.t_args(
            "presence-history-cancelled",
            &args.str("reason", h.data["reason"].as_str().unwrap_or_default().to_string()),
        ),
        "handed_over" => tr.t_args(
            "presence-history-handed-over",
            &args.str("collector", handover_json(tr, r)["collector"].as_str().unwrap_or_default().to_string()),
        ),
        kind => tr.t(&format!("presence-history-{}", kind.replace('_', "-"))),
    }
}

fn history_json(tr: Translator, fmt: &SchoolFormat, d: &OfficeDetail) -> Value {
    // `called` events are shown from the call rows, which carry the outcome (FR-024).
    let mut items: Vec<(DateTime<Utc>, Value)> = d
        .history
        .iter()
        .filter(|h| h.kind != "called")
        .map(|h| {
            (h.at, json!({
                "kind": kind_json(&h.kind), "at": h.at.to_rfc3339(),
                "actor": h.actor.clone().unwrap_or_else(|| tr.t("presence-actor-system")),
                "label": history_line(tr, fmt, h, &d.request),
            }))
        })
        .collect();
    for c in &d.calls {
        let outcome = c.outcome.as_deref().map_or_else(
            || tr.t("presence-call-no-outcome"),
            |o| tr.t(&format!("contact-outcome-{o}")),
        );
        items.push((c.at, json!({
            "kind": "called", "at": c.at.to_rfc3339(), "actor": c.by,
            "label": tr.t_args("presence-history-called", &Args::new().str("guardian", c.guardian.clone()).str("outcome", outcome)),
        })));
    }
    items.sort_by_key(|(at, _)| *at);
    json!(items.into_iter().map(|(_, v)| v).collect::<Vec<_>>())
}

fn kind_json(kind: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for ch in kind.chars() {
        if ch == '_' {
            upper = true;
        } else if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Office projection (FR-021, FR-032) or, for MCP, the same without the urgent reason (FR-039).
pub fn office_json(tr: Translator, fmt: &SchoolFormat, d: &OfficeDetail, viewer: Viewer, can_call: bool, now: DateTime<Utc>) -> Value {
    let r = &d.request;
    let show_reason = viewer == Viewer::Office || !r.urgent;
    let mut v = base_json(tr, fmt, r, show_reason, "office");
    let summary = Summary { request: r.clone(), guardians: d.guardians.clone(), state: db::presence::pupil_state(r.state, &d.guardians) };
    v["recipients"] = json!(d.guardians.iter().map(|g| {
        let state = g.row_state(r.state);
        json!({
            "guardianId": g.guardian_id, "name": g.name, "relationship": relationship(tr, &g.relationship),
            "state": state.json(), "stateLabel": guardian_label(tr, fmt, g, r),
            "answer": g.answer.as_ref().map(|a| answer_json(tr, fmt, a, gender(g.form.as_deref()), &r.slots)),
            "appActive": g.app_active, "openedAt": g.opened_at.map(|t| t.to_rfc3339()),
        })
    }).collect::<Vec<_>>());
    v["counts"] = Counts::of(std::slice::from_ref(&summary)).json();
    v["canCall"] = json!(can_call && viewer == Viewer::Office);
    v["history"] = history_json(tr, fmt, d);
    v["escalatedTo"] = json!(d.escalated_to);
    v["minutesSince"] = json!(minutes_since(r.sent_at, now));
    v["noGuardian"] = json!(summary.state == RowState::NoGuardian);
    v
}

/// The guardian's answer buttons, gendered by the guardian (FR-013).
pub fn guardian_labels(tr: Translator, g: Gender) -> Value {
    let args = Args::new().gender(g);
    json!({
        "coming": tr.t_args("presence-button-coming", &args),
        "someoneElse": tr.t("presence-button-someone-else"),
        "callMe": tr.t("presence-button-call-me"),
        "waiting": tr.t_args("presence-waiting-for-you", &Args::new().gender(g)),
    })
}

/// Guardian projection (FR-016, FR-017): own answer, co-guardians' answers without numbers.
pub fn guardian_json(tr: Translator, fmt: &SchoolFormat, d: &db::presence::GuardianDetail, me: Gender) -> Value {
    let r = &d.request;
    let mut v = base_json(tr, fmt, r, true, "guardian");
    v["myAnswer"] = d.me.answer.as_ref().map_or(Value::Null, |a| answer_json(tr, fmt, a, me, &r.slots));
    v["labels"] = guardian_labels(tr, me);
    v["coGuardians"] = json!(d.others.iter().map(|g| json!({
        "name": g.name, "relationship": relationship(tr, &g.relationship),
        "answer": g.answer.as_ref().map(|a| answer_json(tr, fmt, a, gender(g.form.as_deref()), &r.slots)),
    })).collect::<Vec<_>>());
    v["schoolPhone"] = json!(d.school_phone);
    v["canAnswer"] = json!(r.state == State::Open);
    v
}

/// After the commit of a send: announce the pushes and schedule the two escalation checks (R6,
/// decision 5). A lost message is caught by the tick backstop.
pub async fn after_send(queue: Option<&EventsQueue>, school: Uuid, intents: Vec<Uuid>, urgent: &[(Uuid, Option<DateTime<Utc>>)], delay_minutes: i16) {
    // One batch for every pupil's alert (the foundation's `announce_all`, FR-045).
    delivery::announce_all(queue, school, intents).await;
    let Some(queue) = queue else { return };
    for (work, delay) in escalation_work(school, urgent, delay_minutes) {
        // A lost check is caught by the escalation backstop.
        let _ = queue.send_inbox_delayed(&work, delay).await;
    }
}

/// FR-045: per level, one delayed message per 25 urgent requests, whatever the group's size.
/// `(work, delay in seconds)`.
pub fn escalation_work(school: Uuid, urgent: &[(Uuid, Option<DateTime<Utc>>)], delay_minutes: i16) -> Vec<(Vec<Work>, u32)> {
    let due: Vec<Uuid> = urgent.iter().filter(|(_, next)| next.is_some()).map(|(id, _)| *id).collect();
    let delay = u32::try_from(delay_minutes).unwrap_or(10) * 60;
    [1_i16, 2]
        .into_iter()
        .filter(|_| !due.is_empty())
        .map(|level| {
            let work = due
                .chunks(25)
                .map(|ids| Work::PresenceEscalate { school_id: school, request_ids: ids.to_vec(), level })
                .collect();
            (work, delay * u32::try_from(level).unwrap_or(1))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-045: a 40-pupil group request's escalation checks are four delayed messages (two per level),
    /// besides the one announce batch of `delivery::announce_all`.
    #[test]
    fn a_group_send_schedules_a_few_escalation_messages() {
        let urgent: Vec<_> = (0..40u128).map(|i| (Uuid::from_u128(i), Some(Utc::now()))).collect();
        let calls = escalation_work(Uuid::nil(), &urgent, 10);
        assert_eq!(calls.iter().map(|(_, d)| *d).collect::<Vec<_>>(), vec![600, 1200]);
        for (work, _) in &calls {
            assert_eq!(work.len(), 2);
            assert!(work.iter().all(|w| matches!(w, Work::PresenceEscalate { request_ids, .. } if request_ids.len() <= 25)));
        }
        assert!(escalation_work(Uuid::nil(), &[(Uuid::nil(), None)], 10).is_empty(), "nothing due, nothing sent");
    }

    #[test]
    fn waiting_times_read_as_minutes_hours_or_days() {
        let tr = Translator::new(i18n::Lang::parse("en").unwrap(), arabic::DigitSystem::Latn);
        assert_eq!(duration_label(tr, 1), "1 minute");
        assert_eq!(duration_label(tr, 45), "45 minutes");
        assert_eq!(duration_label(tr, 120), "2 hours");
        assert_eq!(duration_label(tr, 894), "14 hours 54 minutes");
        assert_eq!(duration_label(tr, 3 * 1440 + 5), "3 days");
        let ar = Translator::new(i18n::Lang::parse("ar").unwrap(), arabic::DigitSystem::Latn);
        assert!(duration_label(ar, 877).contains("ساعة"), "{}", duration_label(ar, 877));
        assert!(!duration_label(ar, 877).contains("877"));
    }

    #[test]
    fn history_kinds_are_camel_case() {
        assert_eq!(kind_json("handed_over"), "handedOver");
        assert_eq!(kind_json("reason_removed"), "reasonRemoved");
        assert_eq!(kind_json("sent"), "sent");
    }
}

/// The schools a tick job of 038 visits (the demo copies in a demo build).
pub(crate) async fn job_schools(db: &crate::http::Db, now_ms: u64) -> Result<Vec<Uuid>, crate::jobs::JobError> {
    let conn = db.lease().await.map_err(|e| crate::jobs::JobError(e.to_string()))?;
    #[cfg(feature = "demo")]
    let schools = db::demo::inbox_copies(&*conn, None).await?;
    #[cfg(not(feature = "demo"))]
    let schools = db::context::active_school_ids(&*conn).await?;
    Ok(crate::jobs::sweep_schools(&schools, now_ms))
}

fn instant(now_ms: u64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(i64::MAX)).unwrap_or_default()
}

/// R6 backstop (every tick): escalates urgent requests whose delayed check was lost, then announces
/// the pushes. Returns how many escalations were written.
pub async fn escalate_backstop(db: &crate::http::Db, queue: &dyn crate::jobs::EventsJobs, now_ms: u64) -> Result<usize, crate::jobs::JobError> {
    let mut written = 0;
    for school_id in job_schools(db, now_ms).await? {
        let mut conn = db.lease().await.map_err(|e| crate::jobs::JobError(e.to_string()))?;
        let job = db::context::begin_job(&mut conn, school_id, crate::jobs::job_id(now_ms)).await?;
        let done = db::presence::escalate_overdue(&job, instant(now_ms)).await?;
        job.commit().await?;
        written += done.len();
        let alert_ids: Vec<Uuid> = done.into_iter().map(|(_, alert)| alert).collect();
        if !alert_ids.is_empty() {
            // A failed send leaves the alerts for the staff alert sweep.
            let _ = queue.send_inbox(&[Work::StaffAlerts { school_id, alert_ids }]).await;
        }
    }
    Ok(written)
}

/// R4 (daily, gate G2): removes the medical label of requests closed long enough ago.
pub async fn retention(db: &crate::http::Db, now_ms: u64) -> Result<u64, crate::jobs::JobError> {
    let mut removed = 0;
    for school_id in job_schools(db, now_ms).await? {
        let mut conn = db.lease().await.map_err(|e| crate::jobs::JobError(e.to_string()))?;
        let job = db::context::begin_job(&mut conn, school_id, crate::jobs::job_id(now_ms)).await?;
        removed += db::presence::retention(&job, instant(now_ms)).await?;
        job.commit().await?;
    }
    Ok(removed)
}
