//! Phone numbers (feature 002 T014; research R3; data-model.md `Contact number.number_e164`).
//!
//! Staff type numbers the way the school writes them (`0555 12 34 56`, `٠٥٥٥ ١٢ ٣٤ ٥٦`). This module
//! turns that into E.164 (`+213555123456`), the form stored in `contact_numbers.number_e164`, and
//! back into a readable string.
//!
//! - `+CC…` and `00CC…` are international.
//! - A single leading `0` is national and takes the calling code of the school's region
//!   (`schools.phone_region`, from [`calling_code`]). A region missing from the table accepts only
//!   `+CC…` and `00CC…` numbers: 001 validates the region as two capital letters only.
//! - The result has 8 to 15 digits in all, country code included, which is exactly the database
//!   CHECK `^\+[1-9][0-9]{7,14}$`.
//! - Arabic-Indic and Western digits both work; spaces, dots, dashes, parentheses and the invisible
//!   direction marks a paste may carry are ignored.
//!
//! Shared with feature 003's staff numbers. Pure, no dependencies beyond `arabic`.

/// A region of the table: its ISO 3166 code and international calling code (digits, no `+`).
/// Only regions whose national numbers are written with a single leading trunk `0` are listed.
const REGIONS: &[(&str, &str)] = &[
    ("DZ", "213"),
    ("MA", "212"),
    ("LY", "218"),
    ("EG", "20"),
    ("SA", "966"),
    ("AE", "971"),
    ("JO", "962"),
    ("LB", "961"),
    ("SY", "963"),
    ("IQ", "964"),
    ("PS", "970"),
    ("FR", "33"),
    ("BE", "32"),
    ("DE", "49"),
    ("GB", "44"),
    ("TR", "90"),
];

/// The calling code (digits only) of a region, or `None` when the region is not in the table.
pub fn calling_code(region: &str) -> Option<&'static str> {
    REGIONS.iter().find(|(r, _)| *r == region).map(|(_, c)| *c)
}

/// Why a number was refused. Shown as the problem `phone_invalid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneError {
    /// A character that is not a digit, a separator or a leading `+`.
    Characters,
    /// No international prefix, and no national `0` the region could complete.
    NoPrefix,
    /// A national number, but the school's region is not in the table.
    UnknownRegion,
    /// Fewer than 8 or more than 15 digits once the country code is included, or a country code
    /// starting with `0`.
    Length,
}

impl std::fmt::Display for PhoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PhoneError::Characters => "the number holds a character that is not a digit",
            PhoneError::NoPrefix => "the number starts with neither +, 00 nor a national 0",
            PhoneError::UnknownRegion => {
                "the school's region is not in the table: type the number with + or 00"
            }
            PhoneError::Length => "the number does not have 8 to 15 digits",
        })
    }
}

impl std::error::Error for PhoneError {}

/// Separators ignored on entry: spaces, dots, dashes, parentheses, the no-break spaces and the
/// direction marks and isolates a paste from a chat or a document may carry.
fn is_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '.' | '-' | '(' | ')' | '/' | '\u{a0}' | '\u{202f}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// Normalises what the office typed to E.164 (`+` and 8 to 15 digits).
///
/// `region` is the school's `phone_region` (`DZ`, ...).
pub fn normalise(input: &str, region: &str) -> Result<String, PhoneError> {
    let mut plus = false;
    let mut digits = String::new();
    for (i, c) in input.trim().chars().enumerate() {
        if c == '+' && i == 0 {
            plus = true;
        } else if let Some(d) = arabic::digits::fold_digit(c) {
            digits.push(d);
        } else if !is_separator(c) {
            return Err(PhoneError::Characters);
        }
    }
    let international = if plus {
        digits
    } else if let Some(rest) = digits.strip_prefix("00") {
        rest.to_string()
    } else if let Some(rest) = digits.strip_prefix('0') {
        let code = calling_code(region).ok_or(PhoneError::UnknownRegion)?;
        format!("{code}{rest}")
    } else {
        return Err(PhoneError::NoPrefix);
    };
    // A country code never starts with 0; E.164 has at most 15 digits, the pilot at least 8.
    if international.starts_with('0') || !(8..=15).contains(&international.len()) {
        return Err(PhoneError::Length);
    }
    Ok(format!("+{international}"))
}

/// Whether `value` has the shape of the database CHECK `^\+[1-9][0-9]{7,14}$`.
pub fn is_e164(value: &str) -> bool {
    match value.strip_prefix('+') {
        Some(d) => {
            (8..=15).contains(&d.len())
                && d.bytes().all(|b| b.is_ascii_digit())
                && !d.starts_with('0')
        }
        None => false,
    }
}

/// A number for people to read, in the school's style. Put it in a left-to-right isolate
/// (`<bdi dir="ltr">`, [`arabic::bidi`]) when it sits in Arabic text; the dial link uses the E.164
/// form.
///
/// A number of the school's region is shown in national form (`DZ`: `0555 12 34 56`, `FR`:
/// `06 12 34 56 78`); any other number is shown as typed internationally (`+33 …`).
pub fn display(e164: &str, region: &str) -> String {
    let Some(digits) = e164.strip_prefix('+') else {
        return e164.to_string();
    };
    if let Some(national) = calling_code(region).and_then(|code| digits.strip_prefix(code)) {
        return national_groups(region, national);
    }
    // International: the country code is not known without a table of every region, so group the
    // whole number from the left in threes, which keeps it legible without claiming a format.
    let mut out = String::from("+");
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// National digits (without the trunk `0`) to `0` + a leading group + pairs.
fn national_groups(region: &str, national: &str) -> String {
    let lead = match (region, national.len()) {
        ("DZ", 9) | ("MA", 9) => 3,
        ("DZ", _) => 2,
        ("FR", _) => 1,
        (_, 9) => 3,
        _ => 2,
    }
    .min(national.len());
    let (first, rest) = national.split_at(lead);
    let rest: Vec<char> = rest.chars().collect();
    let mut groups: Vec<String> = rest.chunks(2).map(|c| c.iter().collect()).collect();
    // A lone last digit joins the group before it.
    if groups.len() > 1 && groups.last().is_some_and(|g| g.chars().count() == 1) {
        let last = groups.pop().unwrap_or_default();
        if let Some(previous) = groups.last_mut() {
            previous.push_str(&last);
        }
    }
    let mut out = format!("0{first}");
    for group in groups {
        out.push(' ');
        out.push_str(&group);
    }
    out
}

/// The last four digits for the audit trail: `+213555123456` becomes `…3456`. The audit trail
/// never holds a number in clear text (data-model.md "Audit actions").
pub fn mask_last_four(e164: &str) -> String {
    let digits: Vec<char> = e164.chars().filter(char::is_ascii_digit).collect();
    let start = digits.len().saturating_sub(4);
    format!("…{}", digits[start..].iter().collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn algeria_national_international_and_arabic_digits_agree() {
        for typed in [
            "0555 12 34 56",
            "0555123456",
            "٠٥٥٥ ١٢ ٣٤ ٥٦",
            "۰۵۵۵۱۲۳۴۵۶",
            "+213 555 12 34 56",
            "00213 555.12.34.56",
            "+٢١٣ ٥٥٥ ١٢ ٣٤ ٥٦",
            " (0555) 12-34-56 ",
            "\u{2066}0555 12 34 56\u{2069}",
        ] {
            assert_eq!(
                normalise(typed, "DZ").as_deref(),
                Ok("+213555123456"),
                "{typed}"
            );
        }
    }

    #[test]
    fn another_region_uses_its_own_calling_code() {
        assert_eq!(
            normalise("06 12 34 56 78", "FR").as_deref(),
            Ok("+33612345678")
        );
        // The same national digits mean another number in another region.
        assert_eq!(
            normalise("06 12 34 56 78", "DZ").as_deref(),
            Ok("+213612345678")
        );
        // An international number ignores the region.
        assert_eq!(
            normalise("+33 6 12 34 56 78", "DZ").as_deref(),
            Ok("+33612345678")
        );
    }

    #[test]
    fn an_unlisted_region_accepts_only_international_numbers() {
        assert_eq!(calling_code("ZZ"), None);
        assert_eq!(
            normalise("0555 12 34 56", "ZZ"),
            Err(PhoneError::UnknownRegion)
        );
        assert_eq!(
            normalise("+213 555 12 34 56", "ZZ").as_deref(),
            Ok("+213555123456")
        );
        assert_eq!(
            normalise("00213555123456", "ZZ").as_deref(),
            Ok("+213555123456")
        );
    }

    #[test]
    fn refuses_what_is_not_a_number() {
        assert_eq!(normalise("", "DZ"), Err(PhoneError::NoPrefix));
        assert_eq!(normalise("555123456", "DZ"), Err(PhoneError::NoPrefix));
        assert_eq!(
            normalise("0555 12 ab 56", "DZ"),
            Err(PhoneError::Characters)
        );
        assert_eq!(normalise("0555+123456", "DZ"), Err(PhoneError::Characters));
        // 8 to 15 digits in all, country code included.
        assert_eq!(normalise("+2131234", "DZ"), Err(PhoneError::Length));
        assert_eq!(normalise("0123", "DZ"), Err(PhoneError::Length));
        assert_eq!(
            normalise("+1234567890123456", "DZ"),
            Err(PhoneError::Length)
        );
        assert_eq!(normalise("+0555123456", "DZ"), Err(PhoneError::Length));
        assert_eq!(normalise("000213555123456", "DZ"), Err(PhoneError::Length));
        // The edges are accepted.
        assert!(normalise("+12345678", "DZ").is_ok());
        assert!(normalise("+123456789012345", "DZ").is_ok());
    }

    #[test]
    fn everything_normalise_returns_satisfies_the_database_check() {
        for typed in [
            "0555 12 34 56",
            "+12345678",
            "+123456789012345",
            "0021355512345",
        ] {
            let n = normalise(typed, "DZ").unwrap();
            assert!(is_e164(&n), "{n}");
        }
        for bad in [
            "213555123456",
            "+0555123456",
            "+1234567",
            "+1234567890123456",
            "+21355a123456",
            "",
        ] {
            assert!(!is_e164(bad), "{bad}");
        }
    }

    #[test]
    fn display_follows_the_region() {
        assert_eq!(display("+213555123456", "DZ"), "0555 12 34 56");
        assert_eq!(display("+21321123456", "DZ"), "021 12 34 56");
        assert_eq!(display("+33612345678", "FR"), "06 12 34 56 78");
        // A number from elsewhere, and a region that is not in the table, show the international form.
        assert_eq!(display("+33612345678", "DZ"), "+336 123 456 78");
        assert_eq!(display("+213555123456", "ZZ"), "+213 555 123 456");
    }

    #[test]
    fn display_round_trips_through_normalise() {
        for (e164, region) in [
            ("+213555123456", "DZ"),
            ("+33612345678", "FR"),
            ("+212661123456", "MA"),
        ] {
            let shown = display(e164, region);
            assert_eq!(normalise(&shown, region).as_deref(), Ok(e164), "{shown}");
        }
    }

    #[test]
    fn masking_keeps_only_the_last_four_digits() {
        assert_eq!(mask_last_four("+213555123456"), "…3456");
        assert_eq!(mask_last_four("+33612345678"), "…5678");
        assert!(!mask_last_four("+213555123456").contains("555"));
    }
}
