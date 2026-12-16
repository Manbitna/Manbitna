//! Digit systems: `arab` (٠١٢٣…) and `latn` (0123…), per school setting.

/// A school's digit style (`digit_system` in the data model).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigitSystem {
    /// Arabic-Indic digits ٠١٢٣٤٥٦٧٨٩.
    Arab,
    /// Western digits 0123456789.
    Latn,
}

impl DigitSystem {
    /// Parse the stored value `arab` / `latn`.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "arab" => Some(Self::Arab),
            "latn" => Some(Self::Latn),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Arab => "arab",
            Self::Latn => "latn",
        }
    }
}

const ARAB_ZERO: u32 = 0x0660;
const EXT_ZERO: u32 = 0x06F0;

/// ASCII digit for any of the three digit sets, else `None`.
pub fn fold_digit(c: char) -> Option<char> {
    let u = c as u32;
    let v = match c {
        '0'..='9' => u - '0' as u32,
        '\u{0660}'..='\u{0669}' => u - ARAB_ZERO,
        '\u{06F0}'..='\u{06F9}' => u - EXT_ZERO,
        _ => return None,
    };
    char::from_digit(v, 10)
}

/// Replace every Arabic-Indic and Extended Arabic-Indic digit with its ASCII digit.
pub fn fold_digits(s: &str) -> String {
    s.chars().map(|c| fold_digit(c).unwrap_or(c)).collect()
}

/// Render every digit in `s` (any digit set) in the given system; other characters are kept.
pub fn localise_digits(s: &str, system: DigitSystem) -> String {
    s.chars()
        .map(|c| match (fold_digit(c), system) {
            (Some(d), DigitSystem::Latn) => d,
            (Some(d), DigitSystem::Arab) => {
                char::from_u32(ARAB_ZERO + d.to_digit(10).unwrap_or(0)).unwrap_or(d)
            }
            (None, _) => c,
        })
        .collect()
}

/// Format an integer (leading `-` when negative; digits only, no grouping).
pub fn format_int(n: i64, system: DigitSystem) -> String {
    localise_digits(&n.to_string(), system)
}

/// Format an integer with U+202F (narrow no-break space) as thousands separator.
pub fn format_grouped(n: i64, system: DigitSystem) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202F}');
        }
        out.push(c);
    }
    if n < 0 {
        out.insert(0, '-');
    }
    localise_digits(&out, system)
}

/// Format with at least `width` digits, zero padded (days, minutes).
pub fn format_padded(n: u64, width: usize, system: DigitSystem) -> String {
    localise_digits(&format!("{n:0width$}"), system)
}

/// Parse an integer written in any digit set (also mixed). Accepts an optional leading `+`/`-`
/// and surrounding whitespace. No separators.
pub fn parse_int(s: &str) -> Option<i64> {
    let folded = fold_digits(s.trim());
    let body = folded.strip_prefix('+').unwrap_or(&folded);
    let digits = body.strip_prefix('-').unwrap_or(body);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    body.parse().ok()
}

/// Parse a string of digits only (one-time codes): returns ASCII digits, or `None` when any
/// other character is present (surrounding whitespace is ignored).
pub fn parse_digit_string(s: &str) -> Option<String> {
    let folded = fold_digits(s.trim());
    if folded.is_empty() || !folded.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(folded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_both_systems() {
        assert_eq!(format_int(2026, DigitSystem::Arab), "٢٠٢٦");
        assert_eq!(format_int(2026, DigitSystem::Latn), "2026");
        assert_eq!(format_int(-45, DigitSystem::Arab), "-٤٥");
        assert_eq!(format_padded(7, 2, DigitSystem::Arab), "٠٧");
        assert_eq!(
            format_grouped(1234567, DigitSystem::Latn),
            "1\u{202F}234\u{202F}567"
        );
    }

    #[test]
    fn localises_mixed_text() {
        assert_eq!(
            localise_digits("الصف 3 - ٤", DigitSystem::Arab),
            "الصف ٣ - ٤"
        );
        assert_eq!(
            localise_digits("الصف ٣ - ۴", DigitSystem::Latn),
            "الصف 3 - 4"
        );
    }

    #[test]
    fn parses_all_three_sets() {
        assert_eq!(parse_int("123"), Some(123));
        assert_eq!(parse_int("١٢٣"), Some(123));
        assert_eq!(parse_int("۱۲۳"), Some(123));
        assert_eq!(parse_int(" -٤٥ "), Some(-45));
        assert_eq!(parse_int("1٢3"), Some(123));
        assert_eq!(parse_int("12a"), None);
        assert_eq!(parse_int(""), None);
        assert_eq!(parse_int("-"), None);
        assert_eq!(parse_digit_string("٠١٢٣٤٥").as_deref(), Some("012345"));
        assert_eq!(parse_digit_string("12 34"), None);
    }

    #[test]
    fn codes() {
        assert_eq!(DigitSystem::from_code("arab"), Some(DigitSystem::Arab));
        assert_eq!(DigitSystem::from_code("x"), None);
    }
}
