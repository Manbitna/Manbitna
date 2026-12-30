//! Feature 050: what a notification may say about its source (data-model.md Message facts). The
//! sources fill it in; the app words it.

use chrono::{NaiveDate, NaiveTime};

/// One inventory row, or the rows that read the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    UrgentRequest,
    UrgentCancelled,
    UrgentNotice,
    ActivityChange,
    Notice,
    Request,
    ExtraFamily,
    SessionFamily,
    Invitation,
    Supervisor,
    Attendance,
    Arrival,
    Progress,
    Note,
    NoteAnswer,
    ThreadReply,
    Conversation,
    Decision,
    Cover,
    Absence,
    OfficeSession,
    Register,
    ExtraTeacher,
    NoteReply,
    UrgentStaffNotice,
    StaffNotice,
    AbsenceReported,
    TeacherCancel,
    Escalation,
    ExtraDirection,
    NoteDirection,
    NewSuggestion,
    Enquiry,
    /// 038 (2026-12-30): guardian answered an urgent presence request.
    PresenceAnswered,
    /// 047 (2026-12-30): guardian or supervisor replied to an activity.
    ActivityReply,
    /// 006 (2026-12-30): tuition payment recorded (never names the amount).
    TuitionPayment,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Published,
    Corrected,
    Reminded,
    Changed,
    Cancelled,
    Restored,
    /// Escalation: the guardian asked for a call.
    Call,
    /// Note reply: from the direction.
    Direction,
    /// Note to the direction: a family replied.
    FamilyReply,
    /// Attendance: the pupil was absent, not late.
    Absent,
    Adopted,
    Deferred,
    /// Absence: withdrawn.
    Withdrawn,
    /// Enquiry: assigned to the recipient.
    Assigned,
}

#[derive(Clone, Debug)]
pub struct Person {
    pub first: String,
    pub full: String,
    pub female: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sender {
    Office,
    Guardian,
}

/// Only what a line may say: never a reason, note, message, mark or amount.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub variant: Variant,
    /// The pupil the item is about, when the recipient may see it.
    pub child: Option<Person>,
    /// The teacher the line names: author, sender, absent teacher.
    pub teacher: Option<Person>,
    pub substitute: Option<Person>,
    /// Who sent it, when it is not a teacher.
    pub sender: Option<Sender>,
    pub title: Option<String>,
    /// Activity, conversation or group name.
    pub name: Option<String>,
    pub group: Option<String>,
    pub room: Option<String>,
    pub place: Option<String>,
    pub date: Option<NaiveDate>,
    pub old_date: Option<NaiveDate>,
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
    pub old_start: Option<NaiveTime>,
    pub count: Option<i64>,
    /// Progress: what was saved, already worded.
    pub news: Option<String>,
    pub ack_wanted: bool,
}

/// The name a line uses: the first word, or two when the first only opens a compound name
/// («عبد الرحمن», «أبو بكر»).
pub fn first_name(full: &str) -> String {
    let mut words = full.split_whitespace();
    let Some(first) = words.next() else {
        return String::new();
    };
    match words.next() {
        Some(second) if matches!(first, "عبد" | "أبو" | "أم" | "Abd") => format!("{first} {second}"),
        _ => first.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::first_name;

    #[test]
    fn a_compound_name_keeps_both_words() {
        assert_eq!(first_name("سلمى بن علي"), "سلمى");
        assert_eq!(first_name("عبد الرحمن بن علي"), "عبد الرحمن");
        assert_eq!(first_name(""), "");
    }
}
