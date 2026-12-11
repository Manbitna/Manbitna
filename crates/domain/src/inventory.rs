//! What a person typed about an item of the school inventory (feature 021, FR-001 to FR-003). Errors
//! are translation keys.

pub const MAX_NUMBER: i32 = 999_999;
pub const MAX_BATCH: i32 = 50;
pub const MAX_KIND: usize = 60;
pub const MAX_NOTE: usize = 200;

/// A typed item number, Arabic-Indic digits included. Blank is `None`: the system proposes one.
pub fn number(raw: &str) -> Result<Option<i32>, &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    arabic::digits::fold_digits(raw)
        .parse()
        .ok()
        .filter(|n| (1..=MAX_NUMBER).contains(n))
        .map(Some)
        .ok_or("inventory-error-number")
}

/// How many identical items to add. Blank is one.
pub fn quantity(raw: &str) -> Result<i32, &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(1);
    }
    arabic::digits::fold_digits(raw)
        .parse()
        .ok()
        .filter(|n| (1..=MAX_BATCH).contains(n))
        .ok_or("inventory-error-quantity")
}

/// The school's word for the object.
pub fn kind(raw: &str) -> Result<String, &'static str> {
    let text = raw.trim();
    if !(1..=MAX_KIND).contains(&text.chars().count()) {
        return Err("inventory-error-type");
    }
    about_the_object(text)
}

/// An optional note.
pub fn note(raw: &str) -> Result<Option<String>, &'static str> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().count() > MAX_NOTE {
        return Err("inventory-error-note");
    }
    about_the_object(text).map(Some)
}

/// No contact data: the text is about equipment, and the audit trail refuses an address or an
/// international number in clear.
fn about_the_object(text: &str) -> Result<String, &'static str> {
    if text.contains('@') || text.starts_with('+') {
        return Err("inventory-error-contact");
    }
    Ok(text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_quantities() {
        assert_eq!(number(" ٤٢ "), Ok(Some(42)));
        assert_eq!(number(""), Ok(None));
        for bad in ["0", "-1", "1000000", "PC-1"] {
            assert_eq!(number(bad), Err("inventory-error-number"), "{bad}");
        }
        assert_eq!(quantity(""), Ok(1));
        assert_eq!(quantity("50"), Ok(50));
        assert_eq!(quantity("51"), Err("inventory-error-quantity"));
    }

    #[test]
    fn texts() {
        assert_eq!(kind(" طاولة "), Ok("طاولة".into()));
        assert_eq!(kind(""), Err("inventory-error-type"));
        assert_eq!(note(" "), Ok(None));
        assert_eq!(note("SN 123456789"), Ok(Some("SN 123456789".into())));
        assert_eq!(note("a@b.test"), Err("inventory-error-contact"));
        assert_eq!(note("+213550000000"), Err("inventory-error-contact"));
    }
}
