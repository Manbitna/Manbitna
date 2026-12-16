//! The school's attendance settings (data-model.md `Attendance settings`; research R6, R14; FR-013,
//! FR-025). Pure: the values, their defaults and the rules a value must meet. The database holds the same
//! bounds as check constraints.

use chrono::NaiveTime;

use super::mark::{LabelError, MarkLabels};
use crate::roles::Role;

/// When attendance becomes visible to families (`release_policy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReleasePolicy {
    /// Set in the statement that submits the register: the pilot default.
    OnSubmission,
    /// An office user releases it, from the release queue.
    OfficeReview,
}

impl ReleasePolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            ReleasePolicy::OnSubmission => "on_submission",
            ReleasePolicy::OfficeReview => "office_review",
        }
    }

    pub fn parse(text: &str) -> Option<ReleasePolicy> {
        [ReleasePolicy::OnSubmission, ReleasePolicy::OfficeReview]
            .into_iter()
            .find(|p| p.as_str() == text)
    }
}

/// The correction window is 0 to this many teaching days.
pub const WINDOW_MAX_DAYS: u8 = 5;

/// The grace of a per-session register is 0 to this many minutes.
pub const GRACE_MAX_MINUTES: u16 = 240;

/// A scan window opens at most this many minutes before the session starts (feature 020 FR-007).
pub const CHECK_IN_LEAD_MAX_MINUTES: u8 = 60;

/// The attendance settings of one school.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttendanceSettings {
    pub release_policy: ReleasePolicy,
    /// The window closes at the end of the N-th teaching day after the session date (0 to 5).
    pub correction_window_teaching_days: u8,
    /// Daily mode: a register is due at this local time.
    pub daily_cutoff_time: NaiveTime,
    /// Per-session mode: due at the session end plus this many minutes (0 to 240).
    pub session_grace_minutes: u16,
    /// The roles that may convert `absent` to `excused` by correction: a subset of administrator and
    /// teacher. The director is always allowed.
    pub excuse_conversion_roles: Vec<Role>,
    pub mark_labels: MarkLabels,
    /// Eligible staff scan the pupils' student cards (feature 020 FR-004).
    pub self_check_in: bool,
    /// Flagged guardians are told when a scan is accepted, without waiting for release (FR-014).
    pub arrival_notifications: bool,
    /// How long before the start a scan is taken (0 to 60).
    pub check_in_lead_minutes: u8,
}

/// Why a setting is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsError {
    /// The window is more than [`WINDOW_MAX_DAYS`] teaching days.
    Window,
    /// The grace is more than [`GRACE_MAX_MINUTES`] minutes.
    Grace,
    /// A role other than administrator and teacher in the excuse-conversion list.
    ExcuseRole(Role),
    /// The check-in lead is more than [`CHECK_IN_LEAD_MAX_MINUTES`] minutes.
    CheckInLead,
    Labels(LabelError),
}

impl SettingsError {
    /// The Fluent message id and the form field it belongs to.
    pub fn message_key(&self) -> (&'static str, &'static str) {
        match self {
            SettingsError::Window => (
                "correction_window_teaching_days",
                "attendance-settings-error-window",
            ),
            SettingsError::Grace => ("session_grace_minutes", "attendance-settings-error-grace"),
            SettingsError::ExcuseRole(_) => (
                "excuse_conversion_roles",
                "attendance-settings-error-excuse-roles",
            ),
            SettingsError::CheckInLead => (
                "check_in_lead_minutes",
                "attendance-settings-error-check-in-lead",
            ),
            SettingsError::Labels(e) => ("mark_labels", e.message_key()),
        }
    }
}

impl AttendanceSettings {
    /// The defaults a school starts with (what the trigger on `schools` writes): release on submission, a
    /// window to the end of the next teaching day, a 10:00 cutoff, a 15-minute grace, administrators may
    /// convert absences to excused, the standard wording.
    pub fn defaults() -> AttendanceSettings {
        AttendanceSettings {
            release_policy: ReleasePolicy::OnSubmission,
            correction_window_teaching_days: 1,
            daily_cutoff_time: NaiveTime::from_hms_opt(10, 0, 0).expect("10:00 is a time"),
            session_grace_minutes: 15,
            excuse_conversion_roles: vec![Role::Administrator],
            mark_labels: MarkLabels::standard(),
            self_check_in: true,
            arrival_notifications: true,
            check_in_lead_minutes: 15,
        }
    }

    /// Checks the bounds of every value.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.correction_window_teaching_days > WINDOW_MAX_DAYS {
            return Err(SettingsError::Window);
        }
        if self.session_grace_minutes > GRACE_MAX_MINUTES {
            return Err(SettingsError::Grace);
        }
        if let Some(role) = self
            .excuse_conversion_roles
            .iter()
            .find(|r| !matches!(r, Role::Administrator | Role::Teacher))
        {
            return Err(SettingsError::ExcuseRole(*role));
        }
        if self.check_in_lead_minutes > CHECK_IN_LEAD_MAX_MINUTES {
            return Err(SettingsError::CheckInLead);
        }
        Ok(())
    }

    /// Whether `role` may convert `absent` to `excused` by correction (FR-025): the director always, the
    /// others when the school lists them.
    pub fn may_convert_to_excused(&self, role: Role) -> bool {
        role == Role::Director || self.excuse_conversion_roles.contains(&role)
    }
}
