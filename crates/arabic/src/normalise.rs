//! Search normalisation. Applied to both the stored name (`persons.name_search`) and the query,
//! so that a search matches with or without diacritics and across common letter variants. The
//! stored spelling is never changed (constitution I).
//!
//! Rules (research R9 names the function but lists no letters; these follow constitution I):
//! 1. Remove tashkeel: U+0610..U+061A, U+064B..U+065F, U+0670 (dagger alef), U+06D6..U+06ED.
//! 2. Remove tatweel U+0640 and invisible format marks (zero-width, bidi controls, BOM).
//! 3. Alef forms آ أ إ ٱ -> ا.
//! 4. Alef maqsura ى and Persian yeh ی -> ي.
//! 5. Teh marbuta ة -> ه.
//! 6. Hamza carriers: ؤ -> و, ئ -> ي; a stand-alone hamza ء is removed.
//! 7. Persian keheh ک -> ك.
//! 8. Arabic-Indic and Extended Arabic-Indic digits -> ASCII digits.
//! 9. Latin letters lower-cased.
//! 10. Whitespace runs collapse to one space; the result is trimmed.

use crate::digits::fold_digit;

fn is_removed(c: char) -> bool {
    matches!(c,
        '\u{0610}'..='\u{061A}'
        | '\u{064B}'..='\u{065F}'
        | '\u{0670}'
        | '\u{06D6}'..='\u{06ED}'
        | '\u{0640}'
        | '\u{0621}'
        | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}'
        | '\u{061C}'
        | '\u{FEFF}')
}

/// Normalise text for searching.
pub fn normalise(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut pending_space = false;
    for c in input.chars() {
        if is_removed(c) {
            continue;
        }
        if c.is_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space && !out.is_empty() {
            out.push(' ');
        }
        pending_space = false;
        match c {
            '\u{0622}' | '\u{0623}' | '\u{0625}' | '\u{0671}' => out.push('ا'),
            '\u{0649}' | '\u{06CC}' | '\u{0626}' => out.push('ي'),
            '\u{0629}' => out.push('ه'),
            '\u{0624}' => out.push('و'),
            '\u{06A9}' => out.push('ك'),
            other => match fold_digit(other) {
                Some(d) => out.push(d),
                None => out.extend(other.to_lowercase()),
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tashkeel_and_tatweel() {
        assert_eq!(normalise("مُحَمَّد"), "محمد");
        assert_eq!(normalise("مـــحمد"), "محمد");
        assert_eq!(normalise("بِسْمِ"), "بسم");
    }

    #[test]
    fn unifies_alef_forms() {
        for s in ["أمينة", "إمينة", "آمينة", "امينة", "ٱمينة"] {
            assert_eq!(normalise(s), "امينه");
        }
    }

    #[test]
    fn unifies_yeh_and_teh_marbuta() {
        assert_eq!(normalise("مصطفى"), normalise("مصطفي"));
        assert_eq!(normalise("فاطمة"), normalise("فاطمه"));
        assert_eq!(normalise("عيسى"), "عيسي");
    }

    #[test]
    fn folds_hamza_carriers() {
        assert_eq!(normalise("مؤمن"), "مومن");
        assert_eq!(normalise("رئيس"), "رييس");
        assert_eq!(normalise("جزء"), "جز");
    }

    #[test]
    fn folds_digits_and_lowercases_latin() {
        assert_eq!(normalise("صف ٣ أ"), "صف 3 ا");
        assert_eq!(normalise("۱۲۳٤"), "1234");
        assert_eq!(normalise("Amina BENALI"), "amina benali");
    }

    #[test]
    fn collapses_space_and_strips_marks() {
        assert_eq!(normalise("  يوسف \u{200F} \t بن  علي "), "يوسف بن علي");
    }

    #[test]
    fn query_matches_name_across_variants() {
        let stored = normalise("أَمِينَةُ بنت عَلِيّ");
        assert!(stored.contains(&normalise("امينه")));
        assert!(stored.contains(&normalise("علي")));
    }

    #[test]
    fn idempotent() {
        let once = normalise("إِبْرَاهِيمُ ٢");
        assert_eq!(normalise(&once), once);
    }
}
