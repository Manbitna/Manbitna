//! Who may change or cancel an extra session, and until when (FR-025 to FR-027).
//!
//! The teacher who added the session may change its date, time, room, type and note, or cancel it, while
//! she is still its teacher and still assigned to the group on its date. The direction may do the same and
//! also change its teacher. Nobody changes the group (a different group is a new session). Every edit and
//! cancel stops at the session's start and once its register holds a mark; after that only the register
//! changes, through 004's corrections (FR-027).

/// The facts the rule needs, read by the caller in the request's transaction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// Scheduled or changed, never locked or taught (003 research R7).
    pub status_editable: bool,
    /// The start, in the school's clock, is still ahead.
    pub not_started: bool,
    /// The register holds at least one mark.
    pub has_marks: bool,
    /// The actor is the director or an administrator.
    pub office: bool,
    /// The actor's membership added the session.
    pub added_by_actor: bool,
    /// The actor is the session's teacher.
    pub actor_is_teacher: bool,
    /// The actor is assigned to the group on the session's date.
    pub actor_assigned: bool,
}

/// What the actor asks to change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub teacher: bool,
    pub group: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not the actor's session to change (403, nothing revealed).
    NotYours,
    /// Started, taught, locked, cancelled or with a register mark (`extra_not_editable`).
    NotEditable,
    /// The teacher of a session is the direction's choice only, the group nobody's.
    FieldFixed,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Refusal::NotYours => "extra_group_not_reachable",
            Refusal::NotEditable | Refusal::FieldFixed => "extra_not_editable",
        }
    }
}

/// Whether the actor may make the change (an edit or a cancel).
pub fn may_change(facts: Facts, asked: Asked) -> Result<(), Refusal> {
    if !facts.office && !(facts.added_by_actor && facts.actor_is_teacher && facts.actor_assigned) {
        return Err(Refusal::NotYours);
    }
    if !facts.status_editable || !facts.not_started || facts.has_marks {
        return Err(Refusal::NotEditable);
    }
    if asked.group || (asked.teacher && !facts.office) {
        return Err(Refusal::FieldFixed);
    }
    Ok(())
}

/// Whether the session shows as editable in lists (the `editable` flag of the API).
pub fn editable(facts: Facts) -> bool {
    may_change(facts, Asked::default()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teacher() -> Facts {
        Facts {
            status_editable: true,
            not_started: true,
            has_marks: false,
            office: false,
            added_by_actor: true,
            actor_is_teacher: true,
            actor_assigned: true,
        }
    }

    fn office() -> Facts {
        Facts { office: true, added_by_actor: false, actor_is_teacher: false, actor_assigned: false, ..teacher() }
    }

    #[test]
    fn editable_until_start_and_without_register_marks() {
        assert!(editable(teacher()));
        assert_eq!(may_change(Facts { not_started: false, ..teacher() }, Asked::default()), Err(Refusal::NotEditable));
        assert_eq!(may_change(Facts { has_marks: true, ..office() }, Asked::default()), Err(Refusal::NotEditable));
        assert_eq!(may_change(Facts { status_editable: false, ..office() }, Asked::default()), Err(Refusal::NotEditable));
    }

    #[test]
    fn only_the_adding_teacher_still_assigned_or_the_office() {
        assert_eq!(may_change(Facts { added_by_actor: false, ..teacher() }, Asked::default()), Err(Refusal::NotYours));
        assert_eq!(may_change(Facts { actor_assigned: false, ..teacher() }, Asked::default()), Err(Refusal::NotYours));
        assert_eq!(may_change(Facts { actor_is_teacher: false, ..teacher() }, Asked::default()), Err(Refusal::NotYours));
        assert!(may_change(office(), Asked::default()).is_ok());
    }

    #[test]
    fn the_group_is_fixed_and_the_teacher_is_the_office_s_choice() {
        assert_eq!(may_change(teacher(), Asked { teacher: true, group: false }), Err(Refusal::FieldFixed));
        assert!(may_change(office(), Asked { teacher: true, group: false }).is_ok());
        assert_eq!(may_change(office(), Asked { teacher: false, group: true }), Err(Refusal::FieldFixed));
    }
}
