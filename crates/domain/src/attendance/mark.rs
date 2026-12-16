//! The four marks, the status of a register and the school's wording of the marks (FR-012, FR-013;
//! research R1).

/// What a teacher records for a pupil. Stored as the enum `attendance_mark`; the words people read are
/// Fluent strings (`mark-*`), optionally renamed per school ([`MarkLabels`]) without changing the meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mark {
    Present,
    Absent,
    Late,
    Excused,
}

impl Mark {
    pub const ALL: [Mark; 4] = [Mark::Present, Mark::Absent, Mark::Late, Mark::Excused];

    /// The database value and the API value.
    pub fn as_str(self) -> &'static str {
        match self {
            Mark::Present => "present",
            Mark::Absent => "absent",
            Mark::Late => "late",
            Mark::Excused => "excused",
        }
    }

    pub fn parse(text: &str) -> Option<Mark> {
        Mark::ALL.into_iter().find(|m| m.as_str() == text)
    }

    /// The Fluent message id of the standard wording.
    pub fn message_key(self) -> &'static str {
        match self {
            Mark::Present => "mark-present",
            Mark::Absent => "mark-absent",
            Mark::Late => "mark-late",
            Mark::Excused => "mark-excused",
        }
    }
}

/// The stored status of a register (`register_status`): there is no way back from `Submitted`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegisterStatus {
    InProgress,
    Submitted,
}

impl RegisterStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RegisterStatus::InProgress => "in_progress",
            RegisterStatus::Submitted => "submitted",
        }
    }

    pub fn parse(text: &str) -> Option<RegisterStatus> {
        [RegisterStatus::InProgress, RegisterStatus::Submitted]
            .into_iter()
            .find(|s| s.as_str() == text)
    }
}

/// A register as a person sees it (research R1): derived, never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegisterState {
    /// No row, or a row with no mark yet: nobody counts as absent.
    Untouched,
    /// A row with at least one mark, not submitted.
    InProgress,
    Submitted,
}

impl RegisterState {
    pub fn as_str(self) -> &'static str {
        match self {
            RegisterState::Untouched => "untouched",
            RegisterState::InProgress => "in_progress",
            RegisterState::Submitted => "submitted",
        }
    }

    pub fn message_key(self) -> &'static str {
        match self {
            RegisterState::Untouched => "register-status-untouched",
            RegisterState::InProgress => "register-status-in-progress",
            RegisterState::Submitted => "register-status-submitted",
        }
    }
}

/// The state of a register from its row (`None` when it has none) and the number of pupils who carry a
/// mark (not a cleared one). Opening a roster, or leaving it, creates no absence: only a submitted
/// register counts (FR-015, FR-021).
pub fn register_state(status: Option<RegisterStatus>, marked: usize) -> RegisterState {
    match status {
        None => RegisterState::Untouched,
        Some(RegisterStatus::Submitted) => RegisterState::Submitted,
        Some(RegisterStatus::InProgress) if marked == 0 => RegisterState::Untouched,
        Some(RegisterStatus::InProgress) => RegisterState::InProgress,
    }
}

/// The longest wording of a mark, in characters (data-model.md `Attendance settings.mark_labels`).
pub const LABEL_MAX: usize = 24;

/// Why a school's wording is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabelError {
    /// A key that is not one of the four marks.
    UnknownKey(String),
    /// A wording that is blank.
    Blank(Mark),
    /// A wording longer than [`LABEL_MAX`] characters.
    TooLong(Mark),
}

impl LabelError {
    pub fn message_key(&self) -> &'static str {
        match self {
            LabelError::UnknownKey(_) => "attendance-labels-error-key",
            LabelError::Blank(_) => "validation-required",
            LabelError::TooLong(_) => "attendance-labels-error-length",
        }
    }
}

/// One mark's wording: the standard Fluent message, or the school's own text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label<'a> {
    Standard(&'static str),
    Custom(&'a str),
}

/// The school's optional renaming of the four marks (FR-013). Keys outside the four marks are refused, so
/// a school can reword a mark but never add one or change what it means.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkLabels {
    present: Option<String>,
    absent: Option<String>,
    late: Option<String>,
    excused: Option<String>,
}

impl MarkLabels {
    /// No renaming: the standard wording everywhere.
    pub fn standard() -> MarkLabels {
        MarkLabels::default()
    }

    /// Builds the wording from `(mark key, text)` pairs, trimming each text.
    pub fn from_pairs<'a>(
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<MarkLabels, LabelError> {
        let mut labels = MarkLabels::default();
        for (key, text) in pairs {
            let mark = Mark::parse(key).ok_or_else(|| LabelError::UnknownKey(key.to_string()))?;
            let text = text.trim();
            if text.is_empty() {
                return Err(LabelError::Blank(mark));
            }
            if text.chars().count() > LABEL_MAX {
                return Err(LabelError::TooLong(mark));
            }
            *labels.slot(mark) = Some(text.to_string());
        }
        Ok(labels)
    }

    fn slot(&mut self, mark: Mark) -> &mut Option<String> {
        match mark {
            Mark::Present => &mut self.present,
            Mark::Absent => &mut self.absent,
            Mark::Late => &mut self.late,
            Mark::Excused => &mut self.excused,
        }
    }

    /// The wording of a mark.
    pub fn label(&self, mark: Mark) -> Label<'_> {
        let custom = match mark {
            Mark::Present => &self.present,
            Mark::Absent => &self.absent,
            Mark::Late => &self.late,
            Mark::Excused => &self.excused,
        };
        match custom {
            Some(text) => Label::Custom(text),
            None => Label::Standard(mark.message_key()),
        }
    }

    /// The renamed marks, in the order of [`Mark::ALL`].
    pub fn custom(&self) -> Vec<(Mark, &str)> {
        Mark::ALL
            .into_iter()
            .filter_map(|m| match self.label(m) {
                Label::Custom(t) => Some((m, t)),
                Label::Standard(_) => None,
            })
            .collect()
    }
}
