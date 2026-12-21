//! Feature 039, the exceptional extra session: the rules every channel shares (web, JSON API, MCP).
//!
//! - [`check`]: the availability check's findings turned into the viewer's lines, with the teacher's
//!   redaction (FR-011 to FR-013).
//! - [`edit`]: who may change or cancel an extra session, and until when (FR-025 to FR-027).
//! - [`types`]: session type labels and the 1 to 12 active rule (FR-005, FR-005a).
//!
//! Free text of the form (FR-004) is checked by [`note`] and [`reason`].

pub mod check;
pub mod edit;
pub mod types;

/// Longest note to pupils (FR-004).
pub const NOTE_MAX: usize = 300;
/// Longest reason (FR-004, FR-026).
pub const REASON_MAX: usize = 500;

/// The note to pupils: trimmed, `None` when empty; `Err` with the Fluent id when too long.
pub fn note(text: Option<&str>) -> Result<Option<String>, &'static str> {
    optional(text, NOTE_MAX, "extra-error-note-length")
}

/// The optional reason of an add, an edit or a cancel: trimmed, `None` when empty.
pub fn reason(text: Option<&str>) -> Result<Option<String>, &'static str> {
    optional(text, REASON_MAX, "extra-error-reason-length")
}

fn optional(text: Option<&str>, max: usize, key: &'static str) -> Result<Option<String>, &'static str> {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() > max => Err(key),
        Some(t) => Ok(Some(t.to_string())),
    }
}

/// Where a change came from (FR-035). The channel is the request's client kind, never the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Web,
    Android,
    Iphone,
    Mcp,
    System,
}

impl Channel {
    pub const ALL: [Channel; 5] = [Channel::Web, Channel::Android, Channel::Iphone, Channel::Mcp, Channel::System];

    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Web => "web",
            Channel::Android => "android",
            Channel::Iphone => "iphone",
            Channel::Mcp => "mcp",
            Channel::System => "system",
        }
    }

    pub fn parse(text: &str) -> Option<Channel> {
        Channel::ALL.into_iter().find(|c| c.as_str() == text)
    }

    /// The Fluent id of the history line's channel.
    pub fn key(self) -> &'static str {
        match self {
            Channel::Web => "extra-channel-web",
            Channel::Android => "extra-channel-android",
            Channel::Iphone => "extra-channel-iphone",
            Channel::Mcp => "extra-channel-mcp",
            Channel::System => "extra-channel-system",
        }
    }
}

/// The Fluent id of a history event kind (`extra_session_event_kind`).
pub fn event_key(kind: &str) -> &'static str {
    match kind {
        "added" => "extra-event-added",
        "edited" => "extra-event-edited",
        "cancelled" => "extra-event-cancelled",
        "seen" => "extra-event-seen",
        "notice_sent" => "extra-event-notice-sent",
        "update_sent" => "extra-event-update-sent",
        "cancel_notice_sent" => "extra-event-cancel-notice-sent",
        _ => "extra-event-flagged",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_text_is_trimmed_optional_and_bounded() {
        assert_eq!(note(None), Ok(None));
        assert_eq!(note(Some("   ")), Ok(None));
        assert_eq!(note(Some(" أحضروا الكرّاسة ")), Ok(Some("أحضروا الكرّاسة".into())));
        assert_eq!(note(Some(&"ب".repeat(300))).map(|n| n.map(|n| n.chars().count())), Ok(Some(300)));
        assert_eq!(note(Some(&"ب".repeat(301))), Err("extra-error-note-length"));
        assert_eq!(reason(Some(&"x".repeat(501))), Err("extra-error-reason-length"));
        assert!(reason(Some(&"x".repeat(500))).is_ok());
    }

    #[test]
    fn channels_round_trip() {
        for c in Channel::ALL {
            assert_eq!(Channel::parse(c.as_str()), Some(c));
        }
        assert_eq!(Channel::parse("ios"), None);
    }
}
