//! School inbox draft and audience rules (005 FR-001–FR-007).

use chrono::NaiveDate;
use uuid::Uuid;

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
}

impl Selection {
    pub fn mode(&self) -> &'static str {
        match self {
            Self::AllStaff => "all_staff",
            Self::TeachersOnly => "teachers_only",
            Self::SelectedStaff(_) => "selected_staff",
            Self::AllGuardians => "all_guardians",
            Self::Groups { .. } => "groups",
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

    pub fn group_recipients(&self) -> Option<GroupRecipients> {
        match self {
            Self::Groups { recipients, .. } => *recipients,
            _ => None,
        }
    }

    pub fn canonicalise(&mut self) {
        let ids = match self {
            Self::SelectedStaff(ids) | Self::Groups { ids, .. } => ids,
            _ => return,
        };
        ids.sort_unstable();
        ids.dedup();
    }

    pub fn is_complete(&self) -> bool {
        match self {
            Self::SelectedStaff(ids) => !ids.is_empty(),
            Self::Groups { ids, recipients } => !ids.is_empty() && recipients.is_some(),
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
    pub body: String,
    pub selection: Selection,
    pub flags: Flags,
}

impl Content {
    pub fn fits_draft(&self) -> bool {
        self.body.chars().count() <= MAX_BODY && !self.body.contains('\0')
    }
}
