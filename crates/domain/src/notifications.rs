//! Notification category policy (037 FR-001 and FR-002), and the 2026-12-20 inventory rows for
//! 038, 039 and 040 (FR-015 to FR-022).
//!
//! This policy controls in-product preferences, never operating-system permissions.

use crate::Role;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Category {
    EssentialNotices,
    CoverAction,
    SchoolNotices,
    PrivateMessages,
    RegisterReminders,
    Attendance,
    Conversations,
    Suggestions,
    StudentProgress,
    UrgentPresenceRequests,
    TeacherNotes,
    ExtraSessions,
    VoiceLessons,
    Tuition,
}

impl Category {
    pub const ALL: [Self; 14] = [
        Self::EssentialNotices,
        Self::CoverAction,
        Self::SchoolNotices,
        Self::PrivateMessages,
        Self::RegisterReminders,
        Self::Attendance,
        Self::Conversations,
        Self::Suggestions,
        Self::StudentProgress,
        Self::UrgentPresenceRequests,
        Self::TeacherNotes,
        Self::ExtraSessions,
        Self::VoiceLessons,
        Self::Tuition,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::EssentialNotices => "essential_notices",
            Self::CoverAction => "cover_action",
            Self::SchoolNotices => "school_notices",
            Self::PrivateMessages => "private_messages",
            Self::RegisterReminders => "register_reminders",
            Self::Attendance => "attendance",
            Self::Conversations => "conversations",
            Self::Suggestions => "suggestions",
            Self::StudentProgress => "student_progress",
            Self::UrgentPresenceRequests => "urgent_presence_requests",
            Self::TeacherNotes => "teacher_notes",
            Self::ExtraSessions => "extra_sessions",
            Self::VoiceLessons => "voice_lessons",
            Self::Tuition => "tuition",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.code() == code)
    }

    pub const fn mandatory(self) -> bool {
        matches!(
            self,
            Self::EssentialNotices | Self::CoverAction | Self::UrgentPresenceRequests
        )
    }

    /// Fluent key; text is supplied by the shared translation catalogue.
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::EssentialNotices => "notification-category-essential-notices",
            Self::CoverAction => "notification-category-cover-action",
            Self::SchoolNotices => "notification-category-school-notices",
            Self::PrivateMessages => "notification-category-private-messages",
            Self::RegisterReminders => "notification-category-register-reminders",
            Self::Attendance => "notification-category-attendance",
            Self::Conversations => "notification-category-conversations",
            Self::Suggestions => "notification-category-suggestions",
            Self::StudentProgress => "notification-category-student-progress",
            Self::UrgentPresenceRequests => "notification-category-urgent-presence-requests",
            Self::TeacherNotes => "notification-category-teacher-notes",
            Self::ExtraSessions => "notification-category-extra-sessions",
            Self::VoiceLessons => "notification-category-voice-lessons",
            Self::Tuition => "notification-category-tuition",
        }
    }

    /// Roles the category's events can reach (FR-015, FR-019, FR-022), as the 037 inventory and the
    /// audiences in `db::inbox` address them. The rest reach every role.
    pub const fn reaches(self, role: Role) -> bool {
        match self {
            // Guardians get the request; the director and administrators get its escalation and answers.
            Self::UrgentPresenceRequests => {
                matches!(role, Role::Guardian | Role::Director | Role::Administrator)
            }
            Self::TeacherNotes => matches!(role, Role::Guardian | Role::Director | Role::Teacher),
            Self::ExtraSessions => {
                matches!(role, Role::Director | Role::Administrator | Role::Teacher)
            }
            Self::VoiceLessons => matches!(role, Role::Guardian | Role::Student),
            // Any staff member can be the cover coordinator (004 FR-012).
            Self::CoverAction => !matches!(role, Role::Guardian | Role::Student),
            // An office member who teaches is addressed in their office role.
            Self::RegisterReminders => {
                matches!(role, Role::Director | Role::Administrator | Role::Teacher)
            }
            // 037 amendment (2026-12-30): 059 announced absences reach direction and teachers.
            Self::Attendance => {
                matches!(role, Role::Guardian | Role::Director | Role::Administrator | Role::Teacher)
            }
            Self::StudentProgress | Self::Tuition => matches!(role, Role::Guardian),
            _ => true,
        }
    }

    /// All current categories have producers. Settings follow the active role's audience.
    pub const fn in_settings(self, role: Role) -> bool {
        self.reaches(role)
    }

    pub const fn enabled(self, saved: Option<bool>) -> bool {
        self.mandatory() || !matches!(saved, Some(false))
    }
}

/// Classify a notice from the relevant published version (037 inventory).
pub const fn notice_category(important: bool, acknowledgement_requested: bool) -> Category {
    if important && acknowledgement_requested {
        Category::EssentialNotices
    } else {
        Category::SchoolNotices
    }
}

/// Who an inventory row reaches (037 inventory, amended 2026-12-20). The producer resolves the
/// people; the actor is never pushed (FR-004).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Recipients {
    /// Guardians in the item's saved audience who are still linked to its pupil.
    SavedGuardiansStillLinked,
    /// The urgent follow-up owner, then the backup (005 FR-021).
    UrgentFollowUpOwner,
    /// The direction members 040 addresses, still in role.
    DirectionInRole,
    /// The note's author while she still teaches or covers the pupil.
    AuthorWhileReaching,
    /// Guardians in the reply thread, still linked to the pupil.
    ThreadGuardiansStillLinked,
    /// Guardians linked to a pupil in the group on the session's date.
    GroupGuardiansOnDate,
    /// Guardians who got the first notice and are still eligible.
    FirstNoticeGuardiansStillEligible,
    /// Guardians who got the first notice and are still linked.
    FirstNoticeGuardiansStillLinked,
    /// The current director and administrators.
    DirectorAndAdministrators,
    /// The session's teacher while currently assigned.
    SessionTeacher,
    /// 047: a supervisor still on the activity.
    ActivitySupervisors,
    /// 006: verified guardian memberships of the payment's payer.
    PayerGuardians,
}

/// Every 2026-12-20 inventory row, for the 038, 039 and 040 producers to name when they create an
/// alert. The code is stored with the alert; the category and wording come from here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    UrgentRequestSent,
    UrgentRequestReminded,
    UrgentRequestEscalated,
    UrgentRequestCancelled,
    /// 038 (2026-12-30): guardian answered an urgent request (coming / someone_else).
    PresenceAnswered,
    RequestSent,
    RequestReminded,
    NoteToGuardians,
    NoteToDirection,
    NoteAnsweredToAuthor,
    AuthorAnswerToFamily,
    ExtraSessionLive,
    ExtraSessionChanged,
    ExtraSessionCancelled,
    ExtraSessionByTeacher,
    ExtraSessionForTeacher,
    SessionCancelled,
    SessionRestored,
    SessionCancelledByTeacher,
    SessionChangedByOffice,
    ActivityInvitation,
    ActivityReminder,
    SupervisorRequested,
    /// 047: a new day or time. Guardians and supervisors are told.
    ActivityChanged,
    ActivityCancelled,
    /// 047 (2026-12-30): guardian or supervisor replied to an activity (batched to direction).
    ActivityReply,
    /// 059: a guardian's report of an absence, its change and its cancellation.
    PupilAbsenceReported,
    PupilAbsenceChanged,
    PupilAbsenceCancelled,
    /// 006 (2026-12-30): a tuition payment was recorded (payer guardians only).
    TuitionPaymentRecorded,
    /// 066 (R8, R9): a changed lesson told to its families, and the same when it starts within two hours.
    LessonChanged,
    LessonChangedSoon,
    LessonChangedWeekly,
    LessonChangeUndone,
}

impl Event {
    pub const ALL: [Self; 34] = [
        Self::UrgentRequestSent,
        Self::UrgentRequestReminded,
        Self::UrgentRequestEscalated,
        Self::UrgentRequestCancelled,
        Self::PresenceAnswered,
        Self::RequestSent,
        Self::RequestReminded,
        Self::NoteToGuardians,
        Self::NoteToDirection,
        Self::NoteAnsweredToAuthor,
        Self::AuthorAnswerToFamily,
        Self::ExtraSessionLive,
        Self::ExtraSessionChanged,
        Self::ExtraSessionCancelled,
        Self::ExtraSessionByTeacher,
        Self::ExtraSessionForTeacher,
        Self::SessionCancelled,
        Self::SessionRestored,
        Self::SessionCancelledByTeacher,
        Self::SessionChangedByOffice,
        Self::ActivityInvitation,
        Self::ActivityReminder,
        Self::SupervisorRequested,
        Self::ActivityChanged,
        Self::ActivityCancelled,
        Self::ActivityReply,
        Self::PupilAbsenceReported,
        Self::PupilAbsenceChanged,
        Self::PupilAbsenceCancelled,
        Self::TuitionPaymentRecorded,
        Self::LessonChanged,
        Self::LessonChangedSoon,
        Self::LessonChangedWeekly,
        Self::LessonChangeUndone,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::UrgentRequestSent => "urgent_request_sent",
            Self::UrgentRequestReminded => "urgent_request_reminded",
            Self::UrgentRequestEscalated => "urgent_request_escalated",
            Self::UrgentRequestCancelled => "urgent_request_cancelled",
            Self::PresenceAnswered => "presence_answered",
            Self::RequestSent => "request_sent",
            Self::RequestReminded => "request_reminded",
            Self::NoteToGuardians => "note_to_guardians",
            Self::NoteToDirection => "note_to_direction",
            Self::NoteAnsweredToAuthor => "note_answered_to_author",
            Self::AuthorAnswerToFamily => "author_answer_to_family",
            Self::ExtraSessionLive => "extra_session_live",
            Self::ExtraSessionChanged => "extra_session_changed",
            Self::ExtraSessionCancelled => "extra_session_cancelled",
            Self::ExtraSessionByTeacher => "extra_session_by_teacher",
            Self::ExtraSessionForTeacher => "extra_session_for_teacher",
            Self::SessionCancelled => "session_cancelled",
            Self::SessionRestored => "session_restored",
            Self::SessionCancelledByTeacher => "session_cancelled_by_teacher",
            Self::SessionChangedByOffice => "session_changed_by_office",
            Self::ActivityInvitation => "activity_invitation",
            Self::ActivityReminder => "activity_reminder",
            Self::SupervisorRequested => "supervisor_requested",
            Self::ActivityChanged => "activity_changed",
            Self::ActivityCancelled => "activity_cancelled",
            Self::ActivityReply => "activity_reply",
            Self::PupilAbsenceReported => "pupil_absence_reported",
            Self::PupilAbsenceChanged => "pupil_absence_changed",
            Self::PupilAbsenceCancelled => "pupil_absence_cancelled",
            Self::TuitionPaymentRecorded => "tuition_payment_recorded",
            Self::LessonChanged => "lesson_changed",
            Self::LessonChangedSoon => "lesson_changed_soon",
            Self::LessonChangedWeekly => "lesson_changed_weekly",
            Self::LessonChangeUndone => "lesson_change_undone",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|event| event.code() == code)
    }

    pub const fn category(self) -> Category {
        match self {
            Self::UrgentRequestSent
            | Self::UrgentRequestReminded
            | Self::UrgentRequestEscalated
            | Self::UrgentRequestCancelled
            | Self::PresenceAnswered => Category::UrgentPresenceRequests,
            Self::RequestSent
            | Self::RequestReminded
            | Self::ExtraSessionLive
            | Self::ExtraSessionChanged
            | Self::ExtraSessionCancelled
            | Self::SessionCancelled
            | Self::SessionRestored
            | Self::ActivityInvitation
            | Self::ActivityReminder
            | Self::SupervisorRequested
            | Self::ActivityReply
            // 066 FR-033b: the existing optional category.
            | Self::LessonChanged
            | Self::LessonChangedSoon
            | Self::LessonChangedWeekly
            | Self::LessonChangeUndone => Category::SchoolNotices,
            // 047 research R6: a family may otherwise turn up on the wrong day.
            Self::ActivityChanged | Self::ActivityCancelled => Category::EssentialNotices,
            Self::NoteToGuardians | Self::NoteToDirection | Self::NoteAnsweredToAuthor | Self::AuthorAnswerToFamily => Category::TeacherNotes,
            Self::ExtraSessionByTeacher | Self::ExtraSessionForTeacher => Category::ExtraSessions,
            // 038 FR-028: mandatory, pupils may be waiting or a teacher may travel for nothing.
            Self::SessionCancelledByTeacher | Self::SessionChangedByOffice => Category::CoverAction,
            Self::PupilAbsenceReported | Self::PupilAbsenceChanged | Self::PupilAbsenceCancelled => Category::Attendance,
            Self::TuitionPaymentRecorded => Category::Tuition,
        }
    }

    pub const fn recipients(self) -> Recipients {
        match self {
            Self::UrgentRequestSent
            | Self::UrgentRequestReminded
            | Self::UrgentRequestCancelled
            | Self::RequestSent
            | Self::RequestReminded
            | Self::NoteToGuardians
            | Self::ActivityInvitation
            | Self::ActivityReminder
            // Their supervisors are told too, through the feature alert.
            | Self::ActivityChanged
            | Self::ActivityCancelled => Recipients::SavedGuardiansStillLinked,
            Self::UrgentRequestEscalated | Self::PresenceAnswered => Recipients::UrgentFollowUpOwner,
            Self::NoteToDirection => Recipients::DirectionInRole,
            Self::NoteAnsweredToAuthor => Recipients::AuthorWhileReaching,
            Self::AuthorAnswerToFamily => Recipients::ThreadGuardiansStillLinked,
            Self::ExtraSessionLive
            | Self::SessionCancelled
            | Self::LessonChanged
            | Self::LessonChangedSoon
            | Self::LessonChangedWeekly
            | Self::LessonChangeUndone => Recipients::GroupGuardiansOnDate,
            Self::ExtraSessionChanged => Recipients::FirstNoticeGuardiansStillEligible,
            Self::ExtraSessionCancelled | Self::SessionRestored => Recipients::FirstNoticeGuardiansStillLinked,
            Self::ExtraSessionByTeacher
            | Self::SessionCancelledByTeacher
            | Self::ActivityReply
            | Self::PupilAbsenceReported
            | Self::PupilAbsenceChanged
            | Self::PupilAbsenceCancelled => Recipients::DirectorAndAdministrators,
            Self::ExtraSessionForTeacher | Self::SessionChangedByOffice => Recipients::SessionTeacher,
            Self::SupervisorRequested => Recipients::ActivitySupervisors,
            Self::TuitionPaymentRecorded => Recipients::PayerGuardians,
        }
    }

    /// Fluent key of the lock-screen line (FR-017 to FR-020, FR-022).
    pub const fn prompt_key(self) -> &'static str {
        match self {
            Self::UrgentRequestSent | Self::UrgentRequestReminded => "push-urgent-request",
            Self::UrgentRequestCancelled => "push-urgent-cancelled",
            Self::UrgentRequestEscalated => "push-urgent-escalation",
            // 039's family notices are in الرسائل, so they keep the inbox line (FR-020).
            Self::ExtraSessionLive | Self::ExtraSessionChanged | Self::ExtraSessionCancelled | Self::SessionCancelled | Self::SessionRestored => NOTICE_PROMPT,
            _ => "push-neutral",
        }
    }
}

/// The lock-screen line of a notice in الرسائل.
pub const NOTICE_PROMPT: &str = "inbox-alert-prompt";

/// The prompt of an alert: its event's line, else the inbox line.
pub fn prompt_key(event: Option<&str>) -> &'static str {
    event
        .and_then(Event::parse)
        .map_or(NOTICE_PROMPT, Event::prompt_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_round_trip_and_default_on() {
        for category in Category::ALL {
            assert_eq!(Category::parse(category.code()), Some(category));
            assert!(category.enabled(None));
            assert_eq!(category.enabled(Some(false)), category.mandatory());
            assert!(category.enabled(Some(true)));
        }
        assert_eq!(Category::parse("unknown"), None);
    }

    #[test]
    fn notice_requires_both_flags_for_mandatory() {
        assert_eq!(notice_category(true, true), Category::EssentialNotices);
        for (important, acknowledgement) in [(false, false), (true, false), (false, true)] {
            assert_eq!(
                notice_category(important, acknowledgement),
                Category::SchoolNotices
            );
        }
    }

    #[test]
    fn new_categories_mandatory_and_default_on() {
        assert!(Category::UrgentPresenceRequests.mandatory());
        assert!(Category::UrgentPresenceRequests.enabled(Some(false)));
        for optional in [Category::TeacherNotes, Category::ExtraSessions] {
            assert!(!optional.mandatory());
            assert!(optional.enabled(None));
            assert!(!optional.enabled(Some(false)));
        }
        assert_eq!(
            Category::parse("urgent_presence_requests"),
            Some(Category::UrgentPresenceRequests)
        );
    }

    #[test]
    fn settings_list_new_categories_only_for_the_roles_they_reach() {
        use Role::*;
        let reach = |c: Category| -> Vec<Role> {
            Role::ALL.into_iter().filter(|r| c.reaches(*r)).collect()
        };
        assert_eq!(
            reach(Category::UrgentPresenceRequests),
            vec![Director, Administrator, Guardian]
        );
        assert_eq!(reach(Category::TeacherNotes), vec![Director, Teacher, Guardian]);
        assert_eq!(
            reach(Category::ExtraSessions),
            vec![Director, Administrator, Teacher]
        );
        assert!(!Category::ExtraSessions.reaches(Guardian));
        assert_eq!(reach(Category::VoiceLessons), vec![Student, Guardian]);
        // 050 FR-002: a pupil or a parent sees no staff category, and staff none of the family's.
        assert_eq!(reach(Category::RegisterReminders), vec![Director, Administrator, Teacher]);
        assert_eq!(reach(Category::CoverAction), vec![Director, Administrator, Teacher, FinanceOfficer]);
        assert_eq!(
            reach(Category::Attendance),
            vec![Director, Administrator, Teacher, Guardian]
        );
        assert_eq!(reach(Category::StudentProgress), vec![Guardian]);
        assert_eq!(reach(Category::Tuition), vec![Guardian]);
        // Every category has a producer (041), so settings follow the audience.
        for role in Role::ALL {
            for c in [
                Category::UrgentPresenceRequests,
                Category::TeacherNotes,
                Category::ExtraSessions,
            ] {
                assert_eq!(c.in_settings(role), c.reaches(role));
            }
            assert!(Category::SchoolNotices.in_settings(role));
        }
    }

    #[test]
    fn every_inventory_row_has_a_category_recipients_and_wording() {
        for event in Event::ALL {
            assert_eq!(Event::parse(event.code()), Some(event));
            assert!(Category::ALL.contains(&event.category()));
            let _ = event.recipients();
        }
        assert_eq!(Event::parse("unknown"), None);
        use Event::*;
        for (event, category, prompt) in [
            (UrgentRequestSent, Category::UrgentPresenceRequests, "push-urgent-request"),
            (UrgentRequestReminded, Category::UrgentPresenceRequests, "push-urgent-request"),
            (UrgentRequestEscalated, Category::UrgentPresenceRequests, "push-urgent-escalation"),
            (UrgentRequestCancelled, Category::UrgentPresenceRequests, "push-urgent-cancelled"),
            (PresenceAnswered, Category::UrgentPresenceRequests, "push-neutral"),
            (RequestSent, Category::SchoolNotices, "push-neutral"),
            (RequestReminded, Category::SchoolNotices, "push-neutral"),
            (NoteToGuardians, Category::TeacherNotes, "push-neutral"),
            (NoteToDirection, Category::TeacherNotes, "push-neutral"),
            (NoteAnsweredToAuthor, Category::TeacherNotes, "push-neutral"),
            (AuthorAnswerToFamily, Category::TeacherNotes, "push-neutral"),
            (ExtraSessionLive, Category::SchoolNotices, NOTICE_PROMPT),
            (ExtraSessionChanged, Category::SchoolNotices, NOTICE_PROMPT),
            (ExtraSessionCancelled, Category::SchoolNotices, NOTICE_PROMPT),
            (ExtraSessionByTeacher, Category::ExtraSessions, "push-neutral"),
            (ExtraSessionForTeacher, Category::ExtraSessions, "push-neutral"),
            (SessionCancelled, Category::SchoolNotices, NOTICE_PROMPT),
            (SessionRestored, Category::SchoolNotices, NOTICE_PROMPT),
            (SessionCancelledByTeacher, Category::CoverAction, "push-neutral"),
            (SessionChangedByOffice, Category::CoverAction, "push-neutral"),
            (ActivityInvitation, Category::SchoolNotices, "push-neutral"),
            (ActivityReminder, Category::SchoolNotices, "push-neutral"),
            (SupervisorRequested, Category::SchoolNotices, "push-neutral"),
            (ActivityChanged, Category::EssentialNotices, "push-neutral"),
            (ActivityCancelled, Category::EssentialNotices, "push-neutral"),
            (ActivityReply, Category::SchoolNotices, "push-neutral"),
            (PupilAbsenceReported, Category::Attendance, "push-neutral"),
            (PupilAbsenceChanged, Category::Attendance, "push-neutral"),
            (PupilAbsenceCancelled, Category::Attendance, "push-neutral"),
            (TuitionPaymentRecorded, Category::Tuition, "push-neutral"),
            (LessonChanged, Category::SchoolNotices, "push-neutral"),
            (LessonChangedSoon, Category::SchoolNotices, "push-neutral"),
            (LessonChangedWeekly, Category::SchoolNotices, "push-neutral"),
            (LessonChangeUndone, Category::SchoolNotices, "push-neutral"),
        ] {
            assert_eq!(event.category(), category, "{event:?}");
            assert_eq!(event.prompt_key(), prompt, "{event:?}");
        }
        assert_eq!(UrgentRequestEscalated.recipients(), Recipients::UrgentFollowUpOwner);
        assert_eq!(NoteToDirection.recipients(), Recipients::DirectionInRole);
        assert_eq!(ExtraSessionForTeacher.recipients(), Recipients::SessionTeacher);
        assert_eq!(prompt_key(None), NOTICE_PROMPT);
        assert_eq!(prompt_key(Some("note_to_guardians")), "push-neutral");
    }
}
