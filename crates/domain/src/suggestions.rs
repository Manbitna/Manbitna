//! The suggestion box's rules (feature 030; data-model.md): what may be typed and how a suggestion
//! moves.

use crate::Role;

/// What the school's records say about the person, read before every use of the box.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    /// A current teaching assignment, or a cover assignment for today.
    pub teaching: bool,
    /// A current, verified link to a child.
    pub guardian: bool,
    pub staff_enabled: bool,
    pub guardians_enabled: bool,
    /// Entries this person sent in this role.
    pub history: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Access {
    pub can_send: bool,
    /// Whether the box exists for this person: navigation and every page (FR-001, FR-007).
    pub visible: bool,
}

/// FR-001 and FR-004: the relationship opens the box, the school's switch opens sending for the
/// optional audiences, and history stays readable only while the relationship lasts.
pub fn access(role: Role, f: Facts) -> Access {
    let (related, open) = match role {
        Role::Director => return Access { can_send: false, visible: true },
        Role::Teacher => (f.teaching, true),
        Role::Administrator | Role::FinanceOfficer => (true, f.staff_enabled),
        Role::Guardian => (f.guardian, f.guardians_enabled),
        Role::Student => (false, false),
    };
    Access { can_send: related && open, visible: related && (open || f.history) }
}

/// Characters a suggestion, an explanation or a reason may hold.
pub const MAX_TEXT: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Received,
    Review,
    Adopted,
    Deferred,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Received => "received",
            State::Review => "review",
            State::Adopted => "adopted",
            State::Deferred => "deferred",
        }
    }

    pub fn parse(s: &str) -> Option<State> {
        [State::Received, State::Review, State::Adopted, State::Deferred].into_iter().find(|v| v.as_str() == s)
    }

    pub fn decided(self) -> bool {
        matches!(self, State::Adopted | State::Deferred)
    }
}

/// Trimmed text of 1 to [`MAX_TEXT`] characters, or `None`.
pub fn text(typed: &str) -> Option<String> {
    let t = typed.trim_matches([' ', '\t', '\r', '\n']);
    (!t.trim().is_empty() && t.chars().count() <= MAX_TEXT).then(|| t.to_string())
}

/// What a director wants to record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub state: State,
    pub explanation: Option<String>,
    pub correction_reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// The move is not one of data-model.md "Transitions".
    Transition,
    /// A decision without a usable explanation.
    Explanation,
    /// A correction without a usable reason.
    Reason,
}

/// Checks a move from `from`. A decision needs an explanation; changing a decision needs a reason too.
pub fn act(from: State, to: State, explanation: &str, reason: &str) -> Result<Action, Invalid> {
    match to {
        State::Review if from == State::Received => {
            Ok(Action { state: to, explanation: None, correction_reason: None })
        }
        State::Adopted | State::Deferred => {
            let explanation = text(explanation).ok_or(Invalid::Explanation)?;
            let correction_reason = match from.decided() {
                true => Some(text(reason).ok_or(Invalid::Reason)?),
                false => None,
            };
            Ok(Action { state: to, explanation: Some(explanation), correction_reason })
        }
        _ => Err(Invalid::Transition),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_trimmed_and_bounded() {
        assert_eq!(text("  فكرة \n").as_deref(), Some("فكرة"));
        assert_eq!(text(" \n\t "), None);
        assert_eq!(text("\u{a0}"), None);
        assert!(text(&"ع".repeat(MAX_TEXT)).is_some());
        assert!(text(&"ع".repeat(MAX_TEXT + 1)).is_none());
    }

    #[test]
    fn who_may_send_and_who_still_reads() {
        let off = Facts::default();
        let history = Facts { history: true, ..off };
        let all = Facts { teaching: true, guardian: true, staff_enabled: true, guardians_enabled: true, history: true };
        assert!(!access(Role::Student, all).visible);
        assert_eq!(access(Role::Director, off), Access { can_send: false, visible: true });
        assert_eq!(access(Role::Teacher, history), Access::default(), "an ended assignment reads nothing");
        assert!(access(Role::Teacher, Facts { teaching: true, ..off }).can_send);
        assert_eq!(access(Role::Guardian, Facts { guardian: true, history: true, ..off }), Access { can_send: false, visible: true });
        assert_eq!(access(Role::Guardian, Facts { guardians_enabled: true, ..off }), Access::default());
        assert_eq!(access(Role::Administrator, Facts { guardians_enabled: true, ..off }), Access::default());
        assert!(access(Role::FinanceOfficer, Facts { staff_enabled: true, ..off }).can_send);
    }

    #[test]
    fn moves() {
        use State::*;
        assert!(act(Received, Review, "", "").is_ok());
        assert_eq!(act(Review, Review, "", ""), Err(Invalid::Transition));
        assert_eq!(act(Adopted, Review, "", ""), Err(Invalid::Transition));
        assert_eq!(act(Received, Received, "x", "x"), Err(Invalid::Transition));
        assert_eq!(act(Review, Deferred, " ", ""), Err(Invalid::Explanation));
        assert!(act(Received, Adopted, "نعم", "").unwrap().correction_reason.is_none());
        assert_eq!(act(Adopted, Deferred, "لا", ""), Err(Invalid::Reason));
        assert_eq!(act(Adopted, Adopted, "نعم", "تصحيح").unwrap().correction_reason.as_deref(), Some("تصحيح"));
    }
}
