//! Announced absences (059): what the JSON API and the web page share. Who may ask is the policy's
//! `AnnouncePupilAbsence` and `ReadPupilAbsenceNotice`; the reason leaves here only toward them (FR-013).

use chrono::NaiveDate;
use db::context::Request;
use db::pupil_absences::{Event, Notice, Refusal, Version};
use domain::pupil_absence::{Channel, DayError};
use domain::{Action, Decision, Resource, Role};
use i18n::{Args, Translator};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::auth::Auth;
use crate::homes::InfoLine;
use crate::http::{Problem, ProblemCode};
use crate::page::member;

/// 403 for a role that never reads a report; 404 for a guardian without a verified link, so that nobody learns
/// whether the pupil exists (FR-012).
pub async fn allow(auth: &Auth, req: &Request<'_>, action: Action, student: Uuid) -> Result<(), Problem> {
    let actor = domain::Actor::Member(member(&req.actor));
    let resource = Resource::Student { school_id: req.actor.school_id, student_id: student };
    let provider = crate::Relationships::new(&req.tx);
    match crate::obs::decided(action, domain::can_with(&actor, action, &resource, &provider, req.actor.school.today).await) {
        Decision::Allow => Ok(()),
        _ if req.actor.role == Role::Guardian => Err(auth.problem(ProblemCode::NotFound)),
        _ => Err(auth.problem(ProblemCode::Forbidden)),
    }
}

/// Whether the guardian's button shows for this child: the same rule as sending.
pub async fn offered(req: &Request<'_>, student: Uuid) -> bool {
    crate::family::allows(req, Action::AnnouncePupilAbsence, student, req.actor.school.today).await
}

pub fn day_code(e: DayError) -> ProblemCode {
    match e {
        DayError::Order => ProblemCode::ValidationFailed,
        DayError::Past => ProblemCode::PupilAbsencePast,
        DayError::TooLong => ProblemCode::PupilAbsenceTooLong,
        DayError::TooFar => ProblemCode::PupilAbsenceTooFar,
    }
}

/// `active`, `over` or `cancelled`.
pub fn state(n: &Notice, today: NaiveDate) -> &'static str {
    match n.current() {
        v if v.cancelled => "cancelled",
        v if v.span.over(today) => "over",
        _ => "active",
    }
}

pub const fn event_code(e: Event) -> &'static str {
    match e {
        Event::Reported => "reported",
        Event::Changed => "changed",
        Event::Cancelled => "cancelled",
    }
}

/// FR-018: a guardian learns that another guardian or the administration made a version, never who.
pub fn by(v: &Version, me: Uuid) -> &'static str {
    match v {
        v if v.actor_id == me => "you",
        v if v.actor_office => "office",
        _ => "guardian",
    }
}

fn version_json(req: &Request<'_>, n: &Notice, i: usize) -> Value {
    let v = &n.versions[i];
    let mut out = json!({
        "version": v.version, "event": event_code(n.event(i)),
        "firstDay": v.span.first.to_string(), "lastDay": v.span.last.to_string(),
        "at": v.at.to_rfc3339(), "by": by(v, req.actor.membership_id),
    });
    if let Some(c) = v.category {
        out["category"] = json!(c.code());
    }
    if req.actor.role.is_office() {
        out["byName"] = json!(v.actor_name);
        out["channel"] = json!(v.channel.code());
        if let Some(reason) = &v.office_reason {
            out["reason"] = json!(reason);
        }
    }
    out
}

/// openapi `AbsenceNotice`.
pub fn notice_json(req: &Request<'_>, n: &Notice) -> Value {
    let today = req.actor.school.today;
    let v = n.current();
    let open = n.open(today, req.actor.role.is_office());
    let mut out = json!({
        "id": n.id, "studentId": n.student_id, "version": v.version,
        "firstDay": v.span.first.to_string(), "lastDay": v.span.last.to_string(),
        "state": state(n, today), "started": v.span.started(today), "canChange": open, "canCancel": open,
        "history": (0..n.versions.len()).map(|i| version_json(req, n, i)).collect::<Vec<_>>(),
    });
    if let Some(c) = v.category {
        out["category"] = json!(c.code());
    }
    out
}

pub fn problem(auth: &Auth, req: &Request<'_>, refusal: Refusal) -> Problem {
    let with = |code, notice: &Notice| {
        let mut p = auth.problem(code);
        p.details.insert("notice".into(), notice_json(req, notice));
        p
    };
    match refusal {
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::Invalid => auth.problem(ProblemCode::ValidationFailed),
        Refusal::ReasonRequired => auth.problem(ProblemCode::ReasonRequired),
        Refusal::Days(e) => {
            let mut p = auth.problem(day_code(e));
            if e == DayError::Order {
                p.errors.insert("lastDay".into(), auth.translator.t("absence-notice-problem-order"));
            }
            p
        }
        Refusal::Overlap(n) => with(ProblemCode::PupilAbsenceOverlap, &n),
        Refusal::Stale(n) => with(ProblemCode::PupilAbsenceStale, &n),
        Refusal::Db(e) => auth.internal(e),
    }
}

/// How this request reached the school. The office says how the family told it; nobody else may.
pub fn channel(office: bool, here: Channel, told: Option<&str>) -> Option<Channel> {
    match (office, told) {
        (false, None) => Some(here),
        (true, Some(told)) => Channel::parse(told).filter(|c| matches!(c, Channel::Phone | Channel::Desk)),
        _ => None,
    }
}

/// The information line of the office Home (FR-010); none without an announced pupil.
pub fn home_line(tr: Translator, root: &str, count: i64) -> Option<InfoLine> {
    (count > 0).then(|| InfoLine {
        id: "announced",
        text: tr.t_args("home-info-announced", &Args::new().num("count", count)),
        action_label: tr.t("home-info-announced-action"),
        action_href: format!("{root}/attendance/absent?view=announced"),
    })
}

/// FR-017, daily.
pub async fn retention(db: &crate::http::Db, now_ms: u64) -> Result<u64, crate::jobs::JobError> {
    let mut erased = 0;
    for school_id in crate::presence::job_schools(db, now_ms).await? {
        let mut conn = db.lease().await.map_err(|e| crate::jobs::JobError(e.to_string()))?;
        let job = db::context::begin_job(&mut conn, school_id, crate::jobs::job_id(now_ms)).await?;
        erased += db::pupil_absences::retention(&job).await?;
        job.commit().await?;
    }
    Ok(erased)
}
