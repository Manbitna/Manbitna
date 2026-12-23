//! Cancelling a session from anywhere (038 FR-047 to FR-059): who may cancel or restore one, what the
//! families are offered, and the reason. Pure rules over facts read once; the page, the API, Spotlight
//! and MCP all ask here, so the entry points cannot disagree.

/// Pupils may already be at school when the session starts within this many minutes (FR-053).
pub const CALL_WINDOW_MINUTES: i64 = 60;
pub const REASON_MIN: usize = 3;
pub const REASON_MAX: usize = 280;

/// What the rules need to know about the actor and one dated session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    /// The director or an administrator.
    pub office: bool,
    pub teacher: bool,
    /// The actor is the session's regular teacher (not a substitute) and still assigned to the group.
    pub own: bool,
    /// Another teacher covers the session.
    pub covered: bool,
    /// An extra session (039), and whether the actor added it.
    pub extra: bool,
    pub added_by_actor: bool,
    pub cancelled: bool,
    /// Scheduled or changed, not locked, not taught.
    pub editable: bool,
    pub has_marks: bool,
    /// Minutes until the start; zero or less once it has started.
    pub minutes_to_start: i64,
    pub today: bool,
    pub ended: bool,
    /// Cancelled by the office or by its teacher; a holiday or a cover decision is lifted elsewhere.
    pub restorable_cause: bool,
    /// Cancelled by a holiday or a closure.
    pub calendar: bool,
    /// A group request was already sent for the current cancellation.
    pub called: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Forbidden,
    AlreadyCancelled,
    HasMarks,
    Started,
    NotEditable,
}

impl Refusal {
    /// The stable API code (contracts/openapi.yaml).
    pub const fn code(self) -> &'static str {
        match self {
            Self::Forbidden => "session_cancel_forbidden",
            Self::AlreadyCancelled => "session_already_cancelled",
            Self::HasMarks => "session_has_marks",
            Self::Started => "session_started",
            Self::NotEditable => "session_not_editable",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Forbidden => "session-cancel-refused-forbidden",
            Self::AlreadyCancelled => "session-cancel-refused-cancelled",
            Self::HasMarks => "session-cancel-refused-marks",
            Self::Started => "session-cancel-refused-started",
            Self::NotEditable => "session-cancel-refused-closed",
        }
    }
}

/// FR-048, FR-049.
pub fn may_cancel(f: Facts) -> Result<(), Refusal> {
    let allowed = f.office || (f.teacher && f.own && !f.covered && (!f.extra || f.added_by_actor));
    if !allowed {
        return Err(Refusal::Forbidden);
    }
    if f.cancelled {
        return Err(Refusal::AlreadyCancelled);
    }
    if f.has_marks {
        return Err(Refusal::HasMarks);
    }
    // 039 FR-025: nobody changes an extra session once it has started.
    if f.minutes_to_start <= 0 && (!f.office || f.extra) {
        return Err(Refusal::Started);
    }
    if !f.editable {
        return Err(Refusal::NotEditable);
    }
    Ok(())
}

/// FR-059: the direction, before the start.
pub fn may_restore(f: Facts) -> bool {
    f.office && f.cancelled && f.restorable_cause && f.minutes_to_start > 0
}

/// FR-057: after a cancellation, until the end of the session, once.
pub fn may_call_after(f: Facts) -> bool {
    f.office && f.cancelled && !f.calendar && f.today && !f.ended && !f.called
}

/// What the confirmation offers the families.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The cancellation notice, ticked by default (FR-055). An extra session has 039's own notice.
    pub notice: bool,
    /// Calling the guardians to collect their children (FR-053).
    pub call: bool,
    pub call_ticked: bool,
    /// A teacher cancels while pupils may be at school: the office is alerted (FR-058).
    pub alert_office: bool,
}

/// Whether pupils may already be at school for this session (FR-053).
pub fn pupils_may_be_here(today: bool, ended: bool, minutes_to_start: i64) -> bool {
    today && !ended && minutes_to_start <= CALL_WINDOW_MINUTES
}

pub fn offer(f: Facts) -> Offer {
    let here = pupils_may_be_here(f.today, f.ended, f.minutes_to_start);
    let call = f.office && f.today && !f.ended;
    Offer { notice: !f.ended && !f.extra, call, call_ticked: call && here, alert_office: !f.office && here }
}

/// FR-050: the one-tap reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    TeacherAbsence,
    SchoolCircumstance,
    TooFewPupils,
    Other,
}

impl Reason {
    pub const ALL: [Self; 4] = [Self::TeacherAbsence, Self::SchoolCircumstance, Self::TooFewPupils, Self::Other];

    /// The stored code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::TeacherAbsence => "teacher_absence",
            Self::SchoolCircumstance => "school_circumstance",
            Self::TooFewPupils => "too_few_pupils",
            Self::Other => "other",
        }
    }

    /// The JSON value.
    pub const fn json(self) -> &'static str {
        match self {
            Self::TeacherAbsence => "teacherAbsence",
            Self::SchoolCircumstance => "schoolCircumstance",
            Self::TooFewPupils => "tooFewPupils",
            Self::Other => "other",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::TeacherAbsence => "session-cancel-why-teacher-absence",
            Self::SchoolCircumstance => "session-cancel-why-school",
            Self::TooFewPupils => "session-cancel-why-few",
            Self::Other => "session-cancel-why-other",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.code() == code || r.json() == code)
    }

    /// FR-054: what a called guardian is told. Never "teacher absent" when that is not the reason.
    pub const fn presence(self) -> crate::presence::Reason {
        match self {
            Self::TeacherAbsence => crate::presence::Reason::TeacherAbsent,
            _ => crate::presence::Reason::SessionCancelled,
        }
    }
}

/// The reason as given, checked: `None` only when it is optional and nothing was chosen. The error is a
/// Fluent key.
pub fn reason(required: bool, code: Option<&str>, text: Option<&str>) -> Result<Option<(Reason, Option<String>)>, &'static str> {
    let Some(code) = code.map(str::trim).filter(|c| !c.is_empty()) else {
        return if required { Err("session-cancel-reason-required") } else { Ok(None) };
    };
    let chosen = Reason::parse(code).ok_or("session-cancel-reason-required")?;
    if chosen != Reason::Other {
        return Ok(Some((chosen, None)));
    }
    let text = text.map(str::trim).unwrap_or_default();
    if !(REASON_MIN..=REASON_MAX).contains(&text.chars().count()) {
        return Err("session-cancel-reason-text");
    }
    Ok(Some((chosen, Some(text.to_string()))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn office() -> Facts {
        Facts {
            office: true,
            teacher: false,
            own: false,
            covered: false,
            extra: false,
            added_by_actor: false,
            cancelled: false,
            editable: true,
            has_marks: false,
            minutes_to_start: 600,
            today: true,
            ended: false,
            restorable_cause: false,
            calendar: false,
            called: false,
        }
    }

    fn teacher() -> Facts {
        Facts { office: false, teacher: true, own: true, ..office() }
    }

    #[test]
    fn the_office_cancels_any_session_without_marks() {
        assert_eq!(may_cancel(office()), Ok(()));
        assert_eq!(may_cancel(Facts { minutes_to_start: -5, ..office() }), Ok(()));
        assert_eq!(may_cancel(Facts { has_marks: true, ..office() }), Err(Refusal::HasMarks));
        assert_eq!(may_cancel(Facts { cancelled: true, editable: false, ..office() }), Err(Refusal::AlreadyCancelled));
        assert_eq!(may_cancel(Facts { editable: false, ..office() }), Err(Refusal::NotEditable));
        assert_eq!(may_cancel(Facts { extra: true, minutes_to_start: 0, ..office() }), Err(Refusal::Started));
    }

    #[test]
    fn a_teacher_cancels_only_their_own_session_before_it_starts() {
        assert_eq!(may_cancel(teacher()), Ok(()));
        assert_eq!(may_cancel(Facts { minutes_to_start: 1, ..teacher() }), Ok(()));
        assert_eq!(may_cancel(Facts { minutes_to_start: 0, ..teacher() }), Err(Refusal::Started));
        assert_eq!(may_cancel(Facts { own: false, ..teacher() }), Err(Refusal::Forbidden));
        assert_eq!(may_cancel(Facts { covered: true, ..teacher() }), Err(Refusal::Forbidden));
        assert_eq!(may_cancel(Facts { extra: true, ..teacher() }), Err(Refusal::Forbidden));
        assert_eq!(may_cancel(Facts { extra: true, added_by_actor: true, ..teacher() }), Ok(()));
        assert_eq!(may_cancel(Facts { teacher: false, ..teacher() }), Err(Refusal::Forbidden), "no other role");
    }

    #[test]
    fn the_guardians_are_called_by_default_only_when_pupils_may_be_here() {
        let at = |m| offer(Facts { minutes_to_start: m, ..office() });
        assert!(at(60).call_ticked && at(0).call_ticked && at(-20).call_ticked);
        assert!(at(61).call && !at(61).call_ticked);
        let later = offer(Facts { today: false, minutes_to_start: 30, ..office() });
        assert!(!later.call && later.notice);
        let over = offer(Facts { ended: true, minutes_to_start: -90, ..office() });
        assert_eq!(over, Offer { notice: false, call: false, call_ticked: false, alert_office: false });
        let own = offer(Facts { minutes_to_start: 30, ..teacher() });
        assert!(!own.call && !own.call_ticked && own.alert_office && own.notice);
        assert!(!offer(Facts { minutes_to_start: 61, ..teacher() }).alert_office);
        assert!(!offer(Facts { extra: true, ..office() }).notice, "039 sends its own");
    }

    #[test]
    fn restoring_and_calling_later_are_the_direction_s() {
        let done = Facts { cancelled: true, editable: false, restorable_cause: true, ..office() };
        assert!(may_restore(done));
        assert!(!may_restore(Facts { minutes_to_start: 0, ..done }));
        assert!(!may_restore(Facts { restorable_cause: false, ..done }));
        assert!(!may_restore(Facts { office: false, teacher: true, own: true, ..done }));
        assert!(may_call_after(Facts { minutes_to_start: -10, ..done }));
        assert!(!may_call_after(Facts { called: true, ..done }));
        assert!(!may_call_after(Facts { calendar: true, ..done }), "a holiday calls nobody");
        assert!(!may_call_after(Facts { ended: true, ..done }));
        assert!(!may_call_after(Facts { office: false, ..done }));
    }

    #[test]
    fn a_reason_is_one_choice_and_other_needs_words() {
        assert_eq!(reason(true, None, None), Err("session-cancel-reason-required"));
        assert_eq!(reason(false, Some(""), None), Ok(None));
        assert_eq!(reason(true, Some("tooFewPupils"), Some("ignored")), Ok(Some((Reason::TooFewPupils, None))));
        assert_eq!(reason(true, Some("other"), Some(" a ")), Err("session-cancel-reason-text"));
        assert_eq!(reason(true, Some("other"), Some(" عطل في الماء ")), Ok(Some((Reason::Other, Some("عطل في الماء".into())))));
        assert_eq!(reason(true, Some("nonsense"), None), Err("session-cancel-reason-required"));
        assert_eq!(Reason::SchoolCircumstance.presence(), crate::presence::Reason::SessionCancelled);
    }
}
