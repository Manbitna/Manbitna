//! Session types (FR-005, FR-005a; research R7).
//!
//! Every school starts with five default types whose label comes from the catalogue, so a default that
//! was never renamed follows the reader's language. A rename or a new type stores the school's own words
//! (1 to 40 characters). A school keeps between 1 and 12 active types; hiding never removes a type from
//! the sessions that use it.

/// Most active types per school.
pub const ACTIVE_MAX: i64 = 12;
/// Longest type label.
pub const LABEL_MAX: usize = 40;

/// The Fluent id of a default type (`extra_session_type_default`).
pub fn default_key(code: &str) -> Option<&'static str> {
    Some(match code {
        "makeup" => "extra-type-makeup",
        "revision" => "extra-type-revision",
        "recitation_catchup" => "extra-type-recitation-catchup",
        "activity_assessment" => "extra-type-activity-assessment",
        "other" => "extra-type-other",
        _ => return None,
    })
}

/// A label typed by the direction: trimmed, 1 to 40 characters, or the Fluent id of the error.
pub fn label(text: &str) -> Result<String, &'static str> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > LABEL_MAX {
        return Err("extra-error-label-length");
    }
    Ok(t.to_string())
}

/// Whether the number of active types after a change stays between 1 and 12.
pub fn active_count_ok(after: i64) -> bool {
    (1..=ACTIVE_MAX).contains(&after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_one_to_forty_characters() {
        assert_eq!(label("  مراجعة قبل الامتحان "), Ok("مراجعة قبل الامتحان".into()));
        assert_eq!(label("   "), Err("extra-error-label-length"));
        assert!(label(&"ع".repeat(40)).is_ok());
        assert_eq!(label(&"ع".repeat(41)), Err("extra-error-label-length"));
    }

    #[test]
    fn between_one_and_twelve_active_types() {
        assert!(!active_count_ok(0));
        assert!(active_count_ok(1));
        assert!(active_count_ok(12));
        assert!(!active_count_ok(13));
    }

    #[test]
    fn every_default_has_a_label_in_the_catalogue() {
        for code in ["makeup", "revision", "recitation_catchup", "activity_assessment", "other"] {
            assert!(default_key(code).is_some(), "{code}");
        }
        assert_eq!(default_key("custom"), None);
    }
}
