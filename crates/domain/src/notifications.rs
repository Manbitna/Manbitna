//! Notification category policy (037 FR-001 and FR-002).
//!
//! This policy controls in-product preferences, never operating-system permissions.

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
}

impl Category {
    pub const ALL: [Self; 9] = [
        Self::EssentialNotices,
        Self::CoverAction,
        Self::SchoolNotices,
        Self::PrivateMessages,
        Self::RegisterReminders,
        Self::Attendance,
        Self::Conversations,
        Self::Suggestions,
        Self::StudentProgress,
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
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.code() == code)
    }

    pub const fn mandatory(self) -> bool {
        matches!(self, Self::EssentialNotices | Self::CoverAction)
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
        }
    }

    /// A missing preference is enabled. Mandatory categories cannot be switched off.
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
}
