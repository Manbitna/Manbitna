//! School inbox draft and audience rules (005 FR-001–FR-007, FR-029–FR-036).

use chrono::NaiveDate;
use uuid::Uuid;

use crate::notifications::Event;

pub const MAX_BODY: usize = 4_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupRecipients {
    Guardians,
    Students,
    Both,
}

impl GroupRecipients {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Guardians => "guardians",
            Self::Students => "students",
            Self::Both => "both",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "guardians" => Some(Self::Guardians),
            "students" => Some(Self::Students),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}

/// A child-specific item type (005 FR-032), named by the feature that defines it (038, 040).
/// Each selected pupil gets its own copy, outside الرسائل.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChildItem {
    /// Lower-case code, e.g. `presence_request`.
    pub item_type: String,
    pub urgent: bool,
    /// The inventory row of the item's own pushes (sending, reminders, corrections).
    pub event: Event,
    /// FR-029's narrowing hook: preselect only guardians who receive attendance updates.
    pub attendance_guardians_only: bool,
    pub teachers_may_send: bool,
    /// FR-032: the teacher membership a private reply goes to, when not the sender (040: the
    /// note's author).
    pub reply_to: Option<Uuid>,
}

impl ChildItem {
    pub fn valid_type(&self) -> bool {
        let mut bytes = self.item_type.bytes();
        bytes.next().is_some_and(|b| b.is_ascii_lowercase())
            && self.item_type.len() <= 63
            && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Selection {
    AllStaff,
    TeachersOnly,
    SelectedStaff(Vec<Uuid>),
    AllGuardians,
    Groups {
        ids: Vec<Uuid>,
        recipients: Option<GroupRecipients>,
    },
    /// The guardians of these pupils (FR-029). With an item, one copy per pupil (FR-031);
    /// without, one ordinary notice (FR-036).
    Pupils {
        ids: Vec<Uuid>,
        item: Option<ChildItem>,
    },
}

impl Selection {
    pub fn mode(&self) -> &'static str {
        match self {
            Self::AllStaff => "all_staff",
            Self::TeachersOnly => "teachers_only",
            Self::SelectedStaff(_) => "selected_staff",
            Self::AllGuardians => "all_guardians",
            Self::Groups { .. } => "groups",
            Self::Pupils { .. } => "pupils",
        }
    }

    pub fn group_ids(&self) -> &[Uuid] {
        match self {
            Self::Groups { ids, .. } => ids,
            _ => &[],
        }
    }

    pub fn staff_ids(&self) -> &[Uuid] {
        match self {
            Self::SelectedStaff(ids) => ids,
            _ => &[],
        }
    }

    pub fn student_ids(&self) -> &[Uuid] {
        match self {
            Self::Pupils { ids, .. } => ids,
            _ => &[],
        }
    }

    pub fn item(&self) -> Option<&ChildItem> {
        match self {
            Self::Pupils { item, .. } => item.as_ref(),
            _ => None,
        }
    }

    pub fn group_recipients(&self) -> Option<GroupRecipients> {
        match self {
            Self::Groups { recipients, .. } => *recipients,
            _ => None,
        }
    }

    pub fn canonicalise(&mut self) {
        let ids = match self {
            Self::SelectedStaff(ids) | Self::Groups { ids, .. } | Self::Pupils { ids, .. } => ids,
            _ => return,
        };
        ids.sort_unstable();
        ids.dedup();
    }

    pub fn is_complete(&self) -> bool {
        match self {
            Self::SelectedStaff(ids) => !ids.is_empty(),
            Self::Groups { ids, recipients } => !ids.is_empty() && recipients.is_some(),
            Self::Pupils { ids, .. } => !ids.is_empty(),
            _ => true,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Flags {
    pub important: bool,
    pub request_acknowledgement: bool,
    pub pin_until: Option<NaiveDate>,
    /// Feature 031 FR-001: opt-in audience discussion on general notices; defaults to private-only.
    pub discussion_enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Content {
    /// Optional; see [`title`] (050 FR-019).
    pub title: Option<String>,
    pub body: String,
    pub selection: Selection,
    pub flags: Flags,
}

pub const MAX_TITLE: usize = 120;

/// The stored form of an optional title: trimmed, blank meaning none. `Err` when it is too long or
/// holds a line break or NUL, since it becomes part of a one-line notification.
#[allow(clippy::result_unit_err)]
pub fn title(input: Option<&str>) -> Result<Option<String>, ()> {
    let Some(text) = input.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > MAX_TITLE || text.contains(['\0', '\n', '\r']) {
        return Err(());
    }
    Ok(Some(text.to_owned()))
}

impl Content {
    pub fn fits_draft(&self) -> bool {
        self.body.chars().count() <= MAX_BODY
            && !self.body.contains('\0')
            && title(self.title.as_deref()).is_ok_and(|t| t == self.title)
    }
}

#[cfg(test)]
mod title_tests {
    use super::*;

    #[test]
    fn a_title_is_trimmed_optional_and_one_line() {
        assert_eq!(title(None), Ok(None));
        assert_eq!(title(Some("   ")), Ok(None));
        assert_eq!(title(Some("  اجتماع  ")), Ok(Some("اجتماع".into())));
        assert_eq!(title(Some(&"ا".repeat(MAX_TITLE))).map(|t| t.is_some()), Ok(true));
        assert_eq!(title(Some(&"ا".repeat(MAX_TITLE + 1))), Err(()));
        assert_eq!(title(Some("سطر\nآخر")), Err(()));
    }
}
