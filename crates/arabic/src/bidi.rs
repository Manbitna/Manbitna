//! Bidirectional isolation for text that keeps its natural direction inside Arabic
//! (FR-024): emails, phone numbers, IDs, Latin names.

pub const LRI: char = '\u{2066}';
pub const RLI: char = '\u{2067}';
pub const FSI: char = '\u{2068}';
pub const PDI: char = '\u{2069}';

/// Wrap in a left-to-right isolate (U+2066 … U+2069), for plain-text output (emails, Android,
/// exports). Use for emails, phone numbers and IDs.
pub fn isolate_ltr(s: &str) -> String {
    format!("{LRI}{s}{PDI}")
}

/// Wrap in a first-strong isolate (U+2068 … U+2069), for names whose script is unknown.
pub fn isolate_auto(s: &str) -> String {
    format!("{FSI}{s}{PDI}")
}

/// Escape for HTML text and attribute values.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// `<bdi dir="ltr">…</bdi>`, content HTML-escaped, for emails, phones and IDs.
pub fn bdi_ltr(s: &str) -> String {
    format!("<bdi dir=\"ltr\">{}</bdi>", escape_html(s))
}

/// `<bdi>…</bdi>` (direction from content), escaped, for names.
pub fn bdi_auto(s: &str) -> String {
    format!("<bdi>{}</bdi>", escape_html(s))
}

pub const LRM: char = '\u{200E}';

fn is_arabic_digit(c: char) -> bool {
    matches!(c, '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}')
}

/// Insert U+200E (LRM) after every Arabic-Indic digit that is followed by a non-digit (a space or
/// separator). Arabic-Indic digits are bidi class AN, and the characters between AN runs resolve
/// to R, so the groups of "٠٥٥٥ ١٢ ٣٤" would otherwise display in reverse order even inside an
/// LTR isolate. Western digits are unaffected.
pub fn lrm_after_digit_groups(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if is_arabic_digit(c) && chars.peek().is_some_and(|n| !is_arabic_digit(*n)) {
            out.push(LRM);
        }
    }
    out
}

/// Phone numbers, IDs and codes for plain text: digit groups fixed with LRM, then wrapped in an
/// LTR isolate (U+2066 … U+2069).
pub fn isolate_number_ltr(s: &str) -> String {
    isolate_ltr(&lrm_after_digit_groups(s))
}

/// HTML counterpart of [`isolate_number_ltr`]: `<bdi dir="ltr">` with LRM after digit groups.
pub fn bdi_number_ltr(s: &str) -> String {
    bdi_ltr(&lrm_after_digit_groups(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolates() {
        assert_eq!(isolate_ltr("a@b.dz"), "\u{2066}a@b.dz\u{2069}");
        assert_eq!(isolate_auto("Amina"), "\u{2068}Amina\u{2069}");
    }

    #[test]
    fn bdi_escapes() {
        assert_eq!(
            bdi_ltr("+213 555 01 02 03"),
            "<bdi dir=\"ltr\">+213 555 01 02 03</bdi>"
        );
        assert_eq!(bdi_auto("<b>&"), "<bdi>&lt;b&gt;&amp;</bdi>");
    }

    #[test]
    fn arabic_digit_groups_get_lrm() {
        assert_eq!(
            isolate_number_ltr("٠٥٥٥ ١٢ ٣٤ ٥٦"),
            "\u{2066}٠٥٥٥\u{200E} ١٢\u{200E} ٣٤\u{200E} ٥٦\u{2069}"
        );
        assert_eq!(
            bdi_number_ltr("+٢١٣-٥٥٥"),
            "<bdi dir=\"ltr\">+٢١٣\u{200E}-٥٥٥</bdi>"
        );
        // Western digits are unaffected.
        assert_eq!(
            isolate_number_ltr("0555 12 34"),
            "\u{2066}0555 12 34\u{2069}"
        );
    }
}
